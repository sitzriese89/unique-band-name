//! What an invented word may never be or contain (SPEC §6.5, ADR-46).
//!
//! The word lists are filtered by dictionary labels before the blocklist sees them, and the
//! patterns only draw listed words. An invented word has no such filter in front of it, so it
//! is checked two ways: as a whole against every entry of the tool's blocklist, and inside
//! against the strings of `invented/fragments.txt`.

use std::collections::HashSet;
use std::sync::OnceLock;

/// The tool's blocklist itself, not a copy of it.
pub(super) const BLOCKLIST_TXT: &str = include_str!("../../../../wordlist/blocklist.txt");

/// The strings no invented word has inside it.
pub(super) const FRAGMENTS_TXT: &str = include_str!("../../../invented/fragments.txt");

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

/// Whether a fragment is in `word` (lowercase), as written or by ear.
pub(super) fn has_fragment(word: &str) -> bool {
    let by_ear = heard(word);
    lists()
        .fragments
        .iter()
        .any(|(written, sound)| word.contains(written) || by_ear.contains(sound))
}

/// Whether `word` (lowercase) is a blocked word or has one inside it that would embarrass a
/// band.
pub(super) fn is_blocked(word: &str) -> bool {
    lists().words.contains(word) || has_fragment(word)
}
