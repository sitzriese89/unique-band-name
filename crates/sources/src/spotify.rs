//! Spotify artist search, for followers and popularity (SPEC §3.5, ADR-14).
//!
//! One check costs one search request, plus a token request when the cached access token has
//! run out (about once an hour). Both go through one [`Throttle`], by default one request per
//! [`DEFAULT_MIN_INTERVAL`]: Spotify publishes no fixed limit, only a rolling 30-second window
//! (SPEC §8.2).
//!
//! # Authorization
//!
//! The client-credentials flow: `POST <accounts>/api/token` with `grant_type=client_credentials`
//! and the client ID and secret (`SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET`) as HTTP Basic
//! credentials gives a bearer token valid for `expires_in` seconds (an hour). The token is cached
//! in the client and shared by its clones, so concurrent searches fetch it once. It is renewed
//! `token_refresh_margin` (60 s) before it expires, and once more when the API answers 401 to
//! it (revoked or expired early). Without both credentials the source is not configured: every
//! search is `Unavailable { NotConfigured }` and nothing is sent.
//!
//! # Search
//!
//! `/search?q=<name>&type=artist&limit=`[`SEARCH_LIMIT`] with the name as typed. Spotify matches
//! it loosely, so near matches come back with the exact ones; all results are returned as
//! candidates and classification in `ubn_core` drops the unrelated ones. The search already
//! carries each artist's `followers.total` and `popularity` (0–100), so there is no enrichment
//! step and every candidate gets them. Each candidate's `source_id` is the Spotify artist ID and
//! its `url` the public page (`https://open.spotify.com/artist/<id>`). Spotify gives no type,
//! country, years or release count: those stay `None`.
//!
//! Apps in Spotify's *development mode* created since February 2026 get artists without
//! `followers` and `popularity` (an app with extended quota still gets them). The client takes
//! them as missing: the candidates are still returned, with `followers` and `popularity`
//! `None`. The search limit is 10, the most such apps may ask for.
//!
//! # Rate limiting
//!
//! A 429 carries `Retry-After` (seconds). The client then sends nothing to the API until that
//! time has passed, for every search and clone: a search that comes in meanwhile waits if the
//! rest of the wait is at most `max_retry_after` (5 s), and is `Unavailable { RateLimited }`
//! straight away if it is longer. The search that got the 429 retries once, on the same terms.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue, RETRY_AFTER};
use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::time::Instant;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason};

use crate::musicbrainz::parse_retry_after;
use crate::{Source, Throttle};

/// The Spotify accounts service root, where tokens come from.
pub const DEFAULT_ACCOUNTS_URL: &str = "https://accounts.spotify.com";

/// The Spotify Web API root.
pub const DEFAULT_API_URL: &str = "https://api.spotify.com/v1";

/// The most artists asked for in one search: the maximum for development-mode apps.
pub const SEARCH_LIMIT: u32 = 10;

/// The production minimum time between two requests: at most 120 in Spotify's 30 s window.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(250);

/// How the Spotify client is set up. [`SpotifyConfig::new`] gives the production values; tests
/// change the URLs, `timeout`, `min_interval` and the waits.
///
/// Its `Debug` output hides the client secret.
#[derive(Clone)]
pub struct SpotifyConfig {
    /// The accounts service root, without a trailing slash: [`DEFAULT_ACCOUNTS_URL`], or a mock
    /// server's URL in tests. Tokens come from `<accounts_url>/api/token`.
    pub accounts_url: String,
    /// The Web API root, without a trailing slash: [`DEFAULT_API_URL`], or a mock server's URL
    /// plus `/v1` in tests.
    pub api_url: String,
    /// The app's client ID (`SPOTIFY_CLIENT_ID`). `None` or blank: not configured.
    pub client_id: Option<String>,
    /// The app's client secret (`SPOTIFY_CLIENT_SECRET`). `None` or blank: not configured.
    pub client_secret: Option<String>,
    /// How long one request may take, response body included, before the search is
    /// `Unavailable { Timeout }`. Default 10 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all searches. Default
    /// [`DEFAULT_MIN_INTERVAL`].
    pub min_interval: Duration,
    /// The longest `Retry-After` wait a search sits out; a longer one makes it
    /// `Unavailable { RateLimited }`. Default 5 s.
    pub max_retry_after: Duration,
    /// How long before its expiry an access token is renewed. Default 60 s.
    pub token_refresh_margin: Duration,
}

