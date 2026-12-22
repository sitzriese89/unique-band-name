//! Drawing: the random stream, the weighted picks and the word for one slot.

use super::fit::{
    Tags, adjective_fits, compound_first, compound_second, joins_well, noun_fits, verb_fits,
};
use super::generated::{ARTICLE, Part};
use super::lexicon::{Lexicon, ListedAdjective, Noun, PRONOUNS, Verb, Word};
use super::patterns::all;
use super::slots::Slot::{
    Adjective, AdjectiveComma, Adverb, Among, Article, Choice, Compound, Fixed, Mass, Noun as N,
    Nouns as Ns, One, Possessive, Sensory, Subject, Verb as V,
};
use super::slots::{Form, Slot, Written};
use super::theme;
use super::theme::{Preference, Weights};

/// The theme of one candidate (ADR-41): three draws from the random stream whether or not it has
/// one, so that what comes after does not depend on it. `None` when no word has a theme.
pub(super) fn draw_theme(lexicon: &'static Lexicon, rng: &mut SplitMix64) -> Option<theme::Drawn> {
    let total: usize = lexicon.theme_sizes.iter().sum();
    let chance = rng.below(100);
    let off_chance = rng.below(100);
    if total == 0 {
        return None;
    }
    let pick = rng.below(total);
    theme::drawn(chance, pick, off_chance, &lexicon.theme_sizes)
}

/// Picks a pattern among those `allowed`, by the weight it is drawn with: its weight in the file
/// scaled by the size of its pool (ADR-36). At least one pattern is allowed: every word to
/// include fits a modifier slot at least.
pub(super) fn pick_pattern(rng: &mut SplitMix64, allowed: impl Fn(usize) -> bool) -> usize {
    let weight = |index: usize| {
        if allowed(index) {
            all()[index].drawn
        } else {
            0
        }
    };
    let total: usize = (0..all().len()).map(weight).sum();
    let mut pick = rng.below(total);
    for index in 0..all().len() {
        if pick < weight(index) {
            return index;
        }
        pick -= weight(index);
    }
    unreachable!("the pick is below the total weight")
}

/// What a slot asks of the words it draws, besides what it takes: at most so many syllables
/// (ADR-37) and a preference for the theme of the name (ADR-41).
#[derive(Debug, Clone, Copy)]
pub(super) struct Drawing {
    pub(super) limit: Option<usize>,
    pub(super) preference: Preference,
}

