//! Integration tests for the popularity sources in `GET /api/check` (SPEC §3.5–3.8, §7.1,
//! ADR-18): all five sources and ListenBrainz wired together, with fakes (ADR-8: no real APIs).
//!
//! - Deezer is never cached: it is asked on every check, and that doesn't cost a rate-limit
//!   slot.
//! - ListenBrainz counts are cached apart from the MusicBrainz result, only when ListenBrainz
//!   answered; a failure leaves them unknown and MusicBrainz available.
//! - Spotify and Last.fm without credentials don't lower the confidence.
//! - Deezer is off unless `DEEZER_ENABLED` (ADR-20): off, it sends nothing and doesn't lower
//!   the confidence; on, its failure makes the result partial. These tests run the real
//!   Deezer client against a `wiremock` server.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::{Cache, TTL};
use server::{AppState, Config, app};
use sources::listenbrainz::{ArtistPopularity, ListenBrainzError};
use sources::{Deezer, DeezerConfig, ListenerCounts, Source};
use tower::ServiceExt;
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason, normalize};
use wiremock::matchers::{any, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Motörhead's MBID, as in the recorded fixtures.
const MOTORHEAD: &str = "57961a97-3796-4bf7-9f02-a985a8979ae9";
/// Another MBID, for a second artist.
const MOTORHEADS: &str = "00000000-0000-4000-8000-000000000002";

/// A source that answers with a scripted outcome and counts its searches.
struct Fake {
    id: SourceId,
    configured: bool,
    outcome: Mutex<SourceOutcome>,
    calls: AtomicUsize,
}

impl Fake {
    fn new(id: SourceId, outcome: SourceOutcome) -> Arc<Self> {
        Arc::new(Self {
            id,
            configured: true,
            outcome: Mutex::new(outcome),
            calls: AtomicUsize::new(0),
        })
    }

    /// A source without its credentials: always `not_configured`.
    fn not_configured(id: SourceId) -> Arc<Self> {
        Arc::new(Self {
            id,
            configured: false,
            outcome: Mutex::new(SourceOutcome::Unavailable {
                reason: UnavailableReason::NotConfigured,
                message: format!("{id} is not configured"),
            }),
            calls: AtomicUsize::new(0),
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

    fn is_configured(&self) -> bool {
        self.configured
    }

    async fn search(&self, _name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.outcome.lock().unwrap().clone()
    }
}

type Counts = Result<HashMap<String, ArtistPopularity>, ListenBrainzError>;

/// A ListenBrainz that answers with scripted counts and records what it was asked.
struct FakeListenBrainz {
    answer: Mutex<Counts>,
    asked: Mutex<Vec<Vec<String>>>,
}

impl FakeListenBrainz {
    fn new(answer: Counts) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(answer),
            asked: Mutex::new(Vec::new()),
        })
    }

    fn answer(&self, answer: Counts) {
        *self.answer.lock().unwrap() = answer;
    }

    fn asked(&self) -> Vec<Vec<String>> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl ListenerCounts for FakeListenBrainz {
    async fn listener_counts(&self, mbids: &[String]) -> Counts {
        self.asked.lock().unwrap().push(mbids.to_vec());
        self.answer.lock().unwrap().clone()
    }
}

fn listeners(pairs: &[(&str, u64)]) -> Counts {
    Ok(pairs
        .iter()
        .map(|(mbid, n)| {
            (
                (*mbid).to_owned(),
                ArtistPopularity {
                    listeners: Some(*n),
                    listens: None,
                },
            )
        })
        .collect())
}

fn down() -> Counts {
    Err(ListenBrainzError {
        reason: UnavailableReason::Timeout,
        message: "ListenBrainz didn't answer".into(),
    })
}

fn candidate(source: SourceId, id: &str, name: &str) -> Candidate {
    Candidate {
        source,
        source_id: id.into(),
        name: name.into(),
        url: format!("https://example.org/{source}/{id}"),
        kind: None,
        country: None,
        begin_year: None,
        end_year: None,
        release_count: None,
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

/// MusicBrainz knows Motörhead, without releases or a wiki page, so only its numbers can make
/// it red.
fn motorhead_mb() -> SourceOutcome {
    let mut motorhead = candidate(SourceId::MusicBrainz, MOTORHEAD, "Motörhead");
    motorhead.country = Some("GB".into());
    motorhead.begin_year = Some(1975);
    motorhead.end_year = Some(2015);
    available(vec![motorhead])
}

/// Deezer's small "Motörhead" tribute page and a related act.
fn small_deezer() -> SourceOutcome {
    let mut page = candidate(SourceId::Deezer, "7", "Motörhead");
    page.followers = Some(12);
    let mut other = candidate(SourceId::Deezer, "3", "Metallica");
    other.followers = Some(8_199_028);
    available(vec![page, other])
}

/// 2026-01-01T00:00:00Z.
fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_767_225_600)
}

struct Harness {
    router: Router,
    cache: Cache,
    mb: Arc<Fake>,
    discogs: Arc<Fake>,
    spotify: Arc<Fake>,
    lastfm: Arc<Fake>,
    deezer: Arc<Fake>,
    listenbrainz: Arc<FakeListenBrainz>,
    now: Arc<Mutex<SystemTime>>,
}

impl Harness {
    /// All six: MusicBrainz with Motörhead, Discogs with nothing, Spotify and Last.fm not
    /// configured, Deezer with small pages, ListenBrainz with Motörhead's listeners.
    async fn new() -> Self {
        Self::build(
            Fake::not_configured(SourceId::Spotify),
            Fake::not_configured(SourceId::LastFm),
            20,
        )
        .await
    }

    async fn build(spotify: Arc<Fake>, lastfm: Arc<Fake>, per_minute: u32) -> Self {
        let cache = Cache::in_memory().await.unwrap();
        let mb = Fake::new(SourceId::MusicBrainz, motorhead_mb());
        let discogs = Fake::new(SourceId::Discogs, available(vec![]));
        let deezer = Fake::new(SourceId::Deezer, small_deezer());
        let listenbrainz = FakeListenBrainz::new(listeners(&[(MOTORHEAD, 185_037)]));
        let now = Arc::new(Mutex::new(t0()));
        let clock = {
            let now = Arc::clone(&now);
            Arc::new(move || *now.lock().unwrap())
        };
        let sources: Vec<Arc<dyn Source>> = vec![
            mb.clone(),
            discogs.clone(),
            spotify.clone(),
            lastfm.clone(),
            deezer.clone(),
        ];
        let state = AppState::new(cache.clone(), sources)
            .with_listenbrainz(listenbrainz.clone())
            .with_clock(clock)
            .with_rate_limit(per_minute);
        Self {
            router: app(&Config::default(), state),
            cache,
            mb,
            discogs,
            spotify,
            lastfm,
            deezer,
            listenbrainz,
            now,
        }
    }

    fn advance(&self, by: Duration) {
        *self.now.lock().unwrap() += by;
    }

    async fn get(&self, name: &str) -> (StatusCode, Value) {
        let response = self
            .router
            .clone()
            .oneshot(
                Request::get(format!("/api/check?name={name}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn check(&self, name: &str) -> Value {
        let (status, body) = self.get(name).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }
}

/// The match whose first candidate is from `source`.
fn match_from(body: &Value, source: &str) -> Value {
    body["summary"]["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["candidates"][0]["source"] == source)
        .unwrap_or_else(|| panic!("no {source} match in {body}"))
        .clone()
}

#[tokio::test]
async fn all_sources_are_wired_and_listeners_decide_the_verdict() {
    let h = Harness::new().await;
    let body = h.check("Mot%C3%B6rhead").await;

    assert_eq!(
        body["verdict"],
        json!({
            "level": "red",
            "rule": "popularity",
            "reason": "Motörhead (GB, 1975–2015) has 185,037 listeners on ListenBrainz",
            "confidence": "full",
            "based_on": ["musicbrainz", "discogs", "deezer"],
            "unavailable": [],
            "deciding_match": 0,
            "deciding_metric": "listenbrainz_listeners",
        })
    );
    let sources: Vec<_> = body["summary"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["source"].clone(), s["status"].clone()))
        .collect();
    assert_eq!(
        sources,
        [
            (json!("musicbrainz"), json!("available")),
            (json!("discogs"), json!("available")),
            (json!("spotify"), json!("unavailable")),
            (json!("lastfm"), json!("unavailable")),
            (json!("deezer"), json!("available")),
        ]
    );
    assert_eq!(body["summary"]["sources"][2]["reason"], "not_configured");

    // The numbers are on the matches and their candidates; unknown ones are null.
    let mb = match_from(&body, "musicbrainz");
    assert_eq!(mb["listeners"], 185_037);
    assert_eq!(mb["followers"], Value::Null);
    assert_eq!(mb["popularity"], Value::Null);
    assert_eq!(mb["candidates"][0]["listeners"], 185_037);
    let deezer = match_from(&body, "deezer");
    assert_eq!(deezer["followers"], 12);
    assert_eq!(deezer["listeners"], Value::Null);

    // ListenBrainz was asked once, for the MusicBrainz artist.
    assert_eq!(h.listenbrainz.asked(), [vec![MOTORHEAD.to_owned()]]);
    assert_eq!(
        (h.mb.calls(), h.discogs.calls(), h.deezer.calls()),
        (1, 1, 1)
    );
    // Unconfigured sources are asked, but send nothing.
    assert_eq!((h.spotify.calls(), h.lastfm.calls()), (1, 1));
}

#[tokio::test]
async fn deezer_fans_can_decide_the_verdict() {
    let h = Harness::new().await;
    h.mb.answer(available(vec![]));
    let mut motorhead = candidate(SourceId::Deezer, "2996", "Motörhead");
    motorhead.followers = Some(1_124_498);
    h.deezer.answer(available(vec![motorhead]));
    let body = h.check("Motorhead").await;
    assert_eq!(body["verdict"]["rule"], "popularity");
    assert_eq!(
        body["verdict"]["reason"],
        "Motörhead has 1,124,498 fans on Deezer"
    );
}

#[tokio::test]
async fn deezer_is_asked_on_every_check_and_never_stored() {
    let h = Harness::new().await;
    let first = h.check("Mot%C3%B6rhead").await;
    assert_eq!(first["cached"], false);
    h.advance(Duration::from_secs(3600));
    // Deezer's next answer differs: the second check shows it, so it isn't from a cache.
    let mut page = candidate(SourceId::Deezer, "7", "Motörhead");
    page.followers = Some(13);
    h.deezer.answer(available(vec![page]));
    let second = h.check("motorhead").await;

    assert_eq!((h.mb.calls(), h.discogs.calls()), (1, 1));
    assert_eq!(h.deezer.calls(), 2);
    assert_eq!(match_from(&second, "deezer")["followers"], 13);
    // Every cached source came from the cache: the result counts as cached, from the first
    // check's time, though Deezer answered just now.
    assert_eq!(second["cached"], true);
    assert_eq!(second["checked_at"], "2026-01-01T00:00:00Z");
    let key = normalize("Motörhead").unwrap();
    let stored = h.cache.get_fresh(SourceId::Deezer, &key, t0()).await;
    assert_eq!(stored.unwrap(), None);
}

#[tokio::test]
async fn a_cached_check_is_free_though_deezer_is_asked() {
    let h = Harness::build(
        Fake::not_configured(SourceId::Spotify),
        Fake::not_configured(SourceId::LastFm),
        1,
    )
    .await;
    h.check("Mot%C3%B6rhead").await;
    // The one slot is spent, but the same name again is cached: Deezer's search is free.
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(body["cached"], true);
    assert_eq!(h.deezer.calls(), 2);
    // A new name needs a MusicBrainz search: refused.
    let (status, body) = h.get("Blackbird").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(h.deezer.calls(), 2);
}

#[tokio::test]
async fn deezer_failing_makes_the_result_partial() {
    let h = Harness::new().await;
    h.deezer.answer(SourceOutcome::Unavailable {
        reason: UnavailableReason::RateLimited,
        message: "Deezer answered with error code 4".into(),
    });
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["verdict"]["confidence"], "partial");
    assert_eq!(body["verdict"]["unavailable"], json!(["deezer"]));
    // MusicBrainz and Discogs are cached as usual.
    assert_eq!(body["cached"], false);
    h.deezer.answer(small_deezer());
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(body["cached"], true);
}

#[tokio::test]
async fn unconfigured_spotify_and_lastfm_neither_lower_confidence_nor_cost_a_slot() {
    let h = Harness::build(
        Fake::not_configured(SourceId::Spotify),
        Fake::not_configured(SourceId::LastFm),
        1,
    )
    .await;
    h.mb.answer(available(vec![]));
    h.deezer.answer(available(vec![]));
    let body = h.check("Qxzv%20Plorp").await;
    assert_eq!(body["verdict"]["level"], "green");
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(
        body["verdict"]["reason"],
        "No artist with this name or a close one"
    );
    // Cached now, and Spotify and Last.fm would send nothing: free.
    let (status, _) = h.get("Qxzv%20Plorp").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn configured_spotify_and_lastfm_are_cached_and_their_failure_counts() {
    let mut spotify_page = candidate(SourceId::Spotify, "sp", "Motörhead");
    spotify_page.followers = Some(3_000_000);
    spotify_page.popularity = Some(70);
    let h = Harness::build(
        Fake::new(SourceId::Spotify, available(vec![spotify_page])),
        Fake::new(
            SourceId::LastFm,
            SourceOutcome::Unavailable {
                reason: UnavailableReason::Error,
                message: "Last.fm answered HTTP 500".into(),
            },
        ),
        20,
    )
    .await;
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(body["verdict"]["confidence"], "partial");
    assert_eq!(body["verdict"]["unavailable"], json!(["lastfm"]));
    let spotify = match_from(&body, "spotify");
    assert_eq!(spotify["followers"], 3_000_000);
    assert_eq!(spotify["popularity"], 70);
    h.check("Mot%C3%B6rhead").await;
    assert_eq!((h.spotify.calls(), h.lastfm.calls()), (1, 2));
}

#[tokio::test]
async fn listener_counts_are_cached_apart_from_the_musicbrainz_result() {
    let h = Harness::new().await;
    h.check("Mot%C3%B6rhead").await;
    h.advance(Duration::from_secs(3600));
    let body = h.check("Mot%C3%B6rhead").await;

    // From the cache, ListenBrainz included.
    assert_eq!(h.listenbrainz.asked().len(), 1);
    assert_eq!(h.mb.calls(), 1);
    assert_eq!(body["cached"], true);
    assert_eq!(match_from(&body, "musicbrainz")["listeners"], 185_037);
    // The stored MusicBrainz result is as the search returned it: without counts.
    let key = normalize("Motörhead").unwrap();
    let stored = h
        .cache
        .get_fresh(SourceId::MusicBrainz, &key, t0())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.candidates[0].listeners, None);
}

#[tokio::test]
async fn a_listenbrainz_failure_leaves_listeners_unknown_and_is_not_stored() {
    let h = Harness::new().await;
    h.listenbrainz.answer(down());
    let body = h.check("Mot%C3%B6rhead").await;

    // MusicBrainz is still there and available; the count is unknown, so amber.
    assert_eq!(body["verdict"]["level"], "amber");
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(body["summary"]["sources"][0]["status"], "available");
    assert_eq!(match_from(&body, "musicbrainz")["listeners"], Value::Null);

    // The next check, from the MusicBrainz cache, asks ListenBrainz again.
    h.listenbrainz.answer(listeners(&[(MOTORHEAD, 185_037)]));
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(h.mb.calls(), 1);
    assert_eq!(h.listenbrainz.asked().len(), 2);
    assert_eq!(body["verdict"]["rule"], "popularity");
    // Then it is stored.
    h.listenbrainz.answer(down());
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(h.listenbrainz.asked().len(), 2);
    assert_eq!(body["verdict"]["rule"], "popularity");
}

#[tokio::test]
async fn an_artist_without_listenbrainz_data_is_not_asked_again() {
    let h = Harness::new().await;
    h.listenbrainz.answer(listeners(&[]));
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(match_from(&body, "musicbrainz")["listeners"], Value::Null);
    h.check("Mot%C3%B6rhead").await;
    assert_eq!(h.listenbrainz.asked().len(), 1);
}

#[tokio::test]
async fn only_artists_without_a_fresh_count_are_asked() {
    let h = Harness::new().await;
    h.check("Mot%C3%B6rhead").await;
    // Another name whose search finds Motörhead again and one more artist.
    let mut more = match motorhead_mb() {
        SourceOutcome::Available { candidates } => candidates,
        _ => unreachable!(),
    };
    more.push(candidate(SourceId::MusicBrainz, MOTORHEADS, "Motörheads"));
    h.mb.answer(available(more));
    h.listenbrainz.answer(listeners(&[(MOTORHEADS, 3)]));
    let body = h.check("Mot%C3%B6rheads").await;

    assert_eq!(
        h.listenbrainz.asked(),
        [vec![MOTORHEAD.to_owned()], vec![MOTORHEADS.to_owned()]]
    );
    let listeners: Vec<_> = body["summary"]["matches"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["sources"] == json!(["musicbrainz"]))
        .map(|m| m["listeners"].clone())
        .collect();
    assert!(listeners.contains(&json!(185_037)), "{listeners:?}");
    assert!(listeners.contains(&json!(3)), "{listeners:?}");
}

#[tokio::test]
async fn listener_counts_expire_with_the_ttl() {
    let h = Harness::new().await;
    h.check("Mot%C3%B6rhead").await;
    h.advance(TTL);
    h.listenbrainz.answer(listeners(&[(MOTORHEAD, 190_000)]));
    let body = h.check("Mot%C3%B6rhead").await;
    assert_eq!(h.listenbrainz.asked().len(), 2);
    assert_eq!(match_from(&body, "musicbrainz")["listeners"], 190_000);
}

#[tokio::test]
async fn without_listenbrainz_there_are_no_counts() {
    let cache = Cache::in_memory().await.unwrap();
    let mb = Fake::new(SourceId::MusicBrainz, motorhead_mb());
    let sources: Vec<Arc<dyn Source>> = vec![mb];
    let router = app(&Config::default(), AppState::new(cache, sources));
    let response = router
        .oneshot(
            Request::get("/api/check?name=Motorhead")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(body["summary"]["matches"][0]["listeners"], Value::Null);
    assert_eq!(body["verdict"]["level"], "amber");
}

// --- DEEZER_ENABLED (ADR-20): the real Deezer client against a mock server ---

/// MusicBrainz with Motörhead, Discogs with nothing, Spotify and Last.fm not configured,
/// ListenBrainz with Motörhead's listeners, and the real Deezer client, on or off, against
/// `server`. A limit of one uncached check per minute.
async fn with_real_deezer(server: &MockServer, enabled: bool) -> Router {
    let deezer = Deezer::new(DeezerConfig {
        base_url: server.uri(),
        min_interval: Duration::ZERO,
        ..DeezerConfig::new("https://example.org/contact", enabled)
    })
    .unwrap();
    let sources: Vec<Arc<dyn Source>> = vec![
        Fake::new(SourceId::MusicBrainz, motorhead_mb()),
        Fake::new(SourceId::Discogs, available(vec![])),
        Fake::not_configured(SourceId::Spotify),
        Fake::not_configured(SourceId::LastFm),
        Arc::new(deezer),
    ];
    let state = AppState::new(Cache::in_memory().await.unwrap(), sources)
        .with_listenbrainz(FakeListenBrainz::new(listeners(&[(MOTORHEAD, 185_037)])))
        .with_clock(Arc::new(t0))
        .with_rate_limit(1);
    app(&Config::default(), state)
}

async fn check_on(router: &Router, name: &str) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::get(format!("/api/check?name={name}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

/// The Deezer summary entry of a check result.
fn deezer_summary(body: &Value) -> Value {
    body["summary"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"] == "deezer")
        .unwrap_or_else(|| panic!("no deezer summary in {body}"))
        .clone()
}

#[tokio::test]
async fn deezer_off_sends_nothing_and_leaves_the_result_full() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    let router = with_real_deezer(&server, false).await;

    let (status, body) = check_on(&router, "Mot%C3%B6rhead").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["verdict"]["level"], "red");
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(
        body["verdict"]["based_on"],
        json!(["musicbrainz", "discogs"])
    );
    assert_eq!(body["verdict"]["unavailable"], json!([]));
    let deezer = deezer_summary(&body);
    assert_eq!(deezer["status"], "unavailable");
    assert_eq!(deezer["reason"], "not_configured");
    // The same name again comes from the cache: Deezer off costs no rate-limit slot.
    let (status, body) = check_on(&router, "Mot%C3%B6rhead").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["cached"], true);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn deezer_on_is_searched_on_every_check_and_its_failure_makes_the_result_partial() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/artist"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/search/artist"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{
                "id": 2996,
                "name": "Motörhead",
                "link": "https://www.deezer.com/artist/2996",
                "nb_fan": 1_124_498,
            }],
            "total": 1,
        })))
        .mount(&server)
        .await;
    let router = with_real_deezer(&server, true).await;

    let (_, failed) = check_on(&router, "Mot%C3%B6rhead").await;
    assert_eq!(failed["verdict"]["confidence"], "partial");
    assert_eq!(failed["verdict"]["unavailable"], json!(["deezer"]));
    assert_eq!(deezer_summary(&failed)["reason"], "error");

    // Asked again though everything else is cached, and that is free (the one slot is spent).
    let (status, body) = check_on(&router, "Mot%C3%B6rhead").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["cached"], true);
    assert_eq!(body["verdict"]["confidence"], "full");
    assert_eq!(
        body["verdict"]["based_on"],
        json!(["musicbrainz", "discogs", "deezer"])
    );
    assert_eq!(match_from(&body, "deezer")["followers"], 1_124_498);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}
