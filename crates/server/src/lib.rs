//! The Unique Band Name web server.
//!
//! Serves the JSON API under `/api` and the built frontend (`web/build`) for everything else,
//! falling back to `index.html` so client-side routes such as `/check/<slug>` load the SPA
//! (ADR-1). The server orchestrates; it holds no matching rules (ADR-2).
//!
//! [`app`] builds the whole router without binding a port, so tests can drive it directly.
//! What it shares with the handlers is an [`AppState`], which [`AppState::open`] builds from
//! the [`Config`]. Tests build it with [`AppState::new`] from fake sources and an in-memory
//! cache, and can pin the generator's seeds with [`AppState::with_seeds`].

pub mod availability;
pub mod cache;
pub mod check;
pub mod compare;
pub mod generate;
pub mod rate_limit;

use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get};
use cache::{Cache, CacheError};
use check::InFlight;
use rate_limit::RateLimiter;
use serde::Serialize;
use sources::{
    AvailabilityCheck, Bandcamp, BandcampConfig, Deezer, DeezerConfig, Discogs, DiscogsConfig,
    LastFm, LastFmConfig, ListenBrainz, ListenBrainzConfig, ListenerCounts, MusicBrainz,
    MusicBrainzConfig, Rdap, RdapConfig, SocialConfig, SocialHandles, Source, Spotify,
    SpotifyConfig,
};
use tower_http::services::{ServeDir, ServeFile};

/// Server settings, read from the environment (SPEC §8.3).
///
/// Its `Debug` output hides the Discogs token, the Spotify credentials and the Last.fm key.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// TCP port to listen on (`PORT`, default 8080).
    pub port: u16,
    /// Directory with the built frontend (`STATIC_DIR`, default `web/build`).
    pub static_dir: PathBuf,
    /// The SQLite cache file (`DATABASE_PATH`, default `./data/cache.sqlite`). The file and its
    /// directory are created if missing.
    pub database_path: PathBuf,
    /// A URL where MusicBrainz and Discogs can reach the operator, for the User-Agent
    /// (`CONTACT_URL`). `None` if unset: [`Config::contact_url`] falls back to the repository.
    pub contact_url: Option<String>,
    /// The Discogs personal access token (`DISCOGS_TOKEN`), a secret. `None` if unset: Discogs
    /// then reports itself unavailable ("not configured").
    pub discogs_token: Option<String>,
    /// The Spotify app's client ID (`SPOTIFY_CLIENT_ID`). Spotify is configured only with both
    /// the ID and the secret; without them it reports itself `not_configured`, which doesn't
    /// lower a verdict's confidence (it is optional, ADR-18).
    pub spotify_client_id: Option<String>,
    /// The Spotify app's client secret (`SPOTIFY_CLIENT_SECRET`), a secret.
    pub spotify_client_secret: Option<String>,
    /// The Last.fm API key (`LASTFM_API_KEY`), a secret. `None` if unset: Last.fm reports
    /// itself `not_configured`, which doesn't lower a verdict's confidence (ADR-18).
    pub lastfm_api_key: Option<String>,
    /// The YouTube Data API key (`YOUTUBE_API_KEY`), a secret. `None` if unset: YouTube
    /// handles are listed but not checked (`not_checked`, SPEC §3.9, ADR-35).
    pub youtube_api_key: Option<String>,
    /// Whether Deezer is searched (`DEEZER_ENABLED`, `true` or `false`, default `false`).
    /// Deezer grants API access only to applications it approves (ADR-20); off, it reports
    /// itself `not_configured`, sends nothing and doesn't lower a verdict's confidence.
    pub deezer_enabled: bool,
    /// Whether `<handle>.bandcamp.com` is probed for the availability section
    /// (`BANDCAMP_ENABLED`, `true` or `false`, default `true`; SPEC §3.9, ADR-34). Off, Bandcamp
    /// has no entry and nothing is sent.
    pub bandcamp_enabled: bool,
    /// The TLDs whose domain `<handle>.<tld>` is checked over RDAP (`DOMAIN_TLDS`, comma
    /// separated, lower case without dots; default [`Config::DEFAULT_DOMAIN_TLDS`]). Each must
    /// have an RDAP server in `sources::rdap::RDAP_SERVERS`: another TLD stops the server at
    /// startup (SPEC §3.9, ADR-33).
    pub domain_tlds: Vec<String>,
    /// Uncached checks a client IP may make per minute (`RATE_LIMIT_PER_MINUTE`, default
    /// [`rate_limit::DEFAULT_PER_MINUTE`]; a positive integer). SPEC §8.2.
    pub rate_limit_per_minute: u32,
    /// Whether the client IP is read from the `Fly-Client-IP` header (`TRUST_FLY_CLIENT_IP`,
    /// `true` or `false`). Only Fly's proxy sets it reliably: anywhere else a client could send
    /// any address and dodge its limit. Defaults to `true` when `FLY_APP_NAME` is set (Fly sets
    /// it on every machine), else `false`: then the TCP peer address is used.
    pub trust_fly_client_ip: bool,
}

