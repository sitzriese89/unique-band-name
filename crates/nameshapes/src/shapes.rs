//! Tags the words of a name, turns it into a template (`the Adj Nouns`), counts the templates,
//! and counts the shapes of the targets.

use std::collections::{HashMap, HashSet};

use crate::lexicon::{Lexicon, UNKNOWN, class_of};

/// A name of at most this many words is looked at; a longer one is a sentence.
const MAX_WORDS: usize = 5;
/// A word of more letters than this is not an English word, or a joke.
const MAX_LETTERS: usize = 20;

/// One word of a name: lowercase, with its tags in order of preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub tags: Vec<String>,
}

impl Token {
    /// The word as a template shows it: its first tag, or itself for a closed word.
    fn label(&self, fine: bool) -> &str {
        let tag = &self.tags[0];
        if fine { tag } else { class_of(tag) }
    }
}

/// A name with its words tagged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub tokens: Vec<Token>,
}

impl Name {
    /// The words of the name by their first tag: `the Adj Nouns`. With `fine` the noun kinds are
    /// there too: `the Adj Nouns:creature`.
    pub fn template(&self, fine: bool) -> String {
        self.tokens
            .iter()
            .map(|token| token.label(fine))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Whether every word is in the lists or a closed word.
    pub fn is_known(&self) -> bool {
        self.tokens.iter().all(|token| token.tags[0] != UNKNOWN)
    }
}

/// Tags a name; `None` for one the tool does not look at: not plain letters, an acronym
/// (`KISS`), a long name or an empty one.
pub fn tag(text: &str, lexicon: &Lexicon) -> Option<Name> {
    let words: Vec<&str> = text.split(' ').collect();
    let plain = |word: &&str| {
        !word.is_empty()
            && word.len() <= MAX_LETTERS
            && word.chars().all(|c| c.is_ascii_alphabetic() || c == '\'')
            && word.chars().any(|c| c.is_ascii_alphabetic())
            && !(word.len() > 1 && word.chars().all(|c| c.is_ascii_uppercase()))
    };
    if words.is_empty() || words.len() > MAX_WORDS || !words.iter().all(plain) {
        return None;
    }
    let tokens = words
        .iter()
        .map(|word| {
            let text = word.to_ascii_lowercase();
            Token {
                tags: lexicon.tags(&text),
                text,
            }
        })
        .collect();
    Some(Name {
        text: text.to_owned(),
        tokens,
    })
}

/// How often a template came up, and the first names that had it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Count {
    pub count: usize,
    pub examples: Vec<String>,
}

/// The most examples kept for a template.
const EXAMPLES: usize = 3;

impl Count {
    fn add(&mut self, name: &str) {
        self.count += 1;
        if self.examples.len() < EXAMPLES {
            self.examples.push(name.to_owned());
        }
    }
}

/// A set of counts by key, read back from the largest.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Counts(HashMap<String, Count>);

impl Counts {
    fn add(&mut self, key: &str, name: &str) {
        self.0.entry(key.to_owned()).or_default().add(name);
    }

    /// The `limit` largest, ties by key, so that the report is the same every time.
    pub fn top(&self, limit: usize) -> Vec<(&str, &Count)> {
        let mut all: Vec<_> = self.0.iter().map(|(k, c)| (k.as_str(), c)).collect();
        all.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
        all.truncate(limit);
        all
    }

