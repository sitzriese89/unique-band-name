//! Themes: how a name draws most of its words from one world (SPEC §6.5, ADR-41).
//!
//! Pure: constants and the weight rule, with no lists or random numbers of their own. The word
//! lists tag nouns and adjectives with themes (`sea`, `night`, ...). A candidate name draws a
//! theme first, at [`THEME_RATE`]; its adjective and noun slots then prefer words of that
//! theme by a weight ([`THEME_WEIGHT`]), which is not a filter, so a slot with few words of the
//! theme still has the others. Now and then one slot is drawn off the theme ([`OFF_THEME_RATE`]).

use super::{Tags, draw_weight};

/// The themes of the word lists, in the order of the tool (`crates/wordlist/src/themes.rs`).
pub(super) const THEME_NAMES: [&str; 10] = [
    "sea", "night", "forest", "fire", "winter", "decay", "sacred", "machine", "space", "desert",
];

/// The share of candidate names, in percent, that draw a theme. About half: enough that a
/// reader of a few names sees a world come back, and half the names stay as free as before.
pub(super) const THEME_RATE: usize = 50;

/// The weight of a word of the theme is `(THEME_CEILING - score) * THEME_WEIGHT`: unlike the weight
/// of any other word (the square of its score, ADR-37) it is larger for a word of a lower score.
/// Of the six candidates a seed makes the best are kept by score to the fourth power (ADR-38), so
/// a theme that also drew its words by score would send the draws to the few words of a theme
/// that score 100 (`fox`, `owl`, `wolf`, `moon`), as often as 136 times in 10,000 names against
/// 80 for the most repeated word before themes. The weight flattens that, and the pick of six
/// still prefers the better words. The ceiling is above 100, so every word has a weight.
///
/// What was tried over 10,000 seeds, six candidates (on-theme share of the words of a themed
/// name, distinct names, the most repeated word, score per name; the table is in ADR-41):
/// score squared times 100: 65.4%, 9,754, 136, 75.4; the score times 5,000: 61.1%, 9,837, 122;
/// the score plus 1,000 times 300: 59.5%, 9,865, 103; the same weight for every word of a
/// theme: 52.7%, 9,898, 115; the ceiling 120 with 8,000 (chosen): 61.6%, 9,893, 87, 73.0.
pub(super) const THEME_CEILING: usize = 120;

/// The factor of the weight of a word of the theme, which sets how many of the words of a themed
/// name are of the theme: about 6 in 10 (ADR-41).
pub(super) const THEME_WEIGHT: usize = 8000;

/// The share of themed names, in percent, that have one word off the theme: a slot drawn
/// without a word of the theme, for the surprise a good name has. Only in a name that has two
/// or more slots a theme could fill; in a name with one such slot the off-theme word would be
/// the whole name.
pub(super) const OFF_THEME_RATE: usize = 25;

const _: () = {
    assert!(THEME_RATE > 0 && THEME_RATE < 100);
    assert!(OFF_THEME_RATE > 0 && OFF_THEME_RATE < 100);
    assert!(THEME_WEIGHT > 1 && THEME_CEILING > 100);
};

/// What one slot does with the theme of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Preference {
    /// No theme, or a slot that holds no themed words (a verb, an adverb, a fixed word).
    Any,
    /// Words of the theme weigh [`theme_weight`].
    Prefer(Tags),
    /// The off-theme slot: words of the theme weigh nothing, unless nothing else fits.
    Avoid(Tags),
}

/// The weight of a word of the theme (see [`THEME_CEILING`]).
pub(super) fn theme_weight(score: u8) -> usize {
    (THEME_CEILING - usize::from(score)) * THEME_WEIGHT
}

/// The weight a word of `score` with `themes` is drawn with, under `preference`.
pub(super) fn weight(score: u8, themes: Tags, preference: Preference) -> usize {
    let base = draw_weight(score);
    match preference {
        Preference::Any => base,
        Preference::Prefer(theme) if themes.intersects(theme) => theme_weight(score),
        Preference::Prefer(_) => base,
        Preference::Avoid(theme) if themes.intersects(theme) => 0,
        Preference::Avoid(_) => base,
    }
}

