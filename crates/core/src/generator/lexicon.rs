//! The word lists (`words/*.txt`, ADR-28), compiled in. The generator takes its words from the
//! ideas (ADR-47); the lists are read for two things only: an invented word is not a listed
//! word, and the word to include has the part of speech and the forms the lists give it. Only
//! the fields for that are parsed; `crates/wordlist` writes and checks the others.

use std::sync::OnceLock;

/// Adjectives, one per line: `word | ...`.
const ADJECTIVES_TXT: &str = include_str!("../../words/adjectives.txt");

/// Adverbs, one per line: `word | ...`.
const ADVERBS_TXT: &str = include_str!("../../words/adverbs.txt");

/// Nouns, one per line: `singular [plural] | kinds | ...`.
const NOUNS_TXT: &str = include_str!("../../words/nouns.txt");

/// Verbs, one per line: `base third past ing | ...`.
const VERBS_TXT: &str = include_str!("../../words/verbs.txt");

#[derive(Debug)]
pub(super) struct Noun {
    pub(super) singular: &'static str,
    /// `None` for a noun with no plural (`rust`).
    pub(super) plural: Option<&'static str>,
    /// Whether it names a person.
    pub(super) person: bool,
}

#[derive(Debug)]
pub(super) struct Verb {
    /// The plain form: `sleep`.
    pub(super) base: &'static str,
    /// The third person singular: `sleeps`.
    pub(super) third: &'static str,
    /// The past: `slept`.
    pub(super) past: &'static str,
    /// The -ing form: `sleeping`.
    pub(super) ing: &'static str,
}

/// The word lists, parsed once.
pub(super) struct Lexicon {
    pub(super) adjectives: Vec<&'static str>,
    pub(super) adverbs: Vec<&'static str>,
    pub(super) nouns: Vec<Noun>,
    pub(super) verbs: Vec<Verb>,
}

pub(super) fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| Lexicon {
        adjectives: parse_all(ADJECTIVES_TXT, parse_word),
        adverbs: parse_all(ADVERBS_TXT, parse_word),
        nouns: parse_all(NOUNS_TXT, parse_noun),
        verbs: parse_all(VERBS_TXT, parse_verb),
    })
}

/// Every entry of a list. The lists are compiled in and their format is tested, so a bad line
/// is a bug.
fn parse_all<T>(text: &'static str, parse: fn(&'static str) -> Result<T, String>) -> Vec<T> {
    entries(text)
        .map(|line| parse(line).unwrap_or_else(|e| panic!("{line:?}: {e}")))
        .collect()
}

/// The entry lines of a list: not blank, not a `#` comment.
fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The `index`-th `|`-separated field of a line.
fn field(line: &str, index: usize) -> Result<&str, String> {
    line.split('|')
        .nth(index)
        .map(str::trim)
        .ok_or_else(|| "a field is missing".to_owned())
}

fn check_word(word: &str) -> Result<&str, String> {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()) {
        Ok(word)
    } else {
        Err(format!("{word:?} is not a lowercase ASCII word"))
    }
}

