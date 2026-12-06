//! Records MusicBrainz fixtures for the `sources` tests from the real API. Run by hand only;
//! tests never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_musicbrainz
//! CONTACT_URL=… cargo run -p sources --example record_musicbrainz -- "Some Name" "Other"
//! ```
//!
//! For each name (default: the names the tests use) it saves, pretty-printed, into
//! `crates/sources/tests/fixtures/musicbrainz/`:
//!
//! - `search-<key>.json`: the artist search, with the query the client sends;
//! - `release-groups-<mbid>.json` and `artist-<mbid>.json`: the enrichment requests for the
//!   first exact matches, as the client makes them.
//!
//! It sends the client's User-Agent, makes one request every 2 s and retries a 503 after a
//! pause.

use std::error::Error;
use std::path::PathBuf;

use serde_json::Value;
use sources::Throttle;
use sources::musicbrainz::{
    DEFAULT_BASE_URL, MAX_ENRICHED, MusicBrainzConfig, SEARCH_LIMIT, search_query, user_agent,
};
use ubn_core::{BandName, normalize};

const DEFAULT_NAMES: [&str; 2] = ["Motörhead", "Blackbird"];
/// Tries per request, with a pause after a 503 (MusicBrainz is busy or limiting us).
const MAX_ATTEMPTS: u32 = 3;
const BACK_OFF: std::time::Duration = std::time::Duration::from_secs(5);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where MusicBrainz can reach you")?;
    let config = MusicBrainzConfig::new(contact_url);
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&config.contact_url))
        .timeout(config.timeout)
        .build()?;
    // Slower than the client: MusicBrainz sometimes answers 503 even at 1 request/s.
    let throttle = Throttle::new(config.min_interval * 2);
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/musicbrainz");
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
            let response = http.get(&url).query(&query).send().await?;
            if response.status() == reqwest::StatusCode::SERVICE_UNAVAILABLE
                && attempt < MAX_ATTEMPTS
            {
                eprintln!("  503, backing off");
                tokio::time::sleep(BACK_OFF).await;
                continue;
            }
            return Ok(response.error_for_status()?.json().await?);
        }
        unreachable!("the last attempt returns")
    };
    let save = |file: String, value: &Value| -> Result<(), Box<dyn Error>> {
        let path = out.join(file);
        std::fs::write(&path, serde_json::to_string_pretty(value)? + "\n")?;
        eprintln!("  saved {}", path.display());
        Ok(())
    };

    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        let key = band.normalized().key().to_owned();
        let search = fetch(
            "artist".into(),
            vec![
                ("query", search_query(&band)),
                ("limit", SEARCH_LIMIT.to_string()),
                ("fmt", "json".into()),
            ],
        )
        .await?;
        save(format!("search-{}.json", key.replace(' ', "-")), &search)?;

        let exact: Vec<String> = search["artists"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| {
                a["name"]
                    .as_str()
                    .and_then(normalize)
                    .is_some_and(|n| n.key() == key)
            })
            .filter_map(|a| a["id"].as_str().map(str::to_owned))
            .take(MAX_ENRICHED)
            .collect();
        for mbid in exact {
            let groups = fetch(
                "release-group".into(),
                vec![
                    ("artist", mbid.clone()),
                    ("limit", "1".into()),
                    ("fmt", "json".into()),
                ],
            )
            .await?;
            save(format!("release-groups-{mbid}.json"), &groups)?;
            let artist = fetch(
                format!("artist/{mbid}"),
                vec![("inc", "url-rels".into()), ("fmt", "json".into())],
            )
            .await?;
            save(format!("artist-{mbid}.json"), &artist)?;
        }
    }
    Ok(())
}
