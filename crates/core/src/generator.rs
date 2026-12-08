//! Random band names from word lists and patterns (SPEC §6.5, ADR-19).
//!
//! A name is a pure function of a seed: a small PRNG (SplitMix64) seeded with it picks a
//! pattern, then the words for the pattern's slots. The caller (the server) draws the seed;
//! nothing here touches the OS.

use std::sync::OnceLock;

use crate::name::BandName;

/// Adjectives, one per line (`velvet`).
const ADJECTIVES_TXT: &str = include_str!("../words/adjectives.txt");
/// Nouns, one per line as singular and plural (`wolf wolves`), so there are no spelling rules.
const NOUNS_TXT: &str = include_str!("../words/nouns.txt");

/// One part of a pattern.
#[derive(Debug, Clone, Copy)]
enum Slot {
    /// A fixed word, written as it appears in the name.
    Word(&'static str),
    Adjective,
    /// A noun in the singular.
    Noun,
    /// A noun in the plural.
    Nouns,
}

use Slot::{Adjective, Noun, Nouns, Word};

/// The patterns, each picked with equal chance (SPEC §6.5).
const PATTERNS: [&[Slot]; 6] = [
    &[Adjective, Noun],               // Velvet Harbor
    &[Word("The"), Adjective, Nouns], // The Quiet Wolves
    &[Nouns, Word("of"), Noun],       // Lanterns of Ash
    &[Noun, Noun],                    // Lantern Comet
    &[Adjective, Nouns],              // Hollow Pines
    &[Word("The"), Noun, Nouns],      // The Harbor Comets
];

#[cfg(test)]
const PATTERN_COUNT: usize = PATTERNS.len();

/// Makes a random band name from `seed`: the same seed always gives the same name.
///
/// The name is valid per [`BandName::parse`] with a non-empty key, its words are in Title
/// case (`of` stays lowercase), and it never uses the same word twice (`Crystal Crystals`).
pub fn generate_name(seed: u64) -> BandName {
    generate(seed).1
}

/// [`generate_name`], with the index of the pattern used (for tests).
fn generate(seed: u64) -> (usize, BandName) {
    let mut rng = SplitMix64(seed);
    let pattern = rng.below(PATTERNS.len());
    let adjectives = adjectives();
    let nouns = nouns();

    // Draw words until no word repeats. A repeat is rare (two of ~400 nouns, or an adjective
    // that is also a noun), so this almost always takes one round.
    loop {
        let mut stems: Vec<&str> = Vec::with_capacity(3);
        let mut words: Vec<String> = Vec::with_capacity(3);
        for slot in PATTERNS[pattern] {
            let (stem, word) = match *slot {
                Word(word) => {
                    words.push(word.to_owned());
                    continue;
                }
                Adjective => {
                    let adjective = adjectives[rng.below(adjectives.len())];
                    (adjective, adjective)
                }
                Noun => {
                    let (singular, _) = nouns[rng.below(nouns.len())];
                    (singular, singular)
                }
                Nouns => {
                    let (singular, plural) = nouns[rng.below(nouns.len())];
                    (singular, plural)
                }
            };
            stems.push(stem);
            words.push(title_case(word));
        }
        let mut unique = stems.clone();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() == stems.len() {
            let name = BandName::parse(&words.join(" "))
                .expect("a name made from the word lists is valid");
            return (pattern, name);
        }
    }
}

/// `wolves` → `Wolves`. The lists are lowercase ASCII.
fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

fn adjectives() -> &'static [&'static str] {
    static LIST: OnceLock<Vec<&'static str>> = OnceLock::new();
    LIST.get_or_init(|| ADJECTIVES_TXT.lines().filter(|l| !l.is_empty()).collect())
}

fn nouns() -> &'static [(&'static str, &'static str)] {
    static LIST: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    LIST.get_or_init(|| {
        NOUNS_TXT
            .lines()
            .filter_map(|line| line.split_once(' '))
            .collect()
    })
}

