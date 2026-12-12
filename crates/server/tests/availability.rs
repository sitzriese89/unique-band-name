//! Integration tests for the `availability` section of `/api/check` and `/api/compare`, and
//! its absence from `/api/generate`, with fake sources and a fake availability check (ADR-8:
//! no real APIs).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::{AVAILABILITY_TTL, Cache};
use server::{AppState, Config, app};
use sources::{AvailabilityCheck, Source};
use tower::ServiceExt;
use ubn_core::{
    AvailabilityStatus, AvailabilityTarget, BandName, Candidate, NormalizedName, SourceId,
    SourceOutcome, UnknownReason, handle,
};

const PEER: &str = "192.0.2.1:50000";

/// A source that finds one prolific artist called as the name, so the verdict is red, and
/// counts its searches.
struct FakeSource {
    id: SourceId,
    calls: AtomicUsize,
    delay: Duration,
}

#[async_trait]
impl Source for FakeSource {
    fn id(&self) -> SourceId {
        self.id
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.delay).await;
        SourceOutcome::Available {
            candidates: vec![Candidate {
                source: self.id,
                source_id: "1".into(),
                name: name.as_str().into(),
                url: format!("https://example.org/{}/1", self.id),
                kind: None,
                country: None,
                begin_year: None,
                end_year: None,
                release_count: Some(12),
                has_wiki: None,
                followers: None,
                popularity: None,
                listeners: None,
                links: vec![],
            }],
        }
    }
}

/// An availability check for the TLDs `com` and `band` that answers from a script (`taken`
/// when a domain isn't in it), counts its lookups, and can be slow.
struct FakeCheck {
    answers: Mutex<HashMap<String, AvailabilityStatus>>,
    calls: AtomicUsize,
    delay: Duration,
}

impl FakeCheck {
    fn new(answers: &[(&str, AvailabilityStatus)], delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(
                answers
                    .iter()
                    .map(|(domain, status)| ((*domain).to_owned(), *status))
                    .collect(),
            ),
            calls: AtomicUsize::new(0),
            delay,
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn answer(&self, domain: &str, status: AvailabilityStatus) {
        self.answers
            .lock()
            .unwrap()
            .insert(domain.to_owned(), status);
    }
}

#[async_trait]
impl AvailabilityCheck for FakeCheck {
    fn targets(&self, name: &NormalizedName) -> Vec<AvailabilityTarget> {
        let Some(handle) = handle(name) else {
            return Vec::new();
        };
        ["com", "band"]
            .iter()
            .map(|tld| AvailabilityTarget::domain(handle, tld))
            .collect()
    }

    async fn check(&self, target: &AvailabilityTarget) -> AvailabilityStatus {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.delay).await;
        self.answers
            .lock()
            .unwrap()
            .get(&target.handle)
            .copied()
            .unwrap_or(AvailabilityStatus::Taken)
    }
}

fn unknown(reason: UnknownReason) -> AvailabilityStatus {
    AvailabilityStatus::Unknown { reason }
}

/// A fixed "now": 2026-01-01T00:00:00Z.
fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_767_225_600)
}

struct Harness {
    router: Router,
    source: Arc<FakeSource>,
    check: Arc<FakeCheck>,
    now: Arc<Mutex<SystemTime>>,
}

impl Harness {
    async fn new(check: Arc<FakeCheck>) -> Self {
        Self::build(check, Duration::ZERO, 20, Duration::from_secs(6)).await
    }

    async fn build(
        check: Arc<FakeCheck>,
        source_delay: Duration,
        rate_limit: u32,
        timeout: Duration,
    ) -> Self {
        let source = Arc::new(FakeSource {
            id: SourceId::MusicBrainz,
            calls: AtomicUsize::new(0),
            delay: source_delay,
        });
        let now = Arc::new(Mutex::new(t0()));
        let clock = {
            let now = Arc::clone(&now);
            Arc::new(move || *now.lock().unwrap())
        };
        let sources: Vec<Arc<dyn Source>> = vec![source.clone()];
        let state = AppState::new(Cache::in_memory().await.unwrap(), sources)
            .with_availability(vec![check.clone()])
            .with_availability_timeout(timeout)
            .with_rate_limit(rate_limit)
            .with_clock(clock);
        Self {
            router: app(&Config::default(), state),
            source,
            check,
            now,
        }
    }

    fn advance(&self, by: Duration) {
        *self.now.lock().unwrap() += by;
    }

