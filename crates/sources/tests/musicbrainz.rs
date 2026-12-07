//! The MusicBrainz client against recorded responses served by `wiremock` (ADR-8). The
//! fixtures in `fixtures/musicbrainz/` come from the real API; see "Recording fixtures" in
//! CONTRIBUTING.md.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sources::musicbrainz::user_agent;
use sources::{MusicBrainz, MusicBrainzConfig, Source};
use ubn_core::{
    ArtistKind, BandName, Candidate, MatchClass, SourceId, SourceLink, SourceOutcome,
    UnavailableReason, summarize,
};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";
const MOTORHEAD: &str = "57961a97-3796-4bf7-9f02-a985a8979ae9";
/// The first five exact `Blackbird` matches, in search order, and the sixth.
const BLACKBIRDS: [&str; 5] = [
    "dd98a978-4829-498d-a256-03e7c54beadd",
    "fdf74dae-837b-4dd4-8f64-da5e2099ffae",
    "081942ef-7550-4f40-bbaf-06f5fcc75728",
    "336c3404-b788-4b9a-95e0-db07adaf4d78",
    "19f307e1-1ccc-4249-b122-fa8690c481e2",
];
const SIXTH_BLACKBIRD: &str = "65d5b037-19ac-462d-a278-b9f460a96c87";

fn fixture(file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/musicbrainz/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json(file: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(fixture(file), "application/json")
}

fn band(name: &str) -> BandName {
    BandName::parse(name).unwrap()
}

/// A client for the mock server, without the 1 s spacing and with 10 ms retry delays so tests
/// stay fast.
fn client(server: &MockServer) -> MusicBrainz {
    MusicBrainz::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> MusicBrainzConfig {
    MusicBrainzConfig {
        base_url: format!("{}/ws/2", server.uri()),
        timeout: Duration::from_secs(5),
        min_interval: Duration::ZERO,
        retry_delays: vec![Duration::from_millis(10); 2],
        ..MusicBrainzConfig::new(CONTACT)
    }
}

async fn mount_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/ws/2/artist"))
        .and(query_param("fmt", "json"))
        .and(query_param("limit", "25"))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The two enrichment requests for one artist, each expected exactly once.
async fn mount_enrichment(server: &MockServer, mbid: &str) {
    Mock::given(method("GET"))
        .and(path("/ws/2/release-group"))
        .and(query_param("artist", mbid))
        .and(query_param("limit", "1"))
        .and(query_param("fmt", "json"))
        .respond_with(json(&format!("release-groups-{mbid}.json")))
        .expect(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/ws/2/artist/{mbid}")))
        .and(query_param("inc", "url-rels"))
        .and(query_param("fmt", "json"))
        .respond_with(json(&format!("artist-{mbid}.json")))
        .expect(1)
        .mount(server)
        .await;
}

/// Answers the requests to `url_path` with `responses` in turn (the last one again once they
/// run out), noting when each request arrived in `arrivals`.
async fn mount_sequence(
    server: &MockServer,
    url_path: &str,
    responses: Vec<ResponseTemplate>,
    arrivals: &Arc<Mutex<Vec<Instant>>>,
) {
    Mock::given(method("GET"))
        .and(path(url_path))
        .respond_with(Sequence {
            responses,
            arrivals: arrivals.clone(),
        })
        .mount(server)
        .await;
}

struct Sequence {
    responses: Vec<ResponseTemplate>,
    arrivals: Arc<Mutex<Vec<Instant>>>,
}

impl Respond for Sequence {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        let mut arrivals = self.arrivals.lock().unwrap();
        arrivals.push(Instant::now());
        let index = (arrivals.len() - 1).min(self.responses.len() - 1);
        self.responses[index].clone()
    }
}

fn candidates(outcome: SourceOutcome) -> Vec<Candidate> {
    match outcome {
        SourceOutcome::Available { candidates } => candidates,
        other => panic!("expected candidates, got {other:?}"),
    }
}

fn find<'a>(candidates: &'a [Candidate], mbid: &str) -> &'a Candidate {
    candidates
        .iter()
        .find(|c| c.source_id == mbid)
        .unwrap_or_else(|| panic!("no candidate {mbid}"))
}

fn unavailable(outcome: SourceOutcome) -> (UnavailableReason, String) {
    match outcome {
        SourceOutcome::Unavailable { reason, message } => (reason, message),
        other => panic!("expected unavailable, got {other:?}"),
    }
}

