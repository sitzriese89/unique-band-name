//! The Unique Band Name web server.
//!
//! Serves the JSON API under `/api` and the built frontend (`web/build`) for everything else,
//! falling back to `index.html` so client-side routes such as `/check/<slug>` load the SPA
//! (ADR-1). The server orchestrates; it holds no matching rules (ADR-2).
//!
//! [`app`] builds the whole router without binding a port, so tests can drive it directly.
//! What it shares with the handlers is an [`AppState`], which [`AppState::open`] builds from
//! the [`Config`].

pub mod cache;

use std::path::PathBuf;

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get};
use cache::{Cache, CacheError};
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

/// Server settings, read from the environment (SPEC §8.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// TCP port to listen on (`PORT`, default 8080).
    pub port: u16,
    /// Directory with the built frontend (`STATIC_DIR`, default `web/build`).
    pub static_dir: PathBuf,
    /// The SQLite cache file (`DATABASE_PATH`, default `./data/cache.sqlite`). The file and its
    /// directory are created if missing.
    pub database_path: PathBuf,
}

impl Config {
    pub const DEFAULT_PORT: u16 = 8080;
    pub const DEFAULT_STATIC_DIR: &str = "web/build";
    pub const DEFAULT_DATABASE_PATH: &str = "./data/cache.sqlite";

    /// Reads the config from the process environment.
    pub fn from_env() -> Result<Self, String> {
        Self::from_vars(|key| std::env::var(key).ok())
    }

    /// Reads the config through `var`, which returns a variable's value if it is set.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let port = match var("PORT") {
            Some(value) => value
                .trim()
                .parse()
                .map_err(|_| format!("PORT must be a port number, got {value:?}"))?,
            None => Self::DEFAULT_PORT,
        };
        // An empty path variable counts as unset.
        let path = |key: &str, default: &str| -> PathBuf {
            var(key)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default.to_owned())
                .into()
        };
        Ok(Self {
            port,
            static_dir: path("STATIC_DIR", Self::DEFAULT_STATIC_DIR),
            database_path: path("DATABASE_PATH", Self::DEFAULT_DATABASE_PATH),
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: Self::DEFAULT_PORT,
            static_dir: Self::DEFAULT_STATIC_DIR.into(),
            database_path: Self::DEFAULT_DATABASE_PATH.into(),
        }
    }
}

/// What the handlers share. Cheap to clone: every clone uses the same resources.
#[derive(Debug, Clone)]
pub struct AppState {
    /// The source results cache (SPEC §8.1).
    pub cache: Cache,
}

impl AppState {
    /// Opens what `config` names: the cache database at `database_path`, created and migrated
    /// if needed.
    pub async fn open(config: &Config) -> Result<Self, CacheError> {
        Ok(Self {
            cache: Cache::open(&config.database_path).await?,
        })
    }
}

/// Builds the application router: the API under `/api`, the static frontend everywhere else.
pub fn app(config: &Config, state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .fallback(api_not_found)
        .with_state(state);

    // Unknown paths outside `/api` get `index.html` with status 200, so the SPA's router can
    // handle deep links such as `/check/Black%20Bird`.
    let index = config.static_dir.join("index.html");
    let frontend = ServeDir::new(&config.static_dir).fallback(ServeFile::new(index));

    Router::new().nest("/api", api).fallback_service(frontend)
}

/// Body of `GET /api/health`.
#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// Body of every API error response.
#[derive(Debug, Serialize)]
struct ApiError {
    error: &'static str,
}

/// Unknown API routes are a JSON 404, never the SPA.
async fn api_not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, Json(ApiError { error: "not found" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn config_defaults_without_env() {
        assert_eq!(Config::from_vars(vars(&[])), Ok(Config::default()));
    }

    #[test]
    fn config_reads_port_static_dir_and_database_path() {
        let config = Config::from_vars(vars(&[
            ("PORT", "3000"),
            ("STATIC_DIR", "dist"),
            ("DATABASE_PATH", "/data/cache.sqlite"),
        ]))
        .unwrap();
        assert_eq!(config.port, 3000);
        assert_eq!(config.static_dir, PathBuf::from("dist"));
        assert_eq!(config.database_path, PathBuf::from("/data/cache.sqlite"));
    }

    #[test]
    fn an_empty_database_path_means_the_default() {
        let config = Config::from_vars(vars(&[("DATABASE_PATH", "")])).unwrap();
        assert_eq!(config.database_path, PathBuf::from("./data/cache.sqlite"));
    }

    #[test]
    fn config_rejects_a_bad_port() {
        assert!(Config::from_vars(vars(&[("PORT", "eighty")])).is_err());
    }
}
