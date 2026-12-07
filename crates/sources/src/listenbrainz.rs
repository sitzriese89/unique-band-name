//! ListenBrainz listener counts for MusicBrainz artists (SPEC §3.7, ADR-16).
//!
//! ListenBrainz (run by MetaBrainz, like MusicBrainz) knows how many people listened to an
//! artist, by MusicBrainz ID, and needs no key. It is not a [`Source`](crate::Source): it
//! can't search by name, it only adds numbers to the MusicBrainz candidates a search found.
//! So it is a client of its own with one batch method, [`ListenBrainz::popularity`], which the
//! server calls after the MusicBrainz search (ADR-16). [`ListenBrainz::fill_listeners`] and
//! [`set_listeners`] put the counts into those candidates' `listeners`.
//!
//! # Request
//!
//! `POST /1/popularity/artist` with `{"artist_mbids": [...]}`, at most [`MAX_BATCH`] IDs per
//! request (more are split into several requests). The answer has one entry per ID, in order:
//! `{"artist_mbid", "total_listen_count", "total_user_count"}`, both counts `null` for an
//! artist ListenBrainz has no data on. Such an artist is left out of the result: no data, not
//! an error. `total_user_count` (unique listeners) is what goes into `Candidate::listeners`.
//!
//! ListenBrainz refuses the whole batch (`400`) if one ID is not a valid MBID, so IDs that
//! don't have the shape of one are dropped before sending, and duplicates are sent once.
//! An empty list sends nothing.
//!
//! # Failures
//!
//! A failure is a [`ListenBrainzError`] with an [`UnavailableReason`] and a message, and is
//! logged here. It is never a reason to drop the MusicBrainz result: the caller keeps the
//! candidates and their `listeners` simply stay `None`. Nothing is retried, except once after
//! a short `429` (below).
//!
//! # Rate limiting
//!
//! ListenBrainz asks every client never to make more than one call per second, and sends its
//! limit with every answer: `X-RateLimit-Remaining` and `X-RateLimit-Reset-In` (seconds until
//! the window resets). Requests go through their own [`Throttle`] at one per second (not the
//! MusicBrainz one: it is another host with its own limits). When an answer says no requests
//! remain, or is a `429`, the client sends nothing until the window resets (`Reset-In`, else
//! `Retry-After`, else [`DEFAULT_RESET`]), for every call and clone: a call that comes in
//! meanwhile waits if the rest of the wait is at most `max_wait` (2 s), and fails with
//! `RateLimited` straight away if it is longer. The call that got the `429` retries once, on
//! the same terms.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use tokio::time::Instant;
use ubn_core::{Candidate, SourceId, UnavailableReason};

use crate::Throttle;
use crate::musicbrainz::parse_retry_after;
pub use crate::musicbrainz::user_agent;

/// The ListenBrainz API root.
pub const DEFAULT_BASE_URL: &str = "https://api.listenbrainz.org";

/// The most MBIDs sent in one request. ListenBrainz caps a request at its `MAX_ITEMS_PER_GET`;
/// a MusicBrainz search has at most 25 candidates, so one request is the rule.
pub const MAX_BATCH: usize = 100;

/// How long to hold back after a `429` that says nothing about when to come back: the length
/// of ListenBrainz's rate-limit window.
pub const DEFAULT_RESET: Duration = Duration::from_secs(10);

/// How the ListenBrainz client is set up. [`ListenBrainzConfig::new`] gives the production
/// values; tests change `base_url`, `timeout`, `min_interval` and `max_wait`.
#[derive(Debug, Clone)]
pub struct ListenBrainzConfig {
    /// The API root, without a trailing slash: [`DEFAULT_BASE_URL`], or a mock server's URL in
    /// tests. Requests go to `<base_url>/1/popularity/artist`.
    pub base_url: String,
    /// A URL where MetaBrainz can reach the operator (`CONTACT_URL`), for the User-Agent.
    pub contact_url: String,
    /// How long one request may take, response body included. Default 5 s: the counts are an
    /// extra, and a check waits for them.
    pub timeout: Duration,
    /// The minimum time between two requests, across all calls. Default 1 s, as ListenBrainz
    /// asks: only tests lower it.
    pub min_interval: Duration,
    /// The longest a call waits for ListenBrainz's rate-limit window to reset; with a longer
    /// wait it fails with `RateLimited` at once. Default 2 s.
    pub max_wait: Duration,
}

