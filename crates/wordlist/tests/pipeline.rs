//! The tool against an excerpt of Open English WordNet (tests/fixtures) and a few SCOWL
//! levels: mapping, forms, filters and the blocklist. No network, no full dictionary.

use std::fs::File;
use std::io::BufReader;

use wordlist::blocklist::{self, Blocklist};
use wordlist::boost::Boost;
use wordlist::classes::{self, HandClass, Source};
use wordlist::keep;
use wordlist::lists::{Context, Lists, Noun};
use wordlist::output;
use wordlist::rules;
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
20 star
20 stars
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
20 convey
20 conveys
20 conveyed
20 conveying
20 brought
20 bringing
35 softly
10 slowly
20 very
20 often
20 flop
20 tiny
20 small
20 loud
20 rocky
20 rough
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

/// Classes by hand for the fixture words the attribute and the keywords leave without one:
/// `paranoid` ("suffering from paranoia") and `quiet` ("an absence of agitation") would be left
/// out, and the tests of the filters need them kept.
const HAND: &str = "\
paranoid | mood | a feeling of the mind
quiet | sound | no noise
";

fn hand() -> Vec<HandClass> {
    classes::parse(HAND).expect("a valid hand file")
}

fn build_with(blocklist: &str, pins: &[Noun]) -> Lists {
    build_with_hand(blocklist, pins, &hand()).expect("the lists")
}

fn build_with_hand(blocklist: &str, pins: &[Noun], hand: &[HandClass]) -> Result<Lists, String> {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::parse(blocklist).expect("a valid blocklist");
    Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins,
        classes: hand,
        boost: &Boost::default(),
        themes: &[],
    }
    .build()
}

fn build() -> Lists {
    build_with(blocklist::COMMITTED, &[])
}

/// A list line without its score: the tests of the mapping are about words, kinds and uses.
fn without_score(line: String) -> String {
    let fields: Vec<&str> = line.split('|').map(str::trim).collect();
    assert!(fields.len() >= 2, "{line:?} has no score field");
    fields
        [..fields.len() - 1 - usize::from(fields.last().is_some_and(|f| f.parse::<u8>().is_err()))]
        .join(" | ")
}

fn adjective_line(lists: &Lists, word: &str) -> Option<String> {
    lists
        .adjective_lines()
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
        .map(without_score)
}

fn has_adjective(lists: &Lists, word: &str) -> bool {
    adjective_line(lists, word).is_some()
}

fn noun_line(lists: &Lists, word: &str) -> Option<String> {
    lists
        .noun_lines()
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
        .map(without_score)
}

fn verb_line(lists: &Lists, word: &str) -> Option<String> {
    lists
        .verb_lines()
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
        .map(without_score)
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
    // `buy` is a verb of possession, left out like selling and paying.
    assert_eq!(verb_line(&lists, "buy"), None);
}

#[test]
fn adjectives_are_kept_unless_ending_like_a_participle() {
    let lists = build();
    for word in ["hollow", "quiet", "black"] {
        assert!(has_adjective(&lists, word), "{word}");
    }
    assert!(!has_adjective(&lists, "assigned"));
}