impl SpotifyConfig {
    /// The production setup: the real services, a 10 s timeout, one request per 250 ms, waits
    /// of up to 5 s for a 429, and tokens renewed a minute before they expire.
    pub fn new(client_id: Option<String>, client_secret: Option<String>) -> Self {
        Self {
            accounts_url: DEFAULT_ACCOUNTS_URL.to_owned(),
            api_url: DEFAULT_API_URL.to_owned(),
            client_id,
            client_secret,
            timeout: Duration::from_secs(10),
            min_interval: DEFAULT_MIN_INTERVAL,
            max_retry_after: Duration::from_secs(5),
            token_refresh_margin: Duration::from_secs(60),
        }
    }
}

impl fmt::Debug for SpotifyConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpotifyConfig")
            .field("accounts_url", &self.accounts_url)
            .field("api_url", &self.api_url)
            .field("client_id", &self.client_id)
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| Redacted),
            )
            .field("timeout", &self.timeout)
            .field("min_interval", &self.min_interval)
            .field("max_retry_after", &self.max_retry_after)
            .field("token_refresh_margin", &self.token_refresh_margin)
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

/// The client ID and secret, both present.
#[derive(Clone)]
struct Credentials {
    id: String,
    secret: String,
}

/// A cached access token.
struct AccessToken {
    /// `Bearer <token>`, marked sensitive.
    header: HeaderValue,
    /// When to stop using it: its expiry minus the refresh margin.
    renew_at: Instant,
}

/// The User-Agent sent to Spotify: `UniqueBandName/<version>`.
fn user_agent() -> String {
    format!("UniqueBandName/{}", env!("CARGO_PKG_VERSION"))
}

/// The Spotify [`Source`]. Cheap to clone; clones share the HTTP connection pool, the throttle,
/// the access token and any `Retry-After` wait, so the server creates one and every search goes
/// through the same queue.
///
/// Its `Debug` output hides the credentials and the token.
#[derive(Clone)]
pub struct Spotify {
    http: reqwest::Client,
    accounts_url: String,
    api_url: String,
    timeout: Duration,
    throttle: Throttle,
    max_retry_after: Duration,
    token_refresh_margin: Duration,
    /// The credentials, or why there are none.
    credentials: Result<Credentials, &'static str>,
    /// The current access token. The lock is held while a new one is fetched, so concurrent
    /// searches wait for that one instead of each fetching their own.
    token: Arc<Mutex<Option<AccessToken>>>,
    /// No API request before this time: the last 429's `Retry-After`.
    blocked_until: Arc<std::sync::Mutex<Option<Instant>>>,
}

impl fmt::Debug for Spotify {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spotify")
            .field("accounts_url", &self.accounts_url)
            .field("api_url", &self.api_url)
            .field("timeout", &self.timeout)
            .field("throttle", &self.throttle)
            .field("configured", &self.credentials.is_ok())
            .finish_non_exhaustive()
    }
}

