//! The Spotify client against fixture responses served by `wiremock` (ADR-8). The fixtures in
//! `fixtures/spotify/` are hand-written to the documented API shapes until someone with
//! credentials re-records them (see the README there and "Recording fixtures" in
//! CONTRIBUTING.md). One mock server stands in for both the accounts service and the API.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use sources::{Source, Spotify, SpotifyConfig};
use ubn_core::{BandName, Candidate, SourceId, SourceOutcome, UnavailableReason};
use wiremock::matchers::{body_string, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const CLIENT_ID: &str = "test-client-id";
const CLIENT_SECRET: &str = "test-client-s3cret-do-not-leak";
/// `base64("test-client-id:test-client-s3cret-do-not-leak")`.
const BASIC: &str = "Basic dGVzdC1jbGllbnQtaWQ6dGVzdC1jbGllbnQtczNjcmV0LWRvLW5vdC1sZWFr";
/// The access token in `fixtures/spotify/token.json`.
const TOKEN: &str = "fixture-access-token-not-a-secret";
const MOTORHEAD: &str = "8JOvyaS4lV6lDmRA0kI8Ek";

fn fixture(file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/spotify/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json_file(file: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(fixture(file), "application/json")
}

fn token_response(token: &str, expires_in: u64) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "access_token": token,
        "token_type": "Bearer",
        "expires_in": expires_in,
    }))
}

fn band(name: &str) -> BandName {
    BandName::parse(name).unwrap()
}

/// A client for the mock server, without request spacing so tests stay fast.
fn client(server: &MockServer) -> Spotify {
    Spotify::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> SpotifyConfig {
    SpotifyConfig {
        accounts_url: server.uri(),
        api_url: format!("{}/v1", server.uri()),
        timeout: Duration::from_secs(5),
        min_interval: Duration::ZERO,
        ..SpotifyConfig::new(Some(CLIENT_ID.into()), Some(CLIENT_SECRET.into()))
    }
}

/// The token endpoint, answering with the fixture token, expected `times` times.
async fn mount_token(server: &MockServer, times: u64) {
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(json_file("token.json"))
        .expect(times)
        .mount(server)
        .await;
}

async fn mount_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v1/search"))
        .and(query_param("type", "artist"))
        .and(query_param("limit", "10"))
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

fn find<'a>(candidates: &'a [Candidate], id: &str) -> &'a Candidate {
    candidates
        .iter()
        .find(|c| c.source_id == id)
        .unwrap_or_else(|| panic!("no candidate {id}"))
}

fn unavailable(outcome: SourceOutcome) -> (UnavailableReason, String) {
    match outcome {
        SourceOutcome::Unavailable { reason, message } => {
            for secret in [CLIENT_SECRET, TOKEN, BASIC] {
                assert!(!message.contains(secret), "secret in message: {message}");
            }
            (reason, message)
        }
        other => panic!("expected unavailable, got {other:?}"),
    }
}

async fn search_requests(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/v1/search")
        .count()
}

#[tokio::test]
async fn it_is_the_spotify_source() {
    let server = MockServer::start().await;
    let client = client(&server);
    assert_eq!(client.id(), SourceId::Spotify);
    assert!(client.is_configured());
}

#[tokio::test]
async fn search_results_become_candidates_with_followers_and_popularity() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(&server, json_file("search-motorhead.json")).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 4, "every search result is a candidate");
    assert_eq!(
        found[0],
        Candidate {
            source: SourceId::Spotify,
            source_id: MOTORHEAD.into(),
            name: "Motörhead".into(),
            url: format!("https://open.spotify.com/artist/{MOTORHEAD}"),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: Some(3_104_522),
            popularity: Some(68),
            listeners: None,
            links: vec![],
        }
    );
    // Not an exact match, but the search gave its numbers too.
    let other = find(&found, "1KWvK0vskzcR5WBfWSQ9SQ");
    assert_eq!(other.name, "Motörheadache");
    assert_eq!((other.followers, other.popularity), (Some(88), Some(1)));
}

#[tokio::test]
async fn null_results_are_skipped_and_names_kept_as_they_are() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(&server, json_file("search-blackbird.json")).await;

    let found = candidates(client(&server).search(&band("Blackbird")).await);

    let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Blackbird",
            "Blackbird",
            "Black Bird",
            "Blackbirds",
            "The Blackbirds"
        ]
    );
    let zero = find(&found, "uVc3wLKO0E2DZhn60PvJAu");
    assert_eq!((zero.followers, zero.popularity), (Some(0), Some(0)));
    assert!(found.iter().all(|c| c.release_count.is_none()));
}

