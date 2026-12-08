//! The traffic-light verdict (SPEC §5.1, §5.2, ADR-5, ADR-18): green, amber or red for a
//! [`MatchSummary`], with a one-line reason and how confident it is.

use serde::{Deserialize, Serialize};

use crate::matching::{Match, MatchClass, MatchSummary, SourceStatus};
use crate::source::{Candidate, SourceId, UnavailableReason};

/// An exact match with at least this many releases makes the verdict red (SPEC §5.1).
pub const RED_MIN_RELEASES: u32 = 3;

/// An exact MusicBrainz artist with at least this many ListenBrainz listeners is a known band
/// (ADR-18). Motörhead has 185,037; the most-heard MusicBrainz "Blackbird" has 194.
pub const RED_MIN_LISTENBRAINZ_LISTENERS: u64 = 1_000;

/// An exact Spotify artist with at least this many followers is a known band (ADR-18).
pub const RED_MIN_SPOTIFY_FOLLOWERS: u64 = 25_000;

/// An exact Deezer artist with at least this many fans is a known band (ADR-18). Motörhead has
/// 1,124,498; the six Deezer "Blackbird"s have 5 to 1,181.
pub const RED_MIN_DEEZER_FANS: u64 = 5_000;

/// An exact Last.fm page with at least this many listeners is a known band (ADR-18). Higher
/// than ListenBrainz: Last.fm has far more users, and one page collects every artist of a name.
pub const RED_MIN_LASTFM_LISTENERS: u64 = 20_000;

/// An exact Spotify artist with at least this popularity score (0 to 100) is a known band
/// (ADR-18).
pub const RED_MIN_SPOTIFY_POPULARITY: u8 = 50;

/// A popularity number one source gives about a candidate, with a red threshold of its own
/// (SPEC §5.1, ADR-18). Sources don't count alike (Deezer fans are not Spotify followers, and
/// Last.fm has many times the users of ListenBrainz), so every number is judged against its
/// own source's threshold, never against another's.
///
/// JSON: `"listenbrainz_listeners"`, `"spotify_followers"`, `"deezer_fans"`,
/// `"lastfm_listeners"`, `"spotify_popularity"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PopularityMetric {
    /// ListenBrainz unique listeners, on a MusicBrainz candidate.
    #[serde(rename = "listenbrainz_listeners")]
    ListenBrainzListeners,
    /// Spotify followers.
    SpotifyFollowers,
    /// Deezer fans.
    DeezerFans,
    /// Last.fm listeners: one page per name, shared by every artist of that name.
    #[serde(rename = "lastfm_listeners")]
    LastFmListeners,
    /// Spotify's popularity score, 0 to 100.
    SpotifyPopularity,
}

impl PopularityMetric {
    /// Every metric, in the order the verdict tries them: the counts tied to one artist first,
    /// Last.fm's shared pages and Spotify's relative score last.
    pub const ALL: [PopularityMetric; 5] = [
        PopularityMetric::ListenBrainzListeners,
        PopularityMetric::SpotifyFollowers,
        PopularityMetric::DeezerFans,
        PopularityMetric::LastFmListeners,
        PopularityMetric::SpotifyPopularity,
    ];

    /// The number at which an exact match counts as a known band.
    pub const fn red_min(self) -> u64 {
        match self {
            PopularityMetric::ListenBrainzListeners => RED_MIN_LISTENBRAINZ_LISTENERS,
            PopularityMetric::SpotifyFollowers => RED_MIN_SPOTIFY_FOLLOWERS,
            PopularityMetric::DeezerFans => RED_MIN_DEEZER_FANS,
            PopularityMetric::LastFmListeners => RED_MIN_LASTFM_LISTENERS,
            PopularityMetric::SpotifyPopularity => RED_MIN_SPOTIFY_POPULARITY as u64,
        }
    }

    /// The candidate's number for this metric: `None` unless the candidate is from the
    /// metric's source and the number is known.
    pub fn value(self, candidate: &Candidate) -> Option<u64> {
        match (self, candidate.source) {
            (PopularityMetric::ListenBrainzListeners, SourceId::MusicBrainz) => candidate.listeners,
            (PopularityMetric::SpotifyFollowers, SourceId::Spotify) => candidate.followers,
            (PopularityMetric::DeezerFans, SourceId::Deezer) => candidate.followers,
            (PopularityMetric::LastFmListeners, SourceId::LastFm) => candidate.listeners,
            (PopularityMetric::SpotifyPopularity, SourceId::Spotify) => {
                candidate.popularity.map(u64::from)
            }
            _ => None,
        }
    }

    /// `has 185,037 listeners on ListenBrainz`, for the reason.
    fn fact(self, n: u64) -> String {
        let count = thousands(n);
        match self {
            PopularityMetric::ListenBrainzListeners => {
                format!("has {count} listeners on ListenBrainz")
            }
            PopularityMetric::SpotifyFollowers => format!("has {count} followers on Spotify"),
            PopularityMetric::DeezerFans => format!("has {count} fans on Deezer"),
            PopularityMetric::LastFmListeners => format!("has {count} listeners on Last.fm"),
            PopularityMetric::SpotifyPopularity => format!("has a Spotify popularity of {n}"),
        }
    }
}

/// The traffic light (SPEC §5.1). JSON: `"green"`, `"amber"`, `"red"`. Ordered from green to
/// red.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictLevel {
    /// Likely free: no exact or near match.
    Green,
    /// Used by small acts: an exact or near match, none of them a known band.
    Amber,
    /// Taken by a known band: an exact match with enough releases, a wiki page, or enough
    /// listeners, followers or fans.
    Red,
}