impl Config {
    pub const DEFAULT_PORT: u16 = 8080;
    pub const DEFAULT_STATIC_DIR: &str = "web/build";
    pub const DEFAULT_DATABASE_PATH: &str = "./data/cache.sqlite";
    /// The contact URL when `CONTACT_URL` is unset: the project's repository.
    pub const DEFAULT_CONTACT_URL: &str = env!("CARGO_PKG_REPOSITORY");
    /// The domain TLDs when `DOMAIN_TLDS` is unset.
    pub const DEFAULT_DOMAIN_TLDS: [&str; 3] = ["com", "band", "music"];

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
        // An empty (or blank) variable counts as unset.
        let text = |key: &str| -> Option<String> {
            var(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let path = |key: &str, default: &str| -> PathBuf {
            var(key)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default.to_owned())
                .into()
        };
        let rate_limit_per_minute = match text("RATE_LIMIT_PER_MINUTE") {
            Some(value) => value
                .parse()
                .ok()
                .filter(|&limit: &u32| limit > 0)
                .ok_or_else(|| {
                    format!("RATE_LIMIT_PER_MINUTE must be a positive integer, got {value:?}")
                })?,
            None => rate_limit::DEFAULT_PER_MINUTE,
        };
        // A switch: `true`/`1`/`yes` or `false`/`0`/`no`, any case; `None` if unset.
        let switch = |key: &str| -> Result<Option<bool>, String> {
            let Some(value) = text(key) else {
                return Ok(None);
            };
            match value.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => Ok(Some(true)),
                "false" | "0" | "no" => Ok(Some(false)),
                _ => Err(format!("{key} must be true or false, got {value:?}")),
            }
        };
        let trust_fly_client_ip =
            switch("TRUST_FLY_CLIENT_IP")?.unwrap_or_else(|| text("FLY_APP_NAME").is_some());
        let deezer_enabled = switch("DEEZER_ENABLED")?.unwrap_or(false);
        let bandcamp_enabled = switch("BANDCAMP_ENABLED")?.unwrap_or(true);
        let domain_tlds = match text("DOMAIN_TLDS") {
            Some(value) => parse_tlds(&value)?,
            None => Self::DEFAULT_DOMAIN_TLDS.map(str::to_owned).to_vec(),
        };
        Ok(Self {
            port,
            static_dir: path("STATIC_DIR", Self::DEFAULT_STATIC_DIR),
            database_path: path("DATABASE_PATH", Self::DEFAULT_DATABASE_PATH),
            contact_url: text("CONTACT_URL"),
            discogs_token: text("DISCOGS_TOKEN"),
            spotify_client_id: text("SPOTIFY_CLIENT_ID"),
            spotify_client_secret: text("SPOTIFY_CLIENT_SECRET"),
            lastfm_api_key: text("LASTFM_API_KEY"),
            youtube_api_key: text("YOUTUBE_API_KEY"),
            deezer_enabled,
            bandcamp_enabled,
            domain_tlds,
            rate_limit_per_minute,
            trust_fly_client_ip,
        })
    }

    /// The contact URL for the User-Agent: `CONTACT_URL`, or [`Config::DEFAULT_CONTACT_URL`].
    pub fn contact_url(&self) -> &str {
        self.contact_url
            .as_deref()
            .unwrap_or(Self::DEFAULT_CONTACT_URL)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: Self::DEFAULT_PORT,
            static_dir: Self::DEFAULT_STATIC_DIR.into(),
            database_path: Self::DEFAULT_DATABASE_PATH.into(),
            contact_url: None,
            discogs_token: None,
            spotify_client_id: None,
            spotify_client_secret: None,
            lastfm_api_key: None,
            youtube_api_key: None,
            deezer_enabled: false,
            bandcamp_enabled: true,
            domain_tlds: Self::DEFAULT_DOMAIN_TLDS.map(str::to_owned).to_vec(),
            rate_limit_per_minute: rate_limit::DEFAULT_PER_MINUTE,
            trust_fly_client_ip: false,
        }
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("port", &self.port)
            .field("static_dir", &self.static_dir)
            .field("database_path", &self.database_path)
            .field("contact_url", &self.contact_url)
            .field("discogs_token", &redacted(&self.discogs_token))
            .field("spotify_client_id", &redacted(&self.spotify_client_id))
            .field(
                "spotify_client_secret",
                &redacted(&self.spotify_client_secret),
            )
            .field("lastfm_api_key", &redacted(&self.lastfm_api_key))
            .field("youtube_api_key", &redacted(&self.youtube_api_key))
            .field("deezer_enabled", &self.deezer_enabled)
            .field("bandcamp_enabled", &self.bandcamp_enabled)
            .field("domain_tlds", &self.domain_tlds)
            .field("rate_limit_per_minute", &self.rate_limit_per_minute)
            .field("trust_fly_client_ip", &self.trust_fly_client_ip)
            .finish()
    }
}