#[tokio::test]
async fn artists_without_followers_or_popularity_are_still_candidates() {
    // Development-mode apps get artists without these fields since February 2026.
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({
            "artists": {
                "items": [
                    { "id": "devmode1", "name": "Motörhead", "type": "artist",
                      "external_urls": { "spotify": "https://open.spotify.com/artist/devmode1" } },
                    { "id": "devmode2", "name": "Motorhead", "followers": { "href": null, "total": null } }
                ],
                "limit": 10, "offset": 0, "total": 2
            }
        })),
    )
    .await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|c| c.followers.is_none()));
    assert!(found.iter().all(|c| c.popularity.is_none()));
    // Without `external_urls` the public page is built from the ID.
    assert_eq!(found[1].url, "https://open.spotify.com/artist/devmode2");
}

#[tokio::test]
async fn the_token_comes_from_the_client_credentials_flow_and_is_sent_as_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .and(header("authorization", BASIC))
        .and(header("content-type", "application/x-www-form-urlencoded"))
        .and(body_string("grant_type=client_credentials"))
        .respond_with(json_file("token.json"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/search"))
        .and(query_param("q", "Motörhead"))
        .and(query_param("type", "artist"))
        .and(query_param("limit", "10"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(json_file("search-motorhead.json"))
        .expect(1)
        .mount(&server)
        .await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);
    assert_eq!(found[0].source_id, MOTORHEAD);
}

#[tokio::test]
async fn the_token_is_reused_across_searches_and_clones() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(&server, json_file("search-motorhead.json")).await;
    let first = client(&server);
    let second = first.clone();

    // Concurrent first searches still fetch one token: the others wait for it.
    let (one, other) = (band("Motörhead"), band("Lemmy"));
    let (a, b) = tokio::join!(first.search(&one), second.search(&other));
    candidates(a);
    candidates(b);
    candidates(first.search(&band("Blackbird")).await);
    assert_eq!(search_requests(&server).await, 3);
    // The token mock's `expect(1)` is checked when the server drops.
}

#[tokio::test]
async fn a_token_about_to_expire_is_renewed() {
    let server = MockServer::start().await;
    // Valid for 30 s, inside the 60 s refresh margin: never reused.
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(token_response(TOKEN, 30))
        .expect(2)
        .mount(&server)
        .await;
    mount_search(&server, json_file("search-motorhead.json")).await;
    let client = client(&server);

    candidates(client.search(&band("Motörhead")).await);
    candidates(client.search(&band("Motörhead")).await);
}

#[tokio::test]
async fn a_refused_token_is_renewed_once() {
    let server = MockServer::start().await;
    // The first token comes back refused; the second works.
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(token_response("revoked-token", 3600))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(token_response(TOKEN, 3600))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/search"))
        .and(header("authorization", "Bearer revoked-token"))
        .respond_with(ResponseTemplate::new(401).set_body_json(
            json!({ "error": { "status": 401, "message": "The access token expired" } }),
        ))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/search"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(json_file("search-motorhead.json"))
        .expect(2)
        .mount(&server)
        .await;
    let client = client(&server);

    let found = candidates(client.search(&band("Motörhead")).await);
    assert_eq!(found[0].followers, Some(3_104_522));
    // The renewed token is kept for the next search.
    candidates(client.search(&band("Motörhead")).await);
}

#[tokio::test]
async fn a_token_refused_twice_is_an_error() {
    let server = MockServer::start().await;
    mount_token(&server, 2).await;
    Mock::given(path("/v1/search"))
        .respond_with(ResponseTemplate::new(401))
        .expect(2)
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("401"), "{message}");
}

#[tokio::test]
async fn rejected_credentials_are_an_error_that_does_not_show_them() {
    let server = MockServer::start().await;
    Mock::given(path("/api/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            json!({ "error": "invalid_client", "error_description": "Invalid client secret" }),
        ))
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("client credentials"), "{message}");
    assert_eq!(search_requests(&server).await, 0);
}