/// Which rule decided the verdict, so the UI needn't parse the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictRule {
    /// Red: an exact match has at least [`RED_MIN_RELEASES`] releases.
    Releases,
    /// Red: an exact match has a Wikipedia/Wikidata page (and fewer releases).
    Wiki,
    /// Red: an exact match has a popularity number at or over its source's threshold
    /// ([`PopularityMetric::red_min`]), and neither of the above.
    Popularity,
    /// Amber: at least one exact match.
    Exact,
    /// Amber: near matches only.
    Near,
    /// Green: no match in the sources that answered.
    None,
    /// Green, but no source answered, so nothing was checked. Confidence is
    /// [`Confidence::None`].
    NoSources,
}

/// How far the verdict can be trusted (SPEC §5.2). JSON: `"full"`, `"partial"`, `"none"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Every source answered (optional sources that aren't configured aside).
    Full,
    /// Some source didn't answer; the verdict is based on the others.
    Partial,
    /// No source answered. The level is green only because nothing was found; don't show it
    /// as "likely free".
    None,
}

/// The verdict for a name, computed from its [`MatchSummary`] by [`verdict`].
///
/// JSON:
/// ```json
/// { "level": "red", "rule": "releases", "reason": "Blackbird (GB, 1998–) has 12 releases",
///   "confidence": "partial", "based_on": ["musicbrainz"], "unavailable": ["discogs"],
///   "deciding_match": 0, "deciding_metric": null }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub level: VerdictLevel,
    pub rule: VerdictRule,
    /// One line of English for the result page.
    pub reason: String,
    pub confidence: Confidence,
    /// The sources that answered, in summary order.
    pub based_on: Vec<SourceId>,
    /// The sources that didn't answer, in summary order. Their reasons are in the summary. An
    /// optional source that isn't configured is in neither list.
    pub unavailable: Vec<SourceId>,
    /// For a red verdict, the index in [`MatchSummary::matches`] of the match that decided it.
    pub deciding_match: Option<usize>,
    /// With rule [`VerdictRule::Popularity`], which of the deciding match's numbers made it
    /// red: the highest of that metric among its candidates. `None` for every other rule.
    pub deciding_metric: Option<PopularityMetric>,
}

/// Computes the verdict for a summary (SPEC §5.1, §5.2, ADR-18).
///
/// - **Red** if an exact match has at least [`RED_MIN_RELEASES`] releases, a
///   Wikipedia/Wikidata page, or a popularity number at or over its source's threshold
///   ([`PopularityMetric`]). The deciding match is the first such one in summary order.
/// - **Amber** if there is any exact or near match.
/// - **Green** otherwise.
///
/// An unknown number is unknown, never zero, and a known one can only make a verdict redder.
///
/// Confidence is full when every source answered, partial when some didn't, and none when no
/// source answered (the level is then green with rule [`VerdictRule::NoSources`]). An
/// optional source ([`SourceId::is_optional`]) that isn't configured is left out of all
/// three: it was never meant to answer. A green reason names the sources that couldn't be
/// checked.
pub fn verdict(summary: &MatchSummary) -> Verdict {
    let mut based_on = Vec::new();
    let mut unavailable = Vec::new();
    for s in &summary.sources {
        match &s.status {
            SourceStatus::Available { .. } => based_on.push(s.source),
            SourceStatus::Unavailable {
                reason: UnavailableReason::NotConfigured,
                ..
            } if s.source.is_optional() => {}
            SourceStatus::Unavailable { .. } => unavailable.push(s.source),
        }
    }
    let confidence = if based_on.is_empty() {
        Confidence::None
    } else if unavailable.is_empty() {
        Confidence::Full
    } else {
        Confidence::Partial
    };

    let red = summary
        .matches
        .iter()
        .enumerate()
        .filter(|(_, m)| m.class == MatchClass::Exact)
        .find_map(|(i, m)| red_fact(m).map(|fact| (i, m, fact)));

    let deciding_metric = match red {
        Some((_, _, RedFact::Popularity(metric, _))) => Some(metric),
        _ => None,
    };
    let (level, rule, reason, deciding_match) = if let Some((i, m, fact)) = red {
        let (rule, text) = match fact {
            RedFact::Releases(n) => (VerdictRule::Releases, format!("has {n} releases")),
            RedFact::Wiki => (VerdictRule::Wiki, "has a Wikipedia page".to_owned()),
            RedFact::Popularity(metric, n) => (VerdictRule::Popularity, metric.fact(n)),
        };
        let reason = format!("{} {text}", describe(m));
        (VerdictLevel::Red, rule, reason, Some(i))
    } else if summary.counts.exact > 0 {
        let mut reason = format!("{} this name", artists(summary.counts.exact));
        if summary.counts.near > 0 {
            let n = summary.counts.near;
            let verb = if n == 1 { "uses" } else { "use" };
            reason.push_str(&format!(" and {n} {verb} a similar one"));
        }
        (VerdictLevel::Amber, VerdictRule::Exact, reason, None)
    } else if summary.counts.near > 0 {
        let reason = format!("{} a similar name", artists(summary.counts.near));
        (VerdictLevel::Amber, VerdictRule::Near, reason, None)
    } else if based_on.is_empty() {
        let reason = if unavailable.is_empty() {
            "No source could be checked".to_owned()
        } else {
            format!("{} could not be checked", labels(&unavailable, "and"))
        };
        (VerdictLevel::Green, VerdictRule::NoSources, reason, None)
    } else if unavailable.is_empty() {
        let reason = "No artist with this name or a close one".to_owned();
        (VerdictLevel::Green, VerdictRule::None, reason, None)
    } else {
        let reason = format!(
            "No match on {}; {} could not be checked",
            labels(&based_on, "or"),
            labels(&unavailable, "and"),
        );
        (VerdictLevel::Green, VerdictRule::None, reason, None)
    };

    Verdict {
        level,
        rule,
        reason,
        confidence,
        based_on,
        unavailable,
        deciding_match,
        deciding_metric,
    }
}

