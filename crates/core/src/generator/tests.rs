//! Tests of the ideas and of the flow from the options to a name (SPEC §6.5, ADR-47).

use std::collections::{HashMap, HashSet};

use proptest::prelude::*;

use super::ideas::{Idea, Kind, Token, table};
use super::include::Include;
use super::lexicon::lexicon;
use super::names::{Entry, is_person, names_of, plain_names};
use super::safety::{is_avoided, is_skin_colour, names_group};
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

/// The default draw over 10,000 seeds, as the site makes it without a word, idea or level (M10.11).
fn default_draw() -> Vec<GeneratedName> {
    (0..10_000).map(|seed| make(&options(seed))).collect()
}

#[test]
fn the_default_draw_seldom_repeats_a_name() {
    let distinct: HashSet<String> = default_draw().iter().map(text).collect();
    assert!(distinct.len() >= 8_500, "{} distinct names", distinct.len());
}

#[test]
fn no_content_word_takes_over_the_default_draw() {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for name in default_draw() {
        for word in name.content_words() {
            *counts.entry(word.clone()).or_default() += 1;
        }
    }
    let (word, count) = counts.iter().max_by_key(|&(_, count)| *count).unwrap();
    assert!(*count <= 120, "{word:?} is in {count} of 10,000 names");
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
        // Only a saying that names a list twice repeats a word.
        if words.iter().collect::<HashSet<_>>().len() != words.len() {
            assert_eq!(idea.id, "shifted-saying", "{text}");
            assert_eq!(words[1], "before", "{text}");
        }
        count += 1;
    }
    assert!(count > 30_000, "{count} names");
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
    const ALLOWED: [(&str, &str); 6] = [
        (
            "architecture",
            "blocked as a dull word for the lists; here it falls apart",
        ),
        (
            "bleed",
            "blocked as a bodily verb for the lists; here it is what a band does before it is over",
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
                Kind::Noun | Kind::Plural => "n",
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
        ideas().len() - 1,
        "all but the invented word: {taken:?}"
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
    // Without an idea the kept word goes into a name of any idea that has a slot for it.
    let found = (0..200).any(|seed| {
        let name = make(&GenerateOptions {
            word: word("Anaros"),
            ..options(seed)
        });
        text(&name).ends_with(" of Anaros")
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
/// per name than a template with many.
#[test]
fn a_small_template_is_not_drawn_as_often_as_a_big_one() {
    let mut roads = 0;
    let mut dust = 0;
    for seed in 0..5_000 {
        let name = text(&make(&GenerateOptions {
            idea: id("shifted-saying"),
            ..options(seed)
        }));
        roads += u32::from(name.ends_with(" Lead Under"));
        dust += u32::from(name.split(' ').nth(1) == Some("Before"));
    }
    // 9 and 100 names of 236: by the square root about 7% and 24%. An even draw of templates
    // would give each 11%, an even draw of names 4% and 42%.
    assert!((280..430).contains(&roads), "{roads}");
    assert!((1_000..1_350).contains(&dust), "{dust}");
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
    "Merciful Attrition",
    "Amnesia of Bliss",
    "Sacrament of Sadness",
    "Morydi",
    "Machinery of Mercy",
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
