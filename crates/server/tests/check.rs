//! Integration tests for `GET /api/check` with fake sources (ADR-8: no real APIs).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::{Cache, TTL};
use server::{AppState, Config, app};
use sources::Source;
use tower::ServiceExt;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason};

/// A source that answers with a scripted outcome and counts its searches.
struct Fake {
    id: SourceId,
    outcome: Mutex<SourceOutcome>,
    calls: AtomicUsize,
    delay: Duration,
}

impl Fake {
    fn new(id: SourceId, outcome: SourceOutcome) -> Arc<Self> {
        Self::slow(id, outcome, Duration::ZERO)
    }

    fn slow(id: SourceId, outcome: SourceOutcome, delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            id,
            outcome: Mutex::new(outcome),
            calls: AtomicUsize::new(0),
            delay,
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn answer(&self, outcome: SourceOutcome) {
        *self.outcome.lock().unwrap() = outcome;
    }
}

#[async_trait]
impl Source for Fake {
    fn id(&self) -> SourceId {
        self.id
    }

    async fn search(&self, _name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        self.outcome.lock().unwrap().clone()
    }
}

fn candidate(source: SourceId, id: &str, name: &str, releases: Option<u32>) -> Candidate {
    Candidate {
        source,
        source_id: id.into(),
        name: name.into(),
        url: format!("https://example.org/{source}/{id}"),
        kind: None,
        country: Some("GB".into()),
        begin_year: Some(1998),
        end_year: None,
        release_count: releases,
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

fn unavailable(reason: UnavailableReason) -> SourceOutcome {
    SourceOutcome::Unavailable {
        reason,
        message: "the fake is down".into(),
    }
}

/// MusicBrainz knows a prolific Blackbird, a near one and an unrelated name; Discogs a
/// small, unlinked Blackbird.
fn blackbirds_mb() -> SourceOutcome {
    available(vec![
        candidate(SourceId::MusicBrainz, "mb-1", "Blackbird", Some(12)),
        candidate(SourceId::MusicBrainz, "mb-2", "Blackbirds", None),
        candidate(SourceId::MusicBrainz, "mb-3", "Völkerball", None),
    ])
}

fn blackbirds_discogs() -> SourceOutcome {
    available(vec![candidate(
        SourceId::Discogs,
        "42",
        "Blackbird",
        Some(1),
    )])
}

/// A fixed "now": 2026-01-01T00:00:00Z.
fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_767_225_600)
}

struct Harness {
    router: Router,
    mb: Arc<Fake>,
    discogs: Arc<Fake>,
    now: Arc<Mutex<SystemTime>>,
}

impl Harness {
    async fn new(mb: Arc<Fake>, discogs: Arc<Fake>) -> Self {
        Self::with_cache(mb, discogs, Cache::in_memory().await.unwrap())
    }

    fn with_cache(mb: Arc<Fake>, discogs: Arc<Fake>, cache: Cache) -> Self {
        let now = Arc::new(Mutex::new(t0()));
        let clock = {
            let now = Arc::clone(&now);
            Arc::new(move || *now.lock().unwrap())
        };
        let sources: Vec<Arc<dyn Source>> = vec![mb.clone(), discogs.clone()];
        let state = AppState::new(cache, sources).with_clock(clock);
        let router = app(&Config::default(), state);
        Self {
            router,
            mb,
            discogs,
            now,
        }
    }

    fn advance(&self, by: Duration) {
        *self.now.lock().unwrap() += by;
    }