#[test]
fn the_frequency_band_cuts_the_common_and_the_rare() {
    // `loud` at level20 is in; at 10 or 60 it would be out.
    for (level, kept) in [(10, false), (20, true), (35, true), (60, false)] {
        let wordnet = wordnet();
        let mut levels = Levels::default();
        levels.add(level, b"loud");
        let blocklist = Blocklist::default();
        let context = Context {
            wordnet: &wordnet,
            levels: &levels,
            blocklist: &blocklist,
            pins: &[],
            classes: &[],
            boost: &Boost::default(),
            themes: &[],
        };
        let lists = context.build().expect("the lists");
        assert_eq!(has_adjective(&lists, "loud"), kept, "level {level}");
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
        classes: &[],
        boost: &Boost::default(),
        themes: &[],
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
    assert!(has_adjective(&open, "black"));
    assert!(verb_line(&open, "kill").is_some());
    assert!(noun_line(&open, "wolf").is_some());
    assert!(!has_adjective(&blocked, "black"));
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
    let adjectives: Vec<String> = lists.adjectives.iter().map(|a| a.word.clone()).collect();
    let adverbs: Vec<String> = lists.adverbs.iter().map(|a| a.word.clone()).collect();
    for (pos, words) in [
        ('a', &adjectives),
        ('r', &adverbs),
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
            [('a', &adjectives), ('n', &nouns), ('v', &verbs)]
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
            classes: &[],
            boost: &Boost::default(),
            themes: &[],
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

/// The fixture levels with `word` at `level` instead of the one it has.
fn levels_with(word: &str, level: u8) -> Levels {
    let mut levels = Levels::default();
    for line in LEVELS.lines() {
        let (at, listed) = line.split_once(' ').expect("`level word`");
        if listed != word {
            levels.add(at.parse().expect("a level"), listed.as_bytes());
        }
    }
    levels.add(level, word.as_bytes());
    levels
}

fn build_with_levels(levels: &Levels) -> Lists {
    let wordnet = wordnet();
    let blocklist = Blocklist::parse(blocklist::COMMITTED).expect("a valid blocklist");
    Context {
        wordnet: &wordnet,
        levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &hand(),
        boost: &Boost::default(),
        themes: &[],
    }
    .build()
    .expect("the lists")
}

#[test]
fn a_plural_rated_rare_by_scowl_is_dropped_and_the_noun_has_none() {
    // `lanterns` is a plural up to level 40; at 50 or 80 the noun is written without one.
    for (level, line) in [
        (35, "lantern lanterns | object"),
        (40, "lantern lanterns | object"),
        (50, "lantern | object"),
        (80, "lantern | object"),
    ] {
        let lists = build_with_levels(&levels_with("lanterns", level));
        assert_eq!(
            noun_line(&lists, "lantern").as_deref(),
            Some(line),
            "plural at level {level}"
        );
    }
}

#[test]
fn a_plural_nobody_writes_is_dropped_whatever_its_level() {
    // The hand list of `NO_PLURAL`: SCOWL rates `cosmoses` and `countrysides` at 35. The word
    // itself must still pass the filters, so it is the rule that is checked here.
    assert!(wordlist::rules::NO_PLURAL.contains(&"cosmos"));
    assert!(wordlist::rules::NO_PLURAL.contains(&"countryside"));
    for word in wordlist::rules::NO_PLURAL {
        assert!(
            word.bytes().all(|b| b.is_ascii_lowercase()),
            "{word} is lowercase letters"
        );
        assert!(!wordlist::forms::plural_is_used(word, Some(20)), "{word}");
    }
}

#[test]
fn only_the_giving_list_gives_giving_and_other_verbs_stay_transitive() {
    let lists = build();
    // On the list: `give` is a verb of possession (left out before) and `bring` has no giving
    // frame in its first senses; both are giving verbs now.
    assert_eq!(
        verb_line(&lists, "give").as_deref(),
        Some("give gives gave giving | transitive giving")
    );
    assert!(
        verb_line(&lists, "bring").is_some_and(|l| l.ends_with("| transitive giving")),
        "{:?}",
        verb_line(&lists, "bring")
    );
    // Off the list: `convey` has a giving frame (`Somebody ----s something to somebody`) in
    // its first sense, so it stays transitive but loses `giving`.
    assert_eq!(
        verb_line(&lists, "convey").as_deref(),
        Some("convey conveys conveyed conveying | transitive")
    );
    // Nothing else has `giving`.
    for line in lists.verb_lines().into_iter().map(without_score) {
        let base = line.split(' ').next().unwrap();
        assert_eq!(
            line.ends_with(" giving"),
            wordlist::rules::GIVING_VERBS.contains(&base),
            "{line}"
        );
    }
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
    assert!(!has_adjective(&lists, "flabby"));
    assert!(has_adjective(&lists, "paranoid"));
    // Religious objects stay (the maintainer's call).
    assert!(noun_line(&lists, "crucifix").is_some());
}

#[test]
fn adverbs_are_manner_words_in_ly_inside_the_band() {
    let lists = build();
    // `softly` is a manner adverb at level 35. `slowly` is level 10, too common; `very` is
    // an adverb of degree and `often` one of frequency; `flop` is a manner adverb that does
    // not end in `ly`.
    let words: Vec<&str> = lists.adverbs.iter().map(|a| a.word.as_str()).collect();
    assert_eq!(words, ["softly"]);
    for word in ["slowly", "very", "often", "flop"] {
        assert!(!words.contains(&word), "{word}");
    }
    assert!(
        build_with("softly", &[]).adverbs.is_empty(),
        "the blocklist"
    );
}

// Adjective classes (M6.6, ADR-30).

fn classes_of(lists: &Lists, word: &str) -> Option<String> {
    adjective_line(lists, word).and_then(|line| {
        line.split_once(" | ")
            .map(|(_, classes)| classes.to_owned())
    })
}

fn source_of(lists: &Lists, word: &str) -> Option<Source> {
    lists
        .adjectives
        .iter()
        .find(|a| a.word == word)
        .map(|a| a.source)
}

#[test]
fn the_attribute_of_the_first_sense_gives_the_classes() {
    // `loud` is a value of `volume`, which is sound.
    let lists = build();
    assert_eq!(classes_of(&lists, "loud").as_deref(), Some("sound"));
    assert_eq!(source_of(&lists, "loud"), Some(Source::Attribute));
}

#[test]
fn a_satellite_reaches_the_attribute_of_its_head_through_similar() {
    let wordnet = wordnet();
    // `tiny` has no attribute of its own, `small` (its head) has `size`.
    let tiny = wordnet.synsets.get("oewn-01395201-s").expect("tiny");
    assert!(tiny.attributes.is_empty());
    assert_eq!(tiny.similar, ["oewn-01394303-a"]);
    let attribute = wordnet.attribute("oewn-01395201-s").expect("an attribute");
    assert_eq!(attribute.lemmas, ["size"]);
    assert_eq!(attribute.head.as_deref(), Some("oewn-01394303-a"));
    // The head itself has it directly.
    let own = wordnet.attribute("oewn-01394303-a").expect("an attribute");
    assert_eq!(own.head, None);

    let lists = build_with_hand("", &[], &[]).expect("the lists");
    assert_eq!(classes_of(&lists, "tiny").as_deref(), Some("size"));
    assert_eq!(source_of(&lists, "tiny"), Some(Source::Attribute));
    assert_eq!(source_of(&lists, "small"), Some(Source::Attribute));
}

#[test]
fn the_definition_gives_the_classes_when_the_attribute_does_not() {
    // `rocky` is similar to `rough`, which has no attribute; its definition has "rocks".
    let lists = build_with_hand("", &[], &[]).expect("the lists");
    assert_eq!(classes_of(&lists, "rocky").as_deref(), Some("texture"));
    assert_eq!(source_of(&lists, "rocky"), Some(Source::Definition));
    // `rough`: "irregular surface".
    assert_eq!(classes_of(&lists, "rough").as_deref(), Some("texture"));
}

#[test]
fn the_keywords_are_whole_words_in_the_first_clause_and_at_most_two_classes() {
    let found = |definition: &str| -> Vec<&str> {
        classes::definition_classes(definition)
            .into_iter()
            .map(|(class, _)| class)
            .collect()
    };
    assert_eq!(found("abounding in rocks or stones"), ["texture"]);
    // A stem does not match inside a longer word: `sing` is not in `single`.
    assert_eq!(found("being the only one; single"), Vec::<&str>::new());
    // Only the clause before the first `;` counts, and not what is in brackets.
    assert_eq!(found("lacking; of a bright colour"), Vec::<&str>::new());
    assert_eq!(found("lacking heat; of a bright colour"), ["temperature"]);
    assert_eq!(found("(of a bright colour) lacking"), Vec::<&str>::new());
    // The first two classes by position in the clause: sad, then cold, then loud.
    assert_eq!(found("sad and cold and loud"), ["mood", "temperature"]);
    assert_eq!(found("very small"), ["size"]);
}

#[test]
fn the_hand_file_wins_over_the_other_sources() {
    let hand =
        classes::parse("loud | mood | felt more than heard\ntiny | size mood | small and shy\n")
            .expect("a hand file");
    let lists = build_with_hand("", &[], &hand).expect("the lists");
    assert_eq!(classes_of(&lists, "loud").as_deref(), Some("mood"));
    assert_eq!(source_of(&lists, "loud"), Some(Source::Hand));
    assert_eq!(classes_of(&lists, "tiny").as_deref(), Some("size mood"));
    // `none` takes the word out although the attribute gives it a class.
    let hand = classes::parse("loud | none | too plain\n").expect("a hand file");
    let lists = build_with_hand("", &[], &hand).expect("the lists");
    assert!(!has_adjective(&lists, "loud"));
    // A hand file also gives a class to a word that has none.
    let lists = build_with_hand("", &[], &[]).expect("the lists");
    assert!(!has_adjective(&lists, "paranoid"));
    assert_eq!(source_of(&build(), "paranoid"), Some(Source::Hand));
}

#[test]
fn an_adjective_without_a_class_is_left_out() {
    // `paranoid` ("suffering from paranoia") matches no keyword, and has no attribute.
    let lists = build_with_hand("", &[], &[]).expect("the lists");
    assert!(!has_adjective(&lists, "paranoid"));
    assert!(has_adjective(&lists, "loud"));
    // The tool counts it among the words it dropped, and says why.
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::default();
    let context = Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &[],
        boost: &Boost::default(),
        themes: &[],
    };
    let entry = wordnet
        .entries
        .iter()
        .find(|e| e.lemma == "paranoid")
        .expect("paranoid");
    assert_eq!(context.adjective(entry), Err("no class"));
}

#[test]
fn a_line_of_the_hand_file_must_name_an_adjective_the_tool_keeps() {
    for line in [
        "zzyzx | mood | not in WordNet",
        "wolf | mood | a noun",
        "assigned | mood | a participle, left out by its ending",
        "flabby | mood | left out for describing a body",
    ] {
        let hand = classes::parse(line).expect("a hand file");
        let result = build_with_hand("", &[], &hand);
        assert!(result.is_err(), "{line}");
    }
    // A blocked word is not kept either.
    let hand = classes::parse("black | light | colour").expect("a hand file");
    assert!(build_with_hand("a:black", &[], &hand).is_err());
}

#[test]
fn the_hand_file_format_is_checked() {
    assert!(classes::parse("loud | sound | a reason").is_ok());
    assert!(classes::parse("loud | none | a reason").is_ok());
    assert!(classes::parse("# a comment\n\nloud | sound mood | a reason\n").is_ok());
    for bad in [
        "loud | sound",
        "loud | sound |",
        "loud | | a reason",
        "loud | glow | a reason",
        "loud | sound sound | a reason",
        "loud | sound | a | reason",
        "Loud | sound | a reason",
        "loud | sound | one\nloud | mood | two",
    ] {
        assert!(classes::parse(bad).is_err(), "{bad:?}");
    }
    // The classes are kept in the order of the list, whatever the order in the file.
    let hand = classes::parse("loud | mood sound | a reason").expect("a hand file");
    assert_eq!(hand[0].classes, ["sound", "mood"]);
    assert!(
        classes::parse(classes::COMMITTED).is_ok(),
        "the committed file"
    );
}

#[test]
fn the_adjective_list_has_a_class_on_every_line() {
    let lists = build();
    let text = output::adjectives(&lists);
    assert!(text.contains("# One adjective per line:   word | classes"));
    assert!(text.contains("light temperature texture sound age size mood character sacred"));
    let entries: Vec<String> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| without_score(l.to_owned()))
        .collect();
    assert_eq!(
        entries,
        [
            "black | light",
            "hollow | texture",
            "loud | sound",
            "paranoid | mood",
            "quiet | sound",
            "rocky | texture",
            "rough | texture",
            "small | size",
            "tiny | size",
            "velvet | texture",
        ]
    );
    // Sorted by word.
    let words: Vec<&str> = entries
        .iter()
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    let mut sorted = words.clone();
    sorted.sort();
    assert_eq!(words, sorted);
}

#[test]
fn explain_shows_the_classes_and_where_they_came_from() {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::default();
    let hand = hand();
    let context = Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &hand,
        boost: &Boost::default(),
        themes: &[],
    };
    let text = context.explain("tiny").join("\n");
    assert!(text.contains("attribute (through its head)"), "{text}");
    assert!(text.contains("size by size"), "{text}");
    assert!(text.contains("tiny | size"), "{text}");
    let text = context.explain("rocky").join("\n");
    assert!(text.contains("attribute: none"), "{text}");
    assert!(text.contains("texture by rocks"), "{text}");
    let text = context.explain("quiet").join("\n");
    assert!(text.contains("hand file: sound (no noise)"), "{text}");
    let text = context.explain("paranoid").join("\n");
    assert!(
        text.contains("hand file: mood (a feeling of the mind)"),
        "{text}"
    );
}

