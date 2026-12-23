//! The levels of complexity a name can be asked for (ADR-44).

/// How long a name is (SPEC §6.5, ADR-44). The level of a name is its word count: a word is a part
/// separated by spaces; 3 to 5 words of a phrase are `Phrase`, 3 words or more of a clause are
/// `Sentence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// One word: `Moitu`.
    One,
    /// Two words: `Pale Rust`.
    Short,
    /// A noun phrase of 3 to 5 words: `Collapse of Mercy`.
    Phrase,
    /// A clause of 3 words or more: `Before We Burn`.
    Sentence,
}

impl Level {
    /// Every level, shortest first.
    pub const ALL: [Level; 4] = [Level::One, Level::Short, Level::Phrase, Level::Sentence];

    /// The level with this id, after trimming; ids are lowercase and exact.
    pub fn parse(input: &str) -> Result<Level, LevelError> {
        let id = input.trim();
        if id.is_empty() {
            return Err(LevelError::Empty);
        }
        Level::ALL
            .into_iter()
            .find(|level| level.as_str() == id)
            .ok_or(LevelError::Unknown)
    }

    /// The id, as the API spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::One => "one",
            Level::Short => "short",
            Level::Phrase => "phrase",
            Level::Sentence => "sentence",
        }
    }

    /// Short English UI text.
    pub fn label(self) -> &'static str {
        match self {
            Level::One => "One word",
            Level::Short => "Short",
            Level::Phrase => "Phrase",
            Level::Sentence => "Sentence",
        }
    }

    /// A name of this level.
    pub fn example(self) -> &'static str {
        match self {
            Level::One => "Moitu",
            Level::Short => "Pale Rust",
            Level::Phrase => "Collapse of Mercy",
            Level::Sentence => "Before We Burn",
        }
    }

    /// The words of a name of this level, for the UI: `1`, `2`, `3 to 5`, `3 or more`.
    pub fn words(self) -> &'static str {
        match self {
            Level::One => "1",
            Level::Short => "2",
            Level::Phrase => "3 to 5",
            Level::Sentence => "3 or more",
        }
    }
}

/// Why a level id is refused. The API answers both with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelError {
    /// Nothing left after trimming.
    Empty,
    /// Not the id of any level.
    Unknown,
}

impl std::fmt::Display for LevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LevelError::Empty => "the level is empty",
            LevelError::Unknown => "there is no level with that id (one, short, phrase, sentence)",
        })
    }
}

impl std::error::Error for LevelError {}

/// A level as the page lists it: the id, a label, a name of that level and its word count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub example: &'static str,
    pub words: &'static str,
}

/// Every level, shortest first.
pub fn levels() -> Vec<LevelInfo> {
    Level::ALL
        .into_iter()
        .map(|level| LevelInfo {
            id: level.as_str(),
            label: level.label(),
            example: level.example(),
            words: level.words(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_has_an_id_a_label_an_example_and_a_word_count() {
        let ids: Vec<&str> = levels().iter().map(|level| level.id).collect();
        assert_eq!(ids, ["one", "short", "phrase", "sentence"]);
        for level in Level::ALL {
            assert_eq!(Level::parse(level.as_str()), Ok(level));
            assert_eq!(Level::parse(&format!(" {} ", level.as_str())), Ok(level));
            assert!(!level.label().is_empty() && !level.words().is_empty());
        }
        assert_eq!(Level::parse(""), Err(LevelError::Empty));
        assert_eq!(Level::parse("  "), Err(LevelError::Empty));
        for bad in ["Short", "words", "two", "1", "phrase,sentence"] {
            assert_eq!(Level::parse(bad), Err(LevelError::Unknown), "{bad}");
        }
    }
}