#[tokio::test]
async fn it_is_the_musicbrainz_source() {
    let server = MockServer::start().await;
    assert_eq!(client(&server).id(), SourceId::MusicBrainz);
}

#[tokio::test]
async fn search_results_become_candidates_and_the_exact_match_is_enriched() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;
    mount_enrichment(&server, MOTORHEAD).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 25, "every search result is a candidate");
    assert_eq!(
        found[0],
        Candidate {
            source: SourceId::MusicBrainz,
            source_id: MOTORHEAD.into(),
            name: "Motörhead".into(),
            url: format!("https://musicbrainz.org/artist/{MOTORHEAD}"),
            kind: Some(ArtistKind::Group),
            country: Some("GB".into()),
            begin_year: Some(1975),
            end_year: Some(2015),
            release_count: Some(348),
            has_wiki: Some(true),
            followers: None,
            popularity: None,
            listeners: None,
            links: vec![SourceLink {
                source: SourceId::Discogs,
                source_id: "233658".into(),
            }],
        }
    );

    // Not exact matches: parsed, but not enriched.
    let sherwood = find(&found, "02966404-7ae8-42d1-8bc8-d4bfdf261e91");
    assert_eq!(sherwood.name, "Jim “Motorhead” Sherwood");
    assert_eq!(sherwood.kind, Some(ArtistKind::Person));
    assert_eq!(sherwood.country.as_deref(), Some("US"));
    assert_eq!(
        (sherwood.begin_year, sherwood.end_year),
        (Some(1942), Some(2011))
    );
    assert_eq!(sherwood.release_count, None);
    assert_eq!(sherwood.has_wiki, None);
    assert!(sherwood.links.is_empty());

    let rotorhead = find(&found, "228d5739-7069-4d7c-9122-c8bb60a57582");
    assert_eq!(rotorhead.kind, None, "no type in the response");
    assert_eq!(rotorhead.country, None);
    assert_eq!((rotorhead.begin_year, rotorhead.end_year), (None, None));
}

#[tokio::test]
async fn only_the_first_five_exact_matches_are_enriched() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-blackbird.json")).await;
    for mbid in BLACKBIRDS {
        mount_enrichment(&server, mbid).await;
    }

    let found = candidates(client(&server).search(&band("Blackbird")).await);

    for mbid in BLACKBIRDS {
        let c = find(&found, mbid);
        assert!(c.release_count.is_some(), "{mbid} enriched");
        assert!(c.has_wiki.is_some(), "{mbid} enriched");
    }
    // Release counts, Wikidata and Discogs links as recorded.
    let mx = find(&found, BLACKBIRDS[0]);
    assert_eq!((mx.release_count, mx.has_wiki), (Some(3), Some(false)));
    assert!(mx.links.is_empty());
    let nl = find(&found, BLACKBIRDS[2]);
    assert_eq!(nl.has_wiki, Some(false));
    assert_eq!(
        nl.links,
        [SourceLink {
            source: SourceId::Discogs,
            source_id: "6932687".into()
        }]
    );
    let us = find(&found, BLACKBIRDS[3]);
    assert_eq!((us.release_count, us.has_wiki), (Some(5), Some(true)));
    assert_eq!(us.links[0].source_id, "295001");

    let sixth = find(&found, SIXTH_BLACKBIRD);
    assert_eq!(sixth.name, "Blackbird");
    assert_eq!((sixth.release_count, sixth.has_wiki), (None, None));
    // Near matches aren't enriched either.
    let eighth = find(&found, "a4c6f0bb-67d7-4d27-bb53-1b4931b6ffac");
    assert_eq!(eighth.release_count, None);
    // The `expect(1)` on each enrichment mock is checked when the server drops.
}

/// The near-match rule (SPEC §4.2) over the recorded searches: the near matches are the
/// typos of the name, not the names that only look alike (`DoorHead`, `MOTORHELL`,
/// `Rotorhead`).
#[tokio::test]
async fn near_matches_in_the_recorded_searches() {
    for (query, search, enriched, near) in [
        (
            "Motörhead",
            "search-motorhead.json",
            &[MOTORHEAD][..],
            &["Motorheadz", "Motörheads"][..],
        ),
        (
            "Blackbird",
            "search-blackbird.json",
            &BLACKBIRDS[..],
            &[][..],
        ),
    ] {
        let server = MockServer::start().await;
        mount_search(&server, json(search)).await;
        for mbid in enriched {
            mount_enrichment(&server, mbid).await;
        }
        let name = band(query);
        let outcome = client(&server).search(&name).await;

        let summary = summarize(name.normalized(), &[(SourceId::MusicBrainz, outcome)]);
        let mut found: Vec<_> = summary
            .matches
            .iter()
            .filter(|m| m.class == MatchClass::Near)
            .map(|m| m.name.as_str())
            .collect();
        found.sort_unstable();
        assert_eq!(found, near, "{query}");
    }
}

