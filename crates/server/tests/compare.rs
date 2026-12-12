//! Integration tests for `GET /api/compare` with fake sources (ADR-8: no real APIs).

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use serde_json::Value;
use server::cache::Cache;
use server::{AppState, Config, app};
use sources::Source;
use tokio::sync::Semaphore;
use tower::ServiceExt;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome};

/// A source that finds one artist with exactly the name searched, and counts its searches.
/// A search for the key `slow` waits until the test opens the `gate`; one for `broken` panics.
struct Fake {
    id: SourceId,
    calls: AtomicUsize,
    gate: Arc<Semaphore>,
}

impl Fake {
    fn new(id: SourceId, gate: &Arc<Semaphore>) -> Arc<Self> {
        Arc::new(Self {
            id,
            calls: AtomicUsize::new(0),
            gate: Arc::clone(gate),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Source for Fake {
    fn id(&self) -> SourceId {
        self.id
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match name.normalized().key() {
            "slow" => drop(self.gate.acquire().await.unwrap()),
            "broken" => panic!("the fake source broke"),
            _ => {}
        }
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
                release_count: Some(3),
                has_wiki: None,
                followers: None,
                popularity: None,
                listeners: None,
                links: vec![],
            }],
        }
    }
}

const PEER: &str = "192.0.2.1:50000";

struct Harness {
    router: Router,
    mb: Arc<Fake>,
    discogs: Arc<Fake>,
    gate: Arc<Semaphore>,
}

impl Harness {
    async fn new() -> Self {
        Self::with_rate_limit(20).await
    }

    async fn with_rate_limit(per_minute: u32) -> Self {
        let gate = Arc::new(Semaphore::new(0));
        let mb = Fake::new(SourceId::MusicBrainz, &gate);
        let discogs = Fake::new(SourceId::Discogs, &gate);
        let sources: Vec<Arc<dyn Source>> = vec![mb.clone(), discogs.clone()];
        let state =
            AppState::new(Cache::in_memory().await.unwrap(), sources).with_rate_limit(per_minute);
        Self {
            router: app(&Config::default(), state),
            mb,
            discogs,
            gate,
        }
    }

    fn calls(&self) -> (usize, usize) {
        (self.mb.calls(), self.discogs.calls())
    }

    /// Lets the searches for `slow` finish.
    fn open_gate(&self) {
        self.gate.add_permits(100);
    }

    async fn send(&self, uri: &str, peer: &str) -> Response {
        let mut request = Request::get(uri).body(Body::empty()).unwrap();
        let peer: SocketAddr = peer.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        self.router.clone().oneshot(request).await.unwrap()
    }

    /// `GET /api/check?name=<name>`, which must succeed.
    async fn check(&self, name: &str) -> Value {
        let response = self.send(&format!("/api/check?name={name}"), PEER).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&body).unwrap()
    }

    /// `GET uri`, which must be a `400` with an API error; returns the body.
    async fn bad_request(&self, uri: &str) -> Value {
        let response = self.send(uri, PEER).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(content_type(&response), Some("application/json"), "{uri}");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&body).unwrap()
    }

    /// `GET /api/compare?names=<names>` from `peer`, which must be an event stream; returns
    /// all its events.
    async fn compare_from(&self, names: &str, peer: &str) -> Vec<(String, Value)> {
        let response = self
            .send(&format!("/api/compare?names={names}"), peer)
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(content_type(&response), Some("text/event-stream"));
        let body = response.into_body().collect().await.unwrap().to_bytes();
        events(std::str::from_utf8(&body).unwrap())
    }

    async fn compare(&self, names: &str) -> Vec<(String, Value)> {
        self.compare_from(names, PEER).await
    }
}

fn content_type(response: &Response) -> Option<&str> {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
}

/// The complete events in `text`: their type and their data as JSON. Comments (keep-alive)
/// are skipped.
fn events(text: &str) -> Vec<(String, Value)> {
    let complete = &text[..text.rfind("\n\n").map_or(0, |end| end + 2)];
    complete
        .split("\n\n")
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
            let event = event?;
            Some((event, serde_json::from_str(&data).unwrap()))
        })
        .collect()
}

