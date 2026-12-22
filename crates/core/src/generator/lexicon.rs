//! The word lists, which are compiled in: their entries, the parsers and the syllable count.

use std::sync::OnceLock;

use super::fit::{
    CLASS_NAMES, GIVING, INTRANSITIVE, KIND_NAMES, OBJECT, PLACE, PLAIN, TIME, TRANSITIVE, Tags,
    USE_NAMES,
};
use super::theme::THEME_NAMES;

/// Adjectives, one per line: `word | classes | score`, then `| themes` if it has any.
pub(super) const ADJECTIVES_TXT: &str = include_str!("../../words/adjectives.txt");

/// Adverbs, one per line: `word`.
const ADVERBS_TXT: &str = include_str!("../../words/adverbs.txt");

/// Nouns, one per line: `singular plural | kinds | score`, then `| themes` if it has any.
pub(super) const NOUNS_TXT: &str = include_str!("../../words/nouns.txt");

/// Verbs, one per line: `base third past ing | uses | score`, then `| drawn as` if it is drawn.
const VERBS_TXT: &str = include_str!("../../words/verbs.txt");

/// An adverb: one form.
#[derive(Debug)]
pub(super) struct Word {
    pub(super) word: &'static str,
    pub(super) score: u8,
    /// Counted once when the list is parsed: the slot limits ask for it on every draw.
    pub(super) syllables: u8,
}

/// An adjective: one form and what it describes.
#[derive(Debug)]
pub(super) struct ListedAdjective {
    pub(super) word: &'static str,
    pub(super) classes: Tags,
    pub(super) score: u8,
    pub(super) syllables: u8,
    /// The themes it belongs to (ADR-41); none for most words.
    pub(super) themes: Tags,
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
    /// What the dictionary says it does: how it is used as a word to include.
    pub(super) uses: Tags,
    /// What the generator draws it as (ADR-46); nothing for a verb that is held back.
    pub(super) draws: Draws,
    pub(super) score: u8,
    /// Of the plain form.
    pub(super) syllables: u8,
}

/// How a verb is drawn (ADR-46), from `strong-verbs.txt` of the tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Draws {
    /// Without an object: `While She Sleeps`.
    pub(super) alone: bool,
    /// Given or told to "me": `Send Me the Mountain`.
    pub(super) giving: bool,
    /// The kinds of noun it takes as its object: `Drown the Harbor`.
    pub(super) objects: Tags,
}

impl Draws {
    /// Whether the verb is held back: it is not drawn in any way.
    pub(super) fn is_empty(self) -> bool {
        self == Draws::default()
    }
}

/// A subject pronoun and whether it takes the third person singular (`she sleeps`).
#[derive(Debug)]
pub(super) struct Pronoun {
    pub(super) word: &'static str,
    pub(super) third: bool,
}

/// The subject pronouns of sentence patterns. Fixed data, as they never change (SPEC §6.5).
pub(super) const PRONOUNS: [Pronoun; 6] = [
    Pronoun {
        word: "I",
        third: false,
    },
    Pronoun {
        word: "We",
        third: false,
    },
    Pronoun {
        word: "You",
        third: false,
    },
    Pronoun {
        word: "They",
        third: false,
    },
    Pronoun {
        word: "She",
        third: true,
    },
    Pronoun {
        word: "He",
        third: true,
    },
];

#[derive(Debug)]
pub(super) struct Noun {
    pub(super) singular: &'static str,
    /// `None` for a noun that reads badly in the plural (`rust`): it fills singular slots only.
    pub(super) plural: Option<&'static str>,
    pub(super) kinds: Tags,
    pub(super) score: u8,
    /// Whether the generator draws it: a noun that is held back (ADR-46) is only known as a word
    /// to include.
    pub(super) drawn: bool,
    /// Of the singular, and of the plural (0 for a noun with none).
    pub(super) syllables: u8,
    pub(super) plural_syllables: u8,
    /// The themes it belongs to (ADR-41); none for most words.
    pub(super) themes: Tags,
}

