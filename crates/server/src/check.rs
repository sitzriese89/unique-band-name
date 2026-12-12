//! `GET /api/check?name=<name>` (SPEC §7): one name against every source, with the verdict.
//!
//! First every source's cache entry is looked up. A fresh one is used as it is; for the others
//! the source is searched, concurrently, and an available answer is stored (SPEC §8.1). Deezer
//! is never cached ([`is_cached`]): when it is on (`DEEZER_ENABLED`, ADR-20) it is searched on
//! every check; off, it answers `not_configured` without a request. The MusicBrainz
//! candidates then get their ListenBrainz listener counts, from a cache of their own or from
//! ListenBrainz ([`AppState::listenbrainz`]), after the MusicBrainz answer is stored, so the
//! stored answer never holds counts (ADR-16, ADR-18). Then `ubn_core` summarizes the outcomes
//! and gives the verdict (ADR-2): this module holds no matching rules.
//!
//! - A check that would search a configured, cached source is **uncached** and takes one slot
//!   of the client's rate limit before anything is sent upstream (SPEC §8.2,
//!   [`crate::rate_limit`]). With none left it is refused (`429`). A check answered by the
//!   cache alone is free, and so is asking a source that isn't configured (Discogs without a
//!   token): that sends nothing. Deezer's search and ListenBrainz's counts don't count either:
//!   each is one request through its own global throttle (ADR-18).
//! - Availability (SPEC §3.9, ADR-33) is looked up beside the sources, by [`crate::availability`],
//!   and is a section of its own: it never changes the verdict, its confidence or the source
//!   lists, and a lookup that fails is `unknown`, never a failed or partial check. It takes no
//!   rate limit slot. [`run`] includes it (`/api/check`, `/api/compare`);
//!   [`run_without_availability`] leaves it out (`/api/generate`, to keep tries cheap).
//! - ListenBrainz failing leaves the counts unknown and MusicBrainz available; its counts are
//!   stored only when it answered.
//! - An unavailable source makes the result partial, never an error: the response is still
//!   `200`, and the verdict's `confidence` says how much it rests on. With no source available
//!   it is `none`.
//! - A cache that can't be read or written is logged and treated as a miss: the check goes to
//!   the sources instead, and never fails because of the cache.
//! - Two checks of the same name at once search each source only once: the second waits for
//!   the first, then finds its answer in the cache (single flight, per source and key).

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{ConnectInfo, FromRequestParts, Query, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use sources::Source;
use ubn_core::{
    Availability, BandName, MatchSummary, NameError, NormalizedName, SourceId, SourceOutcome,
    Verdict, summarize, verdict,
};

use crate::cache::is_cached;
use crate::rate_limit::client_key;
use crate::{ApiError, AppState};

/// Body of a successful `GET /api/check` (SPEC §7).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CheckResult {
    /// The name as the user typed it, trimmed.
    pub query: String,
    /// Its normalized key (SPEC §4.1), the cache key.
    pub key: String,
    /// The traffic light, its reason and its confidence (SPEC §5).
    pub verdict: Verdict,
    /// Per-source status and counts, overall counts and the matches (SPEC §4.3).
    pub summary: MatchSummary,
    /// When the data is from, RFC 3339 in UTC to the second: the oldest answer used (a cached
    /// one can be up to 7 days old). With no source available, the time of the check.
    pub checked_at: String,
    /// `true` when at least one cached source is available and every available cached source's
    /// answer came from the cache. `false` when any such answer is new, and when none was
    /// available. Deezer is never cached and doesn't count here. Unavailable sources are never
    /// cached, so they were asked again; for a source that isn't configured (Discogs without a
    /// token) that costs no upstream call.
    pub cached: bool,
    /// Whether the name is free online (SPEC §3.9, ADR-33): one entry per platform and handle
    /// checked, in order, separate from the verdict, which it never changes. Empty when nothing
    /// is checked: the name has no usable handle, or no check is configured. Left out of the
    /// JSON (`None`) when the check didn't ask, as for the tries of `/api/generate`. Its
    /// answers aren't part of `checked_at` or `cached`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub availability: Option<Vec<Availability>>,
}

/// The query string of `GET /api/check`.
#[derive(Debug, Deserialize)]
pub(crate) struct CheckParams {
    name: Option<String>,
}

/// The TCP peer of a request, if the server was started with connect info
/// (`into_make_service_with_connect_info`) or a test set `MockConnectInfo`.
pub(crate) struct Peer(pub(crate) Option<SocketAddr>);

impl<S: Send + Sync> FromRequestParts<S> for Peer {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Infallible> {
        let info = ConnectInfo::<SocketAddr>::from_request_parts(parts, state).await;
        Ok(Peer(info.ok().map(|ConnectInfo(peer)| peer)))
    }
}

