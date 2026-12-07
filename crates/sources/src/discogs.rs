//! Discogs artist search, with the release count of exact matches (SPEC §3.3).
//!
//! One check costs one search request plus one request per enriched exact match (at most
//! [`MAX_ENRICHED`]), all through one [`Throttle`] at one request per second: Discogs allows 60
//! requests a minute with a token (SPEC §8.2). Every request carries the personal access token
//! (`DISCOGS_TOKEN`) in the `Authorization` header; without a token the search is
//! `Unavailable { NotConfigured }` and nothing is sent.
//!
//! # Search
//!
//! `/database/search?q=<name>&type=artist&per_page=`[`SEARCH_LIMIT`] with the name as typed.
//! Discogs matches it loosely, so near matches come back with the exact ones; all results are
//! returned as candidates and classification in `ubn_core` drops the unrelated ones.
//!
//! Discogs tells artists with the same name apart by a numeric suffix: `Blackbird (2)`,
//! `Blackbird (13)`. The suffix is not part of the name, so it is removed
//! ([`strip_disambiguation`]) before the name becomes [`Candidate::name`] and before the
//! exactness check. The search gives no type, country or years: those stay `None`.
//!
//! Each candidate's `source_id` is the numeric Discogs artist ID (`233658`) and its `url` the
//! public page (`https://www.discogs.com/artist/233658`). The MusicBrainz client links to
//! Discogs artists by the same ID, so `ubn_core::summarize` merges the two.
//!
//! # Enrichment
//!
//! Candidates whose name (without the suffix) has the same normalized key as the query
//! ([`ubn_core::normalize`]) are exact matches. For the first [`MAX_ENRICHED`] of them, in
//! search order, `/artists/<id>/releases?per_page=1` → `pagination.items` → `release_count`.
//! That count is everything Discogs lists under the artist: masters and releases, appearances
//! on other artists' releases included.
//!
//! `has_wiki` stays `None`: the Wikipedia link would need the artist resource (`/artists/<id>`,
//! its `urls`), a second request per match that doubles the cost of a check against the
//! 60/min budget. MusicBrainz already reports Wikipedia/Wikidata for linked artists.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason, normalize};

pub use crate::musicbrainz::user_agent;
use crate::{Source, Throttle};

/// The Discogs API root.
pub const DEFAULT_BASE_URL: &str = "https://api.discogs.com";

/// The most exact matches enriched per search (ADR-5).
pub const MAX_ENRICHED: usize = 5;

/// The most artists asked for in one search.
pub const SEARCH_LIMIT: u32 = 25;

/// How the Discogs client is set up. [`DiscogsConfig::new`] gives the production values; tests
/// change `base_url`, `timeout` and `min_interval`.
///
/// Its `Debug` output hides the token.
#[derive(Clone)]
pub struct DiscogsConfig {
    /// The API root, without a trailing slash: [`DEFAULT_BASE_URL`], or a mock server's URL in
    /// tests.
    pub base_url: String,
    /// The personal access token (`DISCOGS_TOKEN`). `None` or blank: the source is not
    /// configured and every search is `Unavailable { NotConfigured }`.
    pub token: Option<String>,
    /// A URL where Discogs can reach the operator (`CONTACT_URL`). It goes into the
    /// User-Agent, which Discogs requires to be descriptive.
    pub contact_url: String,
    /// How long one request may take, response body included, before the search is
    /// `Unavailable { Timeout }`. Default 10 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all searches. Default 1 s, the Discogs
    /// limit of 60 a minute: only tests lower it.
    pub min_interval: Duration,
}

impl DiscogsConfig {
    /// The production setup: the real API, a 10 s timeout and one request per second.
    pub fn new(contact_url: impl Into<String>, token: Option<String>) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            token,
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(10),
            min_interval: Duration::from_secs(1),
        }
    }
}

impl fmt::Debug for DiscogsConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscogsConfig")
            .field("base_url", &self.base_url)
            .field("token", &self.token.as_ref().map(|_| Redacted))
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

/// The Discogs [`Source`]. Cheap to clone; clones share the HTTP connection pool and the
/// throttle, so the server creates one and every search goes through the same 1/s queue.
///
/// Its `Debug` output hides the token.
#[derive(Clone)]
pub struct Discogs {
    http: reqwest::Client,
    base_url: String,
    timeout: Duration,
    throttle: Throttle,
    /// The `Authorization` header value (marked sensitive), or why there is none.
    auth: Result<HeaderValue, &'static str>,
}

impl fmt::Debug for Discogs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Discogs")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("throttle", &self.throttle)
            .field("configured", &self.auth.is_ok())
            .finish_non_exhaustive()
    }
}

