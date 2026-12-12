//! Whether `<handle>.bandcamp.com` is free (SPEC §3.9, ADR-34).
//!
//! Bandcamp has no public API, and its artist search page (`/search`) is closed to automated
//! clients by `robots.txt` (`User-agent: *`, `Disallow: /search`, checked 12 December 2026).
//! So this module does **not** search for artists: it only asks whether the name is taken as a
//! Bandcamp address, which the site answers for any visitor at the address's front page, a
//! path `robots.txt` allows. Artists on Bandcamp therefore never become candidates and never
//! touch the verdict; the result is an availability entry like a domain's (ADR-33).
//!
//! # The probe
//!
//! `GET https://<handle>.bandcamp.com/`, **without following redirects**, and the answer is
//! read from the status and the `Location` header, never from a page body:
//!
//! | Answer | Status |
//! |---|---|
//! | `303` to `https://bandcamp.com/signup?new_domain=<handle>` (the sign-up page offering this very address) | `Free` |
//! | `200`, or a redirect that stays on `<handle>.bandcamp.com` (a page, an album) | `Taken` |
//! | `429` | `Unknown { RateLimited }` |
//! | a timeout | `Unknown { Timeout }` |
//! | anything else: another status (`403`, `5xx`), another redirect (an address Bandcamp holds back redirects to `https://bandcamp.com/`), a missing or unreadable `Location`, a network error | `Unknown { Error }` |
//!
//! `Free` means *nobody has this address*; Bandcamp may still refuse it at sign-up (reserved
//! or too short), so the sign-up page has the last word.
//!
//! # Fragile
//!
//! This relies on the observable behaviour of an undocumented redirect, not on a contract.
//! If Bandcamp changes where a free address redirects, the probe stops recognizing it and every
//! answer becomes `Unknown { Error }`: it never turns into a wrong `Free` or `Taken`, because
//! only the two exact shapes above are believed. The recorded answers are in
//! `tests/fixtures/bandcamp/`; re-record them with the `record_bandcamp` example to see
//! whether the shapes still hold.
//!
//! # Limits
//!
//! One global [`Throttle`], by default one request per [`DEFAULT_MIN_INTERVAL`] (1 s), shared
//! by every clone, the project's User-Agent with the contact URL, and a 5 s request timeout.
//! A check of one name sends one request.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use reqwest::header::LOCATION;
use ubn_core::{
    AvailabilityStatus, AvailabilityTarget, NormalizedName, Platform, UnknownReason, handle,
};

use crate::AvailabilityCheck;
use crate::Throttle;
pub use crate::musicbrainz::user_agent;

/// The probe URL, `{handle}` standing for the handle: the front page of the address.
pub const DEFAULT_URL_TEMPLATE: &str = "https://{handle}.bandcamp.com/";

/// The host of Bandcamp's own pages, which hosts the sign-up page.
const BANDCAMP_HOST: &str = "bandcamp.com";

/// The production minimum time between two requests: one per second.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_secs(1);

/// How the Bandcamp check is set up. [`BandcampConfig::new`] gives the production values;
/// tests change `url_template`, `timeout` and `min_interval`.
#[derive(Debug, Clone)]
pub struct BandcampConfig {
    /// The probe URL with `{handle}` in it: [`DEFAULT_URL_TEMPLATE`], or a path of a mock
    /// server in tests.
    pub url_template: String,
    /// A URL where Bandcamp can reach the operator (`CONTACT_URL`), for the User-Agent.
    pub contact_url: String,
    /// How long one request may take before the answer is `Unknown { Timeout }`. Default 5 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all checks. Default
    /// [`DEFAULT_MIN_INTERVAL`]: only tests lower it.
    pub min_interval: Duration,
    /// Whether the check is on (`BANDCAMP_ENABLED`). Off, it has no targets and sends nothing.
    pub enabled: bool,
}

impl BandcampConfig {
    /// The production setup: the real site, a 5 s timeout and one request per second.
    pub fn new(contact_url: impl Into<String>, enabled: bool) -> Self {
        Self {
            url_template: DEFAULT_URL_TEMPLATE.to_owned(),
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(5),
            min_interval: DEFAULT_MIN_INTERVAL,
            enabled,
        }
    }
}

/// The Bandcamp address check: one [`AvailabilityTarget`] per name. Cheap to clone; clones
/// share the connection pool and the throttle, so the server creates one.
#[derive(Debug, Clone)]
pub struct Bandcamp {
    http: reqwest::Client,
    url_template: String,
    throttle: Throttle,
    enabled: bool,
}