    async fn get(&self, uri: &str) -> (StatusCode, Value) {
        let response = self
            .router
            .clone()
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/json"),
            "{uri}"
        );
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn check(&self, name_query: &str) -> Value {
        let (status, body) = self.get(&format!("/api/check?name={name_query}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }
}

async fn all_ok() -> Harness {
    Harness::new(
        Fake::new(SourceId::MusicBrainz, blackbirds_mb()),
        Fake::new(SourceId::Discogs, blackbirds_discogs()),
    )
    .await
}

#[tokio::test]
async fn all_sources_ok_gives_the_verdict_and_counts() {
    let h = all_ok().await;
    let body = h.check("%20The%20Blackbird%20").await;

    assert_eq!(body["query"], "The Blackbird");
    assert_eq!(body["key"], "blackbird");
    assert_eq!(
        body["verdict"],
        json!({
            "level": "red",
            "rule": "releases",
            "reason": "Blackbird (GB, 1998–) has 12 releases",
            "confidence": "full",
            "based_on": ["musicbrainz", "discogs"],
            "unavailable": [],
            "deciding_match": 0,
            "deciding_metric": null,
        })
    );
    assert_eq!(
        body["summary"]["sources"],
        json!([
            { "source": "musicbrainz", "status": "available", "exact": 1, "near": 1 },
            { "source": "discogs", "status": "available", "exact": 1, "near": 0 },
        ])
    );
    assert_eq!(body["summary"]["counts"], json!({ "exact": 2, "near": 1 }));
    let matches = body["summary"]["matches"].as_array().unwrap();
    let names: Vec<_> = matches
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Blackbird", "Blackbird", "Blackbirds"]);
    assert_eq!(
        matches[0]["candidates"][0]["url"],
        "https://example.org/musicbrainz/mb-1"
    );
    assert_eq!(body["checked_at"], "2026-01-01T00:00:00Z");
    assert_eq!(body["cached"], false);
    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));
}

#[tokio::test]
async fn the_response_has_exactly_the_documented_fields() {
    let body = all_ok().await.check("Blackbird").await;
    let mut keys: Vec<_> = body.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "cached",
            "checked_at",
            "key",
            "query",
            "summary",
            "variants",
            "verdict"
        ]
    );
    let mut keys: Vec<_> = body["verdict"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "based_on",
            "confidence",
            "deciding_match",
            "deciding_metric",
            "level",
            "reason",
            "rule",
            "unavailable"
        ]
    );
}

#[tokio::test]
async fn a_match_has_exactly_the_documented_fields() {
    let body = all_ok().await.check("Blackbird").await;
    let first = &body["summary"]["matches"][0];
    let mut keys: Vec<_> = first.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "begin_year",
            "candidates",
            "class",
            "country",
            "end_year",
            "followers",
            "has_wiki",
            "kind",
            "listeners",
            "name",
            "popularity",
            "release_count",
            "sources",
        ]
    );
    // Unknown popularity is null, never zero.
    assert_eq!(first["followers"], Value::Null);
    assert_eq!(first["listeners"], Value::Null);
    assert_eq!(first["popularity"], Value::Null);
}

/// The variants core generates for `name`, as the API lists them.
fn core_variants(name: &str) -> Value {
    let name = BandName::parse(name).unwrap();
    json!(
        ubn_core::variants(&name)
            .iter()
            .map(BandName::as_str)
            .collect::<Vec<_>>()
    )
}

#[tokio::test]
async fn a_red_result_lists_the_variants_of_the_name_as_typed() {
    let h = all_ok().await;
    let body = h.check("The%20Blackbird").await;
    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["variants"], core_variants("The Blackbird"));
    let variants = body["variants"].as_array().unwrap();
    assert_eq!(variants[0], "Blackbird");
    assert!(
        variants.contains(&json!("The Blackbird Band")),
        "{variants:?}"
    );
    // Listing them searched nothing: only the name itself was checked.
    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));

    // Another spelling of the same key, from the cache, gets its own spelling's variants.
    let body = h.check("blackbird").await;
    assert_eq!(body["cached"], true);
    assert_eq!(body["variants"], core_variants("blackbird"));
    assert_eq!(body["variants"][0], "the blackbird");
}

