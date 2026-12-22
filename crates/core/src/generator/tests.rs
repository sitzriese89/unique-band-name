//! Tests of the flow from the options to a name.

use crate::generator::test_util::*;

// Generation.

#[test]
fn the_same_seed_gives_the_same_name() {
    for seed in [0, 1, 42, u64::MAX] {
        assert_eq!(generate_name(seed), generate_name(seed));
    }
}

#[test]
fn known_seeds_give_pinned_names() {
    // Pins the PRNG, the pattern table and the lists together: a change to any of them
    // changes these names, and should be deliberate.
    let names: Vec<String> = (0..5)
        .map(|s| generate_name(s).as_str().to_owned())
        .collect();
    assert_eq!(names, PINNED);
}

// Repinned by M8.4: every candidate draws a theme and prefers its words (ADR-41), and by M8.8
// (ADR-42): the share of a theme in a slot, the cap, and the lists of the themes, and by M8.5
// (ADR-43): eight more patterns, and the weights of the others.
// Repinned by M10.3 (ADR-46): only the words of the hand-written lists are drawn.
const PINNED: [&str; 5] = [
    "Liquid as Pewter",
    "Owls Roamed the Glen",
    "The Slope Breakers",
    "No Moons",
    "Mermaids in Dust",
];

#[test]
fn ten_thousand_seeds_give_valid_and_mostly_different_names() {
    let mut distinct = HashSet::new();
    for seed in 0..10_000 {
        let name = generate_name(seed);
        // `BandName` is valid by construction; parsing the text again checks that the
        // name round-trips and keeps a non-empty key.
        let reparsed = BandName::parse(name.as_str())
            .unwrap_or_else(|e| panic!("seed {seed}: {:?} is invalid: {e}", name.as_str()));
        assert_eq!(reparsed, name);
        assert!(!name.normalized().key().is_empty());
        distinct.insert(name.as_str().to_owned());
    }
    // Small pools are drawn less (ADR-36), so a name rarely comes up twice (M8.1).
    assert!(
        distinct.len() >= 9_000,
        "{} distinct names in 10,000",
        distinct.len()
    );
}

// Patterns to avoid (M8.1, ADR-36).

fn avoiding(seed: u64, avoid: &[usize]) -> GenerateOptions {
    GenerateOptions {
        avoid: avoid.iter().map(|&p| PatternId(p)).collect(),
        ..options(seed, None)
    }
}

#[test]
fn an_avoided_pattern_is_never_drawn() {
    let avoid = [0, 1, 2, 3, 12, 20];
    for seed in 0..3_000 {
        let generated = generate_with(&avoiding(seed, &avoid));
        assert!(
            !avoid.contains(&generated.pattern().0),
            "seed {seed}: {}",
            generated.pattern().as_str()
        );
    }
}

#[test]
fn avoiding_every_pattern_but_one_always_draws_that_one() {
    let avoid: Vec<usize> = (0..table().len()).filter(|&p| p != 8).collect();
    for seed in 0..50 {
        let generated = generate_with(&avoiding(seed, &avoid));
        assert_eq!(generated.pattern().as_str(), "compound");
    }
}

#[test]
fn avoiding_every_pattern_changes_nothing() {
    let all: Vec<usize> = (0..table().len()).collect();
    for seed in 0..50 {
        assert_eq!(
            generate_with(&avoiding(seed, &all)).name(),
            generate_with(&options(seed, None)).name()
        );
    }
}

#[test]
fn avoiding_nothing_changes_nothing_and_a_chosen_pattern_beats_avoiding() {
    for seed in 0..50 {
        assert_eq!(
            generate_with(&avoiding(seed, &[])).name(),
            generate_with(&options(seed, None)).name()
        );
        let chosen = GenerateOptions {
            pattern: Some(PatternId(3)),
            ..avoiding(seed, &[3])
        };
        assert_eq!(generate_with(&chosen).pattern().as_str(), "nouns-of-mass");
    }
}

#[test]
fn avoiding_works_with_a_word_and_never_picks_a_pattern_that_cannot_take_it() {
    let word = Some("wolf");
    for seed in 0..300 {
        let generated = generate_with(&GenerateOptions {
            avoid: vec![PatternId(0), PatternId(1), PatternId(3)],
            ..options(seed, word)
        });
        assert!(![0, 1, 3].contains(&generated.pattern().0), "seed {seed}");
        assert!(
            generated.words().iter().any(|w| w.included),
            "seed {seed}: {}",
            generated.name().as_str()
        );
    }
}

