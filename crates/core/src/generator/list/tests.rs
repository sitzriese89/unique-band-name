//! Tests of the list of names (SPEC §6.5, ADR-50).

use std::collections::{HashMap, HashSet};

use proptest::prelude::*;

use super::super::ideas::table;
use super::super::names::forms_of;
use super::*;
use crate::generator::{IdeaId, IncludedWord, Level, ideas};

fn options(seed: u64) -> GenerateOptions {
    GenerateOptions {
        seed,
        ..GenerateOptions::default()
    }
}

fn list(options: &GenerateOptions, count: usize) -> Vec<GeneratedName> {
    generate_list(options, count).unwrap_or_else(|e| panic!("{options:?}: {e}"))
}

fn texts(names: &[GeneratedName]) -> Vec<String> {
    names.iter().map(|n| n.name().as_str().to_owned()).collect()
}

/// The options of every kind: none, each idea, each level, a word of the lists and one that is
/// not.
fn every_kind() -> Vec<GenerateOptions> {
    let ideas = (0..table().len()).map(|i| GenerateOptions {
        idea: Some(IdeaId(i)),
        ..options(0)
    });
    let levels = Level::ALL.map(|level| GenerateOptions {
        level: Some(level),
        ..options(0)
    });
    let words = ["wolf", "dust", "burn", "zephyrine"].map(|word| GenerateOptions {
        word: Some(IncludedWord::parse(word).unwrap()),
        ..options(0)
    });
    [options(0)]
        .into_iter()
        .chain(ideas)
        .chain(levels)
        .chain(words)
        .collect()
}

/// `Wolf's` → `wolf`.
fn bare(word: &str) -> String {
    let lower = word.to_lowercase();
    lower.strip_suffix("'s").unwrap_or(&lower).to_owned()
}

/// Whether two words (bare) are one: the same, two forms of a listed word, or one with a regular
/// ending on the other.
fn same(a: &str, b: &str) -> bool {
    let ends = |a: &str, b: &str| {
        a.len() >= 3
            && (["s", "es", "d", "ed", "ing"]
                .iter()
                .any(|ending| format!("{a}{ending}") == b)
                || a.strip_suffix('e').is_some_and(|a| format!("{a}ing") == b))
    };
    a == b || forms_of(a).contains(&b) || ends(a, b) || ends(b, a)
}

/// The words of three letters that don't count in a whole name.
const FUNCTION: [&str; 14] = [
    "the", "you", "for", "and", "all", "was", "who", "not", "has", "let", "out", "too", "its",
    "but",
];

/// The words a name may not share with another: its content words, or for a whole name every
/// word of three letters or more but a function word; without the word to include.
fn own_words(name: &GeneratedName) -> Vec<String> {
    let words: Vec<String> = if name.content_words().is_empty() {
        name.words()
            .iter()
            .map(|w| bare(&w.text))
            .filter(|w| w.len() >= 3 && !FUNCTION.contains(&w.as_str()))
            .collect()
    } else {
        name.content_words().to_vec()
    };
    let included: Vec<String> = name
        .words()
        .iter()
        .filter(|w| w.included)
        .map(|w| bare(&w.text))
        .collect();
    words
        .into_iter()
        .filter(|w| !included.iter().any(|i| same(i, w)))
        .collect()
}

#[test]
fn no_list_repeats_a_name_or_a_word() {
    for mut options in every_kind() {
        for seed in 0..100 {
            options.seed = seed;
            let names = list(&options, 20);
            let mut seen = HashSet::new();
            let mut used: Vec<String> = Vec::new();
            for name in &names {
                let text = name.name().as_str().to_lowercase();
                assert!(seen.insert(text), "{:?}", texts(&names));
                let words = own_words(name);
                assert!(
                    !words.iter().any(|w| used.iter().any(|u| same(u, w))),
                    "{options:?}: {:?}",
                    texts(&names)
                );
                used.extend(words);
            }
        }
    }
}

#[test]
fn no_two_names_of_a_list_share_a_three_letter_word() {
    for seed in 0..1_000 {
        let names = list(&options(seed), 20);
        let mut seen = HashSet::new();
        for name in &names {
            let short: HashSet<String> = own_words(name)
                .into_iter()
                .filter(|w| w.len() == 3)
                .collect();
            for word in short {
                assert!(seen.insert(word.clone()), "{word}: {:?}", texts(&names));
            }
        }
    }
}

