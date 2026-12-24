//! The word to include: its validation, and which slots it fits (SPEC §6.5, ADR-47).

use super::ideas::{Kind, List, table};
use super::lexicon::{everyday_verbs, lexicon};
use super::safety::is_skin_colour;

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

/// A word to include and the forms it can take in a slot.
pub(super) struct Include {
    /// As typed, in lowercase.
    pub(super) typed: String,
    /// The forms of its parts of speech, as written in a name: from the word lists, with a skin
    /// colour, which they leave out, as an adjective; for a word they don't have (or only as an
    /// adverb), from the idea lists that hold it; for any other, a noun as typed. A form of an
    /// everyday verb has its plain and past forms besides, and is a noun only if the verb is one.
    forms: Vec<(Kind, String)>,
}

impl Include {
    pub(super) fn new(word: &IncludedWord) -> Include {
        let typed = word.as_str().to_lowercase();
        let lexicon = lexicon();
        let mut forms: Vec<(Kind, String)> = Vec::new();
        let mut add = |kind, form: &str| forms.push((kind, title_case(form)));
        // The word lists leave these colours out; without this they would be nouns.
        if is_skin_colour(&typed) {
            add(Kind::Adjective, &typed);
        }
        for adjective in &lexicon.adjectives {
            if *adjective == typed {
                add(Kind::Adjective, adjective);
            }
        }
        for noun in &lexicon.nouns {
            if noun.singular == typed || noun.plural == Some(typed.as_str()) {
                add(Kind::Noun, noun.singular);
                if let Some(plural) = noun.plural {
                    add(Kind::Plural, plural);
                }
            }
        }
        for verb in &lexicon.verbs {
            if [verb.base, verb.third, verb.past, verb.ing].contains(&typed.as_str()) {
                add(Kind::Verb, verb.base);
                add(Kind::Past, verb.past);
            }
        }
        let everyday: Vec<_> = everyday_verbs()
            .iter()
            .filter(|verb| verb.forms.contains(&typed.as_str()))
            .collect();
        // An everyday verb needs no idea list to be known as a verb.
        if forms.is_empty() && everyday.is_empty() {
            forms = table()
                .iter()
                .flat_map(|idea| &idea.lists)
                .filter_map(|list| Some((list.kind, own(list, &typed)?.to_owned())))
                .collect();
        }
        let only_a_verb = !everyday.is_empty() && !everyday.iter().any(|v| v.is_noun(&typed));
        if forms.is_empty() && !only_a_verb {
            forms.push((Kind::Noun, word_case(word.as_str())));
        }
        for verb in everyday {
            forms.push((Kind::Verb, title_case(verb.base)));
            forms.push((Kind::Past, title_case(verb.past)));
        }
        forms.sort_by(|a, b| a.1.cmp(&b.1));
        Include { typed, forms }
    }

    /// The forms the word may take in a slot of `list`: a word of the list as the list has it,
    /// whatever its part of speech; otherwise the forms of the list's kind.
    pub(super) fn forms_in(&self, list: &List) -> Vec<&str> {
        if let Some(word) = own(list, &self.typed) {
            return vec![word];
        }
        let mut forms: Vec<&str> = self
            .forms
            .iter()
            .filter(|(kind, _)| *kind == list.kind)
            .map(|(_, form)| form.as_str())
            .collect();
        forms.dedup();
        forms
    }
}

/// The word of `list` that is `typed` (lowercase), as the list has it.
fn own(list: &List, typed: &str) -> Option<&'static str> {
    list.words
        .iter()
        .map(|word| word.text)
        .find(|text| text.to_lowercase() == typed)
}

/// `wolves` → `Wolves`. The lists are lowercase ASCII.
fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// A word to include as it goes into a name: as written, with the first letter in upper case
/// (`zephyrine` → `Zephyrine`, `McKay` stays). A first letter whose upper case is another
/// letter (`µ`, the micro sign, would become a Greek `Μ`) stays as it is.
fn word_case(word: &str) -> String {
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
    fn an_unknown_word_keeps_its_letters() {
        assert_eq!(word_case("zephyrine"), "Zephyrine");
        assert_eq!(word_case("McKay"), "McKay", "as written");
        assert_eq!(word_case("zoë"), "Zoë");
        assert_eq!(word_case("ωμέγα"), "Ωμέγα");
        assert_eq!(word_case("µ"), "µ", "no Greek Mu for the micro sign");
    }

    /// The forms of `word` as `kind`.
    fn forms(word: &str, kind: Kind) -> Vec<String> {
        let include = Include::new(&IncludedWord::parse(word).unwrap());
        include
            .forms
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, form)| form.clone())
            .collect()
    }

    #[test]
    fn a_listed_word_has_the_forms_of_its_parts_of_speech() {
        assert_eq!(forms("wolves", Kind::Noun), ["Wolf"]);
        assert_eq!(forms("wolf", Kind::Plural), ["Wolves"]);
        assert_eq!(forms("slept", Kind::Verb), ["Sleep"]);
        assert_eq!(forms("sleeping", Kind::Past), ["Slept"]);
        assert_eq!(forms("hollow", Kind::Adjective), ["Hollow"]);
    }

    #[test]
    fn an_unknown_word_and_an_adverb_are_nouns() {
        assert_eq!(forms("zephyrine", Kind::Noun), ["Zephyrine"]);
        assert_eq!(forms("gently", Kind::Noun), ["Gently"]);
        assert!(forms("zephyrine", Kind::Plural).is_empty());
    }

    /// The word lists lack these verbs (ADR-54).
    #[test]
    fn an_everyday_verb_has_its_forms_and_is_a_noun_only_if_marked_so() {
        assert_eq!(forms("eaten", Kind::Verb), ["Eat"]);
        assert_eq!(forms("eat", Kind::Past), ["Ate"]);
        assert!(forms("eat", Kind::Noun).is_empty());
        assert_eq!(forms("surfs", Kind::Noun), ["Surfs"]);
        assert_eq!(forms("surfs", Kind::Verb), ["Surf"]);
        assert!(forms("fought", Kind::Noun).is_empty());
        // A noun of the word lists stays one.
        assert_eq!(forms("thought", Kind::Past), ["Thought"]);
    }

    #[test]
    fn a_word_the_lists_lack_has_the_kind_of_its_idea_list() {
        // `wreckage` is in a list of the clash and in no word list.
        assert_eq!(forms("wreckage", Kind::Noun), ["Wreckage"]);
    }
}
