//! The RDAP client against fixture responses served by `wiremock` (ADR-8). The `domain`
//! fixtures in `fixtures/rdap/` are recorded from the real registries (see the README there
//! and "Recording fixtures" in CONTRIBUTING.md); the error cases are built here.

use std::time::{Duration, Instant};

use sources::rdap::{DEFAULT_TLDS, user_agent};
use sources::{AvailabilityCheck, Rdap, RdapConfig};
use ubn_core::{AvailabilityStatus, AvailabilityTarget, Platform, UnknownReason, normalize};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CONTACT: &str = "https://example.org/contact";

fn fixture(file: &str) -> String {
    let path = format!("{}/tests/fixtures/rdap/{file}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn rdap_json(status: u16, file: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(fixture(file), "application/rdap+json")
}

/// A client for `tlds` whose registries are the paths `/<tld>/` of the mock server, without
/// the production spacing so tests stay fast.
fn client_for(server: &MockServer, tlds: &[&str]) -> Rdap {
    let mut config = RdapConfig::new(CONTACT, tlds).unwrap();
    for rdap_server in &mut config.servers {
        rdap_server.base_url = format!("{}/{}/", server.uri(), rdap_server.tld);
    }
    config.timeout = Duration::from_secs(5);
    config.min_interval = Duration::ZERO;
    Rdap::new(config).unwrap()
}

fn client(server: &MockServer) -> Rdap {
    client_for(server, DEFAULT_TLDS)
}

fn domain(handle: &str, tld: &str) -> AvailabilityTarget {
    AvailabilityTarget::domain(handle, tld)
}

fn unknown(reason: UnknownReason) -> AvailabilityStatus {
    AvailabilityStatus::Unknown { reason }
}

async fn mount(server: &MockServer, url_path: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(url_path))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_registered_domain_is_taken() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/com/domain/google.com",
        rdap_json(200, "registered-com.json"),
    )
    .await;
    mount(
        &server,
        "/band/domain/band.band",
        rdap_json(200, "registered-band.json"),
    )
    .await;
    mount(
        &server,
        "/music/domain/www.music",
        rdap_json(200, "registered-music.json"),
    )
    .await;
    let rdap = client(&server);
    for (handle, tld) in [("google", "com"), ("band", "band"), ("www", "music")] {
        assert_eq!(
            rdap.check(&domain(handle, tld)).await,
            AvailabilityStatus::Taken,
            "{handle}.{tld}"
        );
    }
}

#[tokio::test]
async fn a_domain_nobody_registered_is_free() {
    let server = MockServer::start().await;
    // .com answers 404 with no body at all, the others with an RDAP error object.
    mount(
        &server,
        "/com/domain/qxzvplorpwhk.com",
        rdap_json(404, "free-com.json"),
    )
    .await;
    mount(
        &server,
        "/band/domain/qxzvplorpwhk.band",
        rdap_json(404, "free-band.json"),
    )
    .await;
    mount(
        &server,
        "/music/domain/qxzvplorpwhk.music",
        rdap_json(404, "free-music.json"),
    )
    .await;
    let rdap = client(&server);
    for tld in ["com", "band", "music"] {
        assert_eq!(
            rdap.check(&domain("qxzvplorpwhk", tld)).await,
            AvailabilityStatus::Free,
            ".{tld}"
        );
    }
}

#[tokio::test]
async fn a_free_answer_is_read_from_the_status_alone() {
    // Verisign's real 404 has no body and ends without a TLS close_notify; whatever a 404's
    // body is, it is not read.
    let server = MockServer::start().await;
    mount(
        &server,
        "/com/domain/nothing.com",
        ResponseTemplate::new(404),
    )
    .await;
    mount(
        &server,
        "/com/domain/garbage.com",
        ResponseTemplate::new(404).set_body_string("<html>not json</html>"),
    )
    .await;
    let rdap = client(&server);
    assert_eq!(
        rdap.check(&domain("nothing", "com")).await,
        AvailabilityStatus::Free
    );
    assert_eq!(
        rdap.check(&domain("garbage", "com")).await,
        AvailabilityStatus::Free
    );
}

#[tokio::test]
async fn a_rate_limited_answer_is_unknown() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/com/domain/busy.com",
        ResponseTemplate::new(429).insert_header("Retry-After", "30"),
    )
    .await;
    assert_eq!(
        client(&server).check(&domain("busy", "com")).await,
        unknown(UnknownReason::RateLimited)
    );
}

