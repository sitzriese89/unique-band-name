//! Handle availability on Instagram, TikTok and YouTube (SPEC §3.9, ADR-35).
//!
//! Only YouTube is asked. Instagram's and TikTok's terms forbid automated access and both put
//! profiles behind a login wall, so probing a profile page would break the terms and would not
//! tell a free handle from a blocked request. Their targets are listed with the profile
//! address and the status `Unknown { NotChecked }` ("look it up by hand"), and **this client
//! never sends a request for them**.
//!
//! # YouTube
//!
//! The official YouTube Data API v3: `GET <base>channels?part=id&forHandle=@<handle>&key=…`
//! (1 quota unit of the project's daily 10,000). `forHandle` returns the channel that has the
//! handle, if any; `part=id` keeps the answer small.
//!
//! | Answer | Status |
//! |---|---|
//! | `200` `youtube#channelListResponse` with a channel in `items` | `Taken` |
//! | `200` `youtube#channelListResponse` without `items` (or empty) | `Free` |
//! | `403` with the reason `quotaExceeded`, `dailyLimitExceeded`, `rateLimitExceeded` or `userRateLimitExceeded`, or `429` | `Unknown { RateLimited }` |
//! | a timeout | `Unknown { Timeout }` |
//! | anything else: another HTTP status (a rejected key, `5xx`), a network error, a `200` that isn't a channel list | `Unknown { Error }` |
//! | no API key configured | `Unknown { NotChecked }`, nothing sent |
//!
//! The key (`YOUTUBE_API_KEY`) is part of the query string, so the client never puts a URL
//! into a log line or message: transport errors are reported [without the
//! URL](reqwest::Error::without_url), only the HTTP status and Google's error `reason` are
//! logged, and `Debug` output hides the key.
//!
//! # Which handles exist
//!
//! The handle is the compact key of the name (lower case ASCII letters and digits, see
//! [`ubn_core::handle`]); a platform lists a target only when the platform could have such an
//! account, because a "free" or "look it up by hand" for a handle nobody can own would
//! mislead. Lengths: YouTube 3 to 30 characters, Instagram 1 to 30, TikTok 2 to 24. Outside
//! its range a platform has no target, like a name without a handle has none (ADR-33).
//!
//! # Limits
//!
//! YouTube calls go through one [`Throttle`], by default one request per
//! [`DEFAULT_MIN_INTERVAL`], shared by every clone. The server caches known answers for a day,
//! so a name costs 1 quota unit at most once a day. Every request carries the project's
//! User-Agent.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use ubn_core::{
    AvailabilityStatus, AvailabilityTarget, NormalizedName, Platform, UnknownReason, handle,
};

use crate::AvailabilityCheck;
use crate::Throttle;
pub use crate::musicbrainz::user_agent;

/// The base URL of the YouTube Data API v3, with a trailing slash.
pub const YOUTUBE_API_BASE: &str = "https://www.googleapis.com/youtube/v3/";

/// The production minimum time between two YouTube requests: 2 per second.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(500);

/// The fewest and most characters of a YouTube handle (YouTube Help, "Learn about YouTube
/// handles": 3 to 30 for Latin letters and digits).
pub const YOUTUBE_HANDLE_LEN: std::ops::RangeInclusive<usize> = 3..=30;
/// The fewest and most characters of an Instagram username.
pub const INSTAGRAM_HANDLE_LEN: std::ops::RangeInclusive<usize> = 1..=30;
/// The fewest and most characters of a TikTok username.
pub const TIKTOK_HANDLE_LEN: std::ops::RangeInclusive<usize> = 2..=24;

/// The characters of a handle that `platform` could own, or `None` for a platform this client
/// doesn't cover.
fn handle_len(platform: Platform) -> Option<&'static std::ops::RangeInclusive<usize>> {
    match platform {
        Platform::Instagram => Some(&INSTAGRAM_HANDLE_LEN),
        Platform::TikTok => Some(&TIKTOK_HANDLE_LEN),
        Platform::YouTube => Some(&YOUTUBE_HANDLE_LEN),
        Platform::Domain | Platform::Bandcamp => None,
    }
}

/// The profile address of `handle` on `platform`: where the handle lives, or would live.
fn profile_url(platform: Platform, handle: &str) -> Option<String> {
    match platform {
        Platform::Instagram => Some(format!("https://www.instagram.com/{handle}/")),
        Platform::TikTok => Some(format!("https://www.tiktok.com/@{handle}")),
        Platform::YouTube => Some(format!("https://www.youtube.com/@{handle}")),
        Platform::Domain | Platform::Bandcamp => None,
    }
}