// Word scores and the boost list (M8.2, ADR-37).

/// The score field of a list line.
fn score_of(line: &str) -> u8 {
    line.split('|')
        .skip(1)
        .find_map(|field| field.trim().parse().ok())
        .unwrap_or_else(|| panic!("{line:?} has no score"))
}

fn build_with_boost(boost: &str) -> Result<Lists, String> {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::parse(blocklist::COMMITTED).expect("a valid blocklist");
    let boost = Boost::parse(boost).expect("a valid boost list");
    Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &hand(),
        boost: &boost,
        themes: &[],
    }
    .build()
}

fn find(lines: Vec<String>, word: &str) -> String {
    lines
        .into_iter()
        .find(|l| l.split(' ').next() == Some(word))
        .unwrap_or_else(|| panic!("{word} is in no list"))
}

#[test]
fn every_word_of_every_list_has_a_score_from_one_to_a_hundred() {
    let lists = build();
    let lines: Vec<String> = [
        lists.adjective_lines(),
        lists.adverb_lines(),
        lists.noun_lines(),
        lists.verb_lines(),
    ]
    .concat()
    .into_iter()
    .filter(|l| !l.is_empty() && !l.starts_with('#'))
    .collect();
    assert!(lines.len() > 20);
    for line in lines {
        assert!((1..=100).contains(&score_of(&line)), "{line}");
    }
}

