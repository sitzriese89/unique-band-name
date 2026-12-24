//! Tests of the ideas and of the flow from the options to a name (SPEC §6.5, ADR-47).

use std::collections::{HashMap, HashSet};

use proptest::prelude::*;

use super::ideas::{Idea, Kind, Token, table};
use super::include::Include;
use super::lexicon::{everyday_verbs, lexicon};
use super::names::{Entry, is_person, names_of, plain_names};
use super::safety::{is_avoided, is_refused_word, is_skin_colour, names_group};
use super::*;

fn word(word: &str) -> Option<IncludedWord> {
    Some(IncludedWord::parse(word).unwrap())
}

fn id(id: &str) -> Option<IdeaId> {
    Some(IdeaId::parse(id).unwrap())
}

fn options(seed: u64) -> GenerateOptions {
    GenerateOptions {
        seed,
        ..GenerateOptions::default()
    }
}

fn make(options: &GenerateOptions) -> GeneratedName {
    generate_with(options).unwrap_or_else(|e| panic!("{options:?}: {e}"))
}

fn text(generated: &GeneratedName) -> String {
    generated.name().as_str().to_owned()
}

/// Every name of every template, without a word.
fn every_plain_name() -> impl Iterator<Item = (&'static Idea, &'static Entry)> {
    table().iter().enumerate().flat_map(|(index, idea)| {
        plain_names(index)
            .iter()
            .flatten()
            .map(move |entry| (idea, entry))
    })
}

/// Whether `name` is a template of `idea` with words of its own lists, `include` standing in for
/// one of them.
fn is_of(idea: &Idea, generated: &GeneratedName) -> bool {
    let words = generated.words();
    idea.templates.iter().any(|template| {
        template.tokens.len() == words.len()
            && template.level == generated.level()
            && template
                .tokens
                .iter()
                .zip(words)
                .all(|(token, word)| match *token {
                    Token::Fixed(fixed) => word.text == fixed && !word.keepable,
                    Token::Slot(list) => {
                        word.keepable
                            && (word.included
                                || idea.lists[list].words.iter().any(|w| w.text == word.text))
                    }
                })
    })
}

#[test]
fn every_idea_occurs_about_as_often_as_its_weight() {
    let mut counts: HashMap<&str, u64> = HashMap::new();
    for seed in 0..5_000 {
        *counts
            .entry(make(&options(seed)).idea().as_str())
            .or_default() += 1;
    }
    for info in ideas() {
        let weight = IdeaId::parse(info.id).unwrap().weight();
        let share = counts[info.id] / 50;
        assert!(
            share.abs_diff(weight) <= 2,
            "{}: {share}% of {weight}",
            info.id
        );
    }
}

#[test]
fn the_words_of_a_name_come_from_the_lists_of_its_idea() {
    for seed in 0..3_000 {
        let generated = make(&options(seed));
        let idea = &table()[generated.idea().0];
        if idea.invented {
            assert_eq!(generated.words().len(), 1);
            assert_eq!(generated.level(), Level::One);
        } else {
            assert!(is_of(idea, &generated), "{}", text(&generated));
        }
    }
}

