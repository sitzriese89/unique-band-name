//! What sources report about a name (SPEC §3.4): candidates, or why the source is unavailable.
//!
//! Source clients (`crates/sources`) fill these from API responses; the cache stores them as
//! JSON (ADR-4); classification and verdict read them. Optional fields are `None` when the
//! source doesn't know or hasn't been asked (enrichment only runs for exact matches, SPEC §3.2).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A music database the server asks about a name.
///
/// The string form (`as_str`, `Display`, serde) is stable: it is part of the cache key and of
/// the API, so never rename a source's string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceId {
    /// MusicBrainz artist search (SPEC §3.2).
    #[serde(rename = "musicbrainz")]
    MusicBrainz,
    /// Discogs database search (SPEC §3.3).
    #[serde(rename = "discogs")]
    Discogs,
    /// Spotify artist search, for followers and popularity (SPEC §3.1, M3).
    #[serde(rename = "spotify")]
    Spotify,
    /// Last.fm artist search, for listener counts (SPEC §3.1, M3).
    #[serde(rename = "lastfm")]
    LastFm,
    /// Deezer artist search, for fan counts (SPEC §3.8, M3).
    #[serde(rename = "deezer")]
    Deezer,
}

impl SourceId {
    /// Every source, in display order.
    pub const ALL: [SourceId; 5] = [
        SourceId::MusicBrainz,
        SourceId::Discogs,
        SourceId::Spotify,
        SourceId::LastFm,
        SourceId::Deezer,
    ];

    /// The stable lowercase identifier, e.g. `musicbrainz`.
    pub const fn as_str(self) -> &'static str {
        match self {
            SourceId::MusicBrainz => "musicbrainz",
            SourceId::Discogs => "discogs",
            SourceId::Spotify => "spotify",
            SourceId::LastFm => "lastfm",
            SourceId::Deezer => "deezer",
        }
    }

    /// Whether the source is optional: it adds popularity numbers only and needs credentials
    /// or a switch the operator may choose not to have (Spotify, Last.fm, and Deezer, which is
    /// off unless `DEEZER_ENABLED`). An optional source that is not configured doesn't lower a
    /// verdict's confidence (SPEC §5.2, ADR-18, ADR-20). The others are the existence sources
    /// (MusicBrainz, Discogs).
    pub const fn is_optional(self) -> bool {
        matches!(
            self,
            SourceId::Spotify | SourceId::LastFm | SourceId::Deezer
        )
    }

    /// The source's name as people know it, for UI text, e.g. `MusicBrainz`.
    pub const fn label(self) -> &'static str {
        match self {
            SourceId::MusicBrainz => "MusicBrainz",
            SourceId::Discogs => "Discogs",
            SourceId::Spotify => "Spotify",
            SourceId::LastFm => "Last.fm",
            SourceId::Deezer => "Deezer",
        }
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The string isn't the identifier of a known source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownSource(pub String);

impl fmt::Display for UnknownSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown source {:?}", self.0)
    }
}

impl std::error::Error for UnknownSource {}

impl FromStr for SourceId {
    type Err = UnknownSource;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        SourceId::ALL
            .into_iter()
            .find(|id| id.as_str() == s)
            .ok_or_else(|| UnknownSource(s.to_owned()))
    }
}

/// Whether an artist is one person or a group, as far as the source says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistKind {
    /// A solo artist (MusicBrainz type `Person`).
    Person,
    /// A band or ensemble (MusicBrainz `Group`, `Orchestra`, `Choir`).
    Group,
    /// Anything else the source names (MusicBrainz `Character`, `Other`).
    Other,
}

/// The same artist's entry in another source, e.g. the Discogs artist a MusicBrainz artist
/// links to with a URL relation. Classification uses it to count that artist once (SPEC §4.3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceLink {
    /// The other source.
    pub source: SourceId,
    /// The artist's ID in that source, in the same form as [`Candidate::source_id`] there.
    pub source_id: String,
}

