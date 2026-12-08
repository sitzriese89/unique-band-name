//! Deezer artist search, with each artist's fan count (SPEC §3.8, ADR-17).
//!
//! One check costs one request: Deezer's `search/artist` gives IDs, names, page links and fan
//! counts together, so there is no enrichment. The public API needs no key, but Deezer grants
//! API access only to applications it approves (ADR-20), so the source is off unless the
//! operator turns it on ([`DeezerConfig::enabled`], `DEEZER_ENABLED`). Off, it reports itself
//! not configured and every search is `Unavailable { NotConfigured }` without a request.
//! Requests go through one [`Throttle`], by default one request per
//! [`DEFAULT_MIN_INTERVAL`]: Deezer publishes no limit in its open documentation; the commonly
//! reported one is 50 requests per 5 seconds, and the client stays well under it (SPEC §8.2).
//!
//! # Search
//!
//! `/search/artist?q=<name>&limit=`[`SEARCH_LIMIT`] with the name as typed. Deezer matches
//! loosely (a search for Motörhead also returns Metallica), so all results are returned as
//! candidates and classification in `ubn_core` drops the unrelated ones.
//!
//! Each candidate's `source_id` is the Deezer artist ID as a string (`"2996"`) and its `url`
//! the artist's Deezer page (`link`, or `https://www.deezer.com/artist/<id>` when it is
//! missing). `followers` is Deezer's fan count (`nb_fan`); Spotify's `popularity`, Last.fm's
//! `listeners`, type, country, years, release count and wiki presence stay `None`. Deezer
//! gives no IDs from other sources, so a Deezer artist is not linked to the same artist
//! elsewhere.
//!
//! # Errors
//!
//! Deezer reports errors as a JSON body `{"error": {"type": …, "message": …, "code": …}}`,
//! usually with HTTP 200. Code 4 (`QUOTA`, too many requests) and HTTP 429 are `RateLimited`;
//! every other code is an `Error` with Deezer's type and message. Nothing is retried.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason};

pub use crate::musicbrainz::user_agent;
use crate::{Source, Throttle};

/// The Deezer API root.
pub const DEFAULT_BASE_URL: &str = "https://api.deezer.com";

/// The most artists asked for in one search (Deezer's default is 25 too, made explicit).
pub const SEARCH_LIMIT: u32 = 25;

/// The production minimum time between two requests: at most 20 in 5 s, under half the
/// reported limit of 50 per 5 s.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(250);

/// Deezer's error code for "quota exceeded" (`QUOTA`): too many requests.
pub const ERROR_QUOTA: u32 = 4;

/// How the Deezer client is set up. [`DeezerConfig::new`] gives the production values; tests
/// change `base_url`, `timeout` and `min_interval`.
#[derive(Debug, Clone)]
pub struct DeezerConfig {
    /// The API root, without a trailing slash: [`DEFAULT_BASE_URL`], or a mock server's URL in
    /// tests. Searches go to `<base_url>/search/artist`.
    pub base_url: String,
    /// A URL where Deezer can reach the operator (`CONTACT_URL`). It goes into the User-Agent,
    /// so Deezer can tell who sends the requests.
    pub contact_url: String,
    /// How long one request may take, response body included, before the search is
    /// `Unavailable { Timeout }`. Default 10 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all searches. Default
    /// [`DEFAULT_MIN_INTERVAL`]: only tests lower it.
    pub min_interval: Duration,
    /// Whether the source is on (`DEEZER_ENABLED`). Off: [`Source::is_configured`] is false
    /// and every search is `Unavailable { NotConfigured }`, with nothing sent (ADR-20).
    pub enabled: bool,
}

impl DeezerConfig {
    /// The production setup: the real API, a 10 s timeout and one request per 250 ms; on
    /// only if `enabled`.
    pub fn new(contact_url: impl Into<String>, enabled: bool) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(10),
            min_interval: DEFAULT_MIN_INTERVAL,
            enabled,
        }
    }
}

/// The Deezer [`Source`]. Cheap to clone; clones share the HTTP connection pool and the
/// throttle, so the server creates one and every search goes through the same queue.
#[derive(Debug, Clone)]
pub struct Deezer {
    http: reqwest::Client,
    base_url: String,
    timeout: Duration,
    throttle: Throttle,
    enabled: bool,
}

