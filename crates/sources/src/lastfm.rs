//! Last.fm artist search, with each artist's listener count (SPEC §3.5, ADR-14).
//!
//! One check costs one request: `artist.search` gives names, URLs, MusicBrainz IDs and
//! listener counts together, so there is no enrichment. Requests go through one [`Throttle`]
//! at one request per second: Last.fm publishes no fixed limit, only that clients must not
//! make excessive calls, so the client keeps to the same pace as MusicBrainz.
//!
//! Every request carries the API key (`LASTFM_API_KEY`) in the query string, as Last.fm
//! requires. Without a key the search is `Unavailable { NotConfigured }` and nothing is sent.
//! Because the key is part of the URL, the client never puts a URL into a message: transport
//! errors are reported without it, and every message is scrubbed of the key besides.
//!
//! # Search
//!
//! `?method=artist.search&artist=<name>&limit=`[`SEARCH_LIMIT`]`&api_key=…&format=json` with
//! the name as typed. Last.fm matches loosely, so all results are returned as candidates and
//! classification in `ubn_core` drops the unrelated ones.
//!
//! Each candidate's `source_id` and `url` are the artist's Last.fm page
//! (`https://www.last.fm/music/Mot%C3%B6rhead`): Last.fm identifies artists by name, and the
//! page URL is that name in one canonical form. When Last.fm knows the artist's MusicBrainz ID
//! (`mbid`), it becomes a [`SourceLink`] to MusicBrainz, so `ubn_core::summarize` merges the
//! two. `listeners` is Last.fm's listener count; type, country, years, release count and wiki
//! presence stay `None`, and so do Spotify's `followers` and `popularity`.
//!
//! # Errors
//!
//! Last.fm reports errors as a JSON body `{"error": <code>, "message": …}`, with an HTTP error
//! status or sometimes with `200`. Code 29 (rate limit exceeded) and HTTP 429 are
//! `RateLimited`; code 10 (invalid key) and 26 (suspended key) say the key was rejected; every
//! other code is an `Error` with Last.fm's message.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use ubn_core::{BandName, Candidate, SourceId, SourceLink, SourceOutcome, UnavailableReason};

pub use crate::musicbrainz::user_agent;
use crate::{Source, Throttle};

/// The Last.fm API root. Every method is a query on this one URL.
pub const DEFAULT_BASE_URL: &str = "https://ws.audioscrobbler.com/2.0";

/// The most artists asked for in one search (Last.fm's own default).
pub const SEARCH_LIMIT: u32 = 30;

/// Last.fm's error code for "rate limit exceeded".
pub const ERROR_RATE_LIMITED: u32 = 29;

/// How the Last.fm client is set up. [`LastFmConfig::new`] gives the production values; tests
/// change `base_url`, `timeout` and `min_interval`.
///
/// Its `Debug` output hides the API key.
#[derive(Clone)]
pub struct LastFmConfig {
    /// The API root, without a trailing slash: [`DEFAULT_BASE_URL`], or a mock server's URL in
    /// tests. Requests go to `<base_url>/`.
    pub base_url: String,
    /// The API key (`LASTFM_API_KEY`). `None` or blank: the source is not configured and every
    /// search is `Unavailable { NotConfigured }`.
    pub api_key: Option<String>,
    /// A URL where Last.fm can reach the operator (`CONTACT_URL`). It goes into the
    /// User-Agent, which Last.fm asks to identify the application.
    pub contact_url: String,
    /// How long one request may take, response body included, before the search is
    /// `Unavailable { Timeout }`. Default 10 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all searches. Default 1 s: only tests
    /// lower it.
    pub min_interval: Duration,
}

impl LastFmConfig {
    /// The production setup: the real API, a 10 s timeout and one request per second.
    pub fn new(contact_url: impl Into<String>, api_key: Option<String>) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            api_key,
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(10),
            min_interval: Duration::from_secs(1),
        }
    }
}

impl fmt::Debug for LastFmConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LastFmConfig")
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| Redacted))
            .field("contact_url", &self.contact_url)
            .field("timeout", &self.timeout)
            .field("min_interval", &self.min_interval)
            .finish()
    }
}

/// Stands in for a secret in `Debug` output.
struct Redacted;

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// The Last.fm [`Source`]. Cheap to clone; clones share the HTTP connection pool and the
/// throttle, so the server creates one and every search goes through the same 1/s queue.
///
/// Its `Debug` output hides the API key.
#[derive(Clone)]
pub struct LastFm {
    http: reqwest::Client,
    base_url: String,
    timeout: Duration,
    throttle: Throttle,
    /// The trimmed API key; `None` when it is missing or blank.
    api_key: Option<String>,
}