/// A theme drawn for one candidate name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Drawn {
    /// Index into [`THEME_NAMES`].
    pub(super) index: usize,
    /// Whether the name has a slot without the theme.
    pub(super) off: bool,
}

impl Drawn {
    pub(super) fn tag(self) -> Tags {
        Tags::bit(self.index)
    }
}

/// The theme of a candidate from three draws: `chance` and `off_chance` are numbers below 100,
/// `pick` a number below `total` (the sum of `sizes`), each from the random stream of the seed.
/// `sizes` is how many nouns and adjectives each theme has: a theme is drawn by its size, so
/// that every tagged word comes up about as often whatever its theme, and a small theme does
/// not repeat its few words. `None` for a name without a theme.
pub(super) fn drawn(
    chance: usize,
    pick: usize,
    off_chance: usize,
    sizes: &[usize],
) -> Option<Drawn> {
    if chance >= THEME_RATE {
        return None;
    }
    let mut pick = pick;
    for (index, &size) in sizes.iter().enumerate() {
        if pick < size {
            return Some(Drawn {
                index,
                off: off_chance < OFF_THEME_RATE,
            });
        }
        pick -= size;
    }
    unreachable!("the pick is below the total size")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEA: Tags = Tags::bit(0);
    const NIGHT: Tags = Tags::bit(1);

    #[test]
    fn a_word_of_the_theme_weighs_more_and_others_the_same() {
        let base = draw_weight(50);
        assert_eq!(weight(50, SEA, Preference::Any), base);
        assert_eq!(weight(50, SEA, Preference::Prefer(SEA)), theme_weight(50));
        assert!(theme_weight(50) > 100 * base);
        // Among the words of the theme the lower score weighs more, but none weighs nothing.
        assert!(theme_weight(30) > theme_weight(100) && theme_weight(100) > 0);
        assert_eq!(weight(50, NIGHT, Preference::Prefer(SEA)), base);
        assert_eq!(weight(50, Tags::default(), Preference::Prefer(SEA)), base);
        // A word with two themes counts once.
        assert_eq!(
            weight(50, SEA.or(NIGHT), Preference::Prefer(SEA)),
            theme_weight(50)
        );
    }

    #[test]
    fn the_off_theme_slot_gives_words_of_the_theme_no_weight() {
        assert_eq!(weight(100, SEA, Preference::Avoid(SEA)), 0);
        assert_eq!(weight(100, SEA.or(NIGHT), Preference::Avoid(SEA)), 0);
        assert_eq!(weight(100, NIGHT, Preference::Avoid(SEA)), draw_weight(100));
        assert_eq!(
            weight(100, Tags::default(), Preference::Avoid(SEA)),
            draw_weight(100)
        );
    }

    #[test]
    fn every_scored_word_keeps_a_weight_under_a_preference() {
        for score in 1..=100 {
            assert!(weight(score, SEA, Preference::Prefer(SEA)) > 0);
            assert!(weight(score, NIGHT, Preference::Prefer(SEA)) > 0);
            assert!(weight(score, NIGHT, Preference::Avoid(SEA)) > 0);
        }
    }

    #[test]
    fn the_rate_decides_whether_there_is_a_theme() {
        let sizes = [10, 30, 60];
        assert!(drawn(0, 0, 99, &sizes).is_some());
        assert!(drawn(THEME_RATE - 1, 0, 99, &sizes).is_some());
        assert!(drawn(THEME_RATE, 0, 0, &sizes).is_none());
        assert!(drawn(99, 99, 0, &sizes).is_none());
    }

    #[test]
    fn a_theme_is_drawn_by_its_size() {
        let sizes = [10, 30, 60];
        let index = |pick| drawn(0, pick, 99, &sizes).unwrap().index;
        assert_eq!(
            [0, 9, 10, 39, 40, 99].map(index),
            [0, 0, 1, 1, 2, 2],
            "10 values for the first, 30 for the second, 60 for the third"
        );
    }

    #[test]
    fn the_off_rate_decides_whether_a_name_has_an_off_theme_slot() {
        let sizes = [1];
        assert!(drawn(0, 0, 0, &sizes).unwrap().off);
        assert!(drawn(0, 0, OFF_THEME_RATE - 1, &sizes).unwrap().off);
        assert!(!drawn(0, 0, OFF_THEME_RATE, &sizes).unwrap().off);
        assert!(!drawn(0, 0, 99, &sizes).unwrap().off);
    }
}