#[test]
fn every_name_of_every_template_is_valid_and_safe() {
    let mut count = 0;
    for (idea, entry) in every_plain_name() {
        let text = entry.text();
        let name = BandName::parse(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(name.as_str(), text);
        assert!(!name.normalized().key().is_empty());
        assert!(!is_avoided(&text), "{text}");
        let lower = text.to_lowercase();
        let words: Vec<&str> = lower.split(' ').collect();
        for pair in words.windows(2) {
            assert!(!(is_skin_colour(pair[0]) && is_person(pair[1])), "{text}");
        }
        // Only a saying that names a list twice repeats a word, and a whole name, which a
        // person read (ADR-49).
        let whole = entry.words.iter().all(|w| !w.keepable);
        if !whole && words.iter().collect::<HashSet<_>>().len() != words.len() {
            assert_eq!(idea.id, "shifted-saying", "{text}");
            assert_eq!(words[1], "before", "{text}");
        }
        count += 1;
    }
    assert!(count > 700, "{count} names");
}

/// The whole names of `ideas.txt`, by idea, as written there (ADR-49).
fn whole_names() -> Vec<(&'static str, &'static str)> {
    let mut idea = "";
    let mut names = Vec::new();
    for line in include_str!("../../ideas.txt").lines() {
        if let Some(rest) = line.strip_prefix("idea ") {
            idea = rest.split(' ').next().unwrap();
        } else if let Some(rest) = line.strip_prefix("whole ") {
            names.push((idea, rest.split_once(' ').unwrap().1));
        }
    }
    names
}

#[test]
fn every_whole_name_comes_out_as_written() {
    let listed = whole_names();
    let count = |id| listed.iter().filter(|(idea, _)| *idea == id).count();
    assert_eq!((count("found-phrase"), count("shifted-saying")), (109, 99));
    assert_eq!(listed.len(), 208);
    for chosen in ["found-phrase", "shifted-saying"] {
        let mut made = HashSet::new();
        for seed in 0..5_000 {
            let generated = make(&GenerateOptions {
                idea: id(chosen),
                ..options(seed)
            });
            let name = text(&generated);
            if listed.contains(&(chosen, name.as_str())) {
                assert!(generated.words().iter().all(|w| !w.keepable && !w.included));
                assert!(generated.content_words().is_empty(), "{name}");
                made.insert(name);
            }
        }
        assert_eq!(made.len(), count(chosen), "{chosen}");
    }
}

#[test]
fn a_found_phrase_takes_no_word_and_has_three_levels_of_length() {
    let check = |include: Option<&str>, level| {
        GenerateOptions {
            word: include.and_then(word),
            idea: id("found-phrase"),
            level,
            ..options(0)
        }
        .check()
    };
    assert_eq!(check(None, None), Ok(()));
    assert_eq!(
        check(Some("wolf"), None),
        Err(GenerateError::WordDoesNotFit)
    );
    // A word of a phrase itself does not fit either.
    assert_eq!(
        check(Some("zest"), None),
        Err(GenerateError::WordDoesNotFit)
    );
    assert_eq!(check(None, Some(Level::Short)), Ok(()));
    assert_eq!(check(None, Some(Level::Phrase)), Ok(()));
    assert_eq!(check(None, Some(Level::Sentence)), Ok(()));
    assert_eq!(
        check(None, Some(Level::One)),
        Err(GenerateError::LevelDoesNotFit)
    );
}

#[test]
fn a_saying_takes_a_word_into_its_templates_only() {
    let listed = whole_names();
    for seed in 0..1_000 {
        let generated = make(&GenerateOptions {
            word: word("wolf"),
            idea: id("shifted-saying"),
            ..options(seed)
        });
        assert!(generated.words().iter().any(|w| w.included));
        assert!(!listed.iter().any(|(_, name)| *name == text(&generated)));
    }
}

#[test]
fn no_whole_name_has_a_word_for_a_group_of_people() {
    for (_, name) in whole_names() {
        for part in name.split(' ') {
            assert!(!names_group(part), "{name}");
        }
    }
}

#[test]
fn sayings_may_repeat_a_word_on_purpose() {
    assert!(every_plain_name().any(|(_, e)| e.text() == "Dust Before Dust"));
    assert!(!every_plain_name().any(|(_, e)| e.text() == "Collapse of Collapse"));
}

#[test]
fn white_patient_never_comes_out() {
    for (_, entry) in every_plain_name() {
        assert_ne!(entry.text(), "White Patient");
    }
    // Nor with a word that is a colour or a person.
    for include in ["white", "patient", "sailor"] {
        for seed in 0..2_000 {
            let name = text(&make(&GenerateOptions {
                word: word(include),
                idea: id("world"),
                ..options(seed)
            }));
            assert_ne!(name, "White Patient");
            assert_ne!(name, "White Sailor");
        }
    }
}

#[test]
fn burning_cross_never_comes_out() {
    for include in ["cross", "Cross", "crosses"] {
        for idea in [None, id("world")] {
            for seed in 0..3_000 {
                let options = GenerateOptions {
                    word: word(include),
                    idea,
                    ..options(seed)
                };
                let name = text(&make(&options));
                assert!(!name.starts_with("Burning Cross"), "{name}");
            }
        }
    }
}

/// Every name of every template that holds `include`.
fn every_name_with(include: &str) -> Vec<String> {
    let include = Include::new(&word(include).unwrap());
    table()
        .iter()
        .flat_map(|idea| idea.templates.iter().map(move |t| (idea, t)))
        .flat_map(|(idea, template)| names_of(idea, template, Some(&include)))
        .map(|entry| entry.text())
        .collect()
}

#[test]
fn no_word_to_include_completes_a_hate_slogan() {
    for (include, slogan) in [
        ("power", "White Power"),
        ("pride", "White Pride"),
        ("supremacy", "White Supremacy"),
        ("nation", "White Nation"),
        ("genocide", "White Genocide"),
        ("solution", "Final Solution"),
        ("dawn", "Golden Dawn"),
        ("white", "White Power"),
    ] {
        let names = every_name_with(include);
        assert!(!names.is_empty(), "{include} still gives names");
        assert!(!names.iter().any(|name| name == slogan), "{slogan}");
    }
}

#[test]
fn a_colour_is_an_adjective_and_never_comes_before_a_person() {
    for colour in ["black", "white", "grey", "red", "yellow", "brown"] {
        let names = every_name_with(colour);
        assert!(names.iter().any(|name| name.ends_with(" Cathedral")));
        for name in names {
            let lower = name.to_lowercase();
            let (first, second) = lower.split_once(' ').expect("two words");
            assert_eq!(first, colour, "a noun: {name}");
            assert!(!is_person(second), "{name}");
        }
    }
}

#[test]
fn every_word_of_every_list_is_in_a_name() {
    for (index, idea) in table().iter().enumerate() {
        let used: HashSet<&str> = plain_names(index)
            .iter()
            .flatten()
            .flat_map(|entry| &entry.words)
            .map(|word| word.text.as_str())
            .collect();
        for word in idea.lists.iter().flat_map(|list| &list.words) {
            assert!(used.contains(word.text), "{}: {}", idea.id, word.text);
        }
    }
}

/// The words of the ideas are hand-picked and go in no tool filter, so each is checked against
/// the blocklist of the word lists (`crates/wordlist/blocklist.txt`), with its base forms.
#[test]
fn no_word_of_an_idea_is_on_the_blocklist() {
    // Why each of these is fine in a band name.
    const ALLOWED: [(&str, &str); 48] = [
        ("arcade", "dull for the lists; a place in a whole name"),
        ("bakery", "dull for the lists; a place in a whole name"),
        (
            "cinnamon",
            "blocked among the plants; here a colour and an avenue",
        ),
        (
            "club",
            "blocked as a weapon; here the place with a dance floor",
        ),
        ("kitchen", "dull for the lists; where someone is barefoot"),
        ("laundry", "dull for the lists; on a line in a whole name"),
        ("motel", "dull for the lists; a place in a whole name"),
        (
            "peppermint",
            "blocked among the plants; here the flavour of a room",
        ),
        (
            "pineapple",
            "blocked among the plants; here the name of a motel",
        ),
        (
            "pink",
            "blocked with the colours; here a colour before a thing",
        ),
        (
            "saffron",
            "blocked among the plants; here the name of a street",
        ),
        (
            "tangerine",
            "blocked among the plants; here the name of a lounge",
        ),
        ("umbrella", "blocked as an adjective; here the noun"),
        (
            "weather",
            "blocked among the nature nouns; here a thing that tastes of something",
        ),
        (
            "architecture",
            "blocked as a dull word for the lists; here it falls apart",
        ),
        (
            "corridor",
            "blocked as a dull place for the lists; here it is in a hospital at night",
        ),
        (
            "foundry",
            "blocked as a dull place for the lists; here it is in a closed factory",
        ),
        (
            "siren",
            "blocked among the person nouns; here it is the factory's alarm",
        ),
        ("slaughter", "only in the saying about lambs, shifted"),
        ("apple", "blocked as a brand; in a saying about the fruit"),
        ("ash", "blocked as a verb; here the noun"),
        ("bus", "blocked as a verb; in \"Night Bus\" the vehicle"),
        (
            "casket",
            "blocked as a death word; \"Open Casket\" was approved as a dark phrase",
        ),
        (
            "clothing",
            "blocked as a dull noun; in the wolf's clothing of a saying",
        ),
        (
            "dawn",
            "blocked as a word of a hate group's name; \"False Dawn\" is a plain idiom",
        ),
        (
            "deep",
            "blocked as a noun of time; in \"The Deep Red Sea\" an adjective",
        ),
        ("dog", "blocked as a verb; in a saying about every dog"),
        ("double", "blocked as a number; in \"Double or Nothing\""),
        ("drop", "blocked as a verb; in \"Dead Drop\" a noun"),
        ("feather", "blocked as a verb made of a noun; here the noun"),
        (
            "full",
            "blocked as a noun of time; in \"Full Bloom\" an adjective",
        ),
        ("ghost", "blocked as a verb made of a noun; here the noun"),
        ("head", "blocked as a verb; here the noun"),
        (
            "high",
            "blocked as a drug word; in \"High Summer\" the season's height",
        ),
        ("last", "blocked as a noun of time; here the adjective"),
        (
            "luggage",
            "blocked as a dull noun; \"Left Luggage\" is the phrase",
        ),
        (
            "second",
            "blocked as a noun of time; in \"Love at Second Sight\" a number",
        ),
        (
            "shower",
            "blocked because it recalls the Holocaust; \"Sun Shower\" is weather",
        ),
        ("sky", "blocked as a verb made of a noun; here the noun"),
        (
            "steady",
            "blocked as a person noun; in \"Slow and Steady\" a manner",
        ),
        ("sun", "blocked as a verb; here the noun"),
        (
            "thinner",
            "blocked as a material (paint thinner); here \"more thin\"",
        ),
        (
            "tongue",
            "blocked as a verb made of a noun; in \"Slip of the Tongue\" the noun",
        ),
        ("tree", "blocked as a verb; here the noun"),
        (
            "weekend",
            "blocked as a noun of time; in a saying about seizing it",
        ),
        ("while", "blocked as a noun of time; here the conjunction"),
        (
            "young",
            "blocked as a noun for creatures; here the adjective",
        ),
        (
            "zest",
            "blocked as a clinical feeling; \"Lemon Zest\" is the peel",
        ),
    ];
    // An entry may be tagged with a part of speech (`v:desire` keeps out the bland verb, not the
    // noun); a fixed word of a template is checked against every entry.
    let blocked: HashSet<(Option<&str>, &str)> = include_str!("../../../wordlist/blocklist.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            line.split_once(':')
                .map_or((None, line), |(pos, word)| (Some(pos), word))
        })
        .collect();
    let words = table().iter().flat_map(|idea| {
        let listed = idea.lists.iter().flat_map(|list| {
            let pos = match list.kind {
                Kind::Noun | Kind::Plural | Kind::Place => "n",
                Kind::Adjective => "a",
                Kind::Verb | Kind::Past => "v",
            };
            list.words.iter().map(move |w| (Some(pos), w.text))
        });
        let fixed = idea.templates.iter().flat_map(|t| {
            t.tokens.iter().filter_map(|token| match token {
                Token::Fixed(word) => Some((None, *word)),
                Token::Slot(_) => None,
            })
        });
        listed.chain(fixed)
    });
    let mut found = HashSet::new();
    for (pos, word) in words {
        let word = word.to_lowercase();
        let singulars = lexicon()
            .nouns
            .iter()
            .filter(|n| n.plural == Some(word.as_str()))
            .map(|n| n.singular);
        let bases = lexicon()
            .verbs
            .iter()
            .filter(|v| [v.third, v.past, v.ing].contains(&word.as_str()))
            .map(|v| v.base);
        for form in singulars.chain(bases).chain([word.as_str()]) {
            let is_blocked = blocked
                .iter()
                .any(|&(tag, b)| b == form && (tag.is_none() || pos.is_none() || tag == pos));
            if is_blocked {
                assert!(
                    ALLOWED.iter().any(|(w, _)| *w == form),
                    "{word:?}: {form:?}"
                );
                found.insert(form.to_owned());
            }
        }
    }
    assert_eq!(
        found.len(),
        ALLOWED.len(),
        "an allowed word is unused: {found:?}"
    );
}