impl fmt::Debug for LastFm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LastFm")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("throttle", &self.throttle)
            .field("configured", &self.api_key.is_some())
            .finish_non_exhaustive()
    }
}

impl LastFm {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization). A
    /// missing key is not an error here: searches report it.
    pub fn new(config: LastFmConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        let api_key = config
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_owned);
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
            api_key,
        })
    }

    async fn try_search(&self, name: &BandName) -> Result<Vec<Candidate>, Failure> {
        let api_key = self.api_key.as_deref().ok_or_else(|| Failure {
            reason: UnavailableReason::NotConfigured,
            message: "LASTFM_API_KEY is not set".to_owned(),
        })?;
        let limit = SEARCH_LIMIT.to_string();
        let body = self
            .get(&[
                ("method", "artist.search"),
                ("artist", name.as_str()),
                ("limit", &limit),
                ("api_key", api_key),
                ("format", "json"),
            ])
            .await?;
        let found: SearchResponse = serde_json::from_slice(&body).map_err(|e| Failure {
            reason: UnavailableReason::Error,
            message: format!("Last.fm sent a response we can't read: {e}"),
        })?;
        Ok(found
            .results
            .artistmatches
            .artist
            .into_vec()
            .into_iter()
            .filter_map(SearchArtist::into_candidate)
            .collect())
    }

    /// One throttled GET of `<base_url>/?<query>`. Returns the body of a successful answer;
    /// an error body (with any status) or an HTTP error is a [`Failure`].
    async fn get(&self, query: &[(&str, &str)]) -> Result<Vec<u8>, Failure> {
        self.throttle.acquire().await;
        let url = format!("{}/", self.base_url);
        let response = self
            .http
            .get(&url)
            .query(query)
            .send()
            .await
            .map_err(|e| self.request_failure(e))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(e))?;
        // Last.fm explains most failures in the body, whatever the status.
        if let Ok(error) = serde_json::from_slice::<ErrorBody>(&body) {
            return Err(error.into_failure(status));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure {
                reason: UnavailableReason::RateLimited,
                message: "Last.fm is rate limiting us (HTTP 429)".to_owned(),
            });
        }
        if !status.is_success() {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!("Last.fm answered HTTP {}", status.as_u16()),
            });
        }
        Ok(body.to_vec())
    }

    fn request_failure(&self, error: reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure {
                reason: UnavailableReason::Timeout,
                message: format!("Last.fm didn't answer within {:?}", self.timeout),
            }
        } else {
            // The URL carries the API key: leave it out of the message.
            Failure {
                reason: UnavailableReason::Error,
                message: format!("Last.fm request failed: {}", error.without_url()),
            }
        }
    }

    /// `message` with every occurrence of the API key replaced, in case an answer or error
    /// ever echoes the request.
    fn scrub(&self, message: String) -> String {
        match &self.api_key {
            Some(key) if message.contains(key.as_str()) => message.replace(key.as_str(), "<key>"),
            _ => message,
        }
    }
}

#[async_trait]
impl Source for LastFm {
    fn id(&self) -> SourceId {
        SourceId::LastFm
    }

    fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        match self.try_search(name).await {
            Ok(candidates) => SourceOutcome::Available { candidates },
            Err(Failure { reason, message }) => {
                let message = self.scrub(message);
                tracing::warn!(name = name.as_str(), ?reason, %message, "Last.fm unavailable");
                SourceOutcome::Unavailable { reason, message }
            }
        }
    }
}

/// Why a search failed; becomes [`SourceOutcome::Unavailable`].
struct Failure {
    reason: UnavailableReason,
    message: String,
}

/// Last.fm's error answer: `{"error": 10, "message": "Invalid API key …"}`.
#[derive(Deserialize)]
struct ErrorBody {
    error: u32,
    #[serde(default)]
    message: String,
}