/// The draws of a name with themes, through the generator (ADR-41).
#[cfg(test)]
mod generation_tests {
    use std::collections::HashSet;

    use proptest::prelude::*;

    use super::super::*;
    use super::*;

    /// Options with one candidate, so that the rate of themes is the rate of the draw and not
    /// that of the pick among six.
    fn one(seed: u64) -> GenerateOptions {
        GenerateOptions {
            seed,
            candidates: Some(1),
            ..GenerateOptions::default()
        }
    }

    /// The themable (adjective and noun) words of a name, and how many of them are on its theme.
    fn counts(name: &GeneratedName) -> (usize, usize) {
        let themable = name.content_words().iter().filter(|w| w.can_have_theme());
        themable.fold((0, 0), |(all, on), word| {
            (all + 1, on + usize::from(word.on_theme))
        })
    }

    fn themed_share_of_adjectives_and_nouns(seeds: u64, candidates: Option<usize>) -> (f64, f64) {
        let (mut names, mut themed, mut all, mut on) = (0, 0, 0, 0);
        for seed in 0..seeds {
            let name = super::super::generate_with(&GenerateOptions {
                seed,
                candidates,
                ..GenerateOptions::default()
            })
            .unwrap();
            names += 1;
            if name.theme().is_some() {
                themed += 1;
                let (a, o) = counts(&name);
                all += a;
                on += o;
            }
        }
        (themed as f64 / names as f64, on as f64 / all as f64)
    }

    // The format of the lists.

    #[test]
    fn a_line_may_end_with_themes_nouns_and_adjectives_only() {
        let noun = parse_noun("wolf wolves | creature | 100 | forest night").unwrap();
        assert_eq!(noun.themes, Tags::bit(2).or(Tags::bit(1)));
        assert_eq!(
            parse_noun("wolf wolves | creature | 100").unwrap().themes,
            Tags::default()
        );
        let adjective = parse_adjective("briny | texture | 60 | sea").unwrap();
        assert_eq!(adjective.themes, Tags::bit(0));
        for bad in [
            "wolf wolves | creature | 100 | harbor",
            "wolf wolves | creature | 100 | sea sea",
            "wolf wolves | creature | 100 | ",
            "wolf wolves | creature | 100 | sea | night",
            "wolf wolves | creature | sea",
        ] {
            let line: &'static str = Box::leak(bad.to_owned().into());
            assert!(parse_noun(line).is_err(), "{bad:?}");
        }
        assert!(parse_adjective("briny | texture | 60 | ").is_err());
        assert!(parse_adjective("briny | texture | 60 | wet").is_err());
        // Adverbs and verbs have no themes.
        assert!(parse_word("softly | 50 | sea").is_err());
        assert!(parse_verb("sleep sleeps slept sleeping | intransitive | 50 | night").is_err());
    }

    #[test]
    fn the_lists_name_the_themes_the_generator_knows() {
        for text in [NOUNS_TXT, ADJECTIVES_TXT] {
            assert!(
                text.contains(&format!("one or more of: {}.", THEME_NAMES.join(" "))),
                "the header of a list names the themes of the generator"
            );
        }
    }

    #[test]
    fn every_theme_has_words_and_most_words_have_none() {
        let lexicon = lexicon();
        for (index, name) in THEME_NAMES.iter().enumerate() {
            let size = lexicon.theme_sizes[index];
            assert!(size >= 25, "{name} has {size} nouns and adjectives");
            // Not a filter: the words of one theme are a small part of the lists.
            assert!(size * 10 < lexicon.nouns.len(), "{name} has {size}");
        }
        let tagged = |themes: Tags| themes != Tags::default();
        let nouns = lexicon.nouns.iter().filter(|n| tagged(n.themes)).count();
        let adjectives = lexicon
            .adjectives
            .iter()
            .filter(|a| tagged(a.themes))
            .count();
        assert!(nouns * 4 < lexicon.nouns.len(), "{nouns} tagged nouns");
        assert!(
            adjectives * 4 < lexicon.adjectives.len(),
            "{adjectives} tagged adjectives"
        );
        assert!(nouns > 100 && adjectives > 30);
    }