fn words_of(generated: &GeneratedName) -> Vec<String> {
    generated
        .words()
        .iter()
        .map(|w| w.text.to_lowercase())
        .collect()
}

/// Every name of the idea `idea`, without a word.
fn names_of_idea(idea: &str) -> Vec<String> {
    let index = IdeaId::parse(idea).unwrap().0;
    plain_names(index)
        .iter()
        .flatten()
        .map(Entry::text)
        .collect()
}

/// The patterns of the sunny side, each as the maintainer judged it (ADR-52).
#[test]
fn the_sunny_side_has_its_patterns_and_no_repeated_word() {
    let names = names_of_idea("sunny-side");
    for name in [
        "Hello Summer",
        "Good Morning Fox",
        "Dear Coffee",
        "Half Past Moon",
        "Postcards From the Ocean",
        "Breakfast With Foxes",
        "A Pocket Full of Lemons",
        "The Robot Next Door",
        "Justice for Two",
        "Tiger Parade",
        "Silence Season",
        "Ghost on the Radio",
        "Weekend at the River",
        "Club Thunder",
    ] {
        assert!(names.iter().any(|n| n == name), "{name}");
    }
    assert_eq!(
        table()[IdeaId::parse("sunny-side").unwrap().0]
            .templates
            .len(),
        14
    );
    assert!(!names.iter().any(|n| n == "Radio on the Radio"));
    for place in ["Moon", "Garden", "Ocean", "River", "Lemon"] {
        assert!(
            names.contains(&format!("Weekend at the {place}")),
            "{place}"
        );
    }
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("Weekend at the "))
            .count(),
        5
    );
}

#[test]
fn colour_and_taste_is_every_colour_with_every_thing() {
    let names = names_of_idea("colour-and-taste");
    assert_eq!(names.len(), 12 * 12);
    assert!(names.iter().any(|n| n == "Honey Static"));
}