/// `GET /api/check?name=<name>`: `200` with a [`CheckResult`], `400` with an [`ApiError`]
/// when the name is missing or invalid, or `429` when the client's limit of uncached checks
/// is spent.
pub(crate) async fn check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Peer(peer): Peer,
    params: Result<Query<CheckParams>, QueryRejection>,
) -> Response {
    let input = match params {
        Ok(Query(CheckParams { name: Some(name) })) => name,
        Ok(Query(CheckParams { name: None })) => {
            return bad_request("missing_name", "the name parameter is missing".to_owned());
        }
        Err(rejection) => return bad_request("bad_query", rejection.body_text()),
    };
    let name = match BandName::parse(&input) {
        Ok(name) => name,
        Err(error) => return bad_request(name_error_code(error), error.to_string()),
    };
    let client = client_key(&headers, peer, state.trust_fly_client_ip);
    match run(&state, &name, client).await {
        Ok(result) => Json(result).into_response(),
        Err(limited) => limited.into_response(),
    }
}

/// `400` with an [`ApiError`].
pub(crate) fn bad_request(error: &'static str, message: String) -> Response {
    (StatusCode::BAD_REQUEST, Json(ApiError { error, message })).into_response()
}

/// The API error code of an invalid name.
pub(crate) fn name_error_code(error: NameError) -> &'static str {
    match error {
        NameError::Empty => "empty_name",
        NameError::TooLong => "name_too_long",
        NameError::NothingToCompare => "nothing_to_compare",
    }
}

/// A check refused because its client has spent its uncached checks for now (SPEC §8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimited {
    /// How long until the client may make an uncached check again.
    pub retry_after: Duration,
}

impl RateLimited {
    /// [`RateLimited::retry_after`] in whole seconds, rounded up, at least 1.
    pub fn retry_after_secs(&self) -> u64 {
        self.retry_after
            .as_secs()
            .saturating_add(u64::from(self.retry_after.subsec_nanos() > 0))
            .max(1)
    }

    /// The English message for the client, with the wait in whole seconds.
    pub fn message(&self) -> String {
        let secs = self.retry_after_secs();
        format!(
            "Too many new checks from your address. Names already checked still work; try a \
             new one again in {secs} second{}.",
            if secs == 1 { "" } else { "s" }
        )
    }
}

/// `429` with `Retry-After` (seconds) and an [`ApiError`] `rate_limited`.
impl IntoResponse for RateLimited {
    fn into_response(self) -> Response {
        (
            StatusCode::TOO_MANY_REQUESTS,
            [(
                header::RETRY_AFTER,
                HeaderValue::from(self.retry_after_secs()),
            )],
            Json(ApiError {
                error: "rate_limited",
                message: self.message(),
            }),
        )
            .into_response()
    }
}

/// Checks `name` against every source of `state`, through the cache, for `client` (the key
/// from [`client_key`]), and looks up its availability. If that needs a source search and
/// `client` has no uncached check left, nothing is searched and the check is [`RateLimited`].
pub async fn run(
    state: &AppState,
    name: &BandName,
    client: IpAddr,
) -> Result<CheckResult, RateLimited> {
    run_with(state, name, client, true).await
}

/// [`run`] without the availability lookup: the result's `availability` is `None`. For the
/// tries of the generator, which check many names and want each cheap and fast (ADR-33).
pub async fn run_without_availability(
    state: &AppState,
    name: &BandName,
    client: IpAddr,
) -> Result<CheckResult, RateLimited> {
    run_with(state, name, client, false).await
}