impl Bandcamp {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: BandcampConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            // The redirect is the answer: never follow it.
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            http,
            url_template: config.url_template,
            throttle: Throttle::new(config.min_interval),
            enabled: config.enabled,
        })
    }

    async fn probe(&self, handle: &str) -> AvailabilityStatus {
        self.throttle.acquire().await;
        let response = match self
            .http
            .get(self.url_template.replace("{handle}", handle))
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                // The text can carry the URL, which is public (a handle), never a secret.
                tracing::warn!(handle, %error, "Bandcamp probe failed");
                return unknown(if error.is_timeout() {
                    UnknownReason::Timeout
                } else {
                    UnknownReason::Error
                });
            }
        };
        let status = response.status();
        if status == StatusCode::OK {
            return AvailabilityStatus::Taken;
        }
        if status.is_redirection() {
            let location = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok());
            return match location.and_then(|location| classify_redirect(handle, location)) {
                Some(answer) => answer,
                None => {
                    tracing::warn!(handle, ?location, "Bandcamp redirected somewhere unknown");
                    unknown(UnknownReason::Error)
                }
            };
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            tracing::warn!(handle, "Bandcamp is rate limiting us (HTTP 429)");
            return unknown(UnknownReason::RateLimited);
        }
        tracing::warn!(
            handle,
            status = status.as_u16(),
            "Bandcamp answered an error"
        );
        unknown(UnknownReason::Error)
    }
}

/// What a redirect from `<handle>.bandcamp.com` says, if it is one of the two known shapes.
fn classify_redirect(handle: &str, location: &str) -> Option<AvailabilityStatus> {
    // A relative target stays on the address that was asked: the page exists.
    let Ok(url) = reqwest::Url::parse(location) else {
        return location
            .starts_with('/')
            .then_some(AvailabilityStatus::Taken);
    };
    let host = url.host_str()?;
    if host == BANDCAMP_HOST {
        let offers_this_address = url.path() == "/signup"
            && url
                .query_pairs()
                .any(|(key, value)| key == "new_domain" && value == handle);
        return offers_this_address.then_some(AvailabilityStatus::Free);
    }
    (host == format!("{handle}.{BANDCAMP_HOST}")).then_some(AvailabilityStatus::Taken)
}

fn unknown(reason: UnknownReason) -> AvailabilityStatus {
    AvailabilityStatus::Unknown { reason }
}

#[async_trait]
impl AvailabilityCheck for Bandcamp {
    fn targets(&self, name: &NormalizedName) -> Vec<AvailabilityTarget> {
        match handle(name) {
            Some(handle) if self.enabled => vec![AvailabilityTarget {
                platform: Platform::Bandcamp,
                handle: handle.to_owned(),
                url: format!("https://{handle}.{BANDCAMP_HOST}"),
            }],
            _ => Vec::new(),
        }
    }

    async fn check(&self, target: &AvailabilityTarget) -> AvailabilityStatus {
        // Only a handle that `targets` could have produced is sent into a URL.
        let valid = target.platform == Platform::Bandcamp
            && !target.handle.is_empty()
            && target.handle.len() <= ubn_core::MAX_HANDLE_CHARS
            && target
                .handle
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !valid || !self.enabled {
            tracing::warn!(
                handle = target.handle,
                "not a Bandcamp handle this client checks"
            );
            return unknown(UnknownReason::Error);
        }
        self.probe(&target.handle).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_known_redirects_are_believed() {
        let free = Some(AvailabilityStatus::Free);
        let taken = Some(AvailabilityStatus::Taken);
        let signup = "https://bandcamp.com/signup?new_domain=blackbird";
        assert_eq!(classify_redirect("blackbird", signup), free);
        // The sign-up page for another address, another path, another host: not an answer.
        for location in [
            "https://bandcamp.com/signup?new_domain=other",
            "https://bandcamp.com/signup",
            "https://bandcamp.com/login?new_domain=blackbird",
            "https://bandcamp.com/",
            "https://evil.example/signup?new_domain=blackbird",
            "https://other.bandcamp.com/",
            "",
            "garbage",
        ] {
            assert_eq!(classify_redirect("blackbird", location), None, "{location}");
        }
        assert_eq!(
            classify_redirect("blackbird", "https://blackbird.bandcamp.com/album/x"),
            taken
        );
        assert_eq!(classify_redirect("blackbird", "/album/x"), taken);
    }
}