/// One artist a source returned for a name (SPEC §3.4). Filled by that source's client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// Which source returned it.
    pub source: SourceId,
    /// The artist's ID in that source: a MusicBrainz MBID, a Discogs artist ID.
    pub source_id: String,
    /// The artist's name as the source spells it.
    pub name: String,
    /// The artist's page on the source's website.
    pub url: String,
    /// Person or group, if the source says.
    #[serde(default)]
    pub kind: Option<ArtistKind>,
    /// Country or area as the source gives it, usually an ISO 3166-1 alpha-2 code (`GB`).
    #[serde(default)]
    pub country: Option<String>,
    /// The year the artist started, if known.
    #[serde(default)]
    pub begin_year: Option<i32>,
    /// The year the artist ended, if known. `None` with a `begin_year` means still active
    /// or unknown.
    #[serde(default)]
    pub end_year: Option<i32>,
    /// Number of releases (MusicBrainz: release groups). Filled by enrichment of exact
    /// matches only; `None` when not asked.
    #[serde(default)]
    pub release_count: Option<u32>,
    /// Whether the artist has a Wikipedia or Wikidata page. Filled by enrichment; `None` when
    /// not asked or the source can't tell.
    #[serde(default)]
    pub has_wiki: Option<bool>,
    /// Followers or fans on the source (Spotify followers, Deezer fans). `None` when the source
    /// doesn't count them.
    #[serde(default)]
    pub followers: Option<u64>,
    /// The source's own popularity score, 0 to 100 (Spotify). `None` when it has none.
    #[serde(default)]
    pub popularity: Option<u8>,
    /// Listeners: Last.fm's listener count on a Last.fm candidate, ListenBrainz's unique
    /// listeners on a MusicBrainz candidate (filled by the server, SPEC §3.7). `None` when
    /// unknown.
    #[serde(default)]
    pub listeners: Option<u64>,
    /// The same artist in other sources, for deduplication across sources.
    #[serde(default)]
    pub links: Vec<SourceLink>,
}

/// Why a source gave no answer this time. Unavailable results are never cached (SPEC §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    /// The request failed or the response couldn't be read.
    Error,
    /// The source didn't answer in time.
    Timeout,
    /// The source refused because of its rate limit, or our own throttle had no room.
    RateLimited,
    /// The source needs configuration the server doesn't have, e.g. no `DISCOGS_TOKEN`.
    NotConfigured,
}

/// What one source said about one name: its candidates, or why it couldn't answer.
/// Returned by each source client; the verdict lists unavailable sources (SPEC §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SourceOutcome {
    /// The source answered. An empty list means it knows no artist by that name.
    Available { candidates: Vec<Candidate> },
    /// The source couldn't answer.
    Unavailable {
        reason: UnavailableReason,
        /// Detail for logs and the result page. Never contains secrets.
        message: String,
    },
}