    async fn get(&self, uri: &str) -> (StatusCode, String) {
        let mut request = Request::get(uri).body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(PEER.parse::<SocketAddr>().unwrap()));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn check(&self, name: &str) -> Value {
        let (status, body) = self.get(&format!("/api/check?name={name}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }
}

/// The `data` of every event of an SSE body, by event name.
fn events(text: &str) -> Vec<(String, Value)> {
    text.split("\n\n")
        .filter_map(|block| {
            let mut event = None;
            let mut data = String::new();
            for line in block.lines() {
                if let Some(value) = line.strip_prefix("event:") {
                    event = Some(value.trim_start().to_owned());
                } else if let Some(value) = line.strip_prefix("data:") {
                    data.push_str(value.trim_start());
                }
            }
            Some((event?, serde_json::from_str(&data).unwrap()))
        })
        .collect()
}

fn blackbird_check() -> Arc<FakeCheck> {
    FakeCheck::new(
        &[("blackbird.band", AvailabilityStatus::Free)],
        Duration::ZERO,
    )
}

#[tokio::test]
async fn a_check_lists_the_availability_of_each_domain_in_order() {
    let h = Harness::new(blackbird_check()).await;
    let body = h.check("The%20Blackbird").await;
    assert_eq!(
        body["availability"],
        json!([
            {"platform": "domain", "handle": "blackbird.com",
             "url": "https://blackbird.com", "status": "taken"},
            {"platform": "domain", "handle": "blackbird.band",
             "url": "https://blackbird.band", "status": "free"},
        ])
    );
}

#[tokio::test]
async fn an_unknown_answer_carries_its_reason() {
    let check = blackbird_check();
    check.answer("blackbird.com", unknown(UnknownReason::RateLimited));
    let body = Harness::new(check).await.check("Blackbird").await;
    assert_eq!(
        body["availability"][0],
        json!({"platform": "domain", "handle": "blackbird.com",
               "url": "https://blackbird.com", "status": "unknown", "reason": "rate_limited"})
    );
    assert_eq!(body["availability"][1]["status"], "free");
}

#[tokio::test]
async fn availability_never_changes_the_verdict_or_the_sources() {
    // The same name against every availability outcome: only the availability section moves.
    let mut results = Vec::new();
    for status in [
        AvailabilityStatus::Free,
        AvailabilityStatus::Taken,
        unknown(UnknownReason::Timeout),
        unknown(UnknownReason::Error),
    ] {
        let check = FakeCheck::new(
            &[("blackbird.com", status), ("blackbird.band", status)],
            Duration::ZERO,
        );
        let mut body = Harness::new(check).await.check("Blackbird").await;
        assert_eq!(
            body["availability"][0]["status"],
            json!(status_name(status))
        );
        body.as_object_mut().unwrap().remove("availability");
        results.push(body);
    }
    // And against a state with no availability check at all.
    let sources: Vec<Arc<dyn Source>> = vec![Arc::new(FakeSource {
        id: SourceId::MusicBrainz,
        calls: AtomicUsize::new(0),
        delay: Duration::ZERO,
    })];
    let plain = app(
        &Config::default(),
        AppState::new(Cache::in_memory().await.unwrap(), sources).with_clock(Arc::new(t0)),
    );
    let response = plain
        .oneshot(
            Request::get("/api/check?name=Blackbird")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let mut without: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(without["availability"], json!([]));
    without.as_object_mut().unwrap().remove("availability");
    results.push(without);

    for body in &results[1..] {
        assert_eq!(body, &results[0]);
    }
    assert_eq!(results[0]["verdict"]["level"], "red");
    assert_eq!(results[0]["verdict"]["confidence"], "full");
    assert_eq!(results[0]["cached"], false);
}

fn status_name(status: AvailabilityStatus) -> &'static str {
    match status {
        AvailabilityStatus::Free => "free",
        AvailabilityStatus::Taken => "taken",
        AvailabilityStatus::Unknown { .. } => "unknown",
    }
}

#[tokio::test]
async fn a_name_without_a_handle_has_no_availability_entries() {
    let h = Harness::new(blackbird_check()).await;
    let body = h.check("%D0%9C%D0%BE%D1%82%D0%BE%D1%80").await; // Мотор
    assert_eq!(body["availability"], json!([]));
    assert_eq!(h.check.calls(), 0);
}

#[tokio::test]
async fn known_answers_are_cached_for_a_day() {
    let h = Harness::new(blackbird_check()).await;
    h.check("Blackbird").await;
    assert_eq!(h.check.calls(), 2);

    // Same name, any spelling with the same key: from the cache.
    let again = h.check("THE%20blackbird").await;
    assert_eq!(h.check.calls(), 2);
    assert_eq!(again["availability"][1]["status"], "free");

    h.check.answer("blackbird.band", AvailabilityStatus::Taken);
    h.advance(AVAILABILITY_TTL - Duration::from_secs(1));
    assert_eq!(
        h.check("Blackbird").await["availability"][1]["status"],
        "free"
    );
    assert_eq!(h.check.calls(), 2);

    h.advance(Duration::from_secs(1));
    assert_eq!(
        h.check("Blackbird").await["availability"][1]["status"],
        "taken"
    );
    assert_eq!(h.check.calls(), 4);
}

#[tokio::test]
async fn an_unknown_answer_is_not_cached_and_is_asked_again() {
    let check = blackbird_check();
    check.answer("blackbird.com", unknown(UnknownReason::Error));
    let h = Harness::new(check).await;
    assert_eq!(
        h.check("Blackbird").await["availability"][0]["status"],
        "unknown"
    );
    assert_eq!(h.check.calls(), 2);

    h.check.answer("blackbird.com", AvailabilityStatus::Taken);
    let body = h.check("Blackbird").await;
    // Only the unknown one was asked again; the free one came from the cache.
    assert_eq!(h.check.calls(), 3);
    assert_eq!(body["availability"][0]["status"], "taken");
    assert_eq!(body["availability"][1]["status"], "free");
}

#[tokio::test]
async fn a_slow_lookup_is_unknown_after_the_timeout_and_the_check_still_succeeds() {
    let check = FakeCheck::new(&[], Duration::from_secs(5));
    let h = Harness::build(check, Duration::ZERO, 20, Duration::from_millis(100)).await;
    let start = Instant::now();
    let body = h.check("Blackbird").await;
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    for entry in body["availability"].as_array().unwrap() {
        assert_eq!(entry["status"], "unknown");
        assert_eq!(entry["reason"], "timeout");
    }
    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["summary"]["sources"][0]["status"], "available");

    // Not cached: the next check asks again.
    h.check("Blackbird").await;
    assert_eq!(h.check.calls(), 4);
}

#[tokio::test]
async fn availability_runs_beside_the_sources_not_after_them() {
    let check = FakeCheck::new(&[], Duration::from_millis(400));
    let h = Harness::build(
        check,
        Duration::from_millis(400),
        20,
        Duration::from_secs(6),
    )
    .await;
    let start = Instant::now();
    h.check("Blackbird").await;
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(400), "{took:?}");
    assert!(took < Duration::from_millis(750), "{took:?}");
}

#[tokio::test]
async fn availability_takes_no_rate_limit_slot() {
    let h = Harness::build(blackbird_check(), Duration::ZERO, 1, Duration::from_secs(6)).await;
    // The first check takes the only slot (its source search is uncached).
    h.check("Blackbird").await;
    // The sources are cached now, so the next check is free. Its availability is looked up
    // again (the day has passed, and one answer is unknown) and still takes no slot.
    h.check
        .answer("blackbird.com", unknown(UnknownReason::Timeout));
    h.advance(AVAILABILITY_TTL + Duration::from_secs(1));
    let (status, body) = h.get("/api/check?name=Blackbird").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(h.source.calls.load(Ordering::SeqCst), 1);
    assert_eq!(h.check.calls(), 4);
}

#[tokio::test]
async fn compare_results_carry_availability() {
    let h = Harness::new(blackbird_check()).await;
    let (status, body) = h.get("/api/compare?names=Blackbird,Weezer").await;
    assert_eq!(status, StatusCode::OK);
    let events = events(&body);
    let results: Vec<&Value> = events
        .iter()
        .filter(|(event, _)| event == "result")
        .map(|(_, data)| data)
        .collect();
    assert_eq!(results.len(), 2);
    for result in &results {
        let domains: Vec<_> = result["result"]["availability"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["handle"].as_str().unwrap().to_owned())
            .collect();
        let key = result["key"].as_str().unwrap();
        assert_eq!(domains, [format!("{key}.com"), format!("{key}.band")]);
    }
}

#[tokio::test]
async fn generate_attempts_have_no_availability_and_ask_nothing() {
    let h = Harness::new(blackbird_check()).await;
    let (status, body) = h.get("/api/generate").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let events = events(&body);
    let attempts: Vec<&Value> = events
        .iter()
        .filter(|(event, _)| event == "attempt")
        .map(|(_, data)| data)
        .collect();
    assert!(!attempts.is_empty());
    for attempt in attempts {
        assert!(attempt["result"].is_object(), "{attempt}");
        assert!(attempt["result"].get("availability").is_none(), "{attempt}");
    }
    assert_eq!(h.check.calls(), 0);
}
