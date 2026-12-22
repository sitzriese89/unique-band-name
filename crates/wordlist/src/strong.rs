//! The words the generator draws (ADR-46): `strong-nouns.txt` and `strong-verbs.txt`, written by
//! hand. A noun or verb that is not on them is *held back*: it stays in its list, so that it is
//! still known as a word to include, and is never drawn.

use std::collections::{BTreeMap, HashSet};

use crate::lists::Lists;
use crate::rules::SCORE_BOOST;

/// The committed noun list, compiled in.
pub const COMMITTED_NOUNS: &str = include_str!("../strong-nouns.txt");

/// The committed verb list, compiled in.
pub const COMMITTED_VERBS: &str = include_str!("../strong-verbs.txt");

/// What a verb can be drawn as, in the order it is written: used alone ("While She Sleeps"),
/// given or told to "me" ("Send Me the Mountain"), or with an object of one of these kinds
/// ("Drown the Harbor"). Persons and materials are not objects: no verb slot takes them.
pub const DRAWS: [&str; 8] = [
    "alone", "giving", "creature", "object", "place", "nature", "abstract", "time",
];

/// The drawn words.
#[derive(Debug, Default)]
pub struct Strong {
    nouns: HashSet<String>,
    verbs: BTreeMap<String, Vec<&'static str>>,
}

/// The entry lines of a hand file: not blank, not a `#` comment.
fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn check_word(word: &str, line: &str) -> Result<(), String> {
    if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(format!("{line:?}: an entry is one lowercase word"));
    }
    Ok(())
}

impl Strong {
    /// Reads the two files: a noun per line, and `verb | draws` with draws of [`DRAWS`].
    /// A word twice, or an unknown or repeated draw, is an error.
    pub fn parse(nouns: &str, verbs: &str) -> Result<Strong, String> {
        let mut strong = Strong::default();
        for line in entries(nouns) {
            check_word(line, line)?;
            if !strong.nouns.insert(line.to_owned()) {
                return Err(format!("strong-nouns.txt: {line:?} is there twice"));
            }
        }
        for line in entries(verbs) {
            let (verb, draws) = line
                .split_once('|')
                .ok_or_else(|| format!("{line:?}: expected `verb | draws`"))?;
            let verb = verb.trim();
            check_word(verb, line)?;
            let mut found = Vec::new();
            for draw in draws.split_whitespace() {
                let draw = DRAWS
                    .iter()
                    .find(|d| **d == draw)
                    .ok_or_else(|| format!("{line:?}: {draw:?} is not one of {DRAWS:?}"))?;
                if found.contains(draw) {
                    return Err(format!("{line:?}: {draw:?} twice"));
                }
                found.push(*draw);
            }
            if found.is_empty() {
                return Err(format!("{line:?}: a verb needs a draw"));
            }
            found.sort_by_key(|d| DRAWS.iter().position(|o| o == d));
            if strong.verbs.insert(verb.to_owned(), found).is_some() {
                return Err(format!("strong-verbs.txt: {verb:?} is there twice"));
            }
        }
        Ok(strong)
    }

