//! Match classification and counts (SPEC §4.2, §4.3): which candidates are exact or near
//! matches for a name, deduplicated across sources, with counts per source and overall.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::name::{NormalizedName, normalize};
use crate::source::{ArtistKind, Candidate, SourceId, SourceOutcome, UnavailableReason};

/// How close a candidate's name is to the query (SPEC §4.2). Ordered best first, so
/// `Exact < Near < Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchClass {
    /// Same normalized key.
    Exact,
    /// Not exact, but the compact keys are equal or a typo or two apart.
    Near,
    /// Anything else. Never part of a [`MatchSummary`].
    Other,
}

/// Compact keys shorter than this many characters are "short" (SPEC §4.2).
pub const SHORT_NAME_CHARS: usize = 5;

/// Compact keys with at least this many characters are "long" (SPEC §4.2).
pub const LONG_NAME_CHARS: usize = 10;

/// The most typos ([`typo_distance`]) between compact keys for a near match.
pub const NEAR_MAX_TYPOS: usize = 1;

/// The most typos for a near match when the shorter compact key is long.
pub const LONG_NEAR_MAX_TYPOS: usize = 2;

/// The most typos for a near match when the shorter compact key is short. `0`: short names
/// are near only when they differ in spaces alone, so `Muse` doesn't match `Mute`.
pub const SHORT_NEAR_MAX_TYPOS: usize = 0;

/// Classifies a candidate's name against the query (SPEC §4.2).
///
/// - **Exact**: the normalized keys are equal.
/// - **Near**: not exact, and the compact keys are at most [`NEAR_MAX_TYPOS`] typos apart
///   ([`typo_distance`]). The limit depends on the shorter compact key, in characters: under
///   [`SHORT_NAME_CHARS`] it is [`SHORT_NEAR_MAX_TYPOS`], so short names are near only when
///   they differ in spaces (`ABBA` / `AB BA`), not by a letter (`Muse` / `Mute`); from
///   [`LONG_NAME_CHARS`] it is [`LONG_NEAR_MAX_TYPOS`].
/// - **Other**: everything else.
///
/// Judging the length on the shorter key makes the result the same whichever name is the
/// query.
pub fn classify(query: &NormalizedName, candidate: &NormalizedName) -> MatchClass {
    if query.key() == candidate.key() {
        return MatchClass::Exact;
    }
    let (a, b) = (query.compact(), candidate.compact());
    let shorter = a.chars().count().min(b.chars().count());
    let limit = if shorter < SHORT_NAME_CHARS {
        SHORT_NEAR_MAX_TYPOS
    } else if shorter < LONG_NAME_CHARS {
        NEAR_MAX_TYPOS
    } else {
        LONG_NEAR_MAX_TYPOS
    };
    if typo_distance(a, b) <= limit {
        MatchClass::Near
    } else {
        MatchClass::Other
    }
}

/// The number of typos between two strings, counted in characters (SPEC §4.2).
///
/// One typo is a character added or missing, two neighbouring characters swapped, or a
/// character replaced by a similar one ([`similar`]). Replacing a character by an unrelated
/// one counts as two: `Motörhead` / `Motörheads` is one typo, `Motörhead` / `Rotorhead` two.
///
/// This is the optimal string alignment distance (restricted Damerau-Levenshtein: no
/// character is edited twice) with that weight for replacements. Symmetric, and `0` only for
/// equal strings.
pub fn typo_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    // Rows `i - 2`, `i - 1` and `i` of the table: `row[j]` is the distance between the first
    // `i` characters of `a` and the first `j` of `b`.
    let mut before: Vec<usize> = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current: Vec<usize> = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let (x, y) = (a[i - 1], b[j - 1]);
            let replace = if x == y {
                0
            } else if similar(x, y) {
                1
            } else {
                2
            };
            let mut distance = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + replace);
            if i > 1 && j > 1 && x == b[j - 2] && a[i - 2] == y {
                distance = distance.min(before[j - 2] + 1);
            }
            current[j] = distance;
        }
        std::mem::swap(&mut before, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Whether replacing one of two different characters by the other is a single typo: both
/// vowels (`y` included), both of `c`, `k`, `q`, or both of `s`, `z`.
fn similar(x: char, y: char) -> bool {
    const GROUPS: [&str; 3] = ["aeiouy", "ckq", "sz"];
    GROUPS
        .iter()
        .any(|group| group.contains(x) && group.contains(y))
}

/// A number of exact and of near matches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCounts {
    pub exact: u32,
    pub near: u32,
}