/// Draws a part for the slot at `index` of `slots`. `known` holds the parts chosen so far
/// (and the word to include), the part before the slot among them, which a present-tense
/// verb agrees with; `third` asks a subject pronoun for the third person singular or not.
/// An adjective is drawn from those that fit the noun it describes if that is known, a noun
/// from those that fit its adjectives, so no draw is thrown away for a pair that does not
/// fit (ADR-30). `None` when no word fits.
pub(super) fn draw(
    slots: &[Slot],
    index: usize,
    how: Drawing,
    known: &[Option<Part>],
    third: Option<bool>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Option<Part> {
    let Drawing { limit, preference } = how;
    let slot = slots[index];
    let previous = index.checked_sub(1).and_then(|i| known[i].as_ref());
    let nouns = lexicon.nouns.iter();
    Some(match slot {
        Fixed(word) => Part::Fixed(word),
        Choice(words) => Part::Fixed(pick(rng, words.iter())),
        Article => Part::Fixed(ARTICLE),
        Subject => Part::Subject(pick(
            rng,
            PRONOUNS
                .iter()
                .filter(|p| third.is_none_or(|third| p.third == third)),
        )),
        Adjective | AdjectiveComma | Sensory => Part::Adjective(try_pick_themed(
            rng,
            lexicon
                .adjectives
                .iter()
                .filter(|a| within(a.syllables, limit) && adjective_fits(slots, index, known, a)),
            preference,
        )?),
        Adverb => Part::Adverb(try_pick_scored(
            rng,
            lexicon
                .adverbs
                .iter()
                .filter(|a| within(a.syllables, limit)),
        )?),
        V(form, _) => {
            let verbs = lexicon.verbs.iter();
            let verb = try_pick_scored(
                rng,
                verbs.filter(|v| {
                    slot.draws_verb(v)
                        && within(v.syllables, limit)
                        && verb_fits(slots, index, known, v)
                }),
            )?;
            let written = match form {
                Form::Base => Written::Base,
                Form::Past => Written::Past,
                Form::Ing => Written::Ing,
                Form::Present => match previous {
                    Some(Part::Subject(pronoun)) if pronoun.third => Written::Third,
                    Some(Part::Subject(_)) => Written::Base,
                    _ => unreachable!("a present-tense verb follows a subject"),
                },
            };
            Part::Verb(verb, written)
        }
        N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) => Part::Noun(try_pick_themed(
            rng,
            nouns.filter(|n| {
                within(n.syllables, limit) && slot.takes(n) && noun_fits(slots, index, known, n)
            }),
            preference,
        )?),
        Ns(_) => Part::Nouns(try_pick_themed(
            rng,
            nouns.filter(|n| {
                n.plural.is_some()
                    && within(n.plural_syllables, limit)
                    && slot.takes(n)
                    && noun_fits(slots, index, known, n)
            }),
            preference,
        )?),
        Compound => {
            let firsts = nouns.clone().filter(|n| compound_first(n));
            let seconds = nouns.filter(|n| compound_second(n));
            // Most pairs join well; a few tries find one, or the draw fails.
            let mut found = None;
            for _ in 0..COMPOUND_TRIES {
                let first = try_pick_themed(rng, firsts.clone(), preference)?;
                let second = try_pick_themed(rng, seconds.clone(), preference)?;
                if joins_well(first.singular, second.singular) {
                    found = Some(Part::Compound(first, second));
                    break;
                }
            }
            found?
        }
    })
}

/// How many pairs a compound slot tries before the draw fails.
const COMPOUND_TRIES: usize = 50;

/// A listed word and its score (ADR-37).
pub(super) trait Scored {
    fn score(&self) -> u8;

    /// The themes of the word (ADR-41); none for a word of a list without themes.
    fn themes(&self) -> Tags {
        Tags::default()
    }
}

macro_rules! scored {
    ($($word:ty $(=> $themes:ident)?),*) => {
        $(impl Scored for $word {
            fn score(&self) -> u8 {
                self.score
            }
            $(
                fn themes(&self) -> Tags {
                    self.$themes
                }
            )?
        })*
    };
}

scored!(ListedAdjective => themes, Word, Verb);

impl Scored for Noun {
    /// Nothing for a noun that is held back (ADR-46): no pick ever takes it, themed or not.
    fn score(&self) -> u8 {
        if self.drawn { self.score } else { 0 }
    }

    fn themes(&self) -> Tags {
        self.themes
    }
}

/// The weight a word is drawn with, from its score (ADR-37): the square, so that a word of 100 is
/// drawn four times as often as one of 50 and a hundred times as often as one of 10, and a word
/// of 1 still has a weight of 1 and can come up.
pub(super) fn draw_weight(score: u8) -> usize {
    usize::from(score).pow(2)
}

/// One of `items`, picked by the weight of its score; `None` if there are none.
fn try_pick_scored<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
) -> Option<&'a T> {
    try_pick_themed(rng, items, Preference::Any)
}

/// Like [`try_pick_scored`], with the weights changed by the theme of the name (ADR-41, ADR-42). A
/// slot that avoids the theme and has nothing but words of it picks among them as if it had no
/// preference: a theme is never a reason for a draw to fail.
fn try_pick_themed<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
    preference: Preference,
) -> Option<&'a T> {
    let weights = |preference| {
        Weights::new(
            items.clone().map(|item| (item.score(), item.themes())),
            preference,
        )
    };
    let total = |weights: Weights| -> usize {
        items
            .clone()
            .map(|item| weights.of(item.score(), item.themes()))
            .sum()
    };
    let (total, weights) = match total(weights(preference)) {
        0 => (total(Weights::ANY), Weights::ANY),
        total => (total, weights(preference)),
    };
    if total == 0 {
        return None;
    }
    Some(pick_at(items, rng.below(total), weights))
}