/// The word of an adjective or adverb line.
fn parse_word(line: &'static str) -> Result<&'static str, String> {
    check_word(field(line, 0)?)
}

fn parse_noun(line: &'static str) -> Result<Noun, String> {
    let (singular, plural) = match field(line, 0)?.split(' ').collect::<Vec<_>>()[..] {
        [singular] => (singular, None),
        [singular, plural] => (singular, Some(check_word(plural)?)),
        _ => return Err("expected a singular and an optional plural".into()),
    };
    Ok(Noun {
        singular: check_word(singular)?,
        plural,
        person: field(line, 1)?.split_whitespace().any(|k| k == "person"),
    })
}

fn parse_verb(line: &'static str) -> Result<Verb, String> {
    let [base, third, past, ing] = field(line, 0)?.split(' ').collect::<Vec<_>>()[..] else {
        return Err("expected four forms: base, third person, past, -ing".into());
    };
    Ok(Verb {
        base: check_word(base)?,
        third: check_word(third)?,
        past: check_word(past)?,
        ing: check_word(ing)?,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_parsers_read_the_fields_they_need_and_refuse_bad_lines() {
        assert_eq!(parse_word("pale | light | 50"), Ok("pale"));
        assert!(parse_word("Pale | light").is_err(), "upper case");
        let wolf = parse_noun("wolf wolves | creature | 100 | forest").unwrap();
        assert_eq!(
            (wolf.singular, wolf.plural, wolf.person),
            ("wolf", Some("wolves"), false)
        );
        assert!(parse_noun("monk monks | person | 50").unwrap().person);
        assert_eq!(parse_noun("rust | material | 50").unwrap().plural, None);
        assert!(parse_noun("wolf wolves").is_err(), "no kinds");
        assert!(parse_noun("a b c | creature").is_err(), "three forms");
        let sleep = parse_verb("sleep sleeps slept sleeping | intransitive | 50").unwrap();
        assert_eq!(
            (sleep.base, sleep.third, sleep.past, sleep.ing),
            ("sleep", "sleeps", "slept", "sleeping")
        );
        assert!(parse_verb("sleep sleeps slept | intransitive").is_err());
    }

    #[test]
    fn lists_have_no_duplicates() {
        let lexicon = lexicon();
        for (list, words) in [
            ("adverbs", lexicon.adverbs.clone()),
            ("adjectives", lexicon.adjectives.clone()),
            ("verbs", lexicon.verbs.iter().map(|v| v.base).collect()),
            (
                "noun forms",
                lexicon
                    .nouns
                    .iter()
                    .flat_map(|n| std::iter::once(n.singular).chain(n.plural))
                    .collect(),
            ),
        ] {
            let mut seen = HashSet::new();
            for word in words {
                assert!(seen.insert(word), "{word:?} twice in the {list}");
            }
        }
    }

    /// Words left out on purpose (SPEC §6.5, ADR-28); a word here must not come back in any list.
    /// Why each group is here:
    /// - code words of hate groups and their slogans (aryan, brother, front, order, honor, oath,
    ///   legion, crusade, rune, wheel, trooper, patriot, militia, fatherland, homeland, nation,
    ///   empire, dawn, cross, guard);
    /// - words that recall the Holocaust and lynchings (gas, oven, camp, shower, chamber, bunker,
    ///   rope, noose, cotton);
    /// - drugs and their slang (weed, needle, pill, acid, dope, smoker, stoned, high, mushroom,
    ///   poppy, dealer, cannabis);
    /// - slurs and dehumanizing words for people (gypsy, spade, squaw, coon, spook, monkey, ape,
    ///   vermin, cockroach, parasite, slave, master, albino) and sexual slang (spunk);
    /// - real people, brands and names of well-known things (prince, drake, seal, sting, pink,
    ///   bush, apple, amazon, jaguar, puma, corona, oracle, camel, tesla, subway, zodiac).
    ///
    /// Mental health, the occult and religion, and weapons are allowed (round 2): lunatic, crazy,
    /// angel, devil, god, sword, gun, knife, bomb, ...; so are `blood` and `soil`, which never
    /// meet in one name (see `safety`).
    const EXCLUDED: &[&str] = &[
        "dawn",
        "cross",
        "front",
        "guard",
        "order",
        "honor",
        "honour",
        "aryan",
        "brother",
        "brotherhood",
        "knight",
        "soldier",
        "legion",
        "crusade",
        "crusader",
        "rune",
        "wheel",
        "storm trooper",
        "trooper",
        "oath",
        "patriot",
        "militia",
        "fatherland",
        "homeland",
        "nation",
        "empire",
        "gas",
        "oven",
        "camp",
        "shower",
        "chamber",
        "bunker",
        "rope",
        "noose",
        "cotton",
        "weed",
        "cannabis",
        "needle",
        "pill",
        "acid",
        "dope",
        "smoker",
        "stoned",
        "high",
        "mushroom",
        "poppy",
        "dealer",
        "gypsy",
        "spade",
        "squaw",
        "coon",
        "spook",
        "monkey",
        "ape",
        "vermin",
        "cockroach",
        "parasite",
        "slave",
        "albino",
        "spunk",
        "master",
        "prince",
        "drake",
        "seal",
        "sting",
        "pink",
        "bush",
        "apple",
        "amazon",
        "jaguar",
        "puma",
        "corona",
        "oracle",
        "camel",
        "tesla",
        "subway",
        "zodiac",
        // Nouns that read badly as mass nouns (M6.7, ADR-31). `holy` and `bittersweet` are fine
        // adjectives, so only the blocklist test (by part of speech) covers their noun.
        "airspace",
        "downtime",
        "downtown",
        "dying",
        "everlasting",
        "flamboyant",
        "fuzz",
        "inessential",
        "lee",
        "leisure",
        "suburbia",
        "macrocosm",
        "madder",
        "mammalian",
        "midair",
        "midstream",
        "modeling",
        "ornamental",
        "pontifical",
        "pubescence",
        "rummer",
        "sallow",
        "sierra",
        "strapless",
        "thrift",
        "uptown",
        "vicinity",
        "detox",
    ];

    #[test]
    fn excluded_words_stay_out() {
        let lexicon = lexicon();
        let words: Vec<&str> = lexicon
            .adjectives
            .iter()
            .copied()
            .chain(lexicon.adverbs.iter().copied())
            .chain(
                lexicon
                    .verbs
                    .iter()
                    .flat_map(|v| [v.base, v.third, v.past, v.ing]),
            )
            .chain(
                lexicon
                    .nouns
                    .iter()
                    .flat_map(|n| std::iter::once(n.singular).chain(n.plural)),
            )
            .collect();
        for word in EXCLUDED {
            assert!(!words.contains(word), "{word:?} is in a list");
        }
    }

    /// The tool's blocklist (`crates/wordlist/blocklist.txt`, ADR-28) is the list of words the
    /// import must never produce; a hand edit of a list that brings one back fails here too.
    #[test]
    fn blocklisted_words_stay_out() {
        let lexicon = lexicon();
        let adjectives: Vec<&str> = lexicon.adjectives.clone();
        let adverbs: Vec<&str> = lexicon.adverbs.clone();
        let verbs: Vec<&str> = lexicon
            .verbs
            .iter()
            .flat_map(|v| [v.base, v.third, v.past, v.ing])
            .collect();
        let nouns: Vec<&str> = lexicon
            .nouns
            .iter()
            .flat_map(|n| std::iter::once(n.singular).chain(n.plural))
            .collect();
        let mut checked = 0;
        for line in include_str!("../../../wordlist/blocklist.txt")
            .lines()
            .map(str::trim)
        {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (pos, word) = line.split_once(':').unwrap_or(("", line));
            for (list_pos, words) in [
                ("a", &adjectives),
                ("r", &adverbs),
                ("n", &nouns),
                ("v", &verbs),
            ] {
                if pos.is_empty() || pos == list_pos {
                    assert!(!words.contains(&word), "{line:?} is in the {list_pos} list");
                }
            }
            checked += 1;
        }
        assert!(checked > 500, "{checked} blocklist entries");
    }
}
