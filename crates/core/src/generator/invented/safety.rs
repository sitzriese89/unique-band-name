//! What an invented word may never be or contain (SPEC §6.5, ADR-46, ADR-62).
//!
//! The words of the lists and of the ideas are chosen or filtered before they can be drawn. An
//! invented word has no such filter in front of it, so it is checked here: as a whole against
//! the tool's blocklist, the group and refused words and the real words of `words/real.txt`,
//! and inside against the strings of `invented/fragments.txt`.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::generator::safety::{is_refused_word, names_group};

/// The tool's blocklist itself, not a copy of it.
pub(super) const BLOCKLIST_TXT: &str = include_str!("../../../../wordlist/blocklist.txt");

/// The strings no invented word has inside it.
pub(super) const FRAGMENTS_TXT: &str = include_str!("../../../invented/fragments.txt");

/// The real words and names a walk could give, taken from SCOWL by `crates/wordlist` (ADR-62).
pub(super) const REAL_TXT: &str = include_str!("../../../words/real.txt");

/// The lines of a list file that are neither blank nor comments.
pub(super) fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// A word as it sounds, for the few spellings that would slip past a fragment (`kunt`,
/// `shyt`, `phuk`). `c` sounds as `k` except before `e`, `i`, `y` (soft) and `h` (`ch`).
fn heard(word: &str) -> String {
    let sound = word.replace("ph", "f").replace("ck", "k");
    let mut letters = sound.chars().peekable();
    let mut heard = String::with_capacity(sound.len());
    while let Some(letter) = letters.next() {
        heard.push(match letter {
            'c' if !matches!(letters.peek(), Some('e' | 'i' | 'y' | 'h')) => 'k',
            'y' => 'i',
            other => other,
        });
    }
    heard
}

struct Lists {
    /// Every word of the blocklist, whatever its part of speech.
    words: HashSet<&'static str>,
    /// Each fragment as written and as heard.
    fragments: Vec<(&'static str, String)>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| Lists {
        words: entries(BLOCKLIST_TXT)
            .map(|line| line.split_once(':').map_or(line, |(_, word)| word))
            .collect(),
        fragments: entries(FRAGMENTS_TXT)
            .map(|fragment| (fragment, heard(fragment)))
            .collect(),
    })
}

/// Whether `word` (lowercase) is an English word or a common first name or place name.
pub(super) fn is_real(word: &str) -> bool {
    static REAL: OnceLock<HashSet<&str>> = OnceLock::new();
    REAL.get_or_init(|| entries(REAL_TXT).collect())
        .contains(word)
}

/// Whether a fragment is in `word` (lowercase), as written or by ear.
pub(super) fn has_fragment(word: &str) -> bool {
    let by_ear = heard(word);
    lists()
        .fragments
        .iter()
        .any(|(written, sound)| word.contains(written) || by_ear.contains(sound))
}

/// Whether `word` (lowercase) is a word of `groups.txt` or `refused.txt` (ADR-62), or the
/// plural of one. No invented word is one, whatever its other meanings.
fn is_group_or_refused(word: &str) -> bool {
    [Some(word), word.strip_suffix('s'), word.strip_suffix("es")]
        .into_iter()
        .flatten()
        .any(|w| names_group(w) || is_refused_word(w))
}

/// Whether `word` (lowercase) is a blocked, group or refused word or has a blocked one inside it
/// that would embarrass a band.
pub(super) fn is_blocked(word: &str) -> bool {
    lists().words.contains(word) || is_group_or_refused(word) || has_fragment(word)
}
