//! Integration tests for `GET /api/generate` with fake sources and pinned seeds (ADR-8: no
//! real APIs).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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
use server::generate::MAX_TRIES;
use server::{AppState, Config, app};
use sources::Source;
use tower::ServiceExt;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason, generate_name};

/// What a fake source says about a name.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// Nothing found: green.
    Free,
    /// An artist with exactly this name and 3 releases: red.
    Taken,
    /// The source can't answer.
    Down,
    /// The search panics.
    Broken,
}

/// A source that answers each name as the test told it (by key), [`Answer::Free`] by default,
/// and counts its searches.
struct Fake {
    id: SourceId,
    answers: Arc<Mutex<HashMap<String, Answer>>>,
    calls: AtomicUsize,
}

#[async_trait]
impl Source for Fake {
    fn id(&self) -> SourceId {
        self.id
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let key = name.normalized().key();
        let answer = self
            .answers
            .lock()
            .unwrap()
            .get(key)
            .copied()
            .unwrap_or(Answer::Free);
        match answer {
            Answer::Free => SourceOutcome::Available { candidates: vec![] },
            Answer::Taken => SourceOutcome::Available {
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
            },
            Answer::Down => SourceOutcome::Unavailable {
                reason: UnavailableReason::Error,
                message: "the fake source is down".into(),
            },
            Answer::Broken => panic!("the fake source broke"),
        }
    }
}

const PEER: &str = "192.0.2.1:50000";
/// The first seed of every test; the tries use `SEED`, `SEED + 1`, `SEED + 2`.
const SEED: u64 = 1000;

struct Harness {
    router: Router,
    answers: Arc<Mutex<HashMap<String, Answer>>>,
    sources: Vec<Arc<Fake>>,
}

impl Harness {
    async fn new() -> Self {
        Self::with_rate_limit(20).await
    }

    async fn with_rate_limit(per_minute: u32) -> Self {
        let answers = Arc::new(Mutex::new(HashMap::new()));
        let sources: Vec<Arc<Fake>> = [SourceId::MusicBrainz, SourceId::Discogs]
            .into_iter()
            .map(|id| {
                Arc::new(Fake {
                    id,
                    answers: Arc::clone(&answers),
                    calls: AtomicUsize::new(0),
                })
            })
            .collect();
        let dyn_sources: Vec<Arc<dyn Source>> = sources
            .iter()
            .map(|source| Arc::clone(source) as Arc<dyn Source>)
            .collect();
        let next = AtomicU64::new(SEED);
        let state = AppState::new(Cache::in_memory().await.unwrap(), dyn_sources)
            .with_rate_limit(per_minute)
            .with_seeds(Arc::new(move || next.fetch_add(1, Ordering::SeqCst)));
        Self {
            router: app(&Config::default(), state),
            answers,
            sources,
        }
    }

    /// Makes every source answer the name of try `index` with `answer`.
    fn answer(&self, index: usize, answer: Answer) {
        let key = name(index).normalized().key().to_owned();
        self.answers.lock().unwrap().insert(key, answer);
    }

    /// The searches each source made.
    fn calls(&self) -> Vec<usize> {
        self.sources
            .iter()
            .map(|source| source.calls.load(Ordering::SeqCst))
            .collect()
    }

    /// `GET /api/generate`, which must be an event stream; returns all its events.
    async fn generate(&self) -> Vec<(String, Value)> {
        let mut request = Request::get("/api/generate").body(Body::empty()).unwrap();
        let peer: SocketAddr = PEER.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(content_type(&response), Some("text/event-stream"));
        let body = response.into_body().collect().await.unwrap().to_bytes();
        events(std::str::from_utf8(&body).unwrap())
    }
}

/// The name of try `index` in every test.
fn name(index: usize) -> BandName {
    generate_name(SEED + index as u64)
}

fn content_type(response: &Response) -> Option<&str> {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
}

/// The complete events in `text`: their type and their data as JSON. Comments are skipped.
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

