//! The Deezer client against fixture responses served by `wiremock` (ADR-8). The search
//! fixtures in `fixtures/deezer/` are recorded from the real API; the error bodies are
//! hand-written (see the README there and "Recording fixtures" in CONTRIBUTING.md).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sources::deezer::user_agent;
use sources::{Deezer, DeezerConfig, Source};
use ubn_core::{BandName, Candidate, MatchClass, SourceId, SourceOutcome, UnavailableReason};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";

fn fixture(file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/deezer/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json_with_status(status: u16, file: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(fixture(file), "application/json")
}

fn json(file: &str) -> ResponseTemplate {
    json_with_status(200, file)
}

fn band(name: &str) -> BandName {
    BandName::parse(name).unwrap()
}

/// A client for the mock server, without the 250 ms spacing so tests stay fast.
fn client(server: &MockServer) -> Deezer {
    Deezer::new(config(server)).unwrap()
}

fn config(server: &MockServer) -> DeezerConfig {
    DeezerConfig {
        base_url: server.uri(),
        timeout: Duration::from_secs(5),
        min_interval: Duration::ZERO,
        ..DeezerConfig::new(CONTACT, true)
    }
}

async fn mount_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/search/artist"))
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
        SourceOutcome::Unavailable { reason, message } => (reason, message),
        other => panic!("expected unavailable, got {other:?}"),
    }
}

#[tokio::test]
async fn it_is_the_deezer_source_and_needs_only_to_be_on() {
    let server = MockServer::start().await;
    let client = client(&server);
    assert_eq!(client.id(), SourceId::Deezer);
    assert!(client.is_configured());
}

#[tokio::test]
async fn off_it_is_not_configured_and_sends_nothing() {
    let server = MockServer::start().await;
    Mock::given(path("/search/artist"))
        .respond_with(json("search-motorhead.json"))
        .expect(0)
        .mount(&server)
        .await;
    let client = Deezer::new(DeezerConfig {
        enabled: false,
        ..config(&server)
    })
    .unwrap();
    assert!(!client.is_configured());
    let (reason, message) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::NotConfigured);
    assert!(message.contains("DEEZER_ENABLED"), "{message}");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn search_results_become_candidates_with_fans() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-motorhead.json")).await;

    let found = candidates(client(&server).search(&band("Motörhead")).await);

    assert_eq!(found.len(), 25, "every search result is a candidate");
    assert_eq!(
        found[0],
        Candidate {
            source: SourceId::Deezer,
            source_id: "2996".into(),
            name: "Motörhead".into(),
            url: "https://www.deezer.com/artist/2996".into(),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: Some(1_124_498),
            popularity: None,
            listeners: None,
            links: vec![],
        }
    );
    // Deezer matches loosely: related acts come back too, with their own fans.
    let metallica = find(&found, "Metallica");
    assert_eq!(metallica.source_id, "119");
    assert_eq!(metallica.followers, Some(8_199_028));
    assert!(
        found
            .iter()
            .all(|c| c.popularity.is_none() && c.listeners.is_none() && c.links.is_empty())
    );
}

#[tokio::test]
async fn several_artists_with_one_name_stay_apart() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-blackbird.json")).await;

    let name = band("Blackbird");
    let outcome = client(&server).search(&name).await;
    let found = candidates(outcome.clone());

    let blackbirds: Vec<(&str, Option<u64>)> = found
        .iter()
        .filter(|c| c.name.eq_ignore_ascii_case("blackbird"))
        .map(|c| (c.source_id.as_str(), c.followers))
        .collect();
    assert_eq!(
        blackbirds,
        [
            ("178745917", Some(29)),
            ("205351", Some(1181)),
            ("230375745", Some(8)),
            ("178744827", Some(53)),
            ("178745767", Some(10)),
            ("178745737", Some(5)),
        ]
    );
    assert_eq!(find(&found, "BLACK BIRD").source_id, "1197929");

    // Classification sees each Deezer artist as its own match.
    let summary = ubn_core::summarize(name.normalized(), &[(SourceId::Deezer, outcome)]);
    let exact = summary
        .matches
        .iter()
        .filter(|m| m.class == MatchClass::Exact)
        .count();
    assert_eq!(exact, 6, "{:#?}", summary.matches);
}

#[tokio::test]
async fn no_results_is_an_empty_answer() {
    let server = MockServer::start().await;
    mount_search(&server, json("search-qxzv-plorp.json")).await;
    let found = candidates(client(&server).search(&band("Qxzv Plorp")).await);
    assert!(found.is_empty());
}