impl Discogs {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization). A
    /// missing or unusable token is not an error here: searches report it.
    pub fn new(config: DiscogsConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        let auth = match config.token.as_deref().map(str::trim) {
            None | Some("") => Err("DISCOGS_TOKEN is not set"),
            Some(token) => HeaderValue::from_str(&format!("Discogs token={token}"))
                .map(|mut value| {
                    value.set_sensitive(true);
                    value
                })
                .map_err(|_| "DISCOGS_TOKEN contains characters that can't be sent"),
        };
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
            auth,
        })
    }

    async fn try_search(&self, name: &BandName) -> Result<Vec<Candidate>, Failure> {
        let auth = self.auth.as_ref().map_err(|message| Failure {
            reason: UnavailableReason::NotConfigured,
            message: (*message).to_owned(),
        })?;
        let limit = SEARCH_LIMIT.to_string();
        let found: SearchResponse = self
            .get(
                auth,
                "database/search",
                &[
                    ("q", name.as_str()),
                    ("type", "artist"),
                    ("per_page", &limit),
                ],
            )
            .await?;
        let mut candidates: Vec<Candidate> = found
            .results
            .into_iter()
            // The search asks for artists only; skip anything else it might mix in.
            .filter(|r| r.kind.as_deref().is_none_or(|kind| kind == "artist"))
            .map(SearchResult::into_candidate)
            .collect();

        let key = name.normalized().key();
        let exact = candidates
            .iter_mut()
            .filter(|c| normalize(&c.name).is_some_and(|n| n.key() == key))
            .take(MAX_ENRICHED);
        for candidate in exact {
            let releases: ArtistReleases = self
                .get(
                    auth,
                    &format!("artists/{}/releases", candidate.source_id),
                    &[("per_page", "1")],
                )
                .await?;
            candidate.release_count = Some(releases.pagination.items);
        }
        Ok(candidates)
    }

    /// One throttled, authorized GET of `<base_url>/<path>?<query>`, decoded from JSON.
    async fn get<T: DeserializeOwned>(
        &self,
        auth: &HeaderValue,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, Failure> {
        self.throttle.acquire().await;
        let url = format!("{}/{path}", self.base_url);
        let response = self
            .http
            .get(&url)
            .header(AUTHORIZATION, auth.clone())
            .query(query)
            .send()
            .await
            .map_err(|e| self.request_failure(&e))?;
        let status = response.status();
        if let Some(remaining) = response.headers().get("x-discogs-ratelimit-remaining") {
            tracing::debug!(?remaining, "Discogs rate limit remaining");
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure {
                reason: UnavailableReason::RateLimited,
                message: "Discogs is rate limiting us (HTTP 429)".to_owned(),
            });
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: "Discogs rejected the token (HTTP 401)".to_owned(),
            });
        }
        if !status.is_success() {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!("Discogs answered HTTP {}", status.as_u16()),
            });
        }
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(&e))?;
        serde_json::from_slice(&body).map_err(|e| Failure {
            reason: UnavailableReason::Error,
            message: format!("Discogs sent a response we can't read: {e}"),
        })
    }

    fn request_failure(&self, error: &reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure {
                reason: UnavailableReason::Timeout,
                message: format!("Discogs didn't answer within {:?}", self.timeout),
            }
        } else {
            // The token is in a header, never in the URL, so the error can't contain it.
            Failure {
                reason: UnavailableReason::Error,
                message: format!("Discogs request failed: {error}"),
            }
        }
    }
}

#[async_trait]
impl Source for Discogs {
    fn id(&self) -> SourceId {
        SourceId::Discogs
    }

    fn is_configured(&self) -> bool {
        self.auth.is_ok()
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        match self.try_search(name).await {
            Ok(candidates) => SourceOutcome::Available { candidates },
            Err(Failure { reason, message }) => {
                tracing::warn!(name = name.as_str(), ?reason, %message, "Discogs unavailable");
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

/// The artist name without Discogs' disambiguation suffix: `Blackbird (13)` → `Blackbird`.
///
/// Only a trailing ` (<digits>)` is removed; other parentheses are part of the name
/// (`Blackbird (UK)`, `(Hed) P.E.`).
pub fn strip_disambiguation(name: &str) -> &str {
    let Some(rest) = name.strip_suffix(')') else {
        return name;
    };
    let Some((base, digits)) = rest.rsplit_once(" (") else {
        return name;
    };
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && !base.trim().is_empty() {
        base.trim_end()
    } else {
        name
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    id: u64,
    title: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl SearchResult {
    fn into_candidate(self) -> Candidate {
        Candidate {
            source: SourceId::Discogs,
            source_id: self.id.to_string(),
            name: strip_disambiguation(&self.title).to_owned(),
            url: format!("https://www.discogs.com/artist/{}", self.id),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners: None,
            links: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct ArtistReleases {
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    items: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numeric_suffix_is_stripped() {
        assert_eq!(strip_disambiguation("Blackbird (2)"), "Blackbird");
        assert_eq!(strip_disambiguation("Blackbird (13)"), "Blackbird");
        assert_eq!(
            strip_disambiguation("The Black Bird (104)"),
            "The Black Bird"
        );
    }

    #[test]
    fn other_parentheses_stay() {
        assert_eq!(strip_disambiguation("Blackbird"), "Blackbird");
        assert_eq!(strip_disambiguation("Blackbird (UK)"), "Blackbird (UK)");
        assert_eq!(strip_disambiguation("(Hed) P.E."), "(Hed) P.E.");
        assert_eq!(
            strip_disambiguation("Blackbird (2) Live"),
            "Blackbird (2) Live"
        );
        assert_eq!(strip_disambiguation("Blackbird ()"), "Blackbird ()");
        assert_eq!(strip_disambiguation("Blackbird(2)"), "Blackbird(2)");
        // Nothing would be left of the name.
        assert_eq!(strip_disambiguation(" (2)"), " (2)");
        assert_eq!(strip_disambiguation("(2)"), "(2)");
    }

    #[test]
    fn production_config_respects_the_limits() {
        let config = DiscogsConfig::new("https://example.org", Some("t".into()));
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.min_interval, Duration::from_secs(1));
    }

    #[test]
    fn debug_output_hides_the_token() {
        let config = DiscogsConfig::new("https://example.org", Some("s3cr3t-t0ken".into()));
        let debug = format!("{config:?}");
        assert!(!debug.contains("s3cr3t-t0ken"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
        let client = Discogs::new(config).unwrap();
        let debug = format!("{client:?}");
        assert!(!debug.contains("s3cr3t-t0ken"), "{debug}");
        assert!(debug.contains("configured: true"), "{debug}");
    }
}
