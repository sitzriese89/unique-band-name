//! Tags the words of a name, turns it into a template (`the Adj Nouns`), counts the templates,
//! and checks which names a pattern of the generator could have made.

use std::collections::{HashMap, HashSet};

use crate::lexicon::{Lexicon, UNKNOWN, class_of};

/// The patterns of the generator, as they are compiled into core (SPEC §6.5, ADR-36).
pub const PATTERNS: &str = include_str!("../../core/patterns.txt");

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
    fn has(&self, classes: &[String]) -> bool {
        self.tags
            .iter()
            .any(|tag| classes.iter().any(|class| class == class_of(tag)))
    }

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

/// What one slot of a pattern asks of a word.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Req {
    /// One of these words, as written.
    Word(Vec<String>),
    /// A word with a tag of one of these classes.
    Class(Vec<String>),
}

/// A pattern of the generator, as far as its shape goes: the kinds of noun and the uses of verb
/// are not looked at, so a name that fits the shape may still be one the generator would not
/// make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub id: String,
    reqs: Vec<Req>,
}

fn class(names: &[&str]) -> Req {
    Req::Class(names.iter().map(|name| (*name).to_owned()).collect())
}

fn word(words: &[&str]) -> Req {
    Req::Word(words.iter().map(|w| w.to_ascii_lowercase()).collect())
}

fn req_of(token: &str) -> Result<Req, String> {
    if let Some(list) = token.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        return Ok(word(&list.split('/').collect::<Vec<_>>()));
    }
    if let Some(list) = token.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return Ok(word(&list.split('/').collect::<Vec<_>>()));
    }
    let Some(rest) = token.strip_prefix('<') else {
        return Ok(word(&[token]));
    };
    let (body, suffix) = rest
        .split_once('>')
        .ok_or_else(|| format!("{token:?} has no closing `>`"))?;
    let (name, args) = body.split_once(':').unwrap_or((body, ""));
    let verb = || match args.split(',').next().unwrap_or("") {
        "base" => Ok(class(&["Verb.base"])),
        "present" => Ok(class(&["Verb.base", "Verb.3rd"])),
        "past" => Ok(class(&["Verb.past"])),
        "ing" => Ok(class(&["Verb.ing"])),
        other => Err(format!("{token:?}: unknown verb form {other:?}")),
    };
    Ok(match name {
        "Adjective" | "Sensory" => class(&["Adj"]),
        "Adverb" => class(&["Adv"]),
        "Pronoun" => class(&["Pron"]),
        "Article" => word(&["a", "an"]),
        "Compound" => class(&["Compound"]),
        "Noun" | "Mass" => class(&["Noun"]),
        "One" if suffix == "'s" => class(&["Noun's"]),
        "One" => class(&["Noun"]),
        "Nouns" => class(&["Nouns"]),
        "Verb" => verb()?,
        _ => return Err(format!("{token:?}: unknown slot <{name}>")),
    })
}

/// Reads `patterns.txt`. A pattern with a comma after a word (`Cold, Dark Wolves`) is left out:
/// a name has none. The grammar (ADR-44) is left out too, its rules and the patterns that use them:
/// the report counts the fixed shapes.
pub fn shapes(text: &str) -> Result<Vec<Shape>, String> {
    let mut shapes = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', '@', '$']) {
            continue;
        }
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        let [id, _, _, _, _, slots] = fields[..] else {
            return Err(format!("{line:?}: expected six fields"));
        };
        if slots.contains(">,") || slots.contains('$') {
            continue;
        }
        let reqs = slots
            .split_whitespace()
            .map(req_of)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{id}: {e}"))?;
        shapes.push(Shape {
            id: id.to_owned(),
            reqs,
        });
    }
    Ok(shapes)
}