#[tokio::test]
async fn an_amber_result_lists_variants() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, available(vec![])),
        Fake::new(SourceId::Discogs, blackbirds_discogs()),
    )
    .await;
    let body = h.check("Blackbird").await;
    assert_eq!(body["verdict"]["level"], "amber");
    assert_eq!(body["variants"], core_variants("Blackbird"));
    assert!(!body["variants"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn a_green_result_has_an_empty_variant_list() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, available(vec![])),
        Fake::new(SourceId::Discogs, available(vec![])),
    )
    .await;
    let body = h.check("Blackbird").await;
    assert_eq!(body["verdict"]["level"], "green");
    assert_eq!(body["variants"], json!([]));

    // Also when nothing could be checked (green with no confidence).
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, unavailable(UnavailableReason::Error)),
        Fake::new(SourceId::Discogs, unavailable(UnavailableReason::Timeout)),
    )
    .await;
    let body = h.check("Blackbird").await;
    assert_eq!(body["verdict"]["confidence"], "none");
    assert_eq!(body["variants"], json!([]));
}

#[tokio::test]
async fn a_second_check_is_served_from_the_cache() {
    let h = all_ok().await;
    let first = h.check("Blackbird").await;
    h.advance(Duration::from_secs(3600));
    // Another spelling of the same key.
    let second = h.check("the%20BLACKBIRD!").await;

    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));
    assert_eq!(second["cached"], true);
    // The data is from the first check.
    assert_eq!(second["checked_at"], "2026-01-01T00:00:00Z");
    assert_eq!(second["verdict"], first["verdict"]);
    assert_eq!(second["summary"], first["summary"]);
    assert_eq!(second["query"], "the BLACKBIRD!");
}

#[tokio::test]
async fn an_expired_entry_is_fetched_again() {
    let h = all_ok().await;
    h.check("Blackbird").await;
    h.advance(TTL);
    h.mb.answer(available(vec![]));
    let body = h.check("Blackbird").await;

    assert_eq!((h.mb.calls(), h.discogs.calls()), (2, 2));
    assert_eq!(body["cached"], false);
    assert_eq!(body["checked_at"], "2026-01-08T00:00:00Z");
    // The new answer is used: only Discogs' small Blackbird is left.
    assert_eq!(body["verdict"]["level"], "amber");
}

#[tokio::test]
async fn checked_at_is_the_oldest_answer_used() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, blackbirds_mb()),
        Fake::new(SourceId::Discogs, unavailable(UnavailableReason::Error)),
    )
    .await;
    // Day 0: only MusicBrainz answers, and is cached.
    h.check("Blackbird").await;
    // Day 2: Discogs answers too; MusicBrainz comes from the day-0 entry.
    h.advance(Duration::from_secs(2 * 24 * 3600));
    h.discogs.answer(blackbirds_discogs());
    let body = h.check("Blackbird").await;
    assert_eq!(body["cached"], false);
    assert_eq!(body["checked_at"], "2026-01-01T00:00:00Z");
    // Day 7: MusicBrainz' entry has expired and is fetched again; Discogs' (day 2) is oldest.
    h.advance(TTL - Duration::from_secs(2 * 24 * 3600));
    let body = h.check("Blackbird").await;
    assert_eq!((h.mb.calls(), h.discogs.calls()), (2, 2));
    assert_eq!(body["checked_at"], "2026-01-03T00:00:00Z");
}

#[tokio::test]
async fn one_unavailable_source_gives_a_partial_result_that_is_not_cached() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, blackbirds_mb()),
        Fake::new(SourceId::Discogs, unavailable(UnavailableReason::Timeout)),
    )
    .await;
    let body = h.check("Blackbird").await;

    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["verdict"]["confidence"], "partial");
    assert_eq!(body["verdict"]["based_on"], json!(["musicbrainz"]));
    assert_eq!(body["verdict"]["unavailable"], json!(["discogs"]));
    assert_eq!(
        body["summary"]["sources"][1],
        json!({
            "source": "discogs",
            "status": "unavailable",
            "reason": "timeout",
            "message": "the fake is down",
        })
    );
    assert_eq!(body["cached"], false);

    // The unavailable source is asked again; the available one comes from the cache.
    h.discogs.answer(blackbirds_discogs());
    let body = h.check("Blackbird").await;
    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 2));
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(body["cached"], false);
}

