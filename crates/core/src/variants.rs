//! Name variants (SPEC §6.2): close alternatives to suggest when a name is taken.

use std::collections::HashSet;

use crate::name::{BandName, spelling_key};

/// The most variants [`variants`] returns.
pub const MAX_VARIANTS: usize = 8;

/// Words a band name can end with, in the order they are offered. A name that already ends
/// with one is offered without it and with each of the others instead.
pub const SUFFIXES: &[&str] = &[
    "Band",
    "Collective",
    "Club",
    "Project",
    "Society",
    "Experience",
];

/// Close alternatives to `name`, most natural first (SPEC §6.2):
///
/// 1. with or without a leading "The" (`Blackbird` → `The Blackbird`, `The Strokes` →
///    `Strokes`);
/// 2. the last word in the other number (`Blackbirds`, `The Stroke`), when it ends in a
///    lowercase ASCII letter (so not `ABBA`, `R.E.M.` or `Blink-182`);
/// 3. without a suffix from [`SUFFIXES`] the name ends with, then with each suffix in table
///    order.
///
/// Added words are lowercase when the name is all lowercase, uppercase when it is several
/// all-uppercase words, and Title case otherwise. Whitespace is collapsed.
///
/// At most [`MAX_VARIANTS`]. Every variant is a valid [`BandName`] (too-long ones are left
/// out), none is the input respelled (same key with the same leading "the"), and no two share
/// a normalized key. The "The" variant is the one that can share the input's key: it checks
/// the same as the input, since normalization ignores a leading "The" (ADR-10).
pub fn variants(name: &BandName) -> Vec<BandName> {
    let words: Vec<&str> = name.as_str().split_whitespace().collect();
    let base = words.join(" ");
    let case = Case::of(&words);

    let mut candidates = Vec::new();

    // 1. With or without "The".
    if words.len() > 1 && words[0].eq_ignore_ascii_case("the") {
        candidates.push(words[1..].join(" "));
    } else {
        candidates.push(format!("{} {base}", case.apply("The")));
    }

    // 2. Plural or singular.
    if let Some((last, rest)) = words.split_last()
        && let Some(other) = other_number(last)
    {
        let mut changed = rest.to_vec();
        changed.push(&other);
        candidates.push(changed.join(" "));
    }

    // 3. Suffixes.
    let (last, rest) = words.split_last().expect("a valid name has a word");
    let ends_with_suffix = SUFFIXES.iter().any(|s| last.eq_ignore_ascii_case(s))
        && rest.iter().any(|w| !w.eq_ignore_ascii_case("the"));
    let stem = if ends_with_suffix {
        let stem = rest.join(" ");
        candidates.push(stem.clone());
        stem
    } else {
        base
    };
    for suffix in SUFFIXES {
        if !last.eq_ignore_ascii_case(suffix) {
            candidates.push(format!("{stem} {}", case.apply(suffix)));
        }
    }

    let own = spelling_key(name.as_str());
    let mut keys = HashSet::new();
    candidates
        .iter()
        .filter_map(|c| BandName::parse(c).ok())
        .filter(|v| spelling_key(v.as_str()) != own)
        .filter(|v| keys.insert(v.normalized().key().to_owned()))
        .take(MAX_VARIANTS)
        .collect()
}

/// How to write the words a variant adds.
#[derive(Clone, Copy)]
enum Case {
    Lower,
    Upper,
    Title,
}

impl Case {
    fn of(words: &[&str]) -> Case {
        let chars = || words.iter().flat_map(|w| w.chars());
        let lower = chars().any(char::is_lowercase);
        let upper = chars().any(char::is_uppercase);
        match (lower, upper) {
            (true, false) => Case::Lower,
            // A single all-caps word is usually an acronym (ABBA, R.E.M.), not shouting.
            (false, true) if words.len() > 1 => Case::Upper,
            _ => Case::Title,
        }
    }

    fn apply(self, word: &str) -> String {
        match self {
            Case::Lower => word.to_lowercase(),
            Case::Upper => word.to_uppercase(),
            Case::Title => word.to_owned(),
        }
    }
}