impl MatchCounts {
    fn add(&mut self, class: MatchClass) {
        match class {
            MatchClass::Exact => self.exact += 1,
            MatchClass::Near => self.near += 1,
            MatchClass::Other => {}
        }
    }
}

/// What one source contributed to a summary: its counts, or why it couldn't answer.
///
/// JSON: `{"source": "musicbrainz", "status": "available", "exact": 1, "near": 2}` or
/// `{"source": "discogs", "status": "unavailable", "reason": "timeout", "message": "…"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceSummary {
    pub source: SourceId,
    #[serde(flatten)]
    pub status: SourceStatus,
}

impl SourceSummary {
    /// Whether the source answered. The verdict is based only on sources that did (SPEC §5.2).
    pub fn is_available(&self) -> bool {
        matches!(self.status, SourceStatus::Available { .. })
    }
}

/// Whether a source answered, with its counts, or why not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SourceStatus {
    /// The source answered. Counts are of this source's own candidates, by their own class,
    /// each source artist once.
    Available {
        #[serde(flatten)]
        counts: MatchCounts,
    },
    /// The source couldn't answer, as its [`SourceOutcome::Unavailable`] said.
    Unavailable {
        reason: UnavailableReason,
        message: String,
    },
}

/// One artist that matches the query: the candidates of one or more sources that are the same
/// artist (SPEC §4.3), with their facts merged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Match {
    /// The best class among the candidates: exact if any candidate is exact. Never `Other`.
    pub class: MatchClass,
    /// The name of the first exact candidate, else of the first candidate.
    pub name: String,
    /// The sources the artist was found in, in the order the outcomes were given, each once.
    pub sources: Vec<SourceId>,
    /// The first candidate's value that is known, in candidate order.
    pub kind: Option<ArtistKind>,
    /// As `kind`.
    pub country: Option<String>,
    /// As `kind`.
    pub begin_year: Option<i32>,
    /// As `kind`.
    pub end_year: Option<i32>,
    /// The highest release count any candidate reports.
    pub release_count: Option<u32>,
    /// `true` if any candidate has a Wikipedia/Wikidata page, `false` if none has and at
    /// least one source said so, `None` if no source knows.
    pub has_wiki: Option<bool>,
    /// The highest follower or fan count any candidate reports (Spotify followers, Deezer
    /// fans). `None` when no candidate has one: unknown, never zero. The numbers of each source
    /// are on its candidates; the verdict reads those, since sources don't count alike.
    #[serde(default)]
    pub followers: Option<u64>,
    /// The highest listener count any candidate reports (ListenBrainz on a MusicBrainz
    /// candidate, Last.fm). As `followers`.
    #[serde(default)]
    pub listeners: Option<u64>,
    /// The highest popularity score (0 to 100) any candidate reports (Spotify). As `followers`.
    #[serde(default)]
    pub popularity: Option<u8>,
    /// The candidates as the sources returned them (with their URLs and links), in the order
    /// the outcomes were given. At most one per source artist.
    pub candidates: Vec<Candidate>,
}

/// The exact and near matches for a name across all sources (SPEC §4.3). Built by
/// [`summarize`]; the verdict is computed from it and the API returns it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchSummary {
    /// One entry per outcome, in the order given, available or not.
    pub sources: Vec<SourceSummary>,
    /// Matches over all sources, each artist once (a linked artist in two sources counts once).
    pub counts: MatchCounts,
    /// Exact first, then by release count (highest first, unknown last), then by name.
    pub matches: Vec<Match>,
}

