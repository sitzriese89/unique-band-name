//! The traffic-light verdict (SPEC §5.1, §5.2, ADR-5): green, amber or red for a
//! [`MatchSummary`], with a one-line reason and how confident it is.

use serde::{Deserialize, Serialize};

use crate::matching::{Match, MatchClass, MatchSummary};
use crate::source::SourceId;

/// An exact match with at least this many releases makes the verdict red (SPEC §5.1).
pub const RED_MIN_RELEASES: u32 = 3;

/// The traffic light (SPEC §5.1). JSON: `"green"`, `"amber"`, `"red"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictLevel {
    /// Likely free: no exact or near match.
    Green,
    /// Used by small acts: an exact or near match, none of them a known band.
    Amber,
    /// Taken by a known band: an exact match with enough releases or a wiki page.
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
    /// Every source answered.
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
///   "deciding_match": 0 }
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
    /// The sources that didn't answer, in summary order. Their reasons are in the summary.
    pub unavailable: Vec<SourceId>,
    /// For a red verdict, the index in [`MatchSummary::matches`] of the match that decided it.
    pub deciding_match: Option<usize>,
}

/// Computes the verdict for a summary (SPEC §5.1, §5.2).
///
/// - **Red** if an exact match has at least [`RED_MIN_RELEASES`] releases or a
///   Wikipedia/Wikidata page. The deciding match is the first such one in summary order.
/// - **Amber** if there is any exact or near match.
/// - **Green** otherwise.
///
/// Confidence is full when every source answered, partial when some didn't, and none when no
/// source answered (the level is then green with rule [`VerdictRule::NoSources`]). A green
/// reason names the sources that couldn't be checked.
pub fn verdict(summary: &MatchSummary) -> Verdict {
    let mut based_on = Vec::new();
    let mut unavailable = Vec::new();
    for s in &summary.sources {
        if s.is_available() {
            based_on.push(s.source);
        } else {
            unavailable.push(s.source);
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
        .find_map(|(i, m)| red_rule(m).map(|rule| (i, m, rule)));

    let (level, rule, reason, deciding_match) = if let Some((i, m, rule)) = red {
        let fact = match rule {
            VerdictRule::Releases => {
                format!("has {} releases", m.release_count.unwrap_or_default())
            }
            _ => "has a Wikipedia page".to_owned(),
        };
        let reason = format!("{} {fact}", describe(m));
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
    }
}

/// Which red rule an exact match meets, if any. Releases go first: they make the better reason.
fn red_rule(m: &Match) -> Option<VerdictRule> {
    if m.release_count.is_some_and(|n| n >= RED_MIN_RELEASES) {
        Some(VerdictRule::Releases)
    } else if m.has_wiki == Some(true) {
        Some(VerdictRule::Wiki)
    } else {
        None
    }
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
    use crate::source::UnavailableReason;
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
            candidates: vec![],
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

    // --- Confidence (SPEC §5.2) ---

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
            (VerdictRule::Exact, "exact"),
            (VerdictRule::Near, "near"),
            (VerdictRule::None, "none"),
            (VerdictRule::NoSources, "no_sources"),
        ] {
            assert_eq!(serde_json::to_value(r).unwrap(), json!(s));
        }
    }
}