    /// Marks every noun that is not listed as held back, and gives every listed verb its draws.
    /// An entry that is in no list, a draw the dictionary's uses don't allow, or a held-back
    /// word that the boost list lifts, is an error: the files say what they do.
    pub fn mark(&self, lists: &mut Lists) -> Result<(), String> {
        let mut nouns: HashSet<&str> = HashSet::new();
        for noun in &mut lists.nouns {
            noun.held = !self.nouns.contains(&noun.singular);
            if !noun.held {
                nouns.insert(&noun.singular);
            } else if noun.score == SCORE_BOOST {
                return Err(format!(
                    "{:?} is on boost.txt but not on strong-nouns.txt",
                    noun.singular
                ));
            }
        }
        if let Some(missing) = self.nouns.iter().find(|w| !nouns.contains(w.as_str())) {
            return Err(format!(
                "strong-nouns.txt: {missing:?} is not in the noun list"
            ));
        }
        let mut seen = 0;
        for verb in &mut lists.verbs {
            let base = &verb.forms[0];
            let Some(draws) = self.verbs.get(base) else {
                if verb.score == SCORE_BOOST {
                    return Err(format!(
                        "{base:?} is on boost.txt but not on strong-verbs.txt"
                    ));
                }
                continue;
            };
            seen += 1;
            for &draw in draws {
                let (allowed, needs) = match draw {
                    "alone" => (verb.intransitive, "intransitive"),
                    "giving" => (verb.giving, "giving"),
                    _ => (verb.transitive && !verb.giving, "transitive and not giving"),
                };
                if !allowed {
                    return Err(format!(
                        "strong-verbs.txt: {base:?} is drawn as {draw:?} but is not {needs}"
                    ));
                }
            }
            verb.draws.clone_from(draws);
        }
        if seen != self.verbs.len() {
            let missing = self
                .verbs
                .keys()
                .find(|w| !lists.verbs.iter().any(|v| &v.forms[0] == *w));
            return Err(format!(
                "strong-verbs.txt: {missing:?} is not in the verb list"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::{Noun, Verb};

    fn noun(word: &str, score: u8) -> Noun {
        Noun {
            singular: word.to_owned(),
            plural: None,
            kinds: vec!["nature"],
            plain: false,
            score,
            themes: Vec::new(),
            held: false,
        }
    }

    fn verb(word: &str, transitive: bool, intransitive: bool) -> Verb {
        Verb {
            forms: [word, word, word, word].map(str::to_owned),
            transitive,
            intransitive,
            giving: false,
            score: 50,
            draws: Vec::new(),
        }
    }

    fn lists() -> Lists {
        Lists {
            nouns: vec![noun("moth", 80), noun("gerbil", 60)],
            verbs: vec![
                verb("haunt", true, false),
                verb("sleep", false, true),
                verb("farce", true, false),
            ],
            ..Lists::default()
        }
    }

    fn mark(nouns: &str, verbs: &str) -> Result<Lists, String> {
        let mut lists = lists();
        Strong::parse(nouns, verbs)?.mark(&mut lists)?;
        Ok(lists)
    }

    #[test]
    fn the_committed_files_parse() {
        Strong::parse(COMMITTED_NOUNS, COMMITTED_VERBS).unwrap();
    }

    #[test]
    fn a_word_off_the_lists_is_held_back_and_stays_in_its_list() {
        let lists = mark("# c\n\nmoth\n", "haunt | object place\nsleep | alone\n").unwrap();
        let entries: Vec<String> = lists
            .noun_lines()
            .into_iter()
            .filter(|l| !l.starts_with('#'))
            .collect();
        assert_eq!(entries, ["moth | nature | 80", "gerbil | nature held | 60"]);
        assert_eq!(
            lists.verb_lines(),
            [
                "haunt haunt haunt haunt | transitive | 50 | object place",
                "sleep sleep sleep sleep | intransitive | 50 | alone",
                "farce farce farce farce | transitive | 50",
            ]
        );
    }

    #[test]
    fn draws_are_written_in_one_order() {
        let lists = mark("", "haunt | time creature\n").unwrap();
        assert!(lists.verb_lines()[0].ends_with("| creature time"));
    }

    #[test]
    fn bad_entries_are_errors() {
        for (nouns, verbs) in [
            ("Moth", ""),
            ("moth moth", ""),
            ("moth\nmoth", ""),
            ("", "haunt"),
            ("", "haunt |"),
            ("", "haunt | person"),
            ("", "haunt | place place"),
            ("", "haunt | place\nhaunt | object"),
        ] {
            assert!(Strong::parse(nouns, verbs).is_err(), "{nouns:?} {verbs:?}");
        }
    }

    #[test]
    fn an_entry_that_is_in_no_list_stops_the_tool() {
        assert!(mark("zebu", "").unwrap_err().contains("zebu"));
        assert!(mark("", "zap | alone").unwrap_err().contains("zap"));
    }

    #[test]
    fn a_verb_is_drawn_only_in_a_use_the_dictionary_gives_it() {
        assert!(mark("", "haunt | alone").is_err(), "not intransitive");
        assert!(mark("", "sleep | place").is_err(), "not transitive");
        assert!(mark("", "haunt | giving").is_err(), "not giving");
    }

    #[test]
    fn a_boosted_word_cannot_be_held_back() {
        let mut lists = lists();
        lists.nouns[1].score = SCORE_BOOST;
        let error = Strong::parse("moth", "")
            .unwrap()
            .mark(&mut lists)
            .unwrap_err();
        assert!(error.contains("gerbil"), "{error}");
    }
}
