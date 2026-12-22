//! Random band names from tagged word lists and patterns (SPEC §6.5, ADR-19, ADR-21).
//!
//! A name is a pure function of a seed: a small PRNG (SplitMix64) seeded with it picks a
//! pattern by weight, then a word for each of the pattern's slots. A slot can ask for nouns of
//! certain kinds (`<Nouns> of <material|abstract|time>`), so the words fit their place. The
//! caller (the server) draws the seed; nothing here touches the OS.
//!
//! Generation first builds a [`Generated`] (the pattern and the words chosen for it), then
//! writes it out as a [`BandName`]. Options steer it: a word to include takes a slot that fits
//! it, and a chosen pattern replaces the draw by weight ([`generate_with`], ADR-32). The
//! patterns are a data file, `patterns.txt` (ADR-36), parsed in `patterns.rs`.
//! The file also has a small grammar, expanded into shapes when it is parsed, and a level asks for
//! names of one word, two, a phrase or a sentence (ADR-44).
//!
//! The modules: `lexicon` (the word lists), `fit` (which words go together), `slots` (the parts of a
//! pattern), `patterns`, `draw` (the random picks), `generated` (the words of a name and how it is
//! written), `include` (the word to include), `invented` (new words with the sound of old names,
//! not yet part of any name, ADR-46), `safety` (what never comes out), `score`, `theme`,
//! `level` and `api` (the public types). This module has the flow from the options to a name.

mod api;
mod draw;
mod fit;
mod generated;
mod include;
mod invented;
mod level;
mod lexicon;
mod patterns;
mod safety;
mod score;
mod slots;
#[cfg(test)]
mod test_util;
#[cfg(test)]
mod tests;
mod theme;

use crate::name::BandName;

use draw::{Drawing, SplitMix64, draw, draw_theme, pick_pattern, pick_scored, within};
use fit::fits_noun;
use generated::{Generated, Part, resolve_articles};
use include::{Include, custom_of, include_for, word_case};

pub use api::{
    ContentWord, GenerateError, GenerateOptions, GeneratedName, Lemma, NameWord, PatternError,
    PatternId, PatternInfo, Theme, patterns,
};
pub use include::{IncludedWord, MAX_WORD_CHARS, WordError};
pub use invented::{InventedWord, invented_word};
pub use level::{Level, LevelError, LevelInfo, levels};
pub use lexicon::WordList;
pub(crate) use lexicon::syllables;
use lexicon::{Lexicon, Noun, lexicon};
use patterns::{Shape, all, table};
use safety::{colour_before_person, is_avoided};
use slots::Slot::Verb as V;
use slots::{Form, Written};
use theme::Preference;

/// Makes a random band name from `seed`, with no word to include: the same
/// seed always gives the same name. See [`generate_with`].
pub fn generate_name(seed: u64) -> BandName {
    let generated = build(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    });
    generated.to_name()
}

/// Makes a random band name from `options`: the same options always give the same name.
///
/// The name is valid per [`BandName::parse`] with a non-empty key, its words are in Title
/// case (`of`, `the`, `and`, `as`, `with`, `to`, `beyond` and `across` inside it stay
/// lowercase), and it never uses the same word twice (`Crystal Crystals`) or one word inside
/// another (`Wolf and the Werewolves`).
///
/// With a word, the name contains it: a listed word in any of its forms (the typed
/// one preferred) where the generator could have put it, an unknown one as written, in front of
/// a noun. Without a pattern, generation never fails: when a word leaves too few choices, it
/// falls back to `<Word> <Nouns>`. With a pattern, the name always has its shape and there is
/// no fallback: a word that fits no slot of it is [`GenerateError::WordDoesNotFit`], the same
/// for every seed (ADR-32).
pub fn generate_with(options: &GenerateOptions) -> Result<GeneratedName, GenerateError> {
    let generated = try_build(options)?;
    Ok(GeneratedName {
        name: generated.to_name(),
        pattern: PatternId(generated.pattern),
        words: generated.words(),
        content_words: generated.content_words(),
        score: generated.score(),
        theme: generated.theme.map(Theme),
    })
}

/// How many patterns to try, and how many draws per pattern, before the fallback. Without a
/// word, the first draw almost always fits.
const PATTERN_TRIES: usize = 20;

const DRAWS_PER_PATTERN: usize = 10;

/// The pattern of the fallback: `<Adjective> <Nouns>`, with the word to include as the
/// modifier.
const FALLBACK_PATTERN: usize = 2;

