//! Records RDAP fixtures for the `sources` tests from the real registries. Run by hand only;
//! tests never call real APIs (ADR-8). See "Recording fixtures" in CONTRIBUTING.md.
//!
//! ```text
//! CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_rdap
//! ```
//!
//! For each of the `.com`, `.band` and `.music` registries it saves the answer for a domain
//! that is registered and for one that is not, as the client asks it, into
//! `crates/sources/tests/fixtures/rdap/registered-<tld>.json` and `free-<tld>.json`. RDAP needs
//! no key. The script sends the client's User-Agent and makes one request every 2 s. An answer
//! with another HTTP status than expected (200 for a registered domain, 404 for a free one) is
//! reported and not saved: a name in the list may have changed hands.
//!
//! The body is saved as received (a `.com` 404 has none, so `free-com.json` is empty).

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use sources::Throttle;
use sources::rdap::{rdap_server, user_agent};

/// `(tld, a registered domain, a domain nobody has registered)`.
const DOMAINS: [(&str, &str, &str); 3] = [
    ("com", "google.com", "qxzvplorpwhk.com"),
    ("band", "band.band", "qxzvplorpwhk.band"),
    ("music", "www.music", "qxzvplorpwhk.music"),
];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let contact_url = std::env::var("CONTACT_URL")
        .map_err(|_| "set CONTACT_URL to a URL where the registries can reach you")?;
    let http = reqwest::Client::builder()
        .user_agent(user_agent(&contact_url))
        .timeout(Duration::from_secs(10))
        .build()?;
    let throttle = Throttle::new(Duration::from_secs(2));
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rdap");
    std::fs::create_dir_all(&out)?;

    for (tld, registered, free) in DOMAINS {
        let base = rdap_server(tld).ok_or_else(|| format!("no RDAP server for .{tld}"))?;
        for (kind, domain, expected) in [("registered", registered, 200), ("free", free, 404)] {
            eprintln!("{base}domain/{domain}");
            throttle.acquire().await;
            let response = http
                .get(format!("{base}domain/{domain}"))
                .header(reqwest::header::ACCEPT, "application/rdap+json")
                .send()
                .await?;
            let status = response.status().as_u16();
            // Verisign's empty 404 ends without a TLS close_notify, which reqwest reports as a
            // body error: the status is what counts, and the body is then empty.
            let body = response.text().await.unwrap_or_default();
            if status != expected {
                return Err(format!("{domain}: expected HTTP {expected}, got {status}").into());
            }
            let path = out.join(format!("{kind}-{tld}.json"));
            std::fs::write(&path, body)?;
            eprintln!("  saved {}", path.display());
        }
    }
    Ok(())
}
