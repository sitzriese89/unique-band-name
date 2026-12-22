//! Tests of the shipped patterns: the table of `patterns.txt` and the names its shapes give.

use crate::generator::test_util::*;

#[test]
fn every_pattern_occurs() {
    // A pattern of a small pool (`The Hollows` can make 24 names) is drawn about once in 2,000
    // names (ADR-36), so look at the draws of patterns, which are cheap, and not at names; the
    // tests of the patterns of M8.5 make names of each.
    let used: HashSet<usize> = (0..200_000)
        .map(|seed| pick_pattern(&mut SplitMix64(seed), |p| drawable(p, None)))
        .collect();
    assert_eq!(used.len(), table().len(), "patterns used: {used:?}");
}

#[test]
fn compounds_and_verb_phrases_are_rarer_than_two_word_shapes() {
    // The plain two-word shapes: an adjective or a noun, then a noun.
    let two_words = table()
        .iter()
        .filter(|p| {
            p.slots.len() == 2
                && p.slots
                    .iter()
                    .all(|s| matches!(s, Adjective | N(_) | Ns(_)))
        })
        .map(|p| p.weight)
        .min()
        .unwrap();
    for pattern in table() {
        if pattern
            .slots
            .iter()
            .any(|s| matches!(s, Slot::Compound | Slot::Verb(..)))
        {
            assert!(pattern.weight < two_words, "{:?}", pattern.slots);
        }
    }
}

/// Every pattern of the table before M8.1 (ADR-32), in its order: the ids are part of the
/// API and of page URLs, the labels are what the picker shows.
const SHIPPED: [(&str, &str); 28] = [
    ("adjective-noun", "Adjective Noun"),
    ("the-adjective-nouns", "The Adjective Nouns"),
    ("adjective-nouns", "Adjective Nouns"),
    ("nouns-of-mass", "Nouns of Mass"),
    ("nouns-of-the-noun", "Nouns of the Noun"),
    ("noun-nouns", "Noun Nouns"),
    ("the-noun-nouns", "The Noun Nouns"),
    ("noun-and-the-nouns", "Noun and the Nouns"),
    ("compound", "Compound"),
    ("verb-the-noun", "Verb the Noun"),
    ("verb-the-nouns", "Verb the Nouns"),
    ("adjective-as-mass", "Adjective as Mass"),
    ("number-nouns", "Number Nouns"),
    ("possessive-nouns", "Noun's Nouns"),
    ("nouns-in-mass", "Nouns in Mass"),
    ("children-of-the-noun", "Children of the Noun"),
    ("no-nouns", "No Nouns"),
    ("two-adjectives-nouns", "Adjective, Adjective Nouns"),
    ("while-pronoun-verb", "While Pronoun Verb"),
    ("nouns-verb-the-noun", "Nouns Verb the Noun"),
    ("we-verb-as-nouns", "We Verb as Nouns"),
    ("verb-me-the-noun", "Verb Me the Noun"),
    (
        "as-pronoun-verb-beyond-the-noun",
        "As Pronoun Verb beyond the Noun",
    ),
    ("as-i-lay-verbing", "As I Lay Verbing"),
    ("verbing-with-nouns", "Verbing with Nouns"),
    ("a-time-to-verb", "A Time to Verb"),
    ("the-noun-is-adjective", "The Noun Is Adjective"),
    ("adverb-verbing", "Adverb Verbing"),
];

/// The patterns M8.5 added (ADR-43), in the table after the phrases of before and ahead of the
/// sentences: their ids and labels are API too.
const ADDED: [(&str, &str); 8] = [
    ("the-idiom-nouns", "The Idiom Nouns"),
    ("idiom-noun", "Idiom Noun"),
    ("the-ordinal-noun", "The Ordinal Noun"),
    ("the-adjective-plural", "The Adjective Plural"),
    ("the-agents", "The Agents"),
    ("the-noun-agents", "The Noun Agents"),
    ("year-of-the-creature", "Time of the Creature"),
    ("single-noun", "Single Noun"),
];

/// How many of the shipped patterns are phrases, so where the added ones start.
const SHIPPED_PHRASES: usize = 18;

#[test]
fn the_file_has_every_shipped_pattern_with_its_id_and_label() {
    let ids: Vec<(&str, &str)> = table().iter().map(|p| (p.id, p.label)).collect();
    let shipped: Vec<(&str, &str)> = ids[..SHIPPED_PHRASES]
        .iter()
        .chain(&ids[FIRST_SENTENCE..])
        .copied()
        .collect();
    assert_eq!(shipped, SHIPPED);
    assert_eq!(ids[SHIPPED_PHRASES..FIRST_SENTENCE], ADDED);
    for (pattern, (id, _)) in table().iter().zip(&ids) {
        assert_eq!(PatternId::parse(id).unwrap().as_str(), pattern.id);
    }
}

