//! Random band names from ideas (SPEC §6.5, ADR-19, ADR-47).
//!
//! An idea is a way to make a name that means something, with its own hand-picked words
//! (`ideas.txt`). A name is a pure function of a seed and the options: a small PRNG
//! (SplitMix64) picks an idea by weight, a template of it, and one of the names that template
//! can make. The caller (the server) draws the seed; nothing here touches the OS.
//!
//! The modules: `ideas` (the data file and its parser), `names` (what a template can make),
//! `include` (the word to include), `invented` (new words with the sound of old names,
//! ADR-46), `safety` (what never comes out), `lexicon` (the word lists), `random`, `level` and
//! `api` (the public types). This module has the flow from the options to a name.

mod api;
mod ideas;
mod include;
mod invented;
mod level;
mod lexicon;
mod names;
mod random;
mod safety;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use crate::name::BandName;

use ideas::{Idea, table};
use include::Include;
use names::{Entry, names_of, plain_names};
use random::SplitMix64;
use safety::names_group;

pub use api::{
    GenerateError, GenerateOptions, GeneratedName, IdeaError, IdeaId, IdeaInfo, NameWord, ideas,
};
pub use include::{IncludedWord, MAX_WORD_CHARS, WordError};
pub use invented::{InventedWord, invented_word};
pub use level::{Level, LevelError, LevelInfo, levels};

/// Makes a random band name from `seed`, with no word to include: the same seed always gives
/// the same name. See [`generate_with`].
pub fn generate_name(seed: u64) -> BandName {
    generate_with(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    })
    .expect("a name without options is always made")
    .name
}

/// An idea that can make a name under the options, with the names it can make.
struct Offer {
    idea: usize,
    /// The templates of the level that can make at least one name; none for the invented idea.
    templates: Vec<(level::Level, Cow<'static, [Entry]>)>,
}

/// What can be drawn under `options`, never empty. It does not depend on the seed, so
/// [`GenerateOptions::check`] and [`generate_with`] agree.
fn offers(options: &GenerateOptions) -> Result<Vec<Offer>, GenerateError> {
    let group = |word: &IncludedWord| names_group(word.as_str());
    if options.word.as_ref().is_some_and(group) {
        return Err(GenerateError::WordNamesGroup);
    }
    let include = options.word.as_ref().map(Include::new);
    let offer = |index: usize, idea: &'static Idea| {
        if options.level.is_some_and(|level| !idea.has_level(level)) {
            return None;
        }
        if idea.invented {
            // An invented word cannot hold a word.
            return include.is_none().then(|| Offer {
                idea: index,
                templates: Vec::new(),
            });
        }
        let templates: Vec<_> = idea
            .templates
            .iter()
            .enumerate()
            .filter(|(_, t)| options.level.is_none_or(|level| t.level == level))
            .map(|(at, template)| {
                let names = match &include {
                    None => Cow::Borrowed(plain_names(index)[at].as_slice()),
                    Some(include) => Cow::Owned(names_of(idea, template, Some(include))),
                };
                (template.level, names)
            })
            .filter(|(_, names)| !names.is_empty())
            .collect();
        (!templates.is_empty()).then_some(Offer {
            idea: index,
            templates,
        })
    };
    if let Some(IdeaId(index)) = options.idea {
        let idea = &table()[index];
        if options.level.is_some_and(|level| !idea.has_level(level)) {
            return Err(GenerateError::LevelDoesNotFit);
        }
        return offer(index, idea)
            .map(|offer| vec![offer])
            .ok_or(GenerateError::WordDoesNotFit);
    }
    let offers: Vec<Offer> = table()
        .iter()
        .enumerate()
        .filter_map(|(index, idea)| offer(index, idea))
        .collect();
    // Without a level every word fits somewhere: an unknown one is a noun.
    if offers.is_empty() {
        Err(GenerateError::LevelDoesNotFit)
    } else {
        Ok(offers)
    }
}

/// Makes a random band name from `options`: the same options always give the same name.
///
/// The name is valid per [`BandName::parse`]. It never uses a word twice or one word inside
/// another, except where a saying repeats a word on purpose (`Dust Before Dust`).
///
/// With a word, the name contains it, in a slot its part of speech fits and the form that slot
/// takes (the typed one preferred); a word of a list always fits its slot, and an unknown word
/// is a noun. A word that names a group of people is always refused (ADR-48). Any other word
/// never fails without a chosen idea and level. With them it may:
/// see [`GenerateError`], which is the same for every seed (ADR-32).
pub fn generate_with(options: &GenerateOptions) -> Result<GeneratedName, GenerateError> {
    let mut offers = offers(options)?;
    let mut rng = SplitMix64(options.seed);
    if options.idea.is_none() {
        let avoided = |offer: &Offer| options.avoid.contains(&IdeaId(offer.idea));
        if !offers.iter().all(&avoided) {
            offers.retain(|offer| !avoided(offer));
        }
    }
    let weights: Vec<u64> = offers.iter().map(|o| table()[o.idea].weight).collect();
    let offer = offers.swap_remove(rng.weighted(&weights));
    let idea = IdeaId(offer.idea);
    if table()[offer.idea].invented {
        return Ok(invented(idea, options, rng.next_u64()));
    }

    // Half the draws take the typed form of the word, when the idea has a slot for it.
    let typed = options.word.is_some()
        && rng.below(2) == 0
        && offer
            .templates
            .iter()
            .any(|(_, n)| n.iter().any(|e| e.typed));
    let pools: Vec<(level::Level, Vec<&Entry>)> = offer
        .templates
        .iter()
        .map(|(level, names)| (*level, names.iter().filter(|e| !typed || e.typed).collect()))
        .filter(|(_, names): &(_, Vec<&Entry>)| !names.is_empty())
        .collect();
    let weights: Vec<u64> = pools
        .iter()
        .map(|(_, names)| template_weight(names.len()))
        .collect();
    let (level, names) = &pools[rng.weighted(&weights)];
    let entry = rng.pick(names);
    Ok(GeneratedName {
        name: BandName::parse(&entry.text()).expect("a name made of words is valid"),
        idea,
        level: *level,
        words: entry.words.clone(),
        content_words: entry
            .words
            .iter()
            .filter(|word| word.keepable)
            .map(|word| word.text.to_lowercase())
            .collect(),
    })
}

/// How often a template of an idea is drawn, by the number of names it can make: the square
/// root. Between an even draw of templates (a template of 3 names would repeat them over and
/// over) and an even draw of names (a template with two slots would take over its idea).
fn template_weight(names: usize) -> u64 {
    (names as u64 * 1_000_000).isqrt()
}

/// A name of the invented idea: one invented word.
fn invented(idea: IdeaId, options: &GenerateOptions, seed: u64) -> GeneratedName {
    let word = invented_word(seed).word;
    GeneratedName {
        name: BandName::parse(&word).expect("an invented word is a valid name"),
        idea,
        level: level::Level::One,
        content_words: vec![word.to_lowercase()],
        words: vec![NameWord {
            // With the idea or the level of one word, the word could not be sent back.
            keepable: options.idea.is_none() && options.level.is_none() && !names_group(&word),
            text: word,
            included: false,
        }],
    }
}
