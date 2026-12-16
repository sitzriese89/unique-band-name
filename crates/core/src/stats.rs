//! Counting for the generator measurements (SPEC §6.5, M6.8): numbers over a set of generated
//! names, so a PR that changes the word lists or the patterns can show what it did to the
//! trend and not only to 50 single names. Pure: it counts samples it is given, in a fixed
//! order and with fixed number formats, so two runs can be diffed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::generator::{ContentWord, GeneratedName, Lemma, PatternId, Theme, WordList, syllables};

/// What a content word is, as the stats print it.
pub const CONTENT_WORD_DEFINITION: &str = "A content word is a word drawn from the word lists, or the word to include; not a fixed word of a pattern (The, of, As), a pronoun or a number. Punctuation after a word ('s, a comma) is not part of it, and a compound (Sunbear) is one word.";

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
    pub pattern: PatternId,
    /// Every word of the name, frame words too.
    pub words: usize,
    pub content: Vec<ContentWord>,
    /// The score the generator gave the name (ADR-38).
    pub score: u32,
    /// The theme the name was drawn with (ADR-41), if any.
    pub theme: Option<Theme>,
}

impl From<&GeneratedName> for Sample {
    fn from(generated: &GeneratedName) -> Sample {
        Sample {
            name: generated.name().as_str().to_owned(),
            pattern: generated.pattern(),
            words: generated.words().len(),
            content: generated.content_words().to_vec(),
            score: generated.score(),
            theme: generated.theme(),
        }
    }
}

