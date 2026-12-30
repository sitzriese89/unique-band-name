//! The public types around a generated name: what to ask for and what comes back.

use super::ideas::table;
use super::include::IncludedWord;
use super::level::Level;
use super::offers;
use crate::name::BandName;

/// An idea the visitor chose, by its id (SPEC §6.5, ADR-47). Parse it with [`IdeaId::parse`];
/// [`ideas`] lists them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeaId(pub(super) usize);

impl IdeaId {
    /// The idea with this id, after trimming; ids are lowercase and exact.
    pub fn parse(input: &str) -> Result<IdeaId, IdeaError> {
        let id = input.trim();
        if id.is_empty() {
            return Err(IdeaError::Empty);
        }
        table()
            .iter()
            .position(|idea| idea.id == id)
            .map(IdeaId)
            .ok_or(IdeaError::Unknown)
    }

    /// The id, as the API and the page URL spell it.
    pub fn as_str(&self) -> &'static str {
        table()[self.0].id
    }

    /// The label for the page.
    pub fn label(&self) -> &'static str {
        table()[self.0].label
    }

    /// The weight of the idea in `ideas.txt`, out of 100 over all ideas: how often it is drawn
    /// when no idea, level or word narrows the draw.
    pub fn weight(&self) -> u64 {
        table()[self.0].weight
    }

    /// Whether a name of the idea is one invented word (ADR-46), for measuring the generator.
    pub fn is_invented(&self) -> bool {
        table()[self.0].invented
    }
}

/// Why an idea id is refused. The API answers both with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdeaError {
    /// Nothing left after trimming.
    Empty,
    /// Not the id of any idea.
    Unknown,
}

impl std::fmt::Display for IdeaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            IdeaError::Empty => "the idea is empty",
            IdeaError::Unknown => "there is no idea with that id",
        })
    }
}

impl std::error::Error for IdeaError {}

/// An idea as the page lists it: the id (stable, kebab-case), a short label and a name of the
/// idea. The weight stays inside the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeaInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub example: &'static str,
}

/// Every idea, in the order of the file.
pub fn ideas() -> Vec<IdeaInfo> {
    table()
        .iter()
        .map(|idea| IdeaInfo {
            id: idea.id,
            label: idea.label,
            example: idea.example,
        })
        .collect()
}

/// What to generate: the seed, a word to include, an idea and a level.
#[derive(Debug, Clone, Default)]
pub struct GenerateOptions {
    pub seed: u64,
    pub word: Option<IncludedWord>,
    /// Without one, the idea is drawn by weight. With one, the name is always of it.
    pub idea: Option<IdeaId>,
    /// Ideas not to draw, when the idea is drawn: the server passes the ideas of the earlier
    /// tries of a request, so the tries differ. Ignored with a chosen idea. When every idea
    /// that can make a name is avoided, the avoiding is dropped.
    pub avoid: Vec<IdeaId>,
    /// How long the name is (ADR-44); any length without one.
    pub level: Option<Level>,
}

impl GenerateOptions {
    /// Whether these options can give a name, whatever the seed: `Err` only for a word that
    /// names a group of people or is refused, a chosen idea that cannot hold the word, or a level
    /// that no name can have with the idea or the word (see [`GenerateError`]).
    /// [`generate_with`](super::generate_with) gives an error for exactly these options and for
    /// no others, so a caller can refuse a request before it starts.
    pub fn check(&self) -> Result<(), GenerateError> {
        offers(self).map(drop)
    }
}

/// Why a name cannot be made from the options (ADR-32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerateError {
    /// The chosen idea has no slot the word can go into. Never given without both an idea and a
    /// word.
    WordDoesNotFit,
    /// The chosen idea makes no name of the level, or no name of the level can hold the word.
    /// Never given without a level.
    LevelDoesNotFit,
    /// The word names a group of people (ADR-48), so no name is made with it, whatever the idea
    /// and the level.
    WordNamesGroup,
    /// The word is refused for what it stands for (ADR-52, ADR-54): a leading Nazi, a camp,
    /// sexual violence, lynching and the like. No name is made with it, whatever the idea and
    /// the level.
    WordRefused,
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GenerateError::WordDoesNotFit => "the word does not fit the idea",
            GenerateError::LevelDoesNotFit => "no name of that level fits",
            GenerateError::WordNamesGroup => {
                "the word names a group of people and can't be used in a generated name"
            }
            GenerateError::WordRefused => "the word can't be used in a generated name",
        })
    }
}

impl std::error::Error for GenerateError {}

/// A generated name and its words.
#[derive(Debug, Clone)]
pub struct GeneratedName {
    pub(super) name: BandName,
    pub(super) idea: IdeaId,
    pub(super) level: Level,
    pub(super) words: Vec<NameWord>,
    pub(super) content_words: Vec<String>,
}

impl GeneratedName {
    pub fn name(&self) -> &BandName {
        &self.name
    }

    /// The idea the name is of, drawn or chosen.
    pub fn idea(&self) -> IdeaId {
        self.idea
    }

    /// The level of the name (ADR-44).
    pub fn level(&self) -> Level {
        self.level
    }

    /// The name's words in order; joined by spaces, they are the name.
    pub fn words(&self) -> &[NameWord] {
        &self.words
    }

    /// The words that are not fixed words of a template, in lowercase and in order, for
    /// measuring the generator (SPEC §6.5).
    pub fn content_words(&self) -> &[String] {
        &self.content_words
    }

    pub fn into_name(self) -> BandName {
        self.name
    }
}

/// One word of a generated name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameWord {
    /// The word as written in the name: `Wolves`, `of`.
    pub text: String,
    /// Whether the page offers to keep it: a word of a list, the word to include or an invented
    /// word, not a fixed word of a template (`The`, `of`, `We`). False for an invented word when
    /// keeping it with the same idea and level would be refused.
    pub keepable: bool,
    /// Whether it is the word the options asked to include, in the form shown (a typed `wolf`
    /// may show as `Wolves`).
    pub included: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idea_id_is_trimmed_and_exact() {
        for (index, info) in ideas().iter().enumerate() {
            let parsed = IdeaId::parse(info.id).unwrap();
            assert_eq!(parsed, IdeaId(index));
            assert_eq!((parsed.as_str(), parsed.label()), (info.id, info.label));
        }
        assert_eq!(IdeaId::parse("  clash\n").unwrap().as_str(), "clash");
        assert_eq!(IdeaId::parse(""), Err(IdeaError::Empty));
        assert_eq!(IdeaId::parse("  "), Err(IdeaError::Empty));
        for bad in ["nope", "Clash", "invented_word", "invented word", "0"] {
            assert_eq!(IdeaId::parse(bad), Err(IdeaError::Unknown), "{bad}");
        }
    }
}
