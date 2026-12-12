//! Domain availability over RDAP (SPEC §3.9, ADR-33).
//!
//! RDAP is the registries' own lookup protocol (RFC 9082/9083): `GET <base>domain/<domain>`
//! answers `200` with a JSON `domain` object when the domain is registered and `404` when it
//! is not. One lookup is one request to the registry that runs the TLD, no key needed, and
//! the check is the same for every TLD.
//!
//! | Answer | Status |
//! |---|---|
//! | `200` with a JSON `domain` object | `Taken` |
//! | `404` | `Free` |
//! | `429` | `Unknown { RateLimited }` |
//! | a timeout | `Unknown { Timeout }` |
//! | anything else: another HTTP status, a network error, a `200` that isn't a domain object | `Unknown { Error }` |
//!
//! `Free` means *not registered*: a registry may also hold back reserved or premium names,
//! which RDAP answers `404` too. The page says "free", the registrar has the last word.
//!
//! The registry for each TLD comes from [`RDAP_SERVERS`], a copy of the part of the IANA RDAP
//! bootstrap file that this project uses. It is not fetched at run time: the table changes
//! rarely, and a fixed table means no extra request, no failure mode and a fixed set of hosts
//! the server talks to. Add a TLD by adding its row from
//! <https://data.iana.org/rdap/dns.json>.
//!
//! # Limits
//!
//! Requests go through one [`Throttle`] per registry host, by default one request per
//! [`DEFAULT_MIN_INTERVAL`]: the registries publish no limit for light, identified use, and
//! the client stays far below any that is reported. TLDs run by the same registry
//! (Identity Digital serves `.band`, `.rocks`, `.studio`, `.live`) share one throttle. A check
//! of one name sends one request per configured TLD, each to its own registry. Every request
//! carries the project's User-Agent with the contact URL, like the other clients.

use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use ubn_core::{AvailabilityStatus, AvailabilityTarget, NormalizedName, UnknownReason, handle};

use crate::AvailabilityCheck;
use crate::Throttle;
pub use crate::musicbrainz::user_agent;

/// The RDAP base URL of each TLD that can be checked, with a trailing slash, from the IANA
/// RDAP bootstrap file (`https://data.iana.org/rdap/dns.json`, publication of 2026-12-02).
///
/// The TLDs are the ones this project offers; other TLDs of the bootstrap file can be added
/// with their row. A TLD missing here is refused when the server starts ([`UnknownTld`]).
pub const RDAP_SERVERS: &[(&str, &str)] = &[
    ("audio", "https://rdap.centralnic.com/audio/"),
    ("band", "https://rdap.identitydigital.services/rdap/"),
    ("com", "https://rdap.verisign.com/com/v1/"),
    ("fm", "https://rdap.centralnic.com/fm/"),
    ("live", "https://rdap.identitydigital.services/rdap/"),
    ("music", "https://rdap.registryservices.music/rdap/"),
    ("net", "https://rdap.verisign.com/net/v1/"),
    ("org", "https://rdap.publicinterestregistry.org/rdap/"),
    ("rocks", "https://rdap.identitydigital.services/rdap/"),
    ("studio", "https://rdap.identitydigital.services/rdap/"),
];

/// The TLDs checked unless the operator says otherwise (`DOMAIN_TLDS`): the one every band
/// looks at first, and two that say what the domain is for.
pub const DEFAULT_TLDS: &[&str] = &["com", "band", "music"];

/// The production minimum time between two requests to one registry host: 2 per second.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(500);

/// The RDAP base URL of `tld` (lower case, without a dot), if it is in [`RDAP_SERVERS`].
pub fn rdap_server(tld: &str) -> Option<&'static str> {
    RDAP_SERVERS
        .iter()
        .find(|(known, _)| *known == tld)
        .map(|(_, base)| *base)
}

/// A TLD that has no row in [`RDAP_SERVERS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTld(pub String);