/// The counts over a set of samples.
#[derive(Debug)]
pub struct GeneratorStats {
    names: usize,
    distinct: usize,
    /// Names per pattern id.
    patterns: BTreeMap<&'static str, usize>,
    words: usize,
    /// The sum of the scores of the names.
    score: u64,
    content_words: usize,
    letters: usize,
    syllables: usize,
    long_letters: usize,
    long_syllables: usize,
    long_either: usize,
    /// Names per theme, in the order of [`Theme::all`].
    themes: Vec<usize>,
    /// The adjectives and nouns (the words a theme can tag) of the names with a theme, and how
    /// many of them are on it.
    themed_words: usize,
    on_theme_words: usize,
    /// Names with a theme whose adjectives and nouns are all on it, and those with one off it.
    all_on_theme: usize,
    some_off_theme: usize,
    /// Names with a theme and no adjective or noun on it.
    none_on_theme: usize,
    /// The same per theme, in the order of [`Theme::all`].
    none_by_theme: Vec<usize>,
    /// How often each lemma came.
    lemmas: BTreeMap<Lemma, usize>,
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
            patterns: BTreeMap::new(),
            words: 0,
            score: 0,
            content_words: 0,
            letters: 0,
            syllables: 0,
            long_letters: 0,
            long_syllables: 0,
            long_either: 0,
            themes: vec![0; Theme::all().count()],
            themed_words: 0,
            on_theme_words: 0,
            all_on_theme: 0,
            some_off_theme: 0,
            none_on_theme: 0,
            none_by_theme: vec![0; Theme::all().count()],
            lemmas: BTreeMap::new(),
        };
        for sample in samples {
            *stats.patterns.entry(sample.pattern.as_str()).or_default() += 1;
            stats.words += sample.words;
            stats.score += u64::from(sample.score);
            let (mut letters_long, mut syllables_long) = (false, false);
            for word in &sample.content {
                let letters = word.text.chars().count();
                let syllables = syllables(&word.text);
                stats.content_words += 1;
                stats.letters += letters;
                stats.syllables += syllables;
                letters_long |= letters >= LONG_LETTERS;
                syllables_long |= syllables >= LONG_SYLLABLES;
                for lemma in &word.lemmas {
                    *stats.lemmas.entry(lemma.clone()).or_default() += 1;
                }
            }
            stats.long_letters += usize::from(letters_long);
            stats.long_syllables += usize::from(syllables_long);
            stats.long_either += usize::from(letters_long || syllables_long);
            if let Some(theme) = sample.theme {
                let themable = sample.content.iter().filter(|word| word.can_have_theme());
                let (count, on) = themable.fold((0, 0), |(count, on), word| {
                    (count + 1, on + usize::from(word.on_theme))
                });
                let at = Theme::all().position(|t| t == theme).expect("a theme");
                stats.themes[at] += 1;
                stats.none_by_theme[at] += usize::from(on == 0);
                stats.themed_words += count;
                stats.on_theme_words += on;
                stats.all_on_theme += usize::from(on == count);
                stats.some_off_theme += usize::from(on < count);
                stats.none_on_theme += usize::from(on == 0);
            }
        }
        stats
    }

    /// The report: the title line, the definition of a content word, then the numbers.
    pub fn render(&self, title: &str) -> String {
        let mut out = format!("{title}\n{CONTENT_WORD_DEFINITION}\n\n");
        let _ = writeln!(out, "names: {}", self.names);
        let _ = writeln!(out, "distinct names: {}", self.distinct);

        out.push_str(
            "\npatterns (names, share of names, weight out of 100, estimated pool of names):\n",
        );
        let table = crate::patterns();
        let width = table.iter().map(|info| info.id.len()).max().unwrap_or(0);
        for info in &table {
            let count = self.patterns.get(info.id).copied().unwrap_or(0);
            let id = PatternId::parse(info.id);
            let weight = id.map_or(0, |id| id.weight());
            let pool = id.map_or(0, |id| id.pool());
            let _ = writeln!(
                out,
                "  {:<width$}  {count:>6}  {:>5.1}%  weight {weight}  pool {}",
                info.id,
                self.share(count),
                compact(pool),
            );
        }

        out.push_str(
            "\nthemes (names with the theme, share of names; the theme is a preference, ADR-41):\n",
        );
        for ((theme, &count), &none) in Theme::all().zip(&self.themes).zip(&self.none_by_theme) {
            let _ = writeln!(
                out,
                "  {:<8} {count:>6}  {:>5.1}%  no theme word {:>5.1}%",
                theme.as_str(),
                self.share(count),
                percent(none, count)
            );
        }
        let themed: usize = self.themes.iter().sum();
        let _ = writeln!(out, "names with a theme: {:.1}%", self.share(themed));
        let _ = writeln!(
            out,
            "on-theme share of adjectives and nouns in names with a theme: {:.1}%",
            percent(self.on_theme_words, self.themed_words)
        );
        let _ = writeln!(
            out,
            "themed names with every adjective and noun on the theme: {:.1}%",
            percent(self.all_on_theme, themed)
        );
        let _ = writeln!(
            out,
            "themed names with an adjective or noun off the theme: {:.1}%",
            percent(self.some_off_theme, themed)
        );
        let _ = writeln!(
            out,
            "themed names with no adjective or noun on the theme: {:.1}%",
            percent(self.none_on_theme, themed)
        );

        out.push('\n');
        let _ = writeln!(
            out,
            "words per name: {:.2}",
            self.per(self.words, self.names)
        );
        let _ = writeln!(
            out,
            "score per name: {:.2}",
            self.score as f64 / self.names.max(1) as f64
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
        let mut top: Vec<(&Lemma, usize)> = self.lemmas.iter().map(|(l, &n)| (l, n)).collect();
        // The map is ordered by word and list already; the sort is stable, so ties keep that.
        top.sort_by(|a, b| a.0.word.cmp(&b.0.word).then(a.0.list.cmp(&b.0.list)));
        top.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        for (lemma, count) in top.into_iter().take(TOP_WORDS) {
            let list = lemma.list.map_or("not listed", |list| list.name());
            let _ = writeln!(out, "  {} ({list}) {count}", lemma.word);
        }

        out.push_str("\nshare of each word list used at least once:\n");
        for list in WordList::ALL {
            let used = self
                .lemmas
                .keys()
                .filter(|lemma| lemma.list == Some(list))
                .count();
            let size = list.len();
            let _ = writeln!(
                out,
                "  {:<11} {used:>5} of {size:>5}  {:>5.1}%",
                list.name(),
                percent(used, size),
            );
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

/// A count in a few characters: `845`, `12.3k`, `1.4M`.
fn compact(count: u64) -> String {
    match count {
        0..=9_999 => count.to_string(),
        10_000..=999_999 => format!("{:.1}k", count as f64 / 1_000.0),
        _ => format!("{:.1}M", count as f64 / 1_000_000.0),
    }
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

    fn word(text: &str, lemmas: &[(WordList, &str)]) -> ContentWord {
        ContentWord {
            text: text.to_owned(),
            lemmas: lemmas
                .iter()
                .map(|&(list, word)| Lemma {
                    list: Some(list),
                    word: word.to_owned(),
                })
                .collect(),
            on_theme: false,
        }
    }

    fn sample(name: &str, pattern: &str, words: usize, content: Vec<ContentWord>) -> Sample {
        Sample {
            name: name.to_owned(),
            pattern: PatternId::parse(pattern).unwrap(),
            words,
            content,
            score: 50,
            theme: None,
        }
    }

    /// Five names, one repeated: 9 content words of 61 letters and 19 syllables.
    fn fixed() -> Vec<Sample> {
        use WordList::*;
        let cold = || word("cold", &[(Adjectives, "cold")]);
        let wolves = || word("wolves", &[(Nouns, "wolf")]);
        vec![
            sample("Cold Wolves", "adjective-nouns", 2, vec![cold(), wolves()]),
            sample(
                "The Quiet Wolves",
                "the-adjective-nouns",
                3,
                vec![word("quiet", &[(Adjectives, "quiet")]), wolves()],
            ),
            sample(
                "Sunbear",
                "compound",
                1,
                vec![word("sunbear", &[(Nouns, "sun"), (Nouns, "bear")])],
            ),
            sample("Cold Wolves", "adjective-nouns", 2, vec![cold(), wolves()]),
            sample(
                "Extraordinarily Dreaming",
                "adverb-verbing",
                2,
                vec![
                    word("extraordinarily", &[(Adverbs, "extraordinarily")]),
                    word("dreaming", &[(Verbs, "dream")]),
                ],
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
    fn counts_names_and_distinct_names() {
        let text = rendered();
        assert!(line_with(&text, "names:").ends_with(" 5"), "{text}");
        assert!(
            line_with(&text, "distinct names:").ends_with(" 4"),
            "{text}"
        );
    }

    #[test]
    fn pattern_shares_come_in_table_order_with_their_weights() {
        let text = rendered();
        let ids: Vec<&str> = text
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .filter(|word| PatternId::parse(word).is_ok())
            .collect();
        let table: Vec<&str> = crate::patterns().iter().map(|p| p.id).collect();
        assert_eq!(ids, table, "every pattern, in table order");
        let line = line_with(&text, "adjective-nouns");
        assert!(line.contains(" 2 ") && line.contains("40.0%"), "{line}");
        assert!(line.contains("weight 4  pool "), "{line}");
        let line = line_with(&text, "no-nouns");
        assert!(line.contains(" 0 ") && line.contains("0.0%"), "{line}");
    }

    #[test]
    fn averages_over_names_and_content_words() {
        let text = rendered();
        assert!(
            line_with(&text, "words per name:").ends_with("2.00"),
            "{text}"
        );
        assert!(line_with(&text, "content words per name:").ends_with("1.80"));
        assert!(line_with(&text, "score per name:").ends_with("50.00"));
        // 61 letters and 19 syllables over 9 content words.
        assert!(line_with(&text, "letters per content word:").ends_with("6.78"));
        assert!(line_with(&text, "syllables per content word:").ends_with("2.11"));
    }

    #[test]
    fn long_word_shares_count_names_not_words() {
        let text = rendered();
        // Only "extraordinarily" (15 letters, 6 syllables) is long, in 1 of 5 names.
        let letters = line_with(&text, "names with a content word of 10 or more letters");
        assert!(letters.ends_with("20.0%"), "{letters}");
        let syllables = line_with(&text, "names with a content word of 4 or more syllables");
        assert!(syllables.ends_with("20.0%"), "{syllables}");
        let either = line_with(&text, "names with a content word of 10 or more letters or");
        assert!(either.ends_with("20.0%"), "{either}");
    }

    #[test]
    fn a_word_exactly_at_the_limits_counts() {
        // `nightmares` has 10 letters but 3 syllables, `ordinary` 8 letters and 4 syllables.
        let samples = vec![
            sample(
                "Nightmares",
                "adjective-noun",
                1,
                vec![word("nightmares", &[(WordList::Nouns, "nightmare")])],
            ),
            sample(
                "Ordinary",
                "adjective-noun",
                1,
                vec![word("ordinary", &[(WordList::Adjectives, "ordinary")])],
            ),
        ];
        let text = GeneratorStats::new(&samples).render("t");
        assert!(
            line_with(&text, "names with a content word of 10 or more letters:").ends_with("50.0%")
        );
        assert!(
            line_with(&text, "names with a content word of 4 or more syllables:")
                .ends_with("50.0%")
        );
        assert!(
            line_with(&text, "names with a content word of 10 or more letters or")
                .ends_with("100.0%")
        );
    }

    #[test]
    fn most_repeated_words_by_count_then_alphabetically() {
        let text = rendered();
        let top: Vec<&str> = text
            .lines()
            .skip_while(|line| !line.starts_with("most repeated"))
            .skip(1)
            .take_while(|line| line.starts_with(' '))
            .map(str::trim)
            .collect();
        assert_eq!(
            top,
            [
                "wolf (nouns) 3",
                "cold (adjectives) 2",
                "bear (nouns) 1",
                "dream (verbs) 1",
                "extraordinarily (adverbs) 1",
                "quiet (adjectives) 1",
                "sun (nouns) 1",
            ]
        );
    }

    #[test]
    fn the_top_list_stops_at_twenty() {
        let samples: Vec<Sample> = (b'a'..=b'z')
            .map(|c| {
                let w = format!("w{}", c as char);
                sample(
                    &w,
                    "adjective-noun",
                    1,
                    vec![word(&w, &[(WordList::Nouns, &w)])],
                )
            })
            .collect();
        let text = GeneratorStats::new(&samples).render("t");
        let top = text
            .lines()
            .skip_while(|line| !line.starts_with("most repeated"))
            .skip(1)
            .take_while(|line| line.starts_with(' '))
            .count();
        assert_eq!(top, 20);
    }

    #[test]
    fn list_use_counts_each_word_once_however_often_it_comes() {
        let text = rendered();
        let used = |list: WordList| {
            let line = line_with(&text, &format!("{} ", list.name()));
            let fields: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(fields[2], "of");
            assert_eq!(fields[3], list.len().to_string(), "{line}");
            fields[1].parse::<usize>().unwrap()
        };
        // `wolf` comes three times, `cold` twice; a compound counts both of its nouns.
        assert_eq!(used(WordList::Adjectives), 2);
        assert_eq!(used(WordList::Adverbs), 1);
        assert_eq!(used(WordList::Nouns), 3);
        assert_eq!(used(WordList::Verbs), 1);
    }

    #[test]
    fn an_included_word_outside_the_lists_is_counted_but_uses_no_list() {
        let custom = ContentWord {
            text: "zorp".to_owned(),
            lemmas: vec![Lemma {
                list: None,
                word: "zorp".to_owned(),
            }],
            on_theme: false,
        };
        let samples = vec![sample("Zorp Wolves", "adjective-nouns", 2, vec![custom])];
        let text = GeneratorStats::new(&samples).render("t");
        assert!(text.contains("zorp (not listed) 1"), "{text}");
        assert!(line_with(&text, "nouns ").contains(" 0 of "));
    }

    #[test]
    fn each_theme_shows_the_share_of_its_names_with_no_word_of_it() {
        let sea = Theme::all().find(|t| t.as_str() == "sea").unwrap();
        let wolves = || word("wolves", &[(WordList::Nouns, "wolf")]);
        let on = || ContentWord {
            on_theme: true,
            ..word("harbors", &[(WordList::Nouns, "harbor")])
        };
        let themed = |name: &str, content: Vec<ContentWord>| Sample {
            theme: Some(sea),
            ..sample(name, "adjective-nouns", 2, content)
        };
        let samples = vec![
            themed("Wolves", vec![wolves()]),
            themed("Harbors", vec![on()]),
            themed("Wolves and Harbors", vec![wolves(), on()]),
            themed("Harbors Again", vec![on()]),
        ];
        let text = GeneratorStats::new(&samples).render("t");
        assert!(
            line_with(&text, "sea ").ends_with("no theme word  25.0%"),
            "{text}"
        );
        assert!(line_with(&text, "night ").ends_with("no theme word   0.0%"));
    }

    #[test]
    fn no_names_gives_zeros_not_a_division_by_zero() {
        let text = GeneratorStats::new(&[]).render("t");
        assert!(line_with(&text, "names:").ends_with(" 0"));
        assert!(line_with(&text, "words per name:").ends_with("0.00"));
        assert!(line_with(&text, "score per name:").ends_with("0.00"));
        assert!(line_with(&text, "letters per content word:").ends_with("0.00"));
    }

    #[test]
    fn the_output_has_the_title_and_the_definition_and_is_stable() {
        let text = rendered();
        assert_eq!(text.lines().next(), Some("title"));
        assert!(text.contains(CONTENT_WORD_DEFINITION));
        assert_eq!(text, rendered());
    }

    #[test]
    fn samples_from_real_names_carry_pattern_and_content_words() {
        let generated = crate::generate_with(&crate::GenerateOptions {
            seed: 3,
            pattern: Some(PatternId::parse("the-adjective-nouns").unwrap()),
            ..crate::GenerateOptions::default()
        })
        .unwrap();
        let sample = Sample::from(&generated);
        assert_eq!(sample.pattern.as_str(), "the-adjective-nouns");
        assert_eq!(sample.words, 3);
        assert_eq!(
            sample.content.len(),
            2,
            "The is a frame word: {}",
            sample.name
        );
        assert_eq!(sample.content[0].lemmas[0].list, Some(WordList::Adjectives));
        assert_eq!(sample.content[1].lemmas[0].list, Some(WordList::Nouns));
    }
}
