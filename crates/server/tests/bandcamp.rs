//! The Bandcamp address check inside `/api/check`: the real client against a `wiremock`
//! server (ADR-8: no real APIs), through the server's cache. A probe that fails is an
//! `unknown` entry, never an error of the check (SPEC §3.9, ADR-34).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::Cache;
use server::{AppState, Config, app};
use sources::{Bandcamp, BandcampConfig};
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn check(server: &MockServer, name: &str) -> (Value, AppState) {
    let mut config = BandcampConfig::new("https://example.org/contact", true);
    config.url_template = format!("{}/{{handle}}", server.uri());
    config.min_interval = Duration::ZERO;
    let state = AppState::new(Cache::in_memory().await.unwrap(), Vec::new())
        .with_availability(vec![Arc::new(Bandcamp::new(config).unwrap())]);
    let body = get(&state, name).await;
    (body, state)
}

async fn get(state: &AppState, name: &str) -> Value {
    let mut request = Request::get(format!("/api/check?name={name}"))
        .body(Body::empty())
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(
        "192.0.2.1:50000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app(&Config::default(), state.clone())
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn a_free_address_is_listed_and_cached() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/blackbird"))
        .respond_with(ResponseTemplate::new(303).insert_header(
            "Location",
            "https://bandcamp.com/signup?new_domain=blackbird",
        ))
        .expect(1)
        .mount(&server)
        .await;
    let (body, state) = check(&server, "The%20Blackbird").await;
    let expected = json!([{"platform": "bandcamp", "handle": "blackbird",
        "url": "https://blackbird.bandcamp.com", "status": "free"}]);
    assert_eq!(body["availability"], expected);
    // The second check is answered from the cache: the mock expects exactly one request.
    assert_eq!(get(&state, "Blackbird").await["availability"], expected);
}

#[tokio::test]
async fn a_blocked_probe_is_unknown_and_not_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503).set_body_string("<html>captcha</html>"))
        .expect(2)
        .mount(&server)
        .await;
    let (body, state) = check(&server, "Blackbird").await;
    assert_eq!(
        body["availability"],
        json!([{"platform": "bandcamp", "handle": "blackbird",
            "url": "https://blackbird.bandcamp.com", "status": "unknown", "reason": "error"}])
    );
    // Unknown is not cached: the next check asks again.
    get(&state, "Blackbird").await;
}