impl ListenBrainzConfig {
    /// The production setup: the real API, a 5 s timeout, one request per second, and waits
    /// of up to 2 s for the rate-limit window.
    pub fn new(contact_url: impl Into<String>) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(5),
            min_interval: Duration::from_secs(1),
            max_wait: Duration::from_secs(2),
        }
    }
}

/// What ListenBrainz knows of one artist's popularity. At least one of the two is `Some`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistPopularity {
    /// Unique listeners (`total_user_count`): what goes into `Candidate::listeners`.
    pub listeners: Option<u64>,
    /// Listens in all (`total_listen_count`).
    pub listens: Option<u64>,
}

/// Why ListenBrainz gave no counts. The MusicBrainz result stays as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenBrainzError {
    /// What went wrong, in the terms of an unavailable source.
    pub reason: UnavailableReason,
    /// For logs.
    pub message: String,
}

impl fmt::Display for ListenBrainzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ListenBrainzError {}

/// The ListenBrainz client. Cheap to clone; clones share the HTTP connection pool, the
/// throttle and any rate-limit wait, so the server creates one.
#[derive(Debug, Clone)]
pub struct ListenBrainz {
    http: reqwest::Client,
    base_url: String,
    timeout: Duration,
    throttle: Throttle,
    max_wait: Duration,
    /// No request before this time: the rate-limit window is used up.
    blocked_until: Arc<Mutex<Option<Instant>>>,
}