/// `Some("<redacted>")` for a set secret, `None` for an unset one.
fn redacted(secret: &Option<String>) -> Option<&'static str> {
    secret.as_ref().map(|_| "<redacted>")
}

/// `DOMAIN_TLDS`: comma-separated TLDs, each trimmed, lower-cased and stripped of a leading dot,
/// duplicates dropped. Each must have an RDAP server (`sources::rdap::RDAP_SERVERS`).
fn parse_tlds(value: &str) -> Result<Vec<String>, String> {
    let mut tlds: Vec<String> = Vec::new();
    for entry in value.split(',') {
        let tld = entry.trim().trim_start_matches('.').to_ascii_lowercase();
        if tld.is_empty() {
            continue;
        }
        if sources::rdap::rdap_server(&tld).is_none() {
            return Err(format!("DOMAIN_TLDS: {}", sources::rdap::UnknownTld(tld)));
        }
        if !tlds.contains(&tld) {
            tlds.push(tld);
        }
    }
    if tlds.is_empty() {
        return Err(format!(
            "DOMAIN_TLDS must name at least one TLD, got {value:?}"
        ));
    }
    Ok(tlds)
}

/// The current time. Production uses [`SystemTime::now`]; tests move it to expire the cache.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// Where the generator's seeds come from (SPEC §6.5). Production draws each from the OS
/// ([`os_seed`]); tests pin them.
pub type Seeds = Arc<dyn Fn() -> u64 + Send + Sync>;