/// The item at position `pick` of the weights laid end to end: an item of weight `w` owns `w`
/// consecutive values of `pick`. `pick` is below the total weight.
fn pick_at<'a, T: Scored + 'a>(
    items: impl Iterator<Item = &'a T>,
    mut pick: usize,
    weights: Weights,
) -> &'a T {
    for item in items {
        let weight = weights.of(item.score(), item.themes());
        if pick < weight {
            return item;
        }
        pick -= weight;
    }
    unreachable!("the pick is below the total weight")
}

/// Like [`try_pick_scored`], for lists known not to be empty.
pub(super) fn pick_scored<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
) -> &'a T {
    try_pick_scored(rng, items).expect("the list is not empty")
}

/// Whether a word of `count` syllables is within the difficulty limit of a slot (ADR-37).
pub(super) fn within(count: u8, limit: Option<usize>) -> bool {
    limit.is_none_or(|most| usize::from(count) <= most)
}

/// One of `items`, picked evenly; `None` if there are none.
fn try_pick<T>(rng: &mut SplitMix64, items: impl Iterator<Item = T> + Clone) -> Option<T> {
    let count = items.clone().count();
    if count == 0 {
        return None;
    }
    items.into_iter().nth(rng.below(count))
}

/// One of `items`, picked evenly, for lists known not to be empty: fixed words, pronouns,
/// placements, and the fallback's words.
pub(super) fn pick<T>(rng: &mut SplitMix64, items: impl Iterator<Item = T> + Clone) -> T {
    try_pick(rng, items).expect("the list is not empty")
}

/// SplitMix64 (Steele, Lea and Flood, 2014): a tiny, fast PRNG with good statistical quality
/// for this use. Not for anything secret.
pub(super) struct SplitMix64(pub(super) u64);

impl SplitMix64 {
    pub(super) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (`n > 0`), by multiplying instead of `%`: the bias is at most
    /// `n / 2^64`, nothing for lists of a few hundred words.
    pub(super) fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    #[test]
    fn patterns_are_picked_by_the_weights_they_are_drawn_with() {
        let seeds = 100_000;
        let mut counts = vec![0usize; table().len()];
        for seed in 0..seeds {
            counts[pick_pattern(&mut SplitMix64(seed), |p| drawable(p, None))] += 1;
        }
        let total: usize = table().iter().map(|p| p.drawn).sum();
        for (index, &count) in counts.iter().enumerate() {
            let expected = seeds as usize * table()[index].drawn / total;
            assert!(
                count.abs_diff(expected) < expected / 10 + 20,
                "pattern {index} picked {count} times, expected about {expected}"
            );
        }
    }

    #[test]
    fn a_small_pool_is_drawn_less_than_its_weight_says() {
        let total_drawn: usize = table().iter().map(|p| p.drawn).sum();
        let share = |p: &patterns::Pattern| p.drawn as f64 / total_drawn as f64;
        let by_id = |id: &str| table().iter().find(|p| p.id == id).expect(id);
        // A pattern of a large pool keeps its weight: its drawn weight is the weight in 1000ths.
        let large = by_id("adjective-noun");
        assert_eq!(large.drawn, large.weight * 1000);
        // "As I Lay …" and "Children of the …" can make under a thousand names.
        for id in ["as-i-lay-verbing", "children-of-the-noun", "no-nouns"] {
            let small = by_id(id);
            assert!(small.pool < 1_100.0, "{id}: pool {}", small.pool);
            assert!(
                small.drawn < small.weight * 1000 / 2,
                "{id}: drawn {}",
                small.drawn
            );
            assert!(share(small) < small.weight as f64 / 100.0 / 2.0, "{id}");
        }
        // A smaller pool is never drawn more than a bigger one of the same weight.
        for a in table() {
            for b in table() {
                if a.weight == b.weight && a.pool <= b.pool {
                    assert!(a.drawn <= b.drawn, "{} vs {}", a.id, b.id);
                }
            }
        }
    }