impl Shape {
    /// Whether the words of the name fit the slots of the pattern, one to one.
    pub fn covers(&self, name: &Name) -> bool {
        self.reqs.len() == name.tokens.len()
            && self
                .reqs
                .iter()
                .zip(&name.tokens)
                .all(|(req, token)| match req {
                    Req::Word(words) => words.contains(&token.text),
                    Req::Class(classes) => token.has(classes),
                })
    }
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
    /// Names some pattern could have the shape of, and the same among the known names.
    pub covered: usize,
    pub covered_known: usize,
    /// Names by template, coarse and with noun kinds; and the known ones only.
    pub templates: Counts,
    pub fine: Counts,
    pub known_templates: Counts,
    /// Names no pattern covers, by template (known names only).
    pub uncovered: Counts,
    /// Words by class (`Adj`, `Noun`, `?`, …), the first tag of each.
    pub words: HashMap<String, Counts>,
    /// The first word of a name of two words that ends in a noun (`Last Lanterns`), and the
    /// second of one of three that starts with `the` (`The Lost Boys`): where the idioms are.
    pub modifiers: Counts,
    /// The first word of a name that goes on with `of the` (`Year of the Rat`).
    pub before_of_the: Counts,
    /// Names per target shape.
    pub targets: Vec<Counts>,
    /// Names per pattern id: how many names have its shape.
    pub per_pattern: HashMap<String, usize>,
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
    pub fn add(&mut self, text: &str, lexicon: &Lexicon, patterns: &[Shape]) {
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
        let covering: Vec<&Shape> = patterns.iter().filter(|p| p.covers(&name)).collect();
        for pattern in &covering {
            *self.per_pattern.entry(pattern.id.clone()).or_default() += 1;
        }
        if !covering.is_empty() {
            self.covered += 1;
        }
        if name.is_known() {
            self.known += 1;
            self.known_templates.add(&coarse, text);
            if covering.is_empty() {
                self.uncovered.add(&coarse, text);
            } else {
                self.covered_known += 1;
            }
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
    fn a_pattern_covers_the_names_of_its_shape() {
        let patterns = shapes(
            "adjective-nouns | A | A | 5 | phrase | <Adjective:max3> <Nouns:described,max3>\n\
             number-nouns | N | N | 4 | phrase | {Two/Three/Four} <Nouns:seen,max3>\n\
             year | Y | Y | 4 | phrase | [year/night] of the <One:creature>\n\
             possessive | P | P | 4 | phrase | <One:creature>'s <Nouns:seen>\n\
             as | A | A | 4 | sentence | While <Pronoun> <Verb:present,intransitive>\n\
             comma | C | C | 4 | phrase | <Adjective>, <Adjective> <Nouns:seen>\n",
        )
        .unwrap();
        assert_eq!(patterns.len(), 5, "the comma pattern is left out");
        let covers = |id: &str, text: &str| {
            patterns
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .covers(&name(text))
        };
        assert!(covers("adjective-nouns", "Cold Wolves"));
        assert!(!covers("adjective-nouns", "Cold Wolf"));
        assert!(!covers("adjective-nouns", "The Cold Wolves"));
        assert!(covers("number-nouns", "Three Harbors"));
        assert!(!covers("number-nouns", "Five Harbors"));
        assert!(covers("year", "Year of the Wolf"));
        assert!(
            !covers("year", "Day of the Wolf"),
            "a day is not in the list"
        );
        assert!(
            covers("year", "Year of the Harbor"),
            "the kind of noun is not looked at"
        );
        assert!(covers("possessive", "Wolf's Harbors"));
        assert!(covers("as", "While They Sleep"));
        assert!(covers("as", "While She Sleeps"));
        assert!(!covers("as", "While They Slept"));
    }

    #[test]
    fn the_committed_patterns_parse() {
        let shapes = shapes(PATTERNS).expect("patterns.txt parses");
        assert!(shapes.len() >= 27);
    }

    #[test]
    fn a_survey_counts_each_name_once_and_the_targets() {
        let lexicon = lexicon();
        let patterns = shapes("an | A | A | 5 | phrase | <Adjective> <Nouns:seen>\n").unwrap();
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
            survey.add(text, &lexicon, &patterns);
        }
        assert_eq!(survey.names, 10, "one of two cases, and AC/DC is left out");
        assert_eq!(survey.templates.get("Adj Nouns"), 2);
        assert_eq!(survey.covered, 2);
        assert_eq!(survey.covered_known, 2);
        assert_eq!(survey.known, 9);
        assert_eq!(survey.per_pattern["an"], 2);
        assert_eq!(survey.uncovered.get("the Adjs"), 1);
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