    // Rates.

    #[test]
    fn about_half_of_the_candidates_draw_a_theme_and_a_quarter_of_those_an_off_slot() {
        let lexicon = lexicon();
        let mut rng = SplitMix64(11);
        let (draws, mut themed, mut off) = (40_000, 0usize, 0usize);
        for _ in 0..draws {
            if let Some(drawn) = draw_theme(lexicon, &mut rng) {
                themed += 1;
                off += usize::from(drawn.off);
            }
        }
        let themed_share = themed as f64 / draws as f64;
        let off_share = off as f64 / themed as f64;
        assert!((themed_share - 0.50).abs() < 0.015, "{themed_share}");
        assert!((off_share - 0.25).abs() < 0.015, "{off_share}");
    }

    #[test]
    fn a_theme_is_drawn_by_the_size_of_its_word_list() {
        let lexicon = lexicon();
        let mut rng = SplitMix64(5);
        let mut counts = [0usize; THEME_NAMES.len()];
        let mut themed = 0usize;
        for _ in 0..60_000 {
            if let Some(drawn) = draw_theme(lexicon, &mut rng) {
                counts[drawn.index] += 1;
                themed += 1;
            }
        }
        let total: usize = lexicon.theme_sizes.iter().sum();
        for (index, name) in THEME_NAMES.iter().enumerate() {
            let expected = lexicon.theme_sizes[index] as f64 / total as f64;
            let seen = counts[index] as f64 / themed as f64;
            assert!(
                (seen - expected).abs() < 0.015,
                "{name}: {seen} against {expected}"
            );
        }
    }

    #[test]
    fn the_share_of_themed_names_is_about_the_rate() {
        // One candidate: the rate itself. Six: the pick prefers names whose theme took.
        // A pattern with no adjective or noun slot cannot have a theme, which is why the share of
        // 50% is 46.6% over 10,000 seeds with one candidate and 37.0% with six: the pick of six
        // prefers a name whose theme took.
        let (one, _) = themed_share_of_adjectives_and_nouns(4_000, Some(1));
        assert!((0.42..0.52).contains(&one), "one candidate: {one}");
        let (six, _) = themed_share_of_adjectives_and_nouns(4_000, None);
        assert!((0.32..0.44).contains(&six), "six candidates: {six}");
    }

    #[test]
    fn most_adjectives_and_nouns_of_a_themed_name_are_on_its_theme() {
        // Measured over 10,000 seeds: 56.3% with one candidate, 61.6% with six (ADR-41).
        let (_, one) = themed_share_of_adjectives_and_nouns(4_000, Some(1));
        let (_, six) = themed_share_of_adjectives_and_nouns(4_000, None);
        assert!((0.45..0.65).contains(&one), "one candidate: {one}");
        assert!((0.58..0.75).contains(&six), "six candidates: {six}");
    }

    #[test]
    fn a_name_without_a_theme_has_no_word_on_a_theme() {
        let mut plain = 0;
        for seed in 0..2_000 {
            let name = super::super::generate_with(&one(seed)).unwrap();
            if name.theme().is_none() {
                plain += 1;
                assert!(
                    name.content_words().iter().all(|w| !w.on_theme),
                    "{}",
                    name.name().as_str()
                );
            }
        }
        assert!(plain > 800, "{plain} names without a theme");
    }

    #[test]
    fn every_theme_comes_up() {
        let mut seen = HashSet::new();
        for seed in 0..3_000 {
            seen.extend(super::super::generate_with(&one(seed)).unwrap().theme());
        }
        assert_eq!(seen.len(), THEME_NAMES.len());
        assert_eq!(seen, Theme::all().collect::<HashSet<_>>());
    }

    // The preference.