#[test]
fn the_score_follows_the_formula_for_each_kind_of_word() {
    let lists = build();
    // wolf: level 20, one syllable, four letters, a creature.
    let wolf = rules::score("wolf", 20, rules::kind_points(&["creature"]));
    assert_eq!(score_of(&find(lists.noun_lines(), "wolf")), wolf);
    // sorrow: level 35, abstract (a mass noun).
    let sorrow = rules::score("sorrow", 35, rules::kind_points(&["abstract"]));
    assert_eq!(score_of(&find(lists.noun_lines(), "sorrow")), sorrow);
    // velvet: level 35, texture.
    let velvet = rules::score("velvet", 35, rules::class_points(&["texture"]));
    assert_eq!(score_of(&find(lists.adjective_lines(), "velvet")), velvet);
    // softly (an adverb) and sleep (a verb) have no concreteness.
    assert_eq!(
        score_of(&find(lists.adverb_lines(), "softly")),
        rules::score("softly", 35, 0)
    );
    assert_eq!(
        score_of(&find(lists.verb_lines(), "sleep")),
        rules::score("sleep", 10, 0)
    );
    assert!(
        wolf > sorrow,
        "a concrete, common word beats an abstract one"
    );
}

#[test]
fn the_boost_list_gives_the_top_score_whatever_the_formula_says() {
    let plain = build_with_boost("").expect("the lists");
    let boosted = build_with_boost("n:sorrow\na:hollow\nv:sleep\nr:softly").expect("the lists");
    for (before, after, word) in [
        (plain.noun_lines(), boosted.noun_lines(), "sorrow"),
        (plain.adjective_lines(), boosted.adjective_lines(), "hollow"),
        (plain.verb_lines(), boosted.verb_lines(), "sleep"),
        (plain.adverb_lines(), boosted.adverb_lines(), "softly"),
    ] {
        let formula = score_of(&find(before, word));
        assert!(formula <= rules::SCORE_FORMULA_MAX as u8, "{word}");
        assert_eq!(score_of(&find(after, word)), rules::SCORE_BOOST, "{word}");
    }
    // Only the entries boost: `wolf` is untouched.
    assert_eq!(
        find(plain.noun_lines(), "wolf"),
        find(boosted.noun_lines(), "wolf")
    );
}

