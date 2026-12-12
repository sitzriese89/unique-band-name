//! Whether a name is free online (SPEC §3.9, ADR-33): a domain, later Bandcamp and social
//! handles.
//!
//! This is a different kind of fact from an artist that already uses the name, so it has its
//! own types and never enters the verdict: whether a domain is free changes neither the
//! verdict, its confidence, `based_on` nor `unavailable`. Clients in `crates/sources` find the
//! [`AvailabilityStatus`] of an [`AvailabilityTarget`]; this module only says *what* to look
//! up ([`handle`]), and what a result is.

use serde::{Deserialize, Serialize};

use crate::name::NormalizedName;

/// The longest handle [`handle`] makes: a DNS label is at most 63 octets (RFC 1035), and the
/// handle is the label of `<handle>.<tld>` and of `<handle>.bandcamp.com`. Platforms with
/// shorter limits (Instagram: 30) apply their own on top.
pub const MAX_HANDLE_CHARS: usize = 63;

/// Where a name can be taken or free. The string form is stable: it is part of the cache key
/// and of the API (and of M7.4's labels), so never rename one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    /// A domain name, `<handle>.<tld>` (M7.1).
    Domain,
    /// A Bandcamp page, `<handle>.bandcamp.com` (M7.2).
    Bandcamp,
    /// An Instagram account (M7.3).
    Instagram,
    /// A TikTok account (M7.3).
    #[serde(rename = "tiktok")]
    TikTok,
    /// A YouTube channel handle (M7.3).
    #[serde(rename = "youtube")]
    YouTube,
}

impl Platform {
    /// Every platform, in display order.
    pub const ALL: [Platform; 5] = [
        Platform::Domain,
        Platform::Bandcamp,
        Platform::Instagram,
        Platform::TikTok,
        Platform::YouTube,
    ];

    /// The stable lowercase identifier, e.g. `domain`, `tiktok`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Platform::Domain => "domain",
            Platform::Bandcamp => "bandcamp",
            Platform::Instagram => "instagram",
            Platform::TikTok => "tiktok",
            Platform::YouTube => "youtube",
        }
    }
}

impl std::fmt::Display for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a check couldn't tell whether a handle is free. It is for the page and the logs; it
/// never changes how the result counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnknownReason {
    /// The platform didn't answer in time.
    Timeout,
    /// The platform (or its registry) is rate limiting us, or blocked the request.
    RateLimited,
    /// Any other failure: a network error, an HTTP error, an answer we can't read.
    Error,
    /// Nothing was asked: this platform is not checked automatically (Instagram and TikTok,
    /// whose terms forbid it, ADR-35), or the check lacks what it needs (YouTube without an
    /// API key). The handle and its address are still listed, to look up by hand. No request
    /// is made, and like every unknown answer it is never cached.
    NotChecked,
}

/// The answer of a check. `Unknown` is a first-class answer, not an error: a platform that
/// can't be asked leaves the name's other results alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AvailabilityStatus {
    /// Nobody uses the handle, as far as the platform says.
    Free,
    /// The handle is in use.
    Taken,
    /// The platform couldn't say.
    Unknown { reason: UnknownReason },
}

impl AvailabilityStatus {
    /// Whether the check gave an answer. An unknown status is never cached, so it is asked
    /// again next time (SPEC §8.1).
    pub const fn is_known(&self) -> bool {
        !matches!(self, AvailabilityStatus::Unknown { .. })
    }
}

/// One thing to look up: a handle or domain on a platform, and where it lives.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AvailabilityTarget {
    /// Where the handle is looked up.
    pub platform: Platform,
    /// The handle or domain checked, as shown to the user: `blackbird.com` for a domain,
    /// the bare handle (`blackbird`) for an account. With the platform it is the cache key.
    pub handle: String,
    /// The address where it lives: `https://blackbird.com`, or the profile address. For a free
    /// handle it is where it would be, so a page may choose not to link it.
    pub url: String,
}

impl AvailabilityTarget {
    /// The target's result with `status`.
    pub fn with_status(&self, status: AvailabilityStatus) -> Availability {
        Availability {
            platform: self.platform,
            handle: self.handle.clone(),
            url: self.url.clone(),
            status,
        }
    }

