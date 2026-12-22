//! The public types around a generated name: what to ask for and what comes back.

use super::include::IncludedWord;
use super::level::Level;
use super::lexicon::WordList;
use super::patterns::all;
use super::theme::THEME_NAMES;
use super::try_build;
use crate::name::BandName;

/// A pattern the visitor chose, by its id (SPEC §6.5, ADR-32). Parse it with
/// [`PatternId::parse`]; [`patterns`] lists them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternId(pub(super) usize);

impl PatternId {
    /// The pattern with this id, after trimming; ids are lowercase and exact.
    pub fn parse(input: &str) -> Result<PatternId, PatternError> {
        let id = input.trim();
        if id.is_empty() {
            return Err(PatternError::Empty);
        }
        all()
            .iter()
            .position(|pattern| pattern.id == id)
            .map(PatternId)
            .ok_or(PatternError::Unknown)
    }

    /// The id, as the API and the page URL spell it.
    pub fn as_str(&self) -> &'static str {
        all()[self.0].id
    }

    /// The label for the page.
    pub fn label(&self) -> &'static str {
        all()[self.0].label
    }

    /// The weight of the pattern in `patterns.txt`, out of 100 over all patterns: the share it
    /// should have when the pattern is drawn rather than chosen. The share it has is lower for
    /// a small pool of names ([`PatternId::pool`], ADR-36).
    pub fn weight(&self) -> usize {
        all()[self.0].weight
    }

    /// An estimate of how many names the pattern can make: the product of the number of words
    /// each slot takes, ignoring the rules between slots. It sets the weight the pattern is
    /// drawn with (ADR-36).
    pub fn pool(&self) -> u64 {
        all()[self.0].pool as u64
    }
}

/// Why a pattern id is refused. The API answers both with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternError {
    /// Nothing left after trimming.
    Empty,
    /// Not the id of any pattern.
    Unknown,
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PatternError::Empty => "the pattern is empty",
            PatternError::Unknown => "there is no pattern with that id",
        })
    }
}

impl std::error::Error for PatternError {}

/// A pattern as the page lists it: the id (stable, kebab-case), a short label and a name of
/// that shape. The weight stays inside the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub example: &'static str,
}

/// Every pattern, in table order.
pub fn patterns() -> Vec<PatternInfo> {
    all()
        .iter()
        .map(|pattern| PatternInfo {
            id: pattern.id,
            label: pattern.label,
            example: pattern.example,
        })
        .collect()
}

/// What to generate: the seed, a word to include and a pattern to use.
#[derive(Debug, Clone, Default)]
pub struct GenerateOptions {
    pub seed: u64,
    pub word: Option<IncludedWord>,
    /// Without one, the pattern is drawn by weight. With one, the name always has that shape.
    pub pattern: Option<PatternId>,
    /// Patterns not to draw, when the pattern is drawn: the server passes the patterns of the
    /// earlier tries of a request, so the tries differ in shape. Ignored with a chosen
    /// pattern. When every pattern that can take the word is avoided, the avoiding is dropped.
    /// The fallback (`<Word> <Nouns>`, only when a word leaves too few choices) ignores it.
    pub avoid: Vec<PatternId>,
    /// How long the name is (ADR-44). Without one, the pattern is drawn as always and the name has
    /// the shape of a fixed pattern. With one, the name has that level, from the fixed patterns and
    /// the grammar ones by weight. With a chosen pattern, the pattern is used as always and the
    /// level must be one of its shapes: otherwise [`GenerateError::LevelDoesNotFit`].
    pub level: Option<Level>,
    /// How many candidate names are built for the seed before one is kept (ADR-38); without
    /// a value, [`CANDIDATES`](super::score::CANDIDATES). 1 keeps the first, as before best of N.
    /// For measuring the step: no caller of the API sets it. 0 counts as 1.
    pub candidates: Option<usize>,
}

impl GenerateOptions {
    /// Whether these options can give a name, whatever the seed: `Err` only for a chosen
    /// pattern that cannot hold the word, or a level that no name can have with the pattern or the
    /// word (see [`GenerateError`]). [`generate_with`](super::generate_with) gives an
    /// error for exactly these options and for no others, so a caller can refuse a request
    /// before it starts.
    pub fn check(&self) -> Result<(), GenerateError> {
        let one = GenerateOptions {
            candidates: Some(1),
            ..self.clone()
        };
        try_build(&one).map(drop)
    }
}

/// Why a name cannot be made from the options (ADR-32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerateError {
    /// The chosen pattern has no slot the word can go into, or none where a name can be made
    /// with it. Never given without both a pattern and a word.
    WordDoesNotFit,
    /// The level asks for what the pattern cannot make (a chosen pattern with no shape of the
    /// level), or no name of the level can hold the word. Never given without a level.
    LevelDoesNotFit,
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GenerateError::WordDoesNotFit => "the word does not fit the pattern",
            GenerateError::LevelDoesNotFit => "no name of that level fits",
        })
    }
}

impl std::error::Error for GenerateError {}

/// A generated name and its words.
#[derive(Debug, Clone)]
pub struct GeneratedName {
    pub(super) name: BandName,
    pub(super) pattern: PatternId,
    pub(super) words: Vec<NameWord>,
    pub(super) content_words: Vec<ContentWord>,
    pub(super) score: u32,
    pub(super) theme: Option<Theme>,
}

