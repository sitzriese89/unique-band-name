//! The classes of an adjective: what it describes (ADR-30). Three sources, strongest first:
//! the hand-written `adjective-classes.txt`, the attribute WordNet gives the adjective, and
//! keywords in its definition.

use crate::rules::{ATTRIBUTE_CLASSES, CLASS_ORDER, DEFINITION_KEYWORDS};

/// The committed hand file, compiled in.
pub const COMMITTED: &str = include_str!("../adjective-classes.txt");

/// Where the classes of an adjective came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The attribute of its sense, or of the head it is similar to.
    Attribute,
    /// Keywords in the definition.
    Definition,
    /// `adjective-classes.txt`.
    Hand,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Attribute => "attribute",
            Source::Definition => "definition",
            Source::Hand => "hand file",
        }
    }
}

/// An adjective with its classes, in the order of [`CLASS_ORDER`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adjective {
    pub word: String,
    pub classes: Vec<&'static str>,
    pub source: Source,
    /// 1 to 100 (ADR-37); 0 until the lists are scored.
    pub score: u8,
    /// The themes (ADR-41), in the order of `THEME_ORDER`; none for most words.
    pub themes: Vec<&'static str>,
}

impl Adjective {
    /// The line in the adjective list: `word | classes | score`, and `| themes` after it when
    /// there are any.
    pub fn line(&self) -> String {
        format!(
            "{} | {} | {}{}",
            self.word,
            self.classes.join(" "),
            self.score,
            crate::themes::field(&self.themes)
        )
    }
}

/// One line of the hand file: classes set by hand, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandClass {
    pub word: String,
    /// Empty when the line leaves the word out (`none`).
    pub classes: Vec<&'static str>,
    pub reason: String,
}

/// Reads the hand file: `word | classes | reason`, each word once, each class known, a
/// reason on every line. `none` instead of classes leaves the word out.
pub fn parse(text: &str) -> Result<Vec<HandClass>, String> {
    let mut found: Vec<HandClass> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        let [word, classes, reason] = fields[..] else {
            return Err(format!("{line:?}: expected `word | classes | reason`"));
        };
        if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(format!("{line:?}: the word is not lowercase ASCII letters"));
        }
        if reason.is_empty() {
            return Err(format!("{line:?}: a line needs a reason"));
        }
        if found.iter().any(|h| h.word == word) {
            return Err(format!("{word:?} twice in the hand file"));
        }
        let classes = if classes == "none" {
            Vec::new()
        } else {
            parse_classes(classes).map_err(|e| format!("{line:?}: {e}"))?
        };
        found.push(HandClass {
            word: word.to_owned(),
            classes,
            reason: reason.to_owned(),
        });
    }
    Ok(found)
}

/// Space-separated classes: at least one, each known and once, put in the order of
/// [`CLASS_ORDER`].
pub fn parse_classes(field: &str) -> Result<Vec<&'static str>, String> {
    let mut classes = Vec::new();
    for name in field.split_whitespace() {
        let class = CLASS_ORDER
            .iter()
            .find(|c| **c == name)
            .ok_or_else(|| format!("{name:?} is not a class"))?;
        if classes.contains(class) {
            return Err(format!("{name:?} twice"));
        }
        classes.push(*class);
    }
    if classes.is_empty() {
        return Err("a word needs a class".into());
    }
    Ok(in_order(classes))
}

/// The classes the attribute nouns of an adjective give, with the noun that gave each.
pub fn attribute_classes(lemmas: &[String]) -> Vec<(&'static str, String)> {
    let mut found: Vec<(&'static str, String)> = Vec::new();
    for lemma in lemmas {
        for (noun, classes) in ATTRIBUTE_CLASSES {
            if noun == lemma {
                for class in *classes {
                    if !found.iter().any(|(c, _)| c == class) {
                        found.push((class, lemma.clone()));
                    }
                }
            }
        }
    }
    found
}

/// The most classes a definition gives.
const MAX_DEFINITION_CLASSES: usize = 2;

/// The classes a definition's words give, with the keyword that gave each: the clause before
/// the first `;`, without brackets, in whole lowercase words (a keyword ending in `*` matches
/// the start of a word). When more than [`MAX_DEFINITION_CLASSES`] match, the ones whose
/// keyword comes first in the clause stay.
pub fn definition_classes(definition: &str) -> Vec<(&'static str, &'static str)> {
    let words = clause_words(definition);
    // For each class, the keyword of its earliest word in the clause.
    let mut found: Vec<(usize, &'static str, &'static str)> = Vec::new();
    for (class, keywords) in DEFINITION_KEYWORDS {
        let hit = words.iter().enumerate().find_map(|(at, word)| {
            keywords
                .iter()
                .find(|keyword| keyword_matches(keyword, word))
                .map(|keyword| (at, *class, *keyword))
        });
        found.extend(hit);
    }
    found.sort_by_key(|(at, ..)| *at);
    found.truncate(MAX_DEFINITION_CLASSES);
    found
        .into_iter()
        .map(|(_, class, keyword)| (class, keyword))
        .collect()
}

/// The words of the first clause of a definition, lowercase, without brackets: the text before
/// the first `;`, split at anything that is not a letter.
pub fn clause_words(definition: &str) -> Vec<String> {
    let mut clause = String::new();
    let mut depth = 0usize;
    for c in definition.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => break,
            _ if depth == 0 => clause.extend(c.to_lowercase()),
            _ => {}
        }
    }
    clause
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether a lowercase `word` is the `keyword`; a keyword ending in `*` matches the start of a
/// word.
pub fn keyword_matches(keyword: &str, word: &str) -> bool {
    match keyword.strip_suffix('*') {
        Some(stem) => word.starts_with(stem),
        None => word == keyword,
    }
}

/// Orders classes as [`CLASS_ORDER`].
pub fn in_order(mut classes: Vec<&'static str>) -> Vec<&'static str> {
    classes.sort_by_key(|c| CLASS_ORDER.iter().position(|o| o == c));
    classes
}
