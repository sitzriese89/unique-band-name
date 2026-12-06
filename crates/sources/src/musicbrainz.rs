//! MusicBrainz artist search, with enrichment of exact matches (SPEC §3.2).
//!
//! One check costs one search request plus two requests per enriched exact match (at most
//! [`MAX_ENRICHED`]), all through one [`Throttle`] at one request per second (SPEC §8.2).
//!
//! # Query
//!
//! The search (`/ws/2/artist?query=…`) is a Lucene query built by [`search_query`]. It asks
//! for the name as typed and for spellings close to it, so that near matches (SPEC §4.2) come
//! back with the exact ones:
//!
//! - `artist:"<name>"^3`: the name as typed, as a phrase (boosted, so exact names rank first);
//! - `alias:"<name>"^2`: artists known under it as an alias;
//! - `artist:"<key>"`: the normalized key as a phrase (`Simon & Garfunkel` → `simon and
//!   garfunkel`, `The Beatles` → `beatles`);
//! - `artist:<compact>~N`: the compact key as one fuzzy term, with the edit distance of a near
//!   match (2, or 1 under 5 characters). It finds one-word names spelled with or without a space
//!   or a typo away: `Black Bird` finds `Blackbird`, `Muse` finds `Mute`.
//!
//! Not found: a multi-word name from a one-word query (`Blackbird` doesn't find `Black Bird`),
//! since the index splits names into words. The results (up to [`SEARCH_LIMIT`], best first)
//! are all returned as candidates; classification in `ubn_core` drops the unrelated ones.
//!
//! # Enrichment
//!
//! Candidates whose name has the same normalized key as the query ([`ubn_core::normalize`])
//! are exact matches. For the first [`MAX_ENRICHED`] of them, in search order:
//!
//! - `/ws/2/release-group?artist=<mbid>&limit=1` → `release-group-count` → `release_count`;
//! - `/ws/2/artist/<mbid>?inc=url-rels` → a `wikipedia` or `wikidata` relation → `has_wiki`;
//!   a `discogs` relation → a [`SourceLink`] to the Discogs artist ID in `links`.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use ubn_core::{
    ArtistKind, BandName, Candidate, SourceId, SourceLink, SourceOutcome, UnavailableReason,
    normalize,
};

use crate::{Source, Throttle};

/// The MusicBrainz web service root.
pub const DEFAULT_BASE_URL: &str = "https://musicbrainz.org/ws/2";

/// The most exact matches enriched per search (ADR-5).
pub const MAX_ENRICHED: usize = 5;

/// The most artists asked for in one search.
pub const SEARCH_LIMIT: u32 = 25;

/// How the MusicBrainz client is set up. [`MusicBrainzConfig::new`] gives the production
/// values; tests change `base_url`, `timeout` and `min_interval`.
#[derive(Debug, Clone)]
pub struct MusicBrainzConfig {
    /// The web service root, without a trailing slash: [`DEFAULT_BASE_URL`], or a mock server's
    /// URL plus `/ws/2` in tests.
    pub base_url: String,
    /// A URL where MusicBrainz can reach the operator (the server reads `CONTACT_URL`). It goes
    /// into the User-Agent, as the MusicBrainz rate-limit policy requires.
    pub contact_url: String,
    /// How long one request may take, response body included, before the search is
    /// `Unavailable { Timeout }`. Default 10 s.
    pub timeout: Duration,
    /// The minimum time between two requests, across all searches. Default 1 s, the
    /// MusicBrainz limit: only tests lower it.
    pub min_interval: Duration,
}

impl MusicBrainzConfig {
    /// The production setup: the real API, a 10 s timeout and one request per second.
    pub fn new(contact_url: impl Into<String>) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            contact_url: contact_url.into(),
            timeout: Duration::from_secs(10),
            min_interval: Duration::from_secs(1),
        }
    }
}

/// The User-Agent sent to MusicBrainz: `UniqueBandName/<version> ( <contact_url> )`.
pub fn user_agent(contact_url: &str) -> String {
    format!(
        "UniqueBandName/{} ( {contact_url} )",
        env!("CARGO_PKG_VERSION")
    )
}

/// The MusicBrainz [`Source`]. Cheap to clone; clones share the HTTP connection pool and the
/// throttle, so the server creates one and every search goes through the same 1/s queue.
#[derive(Debug, Clone)]
pub struct MusicBrainz {
    http: reqwest::Client,
    base_url: String,
    timeout: Duration,
    throttle: Throttle,
}