#[test]
fn a_boost_for_one_part_of_speech_leaves_the_others_alone() {
    // `black` is an adjective only here; boosting it as a noun finds no word.
    assert!(build_with_boost("a:black").is_ok());
    assert!(build_with_boost("n:black").is_err());
}

#[test]
fn a_boost_entry_that_is_in_no_list_stops_the_tool() {
    let error = build_with_boost("zzyzx").expect_err("not a word of any list");
    assert!(error.contains("zzyzx"), "{error}");
}

#[test]
fn the_score_is_a_field_of_every_list() {
    let lists = build();
    for (text, header) in [
        (output::adjectives(&lists), "word | classes | score"),
        (output::adverbs(&lists), "word | score"),
        (output::nouns(&lists), "forms | kinds | score"),
        (output::verbs(&lists), "forms | uses | score"),
    ] {
        assert!(text.contains(header), "{header}");
        assert!(text.contains("#   score  1 to 100"), "{header}");
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            assert!(
                line.split('|')
                    .skip(1)
                    .any(|f| f.trim().parse::<u8>().is_ok()),
                "{line}"
            );
        }
    }
}

// Themes (M8.4, ADR-41).

use wordlist::themes::{self, HandTheme, Rule};

/// The themes of a noun or adjective of the lists, from its line: the field after the score.
fn themes_of(line: &str) -> Vec<String> {
    let fields: Vec<&str> = line.split('|').map(str::trim).collect();
    match fields.get(3) {
        Some(field) => field.split(' ').map(str::to_owned).collect(),
        None => Vec::new(),
    }
}

