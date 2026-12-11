//! The tool against an excerpt of Open English WordNet (tests/fixtures) and a few SCOWL
//! levels: mapping, forms, filters and the blocklist. No network, no full dictionary.

use std::fs::File;
use std::io::BufReader;

use wordlist::blocklist::{self, Blocklist};
use wordlist::keep;
use wordlist::lists::{Context, Lists, Noun};
use wordlist::scowl::Levels;
use wordlist::wordnet::{self, WordNet};

/// SCOWL levels of the words the fixture is about and of their forms: `level word`.
const LEVELS: &str = "\
20 wolf
35 wolves
35 lantern
35 lanterns
20 jacket
20 jackets
20 harbor
20 harbors
20 fox
20 foxes
20 lady
20 ladies
35 sorrow
20 midnight
10 snow
10 moon
20 moons
10 hour
10 hours
20 bank
20 banks
20 heart
20 hearts
20 sword
20 swords
35 wizard
35 wizards
35 accountant
35 accountants
20 sheep
10 water
10 rose
20 roses
10 sleep
10 sleeps
10 slept
10 sleeping
20 dance
20 dances
20 danced
20 dancing
10 stop
10 stops
10 stopped
10 stopping
20 carry
20 carries
20 carried
20 carrying
20 kill
20 kills
20 killed
20 killing
20 buy
20 wander
20 wanders
20 wandered
20 wandering
35 velvet
20 hollow
35 assigned
20 black
20 quiet
20 lady
80 gave
80 given
20 give
20 gives
20 giving
20 sheep
95 hearts
20 sea
20 seas
20 ghost
20 ghosts
20 wake
20 wakes
20 woke
20 waking
20 bring
20 gringo
20 gringos
20 ghetto
20 ghettos
20 sweatshop
20 sweatshops
20 flabby
20 swine
20 swines
20 deer
20 deers
20 paranoid
20 crucifix
20 crucifixes
20 brings
20 brought
20 bringing
35 softly
10 slowly
20 very
20 often
20 flop
";

fn wordnet() -> WordNet {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/wordnet-excerpt.xml"
    );
    wordnet::read(BufReader::new(File::open(path).expect("the fixture"))).expect("a valid file")
}

fn levels() -> Levels {
    let mut levels = Levels::default();
    for line in LEVELS.lines() {
        let (level, word) = line.split_once(' ').expect("`level word`");
        levels.add(level.parse().expect("a level"), word.as_bytes());
    }
    levels
}

fn build_with(blocklist: &str, pins: &[Noun]) -> Lists {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::parse(blocklist).expect("a valid blocklist");
    Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins,
    }
    .build()
    .expect("the lists")
}

fn build() -> Lists {
    build_with(blocklist::COMMITTED, &[])
}

fn noun_line(lists: &Lists, word: &str) -> Option<String> {
    lists
        .noun_lines()
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
}

fn verb_line(lists: &Lists, word: &str) -> Option<String> {
    lists
        .verb_lines()
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
}

#[test]
fn nouns_get_kinds_from_their_wordnet_category() {
    let lists = build();
    for (word, line) in [
        ("wolf", "wolf wolves | creature"),
        ("sea", "sea seas | place nature"),
        ("wizard", "wizard wizards | person"),
        ("hour", "hour hours | time"),
    ] {
        assert_eq!(noun_line(&lists, word).as_deref(), Some(line), "{word}");
    }
}

#[test]
fn mass_nouns_have_no_plural() {
    let lists = build();
    for (word, line) in [
        ("snow", "snow | nature"),
        ("midnight", "midnight | time"),
        ("sorrow", "sorrow | abstract"),
    ] {
        assert_eq!(noun_line(&lists, word).as_deref(), Some(line), "{word}");
    }
}

#[test]
fn everyday_things_are_plain_and_evocative_ones_are_not() {
    let lists = build();
    assert_eq!(
        noun_line(&lists, "jacket").as_deref(),
        Some("jacket jackets | object plain")
    );
    assert_eq!(
        noun_line(&lists, "lantern").as_deref(),
        Some("lantern lanterns | object")
    );
    assert_eq!(
        noun_line(&lists, "harbor").as_deref(),
        Some("harbor harbors | place")
    );
}

