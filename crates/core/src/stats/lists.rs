//! Numbers about the lists of names, as a visitor sees them (SPEC §6.5, M13.2): how many names
//! come back, how many ideas a list has and what the invented words look like. The lists are
//! those of [`generate_list`], the one the site's list comes from, with fixed seeds, so the same
//! ideas and words give the same numbers on any machine.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

use super::{Sample, percent};
use crate::generator::{GenerateError, GenerateOptions, GeneratedName, generate_list};

/// How many visitors are counted.
pub const LIST_VISITORS: u64 = 300;
/// How many lists each visitor loads.
const LISTS_PER_VISITOR: u64 = 15;
/// The names a list is asked for: as many as the site's has (SPEC §7.6).
const NAMES_PER_LIST: usize = 20;
/// The lists whose names are compared with those of the visitor's earlier lists, from 1.
const REPORTED_LISTS: [usize; 4] = [2, 5, 10, 15];

/// The lists of visitor number `visitor`, in the order they are loaded. `options.seed` is not
/// used: list `n` (from 0) of visitor `v` has the seed `v * 15 + n`, so no two
/// lists of any visitor share a seed.
pub fn visitor_lists(
    options: &GenerateOptions,
    visitor: u64,
) -> Result<Vec<Vec<GeneratedName>>, GenerateError> {
    (0..LISTS_PER_VISITOR)
        .map(|list| {
            let seed = visitor * LISTS_PER_VISITOR + list;
            let options = GenerateOptions {
                seed,
                ..options.clone()
            };
            generate_list(&options, NAMES_PER_LIST)
        })
        .collect()
}

/// Names of one kind of list that the visitor had seen before, of all of them.
#[derive(Debug, Default, Clone, Copy)]
struct Seen {
    seen: usize,
    of: usize,
}

impl Seen {
    fn add(&mut self, seen: bool) {
        self.seen += usize::from(seen);
        self.of += 1;
    }

    fn cell(self) -> String {
        let share = percent(self.seen, self.of);
        let counts = format!("({} of {})", self.seen, self.of);
        format!("{share:>5.1}%  {counts:<14}")
    }
}

/// The counts over the lists of a number of visitors.
#[derive(Debug, Default)]
pub struct ListStats {
    visitors: usize,
    lists: usize,
    names: usize,
    /// The ideas of each list, summed.
    ideas_in_lists: usize,
    /// The names of each list's most common idea, summed.
    most_common: usize,
    /// Names per idea id, over all lists.
    ideas: BTreeMap<&'static str, usize>,
    /// Per list of [`REPORTED_LISTS`]: in all names, and in those that are no invented word.
    seen: [(Seen, Seen); REPORTED_LISTS.len()],
    /// Invented words per number of letters.
    lengths: BTreeMap<usize, usize>,
    /// How often each letter comes up in the invented words.
    letters: BTreeMap<char, usize>,
}

impl ListStats {
    /// Counts one visitor: their lists, in the order they were loaded.
    pub fn add_visitor(&mut self, lists: &[Vec<Sample>]) {
        self.visitors += 1;
        let mut had: HashSet<&str> = HashSet::new();
        for (at, list) in lists.iter().enumerate() {
            let reported = REPORTED_LISTS.iter().position(|&n| n == at + 1);
            let mut ideas: BTreeMap<&'static str, usize> = BTreeMap::new();
            for sample in list {
                let invented = sample.idea.is_invented();
                if let Some(row) = reported {
                    let seen = had.contains(sample.name.as_str());
                    let (all, real) = &mut self.seen[row];
                    all.add(seen);
                    if !invented {
                        real.add(seen);
                    }
                }
                if invented {
                    self.add_invented(&sample.name);
                }
                *ideas.entry(sample.idea.as_str()).or_default() += 1;
            }
            // Only now: a list is compared with the ones before it, not with itself.
            had.extend(list.iter().map(|sample| sample.name.as_str()));
            self.lists += 1;
            self.names += list.len();
            self.ideas_in_lists += ideas.len();
            self.most_common += ideas.values().copied().max().unwrap_or(0);
            for (id, count) in ideas {
                *self.ideas.entry(id).or_default() += count;
            }
        }
    }

    fn add_invented(&mut self, word: &str) {
        *self.lengths.entry(word.chars().count()).or_default() += 1;
        for letter in word.chars().flat_map(char::to_lowercase) {
            *self.letters.entry(letter).or_default() += 1;
        }
    }

