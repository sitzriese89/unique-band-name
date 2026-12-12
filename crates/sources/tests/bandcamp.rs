//! The Bandcamp address check against recorded answers served by `wiremock` (ADR-8). The
//! shapes in `fixtures/bandcamp/probes.json` are recorded from the real site (see the README
//! there and "Recording fixtures" in CONTRIBUTING.md); the error cases are built here.

use std::time::{Duration, Instant};

use serde::Deserialize;
use sources::bandcamp::user_agent;
use sources::{AvailabilityCheck, Bandcamp, BandcampConfig};
use ubn_core::{AvailabilityStatus, AvailabilityTarget, Platform, UnknownReason, normalize};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";

#[derive(Deserialize)]
struct Recorded {
    kind: String,
    handle: String,
    status: u16,
    location: Option<String>,
}

fn recorded(kind: &str) -> Recorded {
    let path = format!(
        "{}/tests/fixtures/bandcamp/probes.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let all: Vec<Recorded> = serde_json::from_str(&text).unwrap();
    all.into_iter().find(|r| r.kind == kind).unwrap()
}

/// The recorded answer as a response.
fn replay(recorded: &Recorded) -> ResponseTemplate {
    let response = ResponseTemplate::new(recorded.status);
    match &recorded.location {
        Some(location) => response.insert_header("Location", location.as_str()),
        None => response,
    }
}

/// A client whose probe for `<handle>` is the path `/<handle>` of the mock server, without
/// the production spacing so tests stay fast.
fn config(server: &MockServer) -> BandcampConfig {
    let mut config = BandcampConfig::new(CONTACT, true);
    config.url_template = format!("{}/{{handle}}", server.uri());
    config.min_interval = Duration::ZERO;
    config
}

fn client(server: &MockServer) -> Bandcamp {
    Bandcamp::new(config(server)).unwrap()
}

fn target(handle: &str) -> AvailabilityTarget {
    AvailabilityTarget {
        platform: Platform::Bandcamp,
        handle: handle.to_owned(),
        url: format!("https://{handle}.bandcamp.com"),
    }
}

fn unknown(reason: UnknownReason) -> AvailabilityStatus {
    AvailabilityStatus::Unknown { reason }
}

async fn mount(server: &MockServer, handle: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/{handle}")))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_signup_redirect_is_free() {
    let server = MockServer::start().await;
    let free = recorded("free");
    mount(&server, &free.handle, replay(&free)).await;
    assert_eq!(
        client(&server).check(&target(&free.handle)).await,
        AvailabilityStatus::Free
    );
}

#[tokio::test]
async fn a_page_is_taken_whether_it_answers_directly_or_redirects_to_itself() {
    let server = MockServer::start().await;
    let (direct, redirected) = (recorded("taken"), recorded("taken-redirect"));
    mount(&server, &direct.handle, replay(&direct)).await;
    mount(&server, &redirected.handle, replay(&redirected)).await;
    let bandcamp = client(&server);
    for handle in [&direct.handle, &redirected.handle] {
        assert_eq!(
            bandcamp.check(&target(handle)).await,
            AvailabilityStatus::Taken,
            "{handle}"
        );
    }
}

#[tokio::test]
async fn an_address_held_back_is_unknown() {
    // Neither free nor a page: Bandcamp sends the visitor to its front page.
    let server = MockServer::start().await;
    let held = recorded("held-back");
    mount(&server, &held.handle, replay(&held)).await;
    assert_eq!(
        client(&server).check(&target(&held.handle)).await,
        unknown(UnknownReason::Error)
    );
}

#[tokio::test]
async fn the_redirect_is_not_followed() {
    // The sign-up page is a mock too: if the client followed, it would see its `200`.
    let server = MockServer::start().await;
    mount(
        &server,
        "blackbird",
        ResponseTemplate::new(303).insert_header(
            "Location",
            format!("{}/signup?new_domain=blackbird", server.uri()).as_str(),
        ),
    )
    .await;
    mount(&server, "signup", ResponseTemplate::new(200)).await;
    // A `Location` on this host is not Bandcamp's: whatever it is, it is not `free`.
    assert_eq!(
        client(&server).check(&target("blackbird")).await,
        unknown(UnknownReason::Error)
    );
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn a_redirect_without_a_usable_location_is_unknown() {
    let server = MockServer::start().await;
    mount(&server, "nolocation", ResponseTemplate::new(303)).await;
    mount(
        &server,
        "elsewhere",
        ResponseTemplate::new(301).insert_header("Location", "https://example.org/"),
    )
    .await;
    mount(
        &server,
        "otherhandle",
        ResponseTemplate::new(303).insert_header(
            "Location",
            "https://bandcamp.com/signup?new_domain=somebodyelse",
        ),
    )
    .await;
    let bandcamp = client(&server);
    for handle in ["nolocation", "elsewhere", "otherhandle"] {
        assert_eq!(
            bandcamp.check(&target(handle)).await,
            unknown(UnknownReason::Error),
            "{handle}"
        );
    }
}

#[tokio::test]
async fn a_rate_limited_answer_is_unknown() {
    let server = MockServer::start().await;
    mount(
        &server,
        "busy",
        ResponseTemplate::new(429).insert_header("Retry-After", "30"),
    )
    .await;
    assert_eq!(
        client(&server).check(&target("busy")).await,
        unknown(UnknownReason::RateLimited)
    );
}

#[tokio::test]
async fn blocks_and_server_errors_are_unknown() {
    let server = MockServer::start().await;
    for (handle, status) in [("e403", 403), ("e404", 404), ("e500", 500), ("e503", 503)] {
        mount(&server, handle, ResponseTemplate::new(status)).await;
    }
    let bandcamp = client(&server);
    for handle in ["e403", "e404", "e500", "e503"] {
        assert_eq!(
            bandcamp.check(&target(handle)).await,
            unknown(UnknownReason::Error),
            "{handle}"
        );
    }
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount(
        &server,
        "slow",
        ResponseTemplate::new(200).set_delay(Duration::from_secs(2)),
    )
    .await;
    let mut config = config(&server);
    config.timeout = Duration::from_millis(200);
    let start = Instant::now();
    assert_eq!(
        Bandcamp::new(config).unwrap().check(&target("slow")).await,
        unknown(UnknownReason::Timeout)
    );
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn an_unreachable_site_is_unknown() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut config = BandcampConfig::new(CONTACT, true);
    config.url_template = format!("http://127.0.0.1:{port}/{{handle}}");
    config.min_interval = Duration::ZERO;
    assert_eq!(
        Bandcamp::new(config).unwrap().check(&target("x")).await,
        unknown(UnknownReason::Error)
    );
}

#[tokio::test]
async fn it_sends_the_user_agent_to_the_front_page_of_the_address() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/blackbird"))
        .and(header("User-Agent", user_agent(CONTACT).as_str()))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    client(&server).check(&target("blackbird")).await;
}

#[tokio::test]
async fn a_target_that_is_not_a_bandcamp_handle_sends_nothing() {
    let server = MockServer::start().await;
    let bandcamp = client(&server);
    let other_platform = AvailabilityTarget::domain("blackbird", "com");
    for t in [
        other_platform,
        target("a/b"),
        target("black.bird"),
        target("Black"),
        target(""),
        target(&"a".repeat(64)),
    ] {
        assert_eq!(
            bandcamp.check(&t).await,
            unknown(UnknownReason::Error),
            "{t:?}"
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_target_is_the_handle_on_bandcamp() {
    let server = MockServer::start().await;
    let targets = client(&server).targets(&normalize("The Black Bird").unwrap());
    assert_eq!(targets, [target("blackbird")]);
}

#[tokio::test]
async fn a_name_without_a_handle_or_a_check_that_is_off_has_no_targets() {
    let server = MockServer::start().await;
    let bandcamp = client(&server);
    assert!(bandcamp.targets(&normalize("Мотор").unwrap()).is_empty());
    assert!(
        bandcamp
            .targets(&normalize(&"a".repeat(64)).unwrap())
            .is_empty()
    );
    let mut off = config(&server);
    off.enabled = false;
    let off = Bandcamp::new(off).unwrap();
    assert!(off.targets(&normalize("Blackbird").unwrap()).is_empty());
    assert_eq!(
        off.check(&target("blackbird")).await,
        unknown(UnknownReason::Error)
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn requests_are_spaced_by_the_interval_across_clones() {
    let server = MockServer::start().await;
    mount(&server, "one", ResponseTemplate::new(200)).await;
    mount(&server, "two", ResponseTemplate::new(200)).await;
    let mut config = config(&server);
    config.min_interval = Duration::from_millis(300);
    let bandcamp = Bandcamp::new(config).unwrap();
    let clone = bandcamp.clone();
    let start = Instant::now();
    let (first, second) = (target("one"), target("two"));
    tokio::join!(bandcamp.check(&first), clone.check(&second));
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
}
