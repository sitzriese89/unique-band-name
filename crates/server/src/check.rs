//! `GET /api/check?name=<name>` (SPEC §7): one name against every source, with the verdict.
//!
//! For each source, concurrently: a fresh cache entry is used as it is; otherwise the source is
//! searched and an available answer is stored (SPEC §8.1). Then `ubn_core` summarizes the
//! outcomes and gives the verdict (ADR-2): this module holds no matching rules.
//!
//! - An unavailable source makes the result partial, never an error: the response is still
//!   `200`, and the verdict's `confidence` says how much it rests on. With no source available
//!   it is `none`.
//! - A cache that can't be read or written is logged and treated as a miss: the check goes to
//!   the sources instead, and never fails because of the cache.
//! - Two checks of the same name at once search each source only once: the second waits for
//!   the first, then finds its answer in the cache (single flight, per source and key).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use sources::Source;
use ubn_core::{
    BandName, MatchSummary, NameError, NormalizedName, SourceId, SourceOutcome, Verdict, summarize,
    verdict,
};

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
    /// `true` when at least one source is available and every available source's answer came
    /// from the cache. `false` when any available answer is new, and when no source was
    /// available. Unavailable sources are never cached, so they were asked again; for a source
    /// that isn't configured (Discogs without a token) that costs no upstream call.
    pub cached: bool,
    // `variants` (SPEC §6.2) joins here with M2.2.
}

/// The query string of `GET /api/check`.
#[derive(Debug, Deserialize)]
pub(crate) struct CheckParams {
    name: Option<String>,
}

/// `GET /api/check?name=<name>`: `200` with a [`CheckResult`], or `400` with an [`ApiError`]
/// when the name is missing or invalid.
pub(crate) async fn check(
    State(state): State<AppState>,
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
        Err(error) => {
            let code = match error {
                NameError::Empty => "empty_name",
                NameError::TooLong => "name_too_long",
                NameError::NothingToCompare => "nothing_to_compare",
            };
            return bad_request(code, error.to_string());
        }
    };
    Json(run(&state, &name).await).into_response()
}

fn bad_request(error: &'static str, message: String) -> Response {
    (StatusCode::BAD_REQUEST, Json(ApiError { error, message })).into_response()
}

/// Checks `name` against every source of `state`, through the cache.
pub async fn run(state: &AppState, name: &BandName) -> CheckResult {
    let now = state.now();
    let answers = join_all(
        state
            .sources
            .iter()
            .map(|source| answer(state, source.as_ref(), name, now)),
    )
    .await;

    let available: Vec<&Answer> = answers
        .iter()
        .filter(|answer| answer.outcome.candidates().is_some())
        .collect();
    let checked_at = available
        .iter()
        .map(|answer| answer.at)
        .min()
        .unwrap_or(now);
    let cached = !available.is_empty() && available.iter().all(|answer| answer.from_cache);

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
    CheckResult {
        query: name.as_str().to_owned(),
        key: name.normalized().key().to_owned(),
        verdict,
        summary,
        checked_at: rfc3339(checked_at),
        cached,
    }
}

/// What one source contributed to a check.
struct Answer {
    source: SourceId,
    outcome: SourceOutcome,
    /// When the source answered (from the cache entry, or just now).
    at: SystemTime,
    from_cache: bool,
}

/// `source`'s answer for `name`: from the cache if fresh at `now`, else from the source (and
/// then stored).
async fn answer(state: &AppState, source: &dyn Source, name: &BandName, now: SystemTime) -> Answer {
    let id = source.id();
    let key = name.normalized();
    if let Some(answer) = from_cache(state, id, key, now).await {
        return answer;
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