proptest! {
    #[test]
    fn any_seed_gives_a_valid_deterministic_name(seed in any::<u64>()) {
        let name = generate_name(seed);
        prop_assert_eq!(&name, &generate_name(seed));
        prop_assert_eq!(BandName::parse(name.as_str()), Ok(name.clone()));
        prop_assert!(!name.normalized().key().is_empty());
    }
}

/// Options with the default number of candidates.
fn best_of(seed: u64, word: Option<&str>) -> GenerateOptions {
    GenerateOptions {
        candidates: None,
        ..options(seed, word)
    }
}

#[test]
fn the_default_options_give_the_plain_names() {
    for seed in 0..200 {
        let name = generate_with(&best_of(seed, None));
        assert_eq!(name.name(), &generate_name(seed));
        assert!(name.words().iter().all(|w| !w.included));
    }
}

#[test]
fn options_are_deterministic() {
    for seed in 0..100 {
        for word in [None, Some("wolf"), Some("Zephyrine")] {
            let a = generate_with(&options(seed, word));
            let b = generate_with(&options(seed, word));
            assert_eq!(a.name(), b.name());
            assert_eq!(a.words(), b.words());
        }
    }
    // A word in one form fits a few shapes, with one or two other words to draw, so there
    // are hundreds of names rather than thousands.
    let names: HashSet<String> = (0..1_000)
        .map(|seed| {
            let name = generate_with(&options(seed, Some("wolf")));
            name.into_name().as_str().to_owned()
        })
        .collect();
    assert!(names.len() >= 500, "{} wolf names", names.len());
}

#[test]
fn the_fallback_always_fits() {
    let lexicon = lexicon();
    for word in [None, Some("wolf"), Some("Zephyrine")] {
        for seed in 0..200 {
            let options = options(seed, word);
            let generated = fallback(&options, lexicon, &mut SplitMix64(seed));
            let text = generated.text();
            assert!(BandName::parse(&text).is_ok(), "{text}");
            assert_eq!(generated.pattern, FALLBACK_PATTERN);
            let Part::Nouns(noun) = generated.parts[1] else {
                panic!("{text}")
            };
            if let Some(word) = word {
                assert!(text.starts_with(&word_case(word)), "{text}");
                assert_ne!(noun.singular, word, "{text}");
            }
        }
    }
    assert!(
        matches!(
            table()[FALLBACK_PATTERN].slots,
            [Adjective, Ns(kinds)] if *kinds == DESCRIBED
        ),
        "the fallback is <Adjective> <Nouns>"
    );
}

#[test]
fn the_fallback_respects_fit_for_listed_words() {
    let lexicon = lexicon();
    // Without a word: a random adjective and a noun that goes with it.
    for seed in 0..500 {
        let generated = fallback(&options(seed, None), lexicon, &mut SplitMix64(seed));
        let (Part::Adjective(adjective), Part::Nouns(noun)) =
            (generated.parts[0], generated.parts[1])
        else {
            panic!("{}", generated.text())
        };
        assert!(
            fits_noun(adjective.classes, noun.kinds),
            "{}",
            generated.text()
        );
    }
    // With a listed adjective as the word: its classes decide the noun.
    for word in ["loud", "holy", "rocky", "lonely"] {
        let adjective = lexicon.adjectives.iter().find(|a| a.word == word).unwrap();
        for seed in 0..200 {
            let generated = fallback(&options(seed, Some(word)), lexicon, &mut SplitMix64(seed));
            let Part::Nouns(noun) = generated.parts[1] else {
                panic!("{}", generated.text())
            };
            assert!(
                fits_noun(adjective.classes, noun.kinds),
                "{}",
                generated.text()
            );
        }
    }
}