    /// The report: what is counted, then one number per line, so two reports can be diffed.
    pub fn render(&self) -> String {
        let mut out = format!(
            "Lists, as a visitor sees them: {} visitors, each with {LISTS_PER_VISITOR} lists of \
             up to {NAMES_PER_LIST} names (generate_list).\n\
             Visitor v, from 0, loads the seeds {LISTS_PER_VISITOR}v to \
             {LISTS_PER_VISITOR}v+{}, in this order.\n\n",
            self.visitors,
            LISTS_PER_VISITOR - 1
        );
        let _ = writeln!(out, "lists: {}", self.lists);
        let _ = writeln!(out, "names: {}", self.names);
        let per_list = |total: usize| total as f64 / self.lists.max(1) as f64;
        let _ = writeln!(out, "names per list: {:.2}", per_list(self.names));

        out.push_str(
            "\nnames seen before: of the names in that list, over all visitors, the share that an\n\
             earlier list of the same visitor had, written the same. First all names, then the\n\
             names that are not an invented word.\n",
        );
        for (number, (all, real)) in REPORTED_LISTS.iter().zip(&self.seen) {
            let row = format!("  list {number:>2}:  {}  {}", all.cell(), real.cell());
            let _ = writeln!(out, "{}", row.trim_end());
        }

        out.push_str(
            "\nthe ideas of a list: how many different ones it has, on average, and the share of the\n\
             names that are of the idea their list has most of.\n",
        );
        let _ = writeln!(out, "ideas per list: {:.2}", per_list(self.ideas_in_lists));
        let _ = writeln!(
            out,
            "names of a list's most common idea: {:.1}%",
            percent(self.most_common, self.names)
        );
        out.push_str("ideas over all lists (names, share of names):\n");
        let table = crate::ideas();
        let width = table.iter().map(|info| info.id.len()).max().unwrap_or(0);
        for info in &table {
            let count = self.ideas.get(info.id).copied().unwrap_or(0);
            let share = percent(count, self.names);
            let _ = writeln!(out, "  {:<width$}  {count:>6}  {share:>5.1}%", info.id);
        }

        let words: usize = self.lengths.values().sum();
        out.push_str(
            "\nthe invented words in these lists (the names of the invented-word idea), each counted\n\
             as often as a list has it:\n",
        );
        let _ = writeln!(out, "invented words: {words}");
        for (length, &count) in &self.lengths {
            let share = percent(count, words);
            let _ = writeln!(out, "  {length} letters: {share:>5.1}%  ({count})");
        }
        out.push_str("letters (share of all their letters):\n");
        let all: usize = self.letters.values().sum();
        // a to z even when absent, and whatever else comes up.
        let mut letters: BTreeMap<char, usize> = ('a'..='z').map(|c| (c, 0)).collect();
        letters.extend(&self.letters);
        for (letter, count) in letters {
            let share = percent(count, all);
            let _ = writeln!(out, "  {letter}  {share:>5.1}%  ({count})");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::generator::IdeaId;

    /// A name of an idea; its content words are its words.
    fn sample(name: &str, idea: &str) -> Sample {
        Sample {
            name: name.to_owned(),
            idea: IdeaId::parse(idea).unwrap(),
            words: name.split(' ').count(),
            content: name.split(' ').map(str::to_lowercase).collect(),
        }
    }

    fn clash(name: &str) -> Sample {
        sample(name, "clash")
    }

    fn invented(name: &str) -> Sample {
        sample(name, "invented-word")
    }

    fn rendered(visitors: &[Vec<Vec<Sample>>]) -> String {
        let mut stats = ListStats::default();
        for lists in visitors {
            stats.add_visitor(lists);
        }
        stats.render()
    }

    /// The line that starts with `start`, its spaces squeezed.
    fn line(text: &str, start: &str) -> String {
        text.lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .find(|line| line.starts_with(start))
            .unwrap_or_else(|| panic!("no line starting {start:?} in\n{text}"))
    }

    /// Two visitors. The first has five lists: the second repeats one of its two names, the
    /// fifth repeats a name of the first list and one of the third. The other visitor has the
    /// same names, which are new to them.
    fn two_visitors() -> Vec<Vec<Vec<Sample>>> {
        let first = vec![
            vec![clash("Pale Rust"), invented("Moitu")],
            vec![clash("Pale Rust"), invented("Orpazu")],
            vec![clash("Cold Iron"), clash("Soft Stone")],
            vec![clash("Warm Snow")],
            vec![clash("Cold Iron"), invented("Moitu"), invented("Zaffie")],
        ];
        let second = vec![
            vec![clash("Warm Snow")],
            vec![clash("Pale Rust"), invented("Moitu")],
        ];
        vec![first, second]
    }

    #[test]
    fn a_name_is_seen_when_an_earlier_list_of_the_same_visitor_had_it() {
        let text = rendered(&two_visitors());
        // List 2: "Pale Rust" of the first visitor, of 4 names; of the 2 that are not invented.
        assert_eq!(
            line(&text, "list 2:"),
            "list 2: 25.0% (1 of 4) 50.0% (1 of 2)"
        );
        // List 5: "Cold Iron" and "Moitu", of 3 names.
        assert_eq!(
            line(&text, "list 5:"),
            "list 5: 66.7% (2 of 3) 100.0% (1 of 1)"
        );
        // Nobody loaded a tenth list.
        assert_eq!(
            line(&text, "list 10:"),
            "list 10: 0.0% (0 of 0) 0.0% (0 of 0)"
        );
        assert!(line(&text, "list 15:").starts_with("list 15: 0.0%"));
    }

    #[test]
    fn names_and_ideas_of_a_list() {
        let text = rendered(&two_visitors());
        assert_eq!(line(&text, "lists:"), "lists: 7");
        assert_eq!(line(&text, "names:"), "names: 13");
        assert_eq!(line(&text, "names per list:"), "names per list: 1.86");
        // 2, 2, 1, 1, 2, 1 and 2 ideas.
        assert_eq!(line(&text, "ideas per list:"), "ideas per list: 1.57");
        // The most common idea of each list: 1, 1, 2, 1, 2 (two invented), 1 and 1 of 13 names.
        assert_eq!(
            line(&text, "names of a list's most common idea:"),
            "names of a list's most common idea: 69.2%"
        );
        assert_eq!(line(&text, "clash "), "clash 8 61.5%");
        assert_eq!(line(&text, "invented-word "), "invented-word 5 38.5%");
        assert_eq!(line(&text, "world "), "world 0 0.0%");
    }

    #[test]
    fn lengths_and_letters_of_the_invented_words() {
        let text = rendered(&two_visitors());
        // Moitu, Orpazu, Moitu, Zaffie and Moitu; the clash names don't count.
        assert_eq!(line(&text, "invented words:"), "invented words: 5");
        assert_eq!(line(&text, "5 letters:"), "5 letters: 60.0% (3)");
        assert_eq!(line(&text, "6 letters:"), "6 letters: 40.0% (2)");
        // 27 letters: f twice, o four times, z twice (one of them a capital).
        assert_eq!(line(&text, "f "), "f 7.4% (2)");
        assert_eq!(line(&text, "o "), "o 14.8% (4)");
        assert_eq!(line(&text, "z "), "z 7.4% (2)");
        assert_eq!(line(&text, "w "), "w 0.0% (0)");
    }

    #[test]
    fn no_visitors_gives_zeros_not_a_division_by_zero() {
        let text = rendered(&[]);
        assert_eq!(line(&text, "names per list:"), "names per list: 0.00");
        assert_eq!(line(&text, "invented words:"), "invented words: 0");
        assert!(!text.contains("NaN"), "{text}");
    }

    #[test]
    fn a_visitor_loads_the_sites_lists_with_seeds_of_their_own() {
        let options = GenerateOptions {
            // Not used: the seeds come from the visitor's number.
            seed: 99,
            ..GenerateOptions::default()
        };
        let texts = |names: &[GeneratedName]| -> Vec<String> {
            names.iter().map(|n| n.name().as_str().to_owned()).collect()
        };
        let lists = visitor_lists(&options, 2).unwrap();
        assert_eq!(lists.len(), 15);
        for (list, names) in (0..).zip(&lists) {
            let seed = 2 * 15 + list;
            let expected = generate_list(
                &GenerateOptions {
                    seed,
                    ..options.clone()
                },
                20,
            );
            assert_eq!(texts(names), texts(&expected.unwrap()), "list {list}");
        }
    }

    proptest! {
        /// Visitors don't see each other's lists, so their order changes nothing, and a list
        /// loaded again is all seen.
        #[test]
        fn visitors_are_counted_apart(
            names in prop::collection::vec(
                prop::collection::vec(prop::collection::hash_set("[a-e]{2}", 1..5), 2),
                1..5,
            ),
        ) {
            let visitors: Vec<Vec<Vec<Sample>>> = names
                .iter()
                .map(|lists| {
                    lists.iter().map(|list| list.iter().map(|n| clash(n)).collect()).collect()
                })
                .collect();
            let mut reversed = visitors.clone();
            reversed.reverse();
            prop_assert_eq!(rendered(&visitors), rendered(&reversed));

            let again: Vec<Vec<Vec<Sample>>> = visitors
                .iter()
                .map(|lists| vec![lists[0].clone(), lists[0].clone()])
                .collect();
            prop_assert!(line(&rendered(&again), "list 2:").starts_with("list 2: 100.0%"));
        }
    }
}
