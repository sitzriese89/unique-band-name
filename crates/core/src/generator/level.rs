//! The levels of complexity a name can be asked for (ADR-44).

/// How long a name is (SPEC §6.5, ADR-44). The level of a name is its word count: a word is a part
/// separated by spaces (a compound, `Wolf's` and `Cold,` are one each); 3 to 5 words of a phrase are
/// `Phrase`, 3 words or more of a clause are `Sentence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// One word: `Ember`, `Sunbear`.
    One,
    /// Two words: `Scarlet Town`.
    Short,
    /// A noun phrase or idiom of 3 to 5 words: `Wolves of the Moon`.
    Phrase,
    /// A clause of 3 words or more: `While They Melt`.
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
            Level::One => "Sunbear",
            Level::Short => "Scarlet Town",
            Level::Phrase => "Wolves of the Moon",
            Level::Sentence => "While They Melt",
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

/// The levels and the grammar (SPEC §6.5, ADR-44).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::generate_with;
    use crate::generator::test_util::*;

    /// One candidate, as most tests look at: the rules of the draws, not the pick of the best.
    fn at(level: Level, seed: u64) -> GenerateOptions {
        GenerateOptions {
            seed,
            level: Some(level),
            candidates: Some(1),
            ..GenerateOptions::default()
        }
    }

    fn words(name: &str) -> usize {
        name.split_whitespace().count()
    }

    /// The words a level allows in a name: the most is the limit of the file.
    fn range(level: Level) -> std::ops::RangeInclusive<usize> {
        match level {
            Level::One => 1..=1,
            Level::Short => 2..=2,
            Level::Phrase => 3..=5,
            Level::Sentence => 3..=8,
        }
    }

    #[test]
    fn a_level_has_an_id_a_label_an_example_and_a_word_count() {
        let ids: Vec<&str> = levels().iter().map(|level| level.id).collect();
        assert_eq!(ids, ["one", "short", "phrase", "sentence"]);
        for level in Level::ALL {
            assert_eq!(Level::parse(level.as_str()), Ok(level));
            assert_eq!(Level::parse(&format!(" {} ", level.as_str())), Ok(level));
            assert!(!level.label().is_empty() && !level.words().is_empty());
            // The example is a name of the level, by the rule that counts the words.
            assert!(range(level).contains(&words(level.example())), "{level:?}");
        }
        assert_eq!(Level::parse(""), Err(LevelError::Empty));
        assert_eq!(Level::parse("  "), Err(LevelError::Empty));
        for bad in ["Short", "words", "two", "1", "phrase,sentence"] {
            assert_eq!(Level::parse(bad), Err(LevelError::Unknown), "{bad}");
        }
    }

    #[test]
    fn every_level_gives_names_in_its_word_range() {
        for level in Level::ALL {
            for seed in 0..400 {
                let generated = try_build(&at(level, seed)).unwrap();
                let text = generated.text();
                assert!(range(level).contains(&words(&text)), "{level:?}: {text}");
                // A slot is one word: the name has as many words as the shape has slots.
                assert_eq!(words(&text), generated.slots().len(), "{text}");
                assert_eq!(
                    patterns::level_of(all()[generated.pattern].group, generated.slots().len()),
                    Some(level),
                    "{text}"
                );
                assert!(BandName::parse(&text).is_ok(), "{text}");
                assert!(!is_avoided(&text), "{text}");
            }
        }
    }

    #[test]
    fn a_level_with_the_default_candidates_still_has_its_word_range() {
        for level in Level::ALL {
            for seed in 0..60 {
                let name = generate_with(&GenerateOptions {
                    seed,
                    level: Some(level),
                    ..GenerateOptions::default()
                })
                .unwrap();
                let count = words(name.name().as_str());
                assert!(
                    range(level).contains(&count),
                    "{level:?}: {}",
                    name.name().as_str()
                );
                assert_eq!(name.words().len(), count);
            }
        }
    }

    #[test]
    fn the_same_level_and_seed_give_the_same_name() {
        for level in Level::ALL {
            let options = GenerateOptions {
                seed: 7,
                level: Some(level),
                ..GenerateOptions::default()
            };
            let a = generate_with(&options).unwrap();
            let b = generate_with(&options).unwrap();
            assert_eq!(a.name().as_str(), b.name().as_str());
            assert_eq!(a.pattern(), b.pattern());
        }
    }

    #[test]
    fn without_a_level_no_grammar_pattern_is_drawn_and_a_level_of_none_changes_nothing() {
        for seed in 0..400 {
            let generated = build(&GenerateOptions {
                seed,
                ..GenerateOptions::default()
            });
            assert!(!all()[generated.pattern].grammar, "seed {seed}");
        }
        // The draw for the same seed is the one of before the grammar, whatever the level of the
        // options is, once it is `None`: the pinned names of `known_seeds_give_pinned_names`.
        assert_eq!(table().len(), 36);
    }

    #[test]
    fn a_level_draws_fixed_and_grammar_patterns_alike() {
        for level in [Level::Short, Level::Phrase, Level::Sentence] {
            let used: HashSet<&str> = (0..600)
                .map(|seed| {
                    let generated = try_build(&at(level, seed)).unwrap();
                    all()[generated.pattern].id
                })
                .collect();
            assert!(used.len() > 5, "{level:?}: {used:?}");
            assert!(
                used.iter().any(|id| id.ends_with("-grammar")),
                "{level:?}: {used:?}"
            );
            assert!(
                used.iter().any(|id| !id.ends_with("-grammar")),
                "{level:?}: {used:?}"
            );
        }
    }

    #[test]
    fn every_pattern_belongs_to_a_level_and_every_level_has_patterns() {
        for pattern in all() {
            for shape in pattern.shapes {
                assert_eq!(
                    patterns::level_of(pattern.group, shape.slots.len()),
                    Some(shape.level),
                    "{}",
                    pattern.id
                );
            }
        }
        for level in Level::ALL {
            let count = (0..all().len())
                .filter(|&p| drawable(p, Some(level)))
                .count();
            assert!(count >= 2, "{level:?} has {count} patterns");
        }
        // A fixed pattern has one level, so a level is a set of fixed patterns and shapes.
        assert!(table().iter().all(|pattern| pattern.shapes.len() == 1));
    }

    #[test]
    fn the_names_of_a_level_are_distinct_enough() {
        // 2,000 seeds with the default six candidates (the 10,000 of the PR is in its text).
        for (level, least) in [
            (Level::One, 1000),
            (Level::Short, 1800),
            (Level::Phrase, 1850),
            (Level::Sentence, 1850),
        ] {
            let names: HashSet<String> = (0..2000)
                .map(|seed| {
                    generate_with(&GenerateOptions {
                        seed,
                        level: Some(level),
                        ..GenerateOptions::default()
                    })
                    .unwrap()
                    .name()
                    .as_str()
                    .to_owned()
                })
                .collect();
            assert!(names.len() >= least, "{level:?}: {} distinct", names.len());
        }
    }

    #[test]
    fn a_grammar_name_has_adjectives_that_fit_their_nouns_and_nouns_that_fit_each_other() {
        for level in Level::ALL {
            for seed in 0..500 {
                let generated = try_build(&at(level, seed)).unwrap();
                let slots = generated.slots();
                for (index, slot) in slots.iter().enumerate() {
                    let Part::Adjective(adjective) = generated.parts[index] else {
                        continue;
                    };
                    if let Some(at) = described_slot(slots, index)
                        && let Part::Noun(noun) | Part::Nouns(noun) = generated.parts[at]
                    {
                        assert!(
                            fits_noun(slot.classes_of(adjective), noun.kinds),
                            "{}",
                            generated.text()
                        );
                    }
                }
                // No word twice and none inside another, as for every name.
                assert!(!generated.has_contained_words(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn a_themed_grammar_name_has_a_word_of_its_theme_and_the_syllable_limits_hold() {
        let mut themed = 0;
        for level in Level::ALL {
            for seed in 0..300 {
                let name = generate_with(&GenerateOptions {
                    seed,
                    level: Some(level),
                    ..GenerateOptions::default()
                })
                .unwrap();
                if name.theme().is_some() {
                    themed += 1;
                    assert!(
                        name.content_words().iter().any(|word| word.on_theme),
                        "{level:?}: {} has no word of its theme",
                        name.name().as_str()
                    );
                }
            }
        }
        assert!(themed > 200, "{themed} themed names");
        // Every word of every shape holds the limit of 3 syllables of the file, but the mass noun.
        for pattern in all().iter().filter(|p| p.grammar) {
            for shape in pattern.shapes {
                for (slot, limit) in shape.slots.iter().zip(shape.limits) {
                    if matches!(slot, Adjective | Ns(_) | One(_) | V(..)) {
                        assert!(limit.is_some(), "{}", pattern.id);
                    }
                }
            }
        }
    }

    #[test]
    fn a_word_to_include_goes_into_a_name_of_the_level() {
        for level in [Level::Short, Level::Phrase, Level::Sentence] {
            for word in ["wolf", "ember", "silent"] {
                for seed in 0..40 {
                    let name = generate_with(&GenerateOptions {
                        word: Some(IncludedWord::parse(word).unwrap()),
                        ..at(level, seed)
                    })
                    .unwrap();
                    let text = name.name().as_str().to_owned();
                    assert!(range(level).contains(&words(&text)), "{level:?}: {text}");
                    assert!(name.words().iter().any(|w| w.included), "{word}: {text}");
                }
            }
        }
        // A word of the lists in one word: "ember" is a noun a single-noun slot takes.
        let name = generate_with(&GenerateOptions {
            word: Some(IncludedWord::parse("ember").unwrap()),
            ..at(Level::One, 3)
        })
        .unwrap();
        assert_eq!(name.name().as_str(), "Ember");
    }

    #[test]
    fn a_word_no_name_of_the_level_can_hold_is_a_level_error_for_every_seed() {
        // An unknown word goes in front of a noun, which a name of one word has none of.
        let options = |seed| GenerateOptions {
            word: Some(IncludedWord::parse("Zephyrine").unwrap()),
            ..at(Level::One, seed)
        };
        for seed in 0..20 {
            assert_eq!(
                generate_with(&options(seed)).err(),
                Some(GenerateError::LevelDoesNotFit)
            );
        }
        assert_eq!(options(0).check(), Err(GenerateError::LevelDoesNotFit));
        // In two words it goes in.
        let ok = GenerateOptions {
            word: Some(IncludedWord::parse("Zephyrine").unwrap()),
            ..at(Level::Short, 1)
        };
        assert!(ok.check().is_ok());
    }

    #[test]
    fn a_chosen_pattern_with_a_level_it_has_a_shape_of_is_used_as_always() {
        let id = |id: &str| PatternId::parse(id).unwrap();
        // A fixed pattern has one level.
        for (pattern, level) in [
            ("adjective-noun", Level::Short),
            ("nouns-of-mass", Level::Phrase),
            ("compound", Level::One),
            ("the-noun-is-adjective", Level::Sentence),
        ] {
            for seed in 0..20 {
                let name = generate_with(&GenerateOptions {
                    pattern: Some(id(pattern)),
                    ..at(level, seed)
                })
                .unwrap();
                assert_eq!(name.pattern(), id(pattern));
            }
        }
        // A grammar pattern has shapes of several levels: the level picks among them.
        for level in [Level::Short, Level::Phrase] {
            for seed in 0..60 {
                let name = generate_with(&GenerateOptions {
                    pattern: Some(id("phrase-grammar")),
                    ..at(level, seed)
                })
                .unwrap();
                assert_eq!(name.pattern(), id("phrase-grammar"));
                assert!(range(level).contains(&words(name.name().as_str())));
            }
        }
        // Without a level, a chosen grammar pattern draws any shape of it.
        let counts: HashSet<usize> = (0..200)
            .map(|seed| {
                let options = GenerateOptions {
                    seed,
                    pattern: Some(id("phrase-grammar")),
                    candidates: Some(1),
                    ..GenerateOptions::default()
                };
                words(generate_with(&options).unwrap().name().as_str())
            })
            .collect();
        assert!(counts.len() >= 3, "{counts:?}");
    }

    #[test]
    fn a_chosen_pattern_and_a_level_that_conflict_are_a_level_error_for_every_seed() {
        let id = |id: &str| PatternId::parse(id).unwrap();
        for (pattern, level) in [
            ("adjective-noun", Level::Sentence),
            ("adjective-noun", Level::One),
            ("the-noun-is-adjective", Level::Short),
            ("compound", Level::Phrase),
            // The grammar has no shape of one word, nor does its sentence a 2-word phrase one.
            ("phrase-grammar", Level::One),
            ("phrase-grammar", Level::Sentence),
        ] {
            for seed in 0..5 {
                let options = GenerateOptions {
                    pattern: Some(id(pattern)),
                    ..at(level, seed)
                };
                assert_eq!(
                    generate_with(&options).err(),
                    Some(GenerateError::LevelDoesNotFit),
                    "{pattern} {level:?}"
                );
                assert_eq!(options.check(), Err(GenerateError::LevelDoesNotFit));
            }
        }
        // The level is judged before the word: a word that fits no shape of the level is the
        // word's error only when the pattern has a shape of the level.
        let word = Some(IncludedWord::parse("wolf").unwrap());
        let options = GenerateOptions {
            pattern: Some(id("adjective-noun")),
            word: word.clone(),
            ..at(Level::Sentence, 0)
        };
        assert_eq!(options.check(), Err(GenerateError::LevelDoesNotFit));
        let options = GenerateOptions {
            pattern: Some(id("the-agents")),
            word,
            ..at(Level::Short, 0)
        };
        assert_eq!(options.check(), Err(GenerateError::WordDoesNotFit));
    }

    #[test]
    fn avoiding_patterns_works_with_a_level() {
        let avoid = vec![PatternId::parse("phrase-grammar").unwrap()];
        for seed in 0..100 {
            let name = generate_with(&GenerateOptions {
                avoid: avoid.clone(),
                ..at(Level::Short, seed)
            })
            .unwrap();
            assert_ne!(name.pattern(), avoid[0]);
        }
        // Avoiding every pattern of the level changes nothing.
        let every: Vec<PatternId> = (0..all().len()).map(PatternId).collect();
        let name = generate_with(&GenerateOptions {
            avoid: every,
            ..at(Level::Sentence, 1)
        })
        .unwrap();
        assert!(words(name.name().as_str()) >= 3);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_level_and_seed_give_a_valid_deterministic_name_in_range(
            seed in any::<u64>(),
            level in 0usize..4,
        ) {
            let level = Level::ALL[level];
            let options = GenerateOptions { seed, level: Some(level), ..GenerateOptions::default() };
            let first = generate_with(&options).unwrap();
            let text = first.name().as_str().to_owned();
            prop_assert!(BandName::parse(&text).is_ok(), "{}", text);
            prop_assert!(!is_avoided(&text), "{}", text);
            prop_assert!(range(level).contains(&words(&text)), "{:?}: {}", level, text);
            let second = generate_with(&options).unwrap();
            prop_assert_eq!(text.as_str(), second.name().as_str());
        }
    }
}
