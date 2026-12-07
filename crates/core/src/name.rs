//! Band names: input validation (SPEC §7) and normalization into comparison keys (SPEC §4.1).

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

/// The most characters (Unicode scalar values, not bytes) a trimmed name may have (SPEC §7).
pub const MAX_NAME_CHARS: usize = 100;

/// A name reduced to the keys that names are compared by (SPEC §4.1). Built by [`normalize`].
///
/// `key()` is what classification calls "exact" (same key) and what the cache is keyed by
/// (with the source). `compact()` is the key without spaces, for near matches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct NormalizedName {
    key: String,
    compact: String,
}

impl NormalizedName {
    /// The normalized key: lowercase letters and digits in words separated by single spaces.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The normalized key without spaces (`black bird` → `blackbird`).
    pub fn compact(&self) -> &str {
        &self.compact
    }
}

/// Normalizes a name per SPEC §4.1, or returns `None` if nothing comparable is left (`!!!`).
///
/// 1. Unicode NFKC, then lowercase.
/// 2. Diacritics removed: the name is decomposed (NFD), every combining mark is dropped
///    (`ö` → `o`), and the rest is recomposed.
/// 3. `&` and `+` become the word `and`.
/// 5. Everything that is not a letter, a digit or whitespace is removed (`AC/DC` → `acdc`);
///    whitespace is collapsed to single spaces and trimmed. The result is recomposed (NFC),
///    since characters that met once punctuation was gone may compose.
/// 4. A leading word `the` is removed, unless the next word is `the` too or nothing follows:
///    `The The` stays `the the` and `The` stays `the`, so those bands stay checkable and
///    don't match each other. Running this after rule 5 makes `The. Beatles` → `beatles` and
///    keeps normalization idempotent.
///
/// Does not check length: that is input validation, see [`BandName::parse`].
pub fn normalize(name: &str) -> Option<NormalizedName> {
    let cleaned = clean(name);

    // 5. Whitespace collapsed and trimmed.
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();

    // 4. A leading `the` removed.
    if words.len() >= 2 && words[0] == "the" && words[1] != "the" {
        words.remove(0);
    }

    if words.is_empty() {
        return None;
    }
    Some(NormalizedName {
        key: words.join(" "),
        compact: words.concat(),
    })
}

/// The normalized key without rule 4: a leading `the` is kept. Tells apart spellings that
/// [`normalize`] treats as one name (`The Blackbird` / `Blackbird`), so that variants can
/// offer the other one. `None` when nothing comparable is left.
pub(crate) fn spelling_key(name: &str) -> Option<String> {
    let cleaned = clean(name);
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Rules 1, 2, 3 and 5 of [`normalize`], up to collapsing whitespace, which the callers do
/// when they split the result into words.
fn clean(name: &str) -> String {
    // 1. NFKC, then lowercase.
    let lower = name.nfkc().collect::<String>().to_lowercase();

    // 2. Diacritics removed.
    let plain: String = lower
        .nfd()
        .filter(|&c| canonical_combining_class(c) == 0)
        .nfc()
        .collect();

    // 3. `&` and `+` → `and`; 5. punctuation removed.
    let mut cleaned = String::with_capacity(plain.len());
    for c in plain.chars() {
        match c {
            '&' | '+' => cleaned.push_str(" and "),
            c if c.is_whitespace() => cleaned.push(' '),
            c if c.is_alphanumeric() => cleaned.push(c),
            _ => {}
        }
    }

    // Removing punctuation can bring together characters that compose (Hangul jamo `ᄀ.ᅡ` →
    // `가`). Recompose, so that normalizing a key again changes nothing.
    cleaned.nfc().collect()
}

/// Why a name can't be checked (SPEC §7). The server answers all of these with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// Nothing left after trimming.
    Empty,
    /// More than [`MAX_NAME_CHARS`] characters after trimming.
    TooLong,
    /// The name normalizes to an empty key, e.g. `!!!`: there is nothing to compare.
    NothingToCompare,
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NameError::Empty => "the name is empty",
            NameError::TooLong => "the name is longer than 100 characters",
            NameError::NothingToCompare => "the name has no letters or digits to compare",
        })
    }
}

impl std::error::Error for NameError {}

/// A name a user asked to check, validated per SPEC §7: trimmed, 1–100 characters, and with a
/// non-empty normalized key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandName {
    name: String,
    normalized: NormalizedName,
}