#[tokio::test]
async fn cached_counts_only_available_sources() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, blackbirds_mb()),
        Fake::new(
            SourceId::Discogs,
            unavailable(UnavailableReason::NotConfigured),
        ),
    )
    .await;
    h.check("Blackbird").await;
    let body = h.check("Blackbird").await;
    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 2));
    assert_eq!(body["cached"], true);
    assert_eq!(body["verdict"]["confidence"], "partial");
}

#[tokio::test]
async fn no_source_available_is_still_a_result_with_no_confidence() {
    let h = Harness::new(
        Fake::new(SourceId::MusicBrainz, unavailable(UnavailableReason::Error)),
        Fake::new(
            SourceId::Discogs,
            unavailable(UnavailableReason::NotConfigured),
        ),
    )
    .await;
    h.advance(Duration::from_secs(90));
    let body = h.check("Blackbird").await;

    assert_eq!(body["verdict"]["confidence"], "none");
    assert_eq!(body["verdict"]["rule"], "no_sources");
    assert_eq!(
        body["verdict"]["reason"],
        "MusicBrainz and Discogs could not be checked"
    );
    assert_eq!(body["summary"]["matches"], json!([]));
    assert_eq!(body["cached"], false);
    assert_eq!(body["checked_at"], "2026-01-01T00:01:30Z");

    // Nothing was cached.
    h.check("Blackbird").await;
    assert_eq!((h.mb.calls(), h.discogs.calls()), (2, 2));
}

#[tokio::test]
async fn invalid_names_are_a_400_with_a_code_and_message() {
    let h = all_ok().await;
    let long = "a".repeat(101);
    for (uri, code) in [
        ("/api/check", "missing_name"),
        ("/api/check?other=1", "missing_name"),
        ("/api/check?name=", "empty_name"),
        ("/api/check?name=%20%20%20", "empty_name"),
        (&format!("/api/check?name={long}"), "name_too_long"),
        ("/api/check?name=%21%21%21", "nothing_to_compare"),
    ] {
        let (status, body) = h.get(uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(body["error"], code, "{uri}");
        assert!(
            !body["message"].as_str().unwrap().is_empty(),
            "{uri}: {body}"
        );
    }
    let (status, _) = h.get(&format!("/api/check?name={}", "a".repeat(100))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));
}

#[tokio::test]
async fn a_malformed_query_is_a_json_400() {
    let h = all_ok().await;
    let (status, body) = h.get("/api/check?name=a&name=b").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "bad_query");
}

#[tokio::test]
async fn concurrent_checks_of_one_name_search_each_source_once() {
    let delay = Duration::from_millis(100);
    let h = Harness::new(
        Fake::slow(SourceId::MusicBrainz, blackbirds_mb(), delay),
        Fake::slow(SourceId::Discogs, blackbirds_discogs(), delay),
    )
    .await;
    let (a, b) = tokio::join!(h.check("Blackbird"), h.check("blackbird"));

    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));
    assert_eq!(a["verdict"], b["verdict"]);
    let mut cached = [a["cached"].as_bool(), b["cached"].as_bool()];
    cached.sort();
    assert_eq!(cached, [Some(false), Some(true)]);
}

#[tokio::test]
async fn a_broken_cache_does_not_fail_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.sqlite");
    let cache = Cache::open(&path).await.unwrap();
    // Break the cache behind its back: every read and write now fails.
    let other = sqlx::sqlite::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(&path),
    )
    .await
    .unwrap();
    sqlx::query("DROP TABLE source_results")
        .execute(&other)
        .await
        .unwrap();
    other.close().await;

    let h = Harness::with_cache(
        Fake::new(SourceId::MusicBrainz, blackbirds_mb()),
        Fake::new(SourceId::Discogs, blackbirds_discogs()),
        cache,
    );
    let body = h.check("Blackbird").await;
    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["cached"], false);
    let body = h.check("Blackbird").await;
    assert_eq!(body["cached"], false);
    assert_eq!((h.mb.calls(), h.discogs.calls()), (2, 2));
}