/// `word` in the other number by English spelling: singular if it looks plural, else plural.
/// `None` unless it ends in a lowercase ASCII letter, and for words ending in `us` or `is`
/// (`Genesis`, `Chorus`), whose number spelling can't tell.
fn other_number(word: &str) -> Option<String> {
    if !word.ends_with(|c: char| c.is_ascii_lowercase()) || word.eq_ignore_ascii_case("the") {
        return None;
    }
    let ends = |suffixes: &[&str]| suffixes.iter().any(|s| word.ends_with(s));
    let cut = |n: usize| word[..word.len() - n].to_owned();

    if ends(&["us", "is"]) {
        return None;
    }
    let other = if word.ends_with("ies") && word.chars().count() > 4 {
        cut(3) + "y"
    } else if ends(&["sses", "xes", "zzes", "ches", "shes"]) {
        cut(2)
    } else if word.ends_with('s') && !word.ends_with("ss") {
        cut(1)
    } else if ends(&["s", "x", "z", "ch", "sh"]) {
        format!("{word}es")
    } else if word.ends_with('y') && !ends(&["ay", "ey", "iy", "oy", "uy"]) {
        cut(1) + "ies"
    } else {
        format!("{word}s")
    };
    (!other.is_empty()).then_some(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn of(name: &str) -> Vec<String> {
        let name = BandName::parse(name).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        variants(&name)
            .iter()
            .map(|v| v.as_str().to_owned())
            .collect()
    }

    // The cases from the issue (#13).

    #[test]
    fn blackbird_gets_the_and_a_plural() {
        let v = of("Blackbird");
        assert!(v.contains(&"The Blackbird".to_owned()), "{v:?}");
        assert!(v.contains(&"Blackbirds".to_owned()), "{v:?}");
    }

    #[test]
    fn the_strokes_loses_the_and_gets_a_singular() {
        let v = of("The Strokes");
        assert!(v.contains(&"Strokes".to_owned()), "{v:?}");
        assert!(v.contains(&"The Stroke".to_owned()), "{v:?}");
    }

    // The full list and its order: "The", then number, then suffixes from the table.

    #[test]
    fn blackbird_lists_the_number_then_suffixes_in_table_order() {
        assert_eq!(
            of("Blackbird"),
            [
                "The Blackbird",
                "Blackbirds",
                "Blackbird Band",
                "Blackbird Collective",
                "Blackbird Club",
                "Blackbird Project",
                "Blackbird Society",
                "Blackbird Experience",
            ]
        );
    }

    #[test]
    fn the_strokes_keeps_its_the_on_the_other_variants() {
        assert_eq!(
            of("The Strokes"),
            [
                "Strokes",
                "The Stroke",
                "The Strokes Band",
                "The Strokes Collective",
                "The Strokes Club",
                "The Strokes Project",
                "The Strokes Society",
                "The Strokes Experience",
            ]
        );
    }

    // "The".

    #[test]
    fn the_is_matched_in_any_case() {
        assert_eq!(of("the strokes")[0], "strokes");
        assert_eq!(of("THE STROKES")[0], "STROKES");
    }

    #[test]
    fn a_word_starting_with_the_is_not_the() {
        assert_eq!(of("Theatre")[0], "The Theatre");
    }

    #[test]
    fn the_the_can_lose_its_first_the() {
        assert_eq!(of("The The")[0], "The");
    }

    // Plural and singular.

    #[test]
    fn plurals_follow_english_spelling() {
        assert!(of("Kiss").contains(&"Kisses".to_owned()));
        assert!(of("Fox").contains(&"Foxes".to_owned()));
        assert!(of("Church").contains(&"Churches".to_owned()));
        assert!(of("Butterfly").contains(&"Butterflies".to_owned()));
        assert!(of("Cowboy").contains(&"Cowboys".to_owned()));
    }

    #[test]
    fn singulars_follow_english_spelling() {
        assert!(of("Horses").contains(&"Horse".to_owned()));
        assert!(of("Boxes").contains(&"Box".to_owned()));
        assert!(of("Classes").contains(&"Class".to_owned()));
        assert!(of("Fireflies").contains(&"Firefly".to_owned()));
        assert!(of("Guns N' Roses").contains(&"Guns N' Rose".to_owned()));
    }

    #[test]
    fn only_the_last_word_changes_number() {
        assert!(of("Arctic Monkeys").contains(&"Arctic Monkey".to_owned()));
        assert!(of("Black Keys").contains(&"Black Key".to_owned()));
    }

    #[test]
    fn no_number_change_for_acronyms_digits_or_other_scripts() {
        for name in ["ABBA", "R.E.M.", "Blink-182", "Ария", "少女時代"] {
            let v = of(name);
            assert_eq!(v[0], format!("The {name}"), "{name}: {v:?}");
            assert_eq!(v[1], format!("{name} Band"), "{name}: {v:?}");
        }
    }

    // Suffixes.

    #[test]
    fn a_name_with_a_suffix_can_lose_it_or_swap_it() {
        assert_eq!(
            of("Blackbird Band"),
            [
                "The Blackbird Band",
                "Blackbird Bands",
                "Blackbird",
                "Blackbird Collective",
                "Blackbird Club",
                "Blackbird Project",
                "Blackbird Society",
                "Blackbird Experience",
            ]
        );
    }

    #[test]
    fn a_name_that_is_only_a_suffix_keeps_it() {
        let v = of("Band");
        assert!(!v.iter().any(|v| v.is_empty()));
        assert!(v.contains(&"Band Collective".to_owned()), "{v:?}");
    }

    #[test]
    fn added_words_are_title_case_unless_the_name_is_all_lowercase_or_shouted() {
        // Single all-caps words are usually acronyms (ABBA, R.E.M.): Title case.
        assert_eq!(&of("ABBA")[..2], ["The ABBA", "ABBA Band"]);
        assert_eq!(&of("Ария")[..2], ["The Ария", "Ария Band"]);
        assert_eq!(
            &of("blackbird")[..3],
            ["the blackbird", "blackbirds", "blackbird band"]
        );
        assert_eq!(
            &of("BLACK BIRD")[..2],
            ["THE BLACK BIRD", "BLACK BIRD BAND"]
        );
    }

    // Limits.

    #[test]
    fn variants_longer_than_the_limit_are_left_out() {
        // 97 characters: "The " (4 more) and " Band" (5 more) would pass 100, a plural doesn't.
        let long = format!("Blackbird{}", "d".repeat(88));
        let name = BandName::parse(&long).unwrap();
        let v: Vec<_> = variants(&name)
            .iter()
            .map(|v| v.as_str().to_owned())
            .collect();
        assert_eq!(v, [format!("{long}s")]);
    }

    #[test]
    fn a_name_at_the_limit_can_still_lose_its_the() {
        let long = format!("The {}", "x".repeat(96));
        let v = of(&long);
        assert_eq!(v, ["x".repeat(96)]);
    }

    #[test]
    fn variants_are_valid_band_names_with_their_own_keys() {
        for v in variants(&BandName::parse("The Strokes").unwrap()) {
            assert_eq!(BandName::parse(v.as_str()).as_ref(), Ok(&v));
        }
    }

    fn check_invariants(input: &BandName) -> Result<(), TestCaseError> {
        let out = variants(input);
        prop_assert!(out.len() <= MAX_VARIANTS);
        let own = spelling_key(input.as_str());
        let mut keys = HashSet::new();
        for v in &out {
            // A valid name, and the one its text parses to.
            let reparsed = BandName::parse(v.as_str());
            prop_assert_eq!(reparsed.as_ref(), Ok(v));
            // Never the input, not even respelled.
            prop_assert_ne!(spelling_key(v.as_str()), own.clone());
            // No duplicates by normalized key.
            prop_assert!(keys.insert(v.normalized().key().to_owned()), "{:?}", out);
        }
        // Deterministic.
        prop_assert_eq!(variants(input), out);
        Ok(())
    }

    proptest! {
        #[test]
        fn invariants_hold_for_any_name(name in any::<String>()) {
            if let Ok(name) = BandName::parse(&name) {
                check_invariants(&name)?;
            }
        }

        #[test]
        fn invariants_hold_for_name_like_input(
            name in "(?i)(the |band |club |[a-zäö'.&!-]{1,8}(s|es|ies|y|x|ch)? ){1,14}"
        ) {
            if let Ok(name) = BandName::parse(&name) {
                check_invariants(&name)?;
            }
        }
    }
}