    // Word scores, weighted picks and slot limits (M8.2, ADR-37).

    /// A word that is only a score, to test the weighted pick on its own.
    #[derive(Debug)]
    struct Scoreful(u8);

    impl Scored for Scoreful {
        fn score(&self) -> u8 {
            self.0
        }
    }

    #[test]
    fn a_higher_score_has_a_higher_weight_and_none_has_none() {
        let weights: Vec<usize> = (1..=100).map(draw_weight).collect();
        assert!(weights.iter().all(|&w| w >= 1));
        assert!(weights.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn every_word_can_be_drawn() {
        // An item owns the values of `pick` from the weights before it up to its own: the first
        // of them picks it. So no word is out of reach, whatever its score.
        fn reachable<T: Scored>(items: &[T]) {
            let mut start = 0;
            for (index, item) in items.iter().enumerate() {
                // A noun that is held back (ADR-46) has no weight and is never picked.
                if item.score() == 0 {
                    continue;
                }
                let found = pick_at(items.iter(), start, Weights::ANY);
                assert!(std::ptr::eq(found, item), "item {index}");
                let found = pick_at(
                    items.iter(),
                    start + draw_weight(item.score()) - 1,
                    Weights::ANY,
                );
                assert!(std::ptr::eq(found, item), "item {index}, last value");
                start += draw_weight(item.score());
            }
        }
        let lexicon = lexicon();
        assert!(
            lexicon.nouns.iter().all(|n| (n.score() == 0) != n.drawn),
            "only held-back nouns have no weight"
        );
        reachable(&lexicon.adjectives);
        reachable(&lexicon.adverbs);
        reachable(&lexicon.nouns);
        reachable(&lexicon.verbs);
        // And through the random pick: the lowest score is drawn too.
        let items = [Scoreful(1), Scoreful(100)];
        let mut rng = SplitMix64(7);
        let seen: HashSet<u8> = (0..400_000)
            .map(|_| pick_scored(&mut rng, items.iter()).0)
            .collect();
        assert_eq!(seen, HashSet::from([1, 100]));
    }

    #[test]
    fn picks_follow_the_weights() {
        // The weight is the square of the score: 100, 2,500 and 10,000 out of 12,600. A linear
        // weight would give 6%, 31% and 62%; an even pick a third each.
        let scores = [10, 50, 100];
        let expected = [100.0 / 12_600.0, 2_500.0 / 12_600.0, 10_000.0 / 12_600.0];
        let items = scores.map(Scoreful);
        let mut counts = [0usize; 3];
        let mut rng = SplitMix64(2024);
        let draws = 200_000;
        for _ in 0..draws {
            let picked = pick_scored(&mut rng, items.iter());
            counts[scores.iter().position(|&s| s == picked.0).unwrap()] += 1;
        }
        for (index, &score) in scores.iter().enumerate() {
            let seen = counts[index] as f64 / draws as f64;
            assert!(
                (seen - expected[index]).abs() < 0.005,
                "score {score}: {seen:.4} against {:.4}",
                expected[index]
            );
        }
        // Nothing to pick from.
        let none: [Scoreful; 0] = [];
        assert!(try_pick_scored(&mut rng, none.iter()).is_none());
    }

    #[test]
    fn names_are_made_of_words_of_a_higher_score_than_the_list() {
        // The drawn nouns of 2,000 names score higher on average than the nouns of the list:
        // good names are the common case. (The list average is about 55.)
        let lexicon = lexicon();
        let list_mean = lexicon
            .nouns
            .iter()
            .map(|n| usize::from(n.score))
            .sum::<usize>() as f64
            / lexicon.nouns.len() as f64;
        let (mut sum, mut count) = (0, 0);
        for seed in 0..2_000 {
            for part in &generate(seed).parts {
                if let Part::Noun(noun) | Part::Nouns(noun) = part {
                    sum += usize::from(noun.score);
                    count += 1;
                }
            }
        }
        let drawn_mean = sum as f64 / count as f64;
        assert!(
            drawn_mean > list_mean + 8.0,
            "{drawn_mean} against {list_mean}"
        );
    }

    proptest! {
        #[test]
        fn a_pick_lands_in_the_interval_of_its_item(
            scores in proptest::collection::vec(1u8..=100, 1..40),
            at in 0.0f64..1.0,
        ) {
            let items: Vec<Scoreful> = scores.iter().copied().map(Scoreful).collect();
            let total: usize = scores.iter().map(|&s| draw_weight(s)).sum();
            let pick = ((at * total as f64) as usize).min(total - 1);
            let found = pick_at(items.iter(), pick, Weights::ANY);
            let index = items.iter().position(|i| std::ptr::eq(i, found)).unwrap();
            let before: usize = scores[..index].iter().map(|&s| draw_weight(s)).sum();
            prop_assert!(before <= pick && pick < before + draw_weight(scores[index]));
        }
    }

    /// The word of a part as a slot limit counts it: the form written for nouns and the
    /// dictionary form of a verb. `None` for a part with no limit to hold (fixed words,
    /// pronouns, compounds).
    fn counted(part: &Part) -> Option<&'static str> {
        match *part {
            Part::Adjective(adjective) => Some(adjective.word),
            Part::Adverb(adverb) => Some(adverb.word),
            Part::Noun(noun) => Some(noun.singular),
            Part::Nouns(noun) => noun.plural,
            Part::Verb(verb, _) => Some(verb.base),
            _ => None,
        }
    }

    #[test]
    fn slot_limits_hold_in_ten_thousand_seeds() {
        let mut limited = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            let pattern = &table()[generated.pattern];
            for ((part, limit), slot) in generated
                .parts
                .iter()
                .zip(pattern.limits)
                .zip(pattern.slots)
            {
                let Some(limit) = limit else { continue };
                let word = counted(part).unwrap_or_else(|| panic!("{slot:?} has a limit"));
                assert!(
                    syllables(word) <= *limit,
                    "seed {seed}: {word:?} in {} has {} syllables, over {limit}",
                    pattern.id,
                    syllables(word)
                );
                limited += 1;
            }
        }
        assert!(
            limited > 10_000,
            "{limited} limited words: the limits are in use"
        );
    }