impl MusicBrainz {
    /// Builds the client. Fails only if the HTTP client can't be set up (TLS initialization).
    pub fn new(config: MusicBrainzConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent(&config.contact_url))
            .timeout(config.timeout)
            .build()?;
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: config.timeout,
            throttle: Throttle::new(config.min_interval),
        })
    }

    async fn try_search(&self, name: &BandName) -> Result<Vec<Candidate>, Failure> {
        let query = search_query(name);
        let limit = SEARCH_LIMIT.to_string();
        let found: SearchResponse = self
            .get(
                "artist",
                &[
                    ("query", query.as_str()),
                    ("limit", &limit),
                    ("fmt", "json"),
                ],
            )
            .await?;
        let mut candidates: Vec<Candidate> = found
            .artists
            .into_iter()
            .map(MbArtist::into_candidate)
            .collect();

        let key = name.normalized().key();
        let exact = candidates
            .iter_mut()
            .filter(|c| normalize(&c.name).is_some_and(|n| n.key() == key))
            .take(MAX_ENRICHED);
        for candidate in exact {
            self.enrich(candidate).await?;
        }
        Ok(candidates)
    }

    /// Fills `release_count`, `has_wiki` and `links` of one exact match.
    async fn enrich(&self, candidate: &mut Candidate) -> Result<(), Failure> {
        let groups: ReleaseGroups = self
            .get(
                "release-group",
                &[
                    ("artist", candidate.source_id.as_str()),
                    ("limit", "1"),
                    ("fmt", "json"),
                ],
            )
            .await?;
        candidate.release_count = Some(groups.count);

        let artist: ArtistWithRelations = self
            .get(
                &format!("artist/{}", candidate.source_id),
                &[("inc", "url-rels"), ("fmt", "json")],
            )
            .await?;
        let mut has_wiki = false;
        for relation in artist.relations {
            match relation.kind.as_str() {
                "wikipedia" | "wikidata" => has_wiki = true,
                "discogs" => {
                    let id = relation
                        .url
                        .as_ref()
                        .and_then(|u| discogs_artist_id(&u.resource));
                    if let Some(source_id) = id {
                        let link = SourceLink {
                            source: SourceId::Discogs,
                            source_id,
                        };
                        if !candidate.links.contains(&link) {
                            candidate.links.push(link);
                        }
                    }
                }
                _ => {}
            }
        }
        candidate.has_wiki = Some(has_wiki);
        Ok(())
    }

    /// One throttled GET of `<base_url>/<path>?<query>`, decoded from JSON.
    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, Failure> {
        self.throttle.acquire().await;
        let url = format!("{}/{path}", self.base_url);
        let response = self
            .http
            .get(&url)
            .query(query)
            .send()
            .await
            .map_err(|e| self.request_failure(&e))?;
        let status = response.status();
        if status == StatusCode::SERVICE_UNAVAILABLE || status == StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure {
                reason: UnavailableReason::RateLimited,
                message: format!("MusicBrainz is rate limiting us (HTTP {})", status.as_u16()),
            });
        }
        if !status.is_success() {
            return Err(Failure {
                reason: UnavailableReason::Error,
                message: format!("MusicBrainz answered HTTP {}", status.as_u16()),
            });
        }
        let body = response
            .bytes()
            .await
            .map_err(|e| self.request_failure(&e))?;
        serde_json::from_slice(&body).map_err(|e| Failure {
            reason: UnavailableReason::Error,
            message: format!("MusicBrainz sent a response we can't read: {e}"),
        })
    }

    fn request_failure(&self, error: &reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure {
                reason: UnavailableReason::Timeout,
                message: format!("MusicBrainz didn't answer within {:?}", self.timeout),
            }
        } else {
            Failure {
                reason: UnavailableReason::Error,
                message: format!("MusicBrainz request failed: {error}"),
            }
        }
    }
}

#[async_trait]
impl Source for MusicBrainz {
    fn id(&self) -> SourceId {
        SourceId::MusicBrainz
    }

    async fn search(&self, name: &BandName) -> SourceOutcome {
        match self.try_search(name).await {
            Ok(candidates) => SourceOutcome::Available { candidates },
            Err(Failure { reason, message }) => {
                tracing::warn!(name = name.as_str(), ?reason, %message, "MusicBrainz unavailable");
                SourceOutcome::Unavailable { reason, message }
            }
        }
    }
}

/// Why a search failed; becomes [`SourceOutcome::Unavailable`].
struct Failure {
    reason: UnavailableReason,
    message: String,
}

/// The Lucene query for the artist search. See the [module docs](self) for the strategy.
pub fn search_query(name: &BandName) -> String {
    let phrase = escape_lucene(name.as_str());
    let normalized = name.normalized();
    // The keys hold only letters, digits and single spaces: nothing to escape.
    let key = normalized.key();
    let compact = normalized.compact();
    let distance = if compact.chars().count() < 5 { 1 } else { 2 };
    format!(
        r#"artist:"{phrase}"^3 OR alias:"{phrase}"^2 OR artist:"{key}" OR artist:{compact}~{distance}"#
    )
}

