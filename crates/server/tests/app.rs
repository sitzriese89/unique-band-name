//! Integration tests for the router: the health endpoint, API 404s and the SPA fallback.

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use server::{AppState, Config, app, cache::Cache};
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

async fn router(static_dir: &Path) -> Router {
    let state = AppState::new(Cache::in_memory().await.unwrap(), vec![]);
    app(
        &Config {
            static_dir: static_dir.to_path_buf(),
            ..Config::default()
        },
        state,
    )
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
    let (status, content_type, body) = get(router(dir.path()).await, "/api/health").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn health_works_without_a_static_dir() {
    let (status, _, _) = get(router(Path::new("does-not-exist")).await, "/api/health").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_api_route_is_a_json_404_not_the_spa() {
    let dir = static_dir();
    let (status, content_type, body) = get(router(dir.path()).await, "/api/nope").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(content_type.as_deref(), Some("application/json"));
    assert!(!body.contains("SPA index"));
}

#[tokio::test]
async fn root_serves_the_index() {
    let dir = static_dir();
    let (status, _, body) = get(router(dir.path()).await, "/").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, INDEX_HTML);
}

#[tokio::test]
async fn deep_link_serves_the_spa_index() {
    let dir = static_dir();
    let (status, content_type, body) = get(router(dir.path()).await, "/check/Black%20Bird").await;

    assert_eq!(status, StatusCode::OK);
    assert!(content_type.unwrap().starts_with("text/html"));
    assert_eq!(body, INDEX_HTML);
}

#[tokio::test]
async fn static_assets_are_served() {
    let dir = static_dir();
    let (status, _, body) = get(router(dir.path()).await, "/_app/app.js").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "console.log(1);");
}

#[tokio::test]
async fn app_state_creates_the_database_at_database_path() {
    let dir = tempfile::tempdir().unwrap();
    let database_path = dir.path().join("data").join("cache.sqlite");
    let config = Config::from_vars(|key| {
        (key == "DATABASE_PATH").then(|| database_path.display().to_string())
    })
    .unwrap();

    let state = AppState::open(&config).await.unwrap();

    assert!(database_path.is_file());
    // The real sources, created once, in the order results list them.
    let ids: Vec<_> = state.sources.iter().map(|source| source.id()).collect();
    assert_eq!(ids, ubn_core::SourceId::ALL);
    // Without credentials, Discogs, Spotify and Last.fm send nothing, and Deezer is off without
    // DEEZER_ENABLED (ADR-20); MusicBrainz needs nothing.
    assert_eq!(configured(&state), [ubn_core::SourceId::MusicBrainz]);
    assert!(state.listenbrainz.is_some());
    let (status, _, _) = get(app(&config, state), "/api/health").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn deezer_runs_when_deezer_enabled_is_set() {
    let dir = tempfile::tempdir().unwrap();
    let database_path = dir.path().join("cache.sqlite");
    let config = Config::from_vars(|key| match key {
        "DATABASE_PATH" => Some(database_path.display().to_string()),
        "DEEZER_ENABLED" => Some("true".to_owned()),
        _ => None,
    })
    .unwrap();

    let state = AppState::open(&config).await.unwrap();

    assert_eq!(
        configured(&state),
        [ubn_core::SourceId::MusicBrainz, ubn_core::SourceId::Deezer]
    );
}

/// The sources of `state` that are configured, in order.
fn configured(state: &AppState) -> Vec<ubn_core::SourceId> {
    state
        .sources
        .iter()
        .filter(|source| source.is_configured())
        .map(|source| source.id())
        .collect()
}
