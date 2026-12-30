//! Random band names from ideas (SPEC §6.5, ADR-19, ADR-47).
//!
//! An idea is a way to make a name that means something, with its own hand-picked words
//! (`ideas.txt`). A name is a pure function of a seed and the options: a small PRNG
//! (SplitMix64) picks an idea by weight, a template of it, and one of the names that template
//! can make. The caller (the server) draws the seed; nothing here touches the OS.
//!
//! The modules: `ideas` (the data file and its parser), `names` (what a template can make),
//! `list` (a list of names, ADR-50), `include` (the word to include), `invented` (new words with
//! the sound of old names, ADR-46), `safety` (what never comes out), `lexicon` (the word lists),
//! `random`, `level` and `api` (the public types). This module has the flow from the options to a
//! name.

mod api;
mod ideas;
mod include;
mod invented;
mod level;
mod lexicon;
mod list;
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
use safety::is_refused_word;
pub(crate) use safety::{group_words, names_group};

pub use api::{
    GenerateError, GenerateOptions, GeneratedName, IdeaError, IdeaId, IdeaInfo, NameWord, ideas,
};
pub use include::{IncludedWord, MAX_WORD_CHARS, WordError};
pub use invented::{InventedWord, invented_word};
pub use level::{Level, LevelError, LevelInfo, levels};
pub use list::generate_list;
#[cfg(test)]
pub(crate) use safety::is_avoided;
pub(crate) use safety::{HATE_SLOGANS, refused_words};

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
    let refused = |word: &IncludedWord| is_refused_word(word.as_str());
    if options.word.as_ref().is_some_and(refused) {
        return Err(GenerateError::WordRefused);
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
/// is a noun. A word that names a group of people is always refused (ADR-48), as is one of
/// `refused.txt` (ADR-52). Any other word
/// never fails without a chosen idea and level. With them it may:
/// see [`GenerateError`], which is the same for every seed (ADR-32).
pub fn generate_with(options: &GenerateOptions) -> Result<GeneratedName, GenerateError> {
    let mut offers = offers(options)?;
    let mut rng = SplitMix64(options.seed);
    drop_avoided(&mut offers, options);
    let weights: Vec<u64> = offers.iter().map(|o| table()[o.idea].weight).collect();
    let offer = offers.swap_remove(rng.weighted(&weights));
    let idea = IdeaId(offer.idea);
    if table()[offer.idea].invented {
        return Ok(invented(idea, options, rng.next_u64()));
    }
    let (template, entry) =
        draw_entry(&mut rng, options, &offer, |_| 0, |_| true).expect("an offer has a name");
    Ok(named(idea, offer.templates[template].0, entry))
}

/// Leaves out the avoided ideas, when the idea is drawn and others are left.
fn drop_avoided(offers: &mut Vec<Offer>, options: &GenerateOptions) {
    if options.idea.is_none() {
        let avoided = |offer: &Offer| options.avoid.contains(&IdeaId(offer.idea));
        if !offers.iter().all(&avoided) {
            offers.retain(|offer| !avoided(offer));
        }
    }
}

/// Draws one of the names of `offer` that are `free`: a template, then one of its names. Only
/// the templates with a free name that have the fewest `uses` are drawn from. Returns the index
/// of the template and the name; `None` when none is free. Not for the invented idea, which has
/// no templates.
fn draw_entry<'a>(
    rng: &mut SplitMix64,
    options: &GenerateOptions,
    offer: &'a Offer,
    uses: impl Fn(usize) -> usize,
    free: impl Fn(&Entry) -> bool,
) -> Option<(usize, &'a Entry)> {
    // One pass over the names: asking whether a name is free is the costly part.
    let mut due: Vec<(usize, Vec<&Entry>)> = offer
        .templates
        .iter()
        .enumerate()
        .map(|(at, (_, names))| (at, names.iter().filter(|e| free(e)).collect()))
        .filter(|(_, names): &(_, Vec<&Entry>)| !names.is_empty())
        .collect();
    let least = due.iter().map(|&(at, _)| uses(at)).min()?;
    due.retain(|&(at, _)| uses(at) == least);
    // Half the draws take the typed form of the word, when the idea has a slot for it.
    let typed = options.word.is_some()
        && rng.below(2) == 0
        && due.iter().any(|(_, names)| names.iter().any(|e| e.typed));
    if typed {
        due.iter_mut()
            .for_each(|(_, names)| names.retain(|e| e.typed));
        due.retain(|(_, names)| !names.is_empty());
    }
    // A template weighs the same whether or not some of its names are taken.
    let weights: Vec<u64> = due
        .iter()
        .map(|&(at, _)| {
            let names = &offer.templates[at].1;
            template_weight(names.iter().filter(|e| !typed || e.typed).count())
        })
        .collect();
    let (at, names) = &due[rng.weighted(&weights)];
    Some((*at, *rng.pick(names)))
}

/// The name of an entry.
fn named(idea: IdeaId, level: level::Level, entry: &Entry) -> GeneratedName {
    GeneratedName {
        name: BandName::parse(&entry.text()).expect("a name made of words is valid"),
        idea,
        level,
        words: entry.words.clone(),
        content_words: entry
            .words
            .iter()
            .filter(|word| word.keepable)
            .map(|word| word.text.to_lowercase())
            .collect(),
    }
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
            keepable: options.idea.is_none()
                && options.level.is_none()
                && !names_group(&word)
                && !is_refused_word(&word),
            text: word,
            included: false,
        }],
    }
}