/// What makes an exact match a known band.
enum RedFact {
    Releases(u32),
    Wiki,
    Popularity(PopularityMetric, u64),
}

/// Which red rule an exact match meets, if any. Releases go first, then the wiki page (the
/// rules of ADR-5, whose reasons stay as they were), then popularity in
/// [`PopularityMetric::ALL`] order, with the highest number of that metric among the match's
/// candidates.
fn red_fact(m: &Match) -> Option<RedFact> {
    if let Some(n) = m.release_count.filter(|&n| n >= RED_MIN_RELEASES) {
        return Some(RedFact::Releases(n));
    }
    if m.has_wiki == Some(true) {
        return Some(RedFact::Wiki);
    }
    PopularityMetric::ALL.into_iter().find_map(|metric| {
        m.candidates
            .iter()
            .filter_map(|c| metric.value(c))
            .max()
            .filter(|&n| n >= metric.red_min())
            .map(|n| RedFact::Popularity(metric, n))
    })
}

/// `185037` → `185,037`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// `Blackbird (GB, 1998–)`, leaving out what isn't known.
fn describe(m: &Match) -> String {
    let years = match (m.begin_year, m.end_year) {
        (None, None) => None,
        (begin, end) => Some(format!(
            "{}–{}",
            begin.map(|y| y.to_string()).unwrap_or_default(),
            end.map(|y| y.to_string()).unwrap_or_default(),
        )),
    };
    let facts: Vec<String> = m.country.iter().cloned().chain(years).collect();
    if facts.is_empty() {
        m.name.clone()
    } else {
        format!("{} ({})", m.name, facts.join(", "))
    }
}

/// `1 artist uses` / `2 artists use`.
fn artists(n: u32) -> String {
    if n == 1 {
        "1 artist uses".to_owned()
    } else {
        format!("{n} artists use")
    }
}

fn labels(sources: &[SourceId], word: &str) -> String {
    let names: Vec<&str> = sources.iter().map(|s| s.label()).collect();
    join(&names, word)
}