#[test]
fn the_fallback_holds_the_limits_of_its_pattern_for_the_words_it_draws() {
    let lexicon = lexicon();
    let limits = table()[FALLBACK_PATTERN].limits;
    assert_eq!(
        limits,
        [Some(3), Some(3)],
        "the fallback is a limited pattern"
    );
    let over = |word: Option<&str>| {
        (0..300)
            .filter(|&seed| {
                let generated = fallback(&options(seed, word), lexicon, &mut SplitMix64(seed));
                generated.parts.iter().any(|part| match part {
                    Part::Adjective(adjective) => syllables(adjective.word) > 3,
                    Part::Nouns(noun) => syllables(noun.plural.unwrap()) > 3,
                    _ => false,
                })
            })
            .count()
    };
    // With a word the noun is drawn, with none the adjective too; the word itself is not.
    assert_eq!(over(None), 0);
    assert_eq!(over(Some("zephyrine")), 0);
    // A word over the limit is kept as it is.
    let generated = fallback(&options(1, Some("inveterate")), lexicon, &mut SplitMix64(1));
    assert!(
        generated.text().starts_with("Inveterate "),
        "{}",
        generated.text()
    );
}

proptest! {
    #[test]
    fn any_options_give_a_valid_name_with_the_word(
        seed in any::<u64>(),

        word in prop_oneof![
            Just(None),
            proptest::sample::select(&LISTED_WORDS[..]).prop_map(|w| Some(w.to_owned())),
            "\\p{L}{1,20}".prop_map(Some),
        ],
    ) {
        let word = word.and_then(|w| IncludedWord::parse(&w).ok());
        let options = GenerateOptions { seed, word: word.clone(), pattern: None, avoid: vec![], candidates: None, level: None };
        let name = generate_with(&options);
        prop_assert!(BandName::parse(name.name().as_str()).is_ok());
        if let Some(word) = word {
            let included = name.words().iter().find(|w| w.included);
            prop_assert!(included.is_some());
            let text = included.unwrap().text.to_lowercase();
            prop_assert!(forms_of(word.as_str()).contains(&text), "{}", text);
        }
    }
}

#[test]
fn without_a_pattern_the_names_are_those_of_before() {
    // Pins the names without a pattern: a choice of pattern (M6.4) must not move any other name.
    // Repinned by M8.2, which draws words by their score, by M8.4 (themes, ADR-41), by M8.8
    // (ADR-42), by M8.5 (ADR-43) and by M10.3 (ADR-46). With one candidate (`options`), as since M8.3 (best of N)
    // the default picks among several.
    let names = |word: Option<&str>| -> Vec<String> {
        (0..6)
            .map(|seed| {
                generate_with(&options(seed, word))
                    .name()
                    .as_str()
                    .to_owned()
            })
            .collect()
    };
    assert_eq!(
        names(None),
        [
            "Briskly Gloating",
            "Loathe the Strait",
            "The Slope Breakers",
            "Faint Star",
            "Melodious as Starlight",
            "The Droll Grizzlies",
        ]
    );
    assert_eq!(
        names(Some("wolf")),
        [
            "The Wolf Is Creepy",
            "The Ash Wolves",
            "Glossy, Sage Wolves",
            "Dank Wolf",
            "Wolf and the Recluses",
            "Willful Wolf",
        ]
    );
    assert_eq!(
        names(Some("zephyrine")),
        [
            "Furry, Zephyrine Jets",
            "The Zephyrine Bamboos",
            "Zephyrine Vampires",
            "Zephyrine Swamp",
            "The Zephyrine Chestnuts",
            "Zephyrine Grove",
        ]
    );
    assert_eq!(
        names(Some("slept")),
        [
            "Fiercely Sleeping",
            "Sleeping with Heiresses",
            "Fluently Sleeping",
            "While You Sleep",
            "Sleeping with Abbots",
            "We Slept as Sultans",
        ]
    );
}

#[test]
fn a_chosen_pattern_is_always_used() {
    for (index, id) in PATTERN_IDS.iter().enumerate() {
        for seed in 0..60 {
            let generated = try_build(&chosen(seed, None, id)).unwrap();
            assert_eq!(generated.pattern, index, "{id} seed {seed}");
        }
    }
}

#[test]
fn a_chosen_pattern_gives_the_same_name_for_the_same_seed() {
    for id in PATTERN_IDS {
        let a = crate::generator::generate_with(&chosen(7, Some("wolf"), id));
        let b = crate::generator::generate_with(&chosen(7, Some("wolf"), id));
        assert_eq!(a.map(|n| n.name().clone()), b.map(|n| n.name().clone()));
    }
}

#[test]
fn a_pattern_without_a_word_always_gives_a_name() {
    for id in PATTERN_IDS {
        assert!(chosen(0, None, id).check().is_ok(), "{id}");
    }
}

