//! Word frequency from SCOWL (Spell Checker Oriented Word Lists): the size level of a word,
//! 10 (the most common) to 95 (the rarest), the band the word list is cut from (ADR-28).

use std::collections::HashMap;
use std::path::Path;

/// The SCOWL files read: the words every English shares and the American spellings.
const FILE_PREFIXES: [&str; 2] = ["english-words", "american-words"];

/// The level of every lowercase ASCII word of the lists.
#[derive(Debug, Default)]
pub struct Levels(HashMap<String, u8>);

impl Levels {
    /// Adds the words of one list file (one word per line, any bytes) at `level`. Lines that
    /// are not lowercase ASCII letters (proper nouns, apostrophes, accents) are skipped; a
    /// word in several files keeps the lowest level.
    pub fn add(&mut self, level: u8, text: &[u8]) {
        for line in text.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() || !line.iter().all(u8::is_ascii_lowercase) {
                continue;
            }
            let word = String::from_utf8_lossy(line).into_owned();
            let slot = self.0.entry(word).or_insert(level);
            *slot = (*slot).min(level);
        }
    }

    /// Reads `english-words.<level>` and `american-words.<level>` from SCOWL's `final`
    /// directory.
    pub fn load(directory: &Path) -> Result<Levels, String> {
        let mut levels = Levels::default();
        for (level, text) in files(directory, &FILE_PREFIXES)? {
            levels.add(level, &text);
        }
        Ok(levels)
    }

    /// The level of a word, `None` if SCOWL does not list it.
    pub fn level(&self, word: &str) -> Option<u8> {
        self.0.get(word).copied()
    }
}

/// The level and the bytes of every file `<prefix>.<level>` of SCOWL's `final` directory whose
/// prefix is one of `prefixes`. An error if there is none.
pub(crate) fn files(directory: &Path, prefixes: &[&str]) -> Result<Vec<(u8, Vec<u8>)>, String> {
    let mut files = Vec::new();
    let listing =
        std::fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    for item in listing {
        let item = item.map_err(|e| e.to_string())?;
        let name = item.file_name().to_string_lossy().into_owned();
        let Some((prefix, level)) = name.rsplit_once('.') else {
            continue;
        };
        let (true, Ok(level)) = (prefixes.contains(&prefix), level.parse::<u8>()) else {
            continue;
        };
        let text = std::fs::read(item.path()).map_err(|e| format!("{name}: {e}"))?;
        files.push((level, text));
    }
    if files.is_empty() {
        return Err(format!(
            "no {} files in {}",
            prefixes.join(".*, "),
            directory.display()
        ));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_lowest_level_and_skips_anything_but_lowercase_letters() {
        let mut levels = Levels::default();
        levels.add(35, b"wolf\nWolf\nwolf's\nna\xefve\nharbor\r\n");
        levels.add(20, b"wolf\n");
        assert_eq!(levels.level("wolf"), Some(20));
        assert_eq!(levels.level("harbor"), Some(35));
        assert_eq!(levels.level("Wolf"), None);
        assert_eq!(levels.level("wolf's"), None);
        assert_eq!(levels.level("naive"), None);
    }
}