#[test]
fn the_file_has_these_weights_and_slots() {
    // Fifteen of the weights of before were cut by one each, to make room for the eight patterns
    // of M8.5 (ADR-43); the weights still add up to 100.
    let weights: Vec<usize> = table().iter().map(|p| p.weight).collect();
    assert_eq!(
        weights,
        [
            7, 7, 4, 5, 3, 4, 3, 3, 2, 2, 2, 3, 3, 4, 3, 2, 2, 2, // phrases of before
            3, 2, 2, 1, 2, 2, 1, 2, // M8.5
            3, 3, 2, 2, 2, 2, 3, 2, 2, 3 // sentences
        ]
    );
    let slot_counts: Vec<usize> = table().iter().map(|p| p.slots.len()).collect();
    assert_eq!(
        slot_counts,
        [
            2, 3, 2, 3, 4, 2, 3, 4, 1, 3, 3, 3, 2, 2, 3, 4, 2, 3, // phrases of before
            3, 2, 3, 2, 2, 3, 4, 1, // M8.5
            3, 4, 4, 4, 6, 4, 3, 4, 4, 2 // sentences
        ]
    );
}

#[test]
fn the_file_lists_phrases_then_sentences_and_the_fallback_is_third() {
    for (index, pattern) in table().iter().enumerate() {
        let sentence = pattern.group == patterns::Group::Sentence;
        assert_eq!(sentence, index >= FIRST_SENTENCE, "{}", pattern.id);
    }
    assert_eq!(table()[FALLBACK_PATTERN].id, "adjective-nouns");
}

#[test]
fn every_pool_is_known_and_every_drawn_weight_is_positive() {
    for pattern in table() {
        assert!(pattern.pool >= 1.0, "{}: pool {}", pattern.id, pattern.pool);
        assert!(pattern.drawn > 0, "{}", pattern.id);
        assert!(pattern.drawn <= pattern.weight * 1000, "{}", pattern.id);
        assert_eq!(
            PatternId::parse(pattern.id).unwrap().pool(),
            pattern.pool as u64
        );
    }
}

#[test]
fn sentences_are_about_a_quarter_of_the_weight() {
    for pattern in &table()[..FIRST_SENTENCE] {
        // Before the sentences, a verb only comes as "<Verb> the …".
        assert!(
            !pattern.slots.iter().any(|s| matches!(
                s,
                Subject | Article | V(Form::Past | Form::Present | Form::Ing, _)
            )),
            "{:?}",
            pattern.slots
        );
    }
    let sentences: usize = table()[FIRST_SENTENCE..].iter().map(|p| p.weight).sum();
    assert!((20..=30).contains(&sentences), "{sentences} of 100");
    assert_eq!(table().len() - FIRST_SENTENCE, 10, "ten sentence patterns");
}

const IN_MASS: usize = 14;

const CHILDREN: usize = 15;

const NO: usize = 16;

#[test]
fn the_new_patterns_are_where_the_tests_expect_them() {
    let shape = |index: usize| match table()[index].slots {
        [Sensory, Fixed("as"), Mass(_)] => "as",
        [Choice(words), Ns(_)] if *words == numbers() => "number",
        [Possessive(_), Ns(_)] => "possessive",
        [Ns(_), Fixed("in"), Mass(_)] => "in",
        [Fixed("Children"), Fixed("of"), Fixed("the"), One(_)] => "children",
        [Fixed("No"), Ns(_)] => "no",
        [AdjectiveComma, Adjective, Ns(_)] => "comma",
        [Fixed("The"), One(_), Fixed("Is"), Adjective] => "is",
        [Adverb, V(Form::Ing, INTRANSITIVE)] => "adverb",
        _ => "",
    };
    let found: Vec<&str> = [
        AS_MASS, NUMBER, POSSESSIVE, IN_MASS, CHILDREN, NO, COMMA, IS, ADVERB,
    ]
    .map(shape)
    .to_vec();
    assert_eq!(
        found,
        [
            "as",
            "number",
            "possessive",
            "in",
            "children",
            "no",
            "comma",
            "is",
            "adverb"
        ]
    );
    assert_eq!(table().len(), ADVERB + 1);
}

