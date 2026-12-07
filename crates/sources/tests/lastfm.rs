//! The Last.fm client against fixture responses served by `wiremock` (ADR-8). The fixtures in
//! `fixtures/lastfm/` are hand-written to the documented API shapes until someone with an API
//! key re-records them (see the README there and "Recording fixtures" in CONTRIBUTING.md).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sources::lastfm::user_agent;
use sources::{LastFm, LastFmConfig, MusicBrainz, MusicBrainzConfig, Source};
use ubn_core::{
    BandName, Candidate, MatchClass, SourceId, SourceLink, SourceOutcome, UnavailableReason,
};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";
const KEY: &str = "test-k3y-do-not-leak";
const MOTORHEAD_MBID: &str = "57961a97-3796-4bf7-9f02-a985a8979ae9";
const MOTORHEAD_URL: &str = "https://www.last.fm/music/Mot%C3%B6rhead";

fn fixture(source: &str, file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/{source}/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json_with_status(status: u16, file: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(fixture("lastfm", file), "application/json")
}

fn json(file: &str) -> ResponseTemplate {
    json_with_status(200, file)
}

fn band(name: &str) -> BandName {
    BandName::parse(name).unwrap()
}

/// A client for the mock server, without the 1 s spacing so tests stay fast.
fn client(server: &MockServer) -> LastFm {
    LastFm::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> LastFmConfig {
    LastFmConfig {
        base_url: server.uri(),
        timeout: Duration::from_secs(5),
        min_interval: Duration::ZERO,
        ..LastFmConfig::new(CONTACT, Some(KEY.into()))
    }
}

async fn mount_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/"))
        .and(query_param("method", "artist.search"))
        .and(query_param("format", "json"))
        .respond_with(response)
        .mount(server)
        .await;
}

fn candidates(outcome: SourceOutcome) -> Vec<Candidate> {
    match outcome {
        SourceOutcome::Available { candidates } => candidates,
        other => panic!("expected candidates, got {other:?}"),
    }
}

fn find<'a>(candidates: &'a [Candidate], name: &str) -> &'a Candidate {
    candidates
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no candidate {name}"))
}

fn unavailable(outcome: SourceOutcome) -> (UnavailableReason, String) {
    match outcome {
        SourceOutcome::Unavailable { reason, message } => {
            assert!(!message.contains(KEY), "key in message: {message}");
            (reason, message)
        }
        other => panic!("expected unavailable, got {other:?}"),
    }
}

#[tokio::test]
async fn it_is_the_lastfm_source() {
    let server = MockServer::start().await;
    assert_eq!(client(&server).id(), SourceId::LastFm);
}

#[tokio::test]
async fn search_results_become_candidates_with_listeners() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 6, "every search result is a candidate");
    assert_eq!(
        found[0],
        Candidate {
            source: SourceId::LastFm,
            source_id: MOTORHEAD_URL.into(),
            name: "Motörhead".into(),
            url: MOTORHEAD_URL.into(),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners: Some(1_873_420),
            links: vec![SourceLink {
                source: SourceId::MusicBrainz,
                source_id: MOTORHEAD_MBID.into(),
            }],
        }
    );

    // Without an MBID there is no link; the URL is still the ID.
    let plain = find(&found, "Motorhead");
    assert_eq!(plain.source_id, "https://www.last.fm/music/Motorhead");
    assert_eq!(plain.url, plain.source_id);
    assert_eq!(plain.listeners, Some(98_211));
    assert!(plain.links.is_empty());

    let other = find(&found, "Motörhead & Girlschool");
    assert_eq!(
        other.url,
        "https://www.last.fm/music/Mot%C3%B6rhead+&+Girlschool"
    );
    assert_eq!(other.listeners, Some(25_877));
    assert!(
        found
            .iter()
            .all(|c| c.followers.is_none() && c.popularity.is_none())
    );
}