    /// Names of one pattern for a drawn theme, from many seeds.
    fn names_with(drawn: Drawn, pattern: &str, count: u64) -> Vec<Generated> {
        let index = PatternId::parse(pattern).unwrap().0;
        let lexicon = lexicon();
        (0..count)
            .map(|seed| {
                draws(
                    index,
                    None,
                    &None,
                    lexicon,
                    &mut SplitMix64(seed),
                    20,
                    Some(drawn),
                )
                .unwrap_or_else(|| panic!("{pattern}: no name for seed {seed}"))
            })
            .collect()
    }

    fn off_theme_share(names: &[Generated]) -> f64 {
        let (mut all, mut off) = (0usize, 0usize);
        for name in names {
            for part in &name.parts {
                if matches!(part, Part::Adjective(_) | Part::Noun(_) | Part::Nouns(_)) {
                    all += 1;
                    off += usize::from(!name.is_on_theme(part));
                }
            }
        }
        off as f64 / all as f64
    }

    #[test]
    fn the_theme_is_a_preference_and_not_a_filter() {
        // Every theme, in a pattern of two slots: some words are off the theme, and the names
        // do not start repeating even for the smallest theme.
        let smallest = lexicon()
            .theme_sizes
            .iter()
            .enumerate()
            .min_by_key(|&(_, &size)| size)
            .map(|(index, _)| index)
            .unwrap();
        for (index, name) in THEME_NAMES.iter().enumerate() {
            let drawn = Drawn { index, off: false };
            let names = names_with(drawn, "adjective-nouns", 600);
            let off = off_theme_share(&names);
            assert!((0.05..0.75).contains(&off), "{name}: {off} off the theme");
        }
        let drawn = Drawn {
            index: smallest,
            off: false,
        };
        let names = names_with(drawn, "adjective-nouns", 1_000);
        let distinct: HashSet<String> = names.iter().map(Generated::text).collect();
        assert!(
            distinct.len() >= 700,
            "{}: {} distinct of 1,000",
            THEME_NAMES[smallest],
            distinct.len()
        );
    }

    #[test]
    fn a_draw_never_fails_for_a_theme() {
        let lexicon = lexicon();
        for (pattern, info) in table().iter().enumerate() {
            for (index, name) in THEME_NAMES.iter().enumerate() {
                for off in [false, true] {
                    let drawn = Drawn { index, off };
                    let made = (0..30).any(|seed| {
                        draws(
                            pattern,
                            None,
                            &None,
                            lexicon,
                            &mut SplitMix64(seed),
                            10,
                            Some(drawn),
                        )
                        .is_some()
                    });
                    assert!(made, "{} with {name} (off {off})", info.id);
                }
            }
        }
    }

