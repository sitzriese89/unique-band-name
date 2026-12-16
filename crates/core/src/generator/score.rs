//! The score of a candidate name, and the rule that keeps one of several (SPEC §6.5, ADR-38).
//!
//! Pure: it reads a list of the words of a name and gives a number, with no lists, patterns or
//! random numbers. The generator builds [`CANDIDATES`] names for a seed, scores each with
//! [`score`], and keeps one by [`selection_weight`]. The constants are the whole tuning of the
//! step: each says what it rewards or punishes and why.

/// How many candidates are built for a seed, when the options do not say (ADR-38). Six: the
/// average score of the names rises steeply up to about four candidates and slowly after that,
/// while the work grows in a line. Stats of the PR that added it show the numbers.
pub(super) const CANDIDATES: usize = 6;

/// The score a name gets when none of its words has one: a name of hand-picked words only (`The
/// Wanderers`, `The Hollows`, M8.5), or an unlisted word to include alone. The mean score of a
/// name is about 75 (M6.8), so a closed list of chosen words is neither favoured nor held back at
/// the pick among six: with the 50 of ADR-38 such a name was kept about a fifth as often as a name
/// of listed words.
const NO_WORDS: i32 = 75;

/// The syllables of the whole name, frame words included, that sound right for a band: fewer is
/// a stub ("Ash Owl" is 3, "Ash" alone would be 1), more is a mouthful. A name inside the range
/// loses nothing.
const GOOD_SYLLABLES: std::ops::RangeInclusive<i32> = 3..=7;

/// Points lost for each syllable outside [`GOOD_SYLLABLES`]. Ten is half a step of a word score
/// (the formula of ADR-37 moves in steps of 5 to 15), so a name a syllable or two off its range
/// loses to a name inside it with similar words, and a name three syllables off loses to almost
/// any.
const SYLLABLE_PENALTY: i32 = 10;

/// Points for two content words that start with the same letter ("Wolves of the Wild"). The
/// strongest of the sound bonuses, and about the difference between a word of 85 and one of 100.
const ALLITERATION: i32 = 15;

/// Points for two content words whose first group of vowel letters is the same ("Cold Stone",
/// "Hollow Rooms" ("oo")): a rough assonance, read from the spelling and not from the sound, so
/// worth a third of an alliteration.
const ASSONANCE: i32 = 5;

/// Syllables a word needs to count as long in [`LONG_PAIR`] ("Chandeliers", "Eventide").
const LONG_WORD: u8 = 3;

/// Points lost for each pair of long content words next to each other ("Inveterate Chandeliers"):
/// they read as a mouthful even when the total is in range. Words with a frame word between
/// them ("Chandeliers of Eventide") are not next to each other.
const LONG_PAIR: i32 = 20;

/// Points lost by a name that drew a theme and has no word of it ("Meteorite Flashlights" with
/// the theme night): the theme did not take, so the name is a plain one among themed ones, and a
/// candidate that did take is preferred (ADR-41). 100 is more than a name can lose (the score
/// never goes below 1), so a candidate that missed has the weight of the lowest score at the pick
/// among six, and is kept only when all six missed. ADR-41 had 20, the size of a long pair, which
/// left one in nine themed names with no word of the theme (ADR-42).
const THEME_MISS: i32 = 100;

/// The lowest score: a name always has a selection weight above 0, so every candidate can be
/// kept.
const MIN_SCORE: i32 = 1;

/// One word of a name as it is written, for scoring.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unit<'a> {
    /// As written, in any case: only its letters are read.
    pub(super) text: &'a str,
    pub(super) syllables: u8,
    /// Whether it is a content word (a word of the lists or the word to include), as opposed to
    /// a frame word (`The`, `of`, a pronoun).
    pub(super) content: bool,
    /// The score of the list entry (ADR-37). `None` for a frame word and for a word to include
    /// that is not in the lists: it has none, and it is in every candidate of a seed.
    pub(super) score: Option<u8>,
}