#[tokio::test]
async fn names_and_ids_come_through_as_last_fm_spells_them() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-blackbird.json")).await;

    let found = candidates(client(&server).search(&band("Blackbird")).await);

    let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Blackbird",
            "Blackbirds",
            "Black Bird",
            "eighth blackbird",
            "The Blackbirds",
            "Blackbird Blackbird"
        ]
    );
    let blackbird = find(&found, "Blackbird");
    assert_eq!(blackbird.listeners, Some(41_873));
    assert_eq!(
        blackbird.links[0].source_id,
        "dd98a978-4829-498d-a256-03e7c54beadd"
    );
    assert_eq!(
        find(&found, "Black Bird").source_id,
        "https://www.last.fm/music/Black+Bird"
    );
}

#[tokio::test]
async fn no_results_is_an_empty_answer() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-no-results.json")).await;
    let found = candidates(client(&server).search(&band("Qxzv Plorp")).await);
    assert!(found.is_empty());
}

#[tokio::test]
async fn requests_carry_the_key_the_name_and_the_descriptive_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .and(query_param("method", "artist.search"))
        .and(query_param("artist", "Motörhead"))
        .and(query_param("limit", "30"))
        .and(query_param("api_key", KEY))
        .and(query_param("format", "json"))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json("search-motorhead.json"))
        .expect(1)
        .mount(&server)
        .await;
    assert!(user_agent(CONTACT).starts_with("UniqueBandName/"));

    let found = candidates(client(&server).search(&band("Motörhead")).await);
    assert_eq!(found[0].listeners, Some(1_873_420));
}

#[tokio::test]
async fn without_a_key_nothing_is_sent() {
    let server = MockServer::start().await;
    Mock::given(path("/"))
        .respond_with(json("search-motorhead.json"))
        .expect(0)
        .mount(&server)
        .await;
    for api_key in [None, Some(String::new()), Some("  ".into())] {
        let config = LastFmConfig {
            api_key,
            ..config(&server)
        };
        let client = LastFm::new(config).unwrap();
        assert!(format!("{client:?}").contains("configured: false"));
        assert!(!client.is_configured());
        let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::NotConfigured);
        assert!(message.contains("LASTFM_API_KEY"), "{message}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_key_is_not_in_debug_output() {
    let server = MockServer::start().await;
    let config = config(&server);
    assert!(!format!("{config:?}").contains(KEY));
    let client = LastFm::new(config).unwrap();
    assert!(!format!("{client:?}").contains(KEY));
    assert!(client.is_configured());
}

#[tokio::test]
async fn error_29_means_rate_limited_even_with_http_200() {
    for status in [200, 429] {
        let server = MockServer::start().await;
        mount_search(&server, json_with_status(status, "error-29.json")).await;
        let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::RateLimited, "HTTP {status}");
        assert!(message.contains("error 29"), "{message}");
    }
}

#[tokio::test]
async fn a_bare_429_means_rate_limited() {
    let server = MockServer::start().await;
    mount_search(&server, ResponseTemplate::new(429)).await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("429"), "{message}");
}

#[tokio::test]
async fn a_rejected_key_is_an_error_that_does_not_show_it() {
    for status in [403, 200] {
        let server = MockServer::start().await;
        mount_search(&server, json_with_status(status, "error-10.json")).await;
        let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::Error, "HTTP {status}");
        assert!(message.contains("rejected the API key"), "{message}");
        assert!(message.contains("error 10"), "{message}");
    }
}

#[tokio::test]
async fn other_error_bodies_are_errors_with_last_fm_s_message() {
    let server = MockServer::start().await;
    mount_search(&server, json("error-11.json")).await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("error 11"), "{message}");
    assert!(message.contains("Service Offline"), "{message}");
}

#[tokio::test]
async fn an_error_body_echoing_the_key_is_scrubbed() {
    let server = MockServer::start().await;
    let body = format!(r#"{{"error": 6, "message": "Invalid parameters: api_key={KEY}"}}"#);
    mount_search(
        &server,
        ResponseTemplate::new(400).set_body_raw(body, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("api_key=<key>"), "{message}");
}

#[tokio::test]
async fn other_http_errors_are_errors() {
    let server = MockServer::start().await;
    mount_search(&server, ResponseTemplate::new(500)).await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("500"), "{message}");
}

#[tokio::test]
async fn malformed_json_is_an_error() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(200)
            .set_body_raw(r#"{"results": {"artistmatches": "#, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("can't read"), "{message}");
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        json("search-motorhead.json").set_delay(Duration::from_secs(5)),
    )
    .await;
    let config = LastFmConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    };
    let client = LastFm::new(config).unwrap();
    let (reason, _) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Timeout);
}

