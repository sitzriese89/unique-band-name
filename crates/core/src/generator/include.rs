//! The word to include: its validation, the forms it has in the lists and the slots it fits.

use super::api::GenerateOptions;
use super::draw::{SplitMix64, pick};
use super::generated::Part;
use super::lexicon::Lexicon;
#[cfg(test)]
use super::patterns::all;
use super::patterns::table;
use super::slots::{Slot, verb_forms};
use super::usable_shapes;

/// The most letters a word to include may have.
pub const MAX_WORD_CHARS: usize = 20;

/// A word to include in generated names: one word of 1–20 letters (any script), trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedWord(String);

impl IncludedWord {
    /// Trims and validates `input`.
    pub fn parse(input: &str) -> Result<IncludedWord, WordError> {
        let word = input.trim();
        if word.is_empty() {
            return Err(WordError::Empty);
        }
        if word.chars().count() > MAX_WORD_CHARS {
            return Err(WordError::TooLong);
        }
        if !word.chars().all(char::is_alphabetic) {
            return Err(WordError::NotLetters);
        }
        Ok(IncludedWord(word.to_owned()))
    }

    /// The word as typed, trimmed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a word to include is refused. The API answers all of these with `400` (M5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordError {
    /// Nothing left after trimming.
    Empty,
    /// More than [`MAX_WORD_CHARS`] letters.
    TooLong,
    /// Something other than letters: a space, a digit, punctuation.
    NotLetters,
}

impl std::fmt::Display for WordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WordError::Empty => "the word is empty",
            WordError::TooLong => "the word is longer than 20 letters",
            WordError::NotLetters => "the word must be one word of letters only",
        })
    }
}

impl std::error::Error for WordError {}

/// How a word to include is placed.
pub(super) enum Include {
    /// A word of the lists: every form of every entry with the word as one of its forms
    /// (`wolf` and `wolves` for `wolf`; `sleep`, `sleeps`, `slept`, `sleeping` for `slept`;
    /// `static` is an adjective and a noun), and the form typed, which is preferred.
    Listed { parts: Vec<Part>, typed: String },
    /// An unknown word, in Title case: it goes into a modifier slot.
    Unknown(String),
}

impl Include {
    pub(super) fn new(word: &IncludedWord, lexicon: &'static Lexicon) -> Include {
        let lower = word.as_str().to_lowercase();
        let mut parts = Vec::new();
        for adjective in &lexicon.adjectives {
            if adjective.word == lower {
                parts.push(Part::Adjective(adjective));
            }
        }
        for adverb in &lexicon.adverbs {
            if adverb.word == lower {
                parts.push(Part::Adverb(adverb));
            }
        }
        for noun in &lexicon.nouns {
            if noun.singular == lower || noun.plural == Some(lower.as_str()) {
                parts.push(Part::Noun(noun));
                if noun.plural.is_some() {
                    parts.push(Part::Nouns(noun));
                }
            }
        }
        for verb in &lexicon.verbs {
            if verb_forms(verb).iter().any(|(form, _)| *form == lower) {
                for (_, written) in verb_forms(verb) {
                    parts.push(Part::Verb(verb, written));
                }
            }
        }
        if parts.is_empty() {
            Include::Unknown(word_case(word.as_str()))
        } else {
            Include::Listed {
                parts,
                typed: lower,
            }
        }
    }

    /// Picks where the word goes in `slots`. The form typed gets half the draws when the
    /// slots have one for it; otherwise any form that fits.
    pub(super) fn place(&self, slots: &[Slot], rng: &mut SplitMix64) -> (usize, Part) {
        let placements = self.placements_in(slots);
        if let Include::Listed { typed, .. } = self {
            let as_typed: Vec<(usize, Part)> = placements
                .iter()
                .copied()
                .filter(|(_, part)| part.text().to_lowercase() == *typed)
                .collect();
            if !as_typed.is_empty() && rng.below(2) == 0 {
                return pick(rng, as_typed.into_iter());
            }
        }
        pick(rng, placements.into_iter())
    }