#[test]
fn every_new_pattern_gives_names_of_its_shape() {
    let mut seen = HashSet::new();
    for seed in 0..20_000 {
        let generated = generate(seed);
        let words: Vec<String> = (0..generated.parts.len())
            .map(|i| generated.part_text(i))
            .collect();
        let text = generated.text();
        match generated.pattern {
            AS_MASS => {
                assert_eq!(words[1], "as", "{text}");
                assert!(matches!(generated.parts[2], Part::Noun(n) if n.plural.is_none()));
            }
            NUMBER => {
                assert!(numbers().contains(&words[0].as_str()), "{text}");
                assert!(matches!(generated.parts[1], Part::Nouns(_)), "{text}");
            }
            POSSESSIVE => {
                let Part::Noun(owner) = generated.parts[0] else {
                    panic!("{text}")
                };
                assert_eq!(words[0], title_case(owner.singular) + "'s", "{text}");
                // A possessor is never a plain thing.
                assert!(!owner.kinds.intersects(PLAIN), "{text}");
            }
            IN_MASS => assert_eq!(words[1], "in", "{text}"),
            CHILDREN => assert_eq!(text[..15], *"Children of the", "{text}"),
            NO => assert_eq!(words[0], "No", "{text}"),
            COMMA => {
                let Part::Adjective(first) = generated.parts[0] else {
                    panic!("{text}")
                };
                assert_eq!(words[0], title_case(first.word) + ",", "{text}");
                assert!(matches!(generated.parts[1], Part::Adjective(_)), "{text}");
            }
            IS => {
                let Part::Noun(subject) = generated.parts[1] else {
                    panic!("{text}")
                };
                // No sentence says what a person is, colours included (`The Sailor Is Black`).
                assert!(!subject.kinds.intersects(PERSON), "{text}");
                assert_eq!(words[2], "Is", "{text}");
            }
            ADVERB => {
                let (Part::Adverb(adverb), Part::Verb(verb, Written::Ing)) =
                    (generated.parts[0], generated.parts[1])
                else {
                    panic!("{text}")
                };
                assert!(adverb.word.ends_with("ly"), "{text}");
                assert!(verb.uses.intersects(INTRANSITIVE), "{text}");
            }
            _ => continue,
        }
        seen.insert(generated.pattern);
    }
    assert_eq!(seen.len(), 9, "new patterns seen: {seen:?}");
}

#[test]
fn two_word_shapes_no_longer_carry_half() {
    let plain_two_words: usize = table()
        .iter()
        .filter(|p| {
            p.slots.len() == 2
                && p.slots
                    .iter()
                    .all(|s| matches!(s, Adjective | N(_) | Ns(_)))
        })
        .map(|p| p.weight)
        .sum();
    assert!(plain_two_words <= 20, "{plain_two_words} of 100");
    // The shapes of M6.3 (the patterns of M8.5 come after them, before the sentences).
    let new: usize = table()[11..18]
        .iter()
        .chain(&table()[IS..])
        .map(|p| p.weight)
        .sum();
    assert!(
        (20..=35).contains(&new),
        "the new shapes weigh {new} of 100"
    );
}

#[test]
fn the_closed_lists_are_single_capitalized_words_and_shared_by_their_patterns() {
    let idioms = choice_of("the-idiom-nouns");
    assert_eq!(idioms, choice_of("idiom-noun"), "one list of idioms");
    for word in [
        "Last", "Lost", "Little", "Electric", "Silent", "Golden", "Wild",
    ] {
        assert!(idioms.contains(&word), "{word}");
    }
    let agents = choice_of("the-agents");
    assert_eq!(agents, choice_of("the-noun-agents"), "one list of agents");
    assert!(agents.contains(&"Wanderers"));
    assert!(agents.iter().all(|word| word.ends_with('s')), "plurals");
    assert!(choice_of("the-ordinal-noun").contains(&"Seventh"));
    assert!(choice_of("the-adjective-plural").contains(&"Hollows"));
    for (id, _) in ADDED {
        let Some(words) = table().iter().find(|p| p.id == id).and_then(|p| {
            p.slots.iter().find_map(|slot| match slot {
                Choice(words) => Some(*words),
                _ => None,
            })
        }) else {
            continue;
        };
        for word in words {
            assert!(
                word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    && word.chars().skip(1).all(|c| c.is_ascii_lowercase()),
                "{id}: {word}"
            );
        }
    }
}

