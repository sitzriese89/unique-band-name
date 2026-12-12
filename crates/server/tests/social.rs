//! Integration tests for the social handles in the `availability` section of `/api/check`
//! (SPEC §3.9, ADR-35): the real `SocialHandles` check against a mock YouTube API (ADR-8: no
//! real APIs), with a fake source.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::cache::Cache;
use server::{AppState, Config, app};
use sources::{SocialConfig, SocialHandles, Source};
use tower::ServiceExt;
use ubn_core::{BandName, SourceId, SourceOutcome};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct EmptySource;

#[async_trait]
impl Source for EmptySource {
    fn id(&self) -> SourceId {
        SourceId::MusicBrainz
    }

    async fn search(&self, _name: &BandName) -> SourceOutcome {
        SourceOutcome::Available { candidates: vec![] }
    }
}

async fn router(server: &MockServer, key: Option<&str>) -> Router {
    let mut config = SocialConfig::new("https://example.org", key.map(str::to_owned));
    config.base_url = format!("{}/youtube/v3/", server.uri());
    config.min_interval = Duration::ZERO;
    let social = SocialHandles::new(config).unwrap();
    let sources: Vec<Arc<dyn Source>> = vec![Arc::new(EmptySource)];
    let state = AppState::new(Cache::in_memory().await.unwrap(), sources)
        .with_availability(vec![Arc::new(social)])
        .with_clock(Arc::new(|| UNIX_EPOCH + Duration::from_secs(1_767_225_600))
            as Arc<dyn Fn() -> SystemTime + Send + Sync>);
    app(&Config::default(), state)
}

async fn check(router: &Router, name: &str) -> Value {
    let mut request = Request::get(format!("/api/check?name={name}"))
        .body(Body::empty())
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(
        "192.0.2.1:50000".parse::<SocketAddr>().unwrap(),
    ));
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

fn not_checked(platform: &str, url: &str) -> Value {
    json!({"platform": platform, "handle": "blackbird", "url": url,
           "status": "unknown", "reason": "not_checked"})
}

#[tokio::test]
async fn without_a_key_all_three_are_listed_as_not_checked_and_nothing_is_sent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    let router = router(&server, None).await;
    let body = check(&router, "The%20Blackbird").await;
    assert_eq!(
        body["availability"],
        json!([
            not_checked("instagram", "https://www.instagram.com/blackbird/"),
            not_checked("tiktok", "https://www.tiktok.com/@blackbird"),
            not_checked("youtube", "https://www.youtube.com/@blackbird"),
        ])
    );
}

#[tokio::test]
async fn with_a_key_youtube_is_asked_once_and_cached_while_the_others_stay_links() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/youtube/v3/channels"))
        .and(query_param("forHandle", "@blackbird"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{"kind": "youtube#channelListResponse", "pageInfo": {"totalResults": 0}}"#,
            "application/json",
        ))
        .expect(1)
        .mount(&server)
        .await;
    let router = router(&server, Some("test-key")).await;
    for _ in 0..2 {
        let body = check(&router, "Blackbird").await;
        let availability = body["availability"].as_array().unwrap();
        assert_eq!(availability.len(), 3);
        assert_eq!(availability[0]["reason"], "not_checked");
        assert_eq!(availability[1]["reason"], "not_checked");
        assert_eq!(
            availability[2],
            json!({"platform": "youtube", "handle": "blackbird",
                   "url": "https://www.youtube.com/@blackbird", "status": "free"})
        );
    }
}

#[tokio::test]
async fn a_spent_quota_is_unknown_and_asked_again_next_time() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403).set_body_raw(
            r#"{"error": {"code": 403, "errors": [{"reason": "quotaExceeded"}]}}"#,
            "application/json",
        ))
        .expect(2)
        .mount(&server)
        .await;
    let router = router(&server, Some("test-key")).await;
    for _ in 0..2 {
        let body = check(&router, "Blackbird").await;
        assert_eq!(body["availability"][2]["status"], "unknown");
        assert_eq!(body["availability"][2]["reason"], "rate_limited");
        // The verdict does not move.
        assert_eq!(body["verdict"]["level"], "green");
    }
}

#[tokio::test]
async fn a_short_name_has_no_youtube_entry() {
    let server = MockServer::start().await;
    let router = router(&server, None).await;
    let body = check(&router, "U2").await;
    let platforms: Vec<_> = body["availability"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["platform"].as_str().unwrap())
        .collect();
    assert_eq!(platforms, ["instagram", "tiktok"]);
}