#[test]
fn plurals_follow_wordnet_and_the_spelling_rules() {
    let lists = build();
    assert!(noun_line(&lists, "fox").is_some_and(|l| l.starts_with("fox foxes |")));
    assert!(noun_line(&lists, "lady").is_some_and(|l| l.starts_with("lady ladies |")));
}

#[test]
fn a_word_whose_most_common_sense_is_left_out_is_dropped() {
    let lists = build();
    // `heart` is a body part, `accountant` a job, `ghost` a mental image, `water` a chemical
    // compound, `sheep` has no plural of its own. (`bank` is first a slope in OEWN, and stays.)
    for word in ["heart", "accountant", "ghost", "water", "sheep"] {
        assert_eq!(noun_line(&lists, word), None, "{word}");
    }
}

#[test]
fn verbs_get_four_forms_and_uses_from_their_frames() {
    let lists = build();
    assert_eq!(
        verb_line(&lists, "sleep").as_deref(),
        Some("sleep sleeps slept sleeping | intransitive")
    );
    assert_eq!(
        verb_line(&lists, "stop").as_deref(),
        Some("stop stops stopped stopping | intransitive")
    );
    assert!(
        verb_line(&lists, "carry")
            .is_some_and(|l| l.starts_with("carry carries carried carrying |"))
    );
    // `bring` has no frame with something given in its first senses; `give` is a verb of
    // possession and left out.
    assert_eq!(verb_line(&lists, "give"), None);
    // `buy` is a verb of possession, left out like selling and paying.
    assert_eq!(verb_line(&lists, "buy"), None);
}

#[test]
fn adjectives_are_kept_unless_ending_like_a_participle() {
    let lists = build();
    for word in ["hollow", "quiet", "black"] {
        assert!(lists.adjectives.contains(&word.to_owned()), "{word}");
    }
    assert!(!lists.adjectives.contains(&"assigned".to_owned()));
}

#[test]
fn the_frequency_band_cuts_the_common_and_the_rare() {
    // `quiet` at level20 is in; at 10 or 60 it would be out.
    for (level, kept) in [(10, false), (20, true), (35, true), (60, false)] {
        let wordnet = wordnet();
        let mut levels = Levels::default();
        levels.add(level, b"quiet");
        let blocklist = Blocklist::default();
        let context = Context {
            wordnet: &wordnet,
            levels: &levels,
            blocklist: &blocklist,
            pins: &[],
        };
        let lists = context.build().expect("the lists");
        assert_eq!(
            lists.adjectives.contains(&"quiet".to_owned()),
            kept,
            "level {level}"
        );
    }
}

#[test]
fn everyday_creatures_and_times_may_be_common_but_things_may_not() {
    // `wolf` and `hour` at level 10 stay (creature and time); `jacket` at level 10 goes.
    let wordnet = wordnet();
    let mut levels = levels();
    for word in ["wolf", "jacket", "hour"] {
        levels.add(10, word.as_bytes());
    }
    let blocklist = Blocklist::default();
    let lists = Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
    }
    .build()
    .expect("the lists");
    assert!(noun_line(&lists, "wolf").is_some());
    assert!(noun_line(&lists, "hour").is_some());
    assert!(noun_line(&lists, "jacket").is_none());
}

#[test]
fn blocked_words_are_not_in_any_list() {
    // Without the blocklist `sword` is a noun, `kill` a verb and `black` an adjective, but
    // not through the filters of their own; with it, none of them is in the output.
    let blocked = build_with("a:black\nv:kill\nn:wolf", &[]);
    let open = build_with("", &[]);
    assert!(open.adjectives.contains(&"black".to_owned()));
    assert!(verb_line(&open, "kill").is_some());
    assert!(noun_line(&open, "wolf").is_some());
    assert!(!blocked.adjectives.contains(&"black".to_owned()));
    assert_eq!(verb_line(&blocked, "kill"), None);
    assert_eq!(noun_line(&blocked, "wolf"), None);
}

