//! The source results cache (SPEC §8.1, ADR-4): SQLite, keyed by source and normalized key.
//!
//! Each row holds one source's candidates for one [`NormalizedName::key`] as JSON, with the
//! time the source answered. Entries are fresh for [`TTL`] (7 days). Only available outcomes
//! are stored, so an outage is retried on the next check. The verdict is never stored: it is
//! computed from the cached candidates on every request, so retuned rules apply to old entries.
//!
//! The current time is a parameter of [`Cache::get_fresh`] and [`Cache::put`], so callers use
//! one timestamp per request and tests control expiry.
//!
//! Availability results (domains, later handles) have a table of their own, keyed by platform
//! and handle, fresh for [`AVAILABILITY_TTL`] (1 day); only known answers are stored
//! ([`Cache::get_availability`], [`Cache::put_availability`], ADR-33).
//!
//! Deezer's results are never stored ([`is_cached`]). ListenBrainz listener counts have a
//! table of their own, one row per MusicBrainz artist ([`Cache::get_listener_counts`],
//! [`Cache::put_listener_counts`]), with the same [`TTL`]: the MusicBrainz results are stored
//! as the search returned them, without counts, so a ListenBrainz outage is never frozen
//! into them for a week (ADR-16, ADR-18).
//!
//! # Storage
//!
//! The file is opened in WAL mode: readers never block the writer or each other, and SQLite
//! serializes the writes. A small pool ([`Cache::MAX_CONNECTIONS`]) serves concurrent checks;
//! a write that finds the database locked waits up to [`Cache::BUSY_TIMEOUT`]. `synchronous =
//! NORMAL` can lose the last writes on power loss but never corrupts the file, which is fine
//! for a cache. One machine is the only writer (ADR-6). Migrations in `migrations/` are
//! embedded in the binary and run on open.

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::Row;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use ubn_core::{
    Availability, AvailabilityTarget, Candidate, NormalizedName, SourceId, SourceOutcome,
};

/// How long a cached source result stays fresh (SPEC §8.1). An entry is fresh while it is
/// younger than this: exactly 7 days after it was fetched it is a miss.
pub const TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How long a cached availability result stays fresh (SPEC §8.1, ADR-33): 1 day. A domain
/// changes hands rarely, so a day keeps the registries out of most checks. It is shorter than
/// [`TTL`] because a visitor acts on "free" (goes and registers it), and the answer shouldn't
/// be a week old when they do.
pub const AVAILABILITY_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether `source`'s results are cached. Deezer's never are: its API terms allow no local
/// copy of its content (ADR-17, ADR-18), so Deezer is asked on every check.
pub const fn is_cached(source: SourceId) -> bool {
    !matches!(source, SourceId::Deezer)
}

/// A fresh cached result: the candidates a source returned, and when it returned them.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheEntry {
    /// The source's candidates for the key. Empty if it knew no artist by that name.
    pub candidates: Vec<Candidate>,
    /// When the source answered (whole seconds), for the result's `checked_at`.
    pub fetched_at: SystemTime,
}

/// The cache database: cheap to clone, all clones share one connection pool.
#[derive(Debug, Clone)]
pub struct Cache {
    pool: SqlitePool,
}

impl Cache {
    /// Most open connections to the database file.
    pub const MAX_CONNECTIONS: u32 = 4;
    /// How long a statement waits for a lock held by another connection before failing.
    pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

