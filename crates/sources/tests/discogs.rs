//! The Discogs client against fixture responses served by `wiremock` (ADR-8). The fixtures in
//! `fixtures/discogs/` are hand-written to the documented API shapes until someone with a
//! token re-records them (see the README there and "Recording fixtures" in CONTRIBUTING.md).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sources::discogs::user_agent;
use sources::{Discogs, DiscogsConfig, MusicBrainz, MusicBrainzConfig, Source};
use ubn_core::{BandName, Candidate, MatchClass, SourceId, SourceOutcome, UnavailableReason};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";
const TOKEN: &str = "test-t0ken-do-not-leak";
const MOTORHEAD: &str = "233658";
/// The first five exact `Blackbird` matches, in search order (suffixes stripped), and the sixth.
const BLACKBIRDS: [&str; 5] = ["295001", "6932687", "1498230", "3367109", "4120987"];
const SIXTH_BLACKBIRD: &str = "5551204";

fn fixture(source: &str, file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/{source}/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json(file: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(fixture("discogs", file), "application/json")
}

fn band(name: &str) -> BandName {
    BandName::parse(name).unwrap()
}

/// A client for the mock server, without the 1 s spacing so tests stay fast.
fn client(server: &MockServer) -> Discogs {
    Discogs::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> DiscogsConfig {
    DiscogsConfig {
        base_url: server.uri(),
        timeout: Duration::from_secs(5),
        min_interval: Duration::ZERO,
        ..DiscogsConfig::new(CONTACT, Some(TOKEN.into()))
    }
}

async fn mount_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/database/search"))
        .and(query_param("type", "artist"))
        .and(query_param("per_page", "25"))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The release-count request for one artist, expected exactly once.
async fn mount_releases(server: &MockServer, id: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/artists/{id}/releases")))
        .and(query_param("per_page", "1"))
        .respond_with(json(&format!("releases-{id}.json")))
        .expect(1)
        .mount(server)
        .await;
}

fn candidates(outcome: SourceOutcome) -> Vec<Candidate> {
    match outcome {
        SourceOutcome::Available { candidates } => candidates,
        other => panic!("expected candidates, got {other:?}"),
    }
}

fn find<'a>(candidates: &'a [Candidate], id: &str) -> &'a Candidate {
    candidates
        .iter()
        .find(|c| c.source_id == id)
        .unwrap_or_else(|| panic!("no candidate {id}"))
}

fn unavailable(outcome: SourceOutcome) -> (UnavailableReason, String) {
    match outcome {
        SourceOutcome::Unavailable { reason, message } => {
            assert!(!message.contains(TOKEN), "token in message: {message}");
            (reason, message)
        }
        other => panic!("expected unavailable, got {other:?}"),
    }
}

#[tokio::test]
async fn it_is_the_discogs_source() {
    let server = MockServer::start().await;
    assert_eq!(client(&server).id(), SourceId::Discogs);
}

#[tokio::test]
async fn search_results_become_candidates_and_the_exact_match_is_enriched() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;
    mount_releases(&server, MOTORHEAD).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 7, "every search result is a candidate");
    assert_eq!(
        found[0],
        Candidate {
            source: SourceId::Discogs,
            source_id: MOTORHEAD.into(),
            name: "Motörhead".into(),
            url: format!("https://www.discogs.com/artist/{MOTORHEAD}"),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: Some(4127),
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners: None,
            links: vec![],
        }
    );

    // Not exact matches: parsed, but not enriched.
    let other = find(&found, "1407432");
    assert_eq!(other.name, "Motörheadache");
    assert_eq!(other.url, "https://www.discogs.com/artist/1407432");
    assert_eq!(other.release_count, None);
}

#[tokio::test]
async fn the_disambiguation_suffix_is_stripped_from_names() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-blackbird.json")).await;
    for id in BLACKBIRDS {
        mount_releases(&server, id).await;
    }

    let found = candidates(client(&server).search(&band("Blackbird")).await);

    assert_eq!(find(&found, "6932687").name, "Blackbird");
    assert_eq!(find(&found, "3367109").name, "Blackbird");
    assert_eq!(find(&found, SIXTH_BLACKBIRD).name, "Blackbird");
    assert_eq!(find(&found, "2277154").name, "The Blackbirds");
    // Only a numeric suffix is one.
    assert_eq!(find(&found, "812390").name, "Blackbird (UK)");
    assert!(
        found
            .iter()
            .all(|c| !c.name.ends_with(')') || c.name.ends_with("(UK)"))
    );
}

#[tokio::test]
async fn only_the_first_five_exact_matches_are_enriched() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-blackbird.json")).await;
    for id in BLACKBIRDS {
        mount_releases(&server, id).await;
    }

    let found = candidates(client(&server).search(&band("Blackbird")).await);

    let counts: Vec<Option<u32>> = BLACKBIRDS
        .iter()
        .map(|id| find(&found, id).release_count)
        .collect();
    assert_eq!(counts, [Some(5), Some(2), Some(1), Some(0), Some(12)]);
    assert!(found.iter().all(|c| c.has_wiki.is_none()));

    // The sixth exact match, `Blackbird (21)`, isn't enriched; nor are near matches.
    assert_eq!(find(&found, SIXTH_BLACKBIRD).release_count, None);
    assert_eq!(find(&found, "1132418").release_count, None, "Black Bird");
    assert_eq!(find(&found, "2003611").release_count, None, "Blackbirds");
    // The `expect(1)` on each release-count mock is checked when the server drops.
}