#[test]
fn no_word_of_the_committed_blocklist_comes_out() {
    let lists = build();
    let list = Blocklist::parse(blocklist::COMMITTED).expect("a valid blocklist");
    let nouns: Vec<String> = lists
        .nouns
        .iter()
        .flat_map(|n| std::iter::once(n.singular.clone()).chain(n.plural.clone()))
        .collect();
    let verbs: Vec<String> = lists.verbs.iter().flat_map(|v| v.forms.clone()).collect();
    for (pos, words) in [
        ('a', &lists.adjectives),
        ('r', &lists.adverbs),
        ('n', &nouns),
        ('v', &verbs),
    ] {
        for word in words {
            assert!(!list.blocks(word, pos), "{word:?} ({pos}) is blocked");
        }
    }
    // And each entry, as written, is a word of the lists it names.
    for (pos, word) in list.entries() {
        let lists_it_covers: Vec<(char, &Vec<String>)> =
            [('a', &lists.adjectives), ('n', &nouns), ('v', &verbs)]
                .into_iter()
                .filter(|(p, _)| pos.is_none_or(|only| only == *p))
                .collect();
        for (p, words) in lists_it_covers {
            assert!(!words.iter().any(|w| w == word), "{word:?} ({p})");
        }
    }
}

#[test]
fn a_blocked_form_blocks_the_whole_word() {
    // `wolves` alone on the list takes `wolf` out with it.
    let lists = build_with("wolves", &[]);
    assert_eq!(noun_line(&lists, "wolf"), None);
}

#[test]
fn pins_come_in_by_hand_and_are_checked_against_the_dictionary() {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::default();
    let check = |text: &str| {
        let pins = keep::parse(text).expect("a pin");
        Context {
            wordnet: &wordnet,
            levels: &levels,
            blocklist: &blocklist,
            pins: &pins,
        }
        .build()
    };
    // `heart` is a body part, left out by the rules, and pinned by hand.
    let lists = check("heart hearts | abstract").expect("a pin");
    assert_eq!(
        noun_line(&lists, "heart").as_deref(),
        Some("heart hearts | abstract")
    );
    assert!(check("zzyzx | abstract").is_err(), "not a WordNet noun");
    assert!(check("wolf wolfs | creature").is_err(), "a wrong plural");
    assert!(keep::parse("wolf | beast").is_err(), "not a kind");
    assert!(keep::parse("wolf").is_err(), "no kinds");
    assert!(keep::parse(keep::COMMITTED).is_ok());
}

#[test]
fn nouns_with_the_plural_of_the_singular_are_dropped_not_given_a_regular_plural() {
    // SCOWL knows `swines` and `deers`; neither is a plural.
    let lists = build();
    for word in ["swine", "deer", "sheep"] {
        assert_eq!(noun_line(&lists, word), None, "{word}");
    }
}

#[test]
fn terms_for_groups_of_people_and_places_of_poverty_or_oppression_are_left_out() {
    let lists = build();
    // `gringo` is a foreigner (a disparaging term), `ghetto` a district, `sweatshop` a factory.
    for word in ["gringo", "ghetto", "sweatshop"] {
        assert_eq!(noun_line(&lists, word), None, "{word}");
    }
}

#[test]
fn body_shaming_adjectives_are_left_out_but_the_mind_and_faith_stay() {
    let lists = build();
    assert!(!lists.adjectives.contains(&"flabby".to_owned()));
    assert!(lists.adjectives.contains(&"paranoid".to_owned()));
    // Religious objects stay (the maintainer's call).
    assert!(noun_line(&lists, "crucifix").is_some());
}

#[test]
fn adverbs_are_manner_words_in_ly_inside_the_band() {
    let lists = build();
    // `softly` is a manner adverb at level 35. `slowly` is level 10, too common; `very` is
    // an adverb of degree and `often` one of frequency; `flop` is a manner adverb that does
    // not end in `ly`.
    assert_eq!(lists.adverb_lines(), ["softly"]);
    for word in ["slowly", "very", "often", "flop"] {
        assert!(!lists.adverbs.contains(&word.to_owned()), "{word}");
    }
    assert!(
        build_with("softly", &[]).adverbs.is_empty(),
        "the blocklist"
    );
}