impl ListenBrainz {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: ListenBrainzConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
            max_wait: config.max_wait,
            blocked_until: Arc::new(Mutex::new(None)),
        })
    }

    /// The popularity of the artists with these MusicBrainz IDs, keyed by MBID in lower case.
    /// Artists ListenBrainz has no data on are not in the map; neither are IDs that aren't
    /// MBIDs. Failures are logged and returned. See the [module docs](self).
    pub async fn popularity<'a>(
        &self,
        mbids: impl IntoIterator<Item = &'a str>,
    ) -> Result<HashMap<String, ArtistPopularity>, ListenBrainzError> {
        let mbids = valid_mbids(mbids);
        let mut found = HashMap::new();
        for batch in mbids.chunks(MAX_BATCH) {
            match self.request(batch).await {
                Ok(entries) => found.extend(entries),
                Err(error) => {
                    tracing::warn!(
                        artists = mbids.len(),
                        reason = ?error.reason,
                        message = %error.message,
                        "ListenBrainz unavailable, no listener counts"
                    );
                    return Err(error);
                }
            }
        }
        Ok(found)
    }

    /// Asks for the listener counts of the MusicBrainz candidates among `candidates` and sets
    /// their `listeners` ([`set_listeners`]). On failure they are left as they were.
    pub async fn fill_listeners(
        &self,
        candidates: &mut [Candidate],
    ) -> Result<(), ListenBrainzError> {
        let counts = self
            .popularity(
                candidates
                    .iter()
                    .filter(|c| c.source == SourceId::MusicBrainz)
                    .map(|c| c.source_id.as_str()),
            )
            .await?;
        set_listeners(candidates, &counts);
        Ok(())
    }

    /// One batch, with at most one retry after a short `429`.
    async fn request(
        &self,
        mbids: &[String],
    ) -> Result<Vec<(String, ArtistPopularity)>, ListenBrainzError> {
        let url = format!("{}/1/popularity/artist", self.base_url);
        let body = serde_json::json!({ "artist_mbids": mbids });
        let mut retried = false;
        let response = loop {
            self.wait_for_window().await?;
            self.throttle.acquire().await;
            let response = self
                .http
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| self.request_failure(&e))?;
            let reset = reset_in(response.headers());
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS {
                let wait = reset.unwrap_or(DEFAULT_RESET);
                self.block_for(wait);
                if retried || wait > self.max_wait {
                    return Err(rate_limited(wait));
                }
                tracing::info!(?wait, "ListenBrainz rate limited, retrying");
                retried = true;
                continue;
            }
            if remaining(response.headers()) == Some(0) {
                self.block_for(reset.unwrap_or(DEFAULT_RESET));
            }
            break response;
        };
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(&e))?;
        if !status.is_success() {
            let detail = serde_json::from_slice::<ErrorBody>(&bytes)
                .map(|b| b.error.trim().to_owned())
                .unwrap_or_default();
            let message = if detail.is_empty() {
                format!("ListenBrainz answered HTTP {}", status.as_u16())
            } else {
                format!("ListenBrainz answered HTTP {}: {detail}", status.as_u16())
            };
            return Err(ListenBrainzError {
                reason: UnavailableReason::Error,
                message,
            });
        }
        let entries: Vec<Entry> =
            serde_json::from_slice(&bytes).map_err(|e| ListenBrainzError {
                reason: UnavailableReason::Error,
                message: format!("ListenBrainz sent a response we can't read: {e}"),
            })?;
        Ok(entries.into_iter().filter_map(Entry::into_pair).collect())
    }

    /// Waits out the rest of a used-up rate-limit window if it is short enough; fails if not.
    async fn wait_for_window(&self) -> Result<(), ListenBrainzError> {
        let until = *self
            .blocked_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(until) = until else {
            return Ok(());
        };
        let rest = until.saturating_duration_since(Instant::now());
        if rest > self.max_wait {
            return Err(rate_limited(rest));
        }
        tokio::time::sleep_until(until).await;
        Ok(())
    }

    /// Sends nothing to the API for `wait`, from now.
    fn block_for(&self, wait: Duration) {
        let until = Instant::now() + wait;
        let mut blocked = self
            .blocked_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if blocked.is_none_or(|current| current < until) {
            *blocked = Some(until);
        }
    }

    fn request_failure(&self, error: &reqwest::Error) -> ListenBrainzError {
        if error.is_timeout() {
            ListenBrainzError {
                reason: UnavailableReason::Timeout,
                message: format!("ListenBrainz didn't answer within {:?}", self.timeout),
            }
        } else {
            ListenBrainzError {
                reason: UnavailableReason::Error,
                message: format!("ListenBrainz request failed: {error}"),
            }
        }
    }
}

/// Listener counts by MusicBrainz ID: what the server needs of ListenBrainz (ADR-16, ADR-18).
///
/// [`ListenBrainz`] implements it; server tests inject fakes, as they do for
/// [`Source`](crate::Source)s. Like [`ListenBrainz::popularity`], it returns the artists it
/// has data on, keyed by MBID in lower case, or why it couldn't answer (already logged).
#[async_trait::async_trait]
pub trait ListenerCounts: Send + Sync {
    /// The popularity of the artists with these MusicBrainz IDs.
    async fn listener_counts(
        &self,
        mbids: &[String],
    ) -> Result<HashMap<String, ArtistPopularity>, ListenBrainzError>;
}

#[async_trait::async_trait]
impl ListenerCounts for ListenBrainz {
    async fn listener_counts(
        &self,
        mbids: &[String],
    ) -> Result<HashMap<String, ArtistPopularity>, ListenBrainzError> {
        self.popularity(mbids.iter().map(String::as_str)).await
    }
}

/// Sets `listeners` on every MusicBrainz candidate that `counts` (from
/// [`ListenBrainz::popularity`]) has a listener count for. Other candidates, and MusicBrainz
/// candidates without a count, are left as they were.
pub fn set_listeners(candidates: &mut [Candidate], counts: &HashMap<String, ArtistPopularity>) {
    for candidate in candidates
        .iter_mut()
        .filter(|c| c.source == SourceId::MusicBrainz)
    {
        let key = candidate.source_id.to_ascii_lowercase();
        if let Some(listeners) = counts.get(&key).and_then(|p| p.listeners) {
            candidate.listeners = Some(listeners);
        }
    }
}