/// A rough syllable count: groups of vowels, not counting a final silent `e` (`stone`). Case
/// does not matter: the fixed words of a pattern are written `Seven`, `A`, `As`.
pub(crate) fn syllables(word: &str) -> usize {
    let vowel = |b: u8| b"aeiouy".contains(&b.to_ascii_lowercase());
    let bytes = word.as_bytes();
    let groups = bytes
        .iter()
        .enumerate()
        .filter(|&(i, &b)| vowel(b) && (i == 0 || !vowel(bytes[i - 1])))
        .count();
    let silent_e = groups > 1 && word.ends_with('e') && !word.ends_with("le");
    groups - usize::from(silent_e)
}

/// One of the four word lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WordList {
    Adjectives,
    Adverbs,
    Nouns,
    Verbs,
}

impl WordList {
    /// Every list, in the order the stats print them.
    pub const ALL: [WordList; 4] = [
        WordList::Adjectives,
        WordList::Adverbs,
        WordList::Nouns,
        WordList::Verbs,
    ];

    /// The plural name, as in the file name (`nouns`).
    pub fn name(&self) -> &'static str {
        match self {
            WordList::Adjectives => "adjectives",
            WordList::Adverbs => "adverbs",
            WordList::Nouns => "nouns",
            WordList::Verbs => "verbs",
        }
    }

    /// The number of entries in the list.
    pub fn len(&self) -> usize {
        let lexicon = lexicon();
        match self {
            WordList::Adjectives => lexicon.adjectives.len(),
            WordList::Adverbs => lexicon.adverbs.len(),
            WordList::Nouns => lexicon.nouns.len(),
            WordList::Verbs => lexicon.verbs.len(),
        }
    }

    /// Never true: the lists are compiled in and not empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The syllables of a word of the lists, for the field each entry keeps.
fn count_syllables(word: &str) -> u8 {
    u8::try_from(syllables(word)).expect("a word of a list is short")
}

/// The word lists, parsed once.
pub(super) struct Lexicon {
    pub(super) adjectives: Vec<ListedAdjective>,
    pub(super) adverbs: Vec<Word>,
    pub(super) nouns: Vec<Noun>,
    pub(super) verbs: Vec<Verb>,
    /// How many nouns and adjectives each theme has, in the order of [`THEME_NAMES`]: a theme is
    /// drawn by its size (ADR-41).
    pub(super) theme_sizes: [usize; THEME_NAMES.len()],
}

pub(super) fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| {
        let adjectives = parse_all(ADJECTIVES_TXT, parse_adjective);
        let nouns = parse_all(NOUNS_TXT, parse_noun);
        // Only the words that are drawn count: a theme is drawn by how many it has (ADR-41).
        let theme_sizes = std::array::from_fn(|index| {
            let has = |themes: Tags| themes.intersects(Tags::bit(index));
            adjectives.iter().filter(|a| has(a.themes)).count()
                + nouns.iter().filter(|n| n.drawn && has(n.themes)).count()
        });
        Lexicon {
            adjectives,
            adverbs: parse_all(ADVERBS_TXT, parse_word),
            nouns,
            verbs: parse_all(VERBS_TXT, parse_verb),
            theme_sizes,
        }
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

pub(super) fn fields(line: &str) -> Vec<&str> {
    line.split('|').map(str::trim).collect()
}

/// The score of a word: a whole number from 1 to 100 (ADR-37). Never 0, so every word has a
/// weight and can be drawn.
fn parse_score(text: &str) -> Result<u8, String> {
    match text.parse::<u8>() {
        Ok(score) if (1..=100).contains(&score) => Ok(score),
        _ => Err(format!("the score {text:?} is not a number from 1 to 100")),
    }
}

/// Splits a line's fields into those every entry has and its optional last field, the themes
/// (ADR-41): `a | b | c | themes` is `[a, b, c]` and the themes; a line of three fields has none.
/// A theme field must name at least one theme, each a known one, once.
fn split_themes(fields: Vec<&str>) -> Result<(Vec<&str>, Tags), String> {
    if fields.len() != 4 {
        return Ok((fields, Tags::default()));
    }
    let themes = Tags::parse(fields[3], &THEME_NAMES)?;
    if themes == Tags::default() {
        return Err("a theme field needs at least one theme".into());
    }
    Ok((fields[..3].to_vec(), themes))
}

fn check_word(word: &str) -> Result<(), String> {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()) {
        Ok(())
    } else {
        Err(format!("{word:?} is not a lowercase ASCII word"))
    }
}

