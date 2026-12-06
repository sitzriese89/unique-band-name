use std::net::{Ipv4Addr, SocketAddr};

use server::{Config, app};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().init();

    let config = Config::from_env()?;
    if !config.static_dir.join("index.html").is_file() {
        tracing::warn!(
            "no index.html in {}: only the API is served. Run `pnpm --dir web build` or set STATIC_DIR.",
            config.static_dir.display()
        );
    }

    // All interfaces, so the server is reachable inside a container.
    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        "listening on http://localhost:{} (version {})",
        config.port,
        env!("CARGO_PKG_VERSION")
    );

    axum::serve(listener, app(&config))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