#[tokio::test]
async fn an_unreachable_server_is_an_error_without_the_url() {
    // A port nobody listens on. Not a dropped `MockServer`: wiremock pools those, so the
    // request would reach another test's server. The request URL holds the key: the message
    // must not (`unavailable` checks).
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = LastFmConfig {
        base_url: format!("http://127.0.0.1:{port}"),
        min_interval: Duration::ZERO,
        ..LastFmConfig::new(CONTACT, Some(KEY.into()))
    };
    let client = LastFm::new(config).unwrap();
    let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("request failed"), "{message}");
    assert!(!message.contains("api_key"), "{message}");
}

/// Last.fm gives the artist's MusicBrainz ID; the client turns it into a link, so `summarize`
/// counts the same artist from both sources once.
#[tokio::test]
async fn the_same_artist_from_musicbrainz_and_last_fm_is_one_match() {
    let server = MockServer::start().await;
    let mb_json = |file: &str| {
        ResponseTemplate::new(200).set_body_raw(fixture("musicbrainz", file), "application/json")
    };
    Mock::given(path("/ws/2/artist"))
        .respond_with(mb_json("search-motorhead.json"))
        .mount(&server)
        .await;
    Mock::given(path("/ws/2/release-group"))
        .respond_with(mb_json(&format!("release-groups-{MOTORHEAD_MBID}.json")))
        .mount(&server)
        .await;
    Mock::given(path(format!("/ws/2/artist/{MOTORHEAD_MBID}")))
        .respond_with(mb_json(&format!("artist-{MOTORHEAD_MBID}.json")))
        .mount(&server)
        .await;
    mount_search(&server, json("search-motorhead.json")).await;
    let musicbrainz = MusicBrainz::new(MusicBrainzConfig {
        base_url: format!("{}/ws/2", server.uri()),
        min_interval: Duration::ZERO,
        ..MusicBrainzConfig::new(CONTACT)
    })
    .unwrap();

    let name = band("Motörhead");
    let mb = musicbrainz.search(&name).await;
    let lastfm = client(&server).search(&name).await;

    let summary = ubn_core::summarize(
        name.normalized(),
        &[(SourceId::MusicBrainz, mb), (SourceId::LastFm, lastfm)],
    );
    let exact: Vec<_> = summary
        .matches
        .iter()
        .filter(|m| m.class == MatchClass::Exact)
        .collect();
    // Motörhead is one match from both sources. Last.fm's `Motorhead` page has no MBID, so
    // nothing ties it to the band: it stays a second exact match, from Last.fm alone.
    let sources: Vec<_> = exact.iter().map(|m| m.sources.clone()).collect();
    assert_eq!(
        sources,
        [
            vec![SourceId::MusicBrainz, SourceId::LastFm],
            vec![SourceId::LastFm]
        ],
        "{exact:#?}"
    );
    assert_eq!(exact[0].name, "Motörhead");
    let from_lastfm = exact[0]
        .candidates
        .iter()
        .find(|c| c.source == SourceId::LastFm)
        .unwrap();
    assert_eq!(from_lastfm.listeners, Some(1_873_420));
}

/// Answers with a fixture and notes when each request arrived.
struct Recording {
    arrivals: Arc<Mutex<Vec<Instant>>>,
}

impl Respond for Recording {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        self.arrivals.lock().unwrap().push(Instant::now());
        json("search-no-results.json")
    }
}

/// The throttle itself is tested with paused time in `src/throttle.rs`; this shows the client
/// uses it, and that clones share it, with real requests and the production 1 s interval.
#[tokio::test]
async fn concurrent_searches_from_clones_are_spaced_by_the_interval() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    Mock::given(path("/"))
        .respond_with(Recording {
            arrivals: arrivals.clone(),
        })
        .expect(2)
        .mount(&server)
        .await;
    let config = LastFmConfig {
        min_interval: Duration::from_secs(1),
        ..config(&server)
    };
    let first = LastFm::new(config).unwrap();
    let second = first.clone();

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