async fn run_with(
    state: &AppState,
    name: &BandName,
    client: IpAddr,
    with_availability: bool,
) -> Result<CheckResult, RateLimited> {
    let now = state.now();
    let key = name.normalized();
    let cached = join_all(state.sources.iter().map(|source| async move {
        if is_cached(source.id()) {
            from_cache(state, source.id(), key, now).await
        } else {
            None
        }
    }))
    .await;
    // Uncached: some cached source that would send a request upstream has no fresh entry. A
    // cache error counts as a miss here too. Deezer, never cached, doesn't count (ADR-18).
    let uncached = state.sources.iter().zip(&cached).any(|(source, cached)| {
        cached.is_none() && source.is_configured() && is_cached(source.id())
    });
    if uncached {
        state
            .rate_limiter
            .acquire(client, now)
            .map_err(|retry_after| {
                tracing::info!(
                    key = key.key(),
                    retry_after = ?retry_after,
                    "refused an uncached check: rate limit"
                );
                RateLimited { retry_after }
            })?;
    }

    let availability = async {
        if with_availability {
            Some(crate::availability::lookup(state, name).await)
        } else {
            None
        }
    };
    let answers = join_all(
        state
            .sources
            .iter()
            .zip(cached)
            .map(|(source, cached)| async move {
                let mut answer = match cached {
                    Some(answer) => answer,
                    None => search(state, source.as_ref(), name, now).await,
                };
                if answer.source == SourceId::MusicBrainz {
                    add_listeners(state, &mut answer.outcome, now).await;
                }
                answer
            }),
    );
    let (answers, availability) = tokio::join!(answers, availability);

    let available: Vec<&Answer> = answers
        .iter()
        .filter(|answer| answer.outcome.candidates().is_some())
        .collect();
    let checked_at = available
        .iter()
        .map(|answer| answer.at)
        .min()
        .unwrap_or(now);
    let cacheable: Vec<&&Answer> = available
        .iter()
        .filter(|answer| is_cached(answer.source))
        .collect();
    let cached = !cacheable.is_empty() && cacheable.iter().all(|answer| answer.from_cache);

    let outcomes: Vec<(SourceId, SourceOutcome)> = answers
        .into_iter()
        .map(|answer| (answer.source, answer.outcome))
        .collect();
    let summary = summarize(name.normalized(), &outcomes);
    let verdict = verdict(&summary);
    tracing::debug!(
        key = name.normalized().key(),
        level = ?verdict.level,
        confidence = ?verdict.confidence,
        cached,
        "checked"
    );
    Ok(CheckResult {
        query: name.as_str().to_owned(),
        key: name.normalized().key().to_owned(),
        verdict,
        summary,
        checked_at: rfc3339(checked_at),
        cached,
        availability,
    })
}

/// What one source contributed to a check.
struct Answer {
    source: SourceId,
    outcome: SourceOutcome,
    /// When the source answered (from the cache entry, or just now).
    at: SystemTime,
    from_cache: bool,
}

/// `source`'s answer for `name`, which had no fresh cache entry at `now`: from the source (and
/// then stored), or from the cache if a concurrent search of the same name just stored it.
async fn search(state: &AppState, source: &dyn Source, name: &BandName, now: SystemTime) -> Answer {
    let id = source.id();
    let key = name.normalized();
    if !is_cached(id) {
        // Nothing to share with a concurrent search: each check asks on its own.
        let outcome = source.search(name).await;
        return Answer {
            source: id,
            outcome,
            at: state.now(),
            from_cache: false,
        };
    }
    // One search per source and key at a time. Whoever waited here finds the answer of the
    // search it waited for in the cache (unless that source was unavailable).
    let _flight = state.in_flight.enter(id, key.key()).await;
    if let Some(answer) = from_cache(state, id, key, now).await {
        return answer;
    }
    let outcome = source.search(name).await;
    let at = state.now();
    if let Err(error) = state.cache.put(id, key, &outcome, at).await {
        tracing::warn!(source = %id, key = key.key(), %error, "cannot store a source result");
    }
    Answer {
        source: id,
        outcome,
        at,
        from_cache: false,
    }
}

/// Sets the ListenBrainz listener counts on the MusicBrainz candidates of `outcome` (SPEC
/// §3.7): from the cache where it has a fresh count (or knows ListenBrainz has none), the rest
/// from ListenBrainz in one request. What ListenBrainz answers is stored; when it fails (the
/// client logs why), those counts stay unknown and nothing is stored. A cache error is logged
/// and counts as a miss. Without [`AppState::listenbrainz`] nothing changes.
async fn add_listeners(state: &AppState, outcome: &mut SourceOutcome, now: SystemTime) {
    let Some(listenbrainz) = &state.listenbrainz else {
        return;
    };
    let SourceOutcome::Available { candidates } = outcome else {
        return;
    };
    let mut mbids: Vec<String> = Vec::new();
    for candidate in candidates
        .iter()
        .filter(|c| c.source == SourceId::MusicBrainz)
    {
        let mbid = candidate.source_id.to_ascii_lowercase();
        if !mbids.contains(&mbid) {
            mbids.push(mbid);
        }
    }
    if mbids.is_empty() {
        return;
    }
    let mut known = state
        .cache
        .get_listener_counts(&mbids, now)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the listener counts, asking ListenBrainz");
            HashMap::new()
        });
    let missing: Vec<String> = mbids
        .into_iter()
        .filter(|mbid| !known.contains_key(mbid))
        .collect();
    if !missing.is_empty()
        && let Ok(counts) = listenbrainz.listener_counts(&missing).await
    {
        // Every ID asked for is answered: with its count, or with none.
        let answered: HashMap<String, Option<u64>> = missing
            .into_iter()
            .map(|mbid| {
                let listeners = counts.get(&mbid).and_then(|p| p.listeners);
                (mbid, listeners)
            })
            .collect();
        if let Err(error) = state
            .cache
            .put_listener_counts(&answered, state.now())
            .await
        {
            tracing::warn!(%error, "cannot store the listener counts");
        }
        known.extend(answered);
    }
    for candidate in candidates
        .iter_mut()
        .filter(|c| c.source == SourceId::MusicBrainz)
    {
        if let Some(&Some(listeners)) = known.get(&candidate.source_id.to_ascii_lowercase()) {
            candidate.listeners = Some(listeners);
        }
    }
}

