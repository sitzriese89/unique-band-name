//! The [`Source`] trait: the contract every source client implements.

use async_trait::async_trait;
use ubn_core::{BandName, SourceId, SourceOutcome};

/// A music database the server can ask about a band name (SPEC §3.4).
///
/// Each external source (MusicBrainz, Discogs, …) has one implementation in its own module.
/// The server holds sources as trait objects (`Arc<dyn Source>`), runs them concurrently for a
/// check, caches what they return and computes the verdict from it. Server tests inject fakes.
///
/// # Contract
///
/// - [`search`](Source::search) **never panics and never returns an error**: every failure
///   (network error, timeout, rate limit, an unreadable response, missing configuration) is a
///   [`SourceOutcome::Unavailable`] with the matching
///   [`UnavailableReason`](ubn_core::UnavailableReason) and a message for logs and the result
///   page. Messages never contain secrets such as tokens.
/// - It returns the source's candidates for the name as plain data. Which of them are exact or
///   near matches, and the verdict, are decided in `ubn_core`, not here (ADR-2). A source may
///   use [`BandName::normalized`] to pick which candidates to enrich (SPEC §3.2, §3.3), and
///   fills enrichment fields (`release_count`, `has_wiki`, `links`) for those only; the rest
///   stay `None` or empty.
/// - An outcome is only `Available` when it is complete: if an enrichment request fails, the
///   whole search is `Unavailable`, so the cache never stores a half-enriched result for a
///   week (SPEC §8.1).
/// - It respects the source's upstream rate limit itself, across every concurrent call in the
///   process: clones of a client share one throttle, so a waiting call queues rather than
///   failing. Callers may run many searches at once.
/// - It has no cache of its own: the server caches outcomes (ADR-4).
///
/// The trait uses [`async_trait`] so that it stays dyn-compatible: implement it with
/// `#[async_trait::async_trait]` on the `impl` block too.
#[async_trait]
pub trait Source: Send + Sync {
    /// Which source this is. Constant for an implementation; part of the cache key.
    fn id(&self) -> SourceId;

    /// Searches the source for artists called `name` (and names close to it) and returns them,
    /// or why the source couldn't answer. See the trait docs for the contract.
    async fn search(&self, name: &BandName) -> SourceOutcome;

    /// Whether [`search`](Source::search) can reach the source at all. `false` when it lacks
    /// required configuration (Discogs without a token): every search is then
    /// `Unavailable { NotConfigured }` and sends nothing upstream, so the server doesn't count
    /// it against a client's rate limit (SPEC §8.2). Defaults to `true`.
    fn is_configured(&self) -> bool {
        true
    }
}
