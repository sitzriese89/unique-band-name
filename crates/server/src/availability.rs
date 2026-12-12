//! The availability section of a check (SPEC §3.9, §7.1, ADR-33): whether the name is free as
//! a domain (and later on Bandcamp and social platforms).
//!
//! It runs beside the sources, not through them, and what it finds never reaches the verdict:
//! `ubn_core` summarizes and judges the sources alone. For every target of every
//! [`AvailabilityCheck`] the cache is asked first; a miss is looked up under a timeout and a
//! known answer is stored. An unknown answer (the registry is down, rate limiting or too slow)
//! is returned as such, never stored, and never fails the check.
//!
//! Looking up availability takes no slot of the client's rate limit (SPEC §8.2): each check
//! sends at most one request per target through the check's own global throttle.

use std::time::{Duration, SystemTime};

use futures_util::future::join_all;
use sources::AvailabilityCheck;
use ubn_core::{Availability, AvailabilityStatus, AvailabilityTarget, BandName, UnknownReason};

use crate::AppState;

/// How long one lookup may take, throttle wait included, before it is unknown (`timeout`):
/// registries answer in well under a second, so this only bounds a check that is stuck or
/// queued behind many others, and keeps availability from slowing a check much (the sources
/// take longer anyway).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(6);

/// The availability of `name` on every platform the server checks, in the order of the checks
/// and then of their targets, all looked up at once. Empty when no check is configured or the
/// name has no usable handle ([`ubn_core::handle`]).
pub(crate) async fn lookup(state: &AppState, name: &BandName) -> Vec<Availability> {
    let now = state.now();
    let key = name.normalized();
    let lookups = state.availability.iter().flat_map(|check| {
        check
            .targets(key)
            .into_iter()
            .map(move |target| (check, target))
    });
    join_all(
        lookups
            .map(|(check, target)| async move { one(state, check.as_ref(), &target, now).await }),
    )
    .await
}

/// One target: from the cache, else from the check.
async fn one(
    state: &AppState,
    check: &dyn AvailabilityCheck,
    target: &AvailabilityTarget,
    now: SystemTime,
) -> Availability {
    match state.cache.get_availability(target, now).await {
        Ok(Some(cached)) => return cached,
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(platform = %target.platform, handle = target.handle, %error, "cannot read the cache, asking the platform");
        }
    }
    let status = tokio::time::timeout(state.availability_timeout, check.check(target))
        .await
        .unwrap_or(AvailabilityStatus::Unknown {
            reason: UnknownReason::Timeout,
        });
    let result = target.with_status(status);
    if let Err(error) = state.cache.put_availability(&result, state.now()).await {
        tracing::warn!(platform = %target.platform, handle = target.handle, %error, "cannot store an availability result");
    }
    result
}
