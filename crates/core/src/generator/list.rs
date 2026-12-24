//! A list of names, no two of them alike (SPEC §6.5, ADR-50): a pure function of the options,
//! a count and the seed.
//!
//! The ideas share the list by their weights. Each place is then drawn from the names of its
//! idea that are left, of the templates the list has used least, so nothing is drawn again until
//! it fits.

use std::collections::HashSet;
use std::sync::OnceLock;

use super::api::NameWord;
use super::ideas::{Kind, table};
use super::lexicon::everyday_verbs;
use super::names::{Entry, forms_of};
use super::random::SplitMix64;
use super::{
    GenerateError, GenerateOptions, GeneratedName, IdeaId, Offer, draw_entry, drop_avoided,
    invented, named, offers,
};

#[cfg(test)]
mod tests;

/// A whole name has no content words: its words of this many letters or more stand for them,
/// without the [`FUNCTION_WORDS`].
const WHOLE_WORD_LETTERS: usize = 3;

/// The words of three letters in whole names that say nothing about them: two names may both
/// have one.
const FUNCTION_WORDS: [&str; 14] = [
    "the", "you", "for", "and", "all", "was", "who", "not", "has", "let", "out", "too", "its",
    "but",
];

/// The invented words drawn for one place before the idea counts as run out. There are
/// thousands of them, so one that the list already has is rare.
const INVENTED_DRAWS: usize = 8;

/// The names and words a list has so far.
#[derive(Default)]
struct Used {
    names: HashSet<String>,
    /// Every form of every word compared, in lowercase.
    words: HashSet<String>,
}

impl Used {
    fn allows(&self, words: &[NameWord]) -> bool {
        !self.names.contains(&text_of(words))
            && compared(words).iter().all(|w| !self.words.contains(w))
    }

    fn add(&mut self, words: &[NameWord]) {
        self.names.insert(text_of(words));
        self.words.extend(compared(words));
    }
}

fn text_of(words: &[NameWord]) -> String {
    let words: Vec<String> = words.iter().map(|w| w.text.to_lowercase()).collect();
    words.join(" ")
}

/// `Wolf's` → `wolf`.
fn plain(word: &str) -> String {
    let mut word = word.to_lowercase();
    if word.ends_with("'s") {
        word.truncate(word.len() - 2);
    }
    word
}

/// A word without a regular ending is at least this long: `Red` is no form of `R`.
const BASE_LETTERS: usize = 3;

/// The everyday verbs that an idea has in its own list, with their pasts: the word lists lack
/// them, and no ending shows that "thought" is "think". Only these, so that no other words of
/// lists without a typed word count as the same.
fn idea_pasts() -> &'static [(&'static str, &'static str)] {
    static PASTS: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    PASTS.get_or_init(|| {
        let listed: HashSet<String> = table()
            .iter()
            .flat_map(|idea| &idea.lists)
            .filter(|list| list.kind == Kind::Verb)
            .flat_map(|list| &list.words)
            .map(|word| word.text.to_lowercase())
            .collect();
        everyday_verbs()
            .iter()
            .filter(|verb| listed.contains(verb.base))
            .map(|verb| (verb.base, verb.past))
            .collect()
    })
}

/// Everything `word` (plain) may be a form of, and every listed form of those. The word lists
/// lack many words of the ideas (`drown`, `king`), so the regular endings count too: `Drowned`
/// and `Kings` are forms of `Drown` and `King`. A base that is no word does no harm.
fn forms(word: &str) -> Vec<String> {
    let mut bases = vec![word.to_owned()];
    for (ending, instead) in [
        ("s", ""),
        ("es", ""),
        ("d", ""),
        ("ed", ""),
        ("ing", ""),
        ("ing", "e"),
    ] {
        if let Some(base) = word.strip_suffix(ending)
            && base.len() >= BASE_LETTERS
        {
            bases.push(format!("{base}{instead}"));
        }
    }
    let listed: Vec<&str> = bases.iter().flat_map(|b| forms_of(b)).copied().collect();
    bases.extend(listed.into_iter().map(str::to_owned));
    for &(verb, past) in idea_pasts() {
        if bases.iter().any(|b| b == verb || b == past) {
            bases.extend([verb.to_owned(), past.to_owned()]);
        }
    }
    bases
}