impl std::fmt::Display for UnknownTld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let known: Vec<&str> = RDAP_SERVERS.iter().map(|(tld, _)| *tld).collect();
        write!(
            f,
            "no RDAP server is known for .{} (known: {})",
            self.0,
            known.join(", ")
        )
    }
}

impl std::error::Error for UnknownTld {}

/// One TLD and the RDAP base URL to ask about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdapServer {
    /// Lower case, without a dot: `com`.
    pub tld: String,
    /// With a trailing slash: lookups go to `<base_url>domain/<domain>`.
    pub base_url: String,
}

/// How the RDAP client is set up. [`RdapConfig::new`] gives the production values; tests
/// change `servers`, `timeout` and `min_interval`.
#[derive(Debug, Clone)]
pub struct RdapConfig {
    /// The TLDs to check, in display order, with the registry of each.
    pub servers: Vec<RdapServer>,
    /// A URL where the registries can reach the operator (`CONTACT_URL`), for the User-Agent.
    pub contact_url: String,
    /// How long one request may take, body included, before the answer is
    /// `Unknown { Timeout }`. Default 5 s.
    pub timeout: Duration,
    /// The minimum time between two requests to one registry host. Default
    /// [`DEFAULT_MIN_INTERVAL`]: only tests lower it.
    pub min_interval: Duration,
}

impl RdapConfig {
    /// The production setup for `tlds` (lower case, without dots): their registries from
    /// [`RDAP_SERVERS`], a 5 s timeout and [`DEFAULT_MIN_INTERVAL`]. Duplicates are dropped;
    /// a TLD without a registry in the table is an [`UnknownTld`] error.
    pub fn new<S: AsRef<str>>(
        contact_url: impl Into<String>,
        tlds: &[S],
    ) -> Result<Self, UnknownTld> {
        let mut servers: Vec<RdapServer> = Vec::new();
        for tld in tlds {
            let tld = tld.as_ref();
            let base_url = rdap_server(tld).ok_or_else(|| UnknownTld(tld.to_owned()))?;
            if !servers.iter().any(|server| server.tld == tld) {
                servers.push(RdapServer {
                    tld: tld.to_owned(),
                    base_url: base_url.to_owned(),
                });
            }
        }
        Ok(Self {
            servers,
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(5),
            min_interval: DEFAULT_MIN_INTERVAL,
        })
    }
}

/// The domain checks: one [`AvailabilityTarget`] per configured TLD. Cheap to clone; clones
/// share the HTTP connection pool and the throttles, so the server creates one.
#[derive(Debug, Clone)]
pub struct Rdap {
    http: reqwest::Client,
    servers: Vec<RdapServer>,
    /// One throttle per registry host (by base URL), shared by the TLDs it serves.
    throttles: HashMap<String, Throttle>,
}