/// `A`, `A or B`, `A, B and C`.
fn join(items: &[&str], word: &str) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} {word} {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::{MatchCounts, SourceStatus, SourceSummary};
    use proptest::prelude::*;
    use serde_json::json;

    fn m(class: MatchClass, name: &str) -> Match {
        Match {
            class,
            name: name.into(),
            sources: vec![SourceId::MusicBrainz],
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: None,
            listeners: None,
            popularity: None,
            candidates: vec![],
        }
    }

    /// A candidate of `source` with these popularity numbers.
    fn numbers(
        source: SourceId,
        followers: Option<u64>,
        listeners: Option<u64>,
        popularity: Option<u8>,
    ) -> Candidate {
        Candidate {
            source,
            source_id: "id".into(),
            name: "x".into(),
            url: "https://example.org".into(),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers,
            popularity,
            listeners,
            links: vec![],
        }
    }

    /// `m` with one more candidate, its numbers merged as `summarize` does.
    fn with(mut m: Match, c: Candidate) -> Match {
        m.followers = m.followers.max(c.followers);
        m.listeners = m.listeners.max(c.listeners);
        m.popularity = m.popularity.max(c.popularity);
        if !m.sources.contains(&c.source) {
            m.sources.push(c.source);
        }
        m.candidates.push(c);
        m
    }

    fn lb(listeners: u64) -> Candidate {
        numbers(SourceId::MusicBrainz, None, Some(listeners), None)
    }

    fn lastfm(listeners: u64) -> Candidate {
        numbers(SourceId::LastFm, None, Some(listeners), None)
    }

    fn deezer(fans: u64) -> Candidate {
        numbers(SourceId::Deezer, Some(fans), None, None)
    }

    fn spotify(followers: Option<u64>, popularity: Option<u8>) -> Candidate {
        numbers(SourceId::Spotify, followers, None, popularity)
    }

    fn not_configured(source: SourceId) -> SourceSummary {
        SourceSummary {
            source,
            status: SourceStatus::Unavailable {
                reason: UnavailableReason::NotConfigured,
                message: "not set".into(),
            },
        }
    }

    fn exact(name: &str, releases: Option<u32>, wiki: Option<bool>) -> Match {
        Match {
            release_count: releases,
            has_wiki: wiki,
            ..m(MatchClass::Exact, name)
        }
    }

    fn near(name: &str, releases: Option<u32>) -> Match {
        Match {
            release_count: releases,
            ..m(MatchClass::Near, name)
        }
    }

    fn available(source: SourceId) -> SourceSummary {
        SourceSummary {
            source,
            status: SourceStatus::Available {
                counts: MatchCounts::default(),
            },
        }
    }

    fn unavailable(source: SourceId) -> SourceSummary {
        SourceSummary {
            source,
            status: SourceStatus::Unavailable {
                reason: UnavailableReason::Timeout,
                message: "no answer".into(),
            },
        }
    }

    /// A summary from both sources answering, with these matches (counted by class).
    fn summary(matches: Vec<Match>) -> MatchSummary {
        with_sources(
            vec![
                available(SourceId::MusicBrainz),
                available(SourceId::Discogs),
            ],
            matches,
        )
    }

    fn with_sources(sources: Vec<SourceSummary>, matches: Vec<Match>) -> MatchSummary {
        let counts = MatchCounts {
            exact: matches
                .iter()
                .filter(|m| m.class == MatchClass::Exact)
                .count() as u32,
            near: matches
                .iter()
                .filter(|m| m.class == MatchClass::Near)
                .count() as u32,
        };
        MatchSummary {
            sources,
            counts,
            matches,
        }
    }

    // --- Rules (SPEC §5.1) ---

    #[test]
    fn exact_match_with_three_releases_is_red() {
        let v = verdict(&summary(vec![exact("Blackbird", Some(3), None)]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.rule, VerdictRule::Releases);
        assert_eq!(v.deciding_match, Some(0));
        assert_eq!(v.reason, "Blackbird has 3 releases");
    }

    #[test]
    fn exact_match_with_two_releases_is_amber() {
        let v = verdict(&summary(vec![exact("Blackbird", Some(2), Some(false))]));
        assert_eq!(v.level, VerdictLevel::Amber);
        assert_eq!(v.rule, VerdictRule::Exact);
        assert_eq!(v.deciding_match, None);
    }

    #[test]
    fn exact_match_with_wiki_page_and_no_releases_is_red() {
        let v = verdict(&summary(vec![exact("Blackbird", None, Some(true))]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.rule, VerdictRule::Wiki);
        assert_eq!(v.reason, "Blackbird has a Wikipedia page");
        let v = verdict(&summary(vec![exact("Blackbird", Some(0), Some(true))]));
        assert_eq!(v.rule, VerdictRule::Wiki);
    }

    #[test]
    fn releases_win_over_wiki_in_the_reason() {
        let v = verdict(&summary(vec![exact("Blackbird", Some(12), Some(true))]));
        assert_eq!(v.rule, VerdictRule::Releases);
        assert_eq!(v.reason, "Blackbird has 12 releases");
    }

    #[test]
    fn the_deciding_match_is_the_first_red_one() {
        // Summary order: exact first, then by release count.
        let v = verdict(&summary(vec![
            exact("Blackbird", Some(2), None),
            exact("Black Bird", None, Some(true)),
            near("Blackbirds", Some(40)),
        ]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.rule, VerdictRule::Wiki);
        assert_eq!(v.deciding_match, Some(1));
        assert_eq!(v.reason, "Black Bird has a Wikipedia page");
    }

    #[test]
    fn near_match_with_many_releases_stays_amber() {
        let v = verdict(&summary(vec![near("Blackbirds", Some(100))]));
        assert_eq!(v.level, VerdictLevel::Amber);
        let mut wiki = near("Blackbirds", Some(100));
        wiki.has_wiki = Some(true);
        assert_eq!(verdict(&summary(vec![wiki])).level, VerdictLevel::Amber);
    }

    #[test]
    fn near_only_is_amber() {
        let v = verdict(&summary(vec![
            near("Blackbirds", None),
            near("Black Bird", None),
        ]));
        assert_eq!(v.level, VerdictLevel::Amber);
        assert_eq!(v.rule, VerdictRule::Near);
        assert_eq!(v.reason, "2 artists use a similar name");
        let v = verdict(&summary(vec![near("Blackbirds", None)]));
        assert_eq!(v.reason, "1 artist uses a similar name");
    }

    #[test]
    fn exact_matches_without_releases_are_amber() {
        let v = verdict(&summary(vec![exact("Blackbird", None, None)]));
        assert_eq!(v.level, VerdictLevel::Amber);
        assert_eq!(v.rule, VerdictRule::Exact);
        assert_eq!(v.reason, "1 artist uses this name");
        let v = verdict(&summary(vec![
            exact("Blackbird", None, None),
            exact("Blackbird", Some(1), None),
        ]));
        assert_eq!(v.reason, "2 artists use this name");
    }

    #[test]
    fn amber_reason_names_exact_and_near_counts() {
        let v = verdict(&summary(vec![
            exact("Blackbird", Some(1), None),
            near("Blackbirds", None),
            near("Black Birds", None),
        ]));
        assert_eq!(v.rule, VerdictRule::Exact);
        assert_eq!(v.reason, "1 artist uses this name and 2 use a similar one");
        let v = verdict(&summary(vec![
            exact("Blackbird", None, None),
            exact("Blackbird", None, None),
            near("Blackbirds", None),
        ]));
        assert_eq!(v.reason, "2 artists use this name and 1 uses a similar one");
    }

    #[test]
    fn nothing_is_green() {
        let v = verdict(&summary(vec![]));
        assert_eq!(v.level, VerdictLevel::Green);
        assert_eq!(v.rule, VerdictRule::None);
        assert_eq!(v.confidence, Confidence::Full);
        assert_eq!(v.reason, "No artist with this name or a close one");
        assert_eq!(v.based_on, [SourceId::MusicBrainz, SourceId::Discogs]);
        assert!(v.unavailable.is_empty());
        assert_eq!(v.deciding_match, None);
    }

    // --- Popularity (SPEC §5.1, ADR-18) ---

    #[test]
    fn listenbrainz_listeners_from_the_threshold_make_an_exact_match_red() {
        // Motörhead's recorded count (fixtures/listenbrainz/popularity-motorhead.json).
        let mut motorhead = with(exact("Motörhead", None, None), lb(185_037));
        motorhead.country = Some("GB".into());
        motorhead.begin_year = Some(1975);
        motorhead.end_year = Some(2015);
        let v = verdict(&summary(vec![motorhead]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(v.deciding_match, Some(0));
        assert_eq!(
            v.reason,
            "Motörhead (GB, 1975–2015) has 185,037 listeners on ListenBrainz"
        );

        let at = with(exact("Blackbird", None, None), lb(1_000));
        assert_eq!(
            verdict(&summary(vec![at])).reason,
            "Blackbird has 1,000 listeners on ListenBrainz"
        );
        let below = with(exact("Blackbird", None, None), lb(999));
        assert_eq!(verdict(&summary(vec![below])).rule, VerdictRule::Exact);
        // The most-heard MusicBrainz "Blackbird" (194) is a small act.
        let small = with(exact("Blackbird", None, None), lb(194));
        assert_eq!(verdict(&summary(vec![small])).level, VerdictLevel::Amber);
    }

    #[test]
    fn deezer_fans_from_the_threshold_make_an_exact_match_red() {
        let v = verdict(&summary(vec![with(
            exact("Di-rect", None, None),
            deezer(17_628),
        )]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(v.reason, "Di-rect has 17,628 fans on Deezer");
        let v = verdict(&summary(vec![with(
            exact("Di-rect", None, None),
            deezer(5_000),
        )]));
        assert_eq!(v.level, VerdictLevel::Red);
        let v = verdict(&summary(vec![with(
            exact("Di-rect", None, None),
            deezer(4_999),
        )]));
        assert_eq!(v.level, VerdictLevel::Amber);
    }

    #[test]
    fn many_small_deezer_pages_are_still_amber() {
        // The six Deezer "Blackbird"s (fixtures/deezer/search-blackbird.json): many matches,
        // none of them known. Numbers decide, not how many pages there are.
        let pages: Vec<Match> = [29, 1_181, 8, 53, 10, 5]
            .into_iter()
            .map(|fans| with(exact("Blackbird", None, None), deezer(fans)))
            .collect();
        let v = verdict(&summary(pages));
        assert_eq!(v.level, VerdictLevel::Amber);
        assert_eq!(v.reason, "6 artists use this name");
    }

    #[test]
    fn spotify_followers_or_popularity_from_the_threshold_make_an_exact_match_red() {
        let m = |followers, popularity| {
            verdict(&summary(vec![with(
                exact("Blackbird", None, None),
                spotify(followers, popularity),
            )]))
        };
        let v = m(Some(25_000), None);
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(v.reason, "Blackbird has 25,000 followers on Spotify");
        assert_eq!(m(Some(24_999), None).level, VerdictLevel::Amber);
        let v = m(None, Some(50));
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(v.reason, "Blackbird has a Spotify popularity of 50");
        assert_eq!(m(Some(24_999), Some(49)).level, VerdictLevel::Amber);
        // Spotify without numbers (a development-mode app, ADR-15): unknown, so amber.
        assert_eq!(m(None, None).rule, VerdictRule::Exact);
        // Followers go before the score in the reason.
        assert_eq!(
            m(Some(30_000), Some(70)).reason,
            "Blackbird has 30,000 followers on Spotify"
        );
    }

    #[test]
    fn lastfm_listeners_from_the_threshold_make_an_exact_match_red() {
        let lastfm_verdict = |listeners| {
            verdict(&summary(vec![with(
                exact("Blackbird", None, None),
                lastfm(listeners),
            )]))
        };
        let v = lastfm_verdict(41_873);
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(v.reason, "Blackbird has 41,873 listeners on Last.fm");
        assert_eq!(lastfm_verdict(20_000).level, VerdictLevel::Red);
        // A count that would be plenty on ListenBrainz is not on Last.fm.
        assert_eq!(lastfm_verdict(19_999).level, VerdictLevel::Amber);
    }

    #[test]
    fn each_number_is_judged_by_its_own_source() {
        // 5,000 would be red for Deezer fans, not for Spotify followers.
        let v = verdict(&summary(vec![with(
            exact("Blackbird", None, None),
            spotify(Some(5_000), None),
        )]));
        assert_eq!(v.level, VerdictLevel::Amber);
        // Numbers in fields a source doesn't fill mean nothing.
        let odd = numbers(
            SourceId::Discogs,
            Some(1_000_000),
            Some(1_000_000),
            Some(100),
        );
        let v = verdict(&summary(vec![with(exact("Blackbird", None, None), odd)]));
        assert_eq!(v.level, VerdictLevel::Amber);
        let odd = numbers(SourceId::Deezer, None, Some(1_000_000), Some(100));
        let v = verdict(&summary(vec![with(exact("Blackbird", None, None), odd)]));
        assert_eq!(v.level, VerdictLevel::Amber);
    }

    #[test]
    fn the_reason_takes_the_first_metric_and_its_highest_number() {
        // ListenBrainz goes before Last.fm, though Last.fm's number is higher.
        let m = with(
            with(exact("Motörhead", None, None), lastfm(1_873_420)),
            lb(185_037),
        );
        assert_eq!(
            verdict(&summary(vec![m])).reason,
            "Motörhead has 185,037 listeners on ListenBrainz"
        );
        // Below its threshold, the next metric decides.
        let m = with(
            with(exact("Blackbird", None, None), lb(194)),
            lastfm(41_873),
        );
        assert_eq!(
            verdict(&summary(vec![m])).reason,
            "Blackbird has 41,873 listeners on Last.fm"
        );
        // Two pages of one source in a match: the highest number.
        let m = with(
            with(exact("Blackbird", None, None), lastfm(20_500)),
            lastfm(41_873),
        );
        assert_eq!(
            verdict(&summary(vec![m])).reason,
            "Blackbird has 41,873 listeners on Last.fm"
        );
    }

    #[test]
    fn releases_and_wiki_go_before_popularity() {
        let m = with(exact("Motörhead", Some(120), Some(true)), lb(185_037));
        let v = verdict(&summary(vec![m]));
        assert_eq!(v.rule, VerdictRule::Releases);
        assert_eq!(v.reason, "Motörhead has 120 releases");
        let m = with(exact("Motörhead", Some(2), Some(true)), lb(185_037));
        assert_eq!(verdict(&summary(vec![m])).rule, VerdictRule::Wiki);
        // Too few releases and no wiki page: popularity decides.
        let m = with(exact("Lady Blackbird", Some(2), Some(false)), lb(1_622));
        let v = verdict(&summary(vec![m]));
        assert_eq!(v.rule, VerdictRule::Popularity);
        assert_eq!(
            v.reason,
            "Lady Blackbird has 1,622 listeners on ListenBrainz"
        );
    }

    #[test]
    fn small_numbers_never_undo_releases_or_a_wiki_page() {
        let m = with(exact("Blackbird", Some(12), None), lb(2));
        assert_eq!(verdict(&summary(vec![m])).rule, VerdictRule::Releases);
        let m = with(exact("Blackbird", None, Some(true)), deezer(5));
        assert_eq!(verdict(&summary(vec![m])).rule, VerdictRule::Wiki);
    }

    #[test]
    fn a_popular_near_match_stays_amber() {
        let metalica = with(with(near("Metalica", None), deezer(8_199_028)), lb(500_000));
        let v = verdict(&summary(vec![metalica]));
        assert_eq!(v.level, VerdictLevel::Amber);
        assert_eq!(v.rule, VerdictRule::Near);
    }

    #[test]
    fn the_deciding_metric_is_the_one_in_the_reason() {
        let metric = |m: Match| verdict(&summary(vec![m])).deciding_metric;
        let blackbird = || exact("Blackbird", None, None);
        assert_eq!(
            metric(with(blackbird(), lb(1_622))),
            Some(PopularityMetric::ListenBrainzListeners)
        );
        assert_eq!(
            metric(with(blackbird(), deezer(17_628))),
            Some(PopularityMetric::DeezerFans)
        );
        assert_eq!(
            metric(with(blackbird(), spotify(Some(30_000), Some(70)))),
            Some(PopularityMetric::SpotifyFollowers)
        );
        assert_eq!(
            metric(with(blackbird(), spotify(None, Some(50)))),
            Some(PopularityMetric::SpotifyPopularity)
        );
        // ListenBrainz below its threshold: Last.fm decides.
        assert_eq!(
            metric(with(with(blackbird(), lb(194)), lastfm(41_873))),
            Some(PopularityMetric::LastFmListeners)
        );
    }

    #[test]
    fn the_deciding_metric_is_none_for_other_rules() {
        let metric = |m: Vec<Match>| verdict(&summary(m)).deciding_metric;
        // Releases and a wiki page go before a number high enough to decide.
        assert_eq!(
            metric(vec![with(exact("Motörhead", Some(120), None), lb(185_037))]),
            None
        );
        assert_eq!(
            metric(vec![with(
                exact("Motörhead", None, Some(true)),
                lb(185_037)
            )]),
            None
        );
        // Amber with numbers under the thresholds, a popular near match, and green.
        assert_eq!(
            metric(vec![with(exact("Blackbird", None, None), deezer(1_181))]),
            None
        );
        assert_eq!(
            metric(vec![with(near("Metalica", None), deezer(8_199_028))]),
            None
        );
        assert_eq!(metric(vec![]), None);
    }

    #[test]
    fn the_deciding_match_can_be_a_popular_one_after_others() {
        let v = verdict(&summary(vec![
            exact("Blackbird", Some(2), None),
            with(exact("Blackbird", None, None), deezer(17_000)),
        ]));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.deciding_match, Some(1));
        assert_eq!(v.reason, "Blackbird has 17,000 fans on Deezer");
    }

    #[test]
    fn thousands_get_commas() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(185_037), "185,037");
        assert_eq!(thousands(1_124_498), "1,124,498");
        assert_eq!(thousands(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn thresholds_are_the_documented_ones() {
        // SPEC §5.1 and ADR-18 name these numbers: change them together.
        let thresholds: Vec<_> = PopularityMetric::ALL
            .iter()
            .map(|m| (*m, m.red_min()))
            .collect();
        assert_eq!(
            thresholds,
            [
                (PopularityMetric::ListenBrainzListeners, 1_000),
                (PopularityMetric::SpotifyFollowers, 25_000),
                (PopularityMetric::DeezerFans, 5_000),
                (PopularityMetric::LastFmListeners, 20_000),
                (PopularityMetric::SpotifyPopularity, 50),
            ]
        );
    }

    // --- Confidence (SPEC §5.2) ---

    #[test]
    fn an_optional_source_that_is_not_configured_does_not_lower_confidence() {
        let sources = vec![
            available(SourceId::MusicBrainz),
            available(SourceId::Discogs),
            not_configured(SourceId::Spotify),
            not_configured(SourceId::LastFm),
            not_configured(SourceId::Deezer),
        ];
        let v = verdict(&with_sources(sources.clone(), vec![]));
        assert_eq!(v.confidence, Confidence::Full);
        assert_eq!(v.rule, VerdictRule::None);
        assert_eq!(v.reason, "No artist with this name or a close one");
        assert_eq!(v.based_on, [SourceId::MusicBrainz, SourceId::Discogs]);
        assert!(v.unavailable.is_empty());
        let v = verdict(&with_sources(
            sources,
            vec![exact("Blackbird", Some(12), None)],
        ));
        assert_eq!(v.confidence, Confidence::Full);
    }

    #[test]
    fn an_optional_source_that_fails_lowers_confidence() {
        let v = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                unavailable(SourceId::Spotify),
                not_configured(SourceId::LastFm),
            ],
            vec![],
        ));
        assert_eq!(v.confidence, Confidence::Partial);
        assert_eq!(v.unavailable, [SourceId::Spotify]);
        assert_eq!(
            v.reason,
            "No match on MusicBrainz; Spotify could not be checked"
        );
    }

    #[test]
    fn a_required_source_that_is_not_configured_lowers_confidence() {
        let v = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                not_configured(SourceId::Discogs),
            ],
            vec![],
        ));
        assert_eq!(v.confidence, Confidence::Partial);
        assert_eq!(v.unavailable, [SourceId::Discogs]);
    }

    #[test]
    fn deezer_off_is_left_out_but_deezer_failing_lowers_confidence() {
        // Off (ADR-20): not configured, like Spotify and Last.fm without credentials.
        let off = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                available(SourceId::Discogs),
                not_configured(SourceId::Deezer),
            ],
            vec![],
        ));
        assert_eq!(off.confidence, Confidence::Full);
        assert_eq!(off.based_on, [SourceId::MusicBrainz, SourceId::Discogs]);
        assert!(off.unavailable.is_empty());
        // On and failing: partial, as before.
        let failing = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                available(SourceId::Discogs),
                unavailable(SourceId::Deezer),
            ],
            vec![],
        ));
        assert_eq!(failing.confidence, Confidence::Partial);
        assert_eq!(failing.unavailable, [SourceId::Deezer]);
    }

    #[test]
    fn only_unconfigured_optional_sources_is_no_sources() {
        let v = verdict(&with_sources(
            vec![
                not_configured(SourceId::Spotify),
                not_configured(SourceId::LastFm),
            ],
            vec![],
        ));
        assert_eq!(v.confidence, Confidence::None);
        assert_eq!(v.rule, VerdictRule::NoSources);
        assert_eq!(v.reason, "No source could be checked");
    }

    #[test]
    fn a_missing_source_makes_confidence_partial() {
        let v = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                unavailable(SourceId::Discogs),
            ],
            vec![exact("Blackbird", Some(12), None)],
        ));
        assert_eq!(v.level, VerdictLevel::Red);
        assert_eq!(v.confidence, Confidence::Partial);
        assert_eq!(v.based_on, [SourceId::MusicBrainz]);
        assert_eq!(v.unavailable, [SourceId::Discogs]);
        // Only green has to name the missing source in its reason.
        assert_eq!(v.reason, "Blackbird has 12 releases");
    }

    #[test]
    fn green_with_a_missing_source_says_so() {
        let v = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                unavailable(SourceId::Discogs),
            ],
            vec![],
        ));
        assert_eq!(v.level, VerdictLevel::Green);
        assert_eq!(v.rule, VerdictRule::None);
        assert_eq!(v.confidence, Confidence::Partial);
        assert_eq!(
            v.reason,
            "No match on MusicBrainz; Discogs could not be checked"
        );
        let v = verdict(&with_sources(
            vec![
                unavailable(SourceId::MusicBrainz),
                available(SourceId::Discogs),
            ],
            vec![],
        ));
        assert_eq!(
            v.reason,
            "No match on Discogs; MusicBrainz could not be checked"
        );
    }

    #[test]
    fn all_sources_unavailable_has_no_confidence() {
        let v = verdict(&with_sources(
            vec![
                unavailable(SourceId::MusicBrainz),
                unavailable(SourceId::Discogs),
            ],
            vec![],
        ));
        assert_eq!(v.level, VerdictLevel::Green);
        assert_eq!(v.rule, VerdictRule::NoSources);
        assert_eq!(v.confidence, Confidence::None);
        assert!(v.based_on.is_empty());
        assert_eq!(v.unavailable, [SourceId::MusicBrainz, SourceId::Discogs]);
        assert_eq!(v.reason, "MusicBrainz and Discogs could not be checked");
    }

    #[test]
    fn no_sources_at_all_has_no_confidence() {
        let v = verdict(&with_sources(vec![], vec![]));
        assert_eq!(v.rule, VerdictRule::NoSources);
        assert_eq!(v.confidence, Confidence::None);
        assert_eq!(v.reason, "No source could be checked");
    }

    // --- Reason formatting ---

    #[test]
    fn red_reason_shows_country_and_years_when_known() {
        let cases = [
            (
                Some("GB"),
                Some(1998),
                None,
                "Blackbird (GB, 1998–) has 12 releases",
            ),
            (
                Some("US"),
                Some(1990),
                Some(2001),
                "Blackbird (US, 1990–2001) has 12 releases",
            ),
            (Some("GB"), None, None, "Blackbird (GB) has 12 releases"),
            (None, Some(1998), None, "Blackbird (1998–) has 12 releases"),
            (None, None, Some(2001), "Blackbird (–2001) has 12 releases"),
            (
                Some("GB"),
                None,
                Some(2001),
                "Blackbird (GB, –2001) has 12 releases",
            ),
            (None, None, None, "Blackbird has 12 releases"),
        ];
        for (country, begin, end, reason) in cases {
            let mut b = exact("Blackbird", Some(12), None);
            b.country = country.map(Into::into);
            b.begin_year = begin;
            b.end_year = end;
            assert_eq!(verdict(&summary(vec![b])).reason, reason);
        }
    }

    #[test]
    fn source_lists_join_with_commas_and_and() {
        assert_eq!(join(&[], "and"), "");
        assert_eq!(join(&["A"], "and"), "A");
        assert_eq!(join(&["A", "B"], "or"), "A or B");
        assert_eq!(join(&["A", "B", "C"], "and"), "A, B and C");
    }

    // --- Serde ---

    #[test]
    fn verdict_json_shape() {
        let mut b = exact("Blackbird", Some(12), None);
        b.country = Some("GB".into());
        b.begin_year = Some(1998);
        let v = verdict(&with_sources(
            vec![
                available(SourceId::MusicBrainz),
                unavailable(SourceId::Discogs),
            ],
            vec![b],
        ));
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            json!({
                "level": "red",
                "rule": "releases",
                "reason": "Blackbird (GB, 1998–) has 12 releases",
                "confidence": "partial",
                "based_on": ["musicbrainz"],
                "unavailable": ["discogs"],
                "deciding_match": 0,
                "deciding_metric": null,
            })
        );
        assert_eq!(
            serde_json::from_value::<Verdict>(serde_json::to_value(&v).unwrap()).unwrap(),
            v
        );
    }

    #[test]
    fn enums_serialize_in_lowercase() {
        for (level, s) in [
            (VerdictLevel::Green, "green"),
            (VerdictLevel::Amber, "amber"),
            (VerdictLevel::Red, "red"),
        ] {
            assert_eq!(serde_json::to_value(level).unwrap(), json!(s));
        }
        for (c, s) in [
            (Confidence::Full, "full"),
            (Confidence::Partial, "partial"),
            (Confidence::None, "none"),
        ] {
            assert_eq!(serde_json::to_value(c).unwrap(), json!(s));
        }
        for (r, s) in [
            (VerdictRule::Releases, "releases"),
            (VerdictRule::Wiki, "wiki"),
            (VerdictRule::Popularity, "popularity"),
            (VerdictRule::Exact, "exact"),
            (VerdictRule::Near, "near"),
            (VerdictRule::None, "none"),
            (VerdictRule::NoSources, "no_sources"),
        ] {
            assert_eq!(serde_json::to_value(r).unwrap(), json!(s));
        }
        for (m, s) in [
            (
                PopularityMetric::ListenBrainzListeners,
                "listenbrainz_listeners",
            ),
            (PopularityMetric::SpotifyFollowers, "spotify_followers"),
            (PopularityMetric::DeezerFans, "deezer_fans"),
            (PopularityMetric::LastFmListeners, "lastfm_listeners"),
            (PopularityMetric::SpotifyPopularity, "spotify_popularity"),
        ] {
            assert_eq!(serde_json::to_value(m).unwrap(), json!(s));
            assert_eq!(
                serde_json::from_value::<PopularityMetric>(json!(s)).unwrap(),
                m
            );
        }
    }

    #[test]
    fn a_popularity_verdict_names_its_metric_in_json() {
        let v = verdict(&summary(vec![with(
            exact("Motörhead", None, None),
            deezer(1_124_498),
        )]));
        let value = serde_json::to_value(&v).unwrap();
        assert_eq!(value["deciding_match"], json!(0));
        assert_eq!(value["deciding_metric"], json!("deezer_fans"));
    }

    // --- Properties ---

    /// A candidate of any source with any (or no) popularity numbers.
    fn any_candidate() -> impl Strategy<Value = Candidate> {
        (
            0..SourceId::ALL.len(),
            proptest::option::of(0u64..2_000_000),
            proptest::option::of(0u64..2_000_000),
            proptest::option::of(0u8..=100),
        )
            .prop_map(|(i, followers, listeners, popularity)| {
                numbers(SourceId::ALL[i], followers, listeners, popularity)
            })
    }

    /// A match of either class with any release count, wiki flag and candidates.
    fn any_match() -> impl Strategy<Value = Match> {
        (
            any::<bool>(),
            proptest::option::of(0u32..6),
            proptest::option::of(any::<bool>()),
            proptest::collection::vec(any_candidate(), 0..4),
        )
            .prop_map(|(is_exact, releases, wiki, candidates)| {
                let class = if is_exact {
                    MatchClass::Exact
                } else {
                    MatchClass::Near
                };
                let start = Match {
                    release_count: releases,
                    has_wiki: wiki,
                    ..m(class, "Blackbird")
                };
                candidates.into_iter().fold(start, with)
            })
    }

    /// The same matches with every popularity number unknown.
    fn without_numbers(matches: &[Match]) -> Vec<Match> {
        matches
            .iter()
            .map(|m| {
                let mut m = m.clone();
                m.followers = None;
                m.listeners = None;
                m.popularity = None;
                for c in &mut m.candidates {
                    c.followers = None;
                    c.listeners = None;
                    c.popularity = None;
                }
                m
            })
            .collect()
    }

    proptest! {
        #[test]
        fn popularity_numbers_never_make_a_verdict_greener(
            matches in proptest::collection::vec(any_match(), 0..5),
        ) {
            let with_numbers = verdict(&summary(matches.clone()));
            let without = verdict(&summary(without_numbers(&matches)));
            prop_assert!(with_numbers.level >= without.level);
            prop_assert_eq!(with_numbers.confidence, without.confidence);
            // Only a red verdict can change: amber and green don't look at numbers.
            if with_numbers.level != VerdictLevel::Red {
                prop_assert_eq!(&with_numbers, &without);
            }
        }

        #[test]
        fn an_unconfigured_optional_source_changes_nothing(
            matches in proptest::collection::vec(any_match(), 0..5),
            spotify in any::<bool>(),
            mb_available in any::<bool>(),
        ) {
            let mb = if mb_available {
                available(SourceId::MusicBrainz)
            } else {
                unavailable(SourceId::MusicBrainz)
            };
            let base = vec![mb, available(SourceId::Deezer)];
            let optional = if spotify { SourceId::Spotify } else { SourceId::LastFm };
            let mut extra = base.clone();
            extra.push(not_configured(optional));
            prop_assert_eq!(
                verdict(&with_sources(extra, matches.clone())),
                verdict(&with_sources(base, matches))
            );
        }
    }
}
