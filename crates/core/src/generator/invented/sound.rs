//! The sound rules of invented words (SPEC §6.5, ADR-46). The test of a list is whether an
//! English speaker can say the word at sight, not whether the letters occur in a source name
//! (`tn` is in `Utnapishtim`).
//!
//! `y` is a vowel, except as the first letter before a vowel (`Yama`), where it is a consonant.
//! Every other letter but `a e i o u` is a consonant.

use std::ops::RangeInclusive;

/// Shorter words are mostly real words or sound like one syllable of a name; longer ones are
/// too much to read on a poster.
pub(super) const LENGTH: RangeInclusive<usize> = 5..=8;

/// Vowels that may stand next to each other. The others read as a mistake or leave the reader
/// guessing where the syllable ends: `aa`, `ee`, `ii`, `oo`, `uu`, `ao`, `uo`, `iy`.
pub(super) const VOWEL_PAIRS: [&str; 17] = [
    "ae", "ai", "au", "ay", "ea", "ei", "eo", "eu", "ey", "ia", "ie", "io", "oa", "oe", "oi", "ua",
    "ya",
];

/// What a word may start with when it starts with consonants: one letter that reads one way at
/// the start of a word. `x` and `q` are left out (`Xa…` is read three ways, `q` wants a `u`).
pub(super) const FIRST_CONSONANTS: &str = "bcdfghjklmnprstvwyz";

/// Consonant pairs that start an English word or a well-known borrowed one (`Khan`, `Rhea`).
/// Not `mn`, `pt`, `ts`, `tm` or `zm`: a letter would go silent or the reader would stumble.
pub(super) const FIRST_PAIRS: [&str; 27] = [
    "bl", "br", "ch", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "kh", "kl", "kr", "ph", "pl", "pr",
    "rh", "sc", "sh", "sk", "sl", "sm", "sn", "sp", "st", "th", "tr",
];

/// Consonant pairs allowed inside a word: digraphs, doubles, the onsets that also split well
/// between two syllables, and a liquid, nasal or `s` closing one syllable before the next.
/// Left out on purpose: two stops made in different places (`db`, `dg`, `pk`, `tb`), a stop
/// before a nasal (`tn`, `gn`, `dm`, `km`), and `h` next to a consonant outside a digraph.
#[rustfmt::skip] // One group per comment: rustfmt would move the comments to the group before.
pub(super) const INNER_PAIRS: [&str; 70] = [
    // One sound.
    "ch", "kh", "ph", "sh", "th",
    // Doubles that are read as one.
    "ll", "mm", "nn", "rr", "ss",
    // A stop or `f` with `l` or `r`.
    "bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "kl", "kr", "pl", "pr", "tr",
    // `l` closing a syllable.
    "lb", "lc", "ld", "lf", "lg", "lk", "lm", "lp", "ls", "lt", "lv",
    // `r` closing a syllable.
    "rb", "rc", "rd", "rf", "rg", "rk", "rl", "rm", "rn", "rp", "rs", "rt", "rv", "rz",
    // A nasal closing a syllable. `mt` as in `Namtar`.
    "mb", "mp", "mt", "nc", "nd", "ng", "nk", "ns", "nt", "nz",
    // `s` closing a syllable.
    "sc", "sk", "sl", "sm", "sp", "st",
    // Two stops said at one go, as in `actor`, `aptly`, `axis`.
    "ct", "kt", "pt", "ps", "ks",
];

/// What a word may end with. Every ending with a consonant starts with a vowel, so no word ends
/// in two consonants other than the digraphs `sh` and `th`. Endings that would be said in more than one
/// way or that stop short (`b`, `f`, `g`, `j`, `p`, `v`, `w`, `c`, a bare `h` after a
/// consonant) are left out, as is every ending not heard in a name like these.
pub(super) const ENDINGS: [&str; 50] = [
    "a", "e", "i", "o", "u", "ah", "ak", "al", "am", "an", "ar", "as", "ash", "at", "ath", "ax",
    "el", "em", "en", "er", "es", "esh", "eth", "ex", "ik", "il", "im", "in", "ir", "is", "ish",
    "ith", "ix", "ok", "ol", "om", "on", "or", "os", "oth", "ul", "um", "un", "ur", "us", "ush",
    "uth", "yn", "yr", "ys",
];

/// Endings refused although their last letter is listed: in `che` and `she` the reader can't
/// tell whether the `e` is spoken. The maintainer stumbled on all three words of a sample of 40
/// that ended so (`Tialoche`, `Shareshe`, `Jollache`).
pub(super) const REFUSED_ENDINGS: [&str; 2] = ["che", "she"];

/// Whether the letter at `index` of `word` (lowercase ASCII) is a vowel.
fn is_vowel(word: &[u8], index: usize) -> bool {
    match word[index] {
        b'a' | b'e' | b'i' | b'o' | b'u' => true,
        b'y' => index > 0 || !word.get(1).is_some_and(|b| b"aeiou".contains(b)),
        _ => false,
    }
}

/// Whether some run of `length` letters is followed by itself.
fn repeats(word: &[u8], length: usize) -> bool {
    word.windows(2 * length).any(|w| w[..length] == w[length..])
}

/// Whether a word that starts like this can still be a sound word: the rules that no later
/// letter can mend.
pub(super) fn is_sound_start(word: &str) -> bool {
    let bytes = word.as_bytes();
    let vowels: Vec<bool> = (0..bytes.len()).map(|i| is_vowel(bytes, i)).collect();
    if bytes.len() > *LENGTH.end() || !bytes.iter().all(u8::is_ascii_lowercase) {
        return false;
    }
    // No three consonants or three vowels in a row.
    if vowels.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) {
        return false;
    }
    // A word that starts with `y` says it as a consonant: `Ymiat` stops the reader.
    if bytes.first() == Some(&b'y') && vowels.len() > 1 && vowels[0] {
        return false;
    }
    // No two or three letters said twice in a row (`Nanara`, `Apopopho`, `Heshesh`): a stutter.
    if repeats(bytes, 2) || repeats(bytes, 3) {
        return false;
    }
    // The start: a consonant, a listed pair of them, or a vowel.
    let start_fits = match vowels.as_slice() {
        [false, false, ..] => FIRST_PAIRS.contains(&&word[..2]),
        [false, ..] => FIRST_CONSONANTS.as_bytes().contains(&bytes[0]),
        _ => true,
    };
    if !start_fits {
        return false;
    }
    // Every pair of vowels, and every pair of consonants after the start, is listed.
    (1..bytes.len()).all(|i| {
        let pair = &word[i - 1..=i];
        match (vowels[i - 1], vowels[i]) {
            (true, true) => VOWEL_PAIRS.contains(&pair),
            (false, false) => i == 1 || INNER_PAIRS.contains(&pair),
            _ => true,
        }
    })
}

/// Whether `word` keeps every sound rule.
pub(super) fn is_sound(word: &str) -> bool {
    LENGTH.contains(&word.len())
        && is_sound_start(word)
        && ENDINGS.iter().any(|ending| word.ends_with(ending))
        && !REFUSED_ENDINGS.iter().any(|ending| word.ends_with(ending))
}