/// A random seed from the OS: std's [`RandomState`] is keyed with OS randomness, and hashing
/// nothing with a new one gives a fresh random `u64` without another dependency.
pub fn os_seed() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// What the handlers share. Cheap to clone: every clone uses the same resources.
#[derive(Clone)]
pub struct AppState {
    /// The source results cache (SPEC §8.1).
    pub cache: Cache,
    /// The sources a check asks, in the order the result lists them. Each is created once and
    /// shared, so its upstream throttle is global.
    pub sources: Vec<Arc<dyn Source>>,
    /// ListenBrainz, for the listener counts of the MusicBrainz candidates (SPEC §3.7). `None`:
    /// no counts are asked for.
    pub listenbrainz: Option<Arc<dyn ListenerCounts>>,
    /// The availability checks of a check (domains; Bandcamp and social handles later), in the
    /// order the result lists them. They run beside the sources and never reach the verdict
    /// (SPEC §3.9, ADR-33).
    pub availability: Vec<Arc<dyn AvailabilityCheck>>,
    /// How long one availability lookup may take before it is unknown
    /// ([`availability::DEFAULT_TIMEOUT`]).
    pub availability_timeout: Duration,
    /// The time source for cache freshness and `checked_at`.
    pub clock: Clock,
    /// Each client's uncached checks in the last minute (SPEC §8.2).
    pub rate_limiter: Arc<RateLimiter>,
    /// Whether the client IP comes from `Fly-Client-IP` ([`Config::trust_fly_client_ip`]).
    pub trust_fly_client_ip: bool,
    /// The seed of each generated name (`/api/generate`).
    pub seeds: Seeds,
    /// The searches running right now, so one name isn't searched twice at once.
    in_flight: Arc<InFlight>,
}

impl AppState {
    /// A state with the given cache and sources, the system clock, the default rate limit, and
    /// client IPs from the TCP peer only.
    pub fn new(cache: Cache, sources: Vec<Arc<dyn Source>>) -> Self {
        Self {
            cache,
            sources,
            listenbrainz: None,
            availability: Vec::new(),
            availability_timeout: availability::DEFAULT_TIMEOUT,
            clock: Arc::new(SystemTime::now),
            rate_limiter: Arc::default(),
            trust_fly_client_ip: false,
            seeds: Arc::new(os_seed),
            in_flight: Arc::default(),
        }
    }

    /// The same state, asking `listenbrainz` for the listener counts of MusicBrainz candidates.
    pub fn with_listenbrainz(self, listenbrainz: Arc<dyn ListenerCounts>) -> Self {
        Self {
            listenbrainz: Some(listenbrainz),
            ..self
        }
    }

    /// The same state, with `checks` as its availability checks.
    pub fn with_availability(self, checks: Vec<Arc<dyn AvailabilityCheck>>) -> Self {
        Self {
            availability: checks,
            ..self
        }
    }

    /// The same state, giving an availability lookup `timeout` before it is unknown.
    pub fn with_availability_timeout(self, timeout: Duration) -> Self {
        Self {
            availability_timeout: timeout,
            ..self
        }
    }

    /// The same state with another clock.
    pub fn with_clock(self, clock: Clock) -> Self {
        Self { clock, ..self }
    }

    /// The same state with a fresh limit of `per_minute` uncached checks per client.
    pub fn with_rate_limit(self, per_minute: u32) -> Self {
        Self {
            rate_limiter: Arc::new(RateLimiter::new(per_minute)),
            ..self
        }
    }

    /// The same state, reading the client IP from `Fly-Client-IP` if `trust` is set.
    pub fn with_trust_fly_client_ip(self, trust: bool) -> Self {
        Self {
            trust_fly_client_ip: trust,
            ..self
        }
    }

    /// The same state, drawing the generator's seeds from `seeds`.
    pub fn with_seeds(self, seeds: Seeds) -> Self {
        Self { seeds, ..self }
    }