/// The score of a name from its words in order: the mean score of its listed words, plus the
/// bonuses and minus the penalties above, never below 1.
///
/// The mean is truncated, and counts each unit with a score once (a compound arrives as one
/// unit with the mean of its two nouns).
pub(super) fn score(units: &[Unit]) -> u32 {
    let (sum, count) = units
        .iter()
        .filter_map(|unit| unit.score)
        .fold((0, 0), |(sum, count), score| {
            (sum + i32::from(score), count + 1)
        });
    let mut total = if count == 0 { NO_WORDS } else { sum / count };

    let syllables: i32 = units.iter().map(|unit| i32::from(unit.syllables)).sum();
    total -= SYLLABLE_PENALTY
        * (GOOD_SYLLABLES.start() - syllables)
            .max(syllables - GOOD_SYLLABLES.end())
            .max(0);

    let content: Vec<&Unit> = units.iter().filter(|unit| unit.content).collect();
    if shares(&content, first_letter) {
        total += ALLITERATION;
    }
    if shares(&content, first_vowels) {
        total += ASSONANCE;
    }

    let long_pairs = units
        .windows(2)
        .filter(|pair| {
            pair.iter()
                .all(|unit| unit.content && unit.syllables >= LONG_WORD)
        })
        .count();
    total -= LONG_PAIR * i32::try_from(long_pairs).expect("a name has few words");

    u32::try_from(total.max(MIN_SCORE)).expect("at least 1")
}

/// The score of a name that drew a theme and has no word on it: [`THEME_MISS`] less than `score`,
/// never below 1.
pub(super) fn theme_missed(score: u32) -> u32 {
    let penalty = u32::try_from(THEME_MISS).expect("a positive penalty");
    score
        .saturating_sub(penalty)
        .max(u32::try_from(MIN_SCORE).expect("a positive minimum"))
}

/// How likely a candidate of this score is to be the one kept, against the others: its fourth
/// power, so a candidate of 100 is sixteen times as likely as one of 50 and a poor one still has a chance, so names do not all converge on the
/// top. The square the words use (ADR-37) left the average score of six candidates only 3 points
/// above that of one; the fourth power gives 6 and the sixth 8, with more repeated names (ADR-38).
pub(super) fn selection_weight(score: u32) -> u64 {
    u64::from(score).pow(4)
}

/// Whether two of the units have the same non-empty `key`.
fn shares(units: &[&Unit], key: fn(&str) -> Option<[u8; 2]>) -> bool {
    let keys: Vec<[u8; 2]> = units.iter().filter_map(|unit| key(unit.text)).collect();
    keys.iter()
        .enumerate()
        .any(|(i, key)| keys[..i].contains(key))
}

/// The first letter, lowercased.
fn first_letter(text: &str) -> Option<[u8; 2]> {
    text.bytes().next().map(|b| [b.to_ascii_lowercase(), 0])
}