/// How the social handle checks are set up. [`SocialConfig::new`] gives the production
/// values; tests change `base_url`, `timeout` and `min_interval`.
#[derive(Clone)]
pub struct SocialConfig {
    /// A URL where the platforms can reach the operator (`CONTACT_URL`), for the User-Agent.
    pub contact_url: String,
    /// The YouTube Data API key (`YOUTUBE_API_KEY`), a secret. `None` or blank: YouTube is
    /// not checked and its target is `Unknown { NotChecked }`.
    pub api_key: Option<String>,
    /// The base URL of the YouTube Data API v3, with a trailing slash. Tests point it at a
    /// mock server.
    pub base_url: String,
    /// How long one request may take, body included, before the answer is
    /// `Unknown { Timeout }`. Default 5 s.
    pub timeout: Duration,
    /// The minimum time between two YouTube requests. Default [`DEFAULT_MIN_INTERVAL`]: only
    /// tests lower it.
    pub min_interval: Duration,
}

impl SocialConfig {
    /// The production setup: [`YOUTUBE_API_BASE`], a 5 s timeout and [`DEFAULT_MIN_INTERVAL`].
    pub fn new(contact_url: impl Into<String>, api_key: Option<String>) -> Self {
        Self {
            contact_url: contact_url.into(),
            api_key,
            base_url: YOUTUBE_API_BASE.to_owned(),
            timeout: Duration::from_secs(5),
            min_interval: DEFAULT_MIN_INTERVAL,
        }
    }
}

impl fmt::Debug for SocialConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocialConfig")
            .field("contact_url", &self.contact_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("min_interval", &self.min_interval)
            .finish()
    }
}

/// The Instagram, TikTok and YouTube checks. Cheap to clone; clones share the HTTP connection
/// pool and the throttle, so the server creates one.
#[derive(Clone)]
pub struct SocialHandles {
    http: reqwest::Client,
    /// The trimmed API key; `None` when it is missing or blank.
    api_key: Option<String>,
    base_url: String,
    throttle: Throttle,
}

impl fmt::Debug for SocialHandles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocialHandles")
            .field("youtube_configured", &self.api_key.is_some())
            .field("base_url", &self.base_url)
            .finish()
    }
}

impl SocialHandles {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: SocialConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        let api_key = config
            .api_key
            .map(|key| key.trim().to_owned())
            .filter(|key| !key.is_empty());
        Ok(Self {
            http,
            api_key,
            base_url: config.base_url,
            throttle: Throttle::new(config.min_interval),
        })
    }

    /// Whether YouTube is looked up (an API key is set). Instagram and TikTok never are.
    pub fn youtube_configured(&self) -> bool {
        self.api_key.is_some()
    }

    async fn youtube(&self, handle: &str, api_key: &str) -> AvailabilityStatus {
        self.throttle.acquire().await;
        let unknown = |reason| AvailabilityStatus::Unknown { reason };
        let response = match self
            .http
            .get(format!("{}channels", self.base_url))
            .query(&[
                ("part", "id"),
                ("forHandle", &format!("@{handle}")),
                ("key", api_key),
            ])
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => return request_failure(handle, error),
        };
        let status = response.status();
        let body = match response.bytes().await {
            Ok(body) => body,
            Err(error) => return request_failure(handle, error),
        };
        if status == StatusCode::OK {
            return match serde_json::from_slice::<ChannelList>(&body) {
                Ok(list) if list.kind == "youtube#channelListResponse" => {
                    if list.items.is_empty() {
                        AvailabilityStatus::Free
                    } else {
                        AvailabilityStatus::Taken
                    }
                }
                _ => {
                    tracing::warn!(
                        handle,
                        "YouTube answered 200 with something other than a channel list"
                    );
                    unknown(UnknownReason::Error)
                }
            };
        }
        let reason = serde_json::from_slice::<ErrorBody>(&body)
            .ok()
            .and_then(|body| body.error.errors.into_iter().next())
            .map(|error| error.reason);
        let quota = status == StatusCode::TOO_MANY_REQUESTS
            || (status == StatusCode::FORBIDDEN
                && reason.as_deref().is_some_and(|reason| {
                    matches!(
                        reason,
                        "quotaExceeded"
                            | "dailyLimitExceeded"
                            | "rateLimitExceeded"
                            | "userRateLimitExceeded"
                    )
                }));
        // Only the status and Google's reason code are logged: the key is in the request URL.
        if quota {
            tracing::warn!(
                handle,
                status = status.as_u16(),
                reason,
                "YouTube quota or rate limit reached"
            );
            unknown(UnknownReason::RateLimited)
        } else {
            tracing::warn!(
                handle,
                status = status.as_u16(),
                reason,
                "YouTube answered an error"
            );
            unknown(UnknownReason::Error)
        }
    }
}

/// A failed request as an unknown status. The URL carries the API key, so the error is logged
/// without it.
fn request_failure(handle: &str, error: reqwest::Error) -> AvailabilityStatus {
    let error = error.without_url();
    tracing::warn!(handle, %error, "YouTube request failed");
    AvailabilityStatus::Unknown {
        reason: if error.is_timeout() {
            UnknownReason::Timeout
        } else {
            UnknownReason::Error
        },
    }
}