/// Draws for a chosen pattern from the seed, before the witness takes over (see
/// [`witness`]).
const CHOSEN_DRAWS: usize = 100;

/// How many fixed seeds the search for a witness name tries. Each is one draw; nearly every
/// pattern and word succeeds with the first.
const WITNESS_SEEDS: u64 = 500;

/// The name for options without a pattern: never fails.
fn build(options: &GenerateOptions) -> Generated {
    try_build(&GenerateOptions {
        pattern: None,
        ..options.clone()
    })
    .expect("a name without a chosen pattern is always made")
}

/// The shapes of `pattern` a name may have (ADR-44): those of `level` if one is asked for, all of
/// them otherwise, and with a word to include those with a slot for it. A fixed pattern has one
/// shape, so for it this is `[0]` or nothing.
fn usable_shapes(pattern: usize, level: Option<Level>, include: Option<&Include>) -> Vec<usize> {
    all()[pattern]
        .shapes
        .iter()
        .enumerate()
        .filter(|(_, shape)| level.is_none_or(|level| shape.level == level))
        .filter(|(_, shape)| include.is_none_or(|i| !i.placements_in(shape.slots).is_empty()))
        .map(|(index, _)| index)
        .collect()
}

/// Whether the draw by weight may pick `pattern`: without a level only the fixed patterns, as
/// before the grammar; with one, any pattern that has a shape of the level.
fn drawable(pattern: usize, level: Option<Level>) -> bool {
    match level {
        None => !all()[pattern].grammar,
        Some(level) => all()[pattern]
            .shapes
            .iter()
            .any(|shape| shape.level == level),
    }
}

/// The name for `options`: the best of several candidates (ADR-38), one kept by the weight of
/// its score. The pick and the candidates draw from the one random stream of the seed, so the
/// name is the same every time.
fn try_build(options: &GenerateOptions) -> Result<Generated, GenerateError> {
    let mut rng = SplitMix64(options.seed);
    let made = candidates(options, &mut rng)?;
    Ok(keep_one(made, &mut rng))
}

/// The candidates for `options`, at least one. Each is made the way a single name was before
/// best of N: a drawn pattern (not one of `avoid`) or the chosen pattern, the word to include in
/// it, and the fallback when a drawn pattern finds nothing, so every rule of the options holds
/// for every candidate. With a level, a name of the level is a witness when nothing is drawn.
fn candidates(
    options: &GenerateOptions,
    rng: &mut SplitMix64,
) -> Result<Vec<Generated>, GenerateError> {
    let lexicon = lexicon();
    let include = include_for(options, lexicon);
    let level = options.level;
    let count = options.candidates.unwrap_or(score::CANDIDATES).max(1);
    let mut made = Vec::with_capacity(count);
    if let Some(PatternId(pattern)) = options.pattern {
        // The witness is the same for every candidate, and it decides the error: find it once.
        let witness = witness(pattern, level, include.as_ref(), lexicon)?;
        let custom = custom_of(include.as_ref());
        for _ in 0..count {
            made.push(
                {
                    let theme = draw_theme(lexicon, rng);
                    draws(
                        pattern,
                        level,
                        include.as_ref(),
                        &custom,
                        lexicon,
                        rng,
                        CHOSEN_DRAWS,
                        theme,
                    )
                }
                .unwrap_or_else(|| witness.clone()),
            );
        }
    } else {
        // Like the chosen pattern's, it decides the error and does not depend on the seed.
        let level_witness = level
            .map(|level| level_witness(level, include.as_ref(), lexicon))
            .transpose()?;
        for _ in 0..count {
            made.push({
                let theme = draw_theme(lexicon, rng);
                stage(include.as_ref(), level, &options.avoid, lexicon, rng, theme).unwrap_or_else(
                    || match &level_witness {
                        Some(witness) => witness.clone(),
                        None => fallback(options, lexicon, rng),
                    },
                )
            });
        }
    }
    Ok(made)
}

/// One of `candidates`, kept by the weight of its score ([`score::selection_weight`]): not
/// always the best, so names do not converge. With one candidate nothing is drawn.
fn keep_one(mut candidates: Vec<Generated>, rng: &mut SplitMix64) -> Generated {
    if candidates.len() == 1 {
        return candidates.remove(0);
    }
    let weights: Vec<u64> = candidates
        .iter()
        .map(|candidate| score::selection_weight(candidate.score()))
        .collect();
    let total: u64 = weights.iter().sum();
    let mut pick = rng.next_u64() % total;
    let kept = weights
        .iter()
        .position(|&weight| {
            let hit = pick < weight;
            pick -= weight.min(pick);
            hit
        })
        .expect("the pick is below the total weight");
    candidates.swap_remove(kept)
}

