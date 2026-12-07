//! The ListenBrainz client against fixture responses served by `wiremock` (ADR-8). The
//! `popularity-*.json` fixtures are real answers for the artists in the recorded MusicBrainz
//! searches (see the README in `fixtures/listenbrainz/` and "Recording fixtures" in
//! CONTRIBUTING.md).

use std::time::{Duration, Instant};

use sources::listenbrainz::{ArtistPopularity, MAX_BATCH, set_listeners, user_agent};
use sources::{
    ListenBrainz, ListenBrainzConfig, ListenerCounts, MusicBrainz, MusicBrainzConfig, Source,
};
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";
const MOTORHEAD_MBID: &str = "57961a97-3796-4bf7-9f02-a985a8979ae9";
const POPULARITY: &str = "/1/popularity/artist";

fn fixture(source: &str, file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/{source}/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json_with_status(status: u16, file: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(fixture("listenbrainz", file), "application/json")
}

fn json(file: &str) -> ResponseTemplate {
    json_with_status(200, file)
}

/// The rate-limit headers ListenBrainz sends with every answer.
fn with_limit(response: ResponseTemplate, remaining: u32, reset_in: u32) -> ResponseTemplate {
    response
        .insert_header("X-RateLimit-Limit", "30")
        .insert_header("X-RateLimit-Remaining", remaining.to_string().as_str())
        .insert_header("X-RateLimit-Reset-In", reset_in.to_string().as_str())
}

/// A client for the mock server, without the 1 s spacing so tests stay fast.
fn client(server: &MockServer) -> ListenBrainz {
    ListenBrainz::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> ListenBrainzConfig {
    ListenBrainzConfig {
        base_url: server.uri(),
        min_interval: Duration::ZERO,
        ..ListenBrainzConfig::new(CONTACT)
    }
}

async fn mount(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(POPULARITY))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The MBIDs of the artists in a recorded MusicBrainz search, as the server would send them.
fn search_mbids(key: &str) -> Vec<String> {
    let search: serde_json::Value =
        serde_json::from_str(&fixture("musicbrainz", &format!("search-{key}.json"))).unwrap();
    search["artists"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_owned())
        .collect()
}

fn ids(mbids: &[String]) -> impl Iterator<Item = &str> {
    mbids.iter().map(String::as_str)
}

#[tokio::test]
async fn a_batch_answer_becomes_counts_per_mbid() {
    let server = MockServer::start().await;
    mount(
        &server,
        with_limit(json("popularity-blackbird.json"), 29, 10),
    )
    .await;
    let mbids = search_mbids("blackbird");

    let counts = client(&server).popularity(ids(&mbids)).await.unwrap();

    // 25 artists asked for; ListenBrainz has data on 20 of them.
    assert_eq!(mbids.len(), 25);
    assert_eq!(counts.len(), 20);
    assert_eq!(
        counts["46e32991-1e7b-4575-9206-8e6519c97c14"],
        ArtistPopularity {
            listeners: Some(57_814),
            listens: Some(1_704_084)
        }
    );
    assert_eq!(
        counts["dd98a978-4829-498d-a256-03e7c54beadd"],
        ArtistPopularity {
            listeners: Some(2),
            listens: Some(2)
        }
    );
}

#[tokio::test]
async fn artists_without_data_are_left_out() {
    let server = MockServer::start().await;
    mount(&server, json("popularity-motorhead.json")).await;
    let mbids = search_mbids("motorhead");

    let counts = client(&server).popularity(ids(&mbids)).await.unwrap();

    // Jim "Motorhead" Sherwood: both counts null in the answer.
    assert!(!counts.contains_key("02966404-7ae8-42d1-8bc8-d4bfdf261e91"));
    assert_eq!(counts.len(), 8);
    assert_eq!(counts[MOTORHEAD_MBID].listeners, Some(185_037));
}

#[tokio::test]
async fn the_listener_counts_trait_asks_the_same_as_popularity() {
    let server = MockServer::start().await;
    mount(&server, json("popularity-motorhead.json")).await;
    let mbids = search_mbids("motorhead");

    let counts = ListenerCounts::listener_counts(&client(&server), &mbids)
        .await
        .unwrap();

    assert_eq!(counts.len(), 8);
    assert_eq!(counts[MOTORHEAD_MBID].listeners, Some(185_037));
}

#[tokio::test]
async fn the_request_carries_valid_mbids_once_and_the_descriptive_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(POPULARITY))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .and(header("content-type", "application/json"))
        .and(body_json(serde_json::json!({
            "artist_mbids": [MOTORHEAD_MBID, "dd98a978-4829-498d-a256-03e7c54beadd"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .expect(1)
        .mount(&server)
        .await;

    let counts = client(&server)
        .popularity([
            "57961A97-3796-4BF7-9F02-A985A8979AE9",
            "not-an-mbid",
            MOTORHEAD_MBID,
            "dd98a978-4829-498d-a256-03e7c54beadd",
        ])
        .await
        .unwrap();
    assert!(counts.is_empty());
}

#[tokio::test]
async fn no_valid_mbid_sends_nothing() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .expect(0)
        .mount(&server)
        .await;

    let client = client(&server);
    assert!(client.popularity([]).await.unwrap().is_empty());
    assert!(client.popularity(["nope", ""]).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_long_list_is_sent_in_batches() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .expect(2)
        .mount(&server)
        .await;
    let mbids: Vec<String> = (0..MAX_BATCH + 1)
        .map(|i| format!("00000000-0000-0000-0000-{i:012}"))
        .collect();

    client(&server).popularity(ids(&mbids)).await.unwrap();
}

#[tokio::test]
async fn a_refused_batch_is_an_error_with_listenbrainz_s_message() {
    let server = MockServer::start().await;
    mount(&server, json_with_status(400, "error-400.json")).await;

    let error = client(&server)
        .popularity([MOTORHEAD_MBID])
        .await
        .unwrap_err();
    assert_eq!(error.reason, UnavailableReason::Error);
    assert_eq!(
        error.message,
        "ListenBrainz answered HTTP 400: artist_mbid not-an-mbid is not valid."
    );
}

#[tokio::test]
async fn other_http_errors_and_unreadable_answers_are_errors() {
    for (response, expected) in [
        (ResponseTemplate::new(500), "ListenBrainz answered HTTP 500"),
        (
            ResponseTemplate::new(200).set_body_string("<html>"),
            "can't read",
        ),
        (
            ResponseTemplate::new(200).set_body_string(r#"{"payload": []}"#),
            "can't read",
        ),
    ] {
        let server = MockServer::start().await;
        mount(&server, response).await;
        let error = client(&server)
            .popularity([MOTORHEAD_MBID])
            .await
            .unwrap_err();
        assert_eq!(error.reason, UnavailableReason::Error);
        assert!(error.message.contains(expected), "{}", error.message);
    }
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount(
        &server,
        json("popularity-motorhead.json").set_delay(Duration::from_secs(5)),
    )
    .await;
    let client = ListenBrainz::new(ListenBrainzConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    })
    .unwrap();

    let error = client.popularity([MOTORHEAD_MBID]).await.unwrap_err();
    assert_eq!(error.reason, UnavailableReason::Timeout);
}

#[tokio::test]
async fn a_long_429_is_rate_limited_and_holds_back_every_request() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(ResponseTemplate::new(429), 0, 60))
        .expect(1)
        .mount(&server)
        .await;
    let first = client(&server);
    let second = first.clone();

    let error = first.popularity([MOTORHEAD_MBID]).await.unwrap_err();
    assert_eq!(error.reason, UnavailableReason::RateLimited);
    // The window is used up for 60 s: a clone sends nothing meanwhile.
    let error = second.popularity([MOTORHEAD_MBID]).await.unwrap_err();
    assert_eq!(error.reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_429_without_headers_is_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(ResponseTemplate::new(429))
        .expect(1)
        .mount(&server)
        .await;

    let error = client(&server)
        .popularity([MOTORHEAD_MBID])
        .await
        .unwrap_err();
    assert_eq!(error.reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_short_429_is_waited_out_and_retried_once() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(ResponseTemplate::new(429), 0, 1))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(json("popularity-motorhead.json"), 29, 10))
        .expect(1)
        .mount(&server)
        .await;

    let start = Instant::now();
    let counts = client(&server).popularity([MOTORHEAD_MBID]).await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(950));
    assert_eq!(counts[MOTORHEAD_MBID].listeners, Some(185_037));
}

#[tokio::test]
async fn a_second_429_is_not_retried() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(ResponseTemplate::new(429), 0, 1))
        .expect(2)
        .mount(&server)
        .await;

    let error = client(&server)
        .popularity([MOTORHEAD_MBID])
        .await
        .unwrap_err();
    assert_eq!(error.reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_used_up_window_holds_back_the_next_request() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(json("popularity-motorhead.json"), 0, 60))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server);

    // The answer itself counts; it also says no request is left for 60 s.
    let counts = client.popularity([MOTORHEAD_MBID]).await.unwrap();
    assert_eq!(counts[MOTORHEAD_MBID].listeners, Some(185_037));
    let error = client.popularity([MOTORHEAD_MBID]).await.unwrap_err();
    assert_eq!(error.reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_short_used_up_window_is_waited_out() {
    let server = MockServer::start().await;
    Mock::given(path(POPULARITY))
        .respond_with(with_limit(json("popularity-motorhead.json"), 0, 1))
        .expect(2)
        .mount(&server)
        .await;
    let client = client(&server);

    client.popularity([MOTORHEAD_MBID]).await.unwrap();
    let start = Instant::now();
    client.popularity([MOTORHEAD_MBID]).await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(950));
}