#[tokio::test]
async fn requests_carry_the_token_and_the_descriptive_user_agent() {
    let server = MockServer::start().await;
    let authorization = format!("Discogs token={TOKEN}");
    Mock::given(method("GET"))
        .and(path("/database/search"))
        .and(query_param("q", "Motörhead"))
        .and(header("authorization", authorization.as_str()))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json("search-motorhead.json"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/artists/{MOTORHEAD}/releases")))
        .and(header("authorization", authorization.as_str()))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json(&format!("releases-{MOTORHEAD}.json")))
        .expect(1)
        .mount(&server)
        .await;
    assert!(user_agent(CONTACT).starts_with("UniqueBandName/"));

    let found = candidates(client(&server).search(&band("Motörhead")).await);
    assert_eq!(found[0].release_count, Some(4127));
}

#[tokio::test]
async fn without_a_token_nothing_is_sent() {
    let server = MockServer::start().await;
    Mock::given(path("/database/search"))
        .respond_with(json("search-motorhead.json"))
        .expect(0)
        .mount(&server)
        .await;
    for token in [None, Some(String::new()), Some("  ".into())] {
        let config = DiscogsConfig {
            token,
            ..config(&server)
        };
        let client = Discogs::new(config).unwrap();
        assert!(format!("{client:?}").contains("configured: false"));
        assert!(!client.is_configured());
        let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::NotConfigured);
        assert!(message.contains("DISCOGS_TOKEN"), "{message}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_token_is_not_in_debug_output() {
    let server = MockServer::start().await;
    let config = config(&server);
    assert!(!format!("{config:?}").contains(TOKEN));
    let client = Discogs::new(config).unwrap();
    assert!(!format!("{client:?}").contains(TOKEN));
    assert!(client.is_configured());
}

#[tokio::test]
async fn a_429_means_rate_limited() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(429).insert_header("x-discogs-ratelimit-remaining", "0"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("429"), "{message}");
}

#[tokio::test]
async fn a_failed_enrichment_makes_the_whole_search_unavailable() {
    // A half-enriched result would be cached for a week with wrong release counts.
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;
    Mock::given(path(format!("/artists/{MOTORHEAD}/releases")))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;
    let (reason, _) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        json("search-motorhead.json").set_delay(Duration::from_secs(5)),
    )
    .await;
    let config = DiscogsConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    };
    let client = Discogs::new(config).unwrap();
    let (reason, _) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Timeout);
}

#[tokio::test]
async fn malformed_json_is_an_error() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(200).set_body_raw(r#"{"results": [{"id": "#, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("can't read"), "{message}");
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
async fn a_rejected_token_is_an_error_that_does_not_show_it() {
    let server = MockServer::start().await;
    mount_search(&server, ResponseTemplate::new(401)).await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("401"), "{message}");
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
    let config = DiscogsConfig {
        base_url: format!("http://127.0.0.1:{port}"),
        min_interval: Duration::ZERO,
        ..DiscogsConfig::new(CONTACT, Some(TOKEN.into()))
    };
    let client = Discogs::new(config).unwrap();
    let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("request failed"), "{message}");
}

/// The MusicBrainz client links an artist to Discogs by the numeric artist ID; the Discogs
/// client's `source_id` must be the same string, or `summarize` can't tell they're one artist.
#[tokio::test]
async fn the_same_artist_from_musicbrainz_and_discogs_is_one_match() {
    let server = MockServer::start().await;
    let mb_json = |file: &str| {
        ResponseTemplate::new(200).set_body_raw(fixture("musicbrainz", file), "application/json")
    };
    let mbid = "57961a97-3796-4bf7-9f02-a985a8979ae9";
    Mock::given(path("/ws/2/artist"))
        .respond_with(mb_json("search-motorhead.json"))
        .mount(&server)
        .await;
    Mock::given(path("/ws/2/release-group"))
        .respond_with(mb_json(&format!("release-groups-{mbid}.json")))
        .mount(&server)
        .await;
    Mock::given(path(format!("/ws/2/artist/{mbid}")))
        .respond_with(mb_json(&format!("artist-{mbid}.json")))
        .mount(&server)
        .await;
    mount_search(&server, json("search-motorhead.json")).await;
    mount_releases(&server, MOTORHEAD).await;
    let musicbrainz = MusicBrainz::new(MusicBrainzConfig {
        base_url: format!("{}/ws/2", server.uri()),
        min_interval: Duration::ZERO,
        ..MusicBrainzConfig::new(CONTACT)
    })
    .unwrap();

    let name = band("Motörhead");
    let mb = musicbrainz.search(&name).await;
    let discogs = client(&server).search(&name).await;

    let mb_link = &candidates(mb.clone())[0].links[0];
    assert_eq!(mb_link.source, SourceId::Discogs);
    assert_eq!(mb_link.source_id, candidates(discogs.clone())[0].source_id);

    let summary = ubn_core::summarize(
        name.normalized(),
        &[(SourceId::MusicBrainz, mb), (SourceId::Discogs, discogs)],
    );
    let exact: Vec<_> = summary
        .matches
        .iter()
        .filter(|m| m.class == MatchClass::Exact)
        .collect();
    assert_eq!(exact.len(), 1, "{exact:#?}");
    assert_eq!(exact[0].sources, [SourceId::MusicBrainz, SourceId::Discogs]);
    assert_eq!(exact[0].release_count, Some(4127));
    assert_eq!(exact[0].has_wiki, Some(true));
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
    Mock::given(path("/database/search"))
        .respond_with(Recording {
            arrivals: arrivals.clone(),
        })
        .expect(2)
        .mount(&server)
        .await;
    let config = DiscogsConfig {
        min_interval: Duration::from_secs(1),
        ..config(&server)
    };
    let first = Discogs::new(config).unwrap();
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