fn noun_themes(lists: &Lists, word: &str) -> Vec<String> {
    themes_of(&find(lists.noun_lines(), word))
}

fn build_with_themes(hand: &[HandTheme]) -> Result<Lists, String> {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::parse(blocklist::COMMITTED).expect("a valid blocklist");
    Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &self::hand(),
        boost: &Boost::default(),
        themes: hand,
    }
    .build()
}

/// The theme names `themes_by` finds for the first entry of `word` with `pos`.
fn found(word: &str, pos: &str, rules: &[Rule]) -> Vec<(&'static str, themes::Source)> {
    let wordnet = wordnet();
    let entry = wordnet
        .entries
        .iter()
        .find(|e| e.lemma == word && e.pos == pos)
        .expect("a word of the fixture");
    wordnet
        .themes_by(entry, rules)
        .into_iter()
        .map(|f| (f.theme, f.source))
        .collect()
}

#[test]
fn a_hypernym_gives_a_theme() {
    // `wolf` and `fox` are below `canid`; `canid` itself is not below `canid`.
    const RULES: &[Rule] = &[Rule {
        theme: "forest",
        hypernyms: &["canid"],
        domains: &[],
        keywords: &[],
    }];
    assert_eq!(
        found("wolf", "n", RULES),
        [("forest", themes::Source::Hypernym)]
    );
    assert_eq!(
        found("fox", "n", RULES),
        [("forest", themes::Source::Hypernym)]
    );
    assert!(found("canid", "n", RULES).is_empty());
    assert!(found("lantern", "n", RULES).is_empty());
}

#[test]
fn a_field_gives_a_theme() {
    // A toy dictionary: `rudder` has a sense of the field `navigation`; `table` has none.
    const XML: &str = r#"<LexicalResource><Lexicon>
        <LexicalEntry id="e-rudder"><Lemma writtenForm="rudder" partOfSpeech="n"/>
          <Sense id="s1" synset="y-rudder"/></LexicalEntry>
        <LexicalEntry id="e-table"><Lemma writtenForm="table" partOfSpeech="n"/>
          <Sense id="s2" synset="y-table"/></LexicalEntry>
        <LexicalEntry id="e-navigation"><Lemma writtenForm="navigation" partOfSpeech="n"/></LexicalEntry>
        <Synset id="y-rudder" members="e-rudder" partOfSpeech="n" lexfile="noun.artifact">
          <Definition>a steering device</Definition>
          <SynsetRelation relType="domain_topic" target="y-navigation"/>
        </Synset>
        <Synset id="y-table" members="e-table" partOfSpeech="n" lexfile="noun.artifact">
          <Definition>a piece of furniture</Definition>
        </Synset>
        <Synset id="y-navigation" members="e-navigation" partOfSpeech="n" lexfile="noun.cognition">
          <Definition>the science of finding a way</Definition>
        </Synset>
      </Lexicon></LexicalResource>"#;
    const RULES: &[Rule] = &[Rule {
        theme: "sea",
        hypernyms: &[],
        domains: &["navigation"],
        keywords: &[],
    }];
    let wordnet = wordnet::read(BufReader::new(XML.as_bytes())).expect("a valid toy file");
    let themes_of = |word: &str| -> Vec<(&'static str, themes::Source)> {
        let entry = wordnet
            .entries
            .iter()
            .find(|e| e.lemma == word)
            .expect("an entry");
        wordnet
            .themes_by(entry, RULES)
            .into_iter()
            .map(|f| (f.theme, f.source))
            .collect()
    };
    assert_eq!(themes_of("rudder"), [("sea", themes::Source::Domain)]);
    assert!(themes_of("table").is_empty());
}