/// A MusicBrainz search of Motörhead, from the recorded fixtures, with its one exact match
/// enriched.
async fn musicbrainz_motorhead(server: &MockServer) -> Vec<Candidate> {
    let mb_json = |file: &str| {
        ResponseTemplate::new(200).set_body_raw(fixture("musicbrainz", file), "application/json")
    };
    Mock::given(path("/ws/2/artist"))
        .respond_with(mb_json("search-motorhead.json"))
        .mount(server)
        .await;
    Mock::given(path("/ws/2/release-group"))
        .and(query_param("artist", MOTORHEAD_MBID))
        .respond_with(mb_json(&format!("release-groups-{MOTORHEAD_MBID}.json")))
        .mount(server)
        .await;
    Mock::given(path(format!("/ws/2/artist/{MOTORHEAD_MBID}")))
        .respond_with(mb_json(&format!("artist-{MOTORHEAD_MBID}.json")))
        .mount(server)
        .await;
    let musicbrainz = MusicBrainz::new(MusicBrainzConfig {
        base_url: format!("{}/ws/2", server.uri()),
        min_interval: Duration::ZERO,
        ..MusicBrainzConfig::new(CONTACT)
    })
    .unwrap();
    match musicbrainz
        .search(&BandName::parse("Motörhead").unwrap())
        .await
    {
        SourceOutcome::Available { candidates } => candidates,
        other => panic!("expected candidates, got {other:?}"),
    }
}