impl Rdap {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: RdapConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        let throttles = config
            .servers
            .iter()
            .map(|server| (server.base_url.clone(), Throttle::new(config.min_interval)))
            .collect();
        Ok(Self {
            http,
            servers: config.servers,
            throttles,
        })
    }

    /// The TLDs this client checks, in order.
    pub fn tlds(&self) -> impl Iterator<Item = &str> {
        self.servers.iter().map(|server| server.tld.as_str())
    }

    async fn lookup(&self, server: &RdapServer, domain: &str) -> AvailabilityStatus {
        if let Some(throttle) = self.throttles.get(&server.base_url) {
            throttle.acquire().await;
        }
        let unknown = |reason| AvailabilityStatus::Unknown { reason };
        let response = match self
            .http
            .get(format!("{}domain/{domain}", server.base_url))
            .header(reqwest::header::ACCEPT, "application/rdap+json")
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => return self.request_failure(domain, &error),
        };
        match response.status() {
            StatusCode::OK => match response.bytes().await {
                Ok(body) => match serde_json::from_slice::<DomainObject>(&body) {
                    Ok(object) if object.object_class_name == "domain" => AvailabilityStatus::Taken,
                    _ => {
                        tracing::warn!(
                            domain,
                            "RDAP answered 200 with something other than a domain"
                        );
                        unknown(UnknownReason::Error)
                    }
                },
                Err(error) => self.request_failure(domain, &error),
            },
            StatusCode::NOT_FOUND => AvailabilityStatus::Free,
            StatusCode::TOO_MANY_REQUESTS => {
                tracing::warn!(domain, "RDAP is rate limiting us (HTTP 429)");
                unknown(UnknownReason::RateLimited)
            }
            status => {
                tracing::warn!(domain, status = status.as_u16(), "RDAP answered an error");
                unknown(UnknownReason::Error)
            }
        }
    }

    fn request_failure(&self, domain: &str, error: &reqwest::Error) -> AvailabilityStatus {
        // The error's text can carry the URL, which is public (a domain), never a secret.
        tracing::warn!(domain, %error, "RDAP request failed");
        AvailabilityStatus::Unknown {
            reason: if error.is_timeout() {
                UnknownReason::Timeout
            } else {
                UnknownReason::Error
            },
        }
    }
}

#[async_trait]
impl AvailabilityCheck for Rdap {
    fn targets(&self, name: &NormalizedName) -> Vec<AvailabilityTarget> {
        let Some(handle) = handle(name) else {
            return Vec::new();
        };
        self.servers
            .iter()
            .map(|server| AvailabilityTarget::domain(handle, &server.tld))
            .collect()
    }

    async fn check(&self, target: &AvailabilityTarget) -> AvailabilityStatus {
        let server = target
            .handle
            .rsplit_once('.')
            .and_then(|(_, tld)| self.servers.iter().find(|server| server.tld == tld));
        match server {
            Some(server) => self.lookup(server, &target.handle).await,
            None => {
                tracing::warn!(handle = target.handle, "not a domain this client checks");
                AvailabilityStatus::Unknown {
                    reason: UnknownReason::Error,
                }
            }
        }
    }
}

/// The part of an RDAP answer that says what it is: `{"objectClassName": "domain", …}`.
#[derive(Deserialize)]
struct DomainObject {
    #[serde(default, rename = "objectClassName")]
    object_class_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_tlds_all_have_a_registry() {
        for tld in DEFAULT_TLDS {
            assert!(rdap_server(tld).is_some(), ".{tld}");
        }
    }

    #[test]
    fn the_table_is_well_formed() {
        for (tld, base) in RDAP_SERVERS {
            assert!(
                !tld.is_empty() && tld.bytes().all(|b| b.is_ascii_lowercase()),
                "{tld}"
            );
            assert!(
                base.starts_with("https://") && base.ends_with('/'),
                "{base}"
            );
        }
        let distinct: std::collections::HashSet<_> =
            RDAP_SERVERS.iter().map(|(tld, _)| tld).collect();
        assert_eq!(distinct.len(), RDAP_SERVERS.len());
    }

    #[test]
    fn production_config_is_conservative() {
        let config = RdapConfig::new("https://example.org", DEFAULT_TLDS).unwrap();
        let tlds: Vec<_> = config.servers.iter().map(|s| s.tld.as_str()).collect();
        assert_eq!(tlds, DEFAULT_TLDS);
        assert_eq!(config.timeout, Duration::from_secs(5));
        assert_eq!(config.min_interval, Duration::from_millis(500));
    }

    #[test]
    fn an_unknown_tld_is_refused_and_duplicates_dropped() {
        let error = RdapConfig::new("https://example.org", &["com", "xyz"]).unwrap_err();
        assert_eq!(error, UnknownTld("xyz".to_owned()));
        assert!(error.to_string().contains(".xyz"), "{error}");
        let config = RdapConfig::new("https://example.org", &["com", "com", "band"]).unwrap();
        assert_eq!(config.servers.len(), 2);
    }
}