#[test]
fn a_keyword_of_the_first_definition_gives_a_theme() {
    // `snow`: "precipitation falling from clouds in the form of ice crystals".
    const RULES: &[Rule] = &[Rule {
        theme: "winter",
        hypernyms: &[],
        domains: &[],
        keywords: &["ice"],
    }];
    assert_eq!(
        found("snow", "n", RULES),
        [("winter", themes::Source::Keyword)]
    );
    let lists = build();
    assert_eq!(noun_themes(&lists, "snow"), ["winter"]);
}

#[test]
fn keywords_are_whole_words_unless_they_end_in_a_star() {
    let rule = |keywords: &'static [&'static str]| {
        vec![Rule {
            theme: "winter",
            hypernyms: &[],
            domains: &[],
            keywords,
        }]
    };
    // "clouds" is in the definition of `snow`.
    assert!(found("snow", "n", &rule(&["cloud"])).is_empty());
    assert_eq!(found("snow", "n", &rule(&["cloud*"])).len(), 1);
    assert!(found("snow", "n", &rule(&["crystal"])).is_empty());
    assert!(found("snow", "n", &rule(&["rystals"])).is_empty());
    // Only the first clause counts, and not what is in brackets.
    assert_eq!(
        wordlist::classes::clause_words("a (cold) thing; of ice"),
        ["a", "thing"]
    );
}

#[test]
fn a_word_gets_at_most_two_themes_and_the_strongest_sources_win() {
    // `snow` matches three rules: a hypernym (weather), a keyword (ice) and a keyword
    // (clouds). The hypernym stays, then the first keyword rule in the rule order; they are
    // written in the order of the theme list.
    const RULES: &[Rule] = &[
        Rule {
            theme: "night",
            hypernyms: &[],
            domains: &[],
            keywords: &["cloud*"],
        },
        Rule {
            theme: "winter",
            hypernyms: &[],
            domains: &[],
            keywords: &["ice"],
        },
        Rule {
            theme: "sea",
            hypernyms: &["weather"],
            domains: &[],
            keywords: &[],
        },
    ];
    assert_eq!(
        found("snow", "n", RULES),
        [
            ("sea", themes::Source::Hypernym),
            ("night", themes::Source::Keyword)
        ]
    );
}

#[test]
fn the_hand_file_wins_over_the_dictionary() {
    let hand = themes::parse("n:snow | sea night | not a winter here\nn:moon | none | too plain\n")
        .expect("a hand file");
    let lists = build_with_themes(&hand).expect("the lists");
    assert_eq!(noun_themes(&lists, "snow"), ["sea", "night"]);
    assert!(noun_themes(&lists, "moon").is_empty());
    // The word stays in its list.
    assert!(noun_line(&lists, "moon").is_some());
    // Themes are written in the order of the list of themes, not of the line.
    let hand = themes::parse("n:wolf | night sea\n").expect("a hand file");
    let lists = build_with_themes(&hand).expect("the lists");
    assert_eq!(noun_themes(&lists, "wolf"), ["sea", "night"]);
}