fn listeners_of(candidates: &[Candidate], name: &str) -> Option<u64> {
    candidates
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no candidate {name}"))
        .listeners
}

/// The intended wiring (ADR-16): the server searches MusicBrainz, then fills in listeners.
#[tokio::test]
async fn listeners_are_filled_into_musicbrainz_candidates() {
    let server = MockServer::start().await;
    let mut candidates = musicbrainz_motorhead(&server).await;
    assert!(candidates.iter().all(|c| c.listeners.is_none()));
    mount(&server, json("popularity-motorhead.json")).await;

    client(&server)
        .fill_listeners(&mut candidates)
        .await
        .unwrap();

    assert_eq!(listeners_of(&candidates, "Motörhead"), Some(185_037));
    assert_eq!(listeners_of(&candidates, "Rotorhead"), Some(50));
    // No data: stays unknown.
    assert_eq!(listeners_of(&candidates, "Motörheads"), None);
    // Enrichment is untouched.
    let motorhead = candidates.iter().find(|c| c.name == "Motörhead").unwrap();
    assert!(motorhead.release_count.is_some());
}

/// ListenBrainz failing never costs the MusicBrainz result: its candidates stay as they were.
#[tokio::test]
async fn a_failure_leaves_the_musicbrainz_candidates_as_they_were() {
    let server = MockServer::start().await;
    let mut candidates = musicbrainz_motorhead(&server).await;
    let before = candidates.clone();
    mount(&server, ResponseTemplate::new(503)).await;

    let error = client(&server)
        .fill_listeners(&mut candidates)
        .await
        .unwrap_err();

    assert_eq!(error.reason, UnavailableReason::Error);
    assert_eq!(candidates, before);
}

#[test]
fn only_musicbrainz_candidates_get_listeners() {
    let candidate = |source: SourceId, listeners: Option<u64>| Candidate {
        source,
        source_id: MOTORHEAD_MBID.to_owned(),
        name: "Motörhead".into(),
        url: "https://example.org".into(),
        kind: None,
        country: None,
        begin_year: None,
        end_year: None,
        release_count: None,
        has_wiki: None,
        followers: None,
        popularity: None,
        listeners,
        links: Vec::new(),
    };
    let mut candidates = vec![
        candidate(SourceId::MusicBrainz, None),
        candidate(SourceId::LastFm, Some(7)),
    ];
    let counts = [(
        MOTORHEAD_MBID.to_owned(),
        ArtistPopularity {
            listeners: Some(185_037),
            listens: Some(12_812_897),
        },
    )]
    .into_iter()
    .collect();

    set_listeners(&mut candidates, &counts);

    assert_eq!(candidates[0].listeners, Some(185_037));
    assert_eq!(candidates[1].listeners, Some(7));
}