// Best of N candidates (M8.3, ADR-38).

fn candidates_for(options: &GenerateOptions) -> Vec<Generated> {
    candidates(options, &mut SplitMix64(options.seed)).expect("options that fit")
}

/// The mean score of the names of `seeds` with this many candidates, through the public path.
fn mean_score(seeds: u64, candidates: Option<usize>) -> f64 {
    let total: u64 = (0..seeds)
        .map(|seed| {
            let options = GenerateOptions {
                seed,
                candidates,
                ..GenerateOptions::default()
            };
            u64::from(generate_with(&options).score())
        })
        .sum();
    total as f64 / seeds as f64
}

#[test]
fn six_candidates_by_default_and_the_option_sets_the_number() {
    let made = |candidates| {
        candidates_for(&GenerateOptions {
            candidates,
            ..best_of(1, None)
        })
        .len()
    };
    assert_eq!(made(None), 6);
    assert_eq!(made(Some(3)), 3);
    assert_eq!(made(Some(1)), 1);
    assert_eq!(made(Some(0)), 1, "0 counts as 1");
}

#[test]
fn the_first_candidate_is_the_name_one_candidate_would_be() {
    // The candidates share the seed's stream, the first one first: best of N adds names after
    // the old one and never changes it.
    for seed in 0..200 {
        let all = candidates_for(&best_of(seed, None));
        assert_eq!(all[0].text(), generate(seed).text(), "seed {seed}");
    }
}

#[test]
fn the_name_is_one_of_the_candidates_and_the_same_every_time() {
    let words = [None, Some("wolf"), Some("sleeps"), Some("zephyrine")];
    for seed in 0..150 {
        for word in words {
            let options = best_of(seed, word);
            let texts: Vec<String> = candidates_for(&options).iter().map(|c| c.text()).collect();
            let name = generate_with(&options);
            assert!(
                texts.contains(&name.name().as_str().to_owned()),
                "seed {seed} {word:?}: {} is not in {texts:?}",
                name.name().as_str()
            );
            assert_eq!(name.name(), generate_with(&options).name());
        }
    }
}

#[test]
fn the_name_is_picked_by_weight_and_not_always_the_top() {
    // Measured over 3,000 seeds (1,500 here): the top candidate is kept in 36% (a tie counts as the top),
    // another one in 64%.
    let (mut top, mut other) = (0, 0);
    for seed in 0..1_500 {
        let all = candidates_for(&best_of(seed, None));
        let best = all.iter().map(Generated::score).max().unwrap();
        let kept = try_build(&best_of(seed, None)).unwrap();
        if kept.score() == best {
            top += 1;
        } else {
            other += 1;
        }
    }
    assert!(top > 450, "the top is kept in {top} of 1,500");
    assert!(other > 750, "another one is kept in {other} of 1,500");
}

#[test]
fn six_candidates_score_clearly_higher_than_one() {
    // Measured over 10,000 seeds: 69.2 with one candidate and 75.5 with six (ADR-38); since the
    // themes (ADR-41) 67.2 and 75.2: a theme that did not take costs a name 20 points, and
    // the pick among six removes most of those. A name that did not take costs all its points
    // since ADR-42, so the figure for one candidate is 60.1 (and for six, 75.5).
    let (one, six) = (mean_score(2_500, Some(1)), mean_score(2_500, None));
    assert!((one - 60.1).abs() < 1.5, "one candidate: {one}");
    assert!(six > one + 4.0, "one candidate {one}, six {six}");
}