#[tokio::test]
async fn an_unreadable_token_response_is_an_error() {
    let server = MockServer::start().await;
    Mock::given(path("/api/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "access_token": TOKEN })))
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("token response"), "{message}");
}

#[tokio::test]
async fn without_credentials_nothing_is_sent() {
    let server = MockServer::start().await;
    let cases: [(Option<&str>, Option<&str>, &str); 5] = [
        (None, None, "SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET"),
        (
            Some(""),
            Some("  "),
            "SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET",
        ),
        (Some(CLIENT_ID), None, "SPOTIFY_CLIENT_SECRET"),
        (Some(CLIENT_ID), Some(" "), "SPOTIFY_CLIENT_SECRET"),
        (None, Some(CLIENT_SECRET), "SPOTIFY_CLIENT_ID"),
    ];
    for (id, secret, named) in cases {
        let config = SpotifyConfig {
            client_id: id.map(Into::into),
            client_secret: secret.map(Into::into),
            ..config(&server)
        };
        let client = Spotify::new(config).unwrap();
        assert!(format!("{client:?}").contains("configured: false"));
        assert!(!client.is_configured());
        let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::NotConfigured);
        assert!(message.contains(named), "{message}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn secrets_are_not_in_debug_output() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(&server, json_file("search-motorhead.json")).await;
    let config = config(&server);
    assert!(!format!("{config:?}").contains(CLIENT_SECRET));
    let client = Spotify::new(config).unwrap();
    candidates(client.search(&band("Motörhead")).await);
    let debug = format!("{client:?}");
    assert!(!debug.contains(CLIENT_SECRET), "{debug}");
    assert!(!debug.contains(TOKEN), "{debug}");
}

/// Answers 429 with `Retry-After: 1` the first time, then the fixture; notes arrival times.
struct LimitedOnce {
    arrivals: Arc<Mutex<Vec<Instant>>>,
}

impl Respond for LimitedOnce {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        let mut arrivals = self.arrivals.lock().unwrap();
        arrivals.push(Instant::now());
        if arrivals.len() == 1 {
            ResponseTemplate::new(429).insert_header("retry-after", "1")
        } else {
            json_file("search-motorhead.json")
        }
    }
}

#[tokio::test]
async fn a_429_with_a_short_retry_after_is_retried_after_that_wait() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    Mock::given(path("/v1/search"))
        .respond_with(LimitedOnce {
            arrivals: arrivals.clone(),
        })
        .expect(2)
        .mount(&server)
        .await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);
    assert_eq!(found[0].source_id, MOTORHEAD);

    let arrivals = arrivals.lock().unwrap();
    let gap = arrivals[1] - arrivals[0];
    assert!(gap >= Duration::from_millis(950), "retried {gap:?} later");
}

#[tokio::test]
async fn a_429_with_a_long_retry_after_is_rate_limited_and_holds_back_other_searches() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(
        &server,
        ResponseTemplate::new(429).insert_header("retry-after", "60"),
    )
    .await;
    let first = client(&server);
    let second = first.clone();

    let start = Instant::now();
    let (reason, message) = unavailable(first.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("429"), "{message}");
    assert!(message.contains("60 s"), "{message}");

    // Within the minute, a search from a clone sends nothing and is rate limited too.
    let (reason, _) = unavailable(second.search(&band("Blackbird")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert_eq!(search_requests(&server).await, 1);
    assert!(start.elapsed() < Duration::from_secs(3), "it didn't wait");
}

#[tokio::test]
async fn a_second_429_is_not_retried() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    Mock::given(path("/v1/search"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .expect(2)
        .mount(&server)
        .await;
    let (reason, _) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
}

#[tokio::test]
async fn a_429_without_retry_after_is_rate_limited() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    Mock::given(path("/v1/search"))
        .respond_with(ResponseTemplate::new(429))
        .expect(1)
        .mount(&server)
        .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert!(message.contains("429"), "{message}");
}

#[tokio::test]
async fn a_429_from_the_token_service_is_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(path("/api/token"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "30"))
        .mount(&server)
        .await;
    let (reason, _) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::RateLimited);
    assert_eq!(search_requests(&server).await, 0);
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(
        &server,
        json_file("search-motorhead.json").set_delay(Duration::from_secs(5)),
    )
    .await;
    let config = SpotifyConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    };
    let (reason, _) = unavailable(
        Spotify::new(config)
            .unwrap()
            .search(&band("Motörhead"))
            .await,
    );
    assert_eq!(reason, UnavailableReason::Timeout);
}

#[tokio::test]
async fn malformed_json_is_an_error() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(
        &server,
        ResponseTemplate::new(200)
            .set_body_raw(r#"{"artists": {"items": [{"id": "#, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("can't read"), "{message}");
}

#[tokio::test]
async fn other_http_errors_are_errors() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    mount_search(&server, ResponseTemplate::new(403)).await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("403"), "{message}");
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
    let config = SpotifyConfig {
        accounts_url: format!("http://127.0.0.1:{port}"),
        api_url: format!("http://127.0.0.1:{port}/v1"),
        min_interval: Duration::ZERO,
        ..SpotifyConfig::new(Some(CLIENT_ID.into()), Some(CLIENT_SECRET.into()))
    };
    let client = Spotify::new(config).unwrap();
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
        json_file("search-motorhead.json")
    }
}

/// Clones share one throttle: concurrent searches are spaced by the interval.
#[tokio::test]
async fn concurrent_searches_from_clones_are_spaced_by_the_interval() {
    let server = MockServer::start().await;
    mount_token(&server, 1).await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    Mock::given(path("/v1/search"))
        .respond_with(Recording {
            arrivals: arrivals.clone(),
        })
        .expect(2)
        .mount(&server)
        .await;
    let config = SpotifyConfig {
        min_interval: Duration::from_millis(500),
        ..config(&server)
    };
    let first = Spotify::new(config).unwrap();
    let second = first.clone();

    let (one, other) = (band("Motörhead"), band("Lemmy"));
    let (a, b) = tokio::join!(first.search(&one), second.search(&other));
    candidates(a);
    candidates(b);

    let arrivals = arrivals.lock().unwrap();
    let gap = arrivals[1] - arrivals[0];
    assert!(gap >= Duration::from_millis(450), "requests {gap:?} apart");
}
