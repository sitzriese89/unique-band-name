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
use ubn_core::{
    BandName, Candidate, GenerateOptions, IncludedWord, Mood, SourceId, SourceOutcome,
    UnavailableReason, generate_name, generate_with,
};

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

    /// Makes every source answer `name` with `answer`.
    fn answer_name(&self, name: &BandName, answer: Answer) {
        let key = name.normalized().key().to_owned();
        self.answers.lock().unwrap().insert(key, answer);
    }

    /// The searches each source made.
    fn calls(&self) -> Vec<usize> {
        self.sources
            .iter()
            .map(|source| source.calls.load(Ordering::SeqCst))
            .collect()
    }

    /// `GET /api/generate` with `query` (`""` or `"?mood=dark"`).
    async fn get(&self, query: &str) -> Response {
        let mut request = Request::get(format!("/api/generate{query}"))
            .body(Body::empty())
            .unwrap();
        let peer: SocketAddr = PEER.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        self.router.clone().oneshot(request).await.unwrap()
    }

    /// `GET /api/generate`, which must be an event stream; returns all its events.
    async fn generate(&self) -> Vec<(String, Value)> {
        self.generate_with("").await
    }

    /// Like [`Harness::generate`], with a query string.
    async fn generate_with(&self, query: &str) -> Vec<(String, Value)> {
        let response = self.get(query).await;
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
    assert_eq!(
        sorted_keys(attempt),
        ["index", "key", "query", "result", "words"]
    );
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
        [
            "error",
            "index",
            "key",
            "message",
            "query",
            "retry_after",
            "words"
        ]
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
        ["error", "index", "key", "message", "query", "words"]
    );
    assert_eq!(attempts[0]["error"], "internal");
    assert_eq!(attempts[1]["result"]["verdict"]["level"], "green");
    assert_eq!(*done, name(1).as_str());
}

/// The name of try `index` with a mood and a word, as the server makes it.
fn name_with(index: usize, mood: Mood, word: Option<&str>) -> ubn_core::GeneratedName {
    generate_with(&GenerateOptions {
        seed: SEED + index as u64,
        mood,
        word: word.map(|word| IncludedWord::parse(word).unwrap()),
    })
}

/// The `words` of an attempt, as (text, keepable, included).
fn words(attempt: &Value) -> Vec<(String, bool, bool)> {
    attempt["words"]
        .as_array()
        .expect("no words")
        .iter()
        .map(|word| {
            assert_eq!(sorted_keys(word), ["included", "keepable", "text"]);
            (
                word["text"].as_str().unwrap().to_owned(),
                word["keepable"].as_bool().unwrap(),
                word["included"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn attempts_carry_the_words_of_the_name() {
    let h = Harness::new().await;
    h.answer(0, Answer::Taken);
    let events = h.generate().await;
    let (attempts, _) = split(&events);
    assert_eq!(attempts.len(), 2);
    for (index, attempt) in attempts.iter().enumerate() {
        let expected: Vec<_> = name_with(index, Mood::Any, None)
            .words()
            .iter()
            .map(|w| (w.text.clone(), w.keepable, w.included))
            .collect();
        assert_eq!(words(attempt), expected);
        let joined: Vec<_> = expected.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(joined.join(" "), attempt["query"]);
    }
}

#[tokio::test]
async fn a_failed_try_still_carries_its_words() {
    let h = Harness::new().await;
    h.answer(0, Answer::Broken);
    let events = h.generate().await;
    let (attempts, _) = split(&events);
    assert_eq!(attempts[0]["error"], "internal");
    assert!(!words(attempts[0]).is_empty());
}

#[tokio::test]
async fn mood_and_word_reach_every_try() {
    let h = Harness::new().await;
    for index in 0..2 {
        let taken = name_with(index, Mood::Dark, Some("wolf"));
        h.answer_name(taken.name(), Answer::Taken);
    }
    let events = h.generate_with("?mood=Dark&word=wolf").await;
    let (last, attempts) = events.split_last().unwrap();
    assert_eq!(last.0, "done");
    assert_eq!(attempts.len(), 3);
    // The names are those core makes for the same seeds, mood and word.
    for (index, (_, attempt)) in attempts.iter().enumerate() {
        let expected = name_with(index, Mood::Dark, Some("wolf"));
        assert_eq!(attempt["query"], expected.name().as_str(), "{attempt}");
        assert!(
            words(attempt).iter().any(|(_, _, included)| *included),
            "{attempt}"
        );
    }
    // And differ from the names without options, so the options had an effect.
    assert_ne!(attempts[0].1["query"], name(0).as_str());
    assert_eq!(last.1["name"], attempts[2].1["query"]);
}

#[tokio::test]
async fn a_mood_alone_and_a_word_alone_are_passed_through() {
    let h = Harness::new().await;
    let events = h.generate_with("?mood=cosmic").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(
        attempts[0]["query"],
        name_with(0, Mood::Cosmic, None).name().as_str()
    );
    let h = Harness::new().await;
    let events = h.generate_with("?word=%20Moon%20").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(
        attempts[0]["query"],
        name_with(0, Mood::Any, Some("Moon")).name().as_str()
    );
}

#[tokio::test]
async fn mood_any_is_the_same_as_no_mood() {
    let h = Harness::new().await;
    let events = h.generate_with("?mood=any").await;
    let (attempts, done) = split(&events);
    assert_eq!(attempts[0]["query"], name(0).as_str());
    assert_eq!(*done, name(0).as_str());
}

/// Like [`split`], for names made with options.
fn split_any(events: &[(String, Value)]) -> (Vec<&Value>, &Value) {
    let (last, attempts) = events.split_last().unwrap();
    assert_eq!(last.0, "done");
    (attempts.iter().map(|(_, data)| data).collect(), &last.1)
}

#[tokio::test]
async fn bad_options_are_a_400_before_the_stream() {
    for (query, code) in [
        ("?mood=loud", "unknown_mood"),
        ("?mood=", "unknown_mood"),
        ("?word=", "empty_word"),
        ("?word=%20%20", "empty_word"),
        ("?word=two%20words", "word_not_letters"),
        ("?word=r2d2", "word_not_letters"),
        ("?word=abcdefghijklmnopqrstu", "word_too_long"),
        ("?mood=dark&word=a-b", "word_not_letters"),
    ] {
        let h = Harness::new().await;
        let response = h.get(query).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(content_type(&response), Some("application/json"), "{query}");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(sorted_keys(&body), ["error", "message"], "{query}");
        assert_eq!(body["error"], code, "{query}");
        assert!(!body["message"].as_str().unwrap().is_empty());
        // Nothing was checked.
        assert_eq!(h.calls(), [0, 0], "{query}");
    }
}

#[tokio::test]
async fn a_bad_mood_is_refused_even_with_a_good_word() {
    let h = Harness::new().await;
    let response = h.get("?mood=loud&word=wolf").await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn unknown_parameters_are_still_ignored() {
    let h = Harness::new().await;
    let events = h.generate_with("?foo=bar").await;
    let (attempts, _) = split(&events);
    assert_eq!(attempts[0]["query"], name(0).as_str());
}