impl SourceOutcome {
    /// The candidates, if the source answered.
    pub fn candidates(&self) -> Option<&[Candidate]> {
        match self {
            SourceOutcome::Available { candidates } => Some(candidates),
            SourceOutcome::Unavailable { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn motorhead() -> Candidate {
        Candidate {
            source: SourceId::MusicBrainz,
            source_id: "57961a97-3796-4bf7-9f02-a985a8979ae9".into(),
            name: "Motörhead".into(),
            url: "https://musicbrainz.org/artist/57961a97-3796-4bf7-9f02-a985a8979ae9".into(),
            kind: Some(ArtistKind::Group),
            country: Some("GB".into()),
            begin_year: Some(1975),
            end_year: Some(2015),
            release_count: Some(120),
            has_wiki: Some(true),
            followers: None,
            popularity: None,
            listeners: None,
            links: vec![SourceLink {
                source: SourceId::Discogs,
                source_id: "3878".into(),
            }],
        }
    }

    #[test]
    fn source_id_has_a_stable_string_form() {
        for (id, s) in [
            (SourceId::MusicBrainz, "musicbrainz"),
            (SourceId::Discogs, "discogs"),
            (SourceId::Spotify, "spotify"),
            (SourceId::LastFm, "lastfm"),
            (SourceId::Deezer, "deezer"),
        ] {
            assert_eq!(id.as_str(), s);
            assert_eq!(id.to_string(), s);
            assert_eq!(s.parse::<SourceId>(), Ok(id));
            assert_eq!(serde_json::to_value(id).unwrap(), json!(s));
            assert_eq!(serde_json::from_value::<SourceId>(json!(s)).unwrap(), id);
        }
    }

    #[test]
    fn source_id_has_a_label_for_ui_text() {
        assert_eq!(SourceId::MusicBrainz.label(), "MusicBrainz");
        assert_eq!(SourceId::Discogs.label(), "Discogs");
        assert_eq!(SourceId::Spotify.label(), "Spotify");
        assert_eq!(SourceId::LastFm.label(), "Last.fm");
        assert_eq!(SourceId::Deezer.label(), "Deezer");
    }

    #[test]
    fn only_the_popularity_sources_are_optional() {
        let optional: Vec<_> = SourceId::ALL
            .into_iter()
            .filter(|s| s.is_optional())
            .collect();
        assert_eq!(
            optional,
            [SourceId::Spotify, SourceId::LastFm, SourceId::Deezer]
        );
    }

    #[test]
    fn source_id_rejects_unknown_strings() {
        assert_eq!(
            "MusicBrainz".parse::<SourceId>(),
            Err(UnknownSource("MusicBrainz".into()))
        );
        assert!(serde_json::from_value::<SourceId>(json!("bandcamp")).is_err());
    }

    #[test]
    fn all_lists_every_source_once() {
        let strings: Vec<_> = SourceId::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            strings,
            ["musicbrainz", "discogs", "spotify", "lastfm", "deezer"]
        );
    }

    #[test]
    fn candidate_round_trips_through_json() {
        let c = motorhead();
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Candidate>(&json).unwrap(), c);
    }

    #[test]
    fn candidate_json_shape() {
        assert_eq!(
            serde_json::to_value(motorhead()).unwrap(),
            json!({
                "source": "musicbrainz",
                "source_id": "57961a97-3796-4bf7-9f02-a985a8979ae9",
                "name": "Motörhead",
                "url": "https://musicbrainz.org/artist/57961a97-3796-4bf7-9f02-a985a8979ae9",
                "kind": "group",
                "country": "GB",
                "begin_year": 1975,
                "end_year": 2015,
                "release_count": 120,
                "has_wiki": true,
                "followers": null,
                "popularity": null,
                "listeners": null,
                "links": [{ "source": "discogs", "source_id": "3878" }],
            })
        );
    }

    #[test]
    fn candidate_optional_fields_may_be_missing_in_json() {
        // Older cache entries, or fields added later, must still load.
        let c: Candidate = serde_json::from_value(json!({
            "source": "discogs",
            "source_id": "3878",
            "name": "Motörhead",
            "url": "https://www.discogs.com/artist/3878",
        }))
        .unwrap();
        assert_eq!(c.kind, None);
        assert_eq!(c.country, None);
        assert_eq!(c.begin_year, None);
        assert_eq!(c.end_year, None);
        assert_eq!(c.release_count, None);
        assert_eq!(c.has_wiki, None);
        assert_eq!((c.followers, c.popularity, c.listeners), (None, None, None));
        assert!(c.links.is_empty());
    }

    #[test]
    fn outcomes_round_trip_through_json() {
        let outcomes = [
            SourceOutcome::Available {
                candidates: vec![motorhead()],
            },
            SourceOutcome::Available { candidates: vec![] },
            SourceOutcome::Unavailable {
                reason: UnavailableReason::Timeout,
                message: "no answer within 10 s".into(),
            },
        ];
        for outcome in outcomes {
            let json = serde_json::to_string(&outcome).unwrap();
            assert_eq!(
                serde_json::from_str::<SourceOutcome>(&json).unwrap(),
                outcome
            );
        }
    }

    #[test]
    fn outcome_json_shape() {
        assert_eq!(
            serde_json::to_value(SourceOutcome::Available { candidates: vec![] }).unwrap(),
            json!({ "status": "available", "candidates": [] })
        );
        assert_eq!(
            serde_json::to_value(SourceOutcome::Unavailable {
                reason: UnavailableReason::NotConfigured,
                message: "DISCOGS_TOKEN is not set".into(),
            })
            .unwrap(),
            json!({
                "status": "unavailable",
                "reason": "not_configured",
                "message": "DISCOGS_TOKEN is not set",
            })
        );
    }

    #[test]
    fn unavailable_reasons_serialize_in_snake_case() {
        for (reason, s) in [
            (UnavailableReason::Error, "error"),
            (UnavailableReason::Timeout, "timeout"),
            (UnavailableReason::RateLimited, "rate_limited"),
            (UnavailableReason::NotConfigured, "not_configured"),
        ] {
            assert_eq!(serde_json::to_value(reason).unwrap(), json!(s));
        }
    }

    #[test]
    fn candidates_are_only_there_when_available() {
        let available = SourceOutcome::Available {
            candidates: vec![motorhead()],
        };
        assert_eq!(available.candidates(), Some(&[motorhead()][..]));
        let unavailable = SourceOutcome::Unavailable {
            reason: UnavailableReason::RateLimited,
            message: "429".into(),
        };
        assert_eq!(unavailable.candidates(), None);
    }
}