impl GeneratedName {
    pub fn name(&self) -> &BandName {
        &self.name
    }

    /// The name's words in order; joined by spaces, they are the name.
    pub fn words(&self) -> &[NameWord] {
        &self.words
    }

    /// The pattern the name was made from, drawn or chosen.
    pub fn pattern(&self) -> PatternId {
        self.pattern
    }

    /// The content words in order, for measuring the generator (SPEC §6.5).
    pub fn content_words(&self) -> &[ContentWord] {
        &self.content_words
    }

    /// The score of the name (ADR-38), 1 or more: what the candidates of a seed were
    /// ranked by. For measuring the generator.
    pub fn score(&self) -> u32 {
        self.score
    }

    /// The theme the name was drawn with (ADR-41), if it has one: most of its words are of it,
    /// but not all (a word may be off the theme, and a slot may have no word of it). For
    /// measuring the generator; the API does not show it.
    pub fn theme(&self) -> Option<Theme> {
        self.theme
    }

    pub fn into_name(self) -> BandName {
        self.name
    }
}

/// A word of a generated name that is not a frame word: one drawn from the lists, or the
/// word to include when it is not in them. The fixed words of a pattern (`The`, `of`, `As`,
/// `Seven`, `A`), pronouns and numbers are not content words, and neither is the punctuation
/// a slot writes after a word (`'s`, `,`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentWord {
    /// The word as written in the name, in lowercase and without punctuation: `wolves`,
    /// `sunbear` (a compound is one word).
    pub text: String,
    /// The words of the lists it is made of, by base form: `wolf`; `sun` and `bear`. The
    /// included word, when it is not listed, is its own lemma.
    pub lemmas: Vec<Lemma>,
    /// Whether the word is of the theme of the name (ADR-41): one of its words, for a compound.
    /// Always false in a name without a theme, and for the word to include when it is not
    /// listed.
    pub on_theme: bool,
}

impl ContentWord {
    /// Whether the word is of a list whose words can have a theme: an adjective or a noun (a
    /// compound too). Verbs, adverbs and a word to include that is not listed cannot.
    pub fn can_have_theme(&self) -> bool {
        self.lemmas
            .iter()
            .any(|lemma| matches!(lemma.list, Some(WordList::Adjectives | WordList::Nouns)))
    }
}

/// A theme of the word lists (ADR-41): a world, such as the sea or the night, that a name draws
/// most of its words from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Theme(pub(super) usize);

impl Theme {
    /// Every theme, in the order of the word lists.
    pub fn all() -> impl Iterator<Item = Theme> {
        (0..THEME_NAMES.len()).map(Theme)
    }

    /// The name as written in the lists: `sea`.
    pub fn as_str(&self) -> &'static str {
        THEME_NAMES[self.0]
    }
}

/// A word by its base form and the list it is from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lemma {
    /// `None` for a word to include that is not in the lists.
    pub list: Option<WordList>,
    /// The base form: the singular of a noun, the plain form of a verb.
    pub word: String,
}

/// One word of a generated name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameWord {
    /// The word as written in the name: `Wolves`, `of`, `Moonharbor`.
    pub text: String,
    /// Whether the page offers to keep it: a word of the lists or the included word, not a
    /// fixed word or pronoun of the pattern (`The`, `of`, `While`, `She`).
    pub keepable: bool,
    /// Whether it is the word the options asked to include, in the form shown (a typed
    /// `wolf` may show as `Wolves`).
    pub included: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    #[test]
    fn pattern_ids_are_stable_unique_and_kebab_case() {
        let ids: Vec<&str> = patterns().iter().map(|p| p.id).collect();
        assert_eq!(ids[..PATTERN_IDS.len()], PATTERN_IDS);
        assert_eq!(
            ids[PATTERN_IDS.len()..],
            ["phrase-grammar", "sentence-grammar"]
        );
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        for id in ids {
            assert!(
                id.split('-')
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase())),
                "{id}"
            );
        }
    }

    #[test]
    fn every_pattern_has_a_label_and_an_example_of_its_shape() {
        for (pattern, info) in table().iter().zip(patterns()) {
            assert!(
                !info.label.is_empty() && info.label.len() <= 40,
                "{}",
                info.id
            );
            assert_eq!(info.label, pattern.label);
            // One written word per slot: the example has the shape of the pattern.
            assert_eq!(
                info.example.split(' ').count(),
                pattern.slots.len(),
                "{}: {}",
                info.id,
                info.example
            );
            assert!(BandName::parse(info.example).is_ok(), "{}", info.id);
        }
    }

    #[test]
    fn a_pattern_id_is_trimmed_and_exact() {
        for (index, id) in PATTERN_IDS.iter().enumerate() {
            let parsed = PatternId::parse(id).unwrap();
            assert_eq!(parsed, PatternId(index));
            assert_eq!(parsed.as_str(), *id);
            assert_eq!(parsed.label(), table()[index].label);
        }
        assert_eq!(PatternId::parse("  nouns-of-mass\n"), Ok(PatternId(3)));
        assert_eq!(PatternId::parse(""), Err(PatternError::Empty));
        assert_eq!(PatternId::parse("  "), Err(PatternError::Empty));
        for bad in [
            "nope",
            "Adjective-Noun",
            "adjective_noun",
            "adjective noun",
            "0",
        ] {
            assert_eq!(PatternId::parse(bad), Err(PatternError::Unknown), "{bad}");
        }
    }
}
