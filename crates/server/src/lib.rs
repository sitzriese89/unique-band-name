//! The Unique Band Name web server.
//!
//! Serves the JSON API under `/api` and the built frontend (`web/build`) for everything else,
//! falling back to `index.html` so client-side routes such as `/check/<slug>` load the SPA
//! (ADR-1). The server orchestrates; it holds no matching rules (ADR-2).
//!
//! [`app`] builds the whole router without binding a port, so tests can drive it directly.

use std::path::PathBuf;

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get};
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

/// Server settings, read from the environment (SPEC §8.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// TCP port to listen on (`PORT`, default 8080).
    pub port: u16,
    /// Directory with the built frontend (`STATIC_DIR`, default `web/build`).
    pub static_dir: PathBuf,
}

impl Config {
    pub const DEFAULT_PORT: u16 = 8080;
    pub const DEFAULT_STATIC_DIR: &str = "web/build";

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
        let static_dir = var("STATIC_DIR")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| Self::DEFAULT_STATIC_DIR.to_owned())
            .into();
        Ok(Self { port, static_dir })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: Self::DEFAULT_PORT,
            static_dir: Self::DEFAULT_STATIC_DIR.into(),
        }
    }
}

/// Builds the application router: the API under `/api`, the static frontend everywhere else.
pub fn app(config: &Config) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .fallback(api_not_found);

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
    fn config_reads_port_and_static_dir() {
        let config = Config::from_vars(vars(&[("PORT", "3000"), ("STATIC_DIR", "dist")])).unwrap();
        assert_eq!(config.port, 3000);
        assert_eq!(config.static_dir, PathBuf::from("dist"));
    }

    #[test]
    fn config_rejects_a_bad_port() {
        assert!(Config::from_vars(vars(&[("PORT", "eighty")])).is_err());
    }
}