#[test]
fn the_idiom_patterns_give_an_idiom_and_a_noun_that_can_be_seen() {
    let idioms = choice_of("the-idiom-nouns");
    let mut words = HashSet::new();
    for generated in names_of("the-idiom-nouns", 400) {
        let [Part::Fixed("The"), Part::Fixed(idiom), Part::Nouns(noun)] = generated.parts[..]
        else {
            panic!("{}", generated.text());
        };
        assert!(idioms.contains(&idiom), "{}", generated.text());
        assert!(
            crate::generator::fit::fits(noun.kinds, SEEN),
            "{}",
            generated.text()
        );
        assert!(!noun.kinds.intersects(PLAIN), "{}", generated.text());
        words.insert(idiom);
    }
    assert!(
        words.len() >= idioms.len() / 2,
        "{} idioms in 400 names",
        words.len()
    );
    for generated in names_of("idiom-noun", 400) {
        let [Part::Fixed(idiom), Part::Noun(noun)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(idioms.contains(&idiom), "{}", generated.text());
        assert!(
            crate::generator::fit::fits(noun.kinds, SEEN) && noun.plural.is_some(),
            "{}",
            generated.text()
        );
    }
}

#[test]
fn an_ordinal_or_a_superlative_goes_with_a_place_or_a_piece_of_nature() {
    let words = choice_of("the-ordinal-noun");
    let (mut ordinals, mut superlatives) = (0, 0);
    for generated in names_of("the-ordinal-noun", 400) {
        let [Part::Fixed("The"), Part::Fixed(word), Part::Noun(noun)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(words.contains(&word), "{}", generated.text());
        assert!(
            noun.kinds.intersects(PLACE.or(NATURE)),
            "{}",
            generated.text()
        );
        assert!(
            !noun.kinds.intersects(PLAIN.or(CREATURE).or(PERSON)),
            "{}",
            generated.text()
        );
        if word.ends_with("est") {
            superlatives += 1;
        } else {
            ordinals += 1;
        }
    }
    assert!(
        ordinals > 50 && superlatives > 50,
        "{ordinals} ordinals, {superlatives} superlatives"
    );
}

#[test]
fn an_adjective_plural_and_an_agent_are_the_name_with_nothing_drawn() {
    let hollows = choice_of("the-adjective-plural");
    let agents = choice_of("the-agents");
    let (mut seen_hollows, mut seen_agents) = (HashSet::new(), HashSet::new());
    for seed in 0..600 {
        let generated = try_build(&chosen(seed, None, "the-adjective-plural")).unwrap();
        let [Part::Fixed("The"), Part::Fixed(word)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(hollows.contains(&word));
        seen_hollows.insert(word);
        let generated = try_build(&chosen(seed, None, "the-agents")).unwrap();
        let [Part::Fixed("The"), Part::Fixed(word)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(agents.contains(&word));
        seen_agents.insert(word);
    }
    assert_eq!(
        seen_hollows.len(),
        hollows.len(),
        "every adjective plural occurs"
    );
    // Every agent occurs, but for the ones that spell a famous name ("The Drifters").
    let allowed = agents
        .iter()
        .filter(|word| !is_avoided(&format!("The {word}")))
        .count();
    assert!(allowed >= agents.len() - 3);
    assert_eq!(seen_agents.len(), allowed, "every agent occurs");
}

#[test]
fn an_agent_after_a_noun_that_modifies() {
    let agents = choice_of("the-noun-agents");
    for generated in names_of("the-noun-agents", 400) {
        let [Part::Fixed("The"), Part::Noun(noun), Part::Fixed(agent)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(agents.contains(&agent), "{}", generated.text());
        assert!(
            crate::generator::fit::fits(noun.kinds, MODIFIER.and_not(PLAIN)),
            "{}",
            generated.text()
        );
    }
}

#[test]
fn a_time_of_the_creature_is_a_listed_time_and_never_a_person() {
    let times = ["year", "night", "hour", "day", "season"];
    let mut seen = HashSet::new();
    for generated in names_of("year-of-the-creature", 400) {
        let [
            Part::Noun(time),
            Part::Fixed("of"),
            Part::Fixed("the"),
            Part::Noun(creature),
        ] = generated.parts[..]
        else {
            panic!("{}", generated.text());
        };
        assert!(times.contains(&time.singular), "{}", generated.text());
        assert!(creature.kinds.intersects(CREATURE), "{}", generated.text());
        assert!(!creature.kinds.intersects(PLAIN), "{}", generated.text());
        assert_eq!(
            generated.text(),
            format!(
                "{} of the {}",
                title_case(time.singular),
                title_case(creature.singular)
            )
        );
        seen.insert(time.singular);
    }
    assert_eq!(seen.len(), times.len(), "every time occurs");
}

#[test]
fn a_single_word_is_a_short_noun_and_not_a_plain_one() {
    for generated in names_of("single-noun", 600) {
        let [Part::Noun(noun)] = generated.parts[..] else {
            panic!("{}", generated.text());
        };
        assert!(!noun.kinds.intersects(PLAIN), "{}", generated.text());
        assert!(noun.syllables <= 2, "{}", generated.text());
        assert_eq!(generated.text(), title_case(noun.singular));
        assert!(!generated.text().contains(' '));
    }
}

#[test]
fn the_slots_of_every_new_pattern_get_words_of_their_kinds_and_forms() {
    for (id, _) in ADDED {
        check_slots(|seed| try_build(&chosen(seed, None, id)).unwrap(), 0..300);
    }
}

#[test]
fn the_names_of_the_new_patterns_are_valid_and_never_avoided() {
    for (id, _) in ADDED {
        for generated in names_of(id, 300) {
            let text = generated.text();
            let name = BandName::parse(&text).unwrap_or_else(|e| panic!("{text:?}: {e}"));
            assert!(!name.normalized().key().is_empty(), "{text:?}");
            assert!(!is_avoided(&text), "{text:?}");
            let stems: Vec<&str> = generated.parts.iter().flat_map(Part::stems).collect();
            let unique: HashSet<&str> = stems.iter().copied().collect();
            assert_eq!(unique.len(), stems.len(), "{text:?}");
        }
    }
}

#[test]
fn a_pattern_without_a_slot_for_a_theme_has_none_and_the_others_never_miss() {
    let lexicon = lexicon();
    // A closed list holds no theme; a noun slot holds the themes that have a noun for it.
    let sea = Tags::bit(THEME_NAMES.iter().position(|&n| n == "sea").unwrap());
    assert!(!Choice(choice_of("the-agents")).can_hold(sea, lexicon));
    assert!(Slot::Noun(MODIFIER.and_not(PLAIN)).can_hold(sea, lexicon));
    assert!(Slot::One(CREATURE).can_hold(sea, lexicon));
    for (id, themable) in [
        ("the-adjective-plural", false),
        ("the-agents", false),
        ("the-idiom-nouns", true),
        ("idiom-noun", true),
        ("the-ordinal-noun", true),
        ("the-noun-agents", true),
        ("year-of-the-creature", true),
        ("single-noun", true),
    ] {
        let (mut themed, mut missed) = (0, 0);
        for seed in 0..800 {
            let name = crate::generator::generate_with(&GenerateOptions {
                seed,
                pattern: Some(PatternId::parse(id).unwrap()),
                ..GenerateOptions::default()
            })
            .unwrap();
            if name.theme().is_some() {
                themed += 1;
                missed += usize::from(name.content_words().iter().all(|w| !w.on_theme));
            }
        }
        if themable {
            assert!(themed > 150, "{id}: {themed} of 800 names have a theme");
            assert!(
                missed * 50 < themed,
                "{id}: {missed} of {themed} themed names miss it"
            );
        } else {
            assert_eq!(themed, 0, "{id} has no slot for a theme");
        }
    }
}

#[test]
fn the_new_patterns_make_about_a_tenth_of_the_names() {
    let seeds = 4_000;
    let added: HashSet<&str> = ADDED.iter().map(|(id, _)| *id).collect();
    let count = (0..seeds)
        .filter(|&seed| {
            let name = crate::generator::generate_with(&GenerateOptions {
                seed,
                ..GenerateOptions::default()
            })
            .unwrap();
            added.contains(name.pattern().as_str())
        })
        .count();
    assert!(
        (seeds as usize * 8 / 100..=seeds as usize * 16 / 100).contains(&count),
        "{count} of {seeds} names"
    );
}

proptest! {
    #[test]
    fn any_pattern_and_seed_give_a_valid_name_of_the_shape(seed in any::<u64>(), index in 0..PATTERN_IDS.len()) {
        let generated = try_build(&chosen(seed, None, PATTERN_IDS[index])).unwrap();
        prop_assert_eq!(generated.pattern, index);
        prop_assert_eq!(generated.parts.len(), table()[index].slots.len());
        let text = generated.text();
        prop_assert!(BandName::parse(&text).is_ok(), "{}", text);
        prop_assert!(!is_avoided(&text), "{}", text);
        prop_assert_eq!(text, try_build(&chosen(seed, None, PATTERN_IDS[index])).unwrap().text());
    }
}

#[test]
fn no_grammar_shape_has_two_adjectives_in_a_row_without_the_comma() {
    for pattern in all().iter().filter(|p| p.grammar) {
        for shape in pattern.shapes {
            for pair in shape.slots.windows(2) {
                if pair[0].is_adjective() && pair[1].is_adjective() {
                    assert!(
                        matches!(pair[0], AdjectiveComma),
                        "{}: two adjectives with no comma",
                        pattern.id
                    );
                }
            }
        }
    }
}