    /// The domain `<handle>.<tld>` as a target; `tld` is lower case without a dot (`com`).
    pub fn domain(handle: &str, tld: &str) -> Self {
        let domain = format!("{handle}.{tld}");
        Self {
            platform: Platform::Domain,
            url: format!("https://{domain}"),
            handle: domain,
        }
    }
}

/// A checked handle: what it is, where it lives and whether it is free. Serialized flat:
/// `{"platform": "domain", "handle": "blackbird.com", "url": "https://blackbird.com",
/// "status": "taken"}`, and an unknown one adds `"reason"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Availability {
    pub platform: Platform,
    /// See [`AvailabilityTarget::handle`].
    pub handle: String,
    /// See [`AvailabilityTarget::url`].
    pub url: String,
    #[serde(flatten)]
    pub status: AvailabilityStatus,
}

/// The handle to look up for `name`: its compact key (SPEC §4.1) when that is only lowercase
/// ASCII letters and digits and at most [`MAX_HANDLE_CHARS`] long, which makes it a valid DNS
/// label (no hyphens to place, so none leads or ends it).
///
/// `None` when there is no usable handle, and then nothing is looked up and the result has no
/// entries (ADR-33):
///
/// - a character of the compact key is not an ASCII letter or digit and normalization did not
///   remove it: `Мотор`, `東京`, `Straße`. (`Mötley` is fine: the diacritic is gone, `motley`.)
///   Dropping such characters would check a different name (`Мотор Band` → `band`), and
///   punycode/IDN is out of scope;
/// - the compact key is longer than a DNS label.
///
/// Whether a platform accepts the handle (Instagram's 30 characters) is that platform's
/// check, not decided here.
pub fn handle(name: &NormalizedName) -> Option<&str> {
    let compact = name.compact();
    let usable = !compact.is_empty()
        && compact.len() <= MAX_HANDLE_CHARS
        && compact
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    usable.then_some(compact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::normalize;
    use proptest::prelude::*;

    fn handle_of(name: &str) -> Option<String> {
        let normalized = normalize(name).unwrap_or_else(|| panic!("{name:?} should normalize"));
        handle(&normalized).map(str::to_owned)
    }

    #[test]
    fn the_handle_is_the_compact_key() {
        assert_eq!(handle_of("Blackbird").as_deref(), Some("blackbird"));
        assert_eq!(handle_of("The Black Bird!").as_deref(), Some("blackbird"));
        assert_eq!(handle_of("AC/DC").as_deref(), Some("acdc"));
        assert_eq!(
            handle_of("Simon & Garfunkel").as_deref(),
            Some("simonandgarfunkel")
        );
        assert_eq!(handle_of("Blink 182").as_deref(), Some("blink182"));
        assert_eq!(handle_of("1999").as_deref(), Some("1999"));
    }

    #[test]
    fn diacritics_are_already_gone_so_they_do_not_block_a_handle() {
        assert_eq!(handle_of("Motörhead").as_deref(), Some("motorhead"));
        assert_eq!(handle_of("Sigur Rós").as_deref(), Some("sigurros"));
    }

    #[test]
    fn a_name_with_a_non_ascii_letter_left_has_no_handle() {
        // Checking `band` for `Мотор Band` would answer for another name.
        assert_eq!(handle_of("Мотор"), None);
        assert_eq!(handle_of("Мотор Band"), None);
        assert_eq!(handle_of("東京"), None);
        assert_eq!(handle_of("Straße"), None);
        assert_eq!(handle_of("Beyoncé 東京"), None);
    }

    #[test]
    fn a_name_too_long_for_a_dns_label_has_no_handle() {
        let fits = "a".repeat(MAX_HANDLE_CHARS);
        assert_eq!(handle_of(&fits).as_deref(), Some(fits.as_str()));
        assert_eq!(handle_of(&"a".repeat(MAX_HANDLE_CHARS + 1)), None);
        // Spaces don't count: the label is the compact key.
        let words = vec!["abc"; 21].join(" ");
        assert_eq!(handle_of(&words).map(|h| h.len()), Some(63));
        assert_eq!(handle_of(&format!("{words} d")), None);
    }

    #[test]
    fn a_domain_target_joins_handle_and_tld() {
        let target = AvailabilityTarget::domain("blackbird", "com");
        assert_eq!(target.platform, Platform::Domain);
        assert_eq!(target.handle, "blackbird.com");
        assert_eq!(target.url, "https://blackbird.com");
    }

    #[test]
    fn platform_strings_are_stable() {
        let strings: Vec<_> = Platform::ALL.iter().map(|p| p.as_str()).collect();
        assert_eq!(
            strings,
            ["domain", "bandcamp", "instagram", "tiktok", "youtube"]
        );
        for platform in Platform::ALL {
            assert_eq!(
                serde_json::to_string(&platform).unwrap(),
                format!("\"{}\"", platform.as_str())
            );
        }
    }

    #[test]
    fn serializes_flat_with_the_reason_only_when_unknown() {
        let target = AvailabilityTarget::domain("blackbird", "com");
        let taken = serde_json::to_value(target.with_status(AvailabilityStatus::Taken)).unwrap();
        assert_eq!(
            taken,
            serde_json::json!({
                "platform": "domain",
                "handle": "blackbird.com",
                "url": "https://blackbird.com",
                "status": "taken",
            })
        );
        let unknown = serde_json::to_value(target.with_status(AvailabilityStatus::Unknown {
            reason: UnknownReason::RateLimited,
        }))
        .unwrap();
        assert_eq!(unknown["status"], "unknown");
        assert_eq!(unknown["reason"], "rate_limited");
        let free = serde_json::to_value(target.with_status(AvailabilityStatus::Free)).unwrap();
        assert_eq!(free["status"], "free");
        assert!(free.get("reason").is_none());
    }

    #[test]
    fn it_round_trips_through_json_as_the_cache_stores_it() {
        let target = AvailabilityTarget::domain("blackbird", "band");
        for status in [
            AvailabilityStatus::Free,
            AvailabilityStatus::Taken,
            AvailabilityStatus::Unknown {
                reason: UnknownReason::Timeout,
            },
        ] {
            let result = target.with_status(status);
            let json = serde_json::to_string(&result).unwrap();
            assert_eq!(serde_json::from_str::<Availability>(&json).unwrap(), result);
        }
    }

    #[test]
    fn not_checked_is_an_unknown_reason_with_a_stable_string() {
        let target = AvailabilityTarget {
            platform: Platform::Instagram,
            handle: "blackbird".into(),
            url: "https://www.instagram.com/blackbird/".into(),
        };
        let status = AvailabilityStatus::Unknown {
            reason: UnknownReason::NotChecked,
        };
        let result = target.with_status(status);
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["status"], "unknown");
        assert_eq!(json["reason"], "not_checked");
        assert_eq!(
            serde_json::from_value::<Availability>(json).unwrap(),
            result
        );
        // Like every unknown answer it is not known, so it is never cached.
        assert!(!status.is_known());
    }

    #[test]
    fn only_free_and_taken_are_known() {
        assert!(AvailabilityStatus::Free.is_known());
        assert!(AvailabilityStatus::Taken.is_known());
        assert!(
            !AvailabilityStatus::Unknown {
                reason: UnknownReason::Error
            }
            .is_known()
        );
    }

    proptest! {
        /// Whatever the name, a handle is a valid DNS label: 1 to 63 lowercase ASCII letters
        /// and digits, and the compact key itself.
        #[test]
        fn a_handle_is_always_a_valid_dns_label(name in any::<String>()) {
            if let Some(normalized) = normalize(&name)
                && let Some(handle) = handle(&normalized)
            {
                prop_assert!((1..=MAX_HANDLE_CHARS).contains(&handle.len()));
                prop_assert!(handle.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
                prop_assert_eq!(handle, normalized.compact());
            }
        }

        /// An ASCII name that normalizes and fits always has a handle: nothing usable is
        /// refused.
        #[test]
        fn a_short_ascii_name_always_has_a_handle(name in "[A-Za-z0-9 .,&!'-]{1,40}") {
            if let Some(normalized) = normalize(&name) {
                prop_assert!(handle(&normalized).is_some());
            }
        }
    }
}