#[tokio::test]
async fn requests_carry_the_name_the_limit_and_the_descriptive_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/artist"))
        .and(query_param("q", "Motörhead"))
        .and(query_param("limit", "25"))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json("search-motorhead.json"))
        .expect(1)
        .mount(&server)
        .await;
    assert!(user_agent(CONTACT).starts_with("UniqueBandName/"));

    let found = candidates(client(&server).search(&band("Motörhead")).await);
    assert_eq!(found[0].followers, Some(1_124_498));
}

#[tokio::test]
async fn a_quota_error_means_rate_limited_even_with_http_200() {
    for status in [200, 429] {
        let server = MockServer::start().await;
        mount_search(&server, json_with_status(status, "error-4.json")).await;
        let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::RateLimited, "HTTP {status}");
        assert!(message.contains("error 4"), "{message}");
        assert!(message.contains("Quota limit exceeded"), "{message}");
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
async fn other_error_bodies_are_errors_with_deezer_s_message() {
    for (file, code, detail) in [
        (
            "error-500.json",
            "error 500",
            "ParameterException: empty parameter",
        ),
        ("error-700.json", "error 700", "The service is busy"),
    ] {
        let server = MockServer::start().await;
        mount_search(&server, json(file)).await;
        let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::Error, "{file}");
        assert!(message.contains(code), "{message}");
        assert!(message.contains(detail), "{message}");
        assert!(message.contains("HTTP 200"), "{message}");
    }
}

#[tokio::test]
async fn an_error_body_without_a_code_is_an_error() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(200).set_body_raw(r#"{"error": {}}"#, "application/json"),
    )
    .await;
    let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Error);
    assert!(message.contains("no code"), "{message}");
}

#[tokio::test]
async fn http_errors_are_errors() {
    for status in [403, 500, 503] {
        let server = MockServer::start().await;
        mount_search(
            &server,
            ResponseTemplate::new(status).set_body_string("<html>"),
        )
        .await;
        let (reason, message) = unavailable(client(&server).search(&band("Motörhead")).await);
        assert_eq!(reason, UnavailableReason::Error, "HTTP {status}");
        assert!(message.contains(&status.to_string()), "{message}");
    }
}

#[tokio::test]
async fn malformed_json_is_an_error() {
    let server = MockServer::start().await;
    mount_search(
        &server,
        ResponseTemplate::new(200).set_body_raw(r#"{"data": ["#, "application/json"),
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
    let config = DeezerConfig {
        timeout: Duration::from_millis(200),
        ..config(&server)
    };
    let client = Deezer::new(config).unwrap();
    let (reason, _) = unavailable(client.search(&band("Motörhead")).await);
    assert_eq!(reason, UnavailableReason::Timeout);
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
    let config = DeezerConfig {
        base_url: format!("http://127.0.0.1:{port}"),
        min_interval: Duration::ZERO,
        ..DeezerConfig::new(CONTACT, true)
    };
    let client = Deezer::new(config).unwrap();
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
        json("search-qxzv-plorp.json")
    }
}

/// The throttle itself is tested with paused time in `src/throttle.rs`; this shows the client
/// uses it, and that clones share it, with real requests and the production interval.
#[tokio::test]
async fn concurrent_searches_from_clones_are_spaced_by_the_interval() {
    let server = MockServer::start().await;
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    Mock::given(path("/search/artist"))
        .respond_with(Recording {
            arrivals: arrivals.clone(),
        })
        .expect(3)
        .mount(&server)
        .await;
    let config = DeezerConfig {
        min_interval: sources::deezer::DEFAULT_MIN_INTERVAL,
        ..config(&server)
    };
    let first = Deezer::new(config).unwrap();
    let second = first.clone();
    let third = first.clone();

    let (one, two, three) = (band("Not Here"), band("Nor This"), band("Nor That"));
    let (a, b, c) = tokio::join!(
        first.search(&one),
        second.search(&two),
        third.search(&three)
    );
    candidates(a);
    candidates(b);
    candidates(c);

    let mut arrivals = arrivals.lock().unwrap().clone();
    arrivals.sort();
    assert_eq!(arrivals.len(), 3);
    for pair in arrivals.windows(2) {
        let gap = pair[1] - pair[0];
        // The throttle spaces the sends by 250 ms; allow for network jitter on the way in.
        assert!(gap >= Duration::from_millis(200), "requests {gap:?} apart");
    }
}