/// Classifies every candidate of every available source against `query`, drops the `Other`s,
/// deduplicates and counts (SPEC §4.3).
///
/// Pass each source once. Deduplication:
/// - Within a source, candidates with the same `source_id` are one artist; the first is kept.
/// - Across sources, a candidate whose `links` name another kept candidate (by source and
///   source ID) is the same artist as that one, whichever side carries the link. This is
///   transitive. Candidates classified `Other` are dropped before this, so they never join a
///   match.
pub fn summarize(query: &NormalizedName, outcomes: &[(SourceId, SourceOutcome)]) -> MatchSummary {
    // The kept candidates, in input order, with their class.
    let mut kept: Vec<(&Candidate, MatchClass)> = Vec::new();
    let mut index: HashMap<(SourceId, &str), usize> = HashMap::new();
    let mut sources = Vec::with_capacity(outcomes.len());

    for (source, outcome) in outcomes {
        let status = match outcome {
            SourceOutcome::Unavailable { reason, message } => SourceStatus::Unavailable {
                reason: *reason,
                message: message.clone(),
            },
            SourceOutcome::Available { candidates } => {
                let mut counts = MatchCounts::default();
                for candidate in candidates {
                    let class = normalize(&candidate.name)
                        .map_or(MatchClass::Other, |name| classify(query, &name));
                    if class == MatchClass::Other {
                        continue;
                    }
                    let id = (candidate.source, candidate.source_id.as_str());
                    if index.contains_key(&id) {
                        continue;
                    }
                    index.insert(id, kept.len());
                    kept.push((candidate, class));
                    counts.add(class);
                }
                SourceStatus::Available { counts }
            }
        };
        sources.push(SourceSummary {
            source: *source,
            status,
        });
    }

    // Group linked candidates (union-find over `kept`).
    let mut parent: Vec<usize> = (0..kept.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (i, (candidate, _)) in kept.iter().enumerate() {
        for link in &candidate.links {
            if let Some(&j) = index.get(&(link.source, link.source_id.as_str())) {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                // The earlier candidate stays the root, so groups keep input order.
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of_root: HashMap<usize, usize> = HashMap::new();
    for i in 0..kept.len() {
        let r = root(&mut parent, i);
        let g = *group_of_root.entry(r).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(i);
    }

    let mut matches: Vec<Match> = groups
        .iter()
        .map(|members| merge(members.iter().map(|&i| kept[i])))
        .collect();
    matches.sort_by(|a, b| {
        a.class
            .cmp(&b.class)
            .then_with(|| b.release_count.cmp(&a.release_count))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| {
                let id = |m: &Match| (m.candidates[0].source, m.candidates[0].source_id.clone());
                id(a).cmp(&id(b))
            })
    });

    let mut counts = MatchCounts::default();
    for m in &matches {
        counts.add(m.class);
    }
    MatchSummary {
        sources,
        counts,
        matches,
    }
}

/// Merges the candidates of one artist, in input order, into a [`Match`].
fn merge<'a>(members: impl Iterator<Item = (&'a Candidate, MatchClass)>) -> Match {
    let members: Vec<_> = members.collect();
    let class = members
        .iter()
        .map(|&(_, class)| class)
        .min()
        .expect("a group has a member");
    let name = members
        .iter()
        .find(|&&(_, c)| c == class)
        .map(|(candidate, _)| candidate.name.clone())
        .expect("the best class is some member's");
    let candidates: Vec<Candidate> = members.iter().map(|&(c, _)| c.clone()).collect();
    let mut sources = Vec::new();
    for c in &candidates {
        if !sources.contains(&c.source) {
            sources.push(c.source);
        }
    }
    // `true > false`, and `None` only when no candidate knows.
    let has_wiki = candidates.iter().filter_map(|c| c.has_wiki).max();
    Match {
        class,
        name,
        sources,
        kind: candidates.iter().find_map(|c| c.kind),
        country: candidates.iter().find_map(|c| c.country.clone()),
        begin_year: candidates.iter().find_map(|c| c.begin_year),
        end_year: candidates.iter().find_map(|c| c.end_year),
        release_count: candidates.iter().filter_map(|c| c.release_count).max(),
        has_wiki,
        followers: candidates.iter().filter_map(|c| c.followers).max(),
        listeners: candidates.iter().filter_map(|c| c.listeners).max(),
        popularity: candidates.iter().filter_map(|c| c.popularity).max(),
        candidates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::SourceLink;
    use proptest::prelude::*;
    use serde_json::json;

    fn n(name: &str) -> NormalizedName {
        normalize(name).unwrap_or_else(|| panic!("{name:?} should normalize"))
    }

    fn class(query: &str, candidate: &str) -> MatchClass {
        classify(&n(query), &n(candidate))
    }

    fn candidate(source: SourceId, id: &str, name: &str) -> Candidate {
        Candidate {
            source,
            source_id: id.into(),
            name: name.into(),
            url: format!("https://example.org/{source}/{id}"),
            kind: None,
            country: None,
            begin_year: None,
            end_year: None,
            release_count: None,
            has_wiki: None,
            followers: None,
            popularity: None,
            listeners: None,
            links: vec![],
        }
    }

    fn mb(id: &str, name: &str) -> Candidate {
        candidate(SourceId::MusicBrainz, id, name)
    }

    fn dc(id: &str, name: &str) -> Candidate {
        candidate(SourceId::Discogs, id, name)
    }

    fn link(mut c: Candidate, source: SourceId, id: &str) -> Candidate {
        c.links.push(SourceLink {
            source,
            source_id: id.into(),
        });
        c
    }

    fn releases(mut c: Candidate, count: u32) -> Candidate {
        c.release_count = Some(count);
        c
    }

    fn available(candidates: Vec<Candidate>) -> SourceOutcome {
        SourceOutcome::Available { candidates }
    }

    fn summary(query: &str, outcomes: Vec<(SourceId, SourceOutcome)>) -> MatchSummary {
        summarize(&n(query), &outcomes)
    }

    fn counts(exact: u32, near: u32) -> MatchCounts {
        MatchCounts { exact, near }
    }

    fn source_counts(s: &MatchSummary, source: SourceId) -> MatchCounts {
        match &s
            .sources
            .iter()
            .find(|x| x.source == source)
            .unwrap()
            .status
        {
            SourceStatus::Available { counts } => *counts,
            other => panic!("{source} is {other:?}"),
        }
    }

    fn names(s: &MatchSummary) -> Vec<&str> {
        s.matches.iter().map(|m| m.name.as_str()).collect()
    }

    // --- classify ---

    #[test]
    fn same_key_is_exact() {
        assert_eq!(class("Blackbird", "Blackbird"), MatchClass::Exact);
        assert_eq!(class("The Beatles", "Beatles"), MatchClass::Exact);
        assert_eq!(class("Beatles", "The Beatles"), MatchClass::Exact);
        assert_eq!(class("Motörhead", "MOTORHEAD"), MatchClass::Exact);
    }

    #[test]
    fn equal_compact_keys_are_near() {
        assert_eq!(class("Blackbird", "Black Bird"), MatchClass::Near);
        assert_eq!(class("Black Bird", "Blackbird"), MatchClass::Near);
        // Punctuation goes before the keys are made, so this one is even exact.
        assert_eq!(class("Blackbird", "Black-bird"), MatchClass::Exact);
    }

    #[test]
    fn one_typo_is_near() {
        // A letter added or missing.
        assert_eq!(class("Blackbird", "Blackbirds"), MatchClass::Near);
        assert_eq!(class("Blackbird", "Black Birds"), MatchClass::Near);
        assert_eq!(class("Motörhead", "Motörheads"), MatchClass::Near);
        assert_eq!(class("Motörhead", "Motorheadz"), MatchClass::Near);
        assert_eq!(class("Metallica", "Metalica"), MatchClass::Near);
        assert_eq!(class("Weezer", "Weezers"), MatchClass::Near);
        // Two neighbouring letters swapped.
        assert_eq!(class("Coldplay", "Coldpaly"), MatchClass::Near);
        assert_eq!(class("Nickelback", "Nickleback"), MatchClass::Near);
        // A letter replaced by a similar one: vowels (with y), c/k/q, s/z.
        assert_eq!(class("Weezer", "Weazer"), MatchClass::Near);
        assert_eq!(class("Blackbird", "Blackbyrd"), MatchClass::Near);
        assert_eq!(class("Metallica", "Metallika"), MatchClass::Near);
        assert_eq!(class("Kraftwerk", "Craftwerk"), MatchClass::Near);
        assert_eq!(class("Iraq", "Irak"), MatchClass::Other, "short");
        assert_eq!(class("Motörheads", "Motörheadz"), MatchClass::Near);
    }

    #[test]
    fn an_unrelated_replacement_counts_as_two_typos() {
        assert_eq!(class("Motörhead", "DoorHead"), MatchClass::Other);
        assert_eq!(class("Motörhead", "MOTORHELL"), MatchClass::Other);
        assert_eq!(class("Motörhead", "Rotorhead"), MatchClass::Other);
        assert_eq!(class("Weezer", "Geezer"), MatchClass::Other);
        assert_eq!(class("Oasis", "Basis"), MatchClass::Other);
        assert_eq!(class("Slayer", "Player"), MatchClass::Other);
        assert_eq!(class("Muses", "Mutes"), MatchClass::Other);
        assert_eq!(class("Coldplay", "Roleplay"), MatchClass::Other);
        assert_eq!(class("Coldplay", "Cosplay"), MatchClass::Other);
    }

    #[test]
    fn two_typos_are_near_only_from_ten_characters() {
        // `blackbird` has 9 characters: one typo at most.
        assert_eq!(class("Blackbird", "Blakbirds"), MatchClass::Other);
        assert_eq!(class("Blackbird", "Blackbeard"), MatchClass::Other);
        // `nickelback` has 10: two typos.
        assert_eq!(class("Nickelback", "Nicklebacks"), MatchClass::Near);
        assert_eq!(
            class("Smashing Pumpkins", "Smashin Pumpkin"),
            MatchClass::Near
        );
        assert_eq!(class("Arctic Monkeys", "Artic Monkey"), MatchClass::Near);
        // Judged on the shorter key, so the same whichever is the query.
        assert_eq!(class("Blackbirds", "Blakbird"), MatchClass::Other);
        assert_eq!(class("Blakbird", "Blackbirds"), MatchClass::Other);
    }

    #[test]
    fn three_typos_are_other() {
        assert_eq!(
            class("Smashing Pumpkins", "Smashin Pumpkn"),
            MatchClass::Other
        );
        assert_eq!(class("Blackbird", "Bluebird"), MatchClass::Other);
    }

    #[test]
    fn short_names_need_equal_compact_keys() {
        assert_eq!(class("Muse", "Mute"), MatchClass::Other);
        assert_eq!(class("Muse", "Mule"), MatchClass::Other);
        assert_eq!(class("Muse", "Fuse"), MatchClass::Other);
        assert_eq!(class("Muse", "Mose"), MatchClass::Other);
        assert_eq!(class("ABBA", "AB BA"), MatchClass::Near);
    }

    #[test]
    fn short_is_judged_on_the_shorter_compact_key() {
        // `muse` has 4 characters, so the pair is short whichever is the query.
        assert_eq!(class("Muse", "Muses"), MatchClass::Other);
        assert_eq!(class("Muses", "Muse"), MatchClass::Other);
        // Both 5 characters: one typo.
        assert_eq!(class("Muses", "Mases"), MatchClass::Near);
    }

    #[test]
    fn lengths_and_distances_count_characters_not_bytes() {
        // `møøt` is 4 characters but 6 bytes: still short.
        assert_eq!(class("Møøt", "Møøts"), MatchClass::Other);
        // `ð` is 2 bytes; one added character is one typo, not two.
        assert_eq!(class("Blackbird", "Blackbirdð"), MatchClass::Near);
        // `blackbirð` is 9 characters but 10 bytes: one typo at most.
        assert_eq!(class("Blackbirð", "Blackbirðss"), MatchClass::Other);
        // `blackbirðð` is 10 characters: two typos.
        assert_eq!(class("Blackbirðð", "Blackbirððss"), MatchClass::Near);
    }

    #[test]
    fn unrelated_names_are_other() {
        assert_eq!(class("Blackbird", "Radiohead"), MatchClass::Other);
    }

    // --- typo_distance ---

    #[test]
    fn typo_distance_counts_typos() {
        assert_eq!(typo_distance("", ""), 0);
        assert_eq!(typo_distance("", "abc"), 3);
        assert_eq!(typo_distance("blackbird", "blackbird"), 0);
        // Added, missing, swapped.
        assert_eq!(typo_distance("blackbird", "blackbirds"), 1);
        assert_eq!(typo_distance("metallica", "metalica"), 1);
        assert_eq!(typo_distance("coldplay", "coldpaly"), 1);
        // Similar replacements.
        assert_eq!(typo_distance("weezer", "weazer"), 1);
        assert_eq!(typo_distance("blackbird", "blackbyrd"), 1);
        assert_eq!(typo_distance("kraftwerk", "craftwerq"), 2);
        assert_eq!(typo_distance("motorheads", "motorheadz"), 1);
        // Unrelated replacements count twice.
        assert_eq!(typo_distance("weezer", "geezer"), 2);
        assert_eq!(typo_distance("motorhead", "motorhell"), 4);
        assert_eq!(typo_distance("ab", "ba"), 1);
        assert_eq!(typo_distance("ab", "cd"), 4);
    }

    // --- summarize ---

    #[test]
    fn keeps_exact_and_near_matches_and_drops_the_rest() {
        let s = summary(
            "Blackbird",
            vec![(
                SourceId::MusicBrainz,
                available(vec![
                    mb("1", "Blackbird"),
                    mb("2", "Black Bird"),
                    mb("3", "Blackbirds"),
                    mb("4", "Bluebird"),
                ]),
            )],
        );
        assert_eq!(s.counts, counts(1, 2));
        assert_eq!(source_counts(&s, SourceId::MusicBrainz), counts(1, 2));
        assert_eq!(s.matches.len(), 3);
        assert_eq!(s.matches[0].class, MatchClass::Exact);
        assert_eq!(s.matches[0].name, "Blackbird");
        assert!(s.matches[1..].iter().all(|m| m.class == MatchClass::Near));
        assert!(!names(&s).contains(&"Bluebird"));
    }

    #[test]
    fn counts_per_source_and_overall() {
        let s = summary(
            "Blackbird",
            vec![
                (
                    SourceId::MusicBrainz,
                    available(vec![mb("1", "Blackbird"), mb("2", "Blackbirds")]),
                ),
                (
                    SourceId::Discogs,
                    available(vec![dc("10", "Blackbird"), dc("11", "Blackbird")]),
                ),
            ],
        );
        assert_eq!(source_counts(&s, SourceId::MusicBrainz), counts(1, 1));
        assert_eq!(source_counts(&s, SourceId::Discogs), counts(2, 0));
        assert_eq!(s.counts, counts(3, 1));
    }

    #[test]
    fn a_musicbrainz_candidate_linking_to_a_discogs_artist_is_counted_once() {
        let s = summary(
            "Blackbird",
            vec![
                (
                    SourceId::MusicBrainz,
                    available(vec![link(
                        releases(mb("mbid", "Blackbird"), 4),
                        SourceId::Discogs,
                        "42",
                    )]),
                ),
                (
                    SourceId::Discogs,
                    available(vec![releases(dc("42", "Blackbird"), 12)]),
                ),
            ],
        );
        assert_eq!(s.counts, counts(1, 0));
        assert_eq!(source_counts(&s, SourceId::MusicBrainz), counts(1, 0));
        assert_eq!(source_counts(&s, SourceId::Discogs), counts(1, 0));
        assert_eq!(s.matches.len(), 1);
        let m = &s.matches[0];
        assert_eq!(m.sources, [SourceId::MusicBrainz, SourceId::Discogs]);
        assert_eq!(m.candidates.len(), 2);
        assert_eq!(m.release_count, Some(12));
    }

    #[test]
    fn a_link_in_the_other_direction_dedupes_too() {
        let s = summary(
            "Blackbird",
            vec![
                (
                    SourceId::MusicBrainz,
                    available(vec![mb("mbid", "Blackbird")]),
                ),
                (
                    SourceId::Discogs,
                    available(vec![link(
                        dc("42", "Blackbird"),
                        SourceId::MusicBrainz,
                        "mbid",
                    )]),
                ),
            ],
        );
        assert_eq!(s.counts, counts(1, 0));
        assert_eq!(
            s.matches[0].sources,
            [SourceId::MusicBrainz, SourceId::Discogs]
        );
    }

    #[test]
    fn a_link_to_an_artist_not_in_the_results_changes_nothing() {
        let s = summary(
            "Blackbird",
            vec![
                (
                    SourceId::MusicBrainz,
                    available(vec![link(mb("mbid", "Blackbird"), SourceId::Discogs, "99")]),
                ),
                (SourceId::Discogs, available(vec![dc("42", "Blackbird")])),
            ],
        );
        assert_eq!(s.counts, counts(2, 0));
    }

    #[test]
    fn a_linked_exact_and_near_pair_is_one_exact_match() {
        let s = summary(
            "Blackbird",
            vec![
                (
                    SourceId::MusicBrainz,
                    available(vec![link(
                        mb("mbid", "Black Bird"),
                        SourceId::Discogs,
                        "42",
                    )]),
                ),
                (SourceId::Discogs, available(vec![dc("42", "Blackbird")])),
            ],
        );
        assert_eq!(s.counts, counts(1, 0));
        assert_eq!(source_counts(&s, SourceId::MusicBrainz), counts(0, 1));
        assert_eq!(source_counts(&s, SourceId::Discogs), counts(1, 0));
        assert_eq!(s.matches[0].class, MatchClass::Exact);
        // The name shown is the exact one.
        assert_eq!(s.matches[0].name, "Blackbird");
    }

    #[test]
    fn the_same_artist_twice_in_one_source_is_counted_once() {
        let s = summary(
            "Blackbird",
            vec![(
                SourceId::MusicBrainz,
                available(vec![
                    releases(mb("1", "Blackbird"), 3),
                    mb("1", "Blackbird"),
                    mb("2", "Blackbird"),
                ]),
            )],
        );
        assert_eq!(s.counts, counts(2, 0));
        assert_eq!(source_counts(&s, SourceId::MusicBrainz), counts(2, 0));
        let first = s
            .matches
            .iter()
            .find(|m| m.candidates[0].source_id == "1")
            .unwrap();
        assert_eq!(first.candidates.len(), 1);
        assert_eq!(first.release_count, Some(3));
    }

    #[test]
    fn merged_facts_take_the_highest_release_count_and_any_wiki() {
        let mut a = link(mb("mbid", "Blackbird"), SourceId::Discogs, "42");
        a.release_count = Some(2);
        a.has_wiki = Some(false);
        a.country = Some("GB".into());
        a.begin_year = Some(1998);
        let mut b = dc("42", "Blackbird");
        b.release_count = Some(5);
        b.has_wiki = Some(true);
        b.country = Some("US".into());
        b.kind = Some(ArtistKind::Group);
        let s = summary(
            "Blackbird",
            vec![
                (SourceId::MusicBrainz, available(vec![a])),
                (SourceId::Discogs, available(vec![b])),
            ],
        );
        let m = &s.matches[0];
        assert_eq!(m.release_count, Some(5));
        assert_eq!(m.has_wiki, Some(true));
        // Other facts: the first source that knows them.
        assert_eq!(m.country.as_deref(), Some("GB"));
        assert_eq!(m.begin_year, Some(1998));
        assert_eq!(m.kind, Some(ArtistKind::Group));
        assert_eq!(m.end_year, None);
    }

    #[test]
    fn merged_popularity_takes_the_highest_known_numbers() {
        let mut a = link(mb("mbid", "Motörhead"), SourceId::Discogs, "42");
        a.listeners = Some(185_037);
        let mut b = link(
            candidate(
                SourceId::LastFm,
                "https://www.last.fm/music/Mot%C3%B6rhead",
                "Motörhead",
            ),
            SourceId::MusicBrainz,
            "mbid",
        );
        b.listeners = Some(1_873_420);
        let mut c = dc("42", "Motörhead");
        c.followers = Some(10);
        let s = summary(
            "Motörhead",
            vec![
                (SourceId::MusicBrainz, available(vec![a])),
                (SourceId::Discogs, available(vec![c])),
                (SourceId::LastFm, available(vec![b])),
            ],
        );
        assert_eq!(s.matches.len(), 1);
        let m = &s.matches[0];
        assert_eq!(m.listeners, Some(1_873_420));
        assert_eq!(m.followers, Some(10));
        // Unknown stays unknown: never zero.
        assert_eq!(m.popularity, None);
        // Each source's own number stays on its candidate.
        assert_eq!(m.candidates[0].listeners, Some(185_037));
    }

    #[test]
    fn popularity_is_unknown_when_no_candidate_has_it() {
        let s = summary(
            "Blackbird",
            vec![(SourceId::MusicBrainz, available(vec![mb("1", "Blackbird")]))],
        );
        let m = &s.matches[0];
        assert_eq!((m.followers, m.listeners, m.popularity), (None, None, None));
    }

    #[test]
    fn wiki_is_false_only_if_someone_said_so() {
        let mut a = mb("1", "Blackbird");
        a.has_wiki = Some(false);
        let s = summary(
            "Blackbird",
            vec![(
                SourceId::MusicBrainz,
                available(vec![a, mb("2", "Blackbird")]),
            )],
        );
        let wiki: Vec<_> = s.matches.iter().map(|m| m.has_wiki).collect();
        assert!(wiki.contains(&Some(false)));
        assert!(wiki.contains(&None));
    }

    #[test]
    fn unavailable_sources_are_reported() {
        let s = summary(
            "Blackbird",
            vec![
                (SourceId::MusicBrainz, available(vec![mb("1", "Blackbird")])),
                (
                    SourceId::Discogs,
                    SourceOutcome::Unavailable {
                        reason: UnavailableReason::NotConfigured,
                        message: "DISCOGS_TOKEN is not set".into(),
                    },
                ),
            ],
        );
        assert_eq!(
            s.sources[1],
            SourceSummary {
                source: SourceId::Discogs,
                status: SourceStatus::Unavailable {
                    reason: UnavailableReason::NotConfigured,
                    message: "DISCOGS_TOKEN is not set".into(),
                },
            }
        );
        assert!(s.sources[0].is_available());
        assert!(!s.sources[1].is_available());
        assert_eq!(s.counts, counts(1, 0));
    }

    #[test]
    fn sources_are_listed_in_input_order_even_without_matches() {
        let s = summary(
            "Blackbird",
            vec![
                (SourceId::Discogs, available(vec![])),
                (SourceId::MusicBrainz, available(vec![mb("1", "Radiohead")])),
            ],
        );
        let order: Vec<_> = s.sources.iter().map(|x| x.source).collect();
        assert_eq!(order, [SourceId::Discogs, SourceId::MusicBrainz]);
        assert_eq!(s.counts, counts(0, 0));
        assert!(s.matches.is_empty());
    }

    #[test]
    fn matches_are_sorted_exact_first_then_by_release_count_then_name() {
        let s = summary(
            "Blackbird",
            vec![(
                SourceId::MusicBrainz,
                available(vec![
                    releases(mb("1", "Blackbirds"), 50),
                    mb("2", "Blackbird"),
                    releases(mb("3", "Blackbird"), 3),
                    releases(mb("4", "BLACKBIRD"), 12),
                    mb("5", "Black Bird"),
                    mb("6", "Black Birds"),
                    releases(mb("7", "Blackbirdz"), 1),
                ]),
            )],
        );
        let order: Vec<_> = s
            .matches
            .iter()
            .map(|m| m.candidates[0].source_id.as_str())
            .collect();
        assert_eq!(order, ["4", "3", "2", "1", "7", "5", "6"]);
    }

    #[test]
    fn a_candidate_whose_name_has_nothing_to_compare_is_dropped() {
        let s = summary(
            "Blackbird",
            vec![(SourceId::MusicBrainz, available(vec![mb("1", "!!!")]))],
        );
        assert!(s.matches.is_empty());
    }

    #[test]
    fn summary_json_shape() {
        let mut c = link(
            releases(mb("mbid", "Blackbird"), 12),
            SourceId::Discogs,
            "42",
        );
        c.country = Some("GB".into());
        c.begin_year = Some(1998);
        c.has_wiki = Some(true);
        c.kind = Some(ArtistKind::Group);
        let s = summary(
            "Blackbird",
            vec![
                (SourceId::MusicBrainz, available(vec![c.clone()])),
                (
                    SourceId::Discogs,
                    SourceOutcome::Unavailable {
                        reason: UnavailableReason::Timeout,
                        message: "no answer within 10 s".into(),
                    },
                ),
            ],
        );
        assert_eq!(
            serde_json::to_value(&s).unwrap(),
            json!({
                "sources": [
                    { "source": "musicbrainz", "status": "available", "exact": 1, "near": 0 },
                    {
                        "source": "discogs",
                        "status": "unavailable",
                        "reason": "timeout",
                        "message": "no answer within 10 s",
                    },
                ],
                "counts": { "exact": 1, "near": 0 },
                "matches": [{
                    "class": "exact",
                    "name": "Blackbird",
                    "sources": ["musicbrainz"],
                    "kind": "group",
                    "country": "GB",
                    "begin_year": 1998,
                    "end_year": null,
                    "release_count": 12,
                    "has_wiki": true,
                    "followers": null,
                    "listeners": null,
                    "popularity": null,
                    "candidates": [serde_json::to_value(&c).unwrap()],
                }],
            })
        );
        let back: MatchSummary = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    proptest! {
        #[test]
        fn a_name_is_exact_against_itself(name in any::<String>()) {
            if let Some(key) = normalize(&name) {
                prop_assert_eq!(classify(&key, &key), MatchClass::Exact);
            }
        }

        #[test]
        fn classify_is_symmetric(a in "[a-zA-Z &.-]{0,12}", b in "[a-zA-Z &.-]{0,12}") {
            if let (Some(a), Some(b)) = (normalize(&a), normalize(&b)) {
                prop_assert_eq!(classify(&a, &b), classify(&b, &a));
            }
        }

        #[test]
        fn typo_distance_is_symmetric(a in "[a-eyzsk ]{0,10}", b in "[a-eyzsk ]{0,10}") {
            prop_assert_eq!(typo_distance(&a, &b), typo_distance(&b, &a));
        }

        #[test]
        fn typo_distance_is_zero_only_for_equal_strings(a in "[a-eyzsk]{0,10}", b in "[a-eyzsk]{0,10}") {
            prop_assert_eq!(typo_distance(&a, &a), 0);
            prop_assert_eq!(typo_distance(&a, &b) == 0, a == b);
        }

        #[test]
        fn exact_means_equal_keys(a in "[a-c ]{0,8}", b in "[a-c ]{0,8}") {
            if let (Some(a), Some(b)) = (normalize(&a), normalize(&b)) {
                prop_assert_eq!(classify(&a, &b) == MatchClass::Exact, a.key() == b.key());
            }
        }

        #[test]
        fn summaries_never_contain_others_and_counts_add_up(
            names in proptest::collection::vec("[a-c ]{1,7}", 0..8),
            query in "[a-c]{1,7}",
        ) {
            let candidates = names
                .iter()
                .enumerate()
                .map(|(i, name)| mb(&i.to_string(), name))
                .collect();
            let s = summary(&query, vec![(SourceId::MusicBrainz, available(candidates))]);
            prop_assert!(s.matches.iter().all(|m| m.class != MatchClass::Other));
            let exact = s.matches.iter().filter(|m| m.class == MatchClass::Exact).count();
            prop_assert_eq!(s.counts.exact as usize, exact);
            prop_assert_eq!((s.counts.exact + s.counts.near) as usize, s.matches.len());
            prop_assert_eq!(source_counts(&s, SourceId::MusicBrainz), s.counts);
        }
    }
}