#[test]
fn the_hand_file_gives_an_adjective_a_theme() {
    let hand = themes::parse("a:velvet | night\n").expect("a hand file");
    let lists = build_with_themes(&hand).expect("the lists");
    assert_eq!(
        themes_of(&find(lists.adjective_lines(), "velvet")),
        ["night"]
    );
    // An adjective the hand file does not name has none here.
    assert!(themes_of(&find(lists.adjective_lines(), "tiny")).is_empty());
}

#[test]
fn a_line_of_the_hand_file_must_name_a_word_of_the_list() {
    let hand = themes::parse("n:zzyzx | sea\na:wolf | sea\n").expect("a hand file");
    let error = build_with_themes(&hand).expect_err("stale lines");
    assert!(
        error.contains("n:zzyzx") && error.contains("a:wolf"),
        "{error}"
    );
}

#[test]
fn the_themes_hand_file_format_is_checked() {
    assert!(themes::parse("n:wolf | sea\n").is_ok());
    assert!(themes::parse("# c\n\nn:wolf | sea night | why\nn:fox | none | because\n").is_ok());
    for (bad, why) in [
        ("wolf | sea", "no part of speech"),
        ("v:wolf | sea", "verbs have no themes"),
        ("n:Wolf | sea", "uppercase"),
        ("n:wolf | harbor", "not a theme"),
        ("n:wolf | sea sea", "twice"),
        ("n:wolf | ", "no theme"),
        ("n:wolf | none", "none needs a reason"),
        ("n:wolf | sea\nn:wolf | night", "a word twice"),
        ("n:wolf", "no themes field"),
    ] {
        assert!(themes::parse(bad).is_err(), "{why}: {bad:?}");
    }
    // The same word as a noun and as an adjective is two entries.
    assert!(themes::parse("n:rust | decay\na:rust | decay\n").is_ok());
    assert!(
        themes::parse(themes::COMMITTED).is_ok(),
        "the committed file"
    );
}

#[test]
fn themes_follow_the_score_on_a_line_and_a_word_without_themes_has_no_field() {
    let hand = themes::parse("n:wolf | forest\n").expect("a hand file");
    let lists = build_with_themes(&hand).expect("the lists");
    let wolf = find(lists.noun_lines(), "wolf");
    assert!(
        wolf.starts_with("wolf wolves | creature | ") && wolf.ends_with(" | forest"),
        "{wolf}"
    );
    let sorrow = find(lists.noun_lines(), "sorrow");
    assert_eq!(sorrow.split('|').count(), 3, "{sorrow}");
    // Adverbs and verbs have no themes.
    for line in lists.adverb_lines() {
        assert_eq!(line.split('|').count(), 2, "{line}");
    }
    for line in lists.verb_lines() {
        assert_eq!(line.split('|').count(), 3, "{line}");
    }
}

#[test]
fn the_lists_explain_the_themes() {
    let lists = build();
    for text in [output::nouns(&lists), output::adjectives(&lists)] {
        assert!(text.contains("[| themes]"));
        assert!(text.contains(&themes::THEME_ORDER.join(" ")));
    }
    for text in [output::adverbs(&lists), output::verbs(&lists)] {
        assert!(!text.contains("themes"));
    }
}

#[test]
fn explain_shows_the_themes_and_where_they_came_from() {
    let wordnet = wordnet();
    let levels = levels();
    let blocklist = Blocklist::default();
    let hand = themes::parse("n:moon | space | the moon is a star\n").expect("a hand file");
    let context = Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &[],
        classes: &[],
        boost: &Boost::default(),
        themes: &hand,
    };
    let text = context.explain("snow").join("\n");
    assert!(
        text.contains("theme winter by definition keyword: ice"),
        "{text}"
    );
    let text = context.explain("moon").join("\n");
    assert!(
        text.contains("themes by hand: space (the moon is a star)"),
        "{text}"
    );
}

#[test]
fn the_committed_rules_name_only_known_themes() {
    let names: Vec<&str> = themes::RULES.iter().map(|r| r.theme).collect();
    assert_eq!(names, themes::THEME_ORDER);
    // Every rule has a source.
    for rule in themes::RULES {
        assert!(
            !(rule.hypernyms.is_empty() && rule.domains.is_empty() && rule.keywords.is_empty()),
            "{}",
            rule.theme
        );
    }
}
