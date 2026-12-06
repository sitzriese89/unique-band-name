//! Records Discogs fixtures for the `sources` tests from the real API. Run by hand only; tests
//! never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! DISCOGS_TOKEN=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_discogs
//! DISCOGS_TOKEN=… CONTACT_URL=… cargo run -p sources --example record_discogs -- "Some Name"
//! ```
//!
//! For each name (default: the names the tests use) it saves, pretty-printed, into
//! `crates/sources/tests/fixtures/discogs/`:
//!
//! - `search-<key>.json`: the artist search, as the client sends it;
//! - `releases-<id>.json`: the release-count request for the first exact matches (the name
//!   without the ` (<n>)` suffix), as the client makes them.
//!
//! It sends the client's User-Agent and the token in the `Authorization` header (never in a
//! URL), makes one request every 2 s and retries a 429 after a pause. The token is never
//! printed, and any occurrence of it in a response is replaced before saving.

use std::error::Error;
use std::path::PathBuf;

use reqwest::header::{AUTHORIZATION, HeaderValue};
use serde_json::Value;
use sources::Throttle;
use sources::discogs::{
    DEFAULT_BASE_URL, DiscogsConfig, MAX_ENRICHED, SEARCH_LIMIT, strip_disambiguation, user_agent,
};
use ubn_core::{BandName, normalize};

const DEFAULT_NAMES: [&str; 2] = ["Motörhead", "Blackbird"];
/// Tries per request, with a pause after a 429 (Discogs' moving one-minute window is full).
const MAX_ATTEMPTS: u32 = 3;
const BACK_OFF: std::time::Duration = std::time::Duration::from_secs(30);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let token = std::env::var("DISCOGS_TOKEN")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .ok_or("set DISCOGS_TOKEN to a Discogs personal access token")?;
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where Discogs can reach you")?;
    let config = DiscogsConfig::new(contact_url, Some(token.trim().to_owned()));
    let mut auth = HeaderValue::from_str(&format!("Discogs token={}", token.trim()))
        .map_err(|_| "DISCOGS_TOKEN contains characters that can't be sent")?;
    auth.set_sensitive(true);
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&config.contact_url))
        .timeout(config.timeout)
        .build()?;
    let throttle = Throttle::new(config.min_interval * 2);
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/discogs");
    std::fs::create_dir_all(&out)?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };

    let fetch = async |path: String, query: Vec<(&str, String)>| -> Result<Value, Box<dyn Error>> {
        let url = format!("{DEFAULT_BASE_URL}/{path}");
        eprintln!("GET {url} {query:?}");
        for attempt in 1..=MAX_ATTEMPTS {
            throttle.acquire().await;
            let response = http
                .get(&url)
                .header(AUTHORIZATION, auth.clone())
                .query(&query)
                .send()
                .await?;
            if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS && attempt < MAX_ATTEMPTS
            {
                eprintln!("  429, backing off");
                tokio::time::sleep(BACK_OFF).await;
                continue;
            }
            return Ok(response.error_for_status()?.json().await?);
        }
        unreachable!("the last attempt returns")
    };
    let save = |file: String, value: &Value| -> Result<(), Box<dyn Error>> {
        let path = out.join(file);
        let text = serde_json::to_string_pretty(value)?.replace(token.trim(), "<token>");
        std::fs::write(&path, text + "\n")?;
        eprintln!("  saved {}", path.display());
        Ok(())
    };

    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        let key = band.normalized().key().to_owned();
        let search = fetch(
            "database/search".into(),
            vec![
                ("q", band.as_str().to_owned()),
                ("type", "artist".into()),
                ("per_page", SEARCH_LIMIT.to_string()),
            ],
        )
        .await?;
        save(format!("search-{}.json", key.replace(' ', "-")), &search)?;

        let exact: Vec<u64> = search["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| {
                r["title"]
                    .as_str()
                    .map(strip_disambiguation)
                    .and_then(normalize)
                    .is_some_and(|n| n.key() == key)
            })
            .filter_map(|r| r["id"].as_u64())
            .take(MAX_ENRICHED)
            .collect();
        for id in exact {
            let releases = fetch(
                format!("artists/{id}/releases"),
                vec![("per_page", "1".into())],
            )
            .await?;
            save(format!("releases-{id}.json"), &releases)?;
        }
    }
    Ok(())
}