/// The first name over fixed seeds that has the chosen `pattern` (and a shape of `level`) and
/// holds the word to include: it does not depend on the seed of the request, so it exists for
/// every seed or for none. A level the pattern has no shape of is [`GenerateError::LevelDoesNotFit`],
/// checked first.
fn witness(
    pattern: usize,
    level: Option<Level>,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
) -> Result<Generated, GenerateError> {
    if usable_shapes(pattern, level, None).is_empty() {
        return Err(GenerateError::LevelDoesNotFit);
    }
    if include.is_some() && usable_shapes(pattern, level, include).is_empty() {
        return Err(GenerateError::WordDoesNotFit);
    }
    let custom = custom_of(include);
    (0..WITNESS_SEEDS)
        .find_map(|seed| {
            draws(
                pattern,
                level,
                include,
                &custom,
                lexicon,
                &mut SplitMix64(seed),
                1,
                None,
            )
        })
        .ok_or(GenerateError::WordDoesNotFit)
}

/// The first name of `level` over fixed seeds, from the first pattern that can make one with the
/// word to include; the answer when a drawn pattern finds nothing. `LevelDoesNotFit` when no pattern
/// of the level can hold the word.
fn level_witness(
    level: Level,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
) -> Result<Generated, GenerateError> {
    (0..all().len())
        .filter(|&pattern| drawable(pattern, Some(level)))
        .find_map(|pattern| witness(pattern, Some(level), include, lexicon).ok())
        .ok_or(GenerateError::LevelDoesNotFit)
}

/// One stage of generation: a bounded number of patterns, none of `avoid` (unless that leaves
/// none), and draws for each.
fn stage(
    include: Option<&Include>,
    level: Option<Level>,
    avoid: &[PatternId],
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    let custom = custom_of(include);
    let fits = |p: usize| {
        drawable(p, level) && (include.is_none() || !usable_shapes(p, level, include).is_empty())
    };
    let avoided = |p: usize, avoid: &[PatternId]| avoid.iter().any(|a| a.0 == p);
    let avoid = if (0..all().len()).any(|p| fits(p) && !avoided(p, avoid)) {
        avoid
    } else {
        &[]
    };
    for _ in 0..PATTERN_TRIES {
        let pattern = pick_pattern(rng, |p| fits(p) && !avoided(p, avoid));
        if let Some(generated) = draws(
            pattern,
            level,
            include,
            &custom,
            lexicon,
            rng,
            DRAWS_PER_PATTERN,
            theme,
        ) {
            return Some(generated);
        }
    }
    None
}

/// Up to `count` draws of words for `pattern`, the word to include placed each time. A pattern of
/// several shapes (ADR-44) draws one by chance each time, among those of `level` that have a slot for
/// the word; a pattern of one shape draws nothing for it.
#[allow(clippy::too_many_arguments)]
fn draws(
    pattern: usize,
    level: Option<Level>,
    include: Option<&Include>,
    custom: &Option<String>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    count: usize,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    for _ in 0..count {
        let usable = usable_shapes(pattern, level, include);
        let shape = match usable.len() {
            0 => return None,
            1 => usable[0],
            n => usable[rng.below(n)],
        };
        let forced = include.map(|include| include.place(all()[pattern].shapes[shape].slots, rng));
        if let Some(generated) = attempt(pattern, shape, forced, custom, lexicon, rng, theme) {
            return Some(generated);
        }
    }
    None
}

