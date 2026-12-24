//! Integration tests for `GET /api/names` with fake sources and pinned seeds (ADR-8, ADR-50).

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::Cache;
use server::{AppState, Config, app};
use sources::Source;
use tower::ServiceExt;
use ubn_core::{
    BandName, GenerateOptions, IdeaId, IncludedWord, Level, SourceId, SourceOutcome, generate_list,
};

/// A source that finds nothing and counts its searches.
struct Counting {
    calls: AtomicUsize,
}

#[async_trait]
impl Source for Counting {
    fn id(&self) -> SourceId {
        SourceId::MusicBrainz
    }

    async fn search(&self, _name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        SourceOutcome::Available { candidates: vec![] }
    }
}

/// The seed of the first request; each request takes the next.
const SEED: u64 = 1000;

struct Harness {
    router: Router,
    source: Arc<Counting>,
}

impl Harness {
    async fn new() -> Self {
        Self::with_rate_limit(20).await
    }

    async fn with_rate_limit(per_minute: u32) -> Self {
        let source = Arc::new(Counting {
            calls: AtomicUsize::new(0),
        });
        let next = AtomicU64::new(SEED);
        let state = AppState::new(
            Cache::in_memory().await.unwrap(),
            vec![Arc::clone(&source) as Arc<dyn Source>],
        )
        .with_rate_limit(per_minute)
        .with_seeds(Arc::new(move || next.fetch_add(1, Ordering::SeqCst)));
        Self {
            router: app(&Config::default(), state),
            source,
        }
    }

    async fn get(&self, path: &str) -> Response {
        let mut request = Request::get(path).body(Body::empty()).unwrap();
        let peer: SocketAddr = "192.0.2.1:50000".parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        self.router.clone().oneshot(request).await.unwrap()
    }

    /// `GET /api/names` with `query`, which must be a `200`; its body.
    async fn names(&self, query: &str) -> Value {
        let response = self.get(&format!("/api/names{query}")).await;
        assert_eq!(response.status(), StatusCode::OK, "{query}");
        json_of(response).await
    }
}

async fn json_of(response: Response) -> Value {
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

/// The body core's list makes for `options`.
fn expected(options: &GenerateOptions, count: usize) -> Value {
    let names: Vec<Value> = generate_list(options, count)
        .unwrap()
        .iter()
        .map(|name| {
            let words: Vec<Value> = name
                .words()
                .iter()
                .map(|w| json!({"text": w.text, "keepable": w.keepable, "included": w.included}))
                .collect();
            json!({"name": name.name().as_str(), "words": words})
        })
        .collect();
    json!({"checked": false, "names": names})
}

fn seeded(seed: u64) -> GenerateOptions {
    GenerateOptions {
        seed,
        ..GenerateOptions::default()
    }
}

#[tokio::test]
async fn the_list_has_twenty_names_of_the_next_seed_and_is_not_stored() {
    let h = Harness::new().await;
    let response = h.get("/api/names").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = json_of(response).await;
    assert_eq!(body["names"].as_array().unwrap().len(), 20);
    assert_eq!(body, expected(&seeded(SEED), 20));
    // The next request has the next seed.
    assert_eq!(h.names("").await, expected(&seeded(SEED + 1), 20));
}

#[tokio::test]
async fn count_is_from_1_to_20() {
    let h = Harness::new().await;
    for count in [1, 7, 20] {
        let body = h.names(&format!("?count={count}")).await;
        assert_eq!(body["names"].as_array().unwrap().len(), count);
    }
    for bad in [
        "",
        "%20",
        "0",
        "21",
        "-1",
        "abc",
        "1.5",
        "999999999999999999999",
    ] {
        let response = h.get(&format!("/api/names?count={bad}")).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad:?}");
        assert_eq!(
            json_of(response).await,
            json!({"error": "invalid_count", "message": "count must be a number from 1 to 20"}),
            "{bad:?}"
        );
    }
}

#[tokio::test]
async fn the_word_the_idea_and_the_level_go_to_core() {
    let h = Harness::new().await;
    let body = h
        .names("?word=%20wolf%20&idea=clash&level=short&count=5")
        .await;
    let options = GenerateOptions {
        word: Some(IncludedWord::parse("wolf").unwrap()),
        idea: Some(IdeaId::parse("clash").unwrap()),
        level: Some(Level::Short),
        ..seeded(SEED)
    };
    assert_eq!(body, expected(&options, 5));
    assert_eq!(body["names"][0]["words"][1]["included"], true);
}

