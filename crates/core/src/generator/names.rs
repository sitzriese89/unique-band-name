//! The names a template can make, with or without a word to include, under the safety rules
//! (SPEC §6.5, ADR-47). The lists are short, so every name is listed and one is drawn: what
//! fits needs no retries, and whether anything fits does not depend on a seed.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::api::NameWord;
use super::ideas::{Idea, Template, Token, table};
use super::include::Include;
use super::lexicon::lexicon;
use super::safety::{is_avoided, is_skin_colour};

/// A name a template can make.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    /// The words in order. A word of a list and the word to include are `keepable`; a fixed
    /// word of the template is not.
    pub(super) words: Vec<NameWord>,
    /// Whether the word to include is in the form typed.
    pub(super) typed: bool,
}

impl Entry {
    pub(super) fn text(&self) -> String {
        let words: Vec<&str> = self.words.iter().map(|w| w.text.as_str()).collect();
        words.join(" ")
    }
}

/// A shorter word is inside too many others to matter (`a`, `in`): it only counts as equal.
const CONTAINED_MIN_LETTERS: usize = 3;

/// Every form of the listed words, by form, in lowercase: `wolves` → `wolf`, `wolves`.
pub(super) fn forms_of(word: &str) -> &'static [&'static str] {
    static FORMS: OnceLock<HashMap<&str, Vec<&str>>> = OnceLock::new();
    let forms = FORMS.get_or_init(|| {
        let lexicon = lexicon();
        let mut forms: HashMap<&str, Vec<&str>> = HashMap::new();
        let nouns = lexicon
            .nouns
            .iter()
            .map(|n| std::iter::once(n.singular).chain(n.plural).collect());
        let verbs = lexicon
            .verbs
            .iter()
            .map(|v| vec![v.base, v.third, v.past, v.ing]);
        for entry in nouns.chain(verbs).collect::<Vec<Vec<&str>>>() {
            for form in &entry {
                forms.entry(form).or_default().extend(&entry);
            }
        }
        forms
    });
    forms.get(word).map_or(&[], Vec::as_slice)
}

/// Whether `word` (lowercase) names a person: marked in an idea list, or a person noun of the
/// word lists.
pub(super) fn is_person(word: &str) -> bool {
    static PEOPLE: OnceLock<HashSet<String>> = OnceLock::new();
    PEOPLE
        .get_or_init(|| {
            let marked = table()
                .iter()
                .flat_map(|idea| &idea.lists)
                .flat_map(|list| &list.words)
                .filter(|word| word.person)
                .map(|word| word.text.to_lowercase());
            let listed = lexicon()
                .nouns
                .iter()
                .filter(|noun| noun.person)
                .flat_map(|noun| std::iter::once(noun.singular).chain(noun.plural))
                .map(str::to_owned);
            marked.chain(listed).collect()
        })
        .contains(word)
}

/// Whether one of the two is the other, or the other with a plural `s` or `es`.
fn is_form(a: &str, b: &str) -> bool {
    let plural = |a: &str, b: &str| ["s", "es"].iter().any(|s| a.strip_suffix(s) == Some(b));
    a == b || plural(a, b) || plural(b, a)
}

/// Whether the name may come out. A word comes twice only where the template names its list
/// twice (`Dust Before Dust`), and no word of a slot is inside another. A whole name, which a
/// person read, may repeat what it likes (ADR-49).
fn is_allowed(template: &Template, entry: &Entry) -> bool {
    let lower: Vec<String> = entry.words.iter().map(|w| w.text.to_lowercase()).collect();
    let on_purpose = |i: usize, j: usize| {
        matches!(template.tokens[i], Token::Slot(_))
            && template.tokens[i] == template.tokens[j]
            && lower[i] == lower[j]
    };
    let contained = |inner: usize, outer: usize| {
        std::iter::once(lower[inner].as_str())
            .chain(forms_of(&lower[inner]).iter().copied())
            .any(|form| form.len() >= CONTAINED_MIN_LETTERS && lower[outer].contains(form))
    };
    let twice = (0..lower.len()).any(|i| {
        (0..lower.len()).any(|j| {
            i != j
                && !on_purpose(i, j)
                && (lower[i] == lower[j]
                    || (entry.words[i].keepable && entry.words[j].keepable && contained(i, j)))
        })
    });
    let colour = lower
        .windows(2)
        .any(|pair| is_skin_colour(&pair[0]) && is_person(&pair[1]));
    // A word to include can be a fixed word of the template, or its plural.
    let fixed =
        (0..lower.len()).any(|i| {
            entry.words[i].included
                && template.tokens.iter().zip(&lower).any(|(token, other)| {
                    matches!(token, Token::Fixed(_)) && is_form(&lower[i], other)
                })
        });
    let repeated = (twice || fixed) && !template.is_whole();
    !repeated && !colour && !is_avoided(&entry.text())
}

/// Every name of `template` of `idea`; with a word to include, every name that holds it.
pub(super) fn names_of(idea: &Idea, template: &Template, include: Option<&Include>) -> Vec<Entry> {
    // Where the word to include goes: nowhere without one, otherwise each slot it fits.
    let places: Vec<Option<(usize, &str)>> = match include {
        None => vec![None],
        Some(include) => template
            .tokens
            .iter()
            .enumerate()
            .flat_map(|(at, token)| match *token {
                Token::Slot(list) => include
                    .forms_in(&idea.lists[list])
                    .into_iter()
                    .map(|form| Some((at, form)))
                    .collect(),
                Token::Fixed(_) => Vec::new(),
            })
            .collect(),
    };
    let word = |text: &str, keepable, included| NameWord {
        text: text.to_owned(),
        keepable,
        included,
    };
    let mut names = Vec::new();
    for place in places {
        let mut partial = vec![Vec::new()];
        for (at, token) in template.tokens.iter().enumerate() {
            let choices: Vec<NameWord> = match (*token, place) {
                (Token::Slot(_), Some((slot, form))) if slot == at => vec![word(form, true, true)],
                (Token::Slot(list), _) => idea.lists[list]
                    .words
                    .iter()
                    .map(|w| word(w.text, true, false))
                    .collect(),
                (Token::Fixed(text), _) => vec![word(text, false, false)],
            };
            partial = partial
                .iter()
                .flat_map(|words: &Vec<NameWord>| {
                    choices.iter().map(move |choice| {
                        let mut words = words.clone();
                        words.push(choice.clone());
                        words
                    })
                })
                .collect();
        }
        let typed = include
            .zip(place)
            .is_some_and(|(include, (_, form))| form.to_lowercase() == include.typed);
        names.extend(
            partial
                .into_iter()
                .map(|words| Entry { words, typed })
                .filter(|entry| is_allowed(template, entry)),
        );
    }
    names
}

/// [`names_of`] without a word, for every template of the idea at `index`, computed once.
pub(super) fn plain_names(index: usize) -> &'static [Vec<Entry>] {
    static NAMES: OnceLock<Vec<Vec<Vec<Entry>>>> = OnceLock::new();
    &NAMES.get_or_init(|| {
        table()
            .iter()
            .map(|idea| {
                idea.templates
                    .iter()
                    .map(|template| names_of(idea, template, None))
                    .collect()
            })
            .collect()
    })[index]
}
