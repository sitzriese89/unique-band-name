//! Records Spotify fixtures for the `sources` tests from the real API. Run by hand only; tests
//! never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo run -p sources --example record_spotify
//! SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo run -p sources --example record_spotify -- "Some Name"
//! ```
//!
//! It fetches one access token with the client-credentials flow, then for each name (default:
//! the names the tests use) saves the artist search, as the client sends it, pretty-printed to
//! `crates/sources/tests/fixtures/spotify/search-<key>.json`. One request every 2 s; a 429 is
//! retried after its `Retry-After`.
//!
//! The token response is never saved (`token.json` stays hand-written), and the token, client
//! ID and secret are never printed: any occurrence of them in a response is replaced before
//! saving.

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde_json::Value;
use sources::Throttle;
use sources::spotify::{DEFAULT_ACCOUNTS_URL, DEFAULT_API_URL, SEARCH_LIMIT};
use ubn_core::BandName;

const DEFAULT_NAMES: [&str; 2] = ["Motörhead", "Blackbird"];
/// Tries per request, with a pause after a 429.
const MAX_ATTEMPTS: u32 = 3;
/// The pause after a 429 without a readable `Retry-After`.
const BACK_OFF: Duration = Duration::from_secs(30);

fn required(name: &str) -> Result<String, String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("set {name} (from https://developer.spotify.com/dashboard)"))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client_id = required("SPOTIFY_CLIENT_ID")?;
    let client_secret = required("SPOTIFY_CLIENT_SECRET")?;
    let http = reqwest::Client::builder()
        .user_agent(format!("UniqueBandName/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10))
        .build()?;
    let throttle = Throttle::new(Duration::from_secs(2));
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotify");
    std::fs::create_dir_all(&out)?;

    eprintln!("POST {DEFAULT_ACCOUNTS_URL}/api/token");
    throttle.acquire().await;
    let token: Value = http
        .post(format!("{DEFAULT_ACCOUNTS_URL}/api/token"))
        .basic_auth(&client_id, Some(&client_secret))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let token = token["access_token"]
        .as_str()
        .ok_or("the token response has no access_token")?
        .to_owned();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };

    let url = format!("{DEFAULT_API_URL}/search");
    let limit = SEARCH_LIMIT.to_string();
    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        let query = [
            ("q", band.as_str()),
            ("type", "artist"),
            ("limit", limit.as_str()),
        ];
        eprintln!("GET {url} {query:?}");
        let mut found = None;
        for attempt in 1..=MAX_ATTEMPTS {
            throttle.acquire().await;
            let response = http
                .get(&url)
                .bearer_auth(&token)
                .query(&query)
                .send()
                .await?;
            if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS && attempt < MAX_ATTEMPTS
            {
                let wait = response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse().ok())
                    .map_or(BACK_OFF, Duration::from_secs);
                eprintln!("  429, waiting {wait:?}");
                tokio::time::sleep(wait).await;
                continue;
            }
            found = Some(response.error_for_status()?.json::<Value>().await?);
            break;
        }
        let found = found.ok_or("still rate limited")?;

        let key = band.normalized().key().replace(' ', "-");
        let path = out.join(format!("search-{key}.json"));
        let text = serde_json::to_string_pretty(&found)?
            .replace(&token, "<token>")
            .replace(&client_secret, "<client-secret>")
            .replace(&client_id, "<client-id>");
        std::fs::write(&path, text + "\n")?;
        eprintln!("  saved {}", path.display());
    }
    Ok(())
}
