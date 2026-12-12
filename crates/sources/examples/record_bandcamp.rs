//! Records the Bandcamp address probe's answers for the `sources` tests from the real site.
//! Run by hand only; tests never call real APIs (ADR-8). See "Recording fixtures" in
//! CONTRIBUTING.md.
//!
//! ```text
//! CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_bandcamp
//! ```
//!
//! For each handle in `PROBES` it sends the client's request (`GET https://<handle>.bandcamp.com/`,
//! no redirect followed, the client's User-Agent), one every 2 s, and saves the status and the
//! `Location` header (no body: the probe never reads one) into
//! `crates/sources/tests/fixtures/bandcamp/probes.json`. An answer that is not what the handle
//! is listed for is reported and nothing is saved: an address may have changed hands.

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use sources::Throttle;
use sources::bandcamp::{DEFAULT_URL_TEMPLATE, user_agent};

/// `(kind, handle, expected status)`: a free address, a taken one that answers `200`, a taken
/// one that redirects to a page of its own, and one Bandcamp holds back.
const PROBES: [(&str, &str, u16); 4] = [
    ("free", "qxzvplorpwhk", 303),
    ("taken", "porcupinetree", 200),
    ("taken-redirect", "radiohead", 303),
    ("held-back", "nin", 303),
];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where Bandcamp can reach you")?;
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&contact_url))
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let throttle = Throttle::new(Duration::from_secs(2));
    let mut recorded = Vec::new();
    for (kind, handle, expected) in PROBES {
        let url = DEFAULT_URL_TEMPLATE.replace("{handle}", handle);
        eprintln!("{url}");
        throttle.acquire().await;
        let response = http.get(&url).send().await?;
        let status = response.status().as_u16();
        if status != expected {
            return Err(format!("{handle}: expected HTTP {expected}, got {status}").into());
        }
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        recorded.push(json!({
            "kind": kind, "handle": handle, "status": status, "location": location,
        }));
    }
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bandcamp");
    std::fs::create_dir_all(&out)?;
    let path = out.join("probes.json");
    std::fs::write(&path, serde_json::to_string_pretty(&recorded)? + "\n")?;
    eprintln!("saved {}", path.display());
    Ok(())
}