/// `word | classes | score [| themes]`: at least one class, each once.
pub(super) fn parse_adjective(line: &'static str) -> Result<ListedAdjective, String> {
    let (fields, themes) = split_themes(fields(line))?;
    let [word, classes, score] = fields[..] else {
        return Err("expected `word | classes | score [| themes]`".into());
    };
    let score = parse_score(score)?;
    check_word(word)?;
    let classes = Tags::parse(classes, &CLASS_NAMES)?;
    if classes == Tags::default() {
        return Err("an adjective needs at least one class".into());
    }
    Ok(ListedAdjective {
        word,
        classes,
        score,
        syllables: count_syllables(word),
        themes,
    })
}

/// `word | score`.
pub(super) fn parse_word(line: &'static str) -> Result<Word, String> {
    let [word, score] = fields(line)[..] else {
        return Err("expected `word | score`".into());
    };
    let score = parse_score(score)?;
    check_word(word)?;
    Ok(Word {
        word,
        score,
        syllables: count_syllables(word),
    })
}

/// `singular [plural] | kinds [held] | score [| themes]`.
pub(super) fn parse_noun(line: &'static str) -> Result<Noun, String> {
    let (fields, themes) = split_themes(fields(line))?;
    let [forms, kinds, score] = fields[..] else {
        return Err("expected `forms | kinds | score [| themes]`".into());
    };
    let score = parse_score(score)?;
    let (singular, plural) = match forms.split(' ').collect::<Vec<_>>()[..] {
        [singular] => (singular, None),
        [singular, plural] if singular != plural => (singular, Some(plural)),
        _ => return Err("expected a singular and an optional, different plural".into()),
    };
    check_word(singular)?;
    if let Some(plural) = plural {
        check_word(plural)?;
    }
    // `held` marks a noun that is not drawn (ADR-46); it is not a kind.
    let drawn = !kinds.split_whitespace().any(|k| k == "held");
    let kinds: Vec<&str> = kinds.split_whitespace().filter(|k| *k != "held").collect();
    let kinds = Tags::parse(&kinds.join(" "), &KIND_NAMES)?;
    if kinds.and_not(PLAIN) == Tags::default() {
        return Err("a noun needs at least one kind".into());
    }
    if kinds.intersects(PLAIN) && !kinds.intersects(OBJECT.or(PLACE).or(TIME)) {
        return Err("`plain` goes with `object`, `place` or `time`".into());
    }
    Ok(Noun {
        singular,
        plural,
        kinds,
        score,
        drawn,
        syllables: count_syllables(singular),
        plural_syllables: plural.map_or(0, count_syllables),
        themes,
    })
}

/// The draws of a verb (ADR-46): `alone`, `giving` and the kinds of noun its object may have.
fn parse_draws(field: &str, uses: Tags) -> Result<Draws, String> {
    let mut draws = Draws::default();
    let mut kinds = Vec::new();
    for word in field.split_whitespace() {
        let (slot, needs) = match word {
            "alone" => (&mut draws.alone, INTRANSITIVE),
            "giving" => (&mut draws.giving, GIVING),
            "creature" | "object" | "place" | "nature" | "abstract" | "time" => {
                kinds.push(word);
                continue;
            }
            _ => return Err(format!("{word:?} is not a way to draw a verb")),
        };
        if *slot || !uses.intersects(needs) {
            return Err(format!("{word:?} twice, or not a use of the verb"));
        }
        *slot = true;
    }
    draws.objects = Tags::parse(&kinds.join(" "), &KIND_NAMES)?;
    if draws.objects != Tags::default() && (!uses.intersects(TRANSITIVE) || uses.intersects(GIVING))
    {
        return Err("only a transitive verb that is not giving takes an object".into());
    }
    if draws.is_empty() {
        return Err("a drawn verb needs a way to be drawn".into());
    }
    Ok(draws)
}