#[tokio::test]
async fn requests_carry_the_descriptive_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ws/2/artist"))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json("search-motorhead.json"))
        .expect(1)
        .mount(&server)
        .await;
    assert!(user_agent(CONTACT).starts_with("UniqueBandName/"));

    // No exact match in the results, so the search is the only request.
    let found = candidates(client(&server).search(&band("Nothing Like It")).await);
    assert_eq!(found.len(), 25);
    assert!(found.iter().all(|c| c.release_count.is_none()));
}

#[tokio::test]
async fn the_query_is_sent_as_built() {
    let server = MockServer::start().await;
    let name = band("Black Bird");
    Mock::given(method("GET"))
        .and(path("/ws/2/artist"))
        .and(query_param(
            "query",
            sources::musicbrainz::search_query(&name).as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"artists":[]}"#))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        client(&server).search(&name).await,
        SourceOutcome::Available { candidates: vec![] }
    );
}

#[tokio::test]
async fn a_503_is_retried_twice_then_means_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(path("/ws/2/artist"))
        .respond_with(ResponseTemplate::new(503))
        .expect(3)
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("503"), "{message}");
    assert!(message.contains("still after 2 retries"), "{message}");
}

#[tokio::test]
async fn a_search_answered_503_then_200_is_available() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![ResponseTemplate::new(503), json("search-motorhead.json")];
    mount_sequence(&server, "/ws/2/artist", responses, &arrivals).await;
    mount_enrichment(&server, MOTORHEAD).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 25);
    assert_eq!(found[0].release_count, Some(348));
    assert_eq!(arrivals.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_429_is_retried_too() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![
        ResponseTemplate::new(429),
        ResponseTemplate::new(200).set_body_string(r#"{"artists":[]}"#),
    ];
    mount_sequence(&server, "/ws/2/artist", responses, &arrivals).await;
    assert_eq!(
        client(&server).search(&band("Motörhead")).await,
        SourceOutcome::Available { candidates: vec![] }
    );
    assert_eq!(arrivals.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn enrichment_answered_503_twice_then_200_is_available() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![
        ResponseTemplate::new(503),
        ResponseTemplate::new(503),
        json(&format!("release-groups-{MOTORHEAD}.json")),
    ];
    mount_sequence(&server, "/ws/2/release-group", responses, &arrivals).await;
    Mock::given(path(format!("/ws/2/artist/{MOTORHEAD}")))
        .respond_with(json(&format!("artist-{MOTORHEAD}.json")))
        .expect(1)
        .mount(&server)
        .await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found[0].release_count, Some(348));
    assert_eq!(found[0].has_wiki, Some(true));
    assert_eq!(arrivals.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn a_failed_enrichment_makes_the_whole_search_unavailable() {
    // A half-enriched result would be cached for a week with wrong release counts.
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;
    Mock::given(path("/ws/2/release-group"))
        .respond_with(ResponseTemplate::new(503))
        .expect(3)
        .mount(&server)
        .await;
    let (reason, _) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn retry_after_replaces_the_backoff() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![
        ResponseTemplate::new(503).insert_header("retry-after", "1"),
        ResponseTemplate::new(200).set_body_string(r#"{"artists":[]}"#),
    ];
    mount_sequence(&server, "/ws/2/artist", responses, &arrivals).await;

    candidates(client(&server).search(&band("Motörhead")).await);

    let arrivals = arrivals.lock().unwrap();
    let gap = arrivals[1] - arrivals[0];
    // The backoff is 10 ms; `Retry-After: 1` asks for a second.
    assert!(gap >= Duration::from_millis(950), "retried {gap:?} later");
}

#[tokio::test]
async fn retry_after_is_capped() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![
        ResponseTemplate::new(503).insert_header("retry-after", "60"),
        ResponseTemplate::new(200).set_body_string(r#"{"artists":[]}"#),
    ];
    mount_sequence(&server, "/ws/2/artist", responses, &arrivals).await;
    let config = MusicBrainzConfig {
        max_retry_after: Duration::from_millis(200),
        ..config(&server)
    };

    candidates(
        MusicBrainz::new(config)
            .unwrap()
            .search(&band("Motörhead"))
            .await,
    );

    let arrivals = arrivals.lock().unwrap();
    let gap = arrivals[1] - arrivals[0];
    assert!(gap >= Duration::from_millis(190), "retried {gap:?} later");
    assert!(gap < Duration::from_secs(5), "retried {gap:?} later");
}

#[tokio::test]
async fn retries_wait_for_the_throttle() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let responses = vec![
        ResponseTemplate::new(503),
        ResponseTemplate::new(200).set_body_string(r#"{"artists":[]}"#),
    ];
    mount_sequence(&server, "/ws/2/artist", responses, &arrivals).await;
    let config = MusicBrainzConfig {
        min_interval: Duration::from_millis(300),
        retry_delays: vec![Duration::ZERO],
        ..config(&server)
    };

    candidates(
        MusicBrainz::new(config)
            .unwrap()
            .search(&band("Motörhead"))
            .await,
    );

    let arrivals = arrivals.lock().unwrap();
    let gap = arrivals[1] - arrivals[0];
    // No backoff at all: only the throttle spaces the retry.
    assert!(gap >= Duration::from_millis(280), "retried {gap:?} later");
}

#[tokio::test]
async fn retries_stop_when_the_search_budget_is_spent() {
    let server = MockServer::start().await;
    Mock::given(path("/ws/2/artist"))
        .respond_with(ResponseTemplate::new(503))
        .expect(2)
        .mount(&server)
        .await;
    let config = MusicBrainzConfig {
        retry_delays: vec![Duration::from_millis(100); 2],
        retry_budget: Duration::from_millis(150),
        ..config(&server)
    };
    let (reason, message) = unavailable(
        MusicBrainz::new(config)
            .unwrap()
            .search(&band("Motörhead"))
            .await,
    );
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("still after 1 retry"), "{message}");
}

#[tokio::test]
async fn other_http_errors_are_errors_and_not_retried() {
    let server = MockServer::start().await;
    Mock::given(path("/ws/2/artist"))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("500"), "{message}");
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout_and_not_retried() {
    let server = MockServer::start().await;
    Mock::given(path("/ws/2/artist"))
        .respond_with(json("search-motorhead.json").set_delay(Duration::from_secs(5)))
        .expect(1)
        .mount(&server)
        .await;
    let config = MusicBrainzConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    };
    let client = MusicBrainz::new(config).unwrap();
    let (reason, _) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Timeout);
}

#[tokio::test]
async fn malformed_json_is_an_error() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(200).set_body_raw(r#"{"artists": [{"id": "#, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("can't read"), "{message}");
}

#[tokio::test]
async fn an_unreachable_server_is_an_error() {
    // A port nobody listens on. Not a dropped `MockServer`: wiremock pools those, so the
    // request would reach another test's server.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = MusicBrainzConfig {
        base_url: format!("http://127.0.0.1:{port}/ws/2"),
        min_interval: Duration::ZERO,
        ..MusicBrainzConfig::new(CONTACT)
    };
    let client = MusicBrainz::new(config).unwrap();
    let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("request failed"), "{message}");
}