impl Deezer {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: DeezerConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
            enabled: config.enabled,
        })
    }

    async fn try_search(&self, name: &BandName) -> Result<Vec<Candidate>, Failure> {
        self.throttle.acquire().await;
        let limit = SEARCH_LIMIT.to_string();
        let response = self
            .http
            .get(format!("{}/search/artist", self.base_url))
            .query(&[("q", name.as_str()), ("limit", &limit)])
            .send()
            .await
            .map_err(|e| self.request_failure(e))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(e))?;
        // Deezer explains most failures in the body, usually with HTTP 200.
        if let Ok(ErrorAnswer { error }) = serde_json::from_slice::<ErrorAnswer>(&body) {
            return Err(error.into_failure(status));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure {
                reason: UnavailableReason::RateLimited,
                message: "Deezer is rate limiting us (HTTP 429)".to_owned(),
            });
        }
        if !status.is_success() {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!("Deezer answered HTTP {}", status.as_u16()),
            });
        }
        let found: SearchResponse = serde_json::from_slice(&body).map_err(|e| Failure {
            reason: UnavailableReason::Error,
            message: format!("Deezer sent a response we can't read: {e}"),
        })?;
        Ok(found
            .data
            .into_iter()
            .filter_map(SearchArtist::into_candidate)
            .collect())
    }

    fn request_failure(&self, error: reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure {
                reason: UnavailableReason::Timeout,
                message: format!("Deezer didn't answer within {:?}", self.timeout),
            }
        } else {
            Failure {
                reason: UnavailableReason::Error,
                message: format!("Deezer request failed: {error}"),
            }
        }
    }
}

#[async_trait]
impl Source for Deezer {
    fn id(&self) -> SourceId {
        SourceId::Deezer
    }

    fn is_configured(&self) -> bool {
        self.enabled
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        if !self.enabled {
            return SourceOutcome::Unavailable {
                reason: UnavailableReason::NotConfigured,
                message: "Deezer is off on this server (DEEZER_ENABLED is not set)".to_owned(),
            };
        }
        match self.try_search(name).await {
            Ok(candidates) => SourceOutcome::Available { candidates },
            Err(Failure { reason, message }) => {
                tracing::warn!(name = name.as_str(), ?reason, %message, "Deezer unavailable");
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

/// Deezer's error answer: `{"error": {"type": "Exception", "message": "Quota limit exceeded",
/// "code": 4}}`.
#[derive(Deserialize)]
struct ErrorAnswer {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    code: Option<u32>,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    message: String,
}

impl ErrorBody {
    fn into_failure(self, status: StatusCode) -> Failure {
        let rate_limited =
            self.code == Some(ERROR_QUOTA) || status == StatusCode::TOO_MANY_REQUESTS;
        let (reason, what) = if rate_limited {
            (UnavailableReason::RateLimited, "is rate limiting us")
        } else {
            (UnavailableReason::Error, "answered with an error")
        };
        let code = self
            .code
            .map_or_else(|| "no code".to_owned(), |c| format!("error {c}"));
        let detail = [self.kind.trim(), self.message.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(": ");
        let mut message = format!("Deezer {what} ({code}, HTTP {})", status.as_u16());
        if !detail.is_empty() {
            message.push_str(": ");
            message.push_str(&detail);
        }
        Failure { reason, message }
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    data: Vec<SearchArtist>,
}

#[derive(Deserialize)]
struct SearchArtist {
    id: Option<u64>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    nb_fan: Option<u64>,
}

impl SearchArtist {
    /// The candidate, or `None` for an entry without an ID or a name.
    fn into_candidate(self) -> Option<Candidate> {
        let id = self.id?;
        let name = self.name.trim();
        if name.is_empty() {
            return None;
        }
        let link = self.link.trim();
        let url = if link.is_empty() {
            format!("https://www.deezer.com/artist/{id}")
        } else {
            link.to_owned()
        };
        Some(Candidate {
            source: SourceId::Deezer,
            source_id: id.to_string(),
            name: name.to_owned(),
            url,
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: self.nb_fan,
            popularity: None,
            listeners: None,
            links: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_config_respects_the_limits() {
        let config = DeezerConfig::new("https://example.org", true);
        assert!(config.enabled);
        assert!(!DeezerConfig::new("https://example.org", false).enabled);
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.min_interval, Duration::from_millis(250));
        // At most 20 requests in Deezer's reported 5 s window of 50.
        assert!(Duration::from_secs(5).as_millis() / config.min_interval.as_millis() <= 20);
    }

    #[test]
    fn entries_without_an_id_or_a_name_are_skipped() {
        let parse = |json: &str| {
            serde_json::from_str::<SearchArtist>(json)
                .unwrap()
                .into_candidate()
        };
        assert!(parse(r#"{"name": "X"}"#).is_none());
        assert!(parse(r#"{"id": 1, "name": " "}"#).is_none());
        let bare = parse(r#"{"id": 7, "name": "X"}"#).unwrap();
        assert_eq!(bare.url, "https://www.deezer.com/artist/7");
        assert_eq!(bare.followers, None);
    }
}