/// Every form of the words of a name that no other name of the list may have: its content words,
/// or for a whole name, which has none, its longer words. The word to include is left out.
fn compared(words: &[NameWord]) -> Vec<String> {
    let whole = words.iter().all(|w| !w.keepable && !w.included);
    let forms_of_word = |word: &NameWord| forms(&plain(&word.text));
    let included: HashSet<String> = words
        .iter()
        .filter(|w| w.included)
        .flat_map(forms_of_word)
        .collect();
    words
        .iter()
        .filter(|w| {
            if whole {
                let word = plain(&w.text);
                word.len() >= WHOLE_WORD_LETTERS && !FUNCTION_WORDS.contains(&word.as_str())
            } else {
                w.keepable
            }
        })
        .flat_map(forms_of_word)
        .filter(|form| !included.contains(form))
        .collect()
}

/// Shares `places` among weighted items, by systematic sampling: every item gets its weight's
/// share, rounded down or up, and over many seeds exactly its share. Returns the item of each
/// place.
fn share(rng: &mut SplitMix64, weights: &[u64], places: usize) -> Vec<usize> {
    let total: u64 = weights.iter().sum();
    // In units of `1 / places` of a weight: the places are `total` apart from a random start.
    let start = rng.below(usize::try_from(total).expect("small weights")) as u64;
    let mut end = 0;
    let mut place = 0;
    let mut items = Vec::with_capacity(places);
    for (item, &weight) in weights.iter().enumerate() {
        end += weight * places as u64;
        while place < places && start + place as u64 * total < end {
            items.push(item);
            place += 1;
        }
    }
    items
}

/// One name of `offer` that the list allows, of a template with the fewest `uses`, which it
/// counts; `None` when it has none left.
fn draw(
    rng: &mut SplitMix64,
    options: &GenerateOptions,
    offer: &Offer,
    used: &Used,
    uses: &mut [usize],
) -> Option<GeneratedName> {
    let idea = IdeaId(offer.idea);
    if table()[offer.idea].invented {
        return (0..INVENTED_DRAWS)
            .map(|_| invented(idea, options, rng.next_u64()))
            .find(|name| used.allows(name.words()));
    }
    let free = |entry: &Entry| used.allows(&entry.words);
    let (template, entry) = draw_entry(rng, options, offer, |at| uses[at], free)?;
    uses[template] += 1;
    Some(named(idea, offer.templates[template].0, entry))
}

/// Makes up to `count` names from `options`, no two the same or with a content word in common
/// (the word to include excepted): the same options and count always give the same list.
///
/// The ideas that fit share the list by their weights. When one runs out of names, its places
/// go to the others; when all have, the list is shorter than `count`. The list is refused
/// exactly when [`GenerateOptions::check`] refuses the options, and otherwise has a name if
/// `count` is at least 1.
pub fn generate_list(
    options: &GenerateOptions,
    count: usize,
) -> Result<Vec<GeneratedName>, GenerateError> {
    let mut offers = offers(options)?;
    drop_avoided(&mut offers, options);
    let mut rng = SplitMix64(options.seed);
    let weight = |offer: &Offer| table()[offer.idea].weight;
    let weights: Vec<u64> = offers.iter().map(weight).collect();
    // The offer of each place still to fill.
    let mut places = share(&mut rng, &weights, count);
    let mut run_out = vec![false; offers.len()];
    let mut used = Used::default();
    // How often each template of each offer is in the list.
    let mut uses: Vec<Vec<usize>> = offers.iter().map(|o| vec![0; o.templates.len()]).collect();
    let mut names = Vec::with_capacity(count);
    let mut at = 0;
    while let Some(&offer) = places.get(at) {
        at += 1;
        if run_out[offer] {
            continue;
        }
        if let Some(name) = draw(&mut rng, options, &offers[offer], &used, &mut uses[offer]) {
            used.add(name.words());
            names.push(name);
            continue;
        }
        run_out[offer] = true;
        let left = 1 + places[at..].iter().filter(|&&o| o == offer).count();
        let others: Vec<usize> = (0..offers.len()).filter(|&o| !run_out[o]).collect();
        if !others.is_empty() {
            let weights: Vec<u64> = others.iter().map(|&o| weight(&offers[o])).collect();
            let shared = share(&mut rng, &weights, left);
            places.extend(shared.into_iter().map(|o| others[o]));
        }
    }
    rng.shuffle(&mut names);
    Ok(names)
}