#[async_trait]
impl AvailabilityCheck for SocialHandles {
    fn targets(&self, name: &NormalizedName) -> Vec<AvailabilityTarget> {
        let Some(handle) = handle(name) else {
            return Vec::new();
        };
        [Platform::Instagram, Platform::TikTok, Platform::YouTube]
            .into_iter()
            .filter_map(|platform| {
                if !handle_len(platform)?.contains(&handle.len()) {
                    return None;
                }
                Some(AvailabilityTarget {
                    platform,
                    handle: handle.to_owned(),
                    url: profile_url(platform, handle)?,
                })
            })
            .collect()
    }

    async fn check(&self, target: &AvailabilityTarget) -> AvailabilityStatus {
        match target.platform {
            Platform::YouTube => match &self.api_key {
                Some(key) => self.youtube(&target.handle, key).await,
                None => AvailabilityStatus::Unknown {
                    reason: UnknownReason::NotChecked,
                },
            },
            // Their terms forbid automated access: no request, ever (ADR-35).
            Platform::Instagram | Platform::TikTok => AvailabilityStatus::Unknown {
                reason: UnknownReason::NotChecked,
            },
            Platform::Domain | Platform::Bandcamp => {
                tracing::warn!(platform = %target.platform, "not a platform this client checks");
                AvailabilityStatus::Unknown {
                    reason: UnknownReason::Error,
                }
            }
        }
    }
}

/// `{"kind": "youtube#channelListResponse", "items": [{"kind": "youtube#channel", …}]}`;
/// `items` is left out when no channel matches.
#[derive(Deserialize)]
struct ChannelList {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

/// Google's error answer: `{"error": {"code": 403, "errors": [{"reason": "quotaExceeded", …}]}}`.
#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Deserialize)]
struct ErrorDetail {
    #[serde(default)]
    errors: Vec<ErrorItem>,
}

#[derive(Deserialize)]
struct ErrorItem {
    #[serde(default)]
    reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ubn_core::normalize;

    fn targets_of(name: &str) -> Vec<(Platform, String, String)> {
        let social = SocialHandles::new(SocialConfig::new("https://example.org", None)).unwrap();
        social
            .targets(&normalize(name).unwrap())
            .into_iter()
            .map(|t| (t.platform, t.handle, t.url))
            .collect()
    }

    #[test]
    fn a_normal_name_lists_all_three_with_their_profile_addresses() {
        let list = targets_of("The Black Bird");
        assert_eq!(
            list,
            vec![
                (
                    Platform::Instagram,
                    "blackbird".to_owned(),
                    "https://www.instagram.com/blackbird/".to_owned()
                ),
                (
                    Platform::TikTok,
                    "blackbird".to_owned(),
                    "https://www.tiktok.com/@blackbird".to_owned()
                ),
                (
                    Platform::YouTube,
                    "blackbird".to_owned(),
                    "https://www.youtube.com/@blackbird".to_owned()
                ),
            ]
        );
    }

    fn platforms_of(name: &str) -> Vec<Platform> {
        targets_of(name).into_iter().map(|(p, _, _)| p).collect()
    }

    #[test]
    fn a_platform_without_such_an_account_has_no_target() {
        // One character: only Instagram allows it.
        assert_eq!(platforms_of("X"), [Platform::Instagram]);
        // Two: Instagram and TikTok; YouTube needs 3.
        assert_eq!(platforms_of("U2"), [Platform::Instagram, Platform::TikTok]);
        assert_eq!(platforms_of("abc").len(), 3);
        // 24 fits TikTok, 25 doesn't.
        assert_eq!(platforms_of(&"a".repeat(24)).len(), 3);
        assert_eq!(
            platforms_of(&"a".repeat(25)),
            [Platform::Instagram, Platform::YouTube]
        );
        // 30 fits Instagram and YouTube, 31 nobody.
        assert_eq!(
            platforms_of(&"a".repeat(30)),
            [Platform::Instagram, Platform::YouTube]
        );
        assert!(platforms_of(&"a".repeat(31)).is_empty());
    }

    #[test]
    fn a_name_without_a_handle_has_no_target() {
        assert!(targets_of("Мотор").is_empty());
    }

    #[test]
    fn a_blank_key_is_no_key() {
        let config = SocialConfig::new("https://example.org", Some("  ".to_owned()));
        assert!(!SocialHandles::new(config).unwrap().youtube_configured());
        let config = SocialConfig::new("https://example.org", Some(" k3y ".to_owned()));
        assert!(SocialHandles::new(config).unwrap().youtube_configured());
    }

    #[test]
    fn debug_output_hides_the_key() {
        let config = SocialConfig::new("https://example.org", Some("s3cret-key".to_owned()));
        let shown = format!(
            "{config:?} {:?}",
            SocialHandles::new(config.clone()).unwrap()
        );
        assert!(!shown.contains("s3cret-key"), "{shown}");
    }
}
