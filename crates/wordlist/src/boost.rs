//! The boost list (`boost.txt`): words proven as band names, which get the top score whatever
//! the formula says (ADR-37).

use std::collections::HashSet;

/// The committed boost list, compiled in.
pub const COMMITTED: &str = include_str!("../boost.txt");

/// The boosted words. A line is `word`, which boosts the word in every list it is in, or
/// `n:word`, `v:word`, `a:word` or `r:word`, which boosts it as a noun, verb, adjective or
/// adverb only (`n:ash`, but not an adjective `ash`).
#[derive(Debug, Default)]
pub struct Boost(HashSet<String>);

impl Boost {
    /// One entry per line; blank lines and lines starting with `#` are ignored. A word twice
    /// (in any spelling of its part of speech) is an error.
    pub fn parse(text: &str) -> Result<Boost, String> {
        let mut entries = HashSet::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let word = match line.split_once(':') {
                Some(("n" | "v" | "a" | "r", word)) => word,
                Some(_) => return Err(format!("{line:?}: a part of speech is n, v, a or r")),
                None => line,
            };
            if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
                return Err(format!("{line:?}: an entry is one lowercase word"));
            }
            if !entries.insert(line.to_owned()) {
                return Err(format!("{line:?} is on the boost list twice"));
            }
        }
        Ok(Boost(entries))
    }

    /// Whether `word` is boosted as a word of part of speech `pos` (`n`, `v`, `a` or `r`).
    pub fn boosts(&self, word: &str, pos: char) -> bool {
        self.0.contains(word) || self.0.contains(&format!("{pos}:{word}"))
    }

    /// Every entry as written, sorted.
    pub fn entries(&self) -> Vec<&str> {
        let mut entries: Vec<&str> = self.0.iter().map(String::as_str).collect();
        entries.sort_unstable();
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_list_parses() {
        let list = Boost::parse(COMMITTED).unwrap();
        assert!(list.boosts("wolf", 'n'));
    }

    #[test]
    fn an_entry_can_be_for_one_part_of_speech() {
        let list = Boost::parse("# c\n\nwolf\nn:ash\n").unwrap();
        assert!(list.boosts("wolf", 'n') && list.boosts("wolf", 'a'));
        assert!(list.boosts("ash", 'n'));
        assert!(!list.boosts("ash", 'a'));
    }

    #[test]
    fn bad_entries_are_errors() {
        assert!(Boost::parse("Foo").is_err(), "uppercase");
        assert!(Boost::parse("foo bar").is_err(), "two words");
        assert!(Boost::parse("foo\nfoo").is_err(), "twice");
        assert!(Boost::parse("x:foo").is_err(), "a part of speech");
        assert!(Boost::parse("n:").is_err(), "no word");
    }
}