    /// Where the word can go in the first shape of `pattern` (tests).
    #[cfg(test)]
    pub(super) fn placements(&self, pattern: usize) -> Vec<(usize, Part)> {
        self.placements_in(all()[pattern].slots)
    }

    /// Where the word can go in `slots`: a slot index and the part to put there.
    pub(super) fn placements_in(&self, slots: &[Slot]) -> Vec<(usize, Part)> {
        match self {
            Include::Listed { parts, .. } => slots
                .iter()
                .enumerate()
                .flat_map(|(index, slot)| {
                    parts
                        .iter()
                        .filter(|part| slot.accepts(part))
                        .map(move |part| (index, *part))
                })
                .collect(),
            Include::Unknown(_) => slots
                .iter()
                .enumerate()
                // In front of a noun, not after "Is" or "as" ("The Harbor Is Zephyrine").
                .filter(|&(index, slot)| {
                    slot.is_modifier() && slots.get(index + 1).is_some_and(|next| next.is_noun())
                })
                .map(|(index, _)| (index, Part::Custom))
                .collect(),
        }
    }
}

/// How the word to include of `options` is placed: a listed word that fits no slot of any
/// fixed pattern in any form goes in as written, like an unknown word.
pub(super) fn include_for(options: &GenerateOptions, lexicon: &'static Lexicon) -> Option<Include> {
    let include = options
        .word
        .as_ref()
        .map(|word| Include::new(word, lexicon));
    match include {
        Some(Include::Listed { .. })
            if (0..table().len()).all(|p| usable_shapes(p, None, include.as_ref()).is_empty()) =>
        {
            Some(Include::Unknown(word_case(
                options.word.as_ref().expect("a word").as_str(),
            )))
        }
        include => include,
    }
}

/// The text of an unknown word to include, as written.
pub(super) fn custom_of(include: Option<&Include>) -> Option<String> {
    match include {
        Some(Include::Unknown(text)) => Some(text.clone()),
        _ => None,
    }
}