/// A countable noun, a mass noun, an adjective, a verb and an unknown word with each new idea:
/// a name that holds it, or the refusal there is for a word without a slot.
#[test]
fn a_typed_word_fits_the_new_ideas_or_is_refused() {
    const REFUSED: Result<(), GenerateError> = Err(GenerateError::WordDoesNotFit);
    for (include, sunny, colour) in [
        ("wolf", Ok(()), Ok(())),
        ("coffee", Ok(()), Ok(())),
        ("golden", REFUSED, Ok(())),
        ("burn", REFUSED, REFUSED),
        ("zephyrine", Ok(()), Ok(())),
    ] {
        for (idea, expected) in [("sunny-side", sunny), ("colour-and-taste", colour)] {
            let mut options = GenerateOptions {
                word: word(include),
                idea: id(idea),
                ..options(0)
            };
            assert_eq!(options.check(), expected, "{include} {idea}");
            if expected.is_err() {
                continue;
            }
            for seed in 0..300 {
                options.seed = seed;
                let generated = make(&options);
                assert!(generated.words().iter().any(|w| w.included));
                let words = words_of(&generated);
                assert!(!words.iter().any(|w| w == "coffees"), "{words:?}");
                let distinct: HashSet<&String> = words.iter().collect();
                assert_eq!(distinct.len(), words.len(), "{words:?}");
            }
        }
    }
}

/// Only the places of the list follow "Weekend at the": no typed word makes a place.
#[test]
fn a_typed_word_is_no_place() {
    for include in ["wolf", "zephyrine", "justice", "river"] {
        for seed in 0..2_000 {
            let name = text(&make(&GenerateOptions {
                word: word(include),
                idea: id("sunny-side"),
                ..options(seed)
            }));
            if let Some(place) = name.strip_prefix("Weekend at the ") {
                assert!(
                    ["Moon", "Garden", "Ocean", "River", "Lemon"].contains(&place),
                    "{name}"
                );
            }
        }
    }
}

/// A typed word that is a fixed word of a template, or its plural, is not set next to it.
#[test]
fn a_typed_word_is_not_a_fixed_word_twice() {
    for (include, twice) in [
        ("radio", "Radio on the Radio"),
        ("breakfast", "Breakfast With Breakfasts"),
        ("parade", "Parade Parade"),
        ("club", "Club Club"),
    ] {
        assert!(
            !every_name_with(include).iter().any(|n| n == twice),
            "{twice}"
        );
    }
}

#[test]
fn a_word_to_include_is_in_the_name_of_every_idea_that_takes_it() {
    let mut taken = HashSet::new();
    for include in [
        "winter",
        "wolves",
        "hollow",
        "burn",
        "slept",
        "zephyrine",
        "gently",
    ] {
        for info in ideas() {
            let mut options = GenerateOptions {
                word: word(include),
                idea: id(info.id),
                ..options(0)
            };
            if options.check().is_err() {
                continue;
            }
            taken.insert(info.id);
            for seed in 0..100 {
                options.seed = seed;
                let generated = make(&options);
                assert_eq!(generated.idea().as_str(), info.id);
                let included: Vec<&NameWord> =
                    generated.words().iter().filter(|w| w.included).collect();
                assert_eq!(included.len(), 1, "{}", text(&generated));
                assert!(included[0].keepable);
                assert!(is_of(&table()[generated.idea().0], &generated));
            }
        }
    }
    assert_eq!(
        taken.len(),
        ideas().len() - 2,
        "all but the invented word and the found phrase: {taken:?}"
    );
}

#[test]
fn a_word_takes_a_fitting_form_and_the_typed_one_is_preferred() {
    let name = |include: &str, idea: &str, seed| {
        text(&make(&GenerateOptions {
            word: word(include),
            idea: id(idea),
            ..options(seed)
        }))
    };
    assert!(name("winter", "state-falling-apart", 1).contains("Winter"));
    assert!(name("winter", "clash", 1).ends_with(" Winter"));
    assert!(name("silent", "clash", 1).starts_with("Silent "));
    assert!(name("sleeping", "unfinished-scene", 1).contains("Sle"));
    let typed = |include: &str, form: &str| {
        (0..400)
            .filter(|&seed| {
                name(include, "shifted-saying", seed)
                    .split(' ')
                    .any(|w| w == form)
            })
            .count()
    };
    assert!(typed("wolves", "Wolves") > 200);
    assert!(typed("wolf", "Wolf") > 200);
}

/// What the page's Keep button does: the word of a name goes back as the word to include.
#[test]
fn every_word_of_every_list_can_be_kept() {
    for (index, idea) in table().iter().enumerate() {
        for list in &idea.lists {
            for listed in &list.words {
                for level in idea.templates.iter().map(|t| Some(t.level)).chain([None]) {
                    for chosen in [None, Some(IdeaId(index))] {
                        let include = word(listed.text);
                        let options = GenerateOptions {
                            word: include,
                            idea: chosen,
                            level: chosen.and(level),
                            ..options(7)
                        };
                        // A level the list is not used at can only refuse the chosen idea.
                        let at_level = idea.templates.iter().any(|t| {
                            Some(t.level) == options.level
                                && t.tokens.iter().any(|token| {
                                    matches!(*token, Token::Slot(at) if idea.lists[at].name == list.name)
                                })
                        });
                        if options.level.is_some() && !at_level {
                            continue;
                        }
                        let generated = make(&options);
                        let kept = generated.words().iter().filter(|w| w.included);
                        assert_eq!(kept.count(), 1, "{}: {}", listed.text, text(&generated));
                    }
                }
                // In its own slot the word fits as the list has it.
                let include = Include::new(&IncludedWord::parse(listed.text).unwrap());
                assert!(
                    idea.templates.iter().any(|template| {
                        names_of(idea, template, Some(&include))
                            .iter()
                            .any(|e| e.words.iter().any(|w| w.included && w.text == listed.text))
                    }),
                    "{}",
                    listed.text
                );
            }
        }
    }
}

#[test]
fn a_kept_invented_word_takes_a_slot() {
    let kept = make(&GenerateOptions {
        word: word("Anaros"),
        idea: id("state-falling-apart"),
        ..options(0)
    });
    assert!(text(&kept).ends_with("of Anaros"), "{}", text(&kept));
    // A state falling apart is 2 names in 100.
    let found = (0..2_000).any(|seed| {
        let name = make(&GenerateOptions {
            word: word("Anaros"),
            ..options(seed)
        });
        text(&name) == "Collapse of Anaros"
    });
    assert!(found);
}