/// One draw of words for `shape` of `pattern`, with `forced` put in its slot. `None` when the draw
/// doesn't fit: a word repeats or the name is a well-known one.
fn attempt(
    pattern: usize,
    shape: usize,
    forced: Option<(usize, Part)>,
    custom: &Option<String>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    let Shape { slots, limits, .. } = &all()[pattern].shapes[shape];
    // The words chosen so far, and the word to include from the start: an adjective is drawn
    // for the noun it describes, and a noun for the adjectives that describe it, whichever
    // of the two comes first.
    let mut known: Vec<Option<Part>> = vec![None; slots.len()];
    if let Some((at, part)) = forced {
        known[at] = Some(part);
    }
    // The slots a theme can fill: drawn, not the word to include, and with a word of the theme
    // that fits. A pattern with none has no theme (ADR-41, ADR-42): "Slowly Dying" cannot take
    // one, nor can "Nouns and the Nouns" take a machine, and the name is not scored as if it had
    // missed.
    let themable: Vec<usize> = (0..slots.len())
        .filter(|&index| {
            known[index].is_none()
                && theme.is_some_and(|drawn| slots[index].can_hold(drawn.tag(), lexicon))
        })
        .collect();
    let theme = theme.filter(|_| !themable.is_empty());
    // The one slot without the theme, when the name has two or more such slots.
    let off_slot = theme
        .filter(|drawn| drawn.off && themable.len() >= 2)
        .map(|_| themable[rng.below(themable.len())]);
    for index in 0..slots.len() {
        if known[index].is_some() {
            continue;
        }
        // A pronoun before an included present verb agrees with it ("She Sleeps").
        let third = match (forced, slots.get(index + 1)) {
            (Some((at, Part::Verb(_, written))), Some(V(Form::Present, _))) if at == index + 1 => {
                Some(written == Written::Third)
            }
            _ => None,
        };
        let preference = match theme {
            Some(drawn) if slots[index].takes_theme() && off_slot == Some(index) => {
                Preference::Avoid(drawn.tag())
            }
            Some(drawn) if slots[index].takes_theme() => Preference::Prefer(drawn.tag()),
            _ => Preference::Any,
        };
        let how = Drawing {
            limit: limits[index],
            preference,
        };
        known[index] = Some(draw(slots, index, how, &known, third, lexicon, rng)?);
    }
    let mut parts: Vec<Part> = known
        .into_iter()
        .map(|part| part.expect("every slot has a word"))
        .collect();
    if colour_before_person(&parts, custom.as_deref()) {
        return None;
    }
    resolve_articles(&mut parts);
    let mut stems: Vec<&str> = parts.iter().flat_map(Part::stems).collect();
    let count = stems.len();
    stems.sort_unstable();
    stems.dedup();
    if stems.len() != count {
        return None;
    }
    let generated = Generated {
        pattern,
        variant: shape,
        parts,
        custom: custom.clone(),
        included: forced.map(|(at, _)| at),
        theme: theme.map(|drawn| drawn.index),
    };
    (!is_avoided(&generated.text()) && !generated.has_contained_words()).then_some(generated)
}

/// The name when nothing else fits: `<Word> <Nouns>` with the word to include as written, or
/// `<Adjective> <Nouns>` without one. Two words are never a well-known sentence name.
fn fallback(
    options: &GenerateOptions,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Generated {
    let slot = table()[FALLBACK_PATTERN].slots[1];
    // The limits of the pattern hold for the words the fallback draws, not for the word to include.
    let limits = table()[FALLBACK_PATTERN].limits;
    // What the first word describes, when it is a listed adjective: the noun must fit it.
    let (first, custom, included, classes) = match &options.word {
        Some(word) => {
            let lower = word.as_str().to_lowercase();
            let classes = lexicon
                .adjectives
                .iter()
                .find(|a| a.word == lower)
                .map(|a| a.classes);
            (
                Part::Custom,
                Some(word_case(word.as_str())),
                Some(0),
                classes,
            )
        }
        None => {
            let adjective = pick_scored(
                rng,
                lexicon
                    .adjectives
                    .iter()
                    .filter(|a| within(a.syllables, limits[0])),
            );
            (
                Part::Adjective(adjective),
                None,
                None,
                Some(adjective.classes),
            )
        }
    };
    // A noun that the first word is not in, and that is not in the first word.
    let candidate = |noun: &'static Noun| Generated {
        variant: 0,
        pattern: FALLBACK_PATTERN,
        parts: vec![first, Part::Nouns(noun)],
        custom: custom.clone(),
        included,
        theme: None,
    };
    let nouns = lexicon.nouns.iter().filter(|n| {
        slot.takes(n)
            && n.plural.is_some()
            && within(n.plural_syllables, limits[1])
            && classes.is_none_or(|classes| fits_noun(classes, n.kinds))
            && !candidate(n).has_contained_words()
            && !colour_before_person(&candidate(n).parts, custom.as_deref())
            && !is_avoided(&candidate(n).text())
    });
    let noun = pick_scored(rng, nouns);
    candidate(noun)
}