/// Escapes Lucene's special characters with a backslash.
fn escape_lucene(text: &str) -> String {
    const SPECIAL: &str = r#"+-&|!(){}[]^"~*?:\/"#;
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if SPECIAL.contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// The artist ID from a Discogs artist URL: `https://www.discogs.com/artist/3878-Motrhead`
/// → `3878`.
fn discogs_artist_id(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/artist/")?;
    let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// The year of a MusicBrainz partial date: `1975`, `1975-06` or `1975-06-01`.
fn year(date: Option<&str>) -> Option<i32> {
    date?.split('-').next()?.parse().ok()
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    artists: Vec<MbArtist>,
}

#[derive(Deserialize)]
struct MbArtist {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    country: Option<String>,
    #[serde(rename = "life-span")]
    life_span: Option<LifeSpan>,
}

#[derive(Deserialize)]
struct LifeSpan {
    begin: Option<String>,
    end: Option<String>,
}

impl MbArtist {
    fn into_candidate(self) -> Candidate {
        let kind = self.kind.as_deref().map(|kind| match kind {
            "Person" => ArtistKind::Person,
            "Group" | "Orchestra" | "Choir" => ArtistKind::Group,
            _ => ArtistKind::Other,
        });
        let (begin_year, end_year) = match &self.life_span {
            Some(span) => (year(span.begin.as_deref()), year(span.end.as_deref())),
            None => (None, None),
        };
        Candidate {
            source: SourceId::MusicBrainz,
            url: format!("https://musicbrainz.org/artist/{}", self.id),
            source_id: self.id,
            name: self.name,
            kind,
            country: self.country,
            begin_year,
            end_year,
            release_count: None,
            has_wiki: None,
            links: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct ReleaseGroups {
    #[serde(rename = "release-group-count")]
    count: u32,
}

#[derive(Deserialize)]
struct ArtistWithRelations {
    #[serde(default)]
    relations: Vec<Relation>,
}

#[derive(Deserialize)]
struct Relation {
    #[serde(rename = "type")]
    kind: String,
    url: Option<RelationUrl>,
}

#[derive(Deserialize)]
struct RelationUrl {
    resource: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(name: &str) -> BandName {
        BandName::parse(name).unwrap()
    }

    #[test]
    fn query_asks_for_the_name_its_alias_its_key_and_close_spellings() {
        assert_eq!(
            search_query(&band("Black Bird")),
            r#"artist:"Black Bird"^3 OR alias:"Black Bird"^2 OR artist:"black bird" OR artist:blackbird~2"#
        );
    }

    #[test]
    fn short_names_get_a_fuzzy_distance_of_one() {
        assert!(search_query(&band("Muse")).ends_with("artist:muse~1"));
    }

    #[test]
    fn query_escapes_lucene_syntax_in_the_name() {
        assert_eq!(
            search_query(&band(r#"AC/DC "Live": (!)"#)),
            r#"artist:"AC\/DC \"Live\"\: \(\!\)"^3 OR alias:"AC\/DC \"Live\"\: \(\!\)"^2 OR artist:"acdc live" OR artist:acdclive~2"#
        );
    }

    #[test]
    fn discogs_ids_come_from_artist_urls() {
        assert_eq!(
            discogs_artist_id("https://www.discogs.com/artist/3878"),
            Some("3878".into())
        );
        assert_eq!(
            discogs_artist_id("https://www.discogs.com/artist/3878-Motrhead"),
            Some("3878".into())
        );
        assert_eq!(discogs_artist_id("https://www.discogs.com/label/1"), None);
        assert_eq!(discogs_artist_id("https://www.discogs.com/artist/"), None);
    }

    #[test]
    fn years_come_from_partial_dates() {
        assert_eq!(year(Some("1975")), Some(1975));
        assert_eq!(year(Some("1975-06")), Some(1975));
        assert_eq!(year(Some("2015-12-28")), Some(2015));
        assert_eq!(year(Some("")), None);
        assert_eq!(year(None), None);
    }

    #[test]
    fn user_agent_names_the_app_version_and_contact() {
        assert_eq!(
            user_agent("https://example.org/contact"),
            format!(
                "UniqueBandName/{} ( https://example.org/contact )",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn production_config_respects_the_limits() {
        let config = MusicBrainzConfig::new("https://example.org");
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.min_interval, Duration::from_secs(1));
    }
}