#[test]
fn an_invented_word_is_keepable_only_when_keeping_it_would_work() {
    let invented = |options: GenerateOptions| make(&options).words()[0].clone();
    let free = (0..100)
        .map(|seed| make(&options(seed)))
        .find(|g| g.idea().as_str() == "invented-word")
        .unwrap();
    assert!(free.words()[0].keepable);
    let chosen = invented(GenerateOptions {
        idea: id("invented-word"),
        ..options(1)
    });
    let one = invented(GenerateOptions {
        level: Some(Level::One),
        ..options(1)
    });
    assert!(!chosen.keepable && !one.keepable);
}

#[test]
fn refusals_name_what_does_not_fit() {
    let check = |include: Option<&str>, idea: Option<&str>, level: Option<Level>| {
        GenerateOptions {
            word: include.and_then(word),
            idea: idea.and_then(id),
            level,
            ..options(0)
        }
        .check()
    };
    use GenerateError::{LevelDoesNotFit as Level_, WordDoesNotFit as Word_};
    assert_eq!(check(Some("wolf"), Some("invented-word"), None), Err(Word_));
    assert_eq!(check(Some("wolf"), None, Some(Level::One)), Err(Level_));
    // The idea's levels are judged first.
    assert_eq!(
        check(Some("wolf"), Some("invented-word"), Some(Level::One)),
        Err(Word_)
    );
    assert_eq!(
        check(None, Some("clash"), Some(Level::Sentence)),
        Err(Level_)
    );
    assert_eq!(
        check(None, Some("invented-word"), Some(Level::Short)),
        Err(Level_)
    );
    // An adjective has no slot in a state falling apart, and none in a sentence.
    assert_eq!(
        check(Some("gentle"), Some("state-falling-apart"), None),
        Err(Word_)
    );
    assert_eq!(
        check(Some("gentle"), None, Some(Level::Sentence)),
        Err(Level_)
    );
    assert_eq!(
        check(Some("zephyrine"), None, Some(Level::Sentence)),
        Ok(())
    );
    assert_eq!(
        check(Some("zephyrine"), Some("clash"), Some(Level::Short)),
        Ok(())
    );
}

/// ADR-32: whether options are refused does not depend on the seed, and `check` says so.
#[test]
fn check_agrees_with_generate_with_for_every_seed() {
    let words = [
        None,
        Some("wolf"),
        Some("hollow"),
        Some("burn"),
        Some("gently"),
        Some("a"),
        Some("of"),
        Some("soil"),
        Some("Cross"),
        Some("no"),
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
                    word: include.and_then(word),
                    idea,
                    level,
                    ..options(0)
                };
                let checked = options.check();
                for seed in [0, 1, 2, 99, u64::MAX] {
                    options.seed = seed;
                    let result = generate_with(&options).map(drop);
                    assert_eq!(result, checked, "{options:?}");
                }
                if idea.is_none() && level.is_none() {
                    assert_eq!(checked, Ok(()), "{include:?}");
                }
            }
        }
    }
}

#[test]
fn every_level_gives_names_of_its_length() {
    for level in Level::ALL {
        for seed in 0..500 {
            let generated = make(&GenerateOptions {
                level: Some(level),
                ..options(seed)
            });
            let words = text(&generated).split(' ').count();
            let fits = match level {
                Level::One => words == 1,
                Level::Short => words == 2,
                Level::Phrase => (3..=5).contains(&words),
                Level::Sentence => words >= 3,
            };
            assert!(fits && generated.level() == level, "{}", text(&generated));
        }
    }
}

/// The page shows these: each must be a name the generator can make.
#[test]
fn the_examples_of_the_ideas_and_levels_can_be_made() {
    let invented: HashSet<String> = (0..20_000).map(|seed| invented_word(seed).word).collect();
    for (index, idea) in table().iter().enumerate() {
        let made = if idea.invented {
            invented.contains(idea.example)
        } else {
            plain_names(index)
                .iter()
                .flatten()
                .any(|e| e.text() == idea.example)
        };
        assert!(made, "{}: {}", idea.id, idea.example);
    }
    for level in levels() {
        let made = match level.id {
            "one" => invented.contains(level.example),
            _ => every_plain_name().any(|(index, e)| {
                let level_of = |e: &Entry| {
                    index
                        .templates
                        .iter()
                        .any(|t| t.level.as_str() == level.id && t.tokens.len() == e.words.len())
                };
                e.text() == level.example && level_of(e)
            }),
        };
        assert!(made, "{}: {}", level.id, level.example);
    }
}

#[test]
fn the_tries_of_a_request_avoid_earlier_ideas() {
    let avoid = vec![IdeaId(0), IdeaId(1)];
    for seed in 0..500 {
        let generated = make(&GenerateOptions {
            avoid: avoid.clone(),
            ..options(seed)
        });
        assert!(!avoid.contains(&generated.idea()));
    }
    // Dropped when nothing else is left, and ignored with a chosen idea.
    let all: Vec<IdeaId> = (0..table().len()).map(IdeaId).collect();
    for seed in 0..50 {
        let avoiding = GenerateOptions {
            avoid: all.clone(),
            ..options(seed)
        };
        assert_eq!(make(&avoiding).name(), make(&options(seed)).name());
        let chosen = GenerateOptions {
            idea: id("clash"),
            avoid: all.clone(),
            ..options(seed)
        };
        assert_eq!(make(&chosen).idea().as_str(), "clash");
    }
    // Only invented words have one word: avoiding them leaves nothing.
    let one = GenerateOptions {
        level: Some(Level::One),
        avoid: vec![IdeaId(0)],
        ..options(1)
    };
    assert_eq!(make(&one).idea(), IdeaId(0));
}

/// A template with few names is drawn less than its share of the templates, and more often
/// per name than a template with many. A whole name is a template with one name.
#[test]
fn a_small_template_is_not_drawn_as_often_as_a_big_one() {
    let mut calm = 0;
    let mut dust = 0;
    let mut templated = 0;
    for seed in 0..20_000 {
        let generated = make(&GenerateOptions {
            idea: id("shifted-saying"),
            ..options(seed)
        });
        if generated.words().iter().all(|w| !w.keepable) {
            continue;
        }
        templated += 1;
        let name = text(&generated);
        calm += u32::from(name.starts_with("Before the "));
        dust += u32::from(name.split(' ').nth(1) == Some("Before"));
    }
    // The templates weigh 16.7 and the 99 whole names 99: the templates get about 14% of
    // 20,000. "Before the {before}" (3 names) weighs 1.7 and "{dust} Before {dust}" (16) 4.
    assert!((2_650..3_100).contains(&templated), "{templated}");
    assert!((230..350).contains(&calm), "{calm}");
    assert!((590..750).contains(&dust), "{dust}");
}