    #[test]
    fn the_off_theme_slot_has_a_word_off_the_theme() {
        let lexicon = lexicon();
        let mut checked = 0;
        for (pattern, info) in table().iter().enumerate() {
            let themable = info.slots.iter().filter(|slot| slot.takes_theme()).count();
            if themable < 2 {
                continue;
            }
            for (index, theme) in THEME_NAMES.iter().enumerate() {
                let drawn = Drawn { index, off: true };
                for seed in 0..40 {
                    let Some(made) = draws(
                        pattern,
                        None,
                        &None,
                        lexicon,
                        &mut SplitMix64(seed),
                        10,
                        Some(drawn),
                    ) else {
                        continue;
                    };
                    let (off, any) = made.parts.iter().fold((false, false), |(off, any), part| {
                        let themable = matches!(
                            part,
                            Part::Adjective(_)
                                | Part::Noun(_)
                                | Part::Nouns(_)
                                | Part::Compound(..)
                        );
                        (
                            off || (themable && !made.is_on_theme(part)),
                            any || themable,
                        )
                    });
                    assert!(
                        any && off,
                        "{}: {} has no word off {theme}",
                        info.id,
                        made.text()
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 1_000, "{checked} names checked");
    }

    #[test]
    fn a_name_with_one_themable_slot_has_no_off_theme_slot() {
        // The off-theme word would be the whole theme of the name: no off slot for one slot.
        let lexicon = lexicon();
        let (pattern, _) = table()
            .iter()
            .enumerate()
            .find(|(_, info)| info.slots.iter().filter(|s| s.takes_theme()).count() == 1)
            .expect("a pattern with one themable slot");
        let drawn = Drawn {
            index: 0,
            off: true,
        };
        let on = (0..300)
            .filter_map(|seed| {
                draws(
                    pattern,
                    None,
                    &None,
                    lexicon,
                    &mut SplitMix64(seed),
                    10,
                    Some(drawn),
                )
            })
            .filter(|name| name.parts.iter().any(|part| name.is_on_theme(part)))
            .count();
        assert!(on > 100, "{on} of 300 names have the theme");
    }

    #[test]
    fn a_drawn_theme_shifts_the_words_toward_it() {
        let drawn = Drawn {
            index: 0,
            off: false,
        };
        let names = names_with(drawn, "adjective-nouns", 1_500);
        let base = lexicon()
            .nouns
            .iter()
            .filter(|n| n.themes.intersects(drawn.tag()))
            .count() as f64
            / lexicon().nouns.len() as f64;
        let off = off_theme_share(&names);
        // The words of the theme are about 4% of the nouns; with the preference they are most
        // of the words drawn.
        assert!(base < 0.06, "{base}");
        assert!(1.0 - off > 0.5, "{} of the words on the theme", 1.0 - off);
    }

    // The score.

    #[test]
    fn a_theme_that_did_not_take_costs_the_name_points() {
        let mut checked = 0;
        for seed in 0..300 {
            let plain = Generated {
                theme: None,
                ..generate(seed)
            };
            // A theme none of its words has: the index of one the name's parts all miss.
            let missed = (0..THEME_NAMES.len()).find(|&index| {
                let candidate = Generated {
                    theme: Some(index),
                    ..plain.clone()
                };
                !candidate
                    .parts
                    .iter()
                    .any(|part| candidate.is_on_theme(part))
            });
            let Some(index) = missed else { continue };
            let themed = Generated {
                theme: Some(index),
                ..plain.clone()
            };
            assert_eq!(
                themed.score(),
                score::theme_missed(plain.score()),
                "{}",
                plain.text()
            );
            checked += 1;
        }
        assert!(checked > 100, "{checked} names checked");
    }

    // Properties.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(400))]

        #[test]
        fn the_same_options_give_the_same_name_and_theme(seed in any::<u64>(), candidates in 1usize..=7) {
            let options = GenerateOptions { seed, candidates: Some(candidates), ..GenerateOptions::default() };
            let a = super::super::generate_with(&options).unwrap();
            let b = super::super::generate_with(&options).unwrap();
            prop_assert_eq!(a.name(), b.name());
            prop_assert_eq!(a.theme(), b.theme());
            prop_assert_eq!(a.content_words(), b.content_words());
        }

        #[test]
        fn a_name_with_a_theme_is_valid_and_its_on_theme_words_are_tagged(seed in any::<u64>()) {
            let generated = super::super::generate_with(&GenerateOptions { seed, ..GenerateOptions::default() }).unwrap();
            let name = generated.name();
            prop_assert!(BandName::parse(name.as_str()).is_ok());
            prop_assert!(!name.normalized().key().is_empty());
            let (all, on) = counts(&generated);
            prop_assert!(on <= all);
            if generated.theme().is_none() {
                prop_assert_eq!(on, 0);
            }
            // A word is on the theme only if a list entry of that word has the theme.
            if let Some(theme) = generated.theme() {
                let tag = Tags::bit(theme.0);
                for word in generated.content_words().iter().filter(|w| w.on_theme) {
                    let tagged = word.lemmas.iter().any(|lemma| match lemma.list {
                        Some(WordList::Nouns) => lexicon().nouns.iter().any(|n| n.singular == lemma.word && n.themes.intersects(tag)),
                        Some(WordList::Adjectives) => lexicon().adjectives.iter().any(|a| a.word == lemma.word && a.themes.intersects(tag)),
                        _ => false,
                    });
                    prop_assert!(tagged, "{} is not of {}", word.text, theme.as_str());
                }
            }
        }
    }
}