/// SplitMix64 (Steele, Lea and Flood, 2014): a tiny, fast PRNG with good statistical quality
/// for this use. Not for anything secret.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (`n > 0`), by multiplying instead of `%`: the bias is at most
    /// `n / 2^64`, nothing for lists of a few hundred words.
    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::HashSet;

    // Generation.

    #[test]
    fn the_same_seed_gives_the_same_name() {
        for seed in [0, 1, 42, u64::MAX] {
            assert_eq!(generate_name(seed), generate_name(seed));
        }
    }

    #[test]
    fn known_seeds_give_pinned_names() {
        // Pins the PRNG, the pattern table and the lists together: a change to any of them
        // changes these names, and should be deliberate.
        let names: Vec<String> = (0..3)
            .map(|s| generate_name(s).as_str().to_owned())
            .collect();
        assert_eq!(names, PINNED);
    }

    const PINNED: [&str; 3] = ["The Island Astronauts", "Raven Weaver", "Reed Nebula"];
    #[test]
    fn ten_thousand_seeds_give_valid_names() {
        for seed in 0..10_000 {
            let name = generate_name(seed);
            // `BandName` is valid by construction; parsing the text again checks that the
            // name round-trips and keeps a non-empty key.
            let reparsed = BandName::parse(name.as_str())
                .unwrap_or_else(|e| panic!("seed {seed}: {:?} is invalid: {e}", name.as_str()));
            assert_eq!(reparsed, name);
            assert!(!name.normalized().key().is_empty());
        }
    }

    #[test]
    fn every_pattern_occurs() {
        let used: HashSet<usize> = (0..1_000).map(|seed| generate(seed).0).collect();
        assert_eq!(used.len(), PATTERN_COUNT, "patterns used: {used:?}");
    }

    #[test]
    fn patterns_are_picked_about_equally_often() {
        let mut counts = [0usize; PATTERN_COUNT];
        for seed in 0..60_000 {
            counts[generate(seed).0] += 1;
        }
        let expected = 60_000 / PATTERN_COUNT;
        for (pattern, &count) in counts.iter().enumerate() {
            assert!(
                count.abs_diff(expected) < expected / 10,
                "pattern {pattern} picked {count} times, expected about {expected}"
            );
        }
    }

    #[test]
    fn nine_thousand_of_ten_thousand_seeds_give_different_names() {
        let names: HashSet<String> = (0..10_000)
            .map(|seed| generate_name(seed).as_str().to_owned())
            .collect();
        assert!(names.len() >= 9_000, "only {} distinct names", names.len());
    }

    #[test]
    fn words_are_in_title_case_except_the_small_words() {
        for seed in 0..1_000 {
            let name = generate_name(seed);
            for (i, word) in name.as_str().split(' ').enumerate() {
                let first = word.chars().next().unwrap();
                if i > 0 && word == "of" {
                    continue;
                }
                assert!(first.is_ascii_uppercase(), "{:?}", name.as_str());
                assert!(
                    word[1..].chars().all(|c| c.is_ascii_lowercase()),
                    "{:?}",
                    name.as_str()
                );
            }
        }
    }

    #[test]
    fn a_name_never_uses_the_same_word_twice() {
        // Plurals count as their singular, so `Crystal Crystals` and `Wolves of Wolf` repeat.
        let singular_of: std::collections::HashMap<&str, &str> =
            nouns().iter().map(|&(s, p)| (p, s)).collect();
        for seed in 0..10_000 {
            let name = generate_name(seed);
            let key = name.normalized().key().to_owned();
            let stems: Vec<&str> = key
                .split(' ')
                .filter(|w| *w != "of")
                .map(|w| singular_of.get(w).copied().unwrap_or(w))
                .collect();
            let unique: HashSet<&str> = stems.iter().copied().collect();
            assert_eq!(unique.len(), stems.len(), "{:?}", name.as_str());
        }
    }

    proptest! {
        #[test]
        fn any_seed_gives_a_valid_deterministic_name(seed in any::<u64>()) {
            let name = generate_name(seed);
            prop_assert_eq!(&name, &generate_name(seed));
            prop_assert_eq!(BandName::parse(name.as_str()), Ok(name.clone()));
            prop_assert!(!name.normalized().key().is_empty());
        }
    }

    // The word lists.

    fn is_word(word: &str) -> bool {
        !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())
    }

    #[test]
    fn adjectives_are_lowercase_ascii_words() {
        for line in ADJECTIVES_TXT.lines() {
            assert!(is_word(line), "adjective line {line:?}");
        }
    }

    #[test]
    fn every_noun_line_is_a_singular_and_a_plural() {
        for line in NOUNS_TXT.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            assert_eq!(words.len(), 2, "noun line {line:?}");
            assert!(words.iter().all(|w| is_word(w)), "noun line {line:?}");
        }
    }

    #[test]
    fn lists_have_no_duplicates() {
        let adjectives = adjectives();
        let unique: HashSet<_> = adjectives.iter().collect();
        assert_eq!(unique.len(), adjectives.len(), "duplicate adjectives");

        let nouns = nouns();
        let singulars: HashSet<_> = nouns.iter().map(|(s, _)| s).collect();
        let plurals: HashSet<_> = nouns.iter().map(|(_, p)| p).collect();
        assert_eq!(singulars.len(), nouns.len(), "duplicate singular nouns");
        assert_eq!(plurals.len(), nouns.len(), "duplicate plural nouns");
    }

    #[test]
    fn lists_have_their_minimum_sizes() {
        assert!(
            adjectives().len() >= 200,
            "{} adjectives",
            adjectives().len()
        );
        assert!(nouns().len() >= 300, "{} nouns", nouns().len());
    }

    #[test]
    fn lists_parse_every_line() {
        assert_eq!(adjectives().len(), ADJECTIVES_TXT.lines().count());
        assert_eq!(nouns().len(), NOUNS_TXT.lines().count());
    }
}