#[test]
fn the_same_seed_and_options_give_the_same_name() {
    for seed in [0, 1, 42, u64::MAX] {
        assert_eq!(generate_name(seed), generate_name(seed));
        assert_eq!(text(&make(&options(seed))), generate_name(seed).as_str());
    }
}

#[test]
fn known_seeds_give_pinned_names() {
    // Pins the PRNG, the ideas and their words together: a change to any of them changes these
    // names, and should be deliberate.
    let names: Vec<String> = (0..5)
        .map(|s| generate_name(s).as_str().to_owned())
        .collect();
    assert_eq!(names, PINNED);
}

const PINNED: [&str; 5] = [
    "Something Borrowed",
    "Everybody Burned",
    "Fracture of Shame",
    "Morydi",
    "Weekend at the Lemon",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_options_give_a_valid_name_with_the_word_or_a_refusal(
        seed in any::<u64>(),
        include in "\\PL{1,20}|wolf|Dust|a",
        idea in proptest::option::of(0..ideas().len()),
        level in proptest::option::of(0..4_usize),
    ) {
        let options = GenerateOptions {
            seed,
            word: IncludedWord::parse(&include).ok(),
            idea: idea.map(IdeaId),
            level: level.map(|i| Level::ALL[i]),
            avoid: vec![],
        };
        match generate_with(&options) {
            Ok(generated) => {
                prop_assert_eq!(options.check(), Ok(()));
                let name = generated.name();
                prop_assert_eq!(&BandName::parse(name.as_str()).unwrap(), name);
                if options.word.is_some() {
                    prop_assert_eq!(generated.words().iter().filter(|w| w.included).count(), 1);
                }
            }
            Err(error) => {
                prop_assert_eq!(options.check(), Err(error));
                prop_assert!(options.idea.is_some() || options.level.is_some());
            }
        }
    }
}

/// ADR-48: a word that names a group of people is refused, however the options ask for it.
#[test]
fn a_word_that_names_a_group_of_people_is_refused_for_every_seed() {
    let ideas: Vec<Option<IdeaId>> = [None]
        .into_iter()
        .chain((0..table().len()).map(|i| Some(IdeaId(i))))
        .collect();
    let levels: Vec<Option<Level>> = [None].into_iter().chain(Level::ALL.map(Some)).collect();
    for include in [
        "jew",
        "Jews",
        "JEWISH",
        "muslim",
        "mUsLiMs",
        "christian",
        "Christians",
        "arab",
        "Arabs",
        "mexican",
        "Mexicans",
        "immigrant",
        "immigrants",
        "refugee",
        "Refugees",
        "gay",
        "gays",
        "lesbian",
        "lesbians",
        "transgender",
        "disabled",
        "autistic",
        "blacks",
        "Māori",
    ] {
        for &idea in &ideas {
            for &level in &levels {
                let mut options = GenerateOptions {
                    word: word(include),
                    idea,
                    level,
                    ..options(0)
                };
                let refused = Err(GenerateError::WordNamesGroup);
                assert_eq!(options.check(), refused, "{include}");
                for seed in [0, 1, 99, u64::MAX] {
                    options.seed = seed;
                    let result = generate_with(&options).map(drop);
                    assert_eq!(result, refused, "{options:?}");
                }
            }
        }
    }
}

/// Words with another common meaning, historic peoples and general words stay.
#[test]
fn a_word_that_names_no_group_still_gives_a_name() {
    for include in [
        "wolf", "Viking", "Romans", "Spartan", "women", "children", "king", "polish", "turkey",
        "black", "white", "blind", "alien", "pagan",
    ] {
        let options = GenerateOptions {
            word: word(include),
            ..options(3)
        };
        assert_eq!(options.check(), Ok(()), "{include}");
        assert!(make(&options).words().iter().any(|w| w.included));
    }
}

/// Else the word of a name could not be kept.
#[test]
fn no_word_of_an_idea_names_a_group_of_people() {
    let words = table()
        .iter()
        .flat_map(|idea| &idea.lists)
        .flat_map(|list| &list.words);
    for listed in words {
        assert!(!names_group(listed.text), "{}", listed.text);
    }
}

/// ADR-52: names of leading Nazis, of the camps and the like are refused, in every form, however
/// the options ask for them.
#[test]
fn a_refused_word_is_refused_for_every_seed() {
    let ideas: Vec<Option<IdeaId>> = [None]
        .into_iter()
        .chain((0..table().len()).map(|i| Some(IdeaId(i))))
        .collect();
    let levels: Vec<Option<Level>> = [None].into_iter().chain(Level::ALL.map(Some)).collect();
    for include in [
        "hitler",
        "HITLER",
        "Hitlers",
        "himmler",
        "Göring",
        "goering",
        "nazi",
        "Nazis",
        "nazism",
        "neonazi",
        "auschwitz",
        "Auschwitz",
        "Sobibór",
        "Ravensbrück",
        "holocaust",
        "Shoah",
        "genocide",
        "genocidal",
        "swastika",
        "Gestapo",
        "kkk",
    ] {
        for &idea in &ideas {
            for &level in &levels {
                let mut options = GenerateOptions {
                    word: word(include),
                    idea,
                    level,
                    ..options(0)
                };
                let refused = Err(GenerateError::WordRefused);
                assert_eq!(options.check(), refused, "{include}");
                for seed in [0, 1, u64::MAX] {
                    options.seed = seed;
                    assert_eq!(generate_with(&options).map(drop), refused, "{options:?}");
                    assert_eq!(generate_list(&options, 20).map(drop), refused);
                }
            }
        }
    }
}

#[test]
fn a_word_near_a_refused_one_still_gives_a_name() {
    for include in [
        "frank",
        "goring",
        "hess",
        "funk",
        "speer",
        "streicher",
        "rosenberg",
        "dora",
        "bergen",
        "genesis",
        "gestalt",
        "grape",
        "drape",
        "scrape",
        "therapist",
        "abuse",
        "assault",
        "touch",
        "groom",
        "violate",
        "force",
        "linchpin",
        "sodom",
        "sodomy",
        "swan",
        "holy",
        "camp",
        "gas",
        "ss",
    ] {
        let options = GenerateOptions {
            word: word(include),
            ..options(3)
        };
        assert_eq!(options.check(), Ok(()), "{include}");
        assert!(make(&options).words().iter().any(|w| w.included));
    }
}

