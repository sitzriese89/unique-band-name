//! Counting for the generator measurements (SPEC §6.5, M6.8): numbers over a set of generated
//! names, so a PR that changes the ideas or their words can show what it did to the trend and
//! not only to single names. Pure: it counts samples it is given, in a fixed order and with
//! fixed number formats, so two runs can be diffed.

mod lists;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::generator::{GeneratedName, IdeaId};

pub use lists::{LIST_VISITORS, ListStats, visitor_lists};

/// What a content word is, as the stats print it.
pub const CONTENT_WORD_DEFINITION: &str = "A content word is a word of an idea's list, the word to include or an invented word; not a fixed word of a template (The, of, We).";

/// How many words the most repeated list holds.
const TOP_WORDS: usize = 20;
/// A content word with this many letters is long.
const LONG_LETTERS: usize = 10;
/// A content word with this many syllables is long.
const LONG_SYLLABLES: usize = 4;

/// One generated name, reduced to what the counting needs.
#[derive(Debug, Clone)]
pub struct Sample {
    pub name: String,
    pub idea: IdeaId,
    /// Every word of the name, fixed words too.
    pub words: usize,
    /// The content words, in lowercase.
    pub content: Vec<String>,
}

impl From<&GeneratedName> for Sample {
    fn from(generated: &GeneratedName) -> Sample {
        Sample {
            name: generated.name().as_str().to_owned(),
            idea: generated.idea(),
            words: generated.words().len(),
            content: generated.content_words().to_vec(),
        }
    }
}

/// The names of one idea.
#[derive(Debug, Default)]
struct OfIdea<'a> {
    names: usize,
    distinct: BTreeSet<&'a str>,
}

/// The counts over a set of samples.
#[derive(Debug)]
pub struct GeneratorStats {
    names: usize,
    distinct: usize,
    /// Names and distinct names per idea id.
    ideas: BTreeMap<&'static str, (usize, usize)>,
    words: usize,
    content_words: usize,
    letters: usize,
    syllables: usize,
    long_letters: usize,
    long_syllables: usize,
    long_either: usize,
    /// How often each content word came.
    repeats: BTreeMap<String, usize>,
}