/// `base third past ing | uses | score [| drawn as]`.
pub(super) fn parse_verb(line: &'static str) -> Result<Verb, String> {
    let fields = fields(line);
    let (forms, uses, score, drawn_as) = match fields[..] {
        [forms, uses, score] => (forms, uses, score, None),
        [forms, uses, score, drawn_as] => (forms, uses, score, Some(drawn_as)),
        _ => return Err("expected `forms | uses | score [| drawn as]`".into()),
    };
    let score = parse_score(score)?;
    let [base, third, past, ing] = forms.split(' ').collect::<Vec<_>>()[..] else {
        return Err("expected four forms: base, third person, past, -ing".into());
    };
    for form in [base, third, past, ing] {
        check_word(form)?;
    }
    let uses = Tags::parse(uses, &USE_NAMES)?;
    if !uses.intersects(TRANSITIVE.or(INTRANSITIVE)) {
        return Err("a verb is transitive, intransitive or both".into());
    }
    if uses.intersects(GIVING) && !uses.intersects(TRANSITIVE) {
        return Err("`giving` goes with `transitive`".into());
    }
    let draws = drawn_as
        .map(|field| parse_draws(field, uses))
        .transpose()?
        .unwrap_or_default();
    Ok(Verb {
        draws,
        base,
        third,
        past,
        ing,
        uses,
        score,
        syllables: count_syllables(base),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    #[test]
    fn only_listed_verbs_have_the_giving_use() {
        let giving: Vec<&str> = lexicon()
            .verbs
            .iter()
            .filter(|v| v.uses.intersects(GIVING))
            .map(|v| v.base)
            .collect();
        for base in &giving {
            assert!(GIVING_LIST.contains(base), "{base} is not on the list");
        }
        assert!(giving.len() >= 10, "only {giving:?}");
    }

    // The word lists.

    #[test]
    fn every_line_parses() {
        for line in entries(ADJECTIVES_TXT) {
            parse_adjective(line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        }
        for line in entries(ADVERBS_TXT) {
            parse_word(line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        }
        // Every verb line has four forms and at least one of transitive and intransitive.
        for line in entries(VERBS_TXT) {
            parse_verb(line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        }
        for line in entries(NOUNS_TXT) {
            parse_noun(line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        }
    }

    #[test]
    fn the_parser_rejects_bad_lines() {
        assert!(parse_noun("wolf wolves | creature | 50").is_ok());
        assert!(parse_noun("rust | material | 50").is_ok());
        assert!(parse_noun("wolf wolves").is_err(), "no kind");
        assert!(parse_noun("wolf wolves | ").is_err(), "empty kinds");
        assert!(
            parse_noun("wolf wolves | beast | 50").is_err(),
            "unknown kind"
        );
        assert!(
            parse_noun("wolf wolves | creature | 50 | dark").is_err(),
            "a third field"
        );
        assert!(
            parse_noun("wolf wolves | creature creature | 50").is_err(),
            "tag twice"
        );
        assert!(
            parse_noun("sheep sheep | creature | 50").is_err(),
            "plural is the singular"
        );
        assert!(parse_noun("a b c | creature | 50").is_err(), "three forms");
        assert!(
            parse_noun("Wolf wolves | creature | 50").is_err(),
            "uppercase"
        );
        assert!(parse_noun("jacket jackets | object plain | 50").is_ok());
        assert!(
            parse_noun("jacket jackets | plain | 50").is_err(),
            "plain alone"
        );
        assert!(parse_noun("weekend weekends | time plain | 50").is_ok());
        assert!(
            parse_noun("wolf wolves | creature plain | 50").is_err(),
            "a plain creature"
        );
        assert!(parse_verb("sleep sleeps slept sleeping | intransitive | 50").is_ok());
        assert!(parse_verb("read reads read reading | transitive giving | 50").is_ok());
        assert!(
            parse_verb("sleep sleeps slept | intransitive | 50").is_err(),
            "three forms"
        );
        assert!(parse_verb("sleep sleeps slept sleeping").is_err(), "no use");
        assert!(
            parse_verb("sleep sleeps slept sleeping | dreamy | 50").is_err(),
            "not a use"
        );
        assert!(
            parse_verb("give gives gave giving | giving | 50").is_err(),
            "giving alone"
        );
        assert!(
            parse_verb("Sleep sleeps slept sleeping | intransitive | 50").is_err(),
            "uppercase"
        );
        assert!(parse_noun("gerbil gerbils | creature held | 50").is_ok());
        assert!(
            parse_noun("gerbil gerbils | held | 50").is_err(),
            "held alone"
        );
        let verb = "haunt haunts haunted haunting | transitive | 50";
        assert!(parse_verb("sleep sleeps slept sleeping | intransitive | 50 | alone").is_ok());
        assert!(parse_verb("haunt haunts haunted haunting | transitive | 50 | place").is_ok());
        for bad in ["alone", "giving", "person", "material", "place place", ""] {
            assert!(parse_verb(Box::leak(format!("{verb} | {bad}").into_boxed_str())).is_err());
        }
        assert!(parse_word("velvet | 50").is_ok());
        assert!(
            parse_word("velvet | 50 | dreamy").is_err(),
            "a second field"
        );
        assert!(parse_word("old-fashioned").is_err());
    }

    #[test]
    fn lists_have_no_duplicates() {
        let lexicon = lexicon();
        for (list, words) in [
            ("adverbs", lexicon.adverbs.iter().map(|w| w.word).collect()),
            (
                "adjectives",
                lexicon
                    .adjectives
                    .iter()
                    .map(|w| w.word)
                    .collect::<Vec<_>>(),
            ),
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

    #[test]
    fn lists_have_their_minimum_sizes() {
        let lexicon = lexicon();
        assert!(
            lexicon.adverbs.len() >= 300,
            "{} adverbs",
            lexicon.adverbs.len()
        );
        assert!(
            lexicon.adjectives.len() >= 800,
            "{} adjectives",
            lexicon.adjectives.len()
        );
        assert!(
            lexicon.nouns.len() >= 1_500,
            "{} nouns",
            lexicon.nouns.len()
        );
        let with = |uses: Tags| {
            lexicon
                .verbs
                .iter()
                .filter(|v| v.uses.intersects(uses))
                .count()
        };
        assert!(
            with(TRANSITIVE) >= 1_000,
            "{} transitive verbs",
            with(TRANSITIVE)
        );
        assert!(
            with(INTRANSITIVE) >= 500,
            "{} intransitive verbs",
            with(INTRANSITIVE)
        );
    }

    #[test]
    fn enough_words_are_drawn() {
        let lexicon = lexicon();
        let drawn = lexicon.nouns.iter().filter(|n| n.drawn).count();
        assert!((600..1_200).contains(&drawn), "{drawn} nouns");
        let verbs = |test: fn(&Verb) -> bool| lexicon.verbs.iter().filter(|v| test(v)).count();
        assert!(
            verbs(|v| v.draws.alone) >= 150,
            "{} intransitive verbs",
            verbs(|v| v.draws.alone)
        );
        assert!(
            verbs(|v| !v.draws.objects.is_empty()) >= 100,
            "{} transitive verbs",
            verbs(|v| !v.draws.objects.is_empty())
        );
        assert!(verbs(|v| v.draws.giving) >= 10);
        // Every theme still has words to draw (ADR-41).
        for (index, theme) in super::super::theme::THEME_NAMES.iter().enumerate() {
            assert!(
                lexicon.theme_sizes[index] >= 25,
                "{theme}: {}",
                lexicon.theme_sizes[index]
            );
        }
    }

    #[test]
    fn verbs_made_from_nouns_and_weak_words_are_held_back() {
        let lexicon = lexicon();
        for base in ["farce", "hymn", "suffix", "preamble"] {
            let verb = lexicon
                .verbs
                .iter()
                .find(|v| v.base == base)
                .expect("known");
            assert!(verb.draws.is_empty(), "{base}");
        }
        for word in [
            "gerbil", "hamster", "terminus", "bran", "tux", "sluice", "mammal", "rodent", "vehicle",
        ] {
            let noun = lexicon
                .nouns
                .iter()
                .find(|n| n.singular == word)
                .expect("known");
            assert!(!noun.drawn, "{word}");
        }
    }

    #[test]
    fn every_kind_has_enough_nouns() {
        for (index, kind) in KIND_NAMES[..KIND_COUNT].iter().enumerate() {
            let count = lexicon()
                .nouns
                .iter()
                .filter(|n| n.drawn && n.kinds.contains(Tags::bit(index)))
                .count();
            assert!(count >= 40, "{count} nouns of kind {kind}");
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
    /// meet in one name (`blood_and_soil_never_meet`).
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
            .map(|w| w.word)
            .chain(lexicon.adverbs.iter().map(|w| w.word))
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
        let adjectives: Vec<&str> = lexicon.adjectives.iter().map(|w| w.word).collect();
        let adverbs: Vec<&str> = lexicon.adverbs.iter().map(|w| w.word).collect();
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

    #[test]
    fn the_list_format_has_classes() {
        let pale = parse_adjective("pale | light | 50").unwrap();
        assert_eq!((pale.word, pale.classes), ("pale", class_tags("light")));
        let hollow = parse_adjective("hollow | texture size | 50").unwrap();
        assert_eq!(hollow.classes, class_tags("texture size"));
        assert!(
            parse_adjective("pale | light  mood | 50 ").is_ok(),
            "spaces"
        );
        assert!(parse_adjective("pale").is_err(), "no classes");
        assert!(parse_adjective("pale | ").is_err(), "empty classes");
        assert!(
            parse_adjective("pale | glow | 50").is_err(),
            "an unknown class"
        );
        assert!(parse_adjective("pale | Light | 50").is_err(), "upper case");
        assert!(
            parse_adjective("pale | light light | 50").is_err(),
            "class twice"
        );
        assert!(
            parse_adjective("pale | light | 50 | mood").is_err(),
            "a third field"
        );
        assert!(
            parse_adjective("Pale | light | 50").is_err(),
            "uppercase word"
        );
        assert!(
            parse_adjective("pale-ish | light | 50").is_err(),
            "not letters"
        );
        // Adverbs stay one word per line.
        assert!(
            parse_word("softly | light").is_err(),
            "a class is not a score"
        );
        // Every adjective of the list has a class.
        for adjective in &lexicon().adjectives {
            assert_ne!(adjective.classes, Tags::default(), "{}", adjective.word);
        }
    }

    #[test]
    fn the_adjective_list_is_classed_and_big_enough() {
        let lexicon = lexicon();
        assert!(
            lexicon.adjectives.len() >= 800,
            "{} adjectives",
            lexicon.adjectives.len()
        );
        // Every class has words, and every slot has an adjective for most nouns.
        for (index, class) in CLASS_NAMES.iter().enumerate() {
            let count = lexicon
                .adjectives
                .iter()
                .filter(|a| a.classes.contains(Tags::bit(index)))
                .count();
            assert!(count >= 10, "{count} adjectives of class {class}");
        }
        for (kind, name) in KIND_NAMES[..KIND_COUNT].iter().enumerate() {
            let noun = Tags::bit(kind);
            let count = lexicon
                .adjectives
                .iter()
                .filter(|a| fits_noun(a.classes, noun))
                .count();
            assert!(count >= 100, "{count} adjectives for {name}");
        }
    }

    #[test]
    fn every_word_of_every_list_has_a_score_from_one_to_a_hundred() {
        let lexicon = lexicon();
        let scores = lexicon
            .adjectives
            .iter()
            .map(|a| a.score)
            .chain(lexicon.adverbs.iter().map(|a| a.score))
            .chain(lexicon.nouns.iter().map(|n| n.score))
            .chain(lexicon.verbs.iter().map(|v| v.score));
        let mut count = 0;
        for score in scores {
            assert!((1..=100).contains(&score), "{score}");
            count += 1;
        }
        assert!(count > 4_000);
    }

    #[test]
    fn the_parsers_read_the_score_and_refuse_a_bad_one() {
        assert_eq!(parse_adjective("pale | light | 72").unwrap().score, 72);
        assert_eq!(parse_word("softly | 9").unwrap().score, 9);
        assert_eq!(
            parse_noun("wolf wolves | creature | 100").unwrap().score,
            100
        );
        let verb = parse_verb("sleep sleeps slept sleeping | intransitive | 1").unwrap();
        assert_eq!(verb.score, 1);
        for bad in ["0", "101", "-3", "", "high", "50.5", "256"] {
            let line: &'static str = Box::leak(format!("wolf wolves | creature | {bad}").into());
            assert!(parse_noun(line).is_err(), "{bad:?}");
        }
        // A list from before M8.2 has no score: the line is refused, not given a default.
        assert!(parse_adjective("pale | light").is_err());
        assert!(parse_word("softly").is_err());
        assert!(parse_noun("wolf wolves | creature").is_err());
        assert!(parse_verb("sleep sleeps slept sleeping | intransitive").is_err());
        assert!(parse_word("softly | 50 | 50").is_err(), "a third field");
    }
}