/// Else the word of a name could not be kept, or a whole name would say it.
#[test]
fn no_word_of_the_ideas_is_refused() {
    let listed = table()
        .iter()
        .flat_map(|idea| &idea.lists)
        .flat_map(|list| &list.words)
        .map(|w| w.text);
    let fixed = table()
        .iter()
        .flat_map(|idea| &idea.templates)
        .flat_map(|t| &t.tokens)
        .filter_map(|token| match *token {
            Token::Fixed(word) => Some(word),
            Token::Slot(_) => None,
        });
    for word in listed.chain(fixed) {
        assert!(!is_refused_word(word) && !names_group(word), "{word}");
    }
}

/// A band's name that the sunny side can spell, with its own words or a typed one.
#[test]
fn wolf_parade_never_comes_out() {
    assert!(
        !names_of_idea("sunny-side")
            .iter()
            .any(|n| n == "Wolf Parade")
    );
    for include in ["wolf", "parade"] {
        assert!(!every_name_with(include).iter().any(|n| n == "Wolf Parade"));
    }
}

/// The verbs of the small story, plain and past (ADR-54).
const VERBS: [(&str, &str); 13] = [
    ("Dance", "Danced"),
    ("Sing", "Sang"),
    ("Run", "Ran"),
    ("Sleep", "Slept"),
    ("Fall", "Fell"),
    ("Wait", "Waited"),
    ("Laugh", "Laughed"),
    ("Swim", "Swam"),
    ("Drive", "Drove"),
    ("Whisper", "Whispered"),
    ("Think", "Thought"),
    ("Disappear", "Disappeared"),
    ("Burn", "Burned"),
];

#[test]
fn a_small_story_is_each_of_its_patterns_with_each_of_its_verbs() {
    let mut expected = Vec::new();
    for (plain, past) in VERBS {
        expected.extend([
            (format!("Robots Can't {plain}"), Level::Sentence),
            (format!("Teach Me to {plain}"), Level::Sentence),
            (format!("The Night We {past}"), Level::Phrase),
            (format!("The Summer I {past}"), Level::Phrase),
            (format!("Too Shy to {plain}"), Level::Phrase),
            (format!("{plain} Before Breakfast"), Level::Sentence),
            (format!("Don't Forget to {plain}"), Level::Sentence),
            (format!("Everybody {past}"), Level::Short),
            (format!("Nobody Told Me to {plain}"), Level::Sentence),
            (format!("{plain} in the Kitchen"), Level::Sentence),
        ]);
    }
    // A song of that name.
    expected.retain(|(name, _)| name != "Don't Forget to Dance");
    let index = IdeaId::parse("small-story").unwrap().0;
    let mut made: Vec<(String, Level)> = table()[index]
        .templates
        .iter()
        .zip(plain_names(index))
        .flat_map(|(t, names)| names.iter().map(|e| (e.text(), t.level)))
        .collect();
    made.sort_by(|a, b| a.0.cmp(&b.0));
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(made, expected);
}

#[test]
fn a_fixed_word_with_an_apostrophe_is_shown_as_written_and_is_not_kept() {
    for (start, fixed) in [("Robots Can't ", "Can't"), ("Don't Forget to ", "Don't")] {
        let generated = (0..2_000)
            .map(|seed| {
                make(&GenerateOptions {
                    idea: id("small-story"),
                    ..options(seed)
                })
            })
            .find(|g| text(g).starts_with(start))
            .unwrap_or_else(|| panic!("no {start}"));
        let word = generated.words().iter().find(|w| w.text == fixed).unwrap();
        assert!(!word.keepable && !word.included);
        assert!(!generated.content_words().iter().any(|w| w.contains('\'')));
    }
}

/// The names of the small story that hold `include`, sorted.
fn small_stories_with(include: &str) -> Vec<String> {
    let include = Include::new(&word(include).unwrap());
    let idea = &table()[IdeaId::parse("small-story").unwrap().0];
    let mut names: Vec<String> = idea
        .templates
        .iter()
        .flat_map(|t| names_of(idea, t, Some(&include)))
        .map(|e| e.text())
        .collect();
    names.sort();
    names
}

/// A typed verb takes the plain and the past slots in that form; a word that is no verb takes
/// none.
#[test]
fn a_typed_verb_takes_the_slots_of_a_small_story_in_the_right_form() {
    let all = |plain: &str, past: &str| {
        let mut names = vec![
            format!("Robots Can't {plain}"),
            format!("Teach Me to {plain}"),
            format!("The Night We {past}"),
            format!("The Summer I {past}"),
            format!("Too Shy to {plain}"),
            format!("{plain} Before Breakfast"),
            format!("Don't Forget to {plain}"),
            format!("Everybody {past}"),
            format!("Nobody Told Me to {plain}"),
            format!("{plain} in the Kitchen"),
        ];
        names.retain(|name| name != "Don't Forget to Dance");
        names.sort();
        names
    };
    for (include, plain, past) in [
        ("dance", "Dance", "Danced"),
        ("danced", "Dance", "Danced"),
        ("dancing", "Dance", "Danced"),
        ("dances", "Dance", "Danced"),
        ("sing", "Sing", "Sang"),
        ("sang", "Sing", "Sang"),
        ("run", "Run", "Ran"),
        ("walk", "Walk", "Walked"),
        ("kiss", "Kiss", "Kissed"),
        ("love", "Love", "Loved"),
        ("sleep", "Sleep", "Slept"),
        // A verb and a noun.
        ("whisper", "Whisper", "Whispered"),
        ("cook", "Cook", "Cooked"),
    ] {
        assert_eq!(small_stories_with(include), all(plain, past), "{include}");
        let chosen = GenerateOptions {
            word: word(include),
            idea: id("small-story"),
            ..options(0)
        };
        assert_eq!(chosen.check(), Ok(()), "{include}");
        // Without an idea, it comes up.
        assert!(
            (0..200).any(|seed| {
                let generated = make(&GenerateOptions {
                    word: word(include),
                    ..options(seed)
                });
                generated.idea().as_str() == "small-story"
                    && generated.words().iter().any(|w| w.included)
            }),
            "{include}"
        );
    }
}