impl ErrorBody {
    fn into_failure(self, status: StatusCode) -> Failure {
        let code = self.error;
        let detail = self.message.trim();
        let (reason, what) = match code {
            ERROR_RATE_LIMITED => (UnavailableReason::RateLimited, "is rate limiting us"),
            10 | 26 => (UnavailableReason::Error, "rejected the API key"),
            _ if status == StatusCode::TOO_MANY_REQUESTS => {
                (UnavailableReason::RateLimited, "is rate limiting us")
            }
            _ => (UnavailableReason::Error, "answered with an error"),
        };
        let message = if detail.is_empty() {
            format!("Last.fm {what} (error {code}, HTTP {})", status.as_u16())
        } else {
            format!(
                "Last.fm {what} (error {code}, HTTP {}): {detail}",
                status.as_u16()
            )
        };
        Failure { reason, message }
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    results: SearchResults,
}

#[derive(Deserialize)]
struct SearchResults {
    #[serde(default)]
    artistmatches: ArtistMatches,
}

#[derive(Deserialize, Default)]
struct ArtistMatches {
    #[serde(default)]
    artist: OneOrMany<SearchArtist>,
}

/// A list that Last.fm may send as a single object when it has one element, or as an empty
/// string when it has none (a leftover of its XML-to-JSON conversion).
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    Many(Vec<T>),
    One(T),
    /// Only a string matches; its content doesn't matter.
    Empty(#[expect(dead_code, reason = "read to match, never used")] String),
}

impl<T> Default for OneOrMany<T> {
    fn default() -> Self {
        OneOrMany::Many(Vec::new())
    }
}

impl<T> OneOrMany<T> {
    fn into_vec(self) -> Vec<T> {
        match self {
            OneOrMany::Many(items) => items,
            OneOrMany::One(item) => vec![item],
            OneOrMany::Empty(_) => Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct SearchArtist {
    name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    mbid: String,
    /// A decimal string (`"1234"`), sometimes a number.
    #[serde(default)]
    listeners: Option<serde_json::Value>,
}

impl SearchArtist {
    /// The candidate, or `None` for an entry without a name or a page.
    fn into_candidate(self) -> Option<Candidate> {
        let name = self.name.trim();
        let url = self.url.trim();
        if name.is_empty() || url.is_empty() {
            return None;
        }
        let listeners = match self.listeners {
            Some(serde_json::Value::String(s)) => s.trim().parse().ok(),
            Some(serde_json::Value::Number(n)) => n.as_u64(),
            _ => None,
        };
        let mbid = self.mbid.trim();
        let links = if mbid.is_empty() {
            Vec::new()
        } else {
            vec![SourceLink {
                source: SourceId::MusicBrainz,
                source_id: mbid.to_owned(),
            }]
        };
        Some(Candidate {
            source: SourceId::LastFm,
            source_id: url.to_owned(),
            name: name.to_owned(),
            url: url.to_owned(),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners,
            links,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_config_respects_the_limits() {
        let config = LastFmConfig::new("https://example.org", Some("k".into()));
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.min_interval, Duration::from_secs(1));
    }

    #[test]
    fn debug_output_hides_the_key() {
        let config = LastFmConfig::new("https://example.org", Some("s3cr3t-k3y".into()));
        let debug = format!("{config:?}");
        assert!(!debug.contains("s3cr3t-k3y"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
        let client = LastFm::new(config).unwrap();
        let debug = format!("{client:?}");
        assert!(!debug.contains("s3cr3t-k3y"), "{debug}");
        assert!(debug.contains("configured: true"), "{debug}");
    }

    #[test]
    fn messages_are_scrubbed_of_the_key() {
        let client =
            LastFm::new(LastFmConfig::new("https://example.org", Some("k3y".into()))).unwrap();
        assert_eq!(
            client.scrub("bad api_key=k3y here".into()),
            "bad api_key=<key> here"
        );
        assert_eq!(client.scrub("nothing".into()), "nothing");
    }

    #[test]
    fn listeners_may_be_a_string_or_a_number() {
        let parse = |json: &str| {
            serde_json::from_str::<SearchArtist>(json)
                .unwrap()
                .into_candidate()
                .unwrap()
                .listeners
        };
        let url = r#""url": "https://www.last.fm/music/X""#;
        assert_eq!(
            parse(&format!(r#"{{"name": "X", {url}, "listeners": "12"}}"#)),
            Some(12)
        );
        assert_eq!(
            parse(&format!(r#"{{"name": "X", {url}, "listeners": 12}}"#)),
            Some(12)
        );
        assert_eq!(
            parse(&format!(r#"{{"name": "X", {url}, "listeners": ""}}"#)),
            None
        );
        assert_eq!(parse(&format!(r#"{{"name": "X", {url}}}"#)), None);
    }

    #[test]
    fn a_single_artist_or_an_empty_string_is_read_as_a_list() {
        let parse = |json: &str| {
            serde_json::from_str::<ArtistMatches>(json)
                .unwrap()
                .artist
                .into_vec()
                .len()
        };
        assert_eq!(parse(r#"{"artist": {"name": "X", "url": "u"}}"#), 1);
        assert_eq!(parse(r#"{"artist": ""}"#), 0);
        assert_eq!(parse(r#"{"artist": []}"#), 0);
        assert_eq!(parse(r#"{}"#), 0);
    }
}