impl Spotify {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    /// Missing credentials are not an error here: searches report them.
    pub fn new(config: SpotifyConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent())
            .timeout(config.timeout)
            .build()?;
        let present =
            |value: Option<String>| value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let credentials = match (present(config.client_id), present(config.client_secret)) {
            (Some(id), Some(secret)) => Ok(Credentials { id, secret }),
            (None, None) => Err("SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET are not set"),
            (None, Some(_)) => Err("SPOTIFY_CLIENT_ID is not set"),
            (Some(_), None) => Err("SPOTIFY_CLIENT_SECRET is not set"),
        };
        Ok(Self {
            http,
            accounts_url: config.accounts_url.trim_end_matches('/').to_owned(),
            api_url: config.api_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
            max_retry_after: config.max_retry_after,
            token_refresh_margin: config.token_refresh_margin,
            credentials,
            token: Arc::new(Mutex::new(None)),
            blocked_until: Arc::new(std::sync::Mutex::new(None)),
        })
    }

    async fn try_search(&self, name: &BandName) -> Result<Vec<Candidate>, Failure> {
        let credentials = self.credentials.as_ref().map_err(|message| Failure {
            reason: UnavailableReason::NotConfigured,
            message: (*message).to_owned(),
        })?;
        let url = format!("{}/search", self.api_url);
        let limit = SEARCH_LIMIT.to_string();
        let query = [
            ("q", name.as_str()),
            ("type", "artist"),
            ("limit", limit.as_str()),
        ];
        let mut token_renewed = false;
        let mut retried_429 = false;
        let response = loop {
            self.wait_for_retry_after().await?;
            let token = self.token(credentials).await?;
            self.throttle.acquire().await;
            let response = self
                .http
                .get(&url)
                .header(AUTHORIZATION, token.clone())
                .query(&query)
                .send()
                .await
                .map_err(|e| self.request_failure(&e))?;
            match response.status() {
                StatusCode::UNAUTHORIZED if !token_renewed => {
                    tracing::info!("Spotify refused the access token, fetching a new one");
                    self.forget_token(&token).await;
                    token_renewed = true;
                }
                StatusCode::UNAUTHORIZED => {
                    return Err(Failure {
                        reason: UnavailableReason::Error,
                        message: "Spotify refused a new access token (HTTP 401)".to_owned(),
                    });
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    let wait = retry_after(&response);
                    if let Some(wait) = wait {
                        self.block_for(wait);
                    }
                    let retry = !retried_429 && wait.is_some_and(|w| w <= self.max_retry_after);
                    if !retry {
                        return Err(rate_limited(wait));
                    }
                    tracing::info!(?wait, "Spotify rate limited, retrying");
                    retried_429 = true;
                }
                status if !status.is_success() => {
                    return Err(Failure {
                        reason: UnavailableReason::Error,
                        message: format!("Spotify answered HTTP {}", status.as_u16()),
                    });
                }
                _ => break response,
            }
        };
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(&e))?;
        let found: SearchResponse = serde_json::from_slice(&body).map_err(|e| Failure {
            reason: UnavailableReason::Error,
            message: format!("Spotify sent a response we can't read: {e}"),
        })?;
        Ok(found
            .artists
            .items
            .into_iter()
            .flatten()
            .map(SpotifyArtist::into_candidate)
            .collect())
    }

    /// The `Authorization` header for an API request: the cached token, or a new one.
    async fn token(&self, credentials: &Credentials) -> Result<HeaderValue, Failure> {
        let mut cached = self.token.lock().await;
        if let Some(token) = cached.as_ref().filter(|t| Instant::now() < t.renew_at) {
            return Ok(token.header.clone());
        }
        let token = self.fetch_token(credentials).await?;
        let header = token.header.clone();
        *cached = Some(token);
        Ok(header)
    }

    /// Drops the cached token if it is still `used`, so the next request fetches a new one. A
    /// token another search has renewed meanwhile stays.
    async fn forget_token(&self, used: &HeaderValue) {
        let mut cached = self.token.lock().await;
        if cached.as_ref().is_some_and(|t| t.header == used) {
            *cached = None;
        }
    }

    /// One client-credentials token request.
    async fn fetch_token(&self, credentials: &Credentials) -> Result<AccessToken, Failure> {
        self.throttle.acquire().await;
        let response = self
            .http
            .post(format!("{}/api/token", self.accounts_url))
            .basic_auth(&credentials.id, Some(&credentials.secret))
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body("grant_type=client_credentials")
            .send()
            .await
            .map_err(|e| self.request_failure(&e))?;
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(rate_limited(retry_after(&response)));
        }
        if status == StatusCode::BAD_REQUEST || status == StatusCode::UNAUTHORIZED {
            // `invalid_client`: a wrong ID or secret.
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!(
                    "Spotify rejected the client credentials (HTTP {})",
                    status.as_u16()
                ),
            });
        }
        if !status.is_success() {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!("Spotify's token service answered HTTP {}", status.as_u16()),
            });
        }
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(&e))?;
        // No parser details in the message: they could quote the token.
        let unreadable = || Failure {
            reason: UnavailableReason::Error,
            message: "Spotify sent a token response we can't read".to_owned(),
        };
        let token: TokenResponse = serde_json::from_slice(&body).map_err(|_| unreadable())?;
        let mut header = HeaderValue::from_str(&format!("Bearer {}", token.access_token))
            .map_err(|_| unreadable())?;
        header.set_sensitive(true);
        let lifetime = Duration::from_secs(token.expires_in);
        Ok(AccessToken {
            header,
            renew_at: Instant::now() + lifetime.saturating_sub(self.token_refresh_margin),
        })
    }

    /// Waits out the rest of a 429's `Retry-After` if it is short enough; fails if not.
    async fn wait_for_retry_after(&self) -> Result<(), Failure> {
        let until = *self
            .blocked_until
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(until) = until else {
            return Ok(());
        };
        let rest = until.saturating_duration_since(Instant::now());
        if rest > self.max_retry_after {
            return Err(Failure {
                reason: UnavailableReason::RateLimited,
                message: format!(
                    "Spotify is rate limiting us (HTTP 429, retry in {} s)",
                    rest.as_secs().max(1)
                ),
            });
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
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if blocked.is_none_or(|current| current < until) {
            *blocked = Some(until);
        }
    }

    fn request_failure(&self, error: &reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure {
                reason: UnavailableReason::Timeout,
                message: format!("Spotify didn't answer within {:?}", self.timeout),
            }
        } else {
            // Credentials and token are in headers, never in a URL, so the error can't show them.
            Failure {
                reason: UnavailableReason::Error,
                message: format!("Spotify request failed: {error}"),
            }
        }
    }
}

