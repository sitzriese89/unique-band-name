//! The hand-written blocklist (`blocklist.txt`): words that never go in a list, whatever
//! WordNet and SCOWL say (ADR-28).

use std::collections::HashSet;

/// The committed blocklist, compiled in.
pub const COMMITTED: &str = include_str!("../blocklist.txt");

/// A line is `word`, which blocks the word in every list, or `n:word`, `v:word` or
/// `a:word`, which blocks it as a noun, verb or adjective only (`v:fall` stays a noun, a
/// season).
#[derive(Debug, Default)]
pub struct Blocklist(HashSet<String>);

impl Blocklist {
    /// One entry per line; blank lines and lines starting with `#` are ignored.
    pub fn parse(text: &str) -> Result<Blocklist, String> {
        let mut entries = HashSet::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let word = match line.split_once(':') {
                Some(("n" | "v" | "a", word)) => word,
                Some(_) => return Err(format!("{line:?}: a part of speech is n, v or a")),
                None => line,
            };
            if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
                return Err(format!("{line:?}: an entry is one lowercase word"));
            }
            if !entries.insert(line.to_owned()) {
                return Err(format!("{line:?} is on the blocklist twice"));
            }
        }
        Ok(Blocklist(entries))
    }

    /// Whether `word` is blocked as a word of part of speech `pos` (`n`, `v` or `a`).
    pub fn blocks(&self, word: &str, pos: char) -> bool {
        self.0.contains(word) || self.0.contains(&format!("{pos}:{word}"))
    }

    /// Every entry as `(part of speech if given, word)`.
    pub fn entries(&self) -> impl Iterator<Item = (Option<char>, &str)> {
        self.0.iter().map(|entry| match entry.split_once(':') {
            Some((pos, word)) => (pos.chars().next(), word),
            None => (None, entry.as_str()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_blocklist_parses() {
        let list = Blocklist::parse(COMMITTED).unwrap();
        assert!(list.blocks("black", 'a'));
        assert!(!list.blocks("wolf", 'n'));
    }

    #[test]
    fn an_entry_can_be_for_one_part_of_speech() {
        let list = Blocklist::parse("# c\n\nfoo\nv:fall\n").unwrap();
        assert!(list.blocks("foo", 'n') && list.blocks("foo", 'v'));
        assert!(list.blocks("fall", 'v'));
        assert!(!list.blocks("fall", 'n'));
        assert_eq!(list.entries().count(), 2);
    }

    #[test]
    fn bad_entries_are_errors() {
        assert!(Blocklist::parse("Foo").is_err(), "uppercase");
        assert!(Blocklist::parse("foo bar").is_err(), "two words");
        assert!(Blocklist::parse("foo\nfoo").is_err(), "twice");
        assert!(Blocklist::parse("x:foo").is_err(), "a part of speech");
        assert!(Blocklist::parse("n:").is_err(), "no word");
    }
}
