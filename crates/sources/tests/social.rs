//! The social handle checks against responses served by `wiremock` (ADR-8). The YouTube
//! fixtures in `fixtures/youtube/` follow Google's documented shapes (see the README there).
//! Instagram and TikTok are never asked: a mock server that expects no request proves it.

use std::time::{Duration, Instant};

use sources::social::user_agent;
use sources::{AvailabilityCheck, SocialConfig, SocialHandles};
use ubn_core::{AvailabilityStatus, AvailabilityTarget, Platform, UnknownReason, normalize};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";
const KEY: &str = "test-key-0123";

fn fixture(file: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/youtube/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json(status: u16, file: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(fixture(file), "application/json; charset=UTF-8")
}

fn client_with(server: &MockServer, key: Option<&str>) -> SocialHandles {
    let mut config = SocialConfig::new(CONTACT, key.map(str::to_owned));
    config.base_url = format!("{}/youtube/v3/", server.uri());
    config.timeout = Duration::from_secs(5);
    config.min_interval = Duration::ZERO;
    SocialHandles::new(config).unwrap()
}

fn client(server: &MockServer) -> SocialHandles {
    client_with(server, Some(KEY))
}

fn target(platform: Platform, handle: &str) -> AvailabilityTarget {
    let name = normalize(handle).unwrap();
    let all = SocialHandles::new(SocialConfig::new(CONTACT, None))
        .unwrap()
        .targets(&name);
    all.into_iter().find(|t| t.platform == platform).unwrap()
}

fn youtube(handle: &str) -> AvailabilityTarget {
    target(Platform::YouTube, handle)
}

fn unknown(reason: UnknownReason) -> AvailabilityStatus {
    AvailabilityStatus::Unknown { reason }
}

async fn mount(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/youtube/v3/channels"))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_handle_with_a_channel_is_taken() {
    let server = MockServer::start().await;
    mount(&server, json(200, "channel-found.json")).await;
    assert_eq!(
        client(&server).check(&youtube("blackbird")).await,
        AvailabilityStatus::Taken
    );
}

#[tokio::test]
async fn a_handle_without_a_channel_is_free() {
    let server = MockServer::start().await;
    mount(&server, json(200, "channel-not-found.json")).await;
    assert_eq!(
        client(&server).check(&youtube("blackbird")).await,
        AvailabilityStatus::Free
    );
}

#[tokio::test]
async fn the_request_asks_for_the_handle_with_the_key_and_the_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/youtube/v3/channels"))
        .and(query_param("part", "id"))
        .and(query_param("forHandle", "@blackbird"))
        .and(query_param("key", KEY))
        .and(header("user-agent", user_agent(CONTACT).as_str()))
        .respond_with(json(200, "channel-found.json"))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        client(&server).check(&youtube("blackbird")).await,
        AvailabilityStatus::Taken
    );
}

#[tokio::test]
async fn quota_and_rate_limits_are_rate_limited() {
    for (status, file) in [
        (403, "quota-exceeded.json"),
        (403, "rate-limit-exceeded.json"),
    ] {
        let server = MockServer::start().await;
        mount(&server, json(status, file)).await;
        assert_eq!(
            client(&server).check(&youtube("blackbird")).await,
            unknown(UnknownReason::RateLimited),
            "{file}"
        );
    }
    let server = MockServer::start().await;
    mount(&server, ResponseTemplate::new(429)).await;
    assert_eq!(
        client(&server).check(&youtube("blackbird")).await,
        unknown(UnknownReason::RateLimited)
    );
}

#[tokio::test]
async fn other_failures_are_errors() {
    let cases = [
        ResponseTemplate::new(500).set_body_string("oops"),
        ResponseTemplate::new(503),
        json(400, "key-invalid.json"),
        // A 403 that is not about the quota: the key may not use the API.
        json(403, "forbidden.json"),
        // A 403 without a readable body is not a quota answer either.
        ResponseTemplate::new(403).set_body_string("<html>no</html>"),
        // A 200 that is not a channel list says nothing about the handle.
        ResponseTemplate::new(200).set_body_string("<html>sign in</html>"),
        ResponseTemplate::new(200).set_body_string("{}"),
        ResponseTemplate::new(200).set_body_string("{\"items\": [{}]}"),
    ];
    for response in cases {
        let server = MockServer::start().await;
        mount(&server, response).await;
        assert_eq!(
            client(&server).check(&youtube("blackbird")).await,
            unknown(UnknownReason::Error)
        );
    }
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;
    mount(
        &server,
        json(200, "channel-found.json").set_delay(Duration::from_millis(600)),
    )
    .await;
    let mut config = SocialConfig::new(CONTACT, Some(KEY.to_owned()));
    config.base_url = format!("{}/youtube/v3/", server.uri());
    config.timeout = Duration::from_millis(100);
    config.min_interval = Duration::ZERO;
    let social = SocialHandles::new(config).unwrap();
    assert_eq!(
        social.check(&youtube("blackbird")).await,
        unknown(UnknownReason::Timeout)
    );
}

#[tokio::test]
async fn a_dead_server_is_an_error() {
    // A port nothing listens on. (Not a dropped MockServer: wiremock reuses its servers, and
    // a request to a dropped one could reach another test's.)
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut config = SocialConfig::new(CONTACT, Some(KEY.to_owned()));
    config.base_url = format!("http://127.0.0.1:{port}/youtube/v3/");
    config.min_interval = Duration::ZERO;
    let social = SocialHandles::new(config).unwrap();
    assert_eq!(
        social.check(&youtube("blackbird")).await,
        unknown(UnknownReason::Error)
    );
}

#[tokio::test]
async fn youtube_without_a_key_is_not_checked_and_sends_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    for key in [None, Some(""), Some("   ")] {
        assert_eq!(
            client_with(&server, key).check(&youtube("blackbird")).await,
            unknown(UnknownReason::NotChecked)
        );
    }
    // `expect(0)` is verified when the server drops.
}

#[tokio::test]
async fn instagram_and_tiktok_are_never_asked() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    // Even with a key, and whatever the base URL: no request leaves for these platforms.
    let social = client(&server);
    for platform in [Platform::Instagram, Platform::TikTok] {
        assert_eq!(
            social.check(&target(platform, "blackbird")).await,
            unknown(UnknownReason::NotChecked),
            "{platform}"
        );
    }
}

#[tokio::test]
async fn youtube_calls_share_one_throttle() {
    let server = MockServer::start().await;
    mount(&server, json(200, "channel-not-found.json")).await;
    let mut config = SocialConfig::new(CONTACT, Some(KEY.to_owned()));
    config.base_url = format!("{}/youtube/v3/", server.uri());
    config.min_interval = Duration::from_millis(150);
    let social = SocialHandles::new(config).unwrap();
    let start = Instant::now();
    let clone = social.clone();
    let (alpha, bravo, charlie) = (youtube("alpha"), youtube("bravo"), youtube("charlie"));
    let (a, b, c) = tokio::join!(
        social.check(&alpha),
        clone.check(&bravo),
        social.check(&charlie),
    );
    assert_eq!([a, b, c], [AvailabilityStatus::Free; 3]);
    // Three calls, two gaps.
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
}