impl GeneratorStats {
    pub fn new(samples: &[Sample]) -> GeneratorStats {
        let mut stats = GeneratorStats {
            names: samples.len(),
            distinct: samples
                .iter()
                .map(|sample| sample.name.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            ideas: BTreeMap::new(),
            words: 0,
            content_words: 0,
            letters: 0,
            syllables: 0,
            long_letters: 0,
            long_syllables: 0,
            long_either: 0,
            repeats: BTreeMap::new(),
        };
        let mut ideas: BTreeMap<&'static str, OfIdea> = BTreeMap::new();
        for sample in samples {
            let of = ideas.entry(sample.idea.as_str()).or_default();
            of.names += 1;
            of.distinct.insert(&sample.name);
            stats.words += sample.words;
            let (mut letters_long, mut syllables_long) = (false, false);
            for word in &sample.content {
                let letters = word.chars().count();
                let syllables = syllables(word);
                stats.content_words += 1;
                stats.letters += letters;
                stats.syllables += syllables;
                letters_long |= letters >= LONG_LETTERS;
                syllables_long |= syllables >= LONG_SYLLABLES;
                *stats.repeats.entry(word.clone()).or_default() += 1;
            }
            stats.long_letters += usize::from(letters_long);
            stats.long_syllables += usize::from(syllables_long);
            stats.long_either += usize::from(letters_long || syllables_long);
        }
        stats.ideas = ideas
            .into_iter()
            .map(|(id, of)| (id, (of.names, of.distinct.len())))
            .collect();
        stats
    }

    /// The report: the title line, the definition of a content word, then the numbers.
    pub fn render(&self, title: &str) -> String {
        let mut out = format!("{title}\n{CONTENT_WORD_DEFINITION}\n\n");
        let _ = writeln!(out, "names: {}", self.names);
        let _ = writeln!(out, "distinct names: {}", self.distinct);

        out.push_str("\nideas (names, share of names, weight out of 100, distinct names):\n");
        let table = crate::ideas();
        let width = table.iter().map(|info| info.id.len()).max().unwrap_or(0);
        for info in &table {
            let (count, distinct) = self.ideas.get(info.id).copied().unwrap_or_default();
            let weight = IdeaId::parse(info.id).map_or(0, |id| id.weight());
            let _ = writeln!(
                out,
                "  {:<width$}  {count:>6}  {:>5.1}%  weight {weight:>2}  distinct {distinct}",
                info.id,
                self.share(count),
            );
        }

        out.push('\n');
        let _ = writeln!(
            out,
            "words per name: {:.2}",
            self.per(self.words, self.names)
        );
        let _ = writeln!(
            out,
            "content words per name: {:.2}",
            self.per(self.content_words, self.names)
        );
        let _ = writeln!(
            out,
            "letters per content word: {:.2}",
            self.per(self.letters, self.content_words)
        );
        let _ = writeln!(
            out,
            "syllables per content word: {:.2}",
            self.per(self.syllables, self.content_words)
        );
        let long = format!("names with a content word of {LONG_LETTERS} or more letters");
        let _ = writeln!(out, "{long}: {:.1}%", self.share(self.long_letters));
        let _ = writeln!(
            out,
            "names with a content word of {LONG_SYLLABLES} or more syllables: {:.1}%",
            self.share(self.long_syllables)
        );
        let _ = writeln!(
            out,
            "{long} or {LONG_SYLLABLES} or more syllables: {:.1}%",
            self.share(self.long_either)
        );

        let _ = writeln!(
            out,
            "\nmost repeated content words (top {TOP_WORDS}, by count, then alphabetically):"
        );
        let mut top: Vec<(&String, usize)> = self.repeats.iter().map(|(w, &n)| (w, n)).collect();
        // The map is ordered by word; the sort is stable, so ties keep that.
        top.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        for (word, count) in top.into_iter().take(TOP_WORDS) {
            let _ = writeln!(out, "  {word} {count}");
        }
        out
    }

    fn share(&self, count: usize) -> f64 {
        percent(count, self.names)
    }

    fn per(&self, total: usize, of: usize) -> f64 {
        if of == 0 {
            0.0
        } else {
            total as f64 / of as f64
        }
    }
}

/// A rough syllable count: groups of vowels, not counting a final silent `e` (`stone`).
fn syllables(word: &str) -> usize {
    let vowel = |b: u8| b"aeiouy".contains(&b.to_ascii_lowercase());
    let bytes = word.as_bytes();
    let groups = bytes
        .iter()
        .enumerate()
        .filter(|&(i, &b)| vowel(b) && (i == 0 || !vowel(bytes[i - 1])))
        .count();
    let silent_e = groups > 1 && word.ends_with('e') && !word.ends_with("le");
    groups - usize::from(silent_e)
}

fn percent(count: usize, of: usize) -> f64 {
    if of == 0 {
        0.0
    } else {
        100.0 * count as f64 / of as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str, idea: &str, words: usize, content: &[&str]) -> Sample {
        Sample {
            name: name.to_owned(),
            idea: IdeaId::parse(idea).unwrap(),
            words,
            content: content.iter().map(|w| (*w).to_owned()).collect(),
        }
    }

    /// Five names, one repeated: 9 content words.
    fn fixed() -> Vec<Sample> {
        vec![
            sample("Pale Rust", "clash", 2, &["pale", "rust"]),
            sample(
                "Collapse of Rust",
                "state-falling-apart",
                3,
                &["collapse", "rust"],
            ),
            sample("Moitu", "invented-word", 1, &["moitu"]),
            sample("Pale Rust", "clash", 2, &["pale", "rust"]),
            sample(
                "Extraordinarily Rust",
                "clash",
                2,
                &["extraordinarily", "rust"],
            ),
        ]
    }

    fn rendered() -> String {
        GeneratorStats::new(&fixed()).render("title")
    }

    fn line_with<'a>(text: &'a str, start: &str) -> &'a str {
        text.lines()
            .find(|line| line.trim_start().starts_with(start))
            .unwrap_or_else(|| panic!("no line starting {start:?} in\n{text}"))
    }

    #[test]
    fn counts_names_and_distinct_names_in_all_and_per_idea() {
        let text = rendered();
        assert!(line_with(&text, "names:").ends_with(" 5"), "{text}");
        assert!(line_with(&text, "distinct names:").ends_with(" 4"));
        let clash = line_with(&text, "clash");
        assert!(clash.contains(" 3 ") && clash.contains("60.0%"), "{clash}");
        assert!(clash.ends_with("distinct 2"), "{clash}");
        assert!(line_with(&text, "world").ends_with("distinct 0"));
        let ids: Vec<&str> = text
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .filter(|word| IdeaId::parse(word).is_ok())
            .collect();
        let table: Vec<&str> = crate::ideas().iter().map(|idea| idea.id).collect();
        assert_eq!(ids, table, "every idea, in the order of the file");
    }

    #[test]
    fn averages_and_long_word_shares() {
        let text = rendered();
        assert!(
            line_with(&text, "words per name:").ends_with("2.00"),
            "{text}"
        );
        assert!(line_with(&text, "content words per name:").ends_with("1.80"));
        // 52 letters over 9 content words.
        assert!(
            line_with(&text, "letters per content word:").ends_with("5.78"),
            "{text}"
        );
        // Only "extraordinarily" is long, in 1 of 5 names.
        for start in [
            "names with a content word of 10 or more letters:",
            "names with a content word of 4 or more syllables:",
            "names with a content word of 10 or more letters or",
        ] {
            assert!(line_with(&text, start).ends_with("20.0%"), "{text}");
        }
    }

    #[test]
    fn syllables_are_groups_of_vowels() {
        for (word, count) in [("stone", 1), ("table", 2), ("mercy", 2), ("Anaros", 3)] {
            assert_eq!(syllables(word), count, "{word}");
        }
    }

    #[test]
    fn most_repeated_words_by_count_then_alphabetically() {
        let text = rendered();
        let top: Vec<&str> = text
            .lines()
            .skip_while(|line| !line.starts_with("most repeated"))
            .skip(1)
            .map(str::trim)
            .collect();
        assert_eq!(
            top,
            [
                "rust 4",
                "pale 2",
                "collapse 1",
                "extraordinarily 1",
                "moitu 1"
            ]
        );
    }

    #[test]
    fn no_names_gives_zeros_not_a_division_by_zero() {
        let text = GeneratorStats::new(&[]).render("t");
        assert!(line_with(&text, "names:").ends_with(" 0"));
        assert!(line_with(&text, "words per name:").ends_with("0.00"));
        assert!(line_with(&text, "letters per content word:").ends_with("0.00"));
    }

    #[test]
    fn samples_from_real_names_carry_the_idea_and_content_words() {
        let generated = crate::generate_with(&crate::GenerateOptions {
            seed: 3,
            idea: Some(IdeaId::parse("state-falling-apart").unwrap()),
            ..crate::GenerateOptions::default()
        })
        .unwrap();
        let sample = Sample::from(&generated);
        assert_eq!(sample.idea.as_str(), "state-falling-apart");
        assert_eq!(sample.words, 3);
        assert_eq!(sample.content.len(), 2, "of is fixed: {}", sample.name);
    }
}