/// The same `400`s as `/api/generate`, byte for byte.
#[tokio::test]
async fn bad_options_are_refused_as_by_generate() {
    let h = Harness::new().await;
    for (query, code) in [
        ("word=", "empty_word"),
        ("word=abcdefghijklmnopqrstu", "word_too_long"),
        ("word=two%20words", "word_not_letters"),
        ("idea=", "empty_idea"),
        ("idea=nope", "unknown_idea"),
        ("level=", "empty_level"),
        ("level=long", "unknown_level"),
        ("word=wolf&idea=invented-word", "word_does_not_fit"),
        ("word=jews", "word_does_not_fit"),
        ("idea=clash&level=sentence", "level_does_not_fit"),
        ("word=wolf&level=one", "level_does_not_fit"),
        ("word=a&word=b", "bad_query"),
    ] {
        let response = h.get(&format!("/api/names?{query}")).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        let body = json_of(response).await;
        assert_eq!(body["error"], code, "{query}");
        let generate = h.get(&format!("/api/generate?{query}")).await;
        assert_eq!(body, json_of(generate).await, "{query}");
    }
    let response = h.get("/api/names?count=1&count=2").await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(json_of(response).await["error"], "bad_query");
}

/// ADR-52: every list form of a refused word, in `/api/names` and `/api/generate` alike.
#[tokio::test]
async fn a_refused_word_is_a_400_in_both() {
    let h = Harness::new().await;
    for word in [
        "hitler",
        "Hitlers",
        "nazi",
        "Nazis",
        "Auschwitz",
        "G%C3%B6ring",
        "holocaust",
        "shoah",
        "genocide",
        "swastikas",
        "Gestapo",
        "KKK",
        "rape",
        "rapes",
        "Raped",
        "raping",
        "rapist",
        "rapists",
        "raper",
        "rapers",
        "rapey",
        "gangrape",
        "gangrapes",
        "gangraped",
        "gangraping",
        "gangrapist",
        "gangrapists",
        "molest",
        "molests",
        "molested",
        "molesting",
        "molester",
        "molesters",
        "molestation",
        "molestations",
        "pedophile",
        "pedophiles",
        "pedophilia",
        "pedophilic",
        "pedophiliac",
        "pedophiliacs",
        "paedophile",
        "paedophiles",
        "paedophilia",
        "paedophilic",
        "paedophiliac",
        "paedophiliacs",
        "pedo",
        "pedos",
        "paedo",
        "paedos",
        "pederast",
        "pederasts",
        "pederasty",
        "pederastic",
        "incest",
        "incestuous",
        "jailbait",
        "sodomize",
        "sodomizes",
        "sodomized",
        "sodomizing",
        "sodomise",
        "sodomises",
        "sodomised",
        "sodomising",
        "lynch",
        "Lynch",
        "lynches",
        "lynched",
        "lynching",
        "lynchings",
        "lyncher",
        "lynchers",
    ] {
        for path in ["names", "generate"] {
            let response = h.get(&format!("/api/{path}?word={word}")).await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{word}");
            let body = json_of(response).await;
            assert_eq!(body["error"], "word_does_not_fit", "{word}");
            let shown = word.replace("%C3%B6", "ö");
            assert_eq!(
                body["message"],
                format!("\"{shown}\" can't be used in a generated name")
            );
        }
    }
    assert_eq!(h.source.calls.load(Ordering::SeqCst), 0);
    // A common word near them is not refused.
    h.names("?word=frank").await;
}

#[tokio::test]
async fn no_source_is_asked_and_no_limit_is_used() {
    let h = Harness::with_rate_limit(1).await;
    h.names("").await;
    assert_eq!(h.source.calls.load(Ordering::SeqCst), 0);
    // The one uncached check of the minute is still there.
    assert_eq!(h.get("/api/check?name=one").await.status(), StatusCode::OK);
    assert_eq!(
        h.get("/api/check?name=two").await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    // With the limit used up the list is still there.
    for _ in 0..3 {
        h.names("?count=1").await;
    }
    assert_eq!(h.source.calls.load(Ordering::SeqCst), 1);
}
