//! Shared by the tests of the generator's modules.

pub(super) use std::collections::HashSet;

pub(super) use proptest::prelude::*;

pub(super) use super::api::*;
pub(super) use super::draw::*;
pub(super) use super::fit::*;
pub(super) use super::generated::*;
pub(super) use super::include::*;
pub(super) use super::lexicon::*;
pub(super) use super::patterns::*;
pub(super) use super::safety::*;
pub(super) use super::slots::Slot::{
    Adjective, AdjectiveComma, Adverb, Among, Article, Choice, Compound, Fixed, Mass, Noun as N,
    Nouns as Ns, One, Possessive, Sensory, Subject, Verb as V,
};
pub(super) use super::slots::*;
pub(super) use super::theme::*;
pub(super) use super::*;
pub(super) use crate::name::BandName;

/// The name for `seed` with no word and one candidate: what most tests look at. They check the
/// rules of the draws (kinds, forms, agreement), which every candidate follows, over many seeds;
/// with the default six candidates each would cost six times as much. The tests of the
/// public path ([`generate_name`], [`generate_with`]) and of the selection use the default.
#[cfg(test)]
pub(super) fn generate(seed: u64) -> Generated {
    build(&GenerateOptions {
        seed,
        candidates: Some(1),
        ..GenerateOptions::default()
    })
}

/// One candidate in the chosen `pattern`, never in another (ADR-32): a bounded number of random
/// draws from the seed, and the [`witness`] when they all fail. What [`try_build`] does for each
/// candidate with a chosen pattern; the tests call it to count the draws.
#[cfg(test)]
pub(super) fn in_pattern(
    pattern: usize,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    random_draws: usize,
) -> Result<Generated, GenerateError> {
    let witness = witness(pattern, None, include, lexicon)?;
    let custom = custom_of(include);
    Ok(draws(
        pattern,
        None,
        include,
        &custom,
        lexicon,
        rng,
        random_draws,
        None,
    )
    .unwrap_or(witness))
}

/// The fixed words of the first `{a/b}` slot of the pattern with this id.
pub(super) fn choice_of(id: &str) -> &'static [&'static str] {
    let pattern = table()
        .iter()
        .find(|p| p.id == id)
        .expect("a pattern with that id");
    pattern
        .slots
        .iter()
        .find_map(|slot| match slot {
            Choice(words) => Some(*words),
            _ => None,
        })
        .expect("a choice slot")
}

pub(super) fn numbers() -> &'static [&'static str] {
    choice_of("number-nouns")
}

/// Options without a pattern never fail; the tests that choose one call `crate::generator::generate_with`.
pub(super) fn generate_with(options: &GenerateOptions) -> GeneratedName {
    crate::generator::generate_with(options).expect("options without a pattern always give a name")
}

/// Every word of the names `make` gives for these seeds is of the kind and the form its slot
/// asks for.
pub(super) fn check_slots(make: impl Fn(u64) -> Generated, seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let generated = make(seed);
        let slots = table()[generated.pattern].slots;
        assert_eq!(slots.len(), generated.parts.len());
        for (slot, part) in slots.iter().zip(&generated.parts) {
            let text = generated.text();
            // A plain noun only where the slot allows plain nouns.
            if let (
                N(kinds) | Mass(kinds) | One(kinds) | Ns(kinds),
                Part::Noun(noun) | Part::Nouns(noun),
            ) = (*slot, *part)
            {
                assert!(
                    !noun.kinds.intersects(PLAIN) || kinds.intersects(PLAIN),
                    "{text:?}: plain {}",
                    noun.singular
                );
            }
            match (*slot, *part) {
                (Fixed(want), Part::Fixed(got)) => assert_eq!(want, got),
                (Choice(words), Part::Fixed(got)) => assert!(words.contains(&got)),
                (Article, Part::Fixed(got)) => assert!(["A", "An"].contains(&got)),
                (Adjective | AdjectiveComma, Part::Adjective(_))
                | (Adverb, Part::Adverb(_))
                | (Subject, Part::Subject(_)) => {}
                (Sensory, Part::Adjective(adjective)) => {
                    assert!(adjective.classes.intersects(SENSORY), "{text:?}");
                }
                (V(form, uses), Part::Verb(verb, written)) => {
                    assert!(verb.uses.intersects(uses), "{text:?}: {}", verb.base);
                    let forms: &[Written] = match form {
                        Form::Base => &[Written::Base],
                        Form::Present => &[Written::Base, Written::Third],
                        Form::Past => &[Written::Past],
                        Form::Ing => &[Written::Ing],
                    };
                    assert!(forms.contains(&written), "{text:?}");
                }
                (N(kinds), Part::Noun(noun)) => {
                    assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                }
                (Among(words), Part::Noun(noun)) => assert!(words.contains(&noun.singular)),
                (One(kinds) | Possessive(kinds), Part::Noun(noun)) => {
                    assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                    assert!(noun.plural.is_some(), "{text:?}");
                }
                (Mass(kinds), Part::Noun(noun)) => {
                    assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                    assert!(noun.plural.is_none(), "{text:?}");
                }
                (Ns(kinds), Part::Nouns(noun)) => {
                    assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                    assert!(noun.plural.is_some(), "{text:?}");
                }
                (Compound, Part::Compound(first, second)) => {
                    assert!(compound_first(first), "{text:?}");
                    assert!(compound_second(second), "{text:?}");
                    assert!(joins_well(first.singular, second.singular), "{text:?}");
                }
                (slot, part) => panic!("{slot:?} got {part:?}"),
            }
        }
    }
}