/// A fresh cache entry as an answer. A cache error is logged and counts as a miss.
async fn from_cache(
    state: &AppState,
    id: SourceId,
    key: &NormalizedName,
    now: SystemTime,
) -> Option<Answer> {
    match state.cache.get_fresh(id, key, now).await {
        Ok(entry) => entry.map(|entry| Answer {
            source: id,
            outcome: SourceOutcome::Available {
                candidates: entry.candidates,
            },
            at: entry.fetched_at,
            from_cache: true,
        }),
        Err(error) => {
            tracing::warn!(source = %id, key = key.key(), %error, "cannot read the cache, asking the source");
            None
        }
    }
}

/// The lock of one source and key: held while that search runs.
type FlightLock = Arc<tokio::sync::Mutex<()>>;

/// One lock per source and key that is being searched right now (single flight).
#[derive(Debug, Default)]
pub(crate) struct InFlight {
    locks: Mutex<HashMap<(SourceId, String), FlightLock>>,
}

impl InFlight {
    /// Waits until no other search of `source` for `key` runs, and holds that until the
    /// returned guard is dropped.
    async fn enter(self: &Arc<Self>, source: SourceId, key: &str) -> Flight {
        let id = (source, key.to_owned());
        let lock = Arc::clone(
            self.locks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(id.clone())
                .or_default(),
        );
        let guard = Arc::clone(&lock).lock_owned().await;
        Flight {
            in_flight: Arc::clone(self),
            id,
            lock,
            guard: Some(guard),
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.locks.lock().unwrap().len()
    }
}

/// A running search: dropping it lets the next one for the same source and key start, and
/// forgets the lock when nobody else waits for it.
struct Flight {
    in_flight: Arc<InFlight>,
    id: (SourceId, String),
    lock: FlightLock,
    guard: Option<tokio::sync::OwnedMutexGuard<()>>,
}

impl Drop for Flight {
    fn drop(&mut self) {
        let mut locks = self
            .in_flight
            .locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.guard.take();
        // Clones are only taken under `locks`: two left (the map's and ours) means no waiter.
        if Arc::strong_count(&self.lock) == 2 {
            locks.remove(&self.id);
        }
    }
}

/// `time` as RFC 3339 in UTC, whole seconds: `2026-01-01T00:00:00Z`. Times before 1970 are
/// shown as 1970.
pub(crate) fn rfc3339(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn rfc3339_formats_utc_to_the_second() {
        assert_eq!(rfc3339(at(0)), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(at(1_767_225_600)), "2026-01-01T00:00:00Z");
        assert_eq!(rfc3339(at(951_782_400)), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339(at(1_709_251_199)), "2024-02-29T23:59:59Z");
        assert_eq!(rfc3339(at(1_798_761_599)), "2026-12-31T23:59:59Z");
        assert_eq!(
            rfc3339(at(1_767_225_600) + Duration::from_millis(999)),
            "2026-01-01T00:00:00Z"
        );
        assert_eq!(
            rfc3339(UNIX_EPOCH - Duration::from_secs(1)),
            "1970-01-01T00:00:00Z"
        );
    }

    #[tokio::test]
    async fn in_flight_serializes_one_key_and_forgets_finished_ones() {
        let in_flight = Arc::new(InFlight::default());
        let first = in_flight.enter(SourceId::MusicBrainz, "blackbird").await;
        // Another source or key doesn't wait.
        let other = in_flight.enter(SourceId::Discogs, "blackbird").await;
        assert_eq!(in_flight.len(), 2);
        drop(other);
        assert_eq!(in_flight.len(), 1);

        let waiter = {
            let in_flight = Arc::clone(&in_flight);
            tokio::spawn(async move {
                let _second = in_flight.enter(SourceId::MusicBrainz, "blackbird").await;
            })
        };
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished());
        drop(first);
        waiter.await.unwrap();
        assert_eq!(in_flight.len(), 0);
    }
}
