//! The pinned nouns (`keep.txt`): a few evocative words WordNet files under categories the
//! tool leaves out, tagged by hand (ADR-28).

use crate::forms;
use crate::lists::{Context, KIND_ORDER, Noun};

/// The committed pins, compiled in.
pub const COMMITTED: &str = include_str!("../keep.txt");

/// Reads the pins: `forms | kinds`, as in the noun list. A `plain` mark is not allowed.
pub fn parse(text: &str) -> Result<Vec<Noun>, String> {
    let mut nouns = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (words, kinds) = line
            .split_once('|')
            .ok_or_else(|| format!("{line:?}: expected `forms | kinds`"))?;
        let words: Vec<&str> = words.split_whitespace().collect();
        let (singular, plural) = match words[..] {
            [singular] => (singular, None),
            [singular, plural] => (singular, Some(plural)),
            _ => return Err(format!("{line:?}: expected a singular and maybe a plural")),
        };
        let mut tags = Vec::new();
        for kind in kinds.split_whitespace() {
            let kind = KIND_ORDER
                .iter()
                .find(|k| **k == kind)
                .ok_or_else(|| format!("{line:?}: {kind:?} is not a kind"))?;
            tags.push(*kind);
        }
        if tags.is_empty() {
            return Err(format!("{line:?}: a noun needs a kind"));
        }
        nouns.push(Noun {
            singular: singular.to_owned(),
            plural: plural.map(str::to_owned),
            kinds: tags,
            plain: false,
            score: 0,
            themes: Vec::new(),
            held: false,
        });
    }
    Ok(nouns)
}

impl Context<'_> {
    /// Checks a pin against the dictionary: a WordNet noun, every form a SCOWL word, not
    /// blocked.
    pub fn check_pin(&self, noun: &Noun) -> Result<(), String> {
        let entry = self
            .wordnet
            .entries
            .iter()
            .find(|e| e.pos == "n" && e.lemma == noun.singular)
            .ok_or_else(|| format!("{:?} is not a noun of WordNet", noun.singular))?;
        for form in std::iter::once(&noun.singular).chain(noun.plural.as_ref()) {
            if !self.is_word(form) {
                return Err(format!("{form:?} is not a word of SCOWL"));
            }
            if self.blocklist.blocks(form, 'n') {
                return Err(format!("{form:?} is on the blocklist"));
            }
        }
        // A plural that is not what WordNet and the spelling rules make is a typo.
        if let Some(plural) = &noun.plural {
            let expected = forms::noun_plural(&entry.lemma, &entry.forms, |f| self.is_word(f));
            if expected.as_deref() != Some(plural) {
                return Err(format!(
                    "{:?}: the plural should be {expected:?}",
                    noun.singular
                ));
            }
        }
        Ok(())
    }
}
