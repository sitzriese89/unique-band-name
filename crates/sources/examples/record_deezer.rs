//! Records Deezer fixtures for the `sources` tests from the real API. Run by hand only; tests
//! never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_deezer
//! CONTACT_URL=… cargo run -p sources --example record_deezer -- "Some Name"
//! ```
//!
//! For each name (default: the names the tests use) it saves the artist search, as the client
//! sends it, pretty-printed into `crates/sources/tests/fixtures/deezer/search-<key>.json`.
//! Deezer needs no key. The script sends the client's User-Agent and makes one request every
//! 2 s. An answer with a Deezer error body (`{"error": …}`) is reported and not saved.

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use sources::Throttle;
use sources::deezer::{DEFAULT_BASE_URL, DeezerConfig, SEARCH_LIMIT, user_agent};
use ubn_core::BandName;

const DEFAULT_NAMES: [&str; 3] = ["Motörhead", "Blackbird", "Qxzv Plorp"];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where Deezer can reach you")?;
    let config = DeezerConfig::new(contact_url, true);
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&config.contact_url))
        .timeout(config.timeout)
        .build()?;
    let throttle = Throttle::new(Duration::from_secs(2));
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/deezer");
    std::fs::create_dir_all(&out)?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };

    let limit = SEARCH_LIMIT.to_string();
    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        eprintln!("search/artist {:?}", band.as_str());
        throttle.acquire().await;
        let response = http
            .get(format!("{DEFAULT_BASE_URL}/search/artist"))
            .query(&[("q", band.as_str()), ("limit", &limit)])
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| format!("HTTP {status}, not JSON: {e}"))?;
        if value.get("error").is_some() || !status.is_success() {
            return Err(format!("HTTP {status}: {value}").into());
        }
        let key_name = band.normalized().key().replace(' ', "-");
        let path = out.join(format!("search-{key_name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&value)? + "\n")?;
        eprintln!("  saved {}", path.display());
    }
    Ok(())
}