/// The `result` events' data, after checking that `done` comes last, once, with their count.
fn results_of(events: &[(String, Value)]) -> Vec<&Value> {
    let (last, results) = events.split_last().expect("no events");
    assert_eq!(last.0, "done", "{events:?}");
    assert!(
        results.iter().all(|(event, _)| event == "result"),
        "{events:?}"
    );
    assert_eq!(last.1["count"], results.len(), "{events:?}");
    results.iter().map(|(_, data)| data).collect()
}

/// The result for `query`.
fn result_for<'a>(results: &[&'a Value], query: &str) -> &'a Value {
    results
        .iter()
        .find(|result| result["query"] == query)
        .unwrap_or_else(|| panic!("no result for {query}: {results:?}"))
}

fn sorted_keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
}

#[tokio::test]
async fn each_name_gets_a_result_then_done() {
    let h = Harness::new().await;
    let events = h.compare("Blackbird,Weezer,Some%20New%20Name").await;
    let results = results_of(&events);
    assert_eq!(results.len(), 3);

    let mut indexes: Vec<_> = results
        .iter()
        .map(|r| r["index"].as_u64().unwrap())
        .collect();
    indexes.sort();
    assert_eq!(indexes, [0, 1, 2]);
    let new = result_for(&results, "Some New Name");
    assert_eq!(sorted_keys(new), ["index", "key", "query", "result"]);
    assert_eq!(new["key"], "some new name");
    // The result is the `/api/check` result.
    assert_eq!(new["result"]["query"], "Some New Name");
    assert_eq!(new["result"]["verdict"]["confidence"], "full");
    assert_eq!(new["result"]["cached"], false);
    assert_eq!(h.calls(), (3, 3));
}

#[tokio::test]
async fn a_compare_result_is_a_check_result_with_only_its_fields() {
    // Each name is found by both sources, so none is green; a taken name gets no name
    // suggestions in its result (ADR-19).
    let events = Harness::new().await.compare("Blackbird,Weezer").await;
    let results = results_of(&events);
    assert_eq!(results.len(), 2);
    for result in results {
        assert_ne!(result["result"]["verdict"]["level"], "green");
        assert_eq!(
            sorted_keys(&result["result"]),
            [
                "availability",
                "cached",
                "checked_at",
                "key",
                "query",
                "summary",
                "verdict"
            ]
        );
    }
}

#[tokio::test]
async fn results_stream_as_they_finish_cached_before_slow() {
    let h = Harness::new().await;
    h.check("Blackbird").await;

    let response = h.send("/api/compare?names=Slow,Blackbird", PEER).await;
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let mut text = String::new();
    // The cached name arrives while the slow one is still searching.
    while events(&text).is_empty() {
        let frame = body.frame().await.unwrap().unwrap();
        text.push_str(std::str::from_utf8(frame.data_ref().unwrap()).unwrap());
    }
    let first = events(&text);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0].0, "result");
    assert_eq!(first[0].1["index"], 1);
    assert_eq!(first[0].1["query"], "Blackbird");
    assert_eq!(first[0].1["result"]["cached"], true);
    // Nothing more comes until the slow search finishes.
    assert!(
        tokio::time::timeout(Duration::from_millis(100), body.frame())
            .await
            .is_err()
    );

    h.open_gate();
    let rest = body.collect().await.unwrap().to_bytes();
    text.push_str(std::str::from_utf8(&rest).unwrap());
    let events = events(&text);
    let results = results_of(&events);
    assert_eq!(results.len(), 2);
    assert_eq!(results[1]["index"], 0);
    assert_eq!(results[1]["query"], "Slow");
    assert_eq!(results[1]["result"]["cached"], false);
}

#[tokio::test]
async fn one_failing_name_still_streams_the_others() {
    let h = Harness::new().await;
    let events = h.compare("Blackbird,Broken,Weezer").await;
    let results = results_of(&events);
    assert_eq!(results.len(), 3);

    let broken = result_for(&results, "Broken");
    assert_eq!(
        sorted_keys(broken),
        ["error", "index", "key", "message", "query"]
    );
    assert_eq!(broken["index"], 1);
    assert_eq!(broken["error"], "internal");
    assert!(!broken["message"].as_str().unwrap().is_empty());
    for name in ["Blackbird", "Weezer"] {
        assert_eq!(result_for(&results, name)["result"]["query"], name);
    }
}