/// The IDs that have the shape of an MBID, in lower case, each once, in their order.
fn valid_mbids<'a>(mbids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    mbids
        .into_iter()
        .map(|id| id.trim().to_ascii_lowercase())
        .filter(|id| is_mbid(id))
        .filter(|id| seen.insert(id.clone()))
        .collect()
}

/// Whether `id` is a UUID in its usual form (`8-4-4-4-12` hex digits), as MBIDs are.
fn is_mbid(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// `X-RateLimit-Remaining`: requests left in the current window.
fn remaining(headers: &HeaderMap) -> Option<u64> {
    header_u64(headers, "x-ratelimit-remaining")
}

/// How long until the rate-limit window resets: `X-RateLimit-Reset-In`, else `Retry-After`.
fn reset_in(headers: &HeaderMap) -> Option<Duration> {
    header_u64(headers, "x-ratelimit-reset-in")
        .map(Duration::from_secs)
        .or_else(|| {
            let value = headers.get(RETRY_AFTER)?.to_str().ok()?;
            parse_retry_after(value, SystemTime::now())
        })
}

fn rate_limited(wait: Duration) -> ListenBrainzError {
    ListenBrainzError {
        reason: UnavailableReason::RateLimited,
        message: format!(
            "ListenBrainz is rate limiting us (retry in {} s)",
            wait.as_secs().max(1)
        ),
    }
}

/// ListenBrainz's error answer: `{"code": 400, "error": "…"}`.
#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    error: String,
}

/// One artist in the answer.
#[derive(Deserialize)]
struct Entry {
    artist_mbid: String,
    #[serde(default)]
    total_listen_count: Option<u64>,
    #[serde(default)]
    total_user_count: Option<u64>,
}

impl Entry {
    /// The artist's MBID and counts, or `None` when ListenBrainz has no data on it.
    fn into_pair(self) -> Option<(String, ArtistPopularity)> {
        if self.total_listen_count.is_none() && self.total_user_count.is_none() {
            return None;
        }
        Some((
            self.artist_mbid.trim().to_ascii_lowercase(),
            ArtistPopularity {
                listeners: self.total_user_count,
                listens: self.total_listen_count,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_config_respects_the_limits() {
        let config = ListenBrainzConfig::new("https://example.org");
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.min_interval, Duration::from_secs(1));
        assert_eq!(config.timeout, Duration::from_secs(5));
        assert_eq!(config.max_wait, Duration::from_secs(2));
    }

    #[test]
    fn only_mbid_shaped_ids_are_sent_each_once() {
        let ids = valid_mbids([
            "57961A97-3796-4bf7-9f02-a985a8979ae9",
            "57961a97-3796-4bf7-9f02-a985a8979ae9",
            "not-an-mbid",
            "",
            "57961a97x3796-4bf7-9f02-a985a8979ae9",
            "57961a97-3796-4bf7-9f02-a985a8979aeg",
            " dd98a978-4829-498d-a256-03e7c54beadd ",
        ]);
        assert_eq!(
            ids,
            [
                "57961a97-3796-4bf7-9f02-a985a8979ae9",
                "dd98a978-4829-498d-a256-03e7c54beadd"
            ]
        );
    }

    #[test]
    fn an_artist_without_data_is_left_out() {
        let parse = |json: &str| serde_json::from_str::<Entry>(json).unwrap().into_pair();
        assert_eq!(
            parse(r#"{"artist_mbid": "A", "total_listen_count": null, "total_user_count": null}"#),
            None
        );
        assert_eq!(
            parse(r#"{"artist_mbid": "A", "total_listen_count": 5, "total_user_count": null}"#),
            Some((
                "a".to_owned(),
                ArtistPopularity {
                    listeners: None,
                    listens: Some(5)
                }
            ))
        );
    }
}