/// A template comes a second time only when no other template of its idea has a name left that
/// the list allows. What is free at the end was free at every draw, so at the end no such
/// template may have been used two times fewer than another. A text that two templates can make
/// counts for neither when the most is taken, and for both when the least is.
#[test]
fn a_list_uses_every_template_of_an_idea_before_one_again() {
    for include in [None, Some("wolf"), Some("zephyrine")] {
        let mut options = GenerateOptions {
            word: include.map(|w| IncludedWord::parse(w).unwrap()),
            ..options(0)
        };
        let offers = offers(&options).unwrap();
        for seed in 0..100 {
            options.seed = seed;
            let names = list(&options, 20);
            let mut used = Used::default();
            names.iter().for_each(|name| used.add(name.words()));
            for offer in &offers {
                let of_idea: Vec<&GeneratedName> =
                    names.iter().filter(|n| n.idea().0 == offer.idea).collect();
                let makes: Vec<HashSet<String>> = offer
                    .templates
                    .iter()
                    .map(|(_, entries)| entries.iter().map(Entry::text).collect())
                    .collect();
                let uses = |template: usize, only: bool| {
                    of_idea
                        .iter()
                        .map(|n| n.name().as_str())
                        .filter(|text| makes[template].contains(*text))
                        .filter(|text| {
                            !only || makes.iter().filter(|m| m.contains(*text)).count() == 1
                        })
                        .count()
                };
                let most = (0..makes.len()).map(|t| uses(t, true)).max().unwrap_or(0);
                for (template, (_, entries)) in offer.templates.iter().enumerate() {
                    if entries.iter().any(|e| used.allows(&e.words)) {
                        assert!(
                            uses(template, false) + 1 >= most,
                            "seed {seed}: {:?}",
                            texts(&names)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn an_idea_of_one_template_fills_the_list() {
    for (idea, count) in [("clash", 12), ("state-falling-apart", 20)] {
        for seed in 0..100 {
            let chosen = GenerateOptions {
                idea: Some(IdeaId::parse(idea).unwrap()),
                ..options(seed)
            };
            assert_eq!(list(&chosen, count).len(), count, "{idea}");
        }
    }
}

/// Pairs from the words of the ideas, most of which the word lists lack in one form.
#[test]
fn two_forms_of_a_word_are_one() {
    let shares = |a: &str, b: &str| {
        let b = forms(b);
        forms(a).iter().any(|form| b.contains(form))
    };
    for (a, b) in [
        ("wolf", "wolves"),
        ("king", "kings"),
        ("road", "roads"),
        ("drown", "drowned"),
        ("burn", "burned"),
        ("fall", "fell"),
        ("ash", "ashes"),
        ("live", "living"),
        ("rain", "rains"),
    ] {
        assert!(shares(a, b), "{a} {b}");
    }
    for (a, b) in [("star", "stay"), ("gold", "golden"), ("rest", "red")] {
        assert!(!shares(a, b), "{a} {b}");
    }
}

#[test]
fn every_name_of_a_list_fits_the_options() {
    for mut options in every_kind() {
        for seed in 0..50 {
            options.seed = seed;
            let names = list(&options, 20);
            assert!((1..=20).contains(&names.len()), "{options:?}");
            for name in names {
                assert!(options.idea.is_none_or(|idea| name.idea() == idea));
                assert!(options.level.is_none_or(|level| name.level() == level));
                let words: Vec<&str> = name.words().iter().map(|w| w.text.as_str()).collect();
                assert_eq!(words.join(" "), name.name().as_str());
                let included = name.words().iter().filter(|w| w.included).count();
                assert_eq!(included, usize::from(options.word.is_some()));
            }
        }
    }
}

#[test]
fn the_same_seed_and_options_give_the_same_list() {
    for mut options in every_kind() {
        options.seed = 7;
        assert_eq!(texts(&list(&options, 20)), texts(&list(&options, 20)));
    }
    assert_ne!(texts(&list(&options(1), 20)), texts(&list(&options(2), 20)));
}

/// Every idea has its weight's share of a list, rounded down or up, and over many lists its
/// weight.
#[test]
fn a_list_is_shared_out_by_the_weights() {
    const SEEDS: u64 = 1_000;
    let mut totals: HashMap<&str, u64> = HashMap::new();
    for seed in 0..SEEDS {
        let names = list(&options(seed), 20);
        assert_eq!(names.len(), 20, "seed {seed}");
        for info in ideas() {
            let weight = IdeaId::parse(info.id).unwrap().weight();
            let count = names
                .iter()
                .filter(|n| n.idea().as_str() == info.id)
                .count() as u64;
            assert!(
                (20 * weight / 100..=(20 * weight).div_ceil(100)).contains(&count),
                "seed {seed}: {count} of {}",
                info.id
            );
            *totals.entry(info.id).or_default() += count;
        }
    }
    for info in ideas() {
        let weight = IdeaId::parse(info.id).unwrap().weight();
        // In hundredths of a name.
        let mean = totals[info.id] * 100 / SEEDS;
        assert!(mean.abs_diff(20 * weight) <= 5, "{}: {mean}", info.id);
    }
}

#[test]
fn the_ideas_of_a_list_are_in_a_shuffled_order() {
    let firsts: HashSet<&str> = (0..50)
        .map(|seed| list(&options(seed), 20)[0].idea().as_str())
        .collect();
    assert!(firsts.len() > 2, "{firsts:?}");
}

/// An unfinished scene has about eight different verbs: the list is shorter than asked for.
#[test]
fn an_idea_that_runs_out_gives_a_shorter_list() {
    for seed in 0..100 {
        let names = list(
            &GenerateOptions {
                idea: Some(IdeaId::parse("unfinished-scene").unwrap()),
                ..options(seed)
            },
            20,
        );
        assert!((6..=8).contains(&names.len()), "{:?}", texts(&names));
    }
}

/// In a list of 600 an unfinished scene would have 12 names: the rest go to other ideas. It gets
/// fewer than alone, as whole names and the small story have some of its verbs.
#[test]
fn the_places_of_an_idea_that_runs_out_go_to_the_others() {
    for seed in 0..20 {
        let names = list(&options(seed), 600);
        assert_eq!(names.len(), 600);
        let scenes = names
            .iter()
            .filter(|n| n.idea().as_str() == "unfinished-scene")
            .count();
        assert!((4..=8).contains(&scenes), "{scenes}");
    }
}

/// ADR-32: a list is refused exactly when `check` refuses the options, for every seed, and
/// otherwise has a name.
#[test]
fn a_list_is_refused_as_check_refuses() {
    let words = [
        None,
        Some("wolf"),
        Some("hollow"),
        Some("burn"),
        Some("a"),
        Some("soil"),
        Some("Cross"),
        Some("jews"),
    ];
    let levels = [None].into_iter().chain(Level::ALL.map(Some));
    let ideas: Vec<Option<IdeaId>> = [None]
        .into_iter()
        .chain((0..table().len()).map(|i| Some(IdeaId(i))))
        .collect();
    for include in words {
        for level in levels.clone() {
            for &idea in &ideas {
                let mut options = GenerateOptions {
                    word: include.map(|w| IncludedWord::parse(w).unwrap()),
                    idea,
                    level,
                    ..options(0)
                };
                let checked = options.check();
                for seed in [0, 1, u64::MAX] {
                    options.seed = seed;
                    let result = generate_list(&options, 1).map(|names| names.len());
                    assert_eq!(result, checked.map(|()| 1), "{options:?}");
                }
            }
        }
    }
}

#[test]
fn a_list_leaves_out_the_avoided_ideas() {
    let avoided = GenerateOptions {
        avoid: vec![IdeaId(0)],
        ..options(3)
    };
    assert!(list(&avoided, 20).iter().all(|n| n.idea() != IdeaId(0)));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_options_give_a_list_or_a_refusal(
        seed in any::<u64>(),
        include in "\\PL{1,20}|wolf|Dust|a",
        idea in proptest::option::of(0..ideas().len()),
        level in proptest::option::of(0..4_usize),
        count in 1..=20_usize,
    ) {
        let options = GenerateOptions {
            seed,
            word: IncludedWord::parse(&include).ok(),
            idea: idea.map(IdeaId),
            level: level.map(|i| Level::ALL[i]),
            avoid: vec![],
        };
        match generate_list(&options, count) {
            Ok(names) => {
                prop_assert_eq!(options.check(), Ok(()));
                prop_assert!((1..=count).contains(&names.len()));
            }
            Err(error) => prop_assert_eq!(options.check(), Err(error)),
        }
    }
}

/// A list never has a verb of the small story in two forms ("The Night We Fell", "Robots Can't
/// Fall"), the irregular ones too.
#[test]
fn no_list_has_a_verb_in_two_forms() {
    let index = IdeaId::parse("small-story").unwrap().0;
    let idea = &table()[index];
    let [plain, past] = &idea.lists[..] else {
        panic!("a plain and a past list");
    };
    assert_eq!(plain.words.len(), past.words.len());
    for (a, b) in plain.words.iter().zip(&past.words) {
        let one = |word: &str| forms(&word.to_lowercase());
        let b_forms = one(b.text);
        assert!(
            one(a.text).iter().any(|form| b_forms.contains(form)),
            "{} {}",
            a.text,
            b.text
        );
    }
    let chosen = GenerateOptions {
        idea: Some(IdeaId(index)),
        ..options(0)
    };
    for seed in 0..500 {
        for options in [
            options(seed),
            GenerateOptions {
                seed,
                ..chosen.clone()
            },
        ] {
            let names = list(&options, 20);
            let words: Vec<String> = names
                .iter()
                .flat_map(|n| n.content_words().to_vec())
                .collect();
            for (a, b) in plain.words.iter().zip(&past.words) {
                let count = |word: &str| {
                    let word = word.to_lowercase();
                    words.iter().filter(|w| **w == word).count()
                };
                assert!(count(a.text) + count(b.text) <= 1, "{:?}", texts(&names));
            }
        }
    }
}