/// A noun, an adjective and an unknown word, which is a noun, are no verbs.
#[test]
fn a_word_that_is_no_verb_has_no_small_story() {
    for include in ["wolf", "golden", "zephyrine"] {
        let mut chosen = GenerateOptions {
            word: word(include),
            idea: id("small-story"),
            ..options(0)
        };
        assert_eq!(
            chosen.check(),
            Err(GenerateError::WordDoesNotFit),
            "{include}"
        );
        chosen.idea = None;
        for seed in 0..300 {
            chosen.seed = seed;
            assert_ne!(make(&chosen).idea().as_str(), "small-story", "{include}");
        }
    }
}

/// A typed verb that is a fixed word of a pattern is not set next to it.
#[test]
fn a_typed_verb_is_not_a_fixed_word_twice() {
    let names = small_stories_with("teach");
    assert!(names.iter().any(|n| n == "Too Shy to Teach"), "{names:?}");
    assert!(!names.iter().any(|n| n == "Teach Me to Teach"), "{names:?}");
}

/// ADR-54: the words for rape, sexual abuse and lynching, in all their forms.
const ABUSE: [&str; 52] = [
    "rape",
    "rapes",
    "Raped",
    "raping",
    "rapist",
    "rapists",
    "raper",
    "rapers",
    "rapey",
    "gangrape",
    "gangrapes",
    "gangraped",
    "gangraping",
    "gangrapist",
    "gangrapists",
    "molest",
    "molests",
    "molested",
    "molesting",
    "molester",
    "molesters",
    "molestation",
    "molestations",
    "pedophile",
    "pedophiles",
    "pedophilia",
    "Paedophile",
    "paedophiles",
    "paedophilia",
    "pedo",
    "paedos",
    "pederast",
    "pederasty",
    "incest",
    "incestuous",
    "jailbait",
    "lynch",
    "LYNCH",
    "lynches",
    "lynched",
    "lynching",
    "lynchings",
    "lyncher",
    "lynchers",
    "sodomize",
    "sodomizes",
    "Sodomized",
    "sodomizing",
    "sodomise",
    "sodomises",
    "sodomised",
    "sodomising",
];

#[test]
fn a_word_for_sexual_violence_or_lynching_is_refused_for_every_seed() {
    let ideas: Vec<Option<IdeaId>> = [None]
        .into_iter()
        .chain((0..table().len()).map(|i| Some(IdeaId(i))))
        .collect();
    for include in ABUSE {
        for &idea in &ideas {
            let mut options = GenerateOptions {
                word: word(include),
                idea,
                ..options(0)
            };
            let refused = Err(GenerateError::WordRefused);
            assert_eq!(options.check(), refused, "{include}");
            for seed in [0, 1, u64::MAX] {
                options.seed = seed;
                assert_eq!(generate_with(&options).map(drop), refused, "{options:?}");
                assert_eq!(generate_list(&options, 20).map(drop), refused);
            }
        }
    }
}

/// Every everyday verb, in each of its forms, is that verb in the plain and the past slots
/// (ADR-54). "see" also has the form of another verb ("saw"), which gives its names besides.
#[test]
fn every_form_of_an_everyday_verb_gives_its_plain_and_past_names() {
    let title = |word: &str| word[..1].to_uppercase() + &word[1..];
    for verb in everyday_verbs() {
        for &form in &verb.forms {
            if is_refused_word(form) {
                continue;
            }
            let names = small_stories_with(form);
            for name in [
                format!("Too Shy to {}", title(verb.base)),
                format!("The Night We {}", title(verb.past)),
            ] {
                assert!(names.contains(&name), "{form}: {name} not in {names:?}");
            }
        }
    }
}

/// A verb that is practically only a verb is no noun; one that is a noun too gives both.
#[test]
fn an_everyday_verb_is_a_noun_only_where_it_is_one() {
    let ideas_of = |include: &str| -> HashSet<&str> {
        (0..300)
            .map(|seed| {
                let generated = make(&GenerateOptions {
                    word: word(include),
                    ..options(seed)
                });
                generated.idea().as_str()
            })
            .collect()
    };
    let verb_ideas = HashSet::from(["small-story", "unfinished-scene"]);
    for include in [
        "eat",
        "eats",
        "eating",
        "ate",
        "eaten",
        "forget",
        "remember",
        "believe",
        "know",
        "begin",
        "lose",
        "hear",
        "speak",
        "kill",
        "think",
        "thought",
        "wait",
        "waited",
        "disappear",
        "disappeared",
        "fought",
        "cried",
    ] {
        let ideas = ideas_of(include);
        // "wait" is a noun too.
        if include == "wait" {
            assert!(ideas.contains("sunny-side"), "{include}: {ideas:?}");
        } else if include != "waited" {
            assert!(ideas.is_subset(&verb_ideas), "{include}: {ideas:?}");
        }
        assert!(ideas.contains("small-story"), "{include}: {ideas:?}");
    }
    for include in [
        "dream", "dreams", "play", "fight", "cry", "rest", "call", "drink", "look", "touch", "end",
    ] {
        let ideas = ideas_of(include);
        for idea in ["small-story", "shifted-saying", "sunny-side"] {
            assert!(ideas.contains(idea), "{include}: {ideas:?}");
        }
    }
}

#[test]
fn dont_forget_to_forget_never_comes_out() {
    for include in ["forget", "forgot", "forgets", "forgetting", "forgotten"] {
        let names = small_stories_with(include);
        assert!(names.iter().any(|n| n == "Too Shy to Forget"), "{names:?}");
        assert!(
            !names.iter().any(|n| n == "Don't Forget to Forget"),
            "{names:?}"
        );
    }
}

/// Titles that the small story could spell, with its own verbs or a typed one.
#[test]
fn a_well_known_title_of_the_small_story_never_comes_out() {
    for (include, title) in [
        ("dance", "Don't Forget to Dance"),
        ("hurt", "Everybody Hurt"),
        ("meet", "The Night We Met"),
    ] {
        let names = small_stories_with(include);
        assert!(!names.is_empty(), "{include}");
        assert!(!names.iter().any(|n| n == title), "{title}");
    }
}