    pub fn get(&self, key: &str) -> usize {
        self.0.get(key).map_or(0, |count| count.count)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A shape the issue lists, as a test on the coarse and the fine template of a name.
pub struct Target {
    pub label: &'static str,
    /// The coarse and fine templates, as strings.
    matches: fn(&str, &str) -> bool,
}

/// The shapes M8.5 considers (issue #106), counted whether or not the generator can make them.
pub const TARGETS: [Target; 8] = [
    Target {
        label: "an adjective as a plural noun (`The Hollows`)",
        matches: |t, _| t == "Adjs" || t == "the Adjs",
    },
    Target {
        label: "a person noun made from a verb (`The Wanderers`)",
        matches: |t, _| matches!(t, "Agents" | "the Agents" | "Agent" | "the Agent"),
    },
    Target {
        label: "a comparative (`Colder than the Harbor`)",
        matches: |t, _| t.starts_with("Cmp than "),
    },
    Target {
        label: "an ordinal or a superlative (`The Seventh Harbor`)",
        matches: |t, _| {
            ["Ord ", "the Ord ", "Sup ", "the Sup "]
                .iter()
                .any(|start| t.starts_with(start))
        },
    },
    Target {
        label: "a time of the creature (`Year of the Wolf`)",
        matches: |_, f| {
            f.starts_with("Noun:time of the Noun:creature")
                && f.split(' ').count() == "Noun:time of the Noun:creature".split(' ').count()
        },
    },
    Target {
        label: "`Nobody Verb` (`Nobody Sleeps`)",
        matches: |t, _| t.starts_with("nobody Verb"),
    },
    Target {
        label: "`Who Verb the Nouns` (`Who Wakes the Wolves`)",
        matches: |t, _| t.starts_with("who Verb"),
    },
    Target {
        label: "a single word that is in the lists (`Hollow`, `Wolves`)",
        matches: |t, _| {
            !t.contains(' ')
                && t != UNKNOWN
                && t != "Compound"
                && !t.starts_with(char::is_lowercase)
        },
    },
];

impl Target {
    pub fn matches(&self, name: &Name) -> bool {
        (self.matches)(&name.template(false), &name.template(true))
    }
}

/// Everything counted over the names of a dump.
#[derive(Debug, Default)]
pub struct Survey {
    /// Names looked at: different names, in plain letters.
    pub names: usize,
    /// Names with every word in the lists or a closed word.
    pub known: usize,
    /// Names by template, coarse and with noun kinds; and the known ones only.
    pub templates: Counts,
    pub fine: Counts,
    pub known_templates: Counts,
    /// Words by class (`Adj`, `Noun`, `?`, …), the first tag of each.
    pub words: HashMap<String, Counts>,
    /// The first word of a name of two words that ends in a noun (`Last Lanterns`), and the
    /// second of one of three that starts with `the` (`The Lost Boys`): where the idioms are.
    pub modifiers: Counts,
    /// The first word of a name that goes on with `of the` (`Year of the Rat`).
    pub before_of_the: Counts,
    /// Names per target shape.
    pub targets: Vec<Counts>,
    seen: HashSet<String>,
}

impl Survey {
    pub fn new() -> Survey {
        Survey {
            targets: TARGETS.iter().map(|_| Counts::default()).collect(),
            ..Survey::default()
        }
    }

    /// Counts one name. A name is counted once however many artists have it, whatever its case.
    pub fn add(&mut self, text: &str, lexicon: &Lexicon) {
        let Some(name) = tag(text, lexicon) else {
            return;
        };
        if !self.seen.insert(text.to_ascii_lowercase()) {
            return;
        }
        self.names += 1;
        let (coarse, fine) = (name.template(false), name.template(true));
        self.templates.add(&coarse, text);
        self.fine.add(&fine, text);
        if name.is_known() {
            self.known += 1;
            self.known_templates.add(&coarse, text);
        }
        for token in &name.tokens {
            let class = class_of(&token.tags[0]).to_owned();
            // A single unknown word is a name, not a word to learn from.
            if class == UNKNOWN && name.tokens.len() == 1 {
                continue;
            }
            let key = if class.starts_with("Verb") {
                "Verb".to_owned()
            } else {
                class
            };
            self.words.entry(key).or_default().add(&token.text, text);
        }
        let is_noun = |token: &Token| matches!(class_of(&token.tags[0]), "Noun" | "Nouns");
        match &name.tokens[..] {
            [first, second] if is_noun(second) => self.modifiers.add(&first.text, text),
            [the, middle, last] if the.text == "the" && is_noun(last) => {
                self.modifiers.add(&middle.text, text);
            }
            [first, of, the, _] if of.text == "of" && the.text == "the" => {
                self.before_of_the.add(&first.text, text);
            }
            _ => {}
        }
        for (target, counts) in TARGETS.iter().zip(&mut self.targets) {
            if target.matches(&name) {
                counts.add(&coarse, text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lexicon() -> Lexicon {
        Lexicon::from_lists(
            "hollow | size | 100\ncold | temperature | 80\nlast | age | 60\n",
            "",
            "wolf wolves | creature | 100\nharbor harbors | place | 90\nyear years | time | 60\nmidnight | time | 80\n",
            "wander wanders wandered wandering | intransitive | 80\nsleep sleeps slept sleeping | intransitive | 80\nwake wakes woke waking | transitive | 80\n",
        )
    }

    fn name(text: &str) -> Name {
        tag(text, &lexicon()).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn a_template_is_the_first_tag_of_every_word() {
        assert_eq!(name("The Cold Wolves").template(false), "the Adj Nouns");
        assert_eq!(
            name("The Cold Wolves").template(true),
            "the Adj Nouns:creature"
        );
        assert_eq!(name("Wolf's Harbor").template(false), "Noun's Noun");
        assert_eq!(name("Year of the Wolf").template(false), "Noun of the Noun");
        assert_eq!(name("The Xyzzy").template(false), "the ?");
        assert!(name("The Cold Wolves").is_known());
        assert!(!name("The Xyzzy").is_known());
    }

    #[test]
    fn names_that_are_not_plain_words_are_left_out() {
        let lexicon = lexicon();
        for text in [
            "",
            "AC/DC",
            "KISS",
            "Sigur Rós",
            "Wolf 359",
            "a b c d e f",
            "Wolf,",
            "Wolf  Wolf",
        ] {
            assert!(tag(text, &lexicon).is_none(), "{text:?}");
        }
        assert!(tag("I", &lexicon).is_some(), "a one-letter word is a word");
    }

    #[test]
    fn a_survey_counts_each_name_once_and_the_targets() {
        let lexicon = lexicon();
        let mut survey = Survey::new();
        for text in [
            "Cold Wolves",
            "cold wolves",
            "Last Harbors",
            "The Hollows",
            "The Wanderers",
            "Colder than the Harbor",
            "Nobody Sleeps",
            "Who Wakes the Wolves",
            "Year of the Wolf",
            "Hollow",
            "Xyzzy Plugh",
            "AC/DC",
        ] {
            survey.add(text, &lexicon);
        }
        assert_eq!(survey.names, 10, "one of two cases, and AC/DC is left out");
        assert_eq!(survey.templates.get("Adj Nouns"), 2);
        assert_eq!(survey.known, 9);
        let count = |label_start: &str| {
            let at = TARGETS
                .iter()
                .position(|t| t.label.starts_with(label_start))
                .unwrap();
            survey.targets[at]
                .0
                .values()
                .map(|c| c.count)
                .sum::<usize>()
        };
        assert_eq!(count("an adjective as a plural"), 1);
        assert_eq!(count("a person noun"), 1);
        assert_eq!(count("a comparative"), 1);
        assert_eq!(count("a time of"), 1);
        assert_eq!(count("`Nobody"), 1);
        assert_eq!(count("`Who"), 1);
        assert_eq!(count("a single word"), 1);
        assert_eq!(survey.words["?"].get("xyzzy"), 1);
        assert_eq!(survey.words["Adj"].get("cold"), 1);
        let examples = &survey.templates.top(1)[0].1.examples;
        assert_eq!(
            examples,
            &["Cold Wolves", "Last Harbors"],
            "the first case seen is the example"
        );
    }

    #[test]
    fn the_top_of_a_count_is_ordered_by_count_then_key() {
        let mut counts = Counts::default();
        for key in ["b", "a", "b", "c", "c"] {
            counts.add(key, key);
        }
        let keys: Vec<&str> = counts.top(2).iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["b", "c"]);
        assert_eq!(counts.len(), 3);
    }
}
