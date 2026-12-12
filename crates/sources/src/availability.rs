//! The [`AvailabilityCheck`] trait: the contract of every check that tells whether a handle
//! is free (SPEC §3.9, ADR-33).

use async_trait::async_trait;
use ubn_core::{AvailabilityStatus, AvailabilityTarget, NormalizedName};

/// A way to ask whether a name is free online: domains over RDAP (M7.1), later Bandcamp
/// (M7.2) and social handles (M7.3).
///
/// This is not a [`Source`](crate::Source): it finds out whether a handle is *in use*, not
/// which artists use a name, so it returns an [`AvailabilityStatus`] and never a candidate,
/// and nothing it says enters the verdict (ADR-33). The server holds checks as trait objects
/// (`Arc<dyn AvailabilityCheck>`), runs them concurrently with the sources, caches the answers
/// that are known, and shows them in an `availability` section. Server tests inject fakes.
///
/// # Contract
///
/// - [`targets`](AvailabilityCheck::targets) is pure and quick: it decides *what* to look up
///   for a name, in display order, using [`ubn_core::handle`] for the handle. It is empty when
///   the name has no usable handle (or nothing is configured), and then nothing is asked.
///   Each target's `(platform, handle)` is its cache key, so it must not depend on anything
///   but the name and the check's configuration.
/// - [`check`](AvailabilityCheck::check) **never panics and never returns an error**: every
///   failure (network error, timeout, rate limit, an answer it can't read) is
///   [`AvailabilityStatus::Unknown`] with the matching reason. Only an answer the platform
///   really gave is `Free` or `Taken`.
/// - It respects the upstream's rate limit itself, across every concurrent call in the
///   process (clones share one [`Throttle`](crate::Throttle)), so a waiting call queues
///   rather than failing. The server also puts a timeout around each call, which covers the
///   wait.
/// - It has no cache of its own: the server caches known answers.
///
/// The trait uses [`async_trait`] so that it stays dyn-compatible: implement it with
/// `#[async_trait::async_trait]` on the `impl` block too.
#[async_trait]
pub trait AvailabilityCheck: Send + Sync {
    /// What this check looks up for `name`, in display order. See the trait docs.
    fn targets(&self, name: &NormalizedName) -> Vec<AvailabilityTarget>;

    /// Whether `target` (one of [`targets`](AvailabilityCheck::targets)) is free. See the
    /// trait docs for the contract.
    async fn check(&self, target: &AvailabilityTarget) -> AvailabilityStatus;
}
