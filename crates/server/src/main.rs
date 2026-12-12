use std::net::{Ipv4Addr, SocketAddr};

use server::{AppState, Config, app};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A local `.env` (in the working directory or a parent) fills in the variables the
    // environment doesn't set; variables already set win. Production has none (SPEC §8.3).
    let dotenv = dotenvy::dotenv();
    tracing_subscriber::fmt().init();
    match dotenv {
        Ok(path) => tracing::info!("loaded settings from {}", path.display()),
        Err(error) if error.not_found() => {}
        Err(error) => return Err(format!("cannot read .env: {error}").into()),
    }

    let config = Config::from_env()?;
    if !config.static_dir.join("index.html").is_file() {
        tracing::warn!(
            "no index.html in {}: only the API is served. Run `pnpm --dir web build` or set STATIC_DIR.",
            config.static_dir.display()
        );
    }
    if config.contact_url.is_none() {
        tracing::warn!(
            "CONTACT_URL is not set: the User-Agent names {} instead. Set it to a URL where \
             MusicBrainz and Discogs can reach you.",
            config.contact_url()
        );
    }
    if config.discogs_token.is_none() {
        tracing::warn!("DISCOGS_TOKEN is not set: Discogs reports itself unavailable.");
    }
    // Optional sources: without them results are not partial, only without their numbers.
    if config.spotify_client_id.is_none() || config.spotify_client_secret.is_none() {
        tracing::info!(
            "SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET are not both set: Spotify is not used."
        );
    }
    if config.lastfm_api_key.is_none() {
        tracing::info!("LASTFM_API_KEY is not set: Last.fm is not used.");
    }

    if config.youtube_api_key.is_none() {
        tracing::info!(
            "YOUTUBE_API_KEY is not set: YouTube handles are listed but not checked (Instagram and TikTok never are)."
        );
    }

    let state = AppState::open(&config).await.map_err(|error| {
        format!(
            "cannot start (cache at {}): {error}",
            config.database_path.display()
        )
    })?;
    tracing::info!("cache at {}", config.database_path.display());
    tracing::info!(
        "domain availability checked over RDAP for: {}",
        config.domain_tlds.join(", ")
    );
    tracing::info!(
        "rate limit: {} uncached checks per client IP per minute; client IP from {}",
        config.rate_limit_per_minute,
        if config.trust_fly_client_ip {
            "Fly-Client-IP, else the peer address"
        } else {
            "the peer address (TRUST_FLY_CLIENT_IP is off)"
        }
    );

    // All interfaces, so the server is reachable inside a container.
    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        "listening on http://localhost:{} (version {})",
        config.port,
        env!("CARGO_PKG_VERSION")
    );

    // With the peer address, which the rate limit falls back to without `Fly-Client-IP`.
    let service = app(&config, state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