/// Answers with a fixture and notes when each request arrived.
struct Recording {
    arrivals: Arc<Mutex<Vec<Instant>>>,
}

impl Respond for Recording {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        self.arrivals.lock().unwrap().push(Instant::now());
        json("search-motorhead.json")
    }
}

/// The throttle itself is tested with paused time in `src/throttle.rs`; this shows the client
/// uses it, and that clones share it, with real requests and the production 1 s interval.
#[tokio::test]
async fn concurrent_searches_from_clones_are_spaced_by_the_interval() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    Mock::given(path("/ws/2/artist"))
        .respond_with(Recording {
            arrivals: arrivals.clone(),
        })
        .expect(2)
        .mount(&server)
        .await;
    let config = MusicBrainzConfig {
        min_interval: Duration::from_secs(1),
        ..config(&server)
    };
    let first = MusicBrainz::new(config).unwrap();
    let second = first.clone();

    // Names without an exact match in the fixture: one request per search.
    let (one, other) = (band("Not Here"), band("Nor This"));
    let (a, b) = tokio::join!(first.search(&one), second.search(&other));
    candidates(a);
    candidates(b);

    let arrivals = arrivals.lock().unwrap();
    assert_eq!(arrivals.len(), 2);
    let gap = arrivals[1] - arrivals[0];
    // The throttle spaces the sends by 1 s; allow for network jitter on the way in.
    assert!(gap >= Duration::from_millis(950), "requests {gap:?} apart");
}