impl BandName {
    /// Trims and validates `input`, then normalizes it.
    pub fn parse(input: &str) -> Result<Self, NameError> {
        let name = input.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(NameError::TooLong);
        }
        let normalized = normalize(name).ok_or(NameError::NothingToCompare)?;
        Ok(BandName {
            name: name.to_owned(),
            normalized,
        })
    }

    /// The name as the user typed it, trimmed.
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// The name's comparison keys.
    pub fn normalized(&self) -> &NormalizedName {
        &self.normalized
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn key(name: &str) -> String {
        normalize(name)
            .unwrap_or_else(|| panic!("{name:?} should normalize"))
            .key()
            .to_owned()
    }

    fn compact(name: &str) -> String {
        normalize(name)
            .unwrap_or_else(|| panic!("{name:?} should normalize"))
            .compact()
            .to_owned()
    }

    // Rule 1: Unicode NFKC, then lowercase.

    #[test]
    fn lowercases() {
        assert_eq!(key("ABBA"), "abba");
        assert_eq!(key("Arctic Monkeys"), "arctic monkeys");
    }

    #[test]
    fn applies_nfkc_to_compatibility_characters() {
        // Fullwidth letters and the "ﬁ" ligature fold to plain ASCII.
        assert_eq!(key("ＡＢＢＡ"), "abba");
        assert_eq!(key("Ben Folds ﬁve"), "ben folds five");
        assert_eq!(key("Blink‐１８２"), "blink182");
    }

    // Rule 2: diacritics removed.

    #[test]
    fn removes_diacritics() {
        assert_eq!(key("Motörhead"), "motorhead");
        assert_eq!(key("Sigur Rós"), "sigur ros");
        assert_eq!(key("Mötley Crüe"), "motley crue");
        assert_eq!(key("Beyoncé"), "beyonce");
    }

    #[test]
    fn removes_diacritics_written_as_combining_marks() {
        // "o" followed by U+0308 COMBINING DIAERESIS, as some sources send it.
        assert_eq!(key("Moto\u{0308}rhead"), "motorhead");
    }

    // Rule 3: `&` and `+` become `and`.

    #[test]
    fn ampersand_and_plus_become_and() {
        assert_eq!(key("Florence + the Machine"), "florence and the machine");
        assert_eq!(key("Florence & the Machine"), "florence and the machine");
        assert_eq!(key("Florence and the Machine"), "florence and the machine");
        assert_eq!(key("Simon&Garfunkel"), "simon and garfunkel");
    }

    // Rule 4: a leading `the ` removed.

    #[test]
    fn removes_a_leading_the() {
        assert_eq!(key("The Beatles"), "beatles");
        assert_eq!(key("the beatles"), "beatles");
        assert_eq!(key("Beatles"), "beatles");
    }

    #[test]
    fn keeps_the_inside_a_name_and_as_a_word_prefix() {
        assert_eq!(key("Florence + the Machine"), "florence and the machine");
        assert_eq!(key("Theatre of Tragedy"), "theatre of tragedy");
        assert_eq!(key("The Theatre"), "theatre");
    }

    #[test]
    fn removes_a_leading_the_after_punctuation_is_gone() {
        assert_eq!(key("The. Beatles"), "beatles");
        assert_eq!(key("\"The\" Beatles"), "beatles");
        assert_eq!(key("The  Beatles"), "beatles");
    }

    #[test]
    fn keeps_names_made_only_of_the() {
        // Removing "the" would make these empty or equal to a different band's name.
        assert_eq!(key("The"), "the");
        assert_eq!(key("The The"), "the the");
        assert_eq!(key("THE THE THE"), "the the the");
    }

    // Rule 5: punctuation removed; whitespace collapsed and trimmed.

    #[test]
    fn removes_punctuation() {
        assert_eq!(key("AC/DC"), "acdc");
        assert_eq!(key("Guns N' Roses"), "guns n roses");
        assert_eq!(key("Guns N’ Roses"), "guns n roses");
        assert_eq!(key("R.E.M."), "rem");
        assert_eq!(key("Blink-182"), "blink182");
        assert_eq!(key("Panic! at the Disco"), "panic at the disco");
        assert_eq!(key("Ke$ha"), "keha");
    }

    #[test]
    fn collapses_and_trims_whitespace() {
        assert_eq!(key("  Black \t  Sabbath \n"), "black sabbath");
        assert_eq!(key("Black\u{00A0}Sabbath"), "black sabbath");
        assert_eq!(key("Black - Sabbath"), "black sabbath");
    }

    #[test]
    fn keeps_letters_of_other_scripts() {
        assert_eq!(key("Ария"), "ария");
        assert_eq!(key("少女時代"), "少女時代");
    }

    #[test]
    fn recomposes_characters_that_meet_once_punctuation_is_gone() {
        // Hangul jamo ᄀ and ᅡ compose to 가 once the "." between them is removed. Without
        // recomposing, the key would change when normalized again (found by proptest).
        assert_eq!(key("ᄀ.ᅡ"), "가");
        assert_eq!(key("\u{113c2}:\u{113b8}"), "\u{113c7}");
    }

    #[test]
    fn nothing_comparable_left_is_none() {
        assert_eq!(normalize("!!!"), None);
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("   "), None);
        assert_eq!(normalize("/ . -"), None);
    }

    #[test]
    fn compact_key_drops_the_spaces() {
        assert_eq!(compact("Black Bird"), "blackbird");
        assert_eq!(compact("Blackbird"), "blackbird");
        assert_eq!(compact("Guns N' Roses"), "gunsnroses");
        assert_eq!(compact("The The"), "thethe");
    }

    #[test]
    fn spelling_key_keeps_a_leading_the() {
        assert_eq!(
            spelling_key("The Blackbird").as_deref(),
            Some("the blackbird")
        );
        assert_eq!(
            spelling_key("the  BLACKBIRD!").as_deref(),
            Some("the blackbird")
        );
        assert_eq!(spelling_key("Blackbird").as_deref(), Some("blackbird"));
        assert_eq!(spelling_key("!!!"), None);
    }

    #[test]
    fn same_band_written_differently_gets_the_same_key() {
        assert_eq!(key("The Blackbird"), key("blackbird"));
        assert_eq!(key("MOTÖRHEAD"), key("Motorhead"));
        assert_eq!(key("AC-DC"), key("ac/dc"));
    }

    // Validation (SPEC §7).

    #[test]
    fn parse_trims_and_keeps_the_typed_name() {
        let name = BandName::parse("  Motörhead ").unwrap();
        assert_eq!(name.as_str(), "Motörhead");
        assert_eq!(name.normalized().key(), "motorhead");
        assert_eq!(name.normalized().compact(), "motorhead");
    }

    #[test]
    fn parse_rejects_empty_names() {
        assert_eq!(BandName::parse(""), Err(NameError::Empty));
        assert_eq!(BandName::parse(" \t\n "), Err(NameError::Empty));
    }

    #[test]
    fn parse_counts_characters_not_bytes() {
        // 100 "ö" are 200 bytes but 100 characters.
        let hundred = "ö".repeat(MAX_NAME_CHARS);
        assert!(BandName::parse(&hundred).is_ok());
        let too_long = "ö".repeat(MAX_NAME_CHARS + 1);
        assert_eq!(BandName::parse(&too_long), Err(NameError::TooLong));
    }

    #[test]
    fn parse_measures_length_after_trimming() {
        let padded = format!("  {}  ", "a".repeat(MAX_NAME_CHARS));
        assert!(BandName::parse(&padded).is_ok());
    }

    #[test]
    fn parse_accepts_a_one_character_name() {
        assert_eq!(BandName::parse("X").unwrap().normalized().key(), "x");
    }

    #[test]
    fn parse_rejects_names_with_nothing_to_compare() {
        assert_eq!(BandName::parse("!!!"), Err(NameError::NothingToCompare));
    }

    #[test]
    fn parse_accepts_names_made_only_of_the() {
        assert_eq!(BandName::parse("The").unwrap().normalized().key(), "the");
        assert_eq!(
            BandName::parse("The The").unwrap().normalized().key(),
            "the the"
        );
    }

    #[test]
    fn normalized_name_serializes_both_keys() {
        let json = serde_json::to_value(normalize("The Black Keys").unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "key": "black keys", "compact": "blackkeys" })
        );
    }

    proptest! {
        #[test]
        fn normalize_never_panics(name in any::<String>()) {
            let _ = normalize(&name);
        }

        #[test]
        fn normalizing_a_key_changes_nothing(name in any::<String>()) {
            if let Some(once) = normalize(&name) {
                let twice = normalize(once.key()).expect("a key normalizes to itself");
                prop_assert_eq!(&twice, &once);
            }
        }

        #[test]
        fn normalizing_a_key_changes_nothing_for_name_like_input(
            name in "(?i)(the |&|\\+|[a-zäöüéñø'./!-]| ){0,30}"
        ) {
            if let Some(once) = normalize(&name) {
                let twice = normalize(once.key()).expect("a key normalizes to itself");
                prop_assert_eq!(&twice, &once);
            }
        }

        #[test]
        fn keys_have_no_stray_whitespace(name in any::<String>()) {
            if let Some(n) = normalize(&name) {
                prop_assert!(!n.key().is_empty());
                prop_assert_eq!(n.key().trim(), n.key());
                prop_assert!(!n.key().contains("  "));
                prop_assert!(n.key().chars().all(|c| c == ' ' || !c.is_whitespace()));
                prop_assert!(!n.compact().chars().any(char::is_whitespace));
                prop_assert_eq!(n.compact(), n.key().replace(' ', ""));
            }
        }

        #[test]
        fn spelling_key_is_the_key_with_a_leading_the_at_most(name in any::<String>()) {
            let spelling = spelling_key(&name);
            prop_assert_eq!(spelling.is_some(), normalize(&name).is_some());
            if let (Some(spelling), Some(n)) = (spelling, normalize(&name)) {
                prop_assert!(
                    spelling == n.key() || spelling == format!("the {}", n.key()),
                    "{:?} / {:?}", spelling, n.key()
                );
            }
        }

        #[test]
        fn parse_accepts_exactly_what_validation_allows(name in any::<String>()) {
            let trimmed = name.trim();
            let expected = if trimmed.is_empty() {
                Err(NameError::Empty)
            } else if trimmed.chars().count() > MAX_NAME_CHARS {
                Err(NameError::TooLong)
            } else if normalize(trimmed).is_none() {
                Err(NameError::NothingToCompare)
            } else {
                Ok(())
            };
            prop_assert_eq!(BandName::parse(&name).map(|_| ()), expected);
        }
    }
}