    /// Opens the database at `path`, creating it and its parent directory if missing, and
    /// runs the migrations.
    pub async fn open(path: &Path) -> Result<Self, CacheError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|source| CacheError::CreateDir {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Self::BUSY_TIMEOUT);
        let pool = SqlitePoolOptions::new()
            .max_connections(Self::MAX_CONNECTIONS)
            .connect_with(options)
            .await?;
        Self::migrated(pool).await
    }

    /// A fresh, empty in-memory cache, for tests. It lives as long as the cache and its clones.
    pub async fn in_memory() -> Result<Self, CacheError> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")?;
        // Every connection to `:memory:` is its own database: keep exactly one, forever.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .min_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options)
            .await?;
        Self::migrated(pool).await
    }

    async fn migrated(pool: SqlitePool) -> Result<Self, CacheError> {
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    /// The cached result of `source` for `name`, if there is one younger than [`TTL`] at
    /// `now`. A row that can't be decoded (e.g. written by an incompatible version) is a miss.
    pub async fn get_fresh(
        &self,
        source: SourceId,
        name: &NormalizedName,
        now: SystemTime,
    ) -> Result<Option<CacheEntry>, CacheError> {
        let row = sqlx::query(
            "SELECT candidates, fetched_at FROM source_results WHERE source = ?1 AND key = ?2",
        )
        .bind(source.as_str())
        .bind(name.key())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };

        let fetched_at = match row.try_get::<i64, _>("fetched_at") {
            Ok(secs) => secs,
            Err(error) => {
                tracing::warn!(%source, key = name.key(), %error, "unreadable cache row, ignored");
                return Ok(None);
            }
        };
        if unix_seconds(now) >= fetched_at.saturating_add(TTL.as_secs() as i64) {
            return Ok(None);
        }
        let candidates = row
            .try_get::<String, _>("candidates")
            .map_err(|error| error.to_string())
            .and_then(|json| {
                serde_json::from_str::<Vec<Candidate>>(&json).map_err(|error| error.to_string())
            });
        match (candidates, u64::try_from(fetched_at)) {
            (Ok(candidates), Ok(secs)) => Ok(Some(CacheEntry {
                candidates,
                fetched_at: UNIX_EPOCH + Duration::from_secs(secs),
            })),
            (Err(error), _) => {
                tracing::warn!(%source, key = name.key(), %error, "undecodable cache row, ignored");
                Ok(None)
            }
            (_, Err(_)) => {
                tracing::warn!(%source, key = name.key(), fetched_at, "cache row before 1970, ignored");
                Ok(None)
            }
        }
    }

    /// Stores what `source` answered for `name` at `now`, replacing any earlier entry.
    /// An unavailable outcome is not stored (SPEC §8.1) and leaves an earlier entry alone, and
    /// neither is anything of a source that is never cached ([`is_cached`]).
    pub async fn put(
        &self,
        source: SourceId,
        name: &NormalizedName,
        outcome: &SourceOutcome,
        now: SystemTime,
    ) -> Result<(), CacheError> {
        let Some(candidates) = outcome.candidates().filter(|_| is_cached(source)) else {
            return Ok(());
        };
        let json = serde_json::to_string(candidates).map_err(CacheError::Encode)?;
        sqlx::query(
            "INSERT INTO source_results (source, key, candidates, fetched_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (source, key)
             DO UPDATE SET candidates = excluded.candidates, fetched_at = excluded.fetched_at",
        )
        .bind(source.as_str())
        .bind(name.key())
        .bind(json)
        .bind(unix_seconds(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The fresh ListenBrainz listener counts (at `now`) among `mbids` (lower case): `Some`
    /// count, or `None` when ListenBrainz said it has no data on the artist. IDs without a
    /// fresh entry are not in the map; an undecodable row is a miss.
    pub async fn get_listener_counts(
        &self,
        mbids: &[String],
        now: SystemTime,
    ) -> Result<HashMap<String, Option<u64>>, CacheError> {
        let mut found = HashMap::new();
        if mbids.is_empty() {
            return Ok(found);
        }
        let placeholders = vec!["?"; mbids.len()].join(", ");
        let sql = format!(
            "SELECT mbid, listeners, fetched_at FROM listener_counts WHERE mbid IN ({placeholders})"
        );
        // Only `?` placeholders are formatted in; the IDs are bound.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
        for mbid in mbids {
            query = query.bind(mbid);
        }
        let oldest_fresh = unix_seconds(now).saturating_sub(TTL.as_secs() as i64);
        for row in query.fetch_all(&self.pool).await? {
            let decoded = (
                row.try_get::<String, _>("mbid"),
                row.try_get::<Option<i64>, _>("listeners"),
                row.try_get::<i64, _>("fetched_at"),
            );
            match decoded {
                (Ok(mbid), Ok(listeners), Ok(fetched_at)) if fetched_at > oldest_fresh => {
                    let listeners = listeners.and_then(|n| u64::try_from(n).ok());
                    found.insert(mbid, listeners);
                }
                (Ok(_), Ok(_), Ok(_)) => {}
                _ => tracing::warn!("unreadable listener count row, ignored"),
            }
        }
        Ok(found)
    }

    /// Stores ListenBrainz's answer for `counts` (MBID in lower case → listeners, `None` for
    /// no data), fetched at `now`, replacing older entries. Only call it when ListenBrainz
    /// answered.
    pub async fn put_listener_counts(
        &self,
        counts: &HashMap<String, Option<u64>>,
        now: SystemTime,
    ) -> Result<(), CacheError> {
        let mut tx = self.pool.begin().await?;
        for (mbid, listeners) in counts {
            sqlx::query(
                "INSERT INTO listener_counts (mbid, listeners, fetched_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (mbid)
                 DO UPDATE SET listeners = excluded.listeners, fetched_at = excluded.fetched_at",
            )
            .bind(mbid)
            .bind(listeners.map(|n| i64::try_from(n).unwrap_or(i64::MAX)))
            .bind(unix_seconds(now))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// The cached availability of `target`, if there is one younger than [`AVAILABILITY_TTL`]
    /// at `now`. A row that can't be decoded, or whose answer isn't known, is a miss.
    pub async fn get_availability(
        &self,
        target: &AvailabilityTarget,
        now: SystemTime,
    ) -> Result<Option<Availability>, CacheError> {
        let row = sqlx::query(
            "SELECT result, fetched_at FROM availability_results
             WHERE platform = ?1 AND handle = ?2",
        )
        .bind(target.platform.as_str())
        .bind(&target.handle)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let decoded = (
            row.try_get::<String, _>("result"),
            row.try_get::<i64, _>("fetched_at"),
        );
        let (Ok(json), Ok(fetched_at)) = decoded else {
            tracing::warn!(platform = %target.platform, handle = target.handle, "unreadable availability row, ignored");
            return Ok(None);
        };
        if unix_seconds(now) >= fetched_at.saturating_add(AVAILABILITY_TTL.as_secs() as i64) {
            return Ok(None);
        }
        match serde_json::from_str::<Availability>(&json) {
            Ok(result) if result.status.is_known() => Ok(Some(result)),
            Ok(_) | Err(_) => {
                tracing::warn!(platform = %target.platform, handle = target.handle, "undecodable availability row, ignored");
                Ok(None)
            }
        }
    }

    /// Stores `result`, fetched at `now`, replacing any earlier entry. An unknown result is
    /// not stored (SPEC §8.1) and leaves an earlier entry alone.
    pub async fn put_availability(
        &self,
        result: &Availability,
        now: SystemTime,
    ) -> Result<(), CacheError> {
        if !result.status.is_known() {
            return Ok(());
        }
        let json = serde_json::to_string(result).map_err(CacheError::Encode)?;
        sqlx::query(
            "INSERT INTO availability_results (platform, handle, result, fetched_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (platform, handle)
             DO UPDATE SET result = excluded.result, fetched_at = excluded.fetched_at",
        )
        .bind(result.platform.as_str())
        .bind(&result.handle)
        .bind(json)
        .bind(unix_seconds(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

/// `time` in whole seconds since the unix epoch; times before it count as 0.
fn unix_seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

/// The cache database couldn't be opened, migrated, read or written.
#[derive(Debug)]
pub enum CacheError {
    /// The database's directory couldn't be created.
    CreateDir {
        path: String,
        source: std::io::Error,
    },
    /// SQLite reported an error.
    Database(sqlx::Error),
    /// A migration failed.
    Migrate(sqlx::migrate::MigrateError),
    /// Candidates couldn't be serialized.
    Encode(serde_json::Error),
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CacheError::CreateDir { path, source } => {
                write!(f, "cannot create the cache directory {path}: {source}")
            }
            CacheError::Database(error) => write!(f, "cache database error: {error}"),
            CacheError::Migrate(error) => write!(f, "cache migration failed: {error}"),
            CacheError::Encode(error) => write!(f, "cannot encode cached candidates: {error}"),
        }
    }
}

impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CacheError::CreateDir { source, .. } => Some(source),
            CacheError::Database(error) => Some(error),
            CacheError::Migrate(error) => Some(error),
            CacheError::Encode(error) => Some(error),
        }
    }
}

impl From<sqlx::Error> for CacheError {
    fn from(error: sqlx::Error) -> Self {
        CacheError::Database(error)
    }
}

impl From<sqlx::migrate::MigrateError> for CacheError {
    fn from(error: sqlx::migrate::MigrateError) -> Self {
        CacheError::Migrate(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ubn_core::{AvailabilityStatus, UnavailableReason, UnknownReason, normalize};

    /// A fixed "now": 2026-01-01T00:00:00Z.
    fn t0() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_767_225_600)
    }

    fn name(s: &str) -> NormalizedName {
        normalize(s).unwrap()
    }

    fn candidate(source: SourceId, id: &str, name: &str) -> Candidate {
        Candidate {
            source,
            source_id: id.into(),
            name: name.into(),
            url: format!("https://example.org/{id}"),
            kind: None,
            country: Some("GB".into()),
            begin_year: Some(1999),
            end_year: None,
            release_count: Some(4),
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners: None,
            links: vec![],
        }
    }

    fn available(candidates: Vec<Candidate>) -> SourceOutcome {
        SourceOutcome::Available { candidates }
    }

    async fn cache() -> Cache {
        Cache::in_memory().await.unwrap()
    }

    #[tokio::test]
    async fn miss_when_nothing_is_stored() {
        let cache = cache().await;
        let got = cache
            .get_fresh(SourceId::MusicBrainz, &name("Blackbird"), t0())
            .await
            .unwrap();
        assert_eq!(got, None);
    }

    #[tokio::test]
    async fn hit_returns_the_stored_candidates_and_time() {
        let cache = cache().await;
        let candidates = vec![candidate(SourceId::MusicBrainz, "mb-1", "Blackbird")];
        cache
            .put(
                SourceId::MusicBrainz,
                &name("Blackbird"),
                &available(candidates.clone()),
                t0(),
            )
            .await
            .unwrap();

        let got = cache
            .get_fresh(
                SourceId::MusicBrainz,
                &name("Blackbird"),
                t0() + Duration::from_secs(60),
            )
            .await
            .unwrap();
        assert_eq!(
            got,
            Some(CacheEntry {
                candidates,
                fetched_at: t0()
            })
        );
    }

    #[tokio::test]
    async fn an_empty_answer_is_cached_too() {
        let cache = cache().await;
        let key = name("Nobody Has This Name");
        cache
            .put(SourceId::Discogs, &key, &available(vec![]), t0())
            .await
            .unwrap();
        let got = cache
            .get_fresh(SourceId::Discogs, &key, t0())
            .await
            .unwrap();
        assert_eq!(got.map(|entry| entry.candidates), Some(vec![]));
    }

    #[tokio::test]
    async fn entries_expire_exactly_seven_days_after_fetching() {
        let cache = cache().await;
        let key = name("Blackbird");
        cache
            .put(SourceId::MusicBrainz, &key, &available(vec![]), t0())
            .await
            .unwrap();

        let just_before = t0() + TTL - Duration::from_secs(1);
        assert!(
            cache
                .get_fresh(SourceId::MusicBrainz, &key, just_before)
                .await
                .unwrap()
                .is_some()
        );
        for later in [t0() + TTL, t0() + TTL + Duration::from_secs(1)] {
            assert_eq!(
                cache
                    .get_fresh(SourceId::MusicBrainz, &key, later)
                    .await
                    .unwrap(),
                None
            );
        }
    }

    #[test]
    fn ttl_is_seven_days() {
        assert_eq!(TTL, Duration::from_secs(604_800));
    }

    #[tokio::test]
    async fn unavailable_outcomes_are_not_stored() {
        let cache = cache().await;
        let key = name("Blackbird");
        let unavailable = SourceOutcome::Unavailable {
            reason: UnavailableReason::Timeout,
            message: "no answer in 8 s".into(),
        };
        cache
            .put(SourceId::Discogs, &key, &unavailable, t0())
            .await
            .unwrap();
        assert_eq!(
            cache
                .get_fresh(SourceId::Discogs, &key, t0())
                .await
                .unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn unavailable_outcomes_keep_an_earlier_entry() {
        let cache = cache().await;
        let key = name("Blackbird");
        let candidates = vec![candidate(SourceId::Discogs, "42", "Blackbird")];
        cache
            .put(
                SourceId::Discogs,
                &key,
                &available(candidates.clone()),
                t0(),
            )
            .await
            .unwrap();
        let unavailable = SourceOutcome::Unavailable {
            reason: UnavailableReason::Error,
            message: "HTTP 502".into(),
        };
        cache
            .put(
                SourceId::Discogs,
                &key,
                &unavailable,
                t0() + Duration::from_secs(10),
            )
            .await
            .unwrap();

        let got = cache
            .get_fresh(SourceId::Discogs, &key, t0())
            .await
            .unwrap();
        assert_eq!(got.map(|entry| entry.candidates), Some(candidates));
    }

    #[tokio::test]
    async fn keys_are_normalized_names() {
        let cache = cache().await;
        let candidates = vec![candidate(SourceId::MusicBrainz, "mb-1", "Blackbird")];
        cache
            .put(
                SourceId::MusicBrainz,
                &name("blackbird"),
                &available(candidates.clone()),
                t0(),
            )
            .await
            .unwrap();

        for spelling in ["The Blackbird", "BLACKBIRD!", "  blackbird "] {
            let got = cache
                .get_fresh(SourceId::MusicBrainz, &name(spelling), t0())
                .await
                .unwrap();
            assert_eq!(
                got.map(|entry| entry.candidates).as_ref(),
                Some(&candidates),
                "{spelling:?} should hit the entry for `blackbird`"
            );
        }
    }

    #[tokio::test]
    async fn sources_are_kept_apart() {
        let cache = cache().await;
        let key = name("Blackbird");
        let mb = vec![candidate(SourceId::MusicBrainz, "mb-1", "Blackbird")];
        let discogs = vec![candidate(SourceId::Discogs, "42", "Blackbird (2)")];
        cache
            .put(SourceId::MusicBrainz, &key, &available(mb.clone()), t0())
            .await
            .unwrap();
        assert_eq!(
            cache
                .get_fresh(SourceId::Discogs, &key, t0())
                .await
                .unwrap(),
            None
        );
        cache
            .put(SourceId::Discogs, &key, &available(discogs.clone()), t0())
            .await
            .unwrap();

        let get = async |source| {
            cache
                .get_fresh(source, &key, t0())
                .await
                .unwrap()
                .map(|entry| entry.candidates)
        };
        assert_eq!(get(SourceId::MusicBrainz).await, Some(mb));
        assert_eq!(get(SourceId::Discogs).await, Some(discogs));
    }

    #[tokio::test]
    async fn a_new_put_replaces_the_entry_and_its_time() {
        let cache = cache().await;
        let key = name("Blackbird");
        cache
            .put(
                SourceId::MusicBrainz,
                &key,
                &available(vec![candidate(SourceId::MusicBrainz, "old", "Blackbird")]),
                t0(),
            )
            .await
            .unwrap();
        let later = t0() + Duration::from_secs(6 * 24 * 60 * 60);
        let newer = vec![candidate(SourceId::MusicBrainz, "new", "Blackbird")];
        cache
            .put(
                SourceId::MusicBrainz,
                &key,
                &available(newer.clone()),
                later,
            )
            .await
            .unwrap();

        // Fresh past the first entry's expiry, because the second put restarted the clock.
        let got = cache
            .get_fresh(SourceId::MusicBrainz, &key, t0() + TTL)
            .await
            .unwrap();
        assert_eq!(
            got,
            Some(CacheEntry {
                candidates: newer,
                fetched_at: later
            })
        );
    }

    #[tokio::test]
    async fn an_undecodable_row_is_a_miss() {
        let cache = cache().await;
        let fetched_at = unix_seconds(t0());
        for (key, candidates) in [
            ("broken json", "[{\"source\":"),
            ("not a list", "{\"source\":\"musicbrainz\"}"),
            (
                "unknown source",
                "[{\"source\":\"bandcamp\",\"source_id\":\"1\",\"name\":\"x\",\"url\":\"u\"}]",
            ),
        ] {
            sqlx::query(
                "INSERT INTO source_results (source, key, candidates, fetched_at) VALUES (?1, ?2, ?3, ?4)",
            )
            .bind("musicbrainz")
            .bind(key)
            .bind(candidates)
            .bind(fetched_at)
            .execute(&cache.pool)
            .await
            .unwrap();

            let got = cache
                .get_fresh(SourceId::MusicBrainz, &name(key), t0())
                .await
                .unwrap();
            assert_eq!(got, None, "{key}");
        }
    }

    #[tokio::test]
    async fn a_row_with_a_bad_time_is_a_miss() {
        let cache = cache().await;
        sqlx::query(
            "INSERT INTO source_results (source, key, candidates, fetched_at) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind("discogs")
        .bind("blackbird")
        .bind("[]")
        .bind("yesterday")
        .execute(&cache.pool)
        .await
        .unwrap();
        let got = cache
            .get_fresh(SourceId::Discogs, &name("Blackbird"), t0())
            .await
            .unwrap();
        assert_eq!(got, None);
    }

    #[tokio::test]
    async fn open_creates_the_file_and_its_directory_and_keeps_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("cache.sqlite");
        let key = name("Blackbird");
        let candidates = vec![candidate(SourceId::MusicBrainz, "mb-1", "Blackbird")];

        let cache = Cache::open(&path).await.unwrap();
        assert!(path.is_file());
        cache
            .put(
                SourceId::MusicBrainz,
                &key,
                &available(candidates.clone()),
                t0(),
            )
            .await
            .unwrap();
        cache.pool.close().await;

        // Reopening runs the (already applied) migrations again and finds the entry.
        let reopened = Cache::open(&path).await.unwrap();
        let got = reopened
            .get_fresh(SourceId::MusicBrainz, &key, t0())
            .await
            .unwrap();
        assert_eq!(got.map(|entry| entry.candidates), Some(candidates));
        let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&reopened.pool)
            .await
            .unwrap();
        assert_eq!(journal, "wal");
        reopened.pool.close().await;
    }

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[tokio::test]
    async fn deezer_results_are_never_stored() {
        assert!(!is_cached(SourceId::Deezer));
        for source in [
            SourceId::MusicBrainz,
            SourceId::Discogs,
            SourceId::Spotify,
            SourceId::LastFm,
        ] {
            assert!(is_cached(source), "{source}");
        }
        let cache = cache().await;
        let key = name("Blackbird");
        let outcome = available(vec![candidate(SourceId::Deezer, "1", "Blackbird")]);
        cache
            .put(SourceId::Deezer, &key, &outcome, t0())
            .await
            .unwrap();
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_results")
            .fetch_one(&cache.pool)
            .await
            .unwrap();
        assert_eq!(rows, 0);
        assert_eq!(
            cache.get_fresh(SourceId::Deezer, &key, t0()).await.unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn listener_counts_are_stored_per_artist_with_no_data_too() {
        let cache = cache().await;
        let none = cache
            .get_listener_counts(&ids(&["a", "b"]), t0())
            .await
            .unwrap();
        assert!(none.is_empty());
        let counts = HashMap::from([("a".to_owned(), Some(185_037)), ("b".to_owned(), None)]);
        cache.put_listener_counts(&counts, t0()).await.unwrap();

        let got = cache
            .get_listener_counts(&ids(&["a", "b", "c"]), t0() + Duration::from_secs(60))
            .await
            .unwrap();
        assert_eq!(got, counts);
        // Nothing asked, nothing read.
        assert!(
            cache
                .get_listener_counts(&[], t0())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn listener_counts_expire_after_the_ttl_and_are_replaced() {
        let cache = cache().await;
        let first = HashMap::from([("a".to_owned(), Some(10))]);
        cache.put_listener_counts(&first, t0()).await.unwrap();
        let just_fresh = t0() + TTL - Duration::from_secs(1);
        let got = cache
            .get_listener_counts(&ids(&["a"]), just_fresh)
            .await
            .unwrap();
        assert_eq!(got, first);
        let expired = cache
            .get_listener_counts(&ids(&["a"]), t0() + TTL)
            .await
            .unwrap();
        assert!(expired.is_empty());
        let second = HashMap::from([("a".to_owned(), Some(12))]);
        cache
            .put_listener_counts(&second, t0() + TTL)
            .await
            .unwrap();
        let got = cache
            .get_listener_counts(&ids(&["a"]), t0() + TTL)
            .await
            .unwrap();
        assert_eq!(got, second);
    }
    fn domain_result(handle: &str, tld: &str, status: AvailabilityStatus) -> Availability {
        AvailabilityTarget::domain(handle, tld).with_status(status)
    }

    #[tokio::test]
    async fn availability_hits_return_what_was_stored() {
        let cache = cache().await;
        let taken = domain_result("blackbird", "com", AvailabilityStatus::Taken);
        let free = domain_result("blackbird", "band", AvailabilityStatus::Free);
        cache.put_availability(&taken, t0()).await.unwrap();
        cache.put_availability(&free, t0()).await.unwrap();
        let later = t0() + Duration::from_secs(60);
        let get = |target: AvailabilityTarget| {
            let cache = cache.clone();
            async move { cache.get_availability(&target, later).await.unwrap() }
        };
        assert_eq!(
            get(AvailabilityTarget::domain("blackbird", "com")).await,
            Some(taken)
        );
        assert_eq!(
            get(AvailabilityTarget::domain("blackbird", "band")).await,
            Some(free)
        );
        assert_eq!(
            get(AvailabilityTarget::domain("blackbird", "music")).await,
            None
        );
        assert_eq!(get(AvailabilityTarget::domain("weezer", "com")).await, None);
    }

    #[tokio::test]
    async fn availability_expires_exactly_one_day_after_fetching() {
        let cache = cache().await;
        let target = AvailabilityTarget::domain("blackbird", "com");
        cache
            .put_availability(&target.with_status(AvailabilityStatus::Free), t0())
            .await
            .unwrap();
        let just_before = t0() + AVAILABILITY_TTL - Duration::from_secs(1);
        assert!(
            cache
                .get_availability(&target, just_before)
                .await
                .unwrap()
                .is_some()
        );
        let at_expiry = t0() + AVAILABILITY_TTL;
        assert_eq!(
            cache.get_availability(&target, at_expiry).await.unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn an_unknown_availability_is_not_stored_and_keeps_the_older_entry() {
        let cache = cache().await;
        let target = AvailabilityTarget::domain("blackbird", "com");
        let unknown = target.with_status(AvailabilityStatus::Unknown {
            reason: UnknownReason::Timeout,
        });
        cache.put_availability(&unknown, t0()).await.unwrap();
        assert_eq!(cache.get_availability(&target, t0()).await.unwrap(), None);

        let taken = target.with_status(AvailabilityStatus::Taken);
        cache.put_availability(&taken, t0()).await.unwrap();
        cache
            .put_availability(&unknown, t0() + Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(
            cache.get_availability(&target, t0()).await.unwrap(),
            Some(taken)
        );
    }

    #[tokio::test]
    async fn a_newer_availability_replaces_the_older_one() {
        let cache = cache().await;
        let target = AvailabilityTarget::domain("blackbird", "com");
        cache
            .put_availability(&target.with_status(AvailabilityStatus::Free), t0())
            .await
            .unwrap();
        let taken = target.with_status(AvailabilityStatus::Taken);
        cache
            .put_availability(&taken, t0() + Duration::from_secs(10))
            .await
            .unwrap();
        assert_eq!(
            cache
                .get_availability(&target, t0() + Duration::from_secs(20))
                .await
                .unwrap(),
            Some(taken)
        );
    }

    #[tokio::test]
    async fn an_undecodable_availability_row_is_a_miss() {
        let cache = cache().await;
        sqlx::query(
            "INSERT INTO availability_results (platform, handle, result, fetched_at)
             VALUES ('domain', 'blackbird.com', 'not json', ?1)",
        )
        .bind(unix_seconds(t0()))
        .execute(&cache.pool)
        .await
        .unwrap();
        let target = AvailabilityTarget::domain("blackbird", "com");
        assert_eq!(cache.get_availability(&target, t0()).await.unwrap(), None);
    }
}