    /// Opens what `config` names: the cache database at `database_path`, created and migrated
    /// if needed, and the real sources (MusicBrainz, Discogs, Spotify, Last.fm, Deezer, in
    /// the order of `SourceId::ALL`) with ListenBrainz for listener counts, and the domain
    /// check for `config.domain_tlds`. Sources without
    /// their credentials, and Deezer when it is off, are there too and report themselves
    /// `not_configured`.
    pub async fn open(config: &Config) -> Result<Self, OpenError> {
        let cache = Cache::open(&config.database_path)
            .await
            .map_err(OpenError::Cache)?;
        let contact_url = config.contact_url();

        let musicbrainz =
            MusicBrainz::new(MusicBrainzConfig::new(contact_url)).map_err(source_error)?;
        let discogs = Discogs::new(DiscogsConfig::new(
            contact_url,
            config.discogs_token.clone(),
        ))
        .map_err(source_error)?;
        let spotify = Spotify::new(SpotifyConfig::new(
            config.spotify_client_id.clone(),
            config.spotify_client_secret.clone(),
        ))
        .map_err(source_error)?;
        let lastfm = LastFm::new(LastFmConfig::new(
            contact_url,
            config.lastfm_api_key.clone(),
        ))
        .map_err(source_error)?;
        let deezer = Deezer::new(DeezerConfig::new(contact_url, config.deezer_enabled))
            .map_err(source_error)?;
        let listenbrainz =
            ListenBrainz::new(ListenBrainzConfig::new(contact_url)).map_err(source_error)?;
        let sources: Vec<Arc<dyn Source>> = vec![
            Arc::new(musicbrainz),
            Arc::new(discogs),
            Arc::new(spotify),
            Arc::new(lastfm),
            Arc::new(deezer),
        ];
        let domains = Rdap::new(
            RdapConfig::new(contact_url, &config.domain_tlds)
                .map_err(|error| OpenError::Source(error.to_string()))?,
        )
        .map_err(source_error)?;
        let bandcamp = Bandcamp::new(BandcampConfig::new(contact_url, config.bandcamp_enabled))
            .map_err(source_error)?;
        let social = SocialHandles::new(SocialConfig::new(
            contact_url,
            config.youtube_api_key.clone(),
        ))
        .map_err(source_error)?;
        Ok(Self::new(cache, sources)
            .with_listenbrainz(Arc::new(listenbrainz))
            .with_availability(vec![
                Arc::new(domains),
                Arc::new(bandcamp),
                Arc::new(social),
            ])
            .with_rate_limit(config.rate_limit_per_minute)
            .with_trust_fly_client_ip(config.trust_fly_client_ip))
    }

    /// The current time, from [`AppState::clock`].
    pub fn now(&self) -> SystemTime {
        (self.clock)()
    }

    /// A seed for a generated name, from [`AppState::seeds`].
    pub fn seed(&self) -> u64 {
        (self.seeds)()
    }
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sources: Vec<_> = self.sources.iter().map(|source| source.id()).collect();
        f.debug_struct("AppState")
            .field("cache", &self.cache)
            .field("sources", &sources)
            .field("listenbrainz", &self.listenbrainz.is_some())
            .field("availability_checks", &self.availability.len())
            .field("rate_limit_per_minute", &self.rate_limiter.per_minute())
            .field("trust_fly_client_ip", &self.trust_fly_client_ip)
            .finish_non_exhaustive()
    }
}

/// A source's HTTP client couldn't be set up.
fn source_error(error: impl fmt::Display) -> OpenError {
    OpenError::Source(error.to_string())
}

/// [`AppState::open`] failed.
#[derive(Debug)]
pub enum OpenError {
    /// The cache database couldn't be opened.
    Cache(CacheError),
    /// A source's HTTP client couldn't be set up.
    Source(String),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Cache(error) => write!(f, "cannot open the cache: {error}"),
            OpenError::Source(error) => write!(f, "cannot set up the source clients: {error}"),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OpenError::Cache(error) => Some(error),
            OpenError::Source(_) => None,
        }
    }
}

