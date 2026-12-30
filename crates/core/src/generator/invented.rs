//! Invented words with the sound of old myths (SPEC §6.5, ADR-46): `Moirai` and `Namtar` are
//! taken, a word made the same way is new.
//!
//! A letter model learns which letter follows the last two from the names of
//! `invented/names.txt`. A word is walked letter by letter from a seed, taking only letters
//! that keep the sound rules ([`sound`]); a finished word is then checked for being new, for
//! being safe and for being no real word or name ([`safety`]). The function is pure: a seed
//! always gives the same word.

mod safety;
mod sound;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

use super::lexicon::lexicon;
use super::random::SplitMix64;

/// The names the model learns from.
const NAMES_TXT: &str = include_str!("../../invented/names.txt");

/// Stands for "before the first letter" and "the word ends here" in the model.
const EDGE: u8 = b'$';

/// How many words are walked for one seed before a spare one is taken. About one walk in
/// three gives a word, so the bound is never near; it is there so that the function returns
/// whatever the lists hold.
const MAX_ATTEMPTS: u32 = 1_000;

/// A word with a whole source name of at least this many letters in it reads as that name with
/// letters added (`Khonsusa`, `Yamasura`). Not less: names like `hel`, `mot`, `yam` and `nabu`
/// occur by chance in many words where nobody hears them.
const HELD_NAME_LETTERS: usize = 5;

/// The words used when every walk of a seed fails: kept by hand, and a test holds them to
/// every rule a walked word keeps.
const SPARES: [&str; 4] = ["velkaran", "othelan", "karumel", "zephalun"];

/// An invented word and what it took to make it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventedWord {
    /// The word, with its first letter in upper case.
    pub word: String,
    /// How many words were walked for it, the one returned included.
    pub attempts: u32,
}

/// The source names and, for the two letters before, every letter that followed them (once per
/// time it did, so a common one is drawn more often).
struct Model {
    names: Vec<&'static str>,
    next: HashMap<[u8; 2], Vec<u8>>,
}

fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        let names: Vec<&str> = safety::entries(NAMES_TXT).collect();
        let mut next: HashMap<[u8; 2], Vec<u8>> = HashMap::new();
        for name in &names {
            let mut last = [EDGE, EDGE];
            for letter in name.bytes().chain([EDGE]) {
                next.entry(last).or_default().push(letter);
                last = [last[1], letter];
            }
        }
        Model { names, next }
    })
}

/// Every form of every word of the word lists.
fn listed() -> &'static HashSet<&'static str> {
    static LISTED: OnceLock<HashSet<&str>> = OnceLock::new();
    LISTED.get_or_init(|| {
        let lexicon = lexicon();
        let adjectives = lexicon.adjectives.iter().copied();
        let adverbs = lexicon.adverbs.iter().copied();
        let nouns = lexicon
            .nouns
            .iter()
            .flat_map(|n| [Some(n.singular), n.plural])
            .flatten();
        let verbs = lexicon
            .verbs
            .iter()
            .flat_map(|v| [v.base, v.third, v.past, v.ing]);
        adjectives
            .chain(adverbs)
            .chain(nouns)
            .chain(verbs)
            .collect()
    })
}

/// Whether `a` and `b` are the same or one letter apart: one added, left out or replaced, or
/// two neighbours swapped. Not `typo_distance`, which counts an unrelated replacement as two.
fn within_one_letter(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    match long.len() - short.len() {
        0 if same == short.len() => true,
        0 => {
            let swapped = same + 1 < short.len()
                && short[same] == long[same + 1]
                && short[same + 1] == long[same];
            short[same + 1..] == long[same + 1..]
                || (swapped && short[same + 2..] == long[same + 2..])
        }
        1 => short[same..] == long[same + 1..],
        _ => false,
    }
}

/// Whether `word` (lowercase) is a source name, close to one, a piece of one (`Ersephon` is
/// read as `Persephone`) or one with letters added.
fn is_near_a_name(word: &str) -> bool {
    model().names.iter().any(|name| {
        within_one_letter(word, name)
            || name.contains(word)
            || (name.len() >= HELD_NAME_LETTERS && word.contains(name))
    })
}

/// Whether `word` (lowercase) is neither a listed word nor near a source name.
fn is_new(word: &str) -> bool {
    !listed().contains(word) && !is_near_a_name(word)
}

/// The letters the model knows after `last` that keep the sound rules after `word`, each as
/// often as it followed them; [`EDGE`] where the word may end there.
fn fitting(word: &str, last: [u8; 2]) -> Vec<u8> {
    let mut longer = String::new();
    let followers = model().next.get(&last).into_iter().flatten().copied();
    followers
        .filter(|&letter| {
            if letter == EDGE {
                return sound::is_sound(word);
            }
            longer.clear();
            longer.push_str(word);
            longer.push(char::from(letter));
            sound::is_sound_start(&longer)
        })
        .collect()
}

/// Walks one word through the model, taking only letters that keep the sound rules. `None` when
/// no letter the model knows would.
fn walk(rng: &mut SplitMix64) -> Option<String> {
    let mut word = String::new();
    let mut last = [EDGE, EDGE];
    loop {
        let fitting = fitting(&word, last);
        if fitting.is_empty() {
            return None;
        }
        let letter = *rng.pick(&fitting);
        if letter == EDGE {
            return Some(word);
        }
        word.push(char::from(letter));
        last = [last[1], letter];
    }
}

/// Every word a walk can give that is not near a source name, in alphabetical order: what
/// `crates/wordlist` looks up in SCOWL to make `words/real.txt` (ADR-62).
pub fn possible_invented_words() -> Vec<String> {
    let mut words = BTreeSet::new();
    let mut open = vec![(String::new(), [EDGE, EDGE])];
    while let Some((word, last)) = open.pop() {
        let mut letters = fitting(&word, last);
        letters.sort_unstable();
        letters.dedup();
        for letter in letters {
            if letter != EDGE {
                let longer = format!("{word}{}", char::from(letter));
                open.push((longer, [last[1], letter]));
            } else if !is_near_a_name(&word) {
                words.insert(word.clone());
            }
        }
    }
    words.into_iter().collect()
}

/// The line by which `words/real.txt` says which possible words it was made for: their number
/// and an FNV-1a hash of them. A test compares it with the words of the build.
pub fn invented_stamp(possible: &[String]) -> String {
    let hash = possible
        .iter()
        .flat_map(|word| word.bytes().chain(*b"\n"))
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{} possible words, fingerprint {hash:016x}", possible.len())
}

/// `word` with its first letter in upper case.
fn title(word: &str) -> String {
    let mut title = word.to_owned();
    title[..1].make_ascii_uppercase();
    title
}

/// A new word with the sound of a name from mythology: 5 to 8 letters that can be said at
/// sight, no source name, no word of the word lists and no other word or name of common use
/// (ADR-62). The same seed always gives the same word, until the names, the rules or the lists
/// change.
pub fn invented_word(seed: u64) -> InventedWord {
    make(seed, MAX_ATTEMPTS)
}

/// [`invented_word`] with the number of walks before a spare is taken.
fn make(seed: u64, max_attempts: u32) -> InventedWord {
    let mut rng = SplitMix64(seed);
    for attempts in 1..=max_attempts {
        if let Some(word) = walk(&mut rng)
            && is_new(&word)
            && !safety::is_blocked(&word)
            && !safety::is_real(&word)
        {
            return InventedWord {
                word: title(&word),
                attempts,
            };
        }
    }
    InventedWord {
        word: title(rng.pick(&SPARES)),
        attempts: max_attempts,
    }
}