/// The wait a response's `Retry-After` header asks for, if it has a readable one.
fn retry_after(response: &reqwest::Response) -> Option<Duration> {
    response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| parse_retry_after(value, SystemTime::now()))
}

fn rate_limited(wait: Option<Duration>) -> Failure {
    let message = match wait {
        Some(wait) => format!(
            "Spotify is rate limiting us (HTTP 429, retry in {} s)",
            wait.as_secs().max(1)
        ),
        None => "Spotify is rate limiting us (HTTP 429)".to_owned(),
    };
    Failure {
        reason: UnavailableReason::RateLimited,
        message,
    }
}

#[async_trait]
impl Source for Spotify {
    fn id(&self) -> SourceId {
        SourceId::Spotify
    }

    fn is_configured(&self) -> bool {
        self.credentials.is_ok()
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        match self.try_search(name).await {
            Ok(candidates) => SourceOutcome::Available { candidates },
            Err(Failure { reason, message }) => {
                tracing::warn!(name = name.as_str(), ?reason, %message, "Spotify unavailable");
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

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Deserialize)]
struct SearchResponse {
    artists: Paging,
}

#[derive(Deserialize)]
struct Paging {
    /// Spotify documents `null` entries in search results; they are skipped.
    #[serde(default)]
    items: Vec<Option<SpotifyArtist>>,
}

#[derive(Deserialize)]
struct SpotifyArtist {
    id: String,
    name: String,
    #[serde(default)]
    external_urls: Option<ExternalUrls>,
    /// Missing for development-mode apps since February 2026.
    #[serde(default)]
    followers: Option<Followers>,
    /// Missing for development-mode apps since February 2026.
    #[serde(default)]
    popularity: Option<u64>,
}

#[derive(Deserialize)]
struct ExternalUrls {
    spotify: Option<String>,
}

#[derive(Deserialize)]
struct Followers {
    total: Option<u64>,
}

impl SpotifyArtist {
    fn into_candidate(self) -> Candidate {
        let url = self
            .external_urls
            .and_then(|urls| urls.spotify)
            .unwrap_or_else(|| format!("https://open.spotify.com/artist/{}", self.id));
        Candidate {
            source: SourceId::Spotify,
            source_id: self.id,
            name: self.name,
            url,
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: self.followers.and_then(|f| f.total),
            popularity: self.popularity.and_then(|p| u8::try_from(p.min(100)).ok()),
            listeners: None,
            links: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_config_uses_the_real_services() {
        let config = SpotifyConfig::new(Some("id".into()), Some("secret".into()));
        assert_eq!(config.accounts_url, DEFAULT_ACCOUNTS_URL);
        assert_eq!(config.api_url, DEFAULT_API_URL);
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.min_interval, DEFAULT_MIN_INTERVAL);
        assert_eq!(config.max_retry_after, Duration::from_secs(5));
        assert_eq!(config.token_refresh_margin, Duration::from_secs(60));
    }

    #[test]
    fn debug_output_hides_the_secret() {
        let config = SpotifyConfig::new(Some("my-id".into()), Some("s3cr3t-v4lue".into()));
        let debug = format!("{config:?}");
        assert!(!debug.contains("s3cr3t-v4lue"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
        let client = Spotify::new(config).unwrap();
        let debug = format!("{client:?}");
        assert!(!debug.contains("s3cr3t-v4lue"), "{debug}");
        assert!(debug.contains("configured: true"), "{debug}");
    }

    #[test]
    fn popularity_is_capped_at_100() {
        let artist: SpotifyArtist = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "X", "popularity": 250
        }))
        .unwrap();
        assert_eq!(artist.into_candidate().popularity, Some(100));
    }
}