/// Builds the application router: the API under `/api`, the static frontend everywhere else.
pub fn app(config: &Config, state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/check", get(check::check))
        .route("/compare", get(compare::compare))
        .route("/generate", get(generate::generate))
        .route("/patterns", get(generate::list_patterns))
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

/// Body of every API error response: a machine-readable code and an English message.
#[derive(Debug, Serialize)]
struct ApiError {
    error: &'static str,
    message: String,
}

/// Unknown API routes are a JSON 404, never the SPA.
async fn api_not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ApiError {
            error: "not_found",
            message: "no such API endpoint".to_owned(),
        }),
    )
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
    fn config_reads_contact_url_and_discogs_token() {
        let config = Config::from_vars(vars(&[
            ("CONTACT_URL", "https://example.org/me"),
            ("DISCOGS_TOKEN", " secret-token "),
        ]))
        .unwrap();
        assert_eq!(config.contact_url(), "https://example.org/me");
        assert_eq!(config.discogs_token.as_deref(), Some("secret-token"));
    }

    #[test]
    fn contact_url_defaults_to_the_repository_and_blank_means_unset() {
        let config =
            Config::from_vars(vars(&[("CONTACT_URL", " "), ("DISCOGS_TOKEN", "")])).unwrap();
        assert_eq!(config.contact_url, None);
        assert_eq!(
            config.contact_url(),
            "https://github.com/sitzriese89/unique-band-name"
        );
        assert_eq!(config.discogs_token, None);
    }

    #[test]
    fn config_debug_hides_the_discogs_token() {
        let config = Config::from_vars(vars(&[("DISCOGS_TOKEN", "secret-token")])).unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-token"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn config_reads_the_spotify_and_lastfm_credentials() {
        let config = Config::from_vars(vars(&[
            ("SPOTIFY_CLIENT_ID", " spotify-id "),
            ("SPOTIFY_CLIENT_SECRET", "spotify-secret"),
            ("LASTFM_API_KEY", "lastfm-key"),
            ("YOUTUBE_API_KEY", " youtube-key "),
        ]))
        .unwrap();
        assert_eq!(config.spotify_client_id.as_deref(), Some("spotify-id"));
        assert_eq!(
            config.spotify_client_secret.as_deref(),
            Some("spotify-secret")
        );
        assert_eq!(config.lastfm_api_key.as_deref(), Some("lastfm-key"));
        assert_eq!(config.youtube_api_key.as_deref(), Some("youtube-key"));
        let debug = format!("{config:?}");
        for secret in ["spotify-id", "spotify-secret", "lastfm-key", "youtube-key"] {
            assert!(!debug.contains(secret), "{debug}");
        }

        let blank = Config::from_vars(vars(&[
            ("SPOTIFY_CLIENT_ID", ""),
            ("SPOTIFY_CLIENT_SECRET", " "),
            ("LASTFM_API_KEY", ""),
            ("YOUTUBE_API_KEY", ""),
        ]))
        .unwrap();
        assert_eq!(blank, Config::default());
    }

    #[test]
    fn config_reads_the_rate_limit() {
        assert_eq!(Config::default().rate_limit_per_minute, 20);
        let config = Config::from_vars(vars(&[("RATE_LIMIT_PER_MINUTE", " 5 ")])).unwrap();
        assert_eq!(config.rate_limit_per_minute, 5);
        let config = Config::from_vars(vars(&[("RATE_LIMIT_PER_MINUTE", "")])).unwrap();
        assert_eq!(config.rate_limit_per_minute, 20);
        for bad in ["0", "-1", "many"] {
            assert!(
                Config::from_vars(vars(&[("RATE_LIMIT_PER_MINUTE", bad)])).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn deezer_is_off_unless_enabled() {
        let enabled = |pairs: &[(&str, &str)]| {
            Config::from_vars(vars(pairs))
                .map(|config| config.deezer_enabled)
                .unwrap()
        };
        assert!(!Config::default().deezer_enabled);
        assert!(!enabled(&[]));
        assert!(!enabled(&[("DEEZER_ENABLED", "")]));
        for on in ["true", "1", "TRUE", " yes "] {
            assert!(enabled(&[("DEEZER_ENABLED", on)]), "{on}");
        }
        for off in ["false", "0", "No"] {
            assert!(!enabled(&[("DEEZER_ENABLED", off)]), "{off}");
        }
        let error = Config::from_vars(vars(&[("DEEZER_ENABLED", "maybe")])).unwrap_err();
        assert!(error.contains("DEEZER_ENABLED"), "{error}");
    }

    #[test]
    fn bandcamp_is_on_unless_disabled() {
        let enabled = |pairs: &[(&str, &str)]| {
            Config::from_vars(vars(pairs))
                .map(|config| config.bandcamp_enabled)
                .unwrap()
        };
        assert!(Config::default().bandcamp_enabled);
        assert!(enabled(&[]));
        assert!(enabled(&[("BANDCAMP_ENABLED", "")]));
        assert!(enabled(&[("BANDCAMP_ENABLED", "true")]));
        for off in ["false", "0", "No"] {
            assert!(!enabled(&[("BANDCAMP_ENABLED", off)]), "{off}");
        }
        let error = Config::from_vars(vars(&[("BANDCAMP_ENABLED", "maybe")])).unwrap_err();
        assert!(error.contains("BANDCAMP_ENABLED"), "{error}");
    }

    #[test]
    fn domain_tlds_default_to_com_band_and_music() {
        let tlds = |pairs: &[(&str, &str)]| Config::from_vars(vars(pairs)).unwrap().domain_tlds;
        assert_eq!(Config::default().domain_tlds, ["com", "band", "music"]);
        assert_eq!(tlds(&[]), ["com", "band", "music"]);
        assert_eq!(tlds(&[("DOMAIN_TLDS", "")]), ["com", "band", "music"]);
        assert_eq!(tlds(&[("DOMAIN_TLDS", "  ")]), ["com", "band", "music"]);
    }

    #[test]
    fn domain_tlds_are_read_cleaned_and_checked_against_the_rdap_table() {
        let tlds = |value: &str| Config::from_vars(vars(&[("DOMAIN_TLDS", value)]));
        assert_eq!(
            tlds(" .COM, rocks ,com,, studio").unwrap().domain_tlds,
            ["com", "rocks", "studio"]
        );
        let error = tlds("com,xyz").unwrap_err();
        assert!(
            error.contains("DOMAIN_TLDS") && error.contains(".xyz"),
            "{error}"
        );
        let error = tlds(" , ").unwrap_err();
        assert!(error.contains("DOMAIN_TLDS"), "{error}");
    }

    #[test]
    fn fly_client_ip_is_trusted_on_fly_or_when_told() {
        let trust = |pairs: &[(&str, &str)]| {
            Config::from_vars(vars(pairs))
                .map(|config| config.trust_fly_client_ip)
                .unwrap()
        };
        assert!(!trust(&[]));
        assert!(trust(&[("FLY_APP_NAME", "unique-band-name")]));
        assert!(!trust(&[("FLY_APP_NAME", "")]));
        assert!(!trust(&[
            ("FLY_APP_NAME", "unique-band-name"),
            ("TRUST_FLY_CLIENT_IP", "false")
        ]));
        assert!(trust(&[("TRUST_FLY_CLIENT_IP", "TRUE")]));
        assert!(trust(&[("TRUST_FLY_CLIENT_IP", "1")]));
        assert!(Config::from_vars(vars(&[("TRUST_FLY_CLIENT_IP", "maybe")])).is_err());
    }

    #[test]
    fn os_seeds_differ() {
        let seeds: std::collections::HashSet<u64> = (0..100).map(|_| os_seed()).collect();
        assert_eq!(seeds.len(), 100);
    }

    #[test]
    fn config_rejects_a_bad_port() {
        assert!(Config::from_vars(vars(&[("PORT", "eighty")])).is_err());
    }
}