/// The sentence patterns are the last ones in the table.
pub(super) const FIRST_SENTENCE: usize = 26;

// The patterns of M6.3 (ADR-29).

/// The patterns M6.3 added, found by their shape.
pub(super) const AS_MASS: usize = 11;

pub(super) const NUMBER: usize = 12;

pub(super) const POSSESSIVE: usize = 13;

pub(super) const COMMA: usize = 17;

pub(super) const IS: usize = FIRST_SENTENCE + 8;

pub(super) const ADVERB: usize = FIRST_SENTENCE + 9;

/// The verbs that may have the giving use, the same list as `GIVING_VERBS` in
/// `crates/wordlist/src/rules.rs` (ADR-31). The tool gives a verb outside it no `giving`.
pub(super) const GIVING_LIST: &[&str] = &[
    "bring", "give", "show", "send", "tell", "sing", "hand", "lend", "offer", "teach", "grant",
    "fetch", "read", "write",
];

// Options: a word to include (M5.2).

/// Options for the rule tests, with one candidate: they check the rules of the draws over
/// many seeds, which every candidate follows, and six candidates would cost six times as
/// much (see [`generate`]). [`best_of`] has the default number.
pub(super) fn options(seed: u64, word: Option<&str>) -> GenerateOptions {
    GenerateOptions {
        seed,
        word: word.map(|w| IncludedWord::parse(w).unwrap()),
        pattern: None,
        avoid: vec![],
        candidates: Some(1),
        level: None,
    }
}

/// Listed words in several forms and parts of speech (`sent` fits no slot as a past, but
/// its plain form does: "Send Me the Mountain"), and unknown words.
pub(super) const LISTED_WORDS: [&str; 11] = [
    "wolf", "wolves", "slept", "sleeps", "hollow", "iron", "rust", "midnight", "foxes", "sent",
    "gently",
];

/// The forms `word` may take in a name, lowercase: every form of its entries, or the word
/// itself if it is not listed.
pub(super) fn forms_of(word: &str) -> Vec<String> {
    match Include::new(&IncludedWord::parse(word).unwrap(), lexicon()) {
        Include::Listed { parts, .. } => parts.iter().map(|p| p.text().to_lowercase()).collect(),
        Include::Unknown(text) => vec![text.to_lowercase()],
    }
}

// Adjective classes and noun fit (M6.6, ADR-30).

pub(super) fn class_tags(names: &str) -> Tags {
    Tags::parse(names, &CLASS_NAMES).unwrap()
}

// Pattern choice (M6.4, ADR-32).

/// The id of every pattern, in table order. Ids are part of the API and of page URLs: a
/// change here is a breaking change.
pub(super) const PATTERN_IDS: [&str; 36] = [
    "adjective-noun",
    "the-adjective-nouns",
    "adjective-nouns",
    "nouns-of-mass",
    "nouns-of-the-noun",
    "noun-nouns",
    "the-noun-nouns",
    "noun-and-the-nouns",
    "compound",
    "verb-the-noun",
    "verb-the-nouns",
    "adjective-as-mass",
    "number-nouns",
    "possessive-nouns",
    "nouns-in-mass",
    "children-of-the-noun",
    "no-nouns",
    "two-adjectives-nouns",
    "the-idiom-nouns",
    "idiom-noun",
    "the-ordinal-noun",
    "the-adjective-plural",
    "the-agents",
    "the-noun-agents",
    "year-of-the-creature",
    "single-noun",
    "while-pronoun-verb",
    "nouns-verb-the-noun",
    "we-verb-as-nouns",
    "verb-me-the-noun",
    "as-pronoun-verb-beyond-the-noun",
    "as-i-lay-verbing",
    "verbing-with-nouns",
    "a-time-to-verb",
    "the-noun-is-adjective",
    "adverb-verbing",
];

pub(super) fn chosen(seed: u64, word: Option<&str>, id: &str) -> GenerateOptions {
    GenerateOptions {
        pattern: Some(PatternId::parse(id).unwrap()),
        ..options(seed, word)
    }
}

// The idioms and new shapes of M8.5 (ADR-43).

/// `count` names of the pattern, from one candidate each.
pub(super) fn names_of(id: &str, count: u64) -> Vec<Generated> {
    (0..count)
        .map(|seed| {
            try_build(&chosen(seed, None, id)).expect("a pattern with no word gives a name")
        })
        .collect()
}

/// How `word` is placed as a word to include: a bit for each pattern that has a slot for it, and
/// the parts it is found as.
pub(super) fn signature(word: &str) -> String {
    let options = options(0, Some(word));
    let include = include_for(&options, lexicon()).expect("a word");
    let parts = match &include {
        Include::Listed { parts, .. } => {
            let kinds: std::collections::BTreeSet<char> = parts
                .iter()
                .map(|part| match part {
                    Part::Adjective(_) => 'a',
                    Part::Adverb(_) => 'r',
                    Part::Noun(_) => 'n',
                    Part::Nouns(_) => 'N',
                    Part::Verb(..) => 'v',
                    _ => '?',
                })
                .collect();
            kinds.into_iter().collect()
        }
        Include::Unknown(_) => "unknown".to_owned(),
    };
    let patterns = (0..all().len())
        .filter(|&p| !usable_shapes(p, None, Some(&include)).is_empty())
        .fold(0u64, |mask, p| mask | 1 << p);
    format!("{patterns:x} {parts}")
}