    #[test]
    fn the_limits_of_the_file_are_where_the_samples_wanted_them() {
        let limits_of = |id: &str| {
            table()
                .iter()
                .find(|p| p.id == id)
                .map(|p| (p.slots, p.limits))
                .expect("a pattern")
        };
        // An adjective in front of a noun has at most three syllables, and so has the noun.
        let (slots, limits) = limits_of("adjective-noun");
        assert!(matches!(slots, [Adjective, N(_)]));
        assert_eq!(limits, [Some(3), Some(3)]);
        // Long abstract nouns stay possible after "of": the mass noun there has no limit.
        let (slots, limits) = limits_of("nouns-of-mass");
        assert!(matches!(slots, [Ns(_), Fixed("of"), Mass(_)]));
        assert_eq!(limits, [Some(3), None, None]);
        assert!(
            lexicon().nouns.iter().any(|n| n.plural.is_none()
                && n.kinds.intersects(ABSTRACT)
                && syllables(n.singular) > 3),
            "there are such nouns"
        );
        // A compound and fixed words have none.
        assert_eq!(limits_of("compound").1, [None]);
        // Each pattern has as many limits as slots.
        for pattern in table() {
            assert_eq!(pattern.limits.len(), pattern.slots.len(), "{}", pattern.id);
        }
    }
}
