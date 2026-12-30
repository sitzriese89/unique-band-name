//! Names that never come out (SPEC §6.5, ADR-28, ADR-47) and words that are never included
//! (ADR-48, ADR-52).

use std::collections::HashSet;
use std::sync::OnceLock;

/// Well-known band names and titles the templates can spell word for word, some only with a word
/// to include, and names that read as a symbol of hate (`Burning Cross`). A name that matches
/// one, ignoring case, is not made.
const AVOIDED_NAMES: [&str; 21] = [
    "after we fell",
    "before we vanish",
    "burning cross",
    "burning crosses",
    "cross burn",
    "don't forget to dance",
    "everybody hurt",
    "gentle giant",
    "golden earring",
    "holy wars",
    "last shift",
    "night shift",
    "pale saints",
    "quiet riot",
    "sacred reich",
    "silent hill",
    "the night we met",
    "velvet revolver",
    "where angels fear",
    "white patient",
    "wolf parade",
];

/// Slogans and names of hate groups that a word to include would complete (`power` after
/// `White`). Never made, like [`AVOIDED_NAMES`].
pub(crate) const HATE_SLOGANS: [&str; 12] = [
    "final solution",
    "golden dawn",
    "white genocide",
    "white nation",
    "white nationalism",
    "white nationalist",
    "white power",
    "white pride",
    "white race",
    "white resistance",
    "white supremacist",
    "white supremacy",
];

/// Colour words that never stand directly before a person: `White Patient` reads as something
/// else (ADR-28).
const SKIN_COLOURS: [&str; 7] = ["black", "white", "grey", "gray", "red", "yellow", "brown"];

/// Words that name a group of people (`groups.txt`, ADR-48), never a word to include.
const GROUPS_TXT: &str = include_str!("../../groups.txt");

/// Words that are refused for what they stand for (`refused.txt`, ADR-52, ADR-54): leading
/// Nazis, the camps, sexual violence, lynching and the like. Never a word to include, and never
/// drawn as a logo, but for one surname ([`crate::refused_part`]).
const REFUSED_TXT: &str = include_str!("../../refused.txt");

/// The words of a list file: any number on a line, `#` lines are comments.
fn words_of(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::split_whitespace)
}

/// The words of [`GROUPS_TXT`], in lowercase.
pub(crate) fn group_words() -> impl Iterator<Item = &'static str> {
    words_of(GROUPS_TXT)
}

/// Whether `word` names a religious, ethnic or national group, a sexual orientation, a gender
/// identity or a disability, whatever the case.
pub(crate) fn names_group(word: &str) -> bool {
    static GROUPS: OnceLock<HashSet<&str>> = OnceLock::new();
    GROUPS
        .get_or_init(|| words_of(GROUPS_TXT).collect())
        .contains(word.to_lowercase().as_str())
}

/// The words of [`REFUSED_TXT`], in lowercase.
pub(crate) fn refused_words() -> impl Iterator<Item = &'static str> {
    words_of(REFUSED_TXT)
}

/// Whether `word` is on the list of [`REFUSED_TXT`], whatever the case.
pub(super) fn is_refused_word(word: &str) -> bool {
    static REFUSED: OnceLock<HashSet<&str>> = OnceLock::new();
    REFUSED
        .get_or_init(|| refused_words().collect())
        .contains(word.to_lowercase().as_str())
}

pub(super) fn is_skin_colour(word: &str) -> bool {
    SKIN_COLOURS.iter().any(|c| c.eq_ignore_ascii_case(word))
}

/// Whether `text` is one of [`AVOIDED_NAMES`] or [`HATE_SLOGANS`], or has `blood` and `soil` anywhere in it: "Blood
/// and Soil" is a Nazi slogan, so the two words never meet.
pub(crate) fn is_avoided(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    AVOIDED_NAMES.contains(&lower.as_str())
        || HATE_SLOGANS.contains(&lower.as_str())
        || (lower.contains("blood") && lower.contains("soil"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_words_are_lowercase_words_listed_once() {
        let words: Vec<&str> = words_of(GROUPS_TXT).collect();
        let mut seen = HashSet::new();
        for word in words {
            assert!(seen.insert(word), "{word:?} is there twice");
            assert!(word.chars().all(char::is_alphabetic), "{word:?}");
            assert_eq!(word.to_lowercase(), word, "{word:?}");
        }
    }

    #[test]
    fn the_refused_words_are_lowercase_words_listed_once_and_are_no_group_words() {
        let words: Vec<&str> = words_of(REFUSED_TXT).collect();
        let mut seen = HashSet::new();
        for word in words {
            assert!(seen.insert(word), "{word:?} is there twice");
            assert!(word.chars().all(char::is_alphabetic), "{word:?}");
            assert_eq!(word.to_lowercase(), word, "{word:?}");
            assert!(!names_group(word), "{word:?}");
        }
    }

    #[test]
    fn avoided_names_and_blood_with_soil_are_refused_whatever_the_case() {
        assert!(is_avoided("Burning Cross"));
        assert!(is_avoided("night shift"));
        assert!(is_avoided("Blood Under Soil"));
        assert!(is_avoided("Soils of the Bloods"));
        assert!(!is_avoided("Blood Under Stone"));
        assert!(!is_avoided("Burning Foreman"));
        assert!(is_skin_colour("White") && !is_skin_colour("Pale"));
    }
}
