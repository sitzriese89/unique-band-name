//! Records Last.fm fixtures for the `sources` tests from the real API. Run by hand only; tests
//! never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! LASTFM_API_KEY=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_lastfm
//! LASTFM_API_KEY=… CONTACT_URL=… cargo run -p sources --example record_lastfm -- "Some Name"
//! ```
//!
//! For each name (default: the names the tests use) it saves the artist search, as the client
//! sends it, pretty-printed into `crates/sources/tests/fixtures/lastfm/search-<key>.json`.
//!
//! It sends the client's User-Agent and makes one request every 2 s. The API key goes in the
//! query string, as Last.fm requires, so the script never prints a URL or a request error with
//! one; any occurrence of the key in a response is replaced before saving. An answer with a
//! Last.fm error body (`{"error": …}`) is reported and not saved.

use std::error::Error;
use std::path::PathBuf;

use serde_json::Value;
use sources::Throttle;
use sources::lastfm::{DEFAULT_BASE_URL, LastFmConfig, SEARCH_LIMIT, user_agent};
use ubn_core::BandName;

const DEFAULT_NAMES: [&str; 2] = ["Motörhead", "Blackbird"];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let key = std::env::var("LASTFM_API_KEY")
        .ok()
        .map(|k| k.trim().to_owned())
        .filter(|k| !k.is_empty())
        .ok_or("set LASTFM_API_KEY to a Last.fm API key")?;
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where Last.fm can reach you")?;
    let config = LastFmConfig::new(contact_url, Some(key.clone()));
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&config.contact_url))
        .timeout(config.timeout)
        .build()?;
    let throttle = Throttle::new(config.min_interval * 2);
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lastfm");
    std::fs::create_dir_all(&out)?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };

    let scrub = |text: String| text.replace(&key, "<key>");
    let limit = SEARCH_LIMIT.to_string();
    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        eprintln!("artist.search {:?}", band.as_str());
        throttle.acquire().await;
        let response = http
            .get(format!("{DEFAULT_BASE_URL}/"))
            .query(&[
                ("method", "artist.search"),
                ("artist", band.as_str()),
                ("limit", &limit),
                ("api_key", &key),
                ("format", "json"),
            ])
            .send()
            .await
            .map_err(|e| scrub(e.without_url().to_string()))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| scrub(e.without_url().to_string()))?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| format!("HTTP {status}, not JSON: {e}"))?;
        if value.get("error").is_some() || !status.is_success() {
            return Err(scrub(format!("HTTP {status}: {value}")).into());
        }
        let key_name = band.normalized().key().replace(' ', "-");
        let path = out.join(format!("search-{key_name}.json"));
        std::fs::write(&path, scrub(serde_json::to_string_pretty(&value)?) + "\n")?;
        eprintln!("  saved {}", path.display());
    }
    Ok(())
}