#[tokio::test]
async fn names_with_the_same_key_are_checked_once() {
    let h = Harness::new().await;
    let events = h
        .compare("Blackbird,the%20BLACKBIRD%21,%20,blackbird,Weezer")
        .await;
    let results = results_of(&events);
    assert_eq!(results.len(), 2);
    let blackbird = result_for(&results, "Blackbird");
    assert_eq!(blackbird["index"], 0);
    assert_eq!(blackbird["key"], "blackbird");
    assert_eq!(result_for(&results, "Weezer")["index"], 1);
    assert_eq!(h.calls(), (2, 2));
}

#[tokio::test]
async fn five_names_are_fine_six_are_a_400() {
    let h = Harness::new().await;
    // Duplicates don't count toward the five.
    let events = h.compare("a,b,c,d,e,A,the%20e").await;
    assert_eq!(results_of(&events).len(), 5);

    let body = h.bad_request("/api/compare?names=a,b,c,d,e,f").await;
    assert_eq!(body["error"], "too_many_names");
    assert!(body["message"].as_str().unwrap().contains('5'), "{body}");
    assert_eq!(h.calls(), (5, 5));
}

#[tokio::test]
async fn an_invalid_request_is_a_400_before_any_search() {
    let h = Harness::new().await;
    let long = "a".repeat(101);
    for (uri, code) in [
        ("/api/compare", "missing_names"),
        ("/api/compare?name=Blackbird", "missing_names"),
        ("/api/compare?names=", "empty_names"),
        ("/api/compare?names=%20,%20,", "empty_names"),
        (
            "/api/compare?names=Blackbird,%21%21%21",
            "nothing_to_compare",
        ),
        (
            &format!("/api/compare?names=Blackbird,{long}"),
            "name_too_long",
        ),
        ("/api/compare?names=a&names=b", "bad_query"),
    ] {
        let body = h.bad_request(uri).await;
        assert_eq!(body["error"], code, "{uri}");
        assert!(!body["message"].as_str().unwrap().is_empty(), "{uri}");
    }
    let body = h
        .bad_request("/api/compare?names=Blackbird,%21%21%21")
        .await;
    assert!(
        body["message"].as_str().unwrap().contains("\"!!!\""),
        "{body}"
    );
    assert_eq!(h.calls(), (0, 0));
}

#[tokio::test]
async fn each_uncached_name_counts_toward_the_rate_limit() {
    let h = Harness::with_rate_limit(3).await;
    // One slot for the cached name.
    h.check("Cached").await;

    // Two slots left for three new names: one is refused, the rest still stream.
    let events = h.compare("Cached,one,two,three").await;
    let results = results_of(&events);
    assert_eq!(results.len(), 4);
    assert_eq!(result_for(&results, "Cached")["result"]["cached"], true);
    let refused: Vec<_> = results
        .iter()
        .filter(|result| result.get("result").is_none())
        .collect();
    assert_eq!(refused.len(), 1, "{results:?}");
    let refused = refused[0];
    assert_eq!(
        sorted_keys(refused),
        ["error", "index", "key", "message", "query", "retry_after"]
    );
    assert_eq!(refused["error"], "rate_limited");
    assert_eq!(refused["retry_after"], 60);
    assert!(refused["message"].as_str().unwrap().contains("60 seconds"));
    assert_eq!(h.calls(), (3, 3));

    // With the budget spent, the stream still comes, and cached names still work.
    let events = h.compare("Cached,four").await;
    let results = results_of(&events);
    assert_eq!(result_for(&results, "Cached")["result"]["cached"], true);
    assert_eq!(result_for(&results, "four")["error"], "rate_limited");
    assert_eq!(h.calls(), (3, 3));

    // Another client has its own budget.
    let events = h.compare_from("four", "198.51.100.7:1234").await;
    assert_eq!(results_of(&events)[0]["result"]["cached"], false);
}