#[test]
fn every_candidate_has_the_word_the_pattern_and_avoids_the_avoided() {
    let adjective_noun = PatternId::parse("adjective-noun").unwrap();
    let only_two: Vec<PatternId> = table()
        .iter()
        .enumerate()
        .filter(|&(_, p)| p.id != "nouns-of-mass" && p.id != "number-nouns")
        .map(|(index, _)| PatternId(index))
        .collect();
    let holds_word = |word: &str, all: &[Generated]| {
        assert_eq!(all.len(), 6);
        for candidate in all {
            let at = candidate.included.expect("the word is in the name");
            assert!(
                forms_of(word).contains(&candidate.word_text(at).to_lowercase()),
                "{word}: {}",
                candidate.text()
            );
        }
    };
    for seed in 0..60 {
        for word in ["wolf", "sleeps", "zephyrine"] {
            holds_word(word, &candidates_for(&best_of(seed, Some(word))));
        }
        // A chosen pattern holds for each of the six, with the word in it ("sleeps", a verb,
        // does not fit "Adjective Noun").
        for word in ["wolf", "zephyrine"] {
            let chosen = GenerateOptions {
                pattern: Some(adjective_noun),
                ..best_of(seed, Some(word))
            };
            let all = candidates_for(&chosen);
            holds_word(word, &all);
            assert!(all.iter().all(|c| c.pattern == adjective_noun.0));
        }
        // Avoided patterns are not drawn for any candidate: only these two are left.
        let avoiding = GenerateOptions {
            avoid: only_two.clone(),
            ..best_of(seed, None)
        };
        for candidate in candidates_for(&avoiding) {
            let id = table()[candidate.pattern].id;
            assert!(id == "nouns-of-mass" || id == "number-nouns", "{id}");
        }
    }
}

#[test]
fn the_witness_is_used_when_the_random_draws_all_fail() {
    let lexicon = lexicon();
    let options = options(5, Some("wolf"));
    let include = include_for(&options, lexicon);
    for index in 0..table().len() {
        if include.as_ref().unwrap().placements(index).is_empty() {
            continue;
        }
        // No random draw at all: the name is the witness, the same for every seed.
        let a = in_pattern(index, include.as_ref(), lexicon, &mut SplitMix64(1), 0).unwrap();
        let b = in_pattern(index, include.as_ref(), lexicon, &mut SplitMix64(2), 0).unwrap();
        assert_eq!(a.text(), b.text());
        assert_eq!(a.pattern, index);
        assert!(forms_of("wolf").contains(&a.word_text(a.included.unwrap()).to_lowercase()));
    }
}

proptest! {
    #[test]
    fn a_drawn_pattern_is_never_an_avoided_one_unless_all_are_avoided(
        seed in any::<u64>(),
        avoid in proptest::collection::vec(0..table().len(), 0..table().len()),
    ) {
        let all_avoided = (0..table().len()).all(|p| avoid.contains(&p));
        let generated = generate_with(&GenerateOptions {
            avoid: avoid.iter().map(|&p| PatternId(p)).collect(),
            ..GenerateOptions { seed, ..GenerateOptions::default() }
        });
        prop_assert!(all_avoided || !avoid.contains(&generated.pattern().0));
        prop_assert!(BandName::parse(generated.name().as_str()).is_ok());
    }
}

proptest! {
    #[test]
    fn any_seed_and_pattern_give_a_name_of_that_pattern_with_the_word_or_a_refusal(
        seed in any::<u64>(),
        pattern in 0..table().len(),
        word in prop_oneof![
            Just(None),
            proptest::sample::select(&LISTED_WORDS[..]).prop_map(|w| Some(w.to_owned())),
            "\\p{L}{1,20}".prop_map(Some),
        ],
    ) {
        let word = word.and_then(|w| IncludedWord::parse(&w).ok());
        let options = GenerateOptions { seed, word: word.clone(), pattern: Some(PatternId(pattern)), avoid: vec![], candidates: None, level: None };
        // The answer is the one of seed 0: the word fits the pattern or it does not.
        let expected = GenerateOptions { seed: 0, ..options.clone() }.check();
        prop_assert_eq!(options.check(), expected);
        match (crate::generator::generate_with(&options), word) {
            (Ok(name), word) => {
                prop_assert_eq!(expected, Ok(()));
                prop_assert!(BandName::parse(name.name().as_str()).is_ok());
                let generated = try_build(&options).unwrap();
                prop_assert_eq!(generated.pattern, pattern);
                prop_assert_eq!(generated.text(), name.name().as_str());
                if let Some(word) = word {
                    let included = name.words().iter().find(|w| w.included);
                    prop_assert!(included.is_some());
                    let text = included.unwrap().text.to_lowercase();
                    prop_assert!(
                        forms_of(word.as_str()).contains(&text)
                            || text == word.as_str().to_lowercase(),
                        "{}", text
                    );
                }
            }
            (Err(error), word) => {
                prop_assert!(word.is_some());
                prop_assert_eq!(error, GenerateError::WordDoesNotFit);
                prop_assert_eq!(expected, Err(GenerateError::WordDoesNotFit));
            }
        }
    }
}
