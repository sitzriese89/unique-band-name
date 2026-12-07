//! Records ListenBrainz fixtures for the `sources` tests from the real API. Run by hand only;
//! tests never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_listenbrainz
//! CONTACT_URL=… cargo run -p sources --example record_listenbrainz -- "Some Name"
//! ```
//!
//! For each name (default: the names the tests use) it reads the recorded MusicBrainz search,
//! `fixtures/musicbrainz/search-<key>.json` (record that first), and asks ListenBrainz for the
//! popularity of every artist in it, in one batch, as the server does after a MusicBrainz
//! search (ADR-16). The answer is saved, pretty-printed, into
//! `crates/sources/tests/fixtures/listenbrainz/popularity-<key>.json`.
//!
//! It sends the client's User-Agent and makes one request every 2 s. No key is needed.

use std::error::Error;
use std::path::PathBuf;

use serde_json::Value;
use sources::Throttle;
use sources::listenbrainz::{DEFAULT_BASE_URL, ListenBrainzConfig, MAX_BATCH, user_agent};
use ubn_core::BandName;

const DEFAULT_NAMES: [&str; 2] = ["Motörhead", "Blackbird"];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where MetaBrainz can reach you")?;
    let config = ListenBrainzConfig::new(contact_url);
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&config.contact_url))
        .timeout(config.timeout)
        .build()?;
    let throttle = Throttle::new(config.min_interval * 2);
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let out = fixtures.join("listenbrainz");
    std::fs::create_dir_all(&out)?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };

    for name in names {
        let band = BandName::parse(&name).map_err(|e| format!("{name:?}: {e}"))?;
        let key_name = band.normalized().key().replace(' ', "-");
        let search_path = fixtures.join(format!("musicbrainz/search-{key_name}.json"));
        let search: Value =
            serde_json::from_str(&std::fs::read_to_string(&search_path).map_err(|e| {
                format!("{}: {e} (record MusicBrainz first)", search_path.display())
            })?)?;
        let mbids: Vec<&str> = search["artists"]
            .as_array()
            .map(|artists| artists.iter().filter_map(|a| a["id"].as_str()).collect())
            .unwrap_or_default();
        if mbids.is_empty() || mbids.len() > MAX_BATCH {
            return Err(format!("{}: {} artists", search_path.display(), mbids.len()).into());
        }
        eprintln!(
            "popularity of {} artists for {:?}",
            mbids.len(),
            band.as_str()
        );
        throttle.acquire().await;
        let response = http
            .post(format!("{DEFAULT_BASE_URL}/1/popularity/artist"))
            .json(&serde_json::json!({ "artist_mbids": mbids }))
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| format!("HTTP {status}, not JSON: {e}"))?;
        if !status.is_success() {
            return Err(format!("HTTP {status}: {value}").into());
        }
        let path = out.join(format!("popularity-{key_name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&value)? + "\n")?;
        eprintln!("  saved {}", path.display());
    }
    Ok(())
}