/// The `attempt` events' data and the `done` event's `name`, after checking that `done` comes
/// last, once, and the attempts are numbered from 0 with the pinned names.
fn split(events: &[(String, Value)]) -> (Vec<&Value>, &Value) {
    let (last, attempts) = events.split_last().expect("no events");
    assert_eq!(last.0, "done", "{events:?}");
    assert!(
        attempts.iter().all(|(event, _)| event == "attempt"),
        "{events:?}"
    );
    let attempts: Vec<&Value> = attempts.iter().map(|(_, data)| data).collect();
    for (index, attempt) in attempts.iter().enumerate() {
        assert_eq!(attempt["index"], index, "{attempt}");
        assert_eq!(attempt["query"], name(index).as_str(), "{attempt}");
        assert_eq!(attempt["key"], name(index).normalized().key(), "{attempt}");
    }
    (attempts, &last.1["name"])
}

fn sorted_keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
}

#[test]
fn the_pinned_seeds_give_different_names() {
    let keys: Vec<_> = (0..MAX_TRIES)
        .map(|index| name(index).normalized().key().to_owned())
        .collect();
    for (i, key) in keys.iter().enumerate() {
        assert!(!keys[..i].contains(key), "{keys:?}");
    }
}

#[tokio::test]
async fn a_green_first_try_is_the_name() {
    let h = Harness::new().await;
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts.len(), 1);
    let attempt = attempts[0];
    assert_eq!(sorted_keys(attempt), ["index", "key", "query", "result"]);
    // The result is the `/api/check` result of the name.
    assert_eq!(attempt["result"]["query"], name(0).as_str());
    assert_eq!(attempt["result"]["verdict"]["level"], "green");
    assert_eq!(attempt["result"]["verdict"]["confidence"], "full");
    assert_eq!(*done, name(0).as_str());
    assert_eq!(h.calls(), [1, 1]);
}

#[tokio::test]
async fn red_red_green_takes_three_tries() {
    let h = Harness::new().await;
    h.answer(0, Answer::Taken);
    h.answer(1, Answer::Taken);
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    let levels: Vec<_> = attempts
        .iter()
        .map(|attempt| attempt["result"]["verdict"]["level"].clone())
        .collect();
    assert_eq!(levels, ["red", "red", "green"]);
    assert_eq!(*done, name(2).as_str());
    assert_eq!(h.calls(), [3, 3]);
}

#[tokio::test]
async fn no_green_try_is_done_with_null() {
    let h = Harness::new().await;
    for index in 0..MAX_TRIES {
        h.answer(index, Answer::Taken);
    }
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts.len(), MAX_TRIES);
    assert!(
        attempts
            .iter()
            .all(|attempt| attempt["result"]["verdict"]["level"] == "red")
    );
    assert!(done.is_null(), "{done}");
}

#[tokio::test]
async fn a_name_no_source_answered_is_not_green() {
    let h = Harness::new().await;
    h.answer(0, Answer::Down);
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts.len(), 2);
    // Green with no confidence: checked, but not offered.
    let unchecked = &attempts[0]["result"]["verdict"];
    assert_eq!(unchecked["level"], "green");
    assert_eq!(unchecked["confidence"], "none");
    assert_eq!(attempts[1]["result"]["verdict"]["confidence"], "full");
    assert_eq!(*done, name(1).as_str());
}

#[tokio::test]
async fn a_rate_limited_try_ends_the_stream() {
    // One uncached check a minute: the first try takes it, the second is refused.
    let h = Harness::with_rate_limit(1).await;
    h.answer(0, Answer::Taken);
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["result"]["verdict"]["level"], "red");
    let refused = attempts[1];
    assert_eq!(
        sorted_keys(refused),
        ["error", "index", "key", "message", "query", "retry_after"]
    );
    assert_eq!(refused["error"], "rate_limited");
    assert_eq!(refused["retry_after"], 60);
    assert!(done.is_null(), "{done}");
    // The refused try searched nothing.
    assert_eq!(h.calls(), [1, 1]);
}

#[tokio::test]
async fn a_failing_try_is_an_internal_error_and_the_next_one_follows() {
    let h = Harness::new().await;
    h.answer(0, Answer::Broken);
    let events = h.generate().await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts.len(), 2);
    assert_eq!(
        sorted_keys(attempts[0]),
        ["error", "index", "key", "message", "query"]
    );
    assert_eq!(attempts[0]["error"], "internal");
    assert_eq!(attempts[1]["result"]["verdict"]["level"], "green");
    assert_eq!(*done, name(1).as_str());
}
