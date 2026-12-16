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
    BandName, Candidate, GenerateOptions, IncludedWord, Level, PatternId, SourceId, SourceOutcome,
    UnavailableReason, generate_with, levels, patterns,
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
        Self::with_first_seed(per_minute, SEED).await
    }

    async fn with_first_seed(per_minute: u32, first_seed: u64) -> Self {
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
        let next = AtomicU64::new(first_seed);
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

    /// `GET /api/generate` with `query` (`""` or `"?word=wolf"`).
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

/// The name of try `index` in every test: what the server makes, which leaves out the
/// patterns of the earlier tries.
fn name(index: usize) -> BandName {
    name_in(index, None, None).name().clone()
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

/// The name of try `index` with a word, as the server makes it.
fn name_with(index: usize, word: Option<&str>) -> ubn_core::GeneratedName {
    name_in(index, word, None)
}

/// The name of try `index` with a word and a pattern, as the server makes it.
fn name_in(index: usize, word: Option<&str>, pattern: Option<&str>) -> ubn_core::GeneratedName {
    tries(SEED, index + 1, word, pattern).pop().unwrap()
}

/// The first `count` tries of a request whose seeds start at `first_seed`: each avoids the
/// patterns of those before it (ADR-36).
fn tries(
    first_seed: u64,
    count: usize,
    word: Option<&str>,
    pattern: Option<&str>,
) -> Vec<ubn_core::GeneratedName> {
    let mut tries: Vec<ubn_core::GeneratedName> = Vec::new();
    for index in 0..count {
        let next = generate_with(&GenerateOptions {
            seed: first_seed + index as u64,
            word: word.map(|word| IncludedWord::parse(word).unwrap()),
            pattern: pattern.map(|id| PatternId::parse(id).unwrap()),
            avoid: tries.iter().map(|t| t.pattern()).collect(),
            level: None,
            candidates: None,
        })
        .unwrap();
        tries.push(next);
    }
    tries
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
        let expected: Vec<_> = name_with(index, None)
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
async fn the_word_reaches_every_try() {
    let h = Harness::new().await;
    for index in 0..2 {
        let taken = name_with(index, Some("wolf"));
        h.answer_name(taken.name(), Answer::Taken);
    }
    let events = h.generate_with("?word=wolf").await;
    let (last, attempts) = events.split_last().unwrap();
    assert_eq!(last.0, "done");
    assert_eq!(attempts.len(), 3);
    // The names are those core makes for the same seeds and word.
    for (index, (_, attempt)) in attempts.iter().enumerate() {
        let expected = name_with(index, Some("wolf"));
        assert_eq!(attempt["query"], expected.name().as_str(), "{attempt}");
        assert!(
            words(attempt).iter().any(|(_, _, included)| *included),
            "{attempt}"
        );
    }
    // And differ from the names without a word, so the word had an effect.
    assert_ne!(attempts[0].1["query"], name(0).as_str());
    assert_eq!(last.1["name"], attempts[2].1["query"]);
}

#[tokio::test]
async fn a_word_is_trimmed_and_passed_through() {
    let h = Harness::new().await;
    let events = h.generate_with("?word=%20Moon%20").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(
        attempts[0]["query"],
        name_with(0, Some("Moon")).name().as_str()
    );
}

/// `mood` is no longer a parameter (ADR-27): old shared links with one still work, and it
/// changes nothing, whatever its value.
#[tokio::test]
async fn a_mood_is_accepted_and_ignored() {
    for query in ["?mood=dark", "?mood=any", "?mood=loud", "?mood="] {
        let h = Harness::new().await;
        let events = h.generate_with(query).await;
        let (attempts, done) = split(&events);
        assert_eq!(attempts[0]["query"], name(0).as_str(), "{query}");
        assert_eq!(*done, name(0).as_str(), "{query}");
    }
    let h = Harness::new().await;
    let events = h.generate_with("?mood=dark&word=wolf").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(
        attempts[0]["query"],
        name_with(0, Some("wolf")).name().as_str()
    );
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
async fn unknown_parameters_are_still_ignored() {
    let h = Harness::new().await;
    let events = h.generate_with("?foo=bar").await;
    let (attempts, _) = split(&events);
    assert_eq!(attempts[0]["query"], name(0).as_str());
}

/// `GET <uri>` for a JSON endpoint: the status, the content type and the parsed body.
async fn get_json(h: &Harness, uri: &str) -> (StatusCode, Option<String>, Value) {
    let mut request = Request::get(uri).body(Body::empty()).unwrap();
    let peer: SocketAddr = PEER.parse().unwrap();
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = h.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = content_type(&response).map(str::to_owned);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, content_type, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn the_pattern_reaches_every_try() {
    let h = Harness::new().await;
    for index in 0..2 {
        let taken = name_in(index, None, Some("nouns-of-mass"));
        h.answer_name(taken.name(), Answer::Taken);
    }
    let events = h.generate_with("?pattern=nouns-of-mass").await;
    let (attempts, done) = split_any(&events);
    assert_eq!(attempts.len(), 3);
    // The names are those core makes for the same seeds and pattern, and of that shape.
    for (index, attempt) in attempts.iter().enumerate() {
        let expected = name_in(index, None, Some("nouns-of-mass"));
        assert_eq!(attempt["query"], expected.name().as_str(), "{attempt}");
        assert!(
            attempt["query"].as_str().unwrap().contains(" of "),
            "{attempt}"
        );
    }
    assert_ne!(attempts[0]["query"], name(0).as_str());
    assert_eq!(done["name"], attempts[2]["query"]);
}

#[tokio::test]
async fn the_pattern_and_the_word_go_together() {
    let h = Harness::new().await;
    let events = h
        .generate_with("?word=wolf&pattern=%20nouns-of-mass%20")
        .await;
    let (attempts, _) = split_any(&events);
    let expected = name_in(0, Some("wolf"), Some("nouns-of-mass"));
    assert_eq!(attempts[0]["query"], expected.name().as_str());
    assert!(
        attempts[0]["query"]
            .as_str()
            .unwrap()
            .starts_with("Wolves of ")
    );
    assert!(
        words(attempts[0])
            .iter()
            .any(|(text, _, included)| text == "Wolves" && *included)
    );
    // An unknown word fits a pattern with a modifier in front of a noun.
    let events = h
        .generate_with("?word=zephyrine&pattern=adjective-nouns")
        .await;
    let (attempts, _) = split_any(&events);
    assert!(
        attempts[0]["query"]
            .as_str()
            .unwrap()
            .starts_with("Zephyrine ")
    );
}

#[tokio::test]
async fn every_pattern_can_be_chosen_without_a_word() {
    for info in patterns() {
        let h = Harness::new().await;
        let events = h.generate_with(&format!("?pattern={}", info.id)).await;
        let (attempts, _) = split_any(&events);
        let expected = name_in(0, None, Some(info.id));
        assert_eq!(
            attempts[0]["query"],
            expected.name().as_str(),
            "{}",
            info.id
        );
    }
}

#[tokio::test]
async fn a_bad_pattern_is_a_400_before_the_stream() {
    for (query, code) in [
        ("?pattern=", "empty_pattern"),
        ("?pattern=%20%20", "empty_pattern"),
        ("?pattern=nope", "unknown_pattern"),
        ("?pattern=Adjective-Noun", "unknown_pattern"),
        ("?pattern=adjective-noun&pattern=no-nouns", "bad_query"),
        ("?pattern=nope&word=wolf", "unknown_pattern"),
        ("?word=&pattern=adjective-noun", "empty_word"),
        ("?pattern=compound&word=wolf", "word_does_not_fit"),
        ("?pattern=while-pronoun-verb&word=wolf", "word_does_not_fit"),
        ("?pattern=number-nouns&word=hollow", "word_does_not_fit"),
        (
            "?pattern=the-noun-is-adjective&word=zephyrine",
            "word_does_not_fit",
        ),
        (
            "?pattern=possessive-nouns&word=zephyrine",
            "word_does_not_fit",
        ),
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
async fn the_message_for_a_word_that_does_not_fit_names_both() {
    let h = Harness::new().await;
    let (status, _, body) = get_json(&h, "/api/generate?pattern=compound&word=wolf").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "\"wolf\" does not fit the pattern \"Compound\""
    );
}

#[tokio::test]
async fn a_word_that_fits_is_accepted_whichever_form_it_is_typed_in() {
    // `sent` is the past of a giving verb; `Verb Me the Noun` takes its plain form.
    let h = Harness::new().await;
    let events = h.generate_with("?pattern=verb-me-the-noun&word=sent").await;
    let (attempts, _) = split_any(&events);
    assert!(
        attempts[0]["query"]
            .as_str()
            .unwrap()
            .starts_with("Send Me the ")
    );
}

#[tokio::test]
async fn patterns_lists_the_table_in_order() {
    let h = Harness::new().await;
    let (status, content_type, body) = get_json(&h, "/api/patterns").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    assert_eq!(sorted_keys(&body), ["patterns"]);
    let listed = body["patterns"].as_array().unwrap();
    let table = patterns();
    assert_eq!(listed.len(), table.len());
    assert_eq!(listed.len(), 38);
    for (listed, info) in listed.iter().zip(&table) {
        assert_eq!(sorted_keys(listed), ["example", "id", "label"]);
        assert_eq!(listed["id"], info.id);
        assert_eq!(listed["label"], info.label);
        assert_eq!(listed["example"], info.example);
    }
    assert_eq!(listed[0]["id"], "adjective-noun");
    assert_eq!(listed[0]["example"], "Scarlet Town");
    assert_eq!(listed[3]["id"], "nouns-of-mass");
    // Every id the list shows is one the generator takes.
    for info in &table {
        let events = h.generate_with(&format!("?pattern={}", info.id)).await;
        assert_eq!(events.last().unwrap().0, "done");
    }
}

/// A first seed whose three tries, made without avoiding anything, repeat a pattern.
fn first_seed_with_a_repeated_pattern() -> u64 {
    (0..10_000)
        .find(|&first| {
            let patterns: Vec<_> = (0..MAX_TRIES as u64)
                .map(|i| generate_name_pattern(first + i))
                .collect();
            (0..patterns.len()).any(|i| patterns[..i].contains(&patterns[i]))
        })
        .expect("some seeds repeat a pattern")
}

fn generate_name_pattern(seed: u64) -> PatternId {
    generate_with(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    })
    .unwrap()
    .pattern()
}

#[tokio::test]
async fn the_tries_of_one_request_have_different_patterns() {
    let first = first_seed_with_a_repeated_pattern();
    let expected = tries(first, MAX_TRIES, None, None);
    let patterns: Vec<_> = expected.iter().map(|t| t.pattern().as_str()).collect();
    for (i, pattern) in patterns.iter().enumerate() {
        assert!(!patterns[..i].contains(pattern), "{patterns:?}");
    }
    let h = Harness::with_first_seed(20, first).await;
    for generated in &expected {
        h.answer_name(generated.name(), Answer::Taken);
    }
    let events = h.generate().await;
    let (attempts, done) = split_any(&events);
    assert_eq!(attempts.len(), MAX_TRIES);
    // The names are those core makes when each try leaves out the patterns before it, not the
    // ones the plain seeds would give.
    for (attempt, generated) in attempts.iter().zip(&expected) {
        assert_eq!(attempt["query"], generated.name().as_str(), "{attempt}");
    }
    assert!(done["name"].is_null(), "{done}");
}

#[tokio::test]
async fn a_chosen_pattern_is_kept_by_every_try_not_avoided() {
    let first = first_seed_with_a_repeated_pattern();
    let h = Harness::with_first_seed(20, first).await;
    let expected = tries(first, MAX_TRIES, None, Some("nouns-of-mass"));
    for generated in &expected {
        h.answer_name(generated.name(), Answer::Taken);
    }
    let events = h.generate_with("?pattern=nouns-of-mass").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(attempts.len(), MAX_TRIES);
    for (attempt, generated) in attempts.iter().zip(&expected) {
        assert_eq!(generated.pattern().as_str(), "nouns-of-mass");
        assert_eq!(attempt["query"], generated.name().as_str(), "{attempt}");
    }
}

// The level (ADR-44).

/// The first `count` tries of a request with a level whose seeds start at SEED: each avoids the
/// patterns of those before it, as the server does.
fn level_tries(
    count: usize,
    level: Level,
    word: Option<&str>,
    pattern: Option<&str>,
) -> Vec<ubn_core::GeneratedName> {
    let mut tries: Vec<ubn_core::GeneratedName> = Vec::new();
    for index in 0..count {
        let next = generate_with(&GenerateOptions {
            seed: SEED + index as u64,
            word: word.map(|word| IncludedWord::parse(word).unwrap()),
            pattern: pattern.map(|id| PatternId::parse(id).unwrap()),
            level: Some(level),
            avoid: tries.iter().map(|t| t.pattern()).collect(),
            candidates: None,
        })
        .unwrap();
        tries.push(next);
    }
    tries
}

fn word_count(name: &str) -> usize {
    name.split_whitespace().count()
}

#[tokio::test]
async fn the_level_reaches_every_try() {
    for level in Level::ALL {
        let h = Harness::new().await;
        let expected = level_tries(MAX_TRIES, level, None, None);
        // Every try is taken, so all three are made.
        for name in &expected {
            h.answer_name(name.name(), Answer::Taken);
        }
        let events = h.generate_with(&format!("?level={}", level.as_str())).await;
        let (attempts, _) = split_any(&events);
        assert_eq!(attempts.len(), MAX_TRIES, "{level:?}");
        for (attempt, expected) in attempts.iter().zip(&expected) {
            let query = attempt["query"].as_str().unwrap();
            assert_eq!(query, expected.name().as_str(), "{level:?}");
            let count = word_count(query);
            match level {
                Level::One => assert_eq!(count, 1, "{query}"),
                Level::Short => assert_eq!(count, 2, "{query}"),
                Level::Phrase => assert!((3..=5).contains(&count), "{query}"),
                Level::Sentence => assert!(count >= 3, "{query}"),
            }
            assert_eq!(attempt["words"].as_array().unwrap().len(), count, "{query}");
        }
        // The tries differ in shape, as without a level.
        let patterns: Vec<_> = expected.iter().map(|t| t.pattern()).collect();
        for (i, pattern) in patterns.iter().enumerate() {
            assert!(
                !patterns[..i].contains(pattern) || level == Level::One,
                "{level:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_level_goes_with_a_word_and_with_a_pattern() {
    let h = Harness::new().await;
    let events = h.generate_with("?level=phrase&word=wolf").await;
    let (attempts, _) = split_any(&events);
    let expected = level_tries(1, Level::Phrase, Some("wolf"), None);
    assert_eq!(attempts[0]["query"], expected[0].name().as_str());
    assert!(
        attempts[0]["words"]
            .as_array()
            .unwrap()
            .iter()
            .any(|word| word["included"] == true)
    );
    // A grammar pattern takes the level among its shapes.
    let h = Harness::new().await;
    let events = h.generate_with("?level=short&pattern=phrase-grammar").await;
    let (attempts, _) = split_any(&events);
    let expected = level_tries(1, Level::Short, None, Some("phrase-grammar"));
    assert_eq!(attempts[0]["query"], expected[0].name().as_str());
    assert_eq!(word_count(attempts[0]["query"].as_str().unwrap()), 2);
    // A fixed pattern and its own level.
    let h = Harness::new().await;
    let events = h.generate_with("?level=short&pattern=adjective-noun").await;
    let (attempts, _) = split_any(&events);
    assert_eq!(word_count(attempts[0]["query"].as_str().unwrap()), 2);
}

#[tokio::test]
async fn without_a_level_the_names_are_those_of_before() {
    // No parameters, and a query that leaves the level out, give the pinned names of the
    // fixed patterns; the grammar patterns are never drawn.
    for query in ["", "?word=wolf", "?mood=dark"] {
        let h = Harness::new().await;
        let events = h.generate_with(query).await;
        let (attempts, _) = split_any(&events);
        let word = query.strip_prefix("?word=");
        let expected = name_in(0, word, None);
        assert_eq!(attempts[0]["query"], expected.name().as_str(), "{query}");
        assert!(!expected.pattern().as_str().ends_with("-grammar"));
    }
}

#[tokio::test]
async fn a_bad_level_is_a_400_before_the_stream() {
    for (query, code) in [
        ("?level=", "empty_level"),
        ("?level=%20%20", "empty_level"),
        ("?level=long", "unknown_level"),
        ("?level=Short", "unknown_level"),
        ("?level=2", "unknown_level"),
        ("?level=short&level=phrase", "bad_query"),
        ("?level=nope&word=wolf", "unknown_level"),
        ("?word=&level=short", "empty_word"),
        ("?pattern=nope&level=short", "unknown_pattern"),
        // A level that the chosen pattern has no shape of, or that no name of can hold the word.
        (
            "?pattern=adjective-noun&level=sentence",
            "level_does_not_fit",
        ),
        (
            "?pattern=the-noun-is-adjective&level=short",
            "level_does_not_fit",
        ),
        ("?pattern=phrase-grammar&level=one", "level_does_not_fit"),
        ("?level=one&word=zephyrine", "level_does_not_fit"),
        // The pattern has a shape of the level but not one the word fits.
        (
            "?pattern=the-agents&level=short&word=wolf",
            "word_does_not_fit",
        ),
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
async fn the_message_for_a_level_that_does_not_fit_names_what_conflicts() {
    let h = Harness::new().await;
    let (status, _, body) =
        get_json(&h, "/api/generate?pattern=adjective-noun&level=sentence").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "the pattern \"Adjective Noun\" makes no name of the level \"sentence\""
    );
    let (_, _, body) = get_json(&h, "/api/generate?level=one&word=zephyrine").await;
    assert_eq!(
        body["message"],
        "no name of the level \"one\" can hold \"zephyrine\""
    );
}

#[tokio::test]
async fn levels_lists_every_level_shortest_first() {
    let h = Harness::new().await;
    let (status, content_type, body) = get_json(&h, "/api/levels").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    assert_eq!(sorted_keys(&body), ["levels"]);
    let listed = body["levels"].as_array().unwrap();
    let ids: Vec<&str> = listed.iter().map(|l| l["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["one", "short", "phrase", "sentence"]);
    for (listed, info) in listed.iter().zip(levels()) {
        assert_eq!(sorted_keys(listed), ["example", "id", "label", "words"]);
        assert_eq!(listed["label"], info.label);
        assert_eq!(listed["example"], info.example);
        assert_eq!(listed["words"], info.words);
    }
    assert_eq!(listed[1]["label"], "Short");
    assert_eq!(listed[1]["words"], "2");
    assert_eq!(listed[2]["words"], "3 to 5");
    // Every id the list shows is one the generator takes, and `/api/patterns` is as it was.
    for id in ids {
        let events = h.generate_with(&format!("?level={id}")).await;
        assert_eq!(events.last().unwrap().0, "done");
    }
    let (_, _, patterns) = get_json(&h, "/api/patterns").await;
    assert_eq!(sorted_keys(&patterns), ["patterns"]);
}
