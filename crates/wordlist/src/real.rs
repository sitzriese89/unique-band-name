//! The real words and names that an invented word could spell (SPEC §6.5, ADR-62): the words
//! that are both in SCOWL, up to a size, and among those a walk of core's model can give.

use std::collections::BTreeSet;
use std::path::Path;

use crate::scowl;

/// The largest SCOWL size taken. Its readme: sizes up to 70 hold words found in most
/// dictionaries, 80 and 95 the strange and unusual ones (`litus`, `abada`), which may stay.
/// Size 80 is also where the UK Advanced Cryptics Dictionary comes in, with a notice of its own.
pub const MAX_LEVEL: u8 = 70;

/// Words, upper-case words and proper names (first names and places), in the spellings the
/// other lists are made from.
const FILE_PREFIXES: [&str; 6] = [
    "english-words",
    "american-words",
    "english-upper",
    "american-upper",
    "english-proper-names",
    "american-proper-names",
];

/// A line of a SCOWL list (ISO 8859-1) as lowercase ASCII letters, its accents left off
/// (`Króna` is read as "krona"). `None` if it has anything but letters.
fn plain(line: &[u8]) -> Option<String> {
    line.iter()
        .map(|&byte| {
            Some(match byte {
                b'a'..=b'z' | b'A'..=b'Z' => char::from(byte.to_ascii_lowercase()),
                0xC0..=0xC5 | 0xE0..=0xE5 => 'a',
                0xC7 | 0xE7 => 'c',
                0xC8..=0xCB | 0xE8..=0xEB => 'e',
                0xCC..=0xCF | 0xEC..=0xEF => 'i',
                0xD1 | 0xF1 => 'n',
                0xD2..=0xD6 | 0xD8 | 0xF2..=0xF6 | 0xF8 => 'o',
                0xD9..=0xDC | 0xF9..=0xFC => 'u',
                0xDD | 0xFD | 0xFF => 'y',
                _ => return None,
            })
        })
        .collect()
}

/// Adds to `real` the words of one list file that are `possible` (sorted).
fn add(real: &mut BTreeSet<String>, text: &[u8], possible: &[String]) {
    for line in text.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some(word) = plain(line)
            && possible.binary_search(&word).is_ok()
        {
            real.insert(word);
        }
    }
}

/// Reads the lists up to [`MAX_LEVEL`] from SCOWL's `final` directory and keeps the words that
/// are `possible` (sorted), in alphabetical order.
pub fn load(directory: &Path, possible: &[String]) -> Result<Vec<String>, String> {
    let mut real = BTreeSet::new();
    for (level, text) in scowl::files(directory, &FILE_PREFIXES)? {
        if level <= MAX_LEVEL {
            add(&mut real, &text, possible);
        }
    }
    Ok(real.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_possible_words_and_names_in_lowercase_without_accents() {
        let possible: Vec<String> = ["krona", "nathan", "othel", "prone"]
            .map(str::to_owned)
            .to_vec();
        let mut real = BTreeSet::new();
        add(
            &mut real,
            b"prone\nNathan\r\nNathan's\nkr\xf3na\nwolf\n",
            &possible,
        );
        assert_eq!(Vec::from_iter(real), ["krona", "nathan", "prone"]);
    }

    #[test]
    fn a_line_with_anything_but_letters_is_no_word() {
        assert_eq!(plain(b"Zo\xeb"), Some("zoe".to_owned()));
        assert_eq!(plain(b"o'neil"), None);
        assert_eq!(plain(b"hi-fi"), None);
    }

    #[test]
    fn reads_the_words_and_names_up_to_the_largest_size() {
        let directory = std::env::temp_dir().join(format!("wordlist-real-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        for (file, text) in [
            ("english-words.10", "legal\n"),
            ("american-upper.60", "Athene\n"),
            ("english-proper-names.70", "Mimas\n"),
            ("english-words.80", "arion\n"),
            ("english-abbreviations.10", "karon\n"),
            ("british-words.10", "tiama\n"),
        ] {
            std::fs::write(directory.join(file), text).unwrap();
        }
        let possible = ["arion", "athene", "karon", "legal", "mimas", "tiama"].map(str::to_owned);
        let real = load(&directory, &possible);
        std::fs::remove_dir_all(&directory).unwrap();
        assert_eq!(real.unwrap(), ["athene", "legal", "mimas"]);
    }
}
