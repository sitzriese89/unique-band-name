//! A name between the draw and the output: the words chosen for the slots and how they are
//! written.

use super::api::{ContentWord, Lemma, NameWord};
use super::fit::Tags;
use super::lexicon::{ListedAdjective, Noun, Pronoun, Verb, Word, WordList, syllables};
use super::patterns::all;
use super::score;
use super::slots::{Slot, Written, verb_forms, verb_text};
use crate::name::BandName;

/// A word chosen for a slot.
#[derive(Debug, Clone, Copy)]
pub(super) enum Part {
    Fixed(&'static str),
    Adjective(&'static ListedAdjective),
    Adverb(&'static Word),
    Noun(&'static Noun),
    Nouns(&'static Noun),
    Compound(&'static Noun, &'static Noun),
    Verb(&'static Verb, Written),
    Subject(&'static Pronoun),
    /// The word to include when it is not in the lists, as written (see [`Generated::custom`]).
    Custom,
}

impl Part {
    /// The part as it is written in the name: content words in Title case. A [`Part::Custom`]
    /// is written by [`Generated`], which holds its text; it never follows an article, the one
    /// place a part is read before that.
    pub(super) fn text(&self) -> String {
        match *self {
            Part::Fixed(word) => word.to_owned(),
            Part::Adjective(adjective) => title_case(adjective.word),
            Part::Adverb(word) => title_case(word.word),
            Part::Noun(noun) => title_case(noun.singular),
            Part::Nouns(noun) => title_case(noun.plural.expect("a plural slot gets a plural")),
            Part::Compound(first, second) => title_case(first.singular) + second.singular,
            Part::Verb(verb, form) => title_case(verb_text(verb, form)),
            Part::Subject(pronoun) => pronoun.word.to_owned(),
            Part::Custom => String::new(),
        }
    }

    /// The listed words in this part, by their base form; none for a fixed word or pronoun.
    pub(super) fn stems(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(adjective) => vec![adjective.word],
            Part::Adverb(word) => vec![word.word],
            Part::Verb(verb, _) => vec![verb.base],
            Part::Noun(noun) | Part::Nouns(noun) => vec![noun.singular],
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// Every form of the listed words in this part (`wolf`, `wolves`; the four forms of a
    /// verb); none for fixed words, pronouns and a custom word.
    fn forms(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(adjective) => vec![adjective.word],
            Part::Adverb(word) => vec![word.word],
            Part::Verb(verb, _) => verb_forms(verb).iter().map(|(form, _)| *form).collect(),
            Part::Noun(noun) | Part::Nouns(noun) => {
                std::iter::once(noun.singular).chain(noun.plural).collect()
            }
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// The listed words in this part as [`Lemma`]s: their base forms and the lists they come
    /// from. A custom word is its own lemma, in no list. None for fixed words and pronouns.
    fn lemmas(&self, custom: Option<&str>) -> Vec<Lemma> {
        let lemma = |list, word: &str| Lemma {
            list: Some(list),
            word: word.to_owned(),
        };
        match *self {
            Part::Fixed(_) | Part::Subject(_) => vec![],
            Part::Custom => vec![Lemma {
                list: None,
                word: custom.unwrap_or_default().to_lowercase(),
            }],
            Part::Adjective(adjective) => vec![lemma(WordList::Adjectives, adjective.word)],
            Part::Adverb(word) => vec![lemma(WordList::Adverbs, word.word)],
            Part::Verb(verb, _) => vec![lemma(WordList::Verbs, verb.base)],
            Part::Noun(noun) | Part::Nouns(noun) => vec![lemma(WordList::Nouns, noun.singular)],
            Part::Compound(first, second) => vec![
                lemma(WordList::Nouns, first.singular),
                lemma(WordList::Nouns, second.singular),
            ],
        }
    }

    /// Whether the part is a word of the lists (or the custom word), which the page offers to
    /// keep; fixed words and pronouns ("The", "of", "While", "She") are not.
    fn keepable(&self) -> bool {
        !matches!(self, Part::Fixed(_) | Part::Subject(_))
    }
}

/// A generated name before it is written out: the pattern and the word for each slot.
#[derive(Debug, Clone)]
pub(super) struct Generated {
    /// Index into the patterns (`all()`).
    pub(super) pattern: usize,
    /// Which shape of the pattern the parts fill; 0 for a fixed pattern (ADR-44).
    pub(super) variant: usize,
    pub(super) parts: Vec<Part>,
    /// The text of the [`Part::Custom`] in `parts`, if any: an unknown word to include.
    pub(super) custom: Option<String>,
    /// Which part is the word to include, if one was asked for.
    pub(super) included: Option<usize>,
    /// The theme the name was drawn with (an index into [`THEME_NAMES`](super::theme::THEME_NAMES)), if any (ADR-41).
    pub(super) theme: Option<usize>,
}

impl Generated {
    /// The slots the parts fill.
    pub(super) fn slots(&self) -> &'static [Slot] {
        all()[self.pattern].shapes[self.variant].slots
    }

    /// The word of the part at `index`, without what its slot writes after it.
    pub(super) fn word_text(&self, index: usize) -> String {
        match &self.parts[index] {
            Part::Custom => self.custom.clone().expect("a custom part has its text"),
            part => part.text(),
        }
    }

    /// The text of the part at `index` as written in the name, with what its slot writes after
    /// it (`Wolf's`, `Cold,`).
    pub(super) fn part_text(&self, index: usize) -> String {
        self.word_text(index) + self.suffix(index)
    }

    /// What the slot of the part at `index` writes right after it.
    pub(super) fn suffix(&self, index: usize) -> &'static str {
        self.slots().get(index).map_or("", |slot| slot.suffix())
    }

    pub(super) fn text(&self) -> String {
        (0..self.parts.len())
            .map(|index| self.part_text(index))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Whether one content word of the name is contained in another: "Wolf and the
    /// Werewolves", "Star and the Starlings", "Moon" beside "Moonharbor". Any form of one word
    /// counts (`wolves` in `Werewolves`).
    pub(super) fn has_contained_words(&self) -> bool {
        let words: Vec<(Vec<String>, String)> = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.keepable())
            .map(|(index, part)| {
                let text = self.part_text(index).to_lowercase();
                let mut forms: Vec<String> = part.forms().iter().map(|f| f.to_string()).collect();
                forms.push(text.clone());
                (forms, text)
            })
            .collect();
        words.iter().enumerate().any(|(i, (forms, _))| {
            words
                .iter()
                .enumerate()
                .any(|(j, (_, text))| i != j && forms.iter().any(|form| text.contains(form)))
        })
    }

    /// The words of the name as the score reads them (ADR-38): content words with the score
    /// of their list entry, frame words and the unlisted word to include without.
    fn units(&self) -> Vec<score::Unit<'_>> {
        let count = |text: &str| u8::try_from(syllables(text)).unwrap_or(u8::MAX);
        let unit = |text, syllables, content, score| score::Unit {
            text,
            syllables,
            content,
            score,
        };
        self.parts
            .iter()
            .map(|part| match *part {
                Part::Fixed(text) => unit(text, count(text), false, None),
                Part::Subject(pronoun) => unit(pronoun.word, count(pronoun.word), false, None),
                Part::Custom => {
                    let text = self.custom.as_deref().unwrap_or_default();
                    unit(text, count(text), true, None)
                }
                Part::Adjective(a) => unit(a.word, a.syllables, true, Some(a.score)),
                Part::Adverb(a) => unit(a.word, a.syllables, true, Some(a.score)),
                Part::Noun(n) => unit(n.singular, n.syllables, true, Some(n.score)),
                Part::Nouns(n) => {
                    let plural = n.plural.expect("a plural slot gets a plural");
                    unit(plural, n.plural_syllables, true, Some(n.score))
                }
                // One word: it reads as its first noun, and is as long and as good as both.
                Part::Compound(a, b) => unit(
                    a.singular,
                    a.syllables.saturating_add(b.syllables),
                    true,
                    Some(
                        u8::try_from((u16::from(a.score) + u16::from(b.score)) / 2)
                            .expect("a mean"),
                    ),
                ),
                Part::Verb(verb, written) => {
                    let text = verb_text(verb, written);
                    unit(text, count(text), true, Some(verb.score))
                }
            })
            .collect()
    }

    /// The score of the name (ADR-38), less [`score::theme_missed`] when it drew a theme and no
    /// word of its adjectives and nouns is of it (ADR-41).
    pub(super) fn score(&self) -> u32 {
        let score = score::score(&self.units());
        if self.theme.is_some() && !self.parts.iter().any(|part| self.is_on_theme(part)) {
            score::theme_missed(score)
        } else {
            score
        }
    }

    pub(super) fn to_name(&self) -> BandName {
        BandName::parse(&self.text()).expect("a name made from the word lists is valid")
    }

    /// The content words in order (see [`ContentWord`]).
    pub(super) fn content_words(&self) -> Vec<ContentWord> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.keepable())
            .map(|(index, part)| ContentWord {
                text: self.word_text(index).to_lowercase(),
                lemmas: part.lemmas(self.custom.as_deref()),
                on_theme: self.is_on_theme(part),
            })
            .collect()
    }

    /// Whether a word of the name has the theme of the name (a compound: one of its nouns).
    pub(super) fn is_on_theme(&self, part: &Part) -> bool {
        let Some(theme) = self.theme.map(Tags::bit) else {
            return false;
        };
        match *part {
            Part::Adjective(adjective) => adjective.themes.intersects(theme),
            Part::Noun(noun) | Part::Nouns(noun) => noun.themes.intersects(theme),
            Part::Compound(first, second) => {
                first.themes.intersects(theme) || second.themes.intersects(theme)
            }
            _ => false,
        }
    }

    pub(super) fn words(&self) -> Vec<NameWord> {
        self.parts
            .iter()
            .enumerate()
            .map(|(index, part)| NameWord {
                text: self.part_text(index),
                // A word with punctuation (`Wolf's`, `Cold,`) is not one the page can send back
                // as a word to include: it is letters only (§6.5).
                keepable: part.keepable() && self.suffix(index).is_empty(),
                included: self.included == Some(index),
            })
            .collect()
    }
}

/// Writes each article as `A` or `An`, by the word after it.
pub(super) fn resolve_articles(parts: &mut [Part]) {
    for index in 0..parts.len() {
        if let Part::Fixed(ARTICLE) = parts[index] {
            let next = parts.get(index + 1).map(Part::text).unwrap_or_default();
            parts[index] = Part::Fixed(if takes_an(&next) { "An" } else { "A" });
        }
    }
}

/// Whether `word` (in Title case) starts with a vowel sound: a vowel letter, or a silent `h`
/// (`An Hour`). The lists have no words like `unicorn` in article slots.
fn takes_an(word: &str) -> bool {
    word.starts_with(['A', 'E', 'I', 'O', 'U'])
        || ["Hour", "Heir"].iter().any(|h| word.starts_with(h))
}

/// The placeholder for an article until the word after it is known.
pub(super) const ARTICLE: &str = "A|An";

/// `wolves` → `Wolves`. The lists are lowercase ASCII.
pub(super) fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    fn prepositions() -> &'static [&'static str] {
        choice_of("as-pronoun-verb-beyond-the-noun")
    }

    #[test]
    fn articles_match_the_next_word() {
        assert!(takes_an("Eon") && takes_an("Hour") && takes_an("Undertow"));
        assert!(!takes_an("Season") && !takes_an("Harbor"));
        let mut checked = 0;
        for seed in 0..20_000 {
            let text = generate(seed).text();
            let words: Vec<&str> = text.split(' ').collect();
            if let ["A" | "An", next, ..] = words[..] {
                assert_eq!(words[0] == "An", takes_an(next), "{text}");
                checked += 1;
            }
        }
        assert!(checked > 100, "only {checked} articles checked");
    }

    #[test]
    fn words_are_in_title_case_except_the_small_words() {
        for seed in 0..2_000 {
            let name = generate_name(seed);
            for (i, word) in name.as_str().split(' ').enumerate() {
                // A word may end in a comma or `'s` (`Cold,`, `Wolf's`).
                let word = word.trim_end_matches(',').trim_end_matches("'s");
                let small = ["of", "the", "and", "as", "in", "with", "to"].contains(&word)
                    || prepositions().contains(&word);
                if i > 0 && small {
                    continue;
                }
                let first = word.chars().next().unwrap();
                assert!(first.is_ascii_uppercase(), "{:?}", name.as_str());
                assert!(
                    word[1..].chars().all(|c| c.is_ascii_lowercase()),
                    "{:?}",
                    name.as_str()
                );
            }
        }
    }

    #[test]
    fn a_name_never_uses_the_same_word_twice() {
        // Plurals count as their singular, and a compound as its two nouns, so
        // `Crystal Crystals` and `Moonwolf and the Wolves` repeat.
        for seed in 0..10_000 {
            let generated = generate(seed);
            let stems: Vec<&str> = generated.parts.iter().flat_map(Part::stems).collect();
            let unique: HashSet<&str> = stems.iter().copied().collect();
            assert_eq!(unique.len(), stems.len(), "{:?}", generated.text());
        }
    }

    #[test]
    fn the_name_rules_accept_the_apostrophe_and_the_comma() {
        // `BandName::parse` drops punctuation, so `Wolf's Orchards` is `wolfs orchards` and
        // `Cold, Dark Wolves` is `cold dark wolves`: one key word per written word.
        for seed in 0..20_000 {
            let generated = generate(seed);
            if ![POSSESSIVE, COMMA].contains(&generated.pattern) {
                continue;
            }
            let name = generated.to_name();
            let written = name.as_str().split(' ').count();
            let key = name.normalized().key();
            assert_eq!(key.split(' ').count(), written, "{}", name.as_str());
            assert!(!key.contains(['\'', ',']), "{key}");
        }
        let name = BandName::parse("Saturn's Orchards").unwrap();
        assert_eq!(name.normalized().key(), "saturns orchards");
        let name = BandName::parse("Cold, Dark Wolves").unwrap();
        assert_eq!(name.normalized().key(), "cold dark wolves");
    }

    #[test]
    fn no_word_is_contained_in_another() {
        let generated = Generated {
            pattern: 0,
            variant: 0,
            parts: vec![],
            custom: None,
            included: None,
            theme: None,
        };
        assert!(!generated.has_contained_words(), "an empty name");
        let lexicon = lexicon();
        let noun = |word: &str| lexicon.nouns.iter().find(|n| n.singular == word).unwrap();
        let name = |parts: Vec<Part>| Generated {
            pattern: 0,
            variant: 0,
            parts,
            custom: Some("Starlit".into()),
            included: None,
            theme: None,
        };
        let and_the = |first: &str, second: &str| {
            name(vec![
                Part::Noun(noun(first)),
                Part::Fixed("and"),
                Part::Fixed("the"),
                Part::Nouns(noun(second)),
            ])
        };
        assert!(and_the("star", "starfish").has_contained_words());
        assert!(and_the("louse", "chalice").has_contained_words(), "lice");
        assert!(!and_the("star", "wolf").has_contained_words());
        assert!(
            name(vec![Part::Custom, Part::Nouns(noun("star"))]).has_contained_words(),
            "Starlit Stars"
        );
        for word in [None, Some("wolf"), Some("star"), Some("Zephyrine")] {
            for seed in 0..10_000 {
                let generated = build(&options(seed, word));
                assert!(!generated.has_contained_words(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn words_are_listed_with_what_can_be_kept() {
        let mut fixed = 0;
        for seed in 0..1_000 {
            let generated = build(&options(seed, None));
            let words = generated.words();
            let joined: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(joined.join(" "), generated.text());
            for (word, part) in words.iter().zip(&generated.parts) {
                let frame = matches!(part, Part::Fixed(_) | Part::Subject(_));
                // A word with punctuation (`Wolf's`, `Cold,`) is not offered either.
                let punctuated = word.text.ends_with("'s") || word.text.ends_with(',');
                assert_eq!(
                    word.keepable,
                    !frame && !punctuated,
                    "{}: {}",
                    generated.text(),
                    word.text
                );
                if frame {
                    fixed += 1;
                    assert!(
                        [
                            "The", "of", "the", "and", "While", "We", "as", "Me", "As", "I", "Lay"
                        ]
                        .contains(&word.text.as_str())
                            || ["A", "An", "with", "to", "beyond", "across", "She", "He"]
                                .contains(&word.text.as_str())
                            || ["You", "They", "in", "Is", "No", "Children"]
                                .contains(&word.text.as_str())
                            || numbers().contains(&word.text.as_str())
                            // The idiom, ordinal and agent lists (M8.5).
                            || table().iter().flat_map(|p| p.slots).any(|slot| {
                                matches!(slot, Choice(words) if words.contains(&word.text.as_str()))
                            }),
                        "{}",
                        word.text
                    );
                }
            }
        }
        assert!(fixed > 500, "{fixed} frame words seen");
    }

    #[test]
    fn the_units_of_a_name_are_its_words() {
        // The syllables of the units add up to those of the words as written (compounds are
        // counted noun by noun, so they are left out).
        for seed in 0..400 {
            let generated = generate(seed);
            if table()[generated.pattern].id == "compound" {
                continue;
            }
            let units = generated.units();
            assert_eq!(units.len(), generated.parts.len());
            let written: usize = generated
                .text()
                .split_whitespace()
                .map(|word| {
                    syllables(
                        &word
                            .trim_end_matches([','])
                            .trim_end_matches("'s")
                            .to_lowercase(),
                    )
                })
                .sum();
            let counted: usize = units.iter().map(|u| usize::from(u.syllables)).sum();
            assert_eq!(counted, written, "{}", generated.text());
            for (unit, part) in units.iter().zip(&generated.parts) {
                assert_eq!(unit.content, part.keepable(), "{}", generated.text());
                assert_eq!(
                    unit.score.is_some(),
                    part.keepable() && !matches!(part, Part::Custom)
                );
            }
        }
    }

    #[test]
    fn the_score_of_a_name_is_what_the_score_function_gives_its_words() {
        // "The Hollow Wolves" built by hand: hollow (score 100 in the list), wolf (100), the
        // frame word "The". 1 + 2 + 1 = 4 syllables, no shared letter, and "o" as the first vowel of both: 100 and 5.
        let adjective = lexicon()
            .adjectives
            .iter()
            .find(|a| a.word == "hollow")
            .unwrap();
        let noun = lexicon()
            .nouns
            .iter()
            .find(|n| n.singular == "wolf")
            .unwrap();
        let name = Generated {
            pattern: 0,
            variant: 0,
            parts: vec![
                Part::Fixed("The"),
                Part::Adjective(adjective),
                Part::Nouns(noun),
            ],
            custom: None,
            included: None,
            theme: None,
        };
        assert_eq!(name.score(), 105);
    }
}