/// The first group of vowel letters (`a e i o u`; `y` is not one), lowercased and cut to two
/// letters: `oo` in `room`, `o` in `cold`. A word with none has no key.
fn first_vowels(text: &str) -> Option<[u8; 2]> {
    let is_vowel = |b: &u8| b"aeiou".contains(&b.to_ascii_lowercase());
    let mut vowels = text
        .bytes()
        .skip_while(|b| !is_vowel(b))
        .take_while(is_vowel);
    let first = vowels.next()?.to_ascii_lowercase();
    Some([first, vowels.next().map_or(0, |b| b.to_ascii_lowercase())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, syllables: u8, score: u8) -> Unit<'_> {
        Unit {
            text,
            syllables,
            content: true,
            score: Some(score),
        }
    }

    fn frame(text: &str, syllables: u8) -> Unit<'_> {
        Unit {
            text,
            syllables,
            content: false,
            score: None,
        }
    }

    #[test]
    fn the_score_is_the_mean_of_the_word_scores() {
        // 3 syllables, no shared letters or vowels: nothing is added or taken off.
        assert_eq!(score(&[word("wolf", 1, 100), word("cabin", 2, 60)]), 80);
        assert_eq!(score(&[word("wolf", 1, 100), word("cabin", 2, 61)]), 80);
    }

    #[test]
    fn frame_words_have_no_score_of_their_own() {
        let name = [frame("The", 1), word("wolf", 1, 100), word("cabin", 2, 60)];
        assert_eq!(score(&name), 80);
    }

    #[test]
    fn a_word_to_include_that_is_not_listed_counts_for_syllables_only() {
        let custom = Unit {
            text: "Zephyrine",
            syllables: 3,
            content: true,
            score: None,
        };
        assert_eq!(score(&[custom, word("wolf", 1, 90)]), 90);
        // Alone: the neutral 75.
        assert_eq!(score(&[custom]), 75);
    }

    #[test]
    fn alliteration_adds_points() {
        // "Wolf Wind": 2 syllables, so 10 off; the words share W (15) and no vowel ("o", "i").
        assert_eq!(
            score(&[word("wolf", 1, 80), word("wind", 1, 80)]),
            80 - 10 + 15
        );
        // The same with 3 syllables ("Wolf Wonder"): 'o' in both, so an assonance too.
        assert_eq!(
            score(&[word("wolf", 1, 80), word("wonder", 2, 80)]),
            80 + 15 + 5
        );
        // Case does not matter, and a frame word's letter does not count.
        assert_eq!(score(&[word("Velvet", 2, 80), word("harbor", 2, 80)]), 80);
        assert_eq!(
            score(&[frame("The", 1), word("Tiger", 2, 80), word("lamp", 1, 80)]),
            80
        );
    }

    #[test]
    fn assonance_adds_points_without_alliteration() {
        // "Cold Stone": 2 syllables (10 off), first vowels "o" and "o".
        assert_eq!(
            score(&[word("cold", 1, 70), word("stone", 1, 70)]),
            70 - 10 + 5
        );
        // "oo" is not "o": no assonance. 3 syllables.
        assert_eq!(score(&[word("room", 1, 70), word("cobweb", 2, 70)]), 70);
    }

    #[test]
    fn the_syllables_of_the_whole_name_have_a_good_range() {
        let name = |syllables: u8| score(&[word("wolf", syllables, 80), word("elm", 0, 80)]);
        assert_eq!(name(2), 80 - 10); // 2: one under
        assert_eq!(name(3), 80);
        assert_eq!(name(7), 80);
        assert_eq!(name(8), 80 - 10); // one over
        assert_eq!(name(10), 80 - 30);
        // The frame words count: "The Wolf" has 2 syllables.
        assert_eq!(score(&[frame("The", 1), word("wolf", 1, 80)]), 80 - 10);
    }

    #[test]
    fn two_long_words_in_a_row_are_punished() {
        // 3 + 3 = 6 syllables in range; 80 mean; one long pair.
        let pair = [word("chandelier", 3, 80), word("eventide", 3, 80)];
        assert_eq!(score(&pair), 80 - 20);
        // A short word between them breaks it.
        let split = [
            word("chandelier", 3, 80),
            word("moth", 1, 80),
            word("eventide", 3, 80),
        ];
        assert_eq!(score(&split), 80);
        // So does a frame word, even a long one.
        let framed = [
            word("chandelier", 3, 80),
            frame("of", 1),
            word("eventide", 3, 80),
        ];
        assert_eq!(score(&framed), 80);
        // Two syllables are not long.
        assert_eq!(score(&[word("pillow", 2, 80), word("lantern", 2, 80)]), 80);
    }

    #[test]
    fn the_score_is_at_least_one() {
        let long = [word("a", 5, 1), word("b", 5, 1), word("c", 5, 1)];
        assert_eq!(score(&long), 1);
    }

    #[test]
    fn a_theme_that_did_not_take_costs_the_whole_score_and_never_more() {
        assert_eq!(theme_missed(100), 1);
        assert_eq!(theme_missed(75), 1);
        assert_eq!(theme_missed(1), 1);
        // A candidate that missed is kept about as often as the poorest name there is: one in
        // 100 million of a candidate of 100.
        let ratio = selection_weight(theme_missed(75)) as f64 / selection_weight(75) as f64;
        assert!(ratio < 1e-6, "{ratio}");
    }

    #[test]
    fn the_weight_is_the_fourth_power_of_the_score() {
        assert_eq!(selection_weight(1), 1);
        assert_eq!(selection_weight(50), 6_250_000);
        assert_eq!(selection_weight(100), 100_000_000);
    }

    #[test]
    fn keys_read_letters_only() {
        assert_eq!(first_letter("Wolf"), Some([b'w', 0]));
        assert_eq!(first_letter(""), None);
        assert_eq!(first_vowels("Room"), Some(*b"oo"));
        assert_eq!(first_vowels("cold"), Some([b'o', 0]));
        assert_eq!(first_vowels("Ash"), Some([b'a', 0]));
        assert_eq!(first_vowels("rhythm"), None);
    }
}
