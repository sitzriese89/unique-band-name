//! Integration tests for the router: the health endpoint, API 404s and the SPA fallback.

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use server::{Config, app};
use tempfile::TempDir;
use tower::ServiceExt;

const INDEX_HTML: &str = "<!doctype html><title>SPA index</title>";

/// A static dir like `web/build`: an `index.html` and one asset.
fn static_dir() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), INDEX_HTML).unwrap();
    std::fs::create_dir(dir.path().join("_app")).unwrap();
    std::fs::write(dir.path().join("_app").join("app.js"), "console.log(1);").unwrap();
    dir
}

fn router(static_dir: &Path) -> Router {
    app(&Config {
        static_dir: static_dir.to_path_buf(),
        ..Config::default()
    })
}

async fn get(router: Router, uri: &str) -> (StatusCode, Option<String>, String) {
    let response = router
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        content_type,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn health_reports_ok_and_the_version() {
    let dir = static_dir();
    let (status, content_type, body) = get(router(dir.path()), "/api/health").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn health_works_without_a_static_dir() {
    let (status, _, _) = get(router(Path::new("does-not-exist")), "/api/health").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_api_route_is_a_json_404_not_the_spa() {
    let dir = static_dir();
    let (status, content_type, body) = get(router(dir.path()), "/api/nope").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    assert!(!body.contains("SPA index"));
}

#[tokio::test]
async fn root_serves_the_index() {
    let dir = static_dir();
    let (status, _, body) = get(router(dir.path()), "/").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, INDEX_HTML);
}

#[tokio::test]
async fn deep_link_serves_the_spa_index() {
    let dir = static_dir();
    let (status, content_type, body) = get(router(dir.path()), "/check/Black%20Bird").await;

    assert_eq!(status, StatusCode::OK);
    assert!(content_type.unwrap().starts_with("text/html"));
    assert_eq!(body, INDEX_HTML);
}

#[tokio::test]
async fn static_assets_are_served() {
    let dir = static_dir();
    let (status, _, body) = get(router(dir.path()), "/_app/app.js").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "console.log(1);");
}