#[tokio::test]
async fn server_errors_and_other_statuses_are_unknown() {
    let server = MockServer::start().await;
    for (name, status) in [("e500", 500), ("e503", 503), ("e400", 400), ("e403", 403)] {
        mount(
            &server,
            &format!("/com/domain/{name}.com"),
            ResponseTemplate::new(status),
        )
        .await;
    }
    let rdap = client(&server);
    for name in ["e500", "e503", "e400", "e403"] {
        assert_eq!(
            rdap.check(&domain(name, "com")).await,
            unknown(UnknownReason::Error),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_200_that_is_not_a_domain_object_is_unknown() {
    let server = MockServer::start().await;
    // A captive portal's page, an empty body, JSON of another kind, a JSON array.
    let bodies = [
        ("html", "<html>log in</html>"),
        ("empty", ""),
        ("entity", r#"{"objectClassName": "entity"}"#),
        ("array", "[]"),
        ("noclass", r#"{"ldhName": "NOCLASS.COM"}"#),
    ];
    for (name, body) in bodies {
        mount(
            &server,
            &format!("/com/domain/{name}.com"),
            ResponseTemplate::new(200).set_body_string(body),
        )
        .await;
    }
    let rdap = client(&server);
    for (name, _) in bodies {
        assert_eq!(
            rdap.check(&domain(name, "com")).await,
            unknown(UnknownReason::Error),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_slow_registry_is_a_timeout() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/com/domain/slow.com",
        rdap_json(200, "registered-com.json").set_delay(Duration::from_secs(2)),
    )
    .await;
    let mut config = RdapConfig::new(CONTACT, &["com"]).unwrap();
    config.servers[0].base_url = format!("{}/com/", server.uri());
    config.timeout = Duration::from_millis(200);
    config.min_interval = Duration::ZERO;
    let rdap = Rdap::new(config).unwrap();
    let start = Instant::now();
    assert_eq!(
        rdap.check(&domain("slow", "com")).await,
        unknown(UnknownReason::Timeout)
    );
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn an_unreachable_registry_is_unknown() {
    // A port that was free a moment ago and has no listener now.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let uri = format!("http://127.0.0.1:{port}");
    let mut config = RdapConfig::new(CONTACT, &["com"]).unwrap();
    config.servers[0].base_url = format!("{uri}/com/");
    config.min_interval = Duration::ZERO;
    let rdap = Rdap::new(config).unwrap();
    assert_eq!(
        rdap.check(&domain("anything", "com")).await,
        unknown(UnknownReason::Error)
    );
}

#[tokio::test]
async fn it_looks_up_the_domain_at_its_own_registry() {
    // Each TLD goes to its own base URL: a mock for `.band` doesn't answer for `.com`.
    let server = MockServer::start().await;
    mount(
        &server,
        "/band/domain/blackbird.band",
        ResponseTemplate::new(200).set_body_string(r#"{"objectClassName": "domain"}"#),
    )
    .await;
    let rdap = client(&server);
    assert_eq!(
        rdap.check(&domain("blackbird", "band")).await,
        AvailabilityStatus::Taken
    );
    // `/com/domain/blackbird.com` isn't mounted: wiremock answers 404.
    assert_eq!(
        rdap.check(&domain("blackbird", "com")).await,
        AvailabilityStatus::Free
    );
}

#[tokio::test]
async fn a_target_of_another_platform_or_tld_is_unknown_and_sends_nothing() {
    let server = MockServer::start().await;
    let rdap = client(&server);
    for handle in ["blackbird.xyz", "blackbird", ""] {
        let target = AvailabilityTarget {
            platform: Platform::Domain,
            handle: handle.to_owned(),
            url: String::new(),
        };
        assert_eq!(
            rdap.check(&target).await,
            unknown(UnknownReason::Error),
            "{handle:?}"
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn it_sends_the_user_agent_and_asks_for_rdap_json() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/com/domain/blackbird.com"))
        .and(header("User-Agent", user_agent(CONTACT).as_str()))
        .and(header("Accept", "application/rdap+json"))
        .respond_with(ResponseTemplate::new(404))
        .expect(1)
        .mount(&server)
        .await;
    client(&server).check(&domain("blackbird", "com")).await;
}

#[tokio::test]
async fn the_targets_are_one_domain_per_tld_in_order() {
    let server = MockServer::start().await;
    let rdap = client(&server);
    let targets = rdap.targets(&normalize("The Black Bird").unwrap());
    let handles: Vec<_> = targets.iter().map(|t| t.handle.as_str()).collect();
    assert_eq!(
        handles,
        ["blackbird.com", "blackbird.band", "blackbird.music"]
    );
    assert!(targets.iter().all(|t| t.platform == Platform::Domain));
    assert_eq!(targets[0].url, "https://blackbird.com");
}

#[tokio::test]
async fn a_name_without_a_handle_has_no_targets() {
    let server = MockServer::start().await;
    let rdap = client(&server);
    assert!(rdap.targets(&normalize("Мотор").unwrap()).is_empty());
    assert!(
        rdap.targets(&normalize(&"a".repeat(64)).unwrap())
            .is_empty()
    );
}

#[tokio::test]
async fn requests_to_one_registry_are_spaced_by_the_interval() {
    let server = MockServer::start().await;
    mount(&server, "/com/domain/one.com", ResponseTemplate::new(404)).await;
    mount(&server, "/com/domain/two.com", ResponseTemplate::new(404)).await;
    let mut config = RdapConfig::new(CONTACT, &["com"]).unwrap();
    config.servers[0].base_url = format!("{}/com/", server.uri());
    config.min_interval = Duration::from_millis(300);
    let rdap = Rdap::new(config).unwrap();
    let start = Instant::now();
    let (first, second) = (domain("one", "com"), domain("two", "com"));
    tokio::join!(rdap.check(&first), rdap.check(&second));
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn tlds_of_one_registry_share_a_throttle_and_other_registries_do_not() {
    let server = MockServer::start().await;
    // `.band` and `.live` are served by the same registry host; `.com` by another.
    let mut config = RdapConfig::new(CONTACT, &["band", "live", "com"]).unwrap();
    config.servers[0].base_url = format!("{}/shared/", server.uri());
    config.servers[1].base_url = format!("{}/shared/", server.uri());
    config.servers[2].base_url = format!("{}/com/", server.uri());
    config.min_interval = Duration::from_millis(400);
    mount(&server, "/shared/domain/x.band", ResponseTemplate::new(404)).await;
    mount(&server, "/shared/domain/x.live", ResponseTemplate::new(404)).await;
    let rdap = Rdap::new(config).unwrap();

    let start = Instant::now();
    rdap.check(&domain("x", "com")).await;
    assert!(start.elapsed() < Duration::from_millis(300));

    let start = Instant::now();
    let (first, second) = (domain("x", "band"), domain("x", "live"));
    tokio::join!(rdap.check(&first), rdap.check(&second));
    assert!(
        start.elapsed() >= Duration::from_millis(400),
        "{:?}",
        start.elapsed()
    );
}