/// A word to include as it goes into a name: as written, with the first letter in upper case
/// (`zephyrine` → `Zephyrine`, `McKay` stays). A first letter whose upper case is another
/// letter (`µ`, the micro sign, would become a Greek `Μ`) stays as it is.
pub(super) fn word_case(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let upper: String = first.to_uppercase().collect();
    let first = if upper.to_lowercase() == first.to_lowercase().to_string() {
        upper
    } else {
        first.to_string()
    };
    first + chars.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    #[test]
    fn words_with_punctuation_are_never_the_included_word() {
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for seed in 0..500 {
                let generated = build(&options(seed, Some(word)));
                let index = generated.included.unwrap();
                assert!(generated.suffix(index).is_empty(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn an_included_adverb_goes_before_a_verb() {
        let mut placed = 0;
        for seed in 0..500 {
            let generated = build(&options(seed, Some("gently")));
            if generated.pattern == ADVERB {
                assert_eq!(generated.part_text(0), "Gently");
                assert_eq!(generated.included, Some(0));
                placed += 1;
            }
        }
        assert!(placed > 0, "gently never went before a verb");
    }

    const UNKNOWN_WORDS: [&str; 3] = ["Zephyrine", "Zoë", "kraken"];

    #[test]
    fn words_to_include_are_one_word_of_letters() {
        assert_eq!(IncludedWord::parse(" wolf ").unwrap().as_str(), "wolf");
        assert!(IncludedWord::parse("Zoë").is_ok(), "any script");
        assert!(IncludedWord::parse("Ωμέγα").is_ok());
        assert!(IncludedWord::parse(&"a".repeat(20)).is_ok());
        assert_eq!(IncludedWord::parse(""), Err(WordError::Empty));
        assert_eq!(IncludedWord::parse("   "), Err(WordError::Empty));
        assert_eq!(
            IncludedWord::parse(&"a".repeat(21)),
            Err(WordError::TooLong)
        );
        for bad in [
            "two words",
            "wolf1",
            "rock-n-roll",
            "wolf!",
            "o'neil",
            "a_b",
        ] {
            assert_eq!(
                IncludedWord::parse(bad),
                Err(WordError::NotLetters),
                "{bad}"
            );
        }
    }

    #[test]
    fn an_included_word_is_always_in_the_name() {
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for seed in 0..200 {
                let name = generate_with(&options(seed, Some(word)));
                let included: Vec<&NameWord> = name.words().iter().filter(|w| w.included).collect();
                assert_eq!(included.len(), 1, "{word}: {:?}", name.name());
                // In one of its forms: "wolf" may come out as "Wolves".
                assert!(
                    forms_of(word).contains(&included[0].text.to_lowercase()),
                    "{word}: {:?}",
                    name.name()
                );
                assert!(included[0].keepable);
                let words: Vec<&str> = name.name().as_str().split(' ').collect();
                assert!(words.contains(&included[0].text.as_str()));
            }
        }
    }

    #[test]
    fn a_listed_word_goes_where_the_generator_could_put_it() {
        let mut placed = 0;
        for word in LISTED_WORDS {
            for seed in 0..300 {
                let generated = build(&options(seed, Some(word)));
                let index = generated.included.unwrap();
                let part = generated.parts[index];
                if generated.custom.is_none() {
                    let slot = table()[generated.pattern].slots[index];
                    assert!(slot.accepts(&part), "{word}: {}", generated.text());
                    placed += 1;
                }
            }
        }
        assert_eq!(placed, LISTED_WORDS.len() * 300, "no listed word fell back");
    }

    #[test]
    fn a_listed_word_takes_its_other_forms_too() {
        // "wolf" is not stuck in "<Adjective> Wolf": it comes out as "Wolves" in other shapes.
        let names: Vec<Generated> = (0..50)
            .map(|seed| build(&options(seed, Some("wolf"))))
            .collect();
        let patterns: HashSet<usize> = names.iter().map(|g| g.pattern).collect();
        assert!(patterns.len() >= 4, "{} patterns", patterns.len());
        let texts: Vec<String> = names
            .iter()
            .map(|g| g.word_text(g.included.unwrap()))
            .collect();
        let typed = texts.iter().filter(|t| *t == "Wolf").count();
        assert!(typed > 0 && typed < 50, "{typed} of 50 as typed");
        // The typed form is preferred: more than its plain share.
        let plural = (0..200)
            .filter(|seed| {
                let name = generate_with(&options(*seed, Some("wolves")));
                name.words()
                    .iter()
                    .any(|w| w.included && w.text == "Wolves")
            })
            .count();
        assert!(plural > 120, "{plural} of 200 as typed");
    }

    #[test]
    fn an_included_present_verb_agrees_with_its_pronoun() {
        let mut checked = 0;
        for word in ["sleep", "sleeps", "slept"] {
            for seed in 0..300 {
                let text = generate_with(&options(seed, Some(word)))
                    .into_name()
                    .as_str()
                    .to_owned();
                let words: Vec<&str> = text.split(' ').collect();
                for pair in words.windows(2) {
                    match pair {
                        ["She" | "He", verb] if verb.starts_with("Sleep") => {
                            assert_eq!(*verb, "Sleeps", "{text}");
                            checked += 1;
                        }
                        ["I" | "We" | "You" | "They", verb] if verb.starts_with("Sleep") => {
                            assert!(*verb == "Sleep" || *verb == "Slept", "{text}");
                        }
                        _ => {}
                    }
                }
                assert!(!is_avoided(&text), "{text}");
            }
        }
        assert!(checked > 10, "{checked} third person forms");
    }

    #[test]
    fn an_unknown_word_goes_as_written_in_front_of_a_noun() {
        for seed in 0..300 {
            let generated = build(&options(seed, Some("zephyrine")));
            let index = generated.included.unwrap();
            assert!(matches!(generated.parts[index], Part::Custom));
            assert_eq!(generated.word_text(index), "Zephyrine");
            assert!(
                matches!(
                    generated.parts.get(index + 1),
                    Some(Part::Noun(_) | Part::Nouns(_))
                ),
                "{}",
                generated.text()
            );
        }
    }

    #[test]
    fn an_unknown_word_keeps_its_letters() {
        assert_eq!(word_case("zephyrine"), "Zephyrine");
        assert_eq!(word_case("McKay"), "McKay", "as written");
        assert_eq!(word_case("zoë"), "Zoë");
        assert_eq!(word_case("ωμέγα"), "Ωμέγα");
        assert_eq!(word_case("µ"), "µ", "no Greek Mu for the micro sign");
    }

    #[test]
    fn a_word_goes_into_the_slot_of_the_chosen_pattern() {
        let name = |id: &str, word: &str| {
            generate_with(&chosen(3, Some(word), id))
                .name()
                .as_str()
                .to_owned()
        };
        assert_eq!(
            name("nouns-of-mass", "wolf").split(' ').next(),
            Some("Wolves")
        );
        assert_eq!(
            name("adjective-noun", "zephyrine").split(' ').next(),
            Some("Zephyrine")
        );
        assert!(name("two-adjectives-nouns", "cold").contains("Cold"));
        assert!(name("verb-me-the-noun", "sent").starts_with("Send Me the "));
        assert!(name("adverb-verbing", "gently").starts_with("Gently "));
    }

    fn fits(id: &str, word: &str) -> bool {
        chosen(0, Some(word), id).check().is_ok()
    }

    #[test]
    fn a_word_that_fits_no_slot_of_the_pattern_is_refused() {
        // A pattern with no noun slot, or no slot of the part of speech of the word.
        assert!(!fits("compound", "wolf"));
        assert!(!fits("compound", "zephyrine"));
        assert!(!fits("while-pronoun-verb", "wolf"));
        assert!(!fits("number-nouns", "hollow"));
        assert!(!fits("adverb-verbing", "wolf"));
        // A noun that is a mass noun fits no plural slot, a countable one no mass slot.
        assert!(!fits("nouns-in-mass", "midnight"));
        assert!(fits("nouns-of-mass", "midnight"));
        assert!(!fits("nouns-of-mass", "hollow"));
        // Never in a slot that writes punctuation (ADR-29).
        assert!(!fits("possessive-nouns", "zephyrine"));
        assert!(fits("possessive-nouns", "wolf"));
        assert!(fits("two-adjectives-nouns", "cold"));
        // The kinds of the slot: no person is the object of a verb.
        assert!(!fits("verb-the-noun", "widow"));
        assert!(fits("verb-the-noun", "wolf"));
    }

    #[test]
    fn an_unknown_word_fills_only_a_modifier_in_front_of_a_noun() {
        for (id, fit) in [
            ("adjective-noun", true),
            ("the-adjective-nouns", true),
            ("two-adjectives-nouns", true),
            ("noun-nouns", true),
            ("the-noun-nouns", true),
            ("the-noun-is-adjective", false),
            ("adjective-as-mass", false),
            ("no-nouns", false),
            ("nouns-of-mass", false),
            ("compound", false),
            ("while-pronoun-verb", false),
        ] {
            assert_eq!(fits(id, "Zephyrine"), fit, "{id}");
        }
    }

    #[test]
    fn an_adjective_fits_a_pattern_that_has_a_noun_it_suits() {
        // `rebellious` is a `character` adjective: it fits a person or a creature (ADR-30).
        assert!(fits("the-adjective-nouns", "rebellious"));
        let name = generate_with(&chosen(1, Some("rebellious"), "adjective-nouns"));
        assert!(name.name().as_str().contains("Rebellious"));
        // In `The <Noun> Is <Adjective>` the subject is never a person: a creature, an
        // object, a place or nature carries it.
        assert!(fits("the-noun-is-adjective", "rebellious"));
    }

    #[test]
    fn the_answer_does_not_depend_on_the_seed() {
        let words = [
            "wolf",
            "wolves",
            "slept",
            "hollow",
            "midnight",
            "gently",
            "zephyrine",
            "sent",
        ];
        for id in PATTERN_IDS {
            for word in words {
                let expected = fits(id, word);
                for seed in [1, 2, 3, 99, u64::MAX] {
                    let result = crate::generator::generate_with(&chosen(seed, Some(word), id));
                    assert_eq!(result.is_ok(), expected, "{id} {word} seed {seed}");
                    if let Err(error) = result {
                        assert_eq!(error, GenerateError::WordDoesNotFit);
                    }
                }
            }
        }
    }

    /// Every form of every word of the lists.
    fn every_listed_word() -> Vec<&'static str> {
        let lexicon = lexicon();
        let mut words: Vec<&str> = lexicon.adjectives.iter().map(|a| a.word).collect();
        words.extend(lexicon.adverbs.iter().map(|a| a.word));
        for noun in &lexicon.nouns {
            words.push(noun.singular);
            words.extend(noun.plural);
        }
        for verb in &lexicon.verbs {
            words.extend(verb_forms(verb).map(|(form, _)| form));
        }
        words
    }

    #[test]
    fn a_word_that_has_a_slot_always_gives_a_name_in_that_pattern() {
        // The core of ADR-32: for every word of the lists and every pattern, either no slot
        // takes the word, or a name is found, and it is found by the witness alone, so no seed
        // can leave the pattern without one.
        let lexicon = lexicon();
        let (mut fitting, mut refused) = (0, 0);
        for word in every_listed_word() {
            let options = options(0, Some(word));
            let include = include_for(&options, lexicon);
            let custom = custom_of(include.as_ref());
            for (index, pattern) in table().iter().enumerate() {
                if include.as_ref().unwrap().placements(index).is_empty() {
                    refused += 1;
                    continue;
                }
                fitting += 1;
                let generated = in_pattern(index, include.as_ref(), lexicon, &mut SplitMix64(0), 0)
                    .unwrap_or_else(|_| panic!("{word} in {}: no witness", pattern.id));
                assert_eq!(generated.pattern, index);
                assert!(custom.is_some() || generated.included.is_some());
            }
        }
        assert!(
            fitting > 10_000 && refused > 10_000,
            "{fitting} fit, {refused} do not"
        );
    }

    #[test]
    fn a_word_to_include_ignores_the_limits() {
        // "Inveterate" has four syllables, over the limit of an adjective slot, and goes in.
        let name = crate::generator::generate_with(&GenerateOptions {
            seed: 3,
            word: Some(IncludedWord::parse("inveterate").unwrap()),
            pattern: Some(PatternId::parse("adjective-noun").unwrap()),
            ..GenerateOptions::default()
        })
        .unwrap();
        assert!(
            name.name().as_str().contains("Inveterate"),
            "{}",
            name.name().as_str()
        );
    }

    /// How every word placed before the lists held any word back (M10.3, ADR-46).
    const BEFORE: &str = include_str!("testdata/words_before_m10_3.txt");

    #[test]
    fn a_held_back_word_is_still_known() {
        // Every form of every word of the lists of that time: a word to include in the same
        // patterns, as the same parts. Held back only says that the generator does not draw it.
        let mut checked = 0;
        for line in BEFORE.lines().filter(|l| !l.starts_with('#')) {
            let (expected, words) = line.split_once(" | ").expect("`signature | words`");
            for word in words.split(' ') {
                assert_eq!(signature(word), expected, "{word}");
                checked += 1;
            }
        }
        assert!(checked > 10_000, "{checked} words");
    }

    #[test]
    fn a_held_back_word_gets_into_a_name() {
        // "Gerbil" is never drawn, and is still a noun to the generator: it comes out in its own
        // forms, where the generator could have put it.
        let lexicon = lexicon();
        let gerbil = lexicon
            .nouns
            .iter()
            .find(|n| n.singular == "gerbil")
            .unwrap();
        assert!(!gerbil.drawn);
        for seed in 0..100 {
            let generated = build(&options(seed, Some("gerbil")));
            let index = generated.included.expect("placed as a listed word");
            assert!(generated.custom.is_none());
            assert!(matches!(
                generated.parts[index],
                Part::Noun(n) | Part::Nouns(n) if n.singular == "gerbil"
            ));
        }
    }
}
