//! Random band names from tagged word lists and patterns (SPEC §6.5, ADR-19, ADR-21).
//!
//! A name is a pure function of a seed: a small PRNG (SplitMix64) seeded with it picks a
//! pattern by weight, then a word for each of the pattern's slots. A slot can ask for nouns of
//! certain kinds (`<Nouns> of <material|abstract|time>`), so the words fit their place. The
//! caller (the server) draws the seed; nothing here touches the OS.
//!
//! Generation first builds a [`Generated`] (the pattern and the words chosen for it), then
//! writes it out as a [`BandName`]. Options steer it: a mood narrows the words, and a word to
//! include takes a slot that fits it ([`generate_with`]).

use std::sync::OnceLock;

use crate::name::BandName;

/// Adjectives, one per line: `word | moods`.
const ADJECTIVES_TXT: &str = include_str!("../words/adjectives.txt");
/// Nouns, one per line: `singular plural | kinds | moods`.
const NOUNS_TXT: &str = include_str!("../words/nouns.txt");
/// Verbs, one per line: `base third past ing | uses | moods`.
const VERBS_TXT: &str = include_str!("../words/verbs.txt");

/// A set of tags from a fixed list of names, as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Tags(u16);

impl Tags {
    const fn bit(index: usize) -> Tags {
        Tags(1 << index)
    }

    const fn or(self, other: Tags) -> Tags {
        Tags(self.0 | other.0)
    }

    const fn and_not(self, other: Tags) -> Tags {
        Tags(self.0 & !other.0)
    }

    fn intersects(self, other: Tags) -> bool {
        self.0 & other.0 != 0
    }

    fn contains(self, other: Tags) -> bool {
        self.0 & other.0 == other.0
    }

    fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Parses space-separated tags from `names`, each at most once.
    fn parse(field: &str, names: &[&str]) -> Result<Tags, String> {
        let mut tags = Tags::default();
        for word in field.split_whitespace() {
            let index = names
                .iter()
                .position(|name| *name == word)
                .ok_or_else(|| format!("unknown tag {word:?}"))?;
            if tags.intersects(Tags::bit(index)) {
                return Err(format!("tag {word:?} twice"));
            }
            tags = tags.or(Tags::bit(index));
        }
        Ok(tags)
    }
}

/// What a noun names. A slot asks for one or more kinds. The last, `plain`, is a marker
/// rather than a kind: it goes with `object`, `place` or `time` on an everyday thing
/// (`suitcase`, `street`, `weekend`), which only fills slots that allow plain nouns (see
/// [`fits`]).
const KIND_NAMES: [&str; 9] = [
    "creature", "person", "object", "place", "nature", "material", "abstract", "time", "plain",
];
/// The kinds proper, without the `plain` marker.
#[cfg(test)]
const KIND_COUNT: usize = 8;
const CREATURE: Tags = Tags::bit(0);
const PERSON: Tags = Tags::bit(1);
const OBJECT: Tags = Tags::bit(2);
const PLACE: Tags = Tags::bit(3);
const NATURE: Tags = Tags::bit(4);
const MATERIAL: Tags = Tags::bit(5);
const ABSTRACT: Tags = Tags::bit(6);
const TIME: Tags = Tags::bit(7);
const PLAIN: Tags = Tags::bit(8);
/// Every kind, plain nouns included.
const ANY_KIND: Tags = Tags(0x1FF);

/// Whether a noun with `noun` kinds fits a slot asking for `slot`: one of its kinds is asked
/// for, and a plain noun only where the slot allows plain nouns. A plain noun reads fine after
/// an adjective ("The Lonesome Envelopes") but flat as the head of a phrase ("Suitcases of the
/// Crypt", "Haunt the Jacket").
fn fits(noun: Tags, slot: Tags) -> bool {
    noun.and_not(PLAIN).intersects(slot) && (!noun.intersects(PLAIN) || slot.intersects(PLAIN))
}

/// The moods a word can carry; a word without one is neutral.
const MOOD_NAMES: [&str; 5] = ["dark", "dreamy", "raw", "folk", "cosmic"];

/// An adjective: one form.
#[derive(Debug)]
struct Word {
    word: &'static str,
    moods: Tags,
}

/// How a verb can be used. A slot asks for one of these.
const USE_NAMES: [&str; 3] = ["transitive", "intransitive", "giving"];
/// Takes an object: "Wake the Wolves".
const TRANSITIVE: Tags = Tags::bit(0);
/// Takes none: "While She Sleeps".
const INTRANSITIVE: Tags = Tags::bit(1);
/// Takes "me" and a thing: "Bring Me the Lantern". Always transitive too.
const GIVING: Tags = Tags::bit(2);

#[derive(Debug)]
struct Verb {
    /// The plain form: `sleep`.
    base: &'static str,
    /// The third person singular: `sleeps`.
    third: &'static str,
    /// The past: `slept`.
    past: &'static str,
    /// The -ing form: `sleeping`.
    ing: &'static str,
    uses: Tags,
    moods: Tags,
}

/// Which form of a verb a slot asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The plain form: "Wake the Wolves", "A Night to Wander".
    Base,
    /// The present, agreeing with the subject pronoun just before: "She Sleeps", "They Sleep".
    Present,
    Past,
    Ing,
}

/// A form as chosen for a name: [`Form::Present`] becomes one of the two present forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    Base,
    Third,
    Past,
    Ing,
}

/// A subject pronoun and whether it takes the third person singular (`she sleeps`).
#[derive(Debug)]
struct Pronoun {
    word: &'static str,
    third: bool,
}

/// The subject pronouns of sentence patterns. Fixed data, as they never change (SPEC §6.5).
const PRONOUNS: [Pronoun; 6] = [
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
struct Noun {
    singular: &'static str,
    /// `None` for a noun that reads badly in the plural (`rust`): it fills singular slots only.
    plural: Option<&'static str>,
    kinds: Tags,
    moods: Tags,
}

/// One part of a pattern.
#[derive(Debug, Clone, Copy)]
enum Slot {
    /// A fixed word, written as it appears in the name.
    Fixed(&'static str),
    /// One of a few fixed words: `beyond`, `across`.
    Choice(&'static [&'static str]),
    /// A noun from this short list, in the singular: `A Winter to …`.
    Among(&'static [&'static str]),
    Adjective,
    /// A noun of one of these kinds, in the singular.
    Noun(Tags),
    /// A noun of one of these kinds that has no plural (`ash`, `midnight`, `sorrow`): the
    /// nouns that read well after "of".
    Mass(Tags),
    /// A noun of one of these kinds that has a plural, in the singular: something countable,
    /// for "the" or "a" (`A Season`, `the Harbor`).
    One(Tags),
    /// A noun of one of these kinds, in the plural.
    Nouns(Tags),
    /// Two short nouns as one word: `Moonharbor` (see [`compound_first`]).
    Compound,
    /// A verb with one of these uses, in this form.
    Verb(Form, Tags),
    /// A subject pronoun: `She`, `They`.
    Subject,
    /// `A` or `An`, by the word after it.
    Article,
}

use Slot::{
    Adjective, Among, Article, Choice, Compound, Fixed, Mass, Noun as N, Nouns as Ns, One, Subject,
    Verb as V,
};

impl Slot {
    /// Whether `noun` may fill this slot; never for a slot that takes no single noun.
    fn takes(self, noun: &Noun) -> bool {
        match self {
            N(kinds) => fits(noun.kinds, kinds),
            Mass(kinds) => noun.plural.is_none() && fits(noun.kinds, kinds),
            One(kinds) => noun.plural.is_some() && fits(noun.kinds, kinds),
            Among(words) => words.contains(&noun.singular),
            Ns(kinds) => noun.plural.is_some() && fits(noun.kinds, kinds),
            Fixed(_) | Choice(_) | Adjective | Compound | V(..) | Subject | Article => false,
        }
    }

    /// Whether `verb` may fill this slot: it has one of the uses asked for. A giving verb
    /// fills only giving and intransitive slots: its object is told or handed over, which
    /// reads wrong with "the" alone ("Sisters Sent the Maze").
    fn takes_verb(self, verb: &Verb) -> bool {
        let V(_, uses) = self else { return false };
        verb.uses.intersects(uses) && !(uses == TRANSITIVE && verb.uses.intersects(GIVING))
    }

    /// Whether this slot could have drawn `part`: a word to include goes only where the
    /// generator could have put it itself, in that form (`wolves` in a plural slot, `slept` in
    /// a past one).
    fn accepts(self, part: &Part) -> bool {
        match (self, *part) {
            (Adjective, Part::Adjective(_)) => true,
            (N(_) | Mass(_) | One(_) | Among(_), Part::Noun(noun)) => self.takes(noun),
            (Ns(_), Part::Nouns(noun)) => self.takes(noun),
            (V(form, _), Part::Verb(verb, written)) => {
                self.takes_verb(verb)
                    && match form {
                        Form::Base => written == Written::Base,
                        Form::Present => matches!(written, Written::Base | Written::Third),
                        Form::Past => written == Written::Past,
                        Form::Ing => written == Written::Ing,
                    }
            }
            _ => false,
        }
    }

    /// Whether an unknown word to include can go here: in front of a noun, where a noun and
    /// an adjective both read well ("Fox Lanterns", "The Velvet Comets"; ADR-21).
    fn is_modifier(self) -> bool {
        matches!(self, Adjective) || matches!(self, N(kinds) if kinds == MODIFIER)
    }
}

/// Heads of a phrase: things that can be "of" something or be "the" ones. Not plain.
const HEAD: Tags = CREATURE.or(PERSON).or(OBJECT);
/// Who can come "and the" ones: `Velvet and the Wolves`.
const BAND: Tags = CREATURE.or(PERSON);
/// Plurals that can be seen, never plain: the object of a verb in the plural.
const SEEN: Tags = HEAD.or(PLACE).or(NATURE);
/// Plurals after an adjective: anything you can see, plain things too.
const DESCRIBED: Tags = SEEN.or(PLAIN);
/// A noun in front of another, as a modifier: `Iron Wolves`, `Motel Ghosts`. Not a creature,
/// so no `Parrot Toads`.
const MODIFIER: Tags = PLACE.or(NATURE).or(MATERIAL).or(TIME).or(PLAIN);
/// The object of a verb: never a person, so no "Bury the Widow", no material, which reads
/// flat ("Watch the Bronze"), and nothing plain ("Haunt the Jacket").
const OBJECT_OF_VERB: Tags = ANY_KIND.and_not(PERSON).and_not(MATERIAL).and_not(PLAIN);

struct Pattern {
    weight: usize,
    slots: &'static [Slot],
}

/// The patterns and their weights, out of 100 (SPEC §6.5). Two-word shapes carry the most
/// weight; sentences together about a quarter; compounds and verb phrases are rarer, as they
/// stand out more when repeated.
const PATTERNS: [Pattern; 19] = [
    // Velvet Harbor
    Pattern {
        weight: 13,
        slots: &[Adjective, N(ANY_KIND)],
    },
    // The Quiet Wolves
    Pattern {
        weight: 10,
        slots: &[Fixed("The"), Adjective, Ns(DESCRIBED)],
    },
    // Hollow Pines
    Pattern {
        weight: 9,
        slots: &[Adjective, Ns(DESCRIBED)],
    },
    // Lanterns of Ash, Dancers of Midnight
    Pattern {
        weight: 8,
        slots: &[Ns(HEAD), Fixed("of"), Mass(MATERIAL.or(ABSTRACT).or(TIME))],
    },
    // Daughters of the Valley, Wolves of the Moon (big nature nouns are places too)
    Pattern {
        weight: 6,
        slots: &[Ns(HEAD), Fixed("of"), Fixed("the"), N(PLACE)],
    },
    // Iron Wolves
    Pattern {
        weight: 8,
        slots: &[N(MODIFIER), Ns(HEAD)],
    },
    // The Harbor Ghosts
    Pattern {
        weight: 5,
        slots: &[Fixed("The"), N(MODIFIER), Ns(HEAD)],
    },
    // Velvet and the Wolves
    Pattern {
        weight: 5,
        slots: &[
            N(BAND.or(NATURE).or(MATERIAL)),
            Fixed("and"),
            Fixed("the"),
            Ns(BAND),
        ],
    },
    // Moonharbor
    Pattern {
        weight: 3,
        slots: &[Compound],
    },
    // Swallow the Moon
    Pattern {
        weight: 4,
        slots: &[V(Form::Base, TRANSITIVE), Fixed("the"), N(OBJECT_OF_VERB)],
    },
    // Wake the Wolves
    Pattern {
        weight: 4,
        slots: &[
            V(Form::Base, TRANSITIVE),
            Fixed("the"),
            Ns(SEEN.and_not(PERSON)),
        ],
    },
    // Sentences (M5.5). While She Sleeps → While They Burn
    Pattern {
        weight: 4,
        slots: &[Fixed("While"), Subject, V(Form::Present, INTRANSITIVE)],
    },
    // Oceans Ate Alaska → Wolves Ate the Harbor
    Pattern {
        weight: 4,
        slots: &[
            Ns(BAND),
            V(Form::Past, TRANSITIVE),
            Fixed("the"),
            // A place, countable: not "the Courage", "the Tiger", "the Scroll".
            One(PLACE),
        ],
    },
    // We Came as Romans → We Came as Strangers
    Pattern {
        weight: 3,
        slots: &[
            Fixed("We"),
            V(Form::Past, INTRANSITIVE),
            Fixed("as"),
            Ns(BAND),
        ],
    },
    // Bring Me the Horizon → Bring Me the Ocean
    Pattern {
        weight: 3,
        slots: &[
            V(Form::Base, GIVING),
            Fixed("Me"),
            Fixed("the"),
            // Something grand to be given: a place, never a thing ("Read Me the Capsule") or
            // a small piece of nature ("Show Me the Lily").
            One(PLACE),
        ],
    },
    // As They Wandered beyond the Harbor
    Pattern {
        weight: 3,
        slots: &[
            Fixed("As"),
            Subject,
            V(Form::Past, INTRANSITIVE),
            Choice(&PREPOSITIONS),
            Fixed("the"),
            One(PLACE),
        ],
    },
    // As I Lay Dying → As I Lay Dreaming
    Pattern {
        weight: 2,
        slots: &[
            Fixed("As"),
            Fixed("I"),
            Fixed("Lay"),
            V(Form::Ing, INTRANSITIVE),
        ],
    },
    // Sleeping with Sirens → Dreaming with Sailors (company, not "Withering with Ferns")
    Pattern {
        weight: 3,
        slots: &[V(Form::Ing, INTRANSITIVE), Fixed("with"), Ns(BAND)],
    },
    // A Day to Remember → A Season to Wander, A Winter to Fade
    Pattern {
        weight: 3,
        slots: &[
            Article,
            Among(&ARTICLE_TIMES),
            Fixed("to"),
            V(Form::Base, INTRANSITIVE),
        ],
    },
];

/// The prepositions of the "As …" frame: both read well before any place ("As They Wandered
/// beyond the Harbor", "As They Drifted across the Valley"); "under" and "beneath" do not ("under
/// the Swamp").
const PREPOSITIONS: [&str; 2] = ["beyond", "across"];

/// The time nouns of "A <time> to <verb>": the evocative ones that take "a" well. Not mass
/// words like `noon` or `yesterday` ("A Noon to Fall") or plain ones like `overtime`.
const ARTICLE_TIMES: [&str; 20] = [
    "autumn",
    "century",
    "eon",
    "epoch",
    "equinox",
    "hour",
    "interlude",
    "lifetime",
    "midnight",
    "midsummer",
    "midwinter",
    "moment",
    "night",
    "season",
    "solstice",
    "summer",
    "twilight",
    "vigil",
    "winter",
    "year",
];

/// Well-known band names and titles a sentence pattern could spell word for word. A name
/// that matches one (ignoring case) is drawn again; the check would mark it red anyway.
const AVOIDED_NAMES: [&str; 8] = [
    "a day to remember",
    "a night to remember",
    "as i lay dying",
    "bring me the horizon",
    "dancing with wolves",
    "sleeping with sirens",
    "we came as romans",
    "while she sleeps",
];

/// Compounds that spell a brand, a title, a scandal or an insult.
const BLOCKED_COMPOUNDS: [&str; 8] = [
    "firefox",
    "moonbat",
    "moonraker",
    "seagate",
    "stargate",
    "stonewall",
    "waterfox",
    "watergate",
];

/// The elemental nouns a compound starts with. Each is a listed noun (tested).
const COMPOUND_FIRSTS: [&str; 24] = [
    "ash", "bone", "dusk", "ember", "fire", "frost", "gold", "iron", "moon", "night", "rain",
    "rust", "salt", "sea", "smoke", "snow", "star", "steel", "stone", "storm", "sun", "thorn",
    "tide", "wind",
];

/// The built places a compound may end with, besides creatures. Each is a listed noun.
const COMPOUND_BUILT: [&str; 7] = [
    "bridge", "crypt", "grave", "hall", "harbor", "mill", "tower",
];

/// A compound's first noun: one of [`COMPOUND_FIRSTS`] (`moon`, `ash`, `frost`).
fn compound_first(noun: &Noun) -> bool {
    COMPOUND_FIRSTS.contains(&noun.singular)
}

/// A compound's second noun: one of [`COMPOUND_BUILT`], or a creature of at most two
/// syllables and six letters that starts with a consonant (`wolf`, `raven`; no `Ironowl`).
fn compound_second(noun: &Noun) -> bool {
    COMPOUND_BUILT.contains(&noun.singular)
        || (noun.kinds.intersects(CREATURE)
            && (3..=6).contains(&noun.singular.len())
            && syllables(noun.singular) <= 2
            && !noun.singular.starts_with(['a', 'e', 'i', 'o', 'u']))
}

/// Whether `first` and `second` may form a compound: two different nouns, no doubled letter
/// at the seam (`Moonnest`), and not a blocked word.
fn joins_well(first: &str, second: &str) -> bool {
    first != second
        && first.bytes().last() != second.bytes().next()
        && !BLOCKED_COMPOUNDS.contains(&format!("{first}{second}").as_str())
}

/// A rough syllable count: groups of vowels, not counting a final silent `e` (`stone`).
fn syllables(word: &str) -> usize {
    let vowel = |b: u8| b"aeiouy".contains(&b);
    let bytes = word.as_bytes();
    let groups = bytes
        .iter()
        .enumerate()
        .filter(|&(i, &b)| vowel(b) && (i == 0 || !vowel(bytes[i - 1])))
        .count();
    let silent_e = groups > 1 && word.ends_with('e') && !word.ends_with("le");
    groups - usize::from(silent_e)
}

/// A word chosen for a slot.
#[derive(Debug, Clone, Copy)]
enum Part {
    Fixed(&'static str),
    Adjective(&'static Word),
    Noun(&'static Noun),
    Nouns(&'static Noun),
    Compound(&'static Noun, &'static Noun),
    Verb(&'static Verb, Written),
    Subject(&'static Pronoun),
    /// The word to include when it is not in the lists, as written (see [`Generated::custom`]).
    Custom,
}

impl Part {
    /// The part as it is written in the name: content words in Title case. A [`Part::Custom`]
    /// is written by [`Generated`], which holds its text; it never follows an article, the one
    /// place a part is read before that.
    fn text(&self) -> String {
        match *self {
            Part::Fixed(word) => word.to_owned(),
            Part::Adjective(word) => title_case(word.word),
            Part::Noun(noun) => title_case(noun.singular),
            Part::Nouns(noun) => title_case(noun.plural.expect("a plural slot gets a plural")),
            Part::Compound(first, second) => title_case(first.singular) + second.singular,
            Part::Verb(verb, form) => title_case(match form {
                Written::Base => verb.base,
                Written::Third => verb.third,
                Written::Past => verb.past,
                Written::Ing => verb.ing,
            }),
            Part::Subject(pronoun) => pronoun.word.to_owned(),
            Part::Custom => String::new(),
        }
    }

    /// The listed words in this part, by their base form; none for a fixed word or pronoun.
    fn stems(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(word) => vec![word.word],
            Part::Verb(verb, _) => vec![verb.base],
            Part::Noun(noun) | Part::Nouns(noun) => vec![noun.singular],
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// The moods of the listed words in this part, one entry per word; none for fixed words,
    /// pronouns and a custom word, which are neutral.
    fn moods(&self) -> Vec<Tags> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(word) => vec![word.moods],
            Part::Verb(verb, _) => vec![verb.moods],
            Part::Noun(noun) | Part::Nouns(noun) => vec![noun.moods],
            Part::Compound(first, second) => vec![first.moods, second.moods],
        }
    }

    /// Every form of the listed words in this part (`wolf`, `wolves`; the four forms of a
    /// verb); none for fixed words, pronouns and a custom word.
    fn forms(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(word) => vec![word.word],
            Part::Verb(verb, _) => verb_forms(verb).iter().map(|(form, _)| *form).collect(),
            Part::Noun(noun) | Part::Nouns(noun) => {
                std::iter::once(noun.singular).chain(noun.plural).collect()
            }
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// Whether the part is a word of the lists (or the custom word), which the page offers to
    /// keep; fixed words and pronouns ("The", "of", "While", "She") are not.
    fn keepable(&self) -> bool {
        !matches!(self, Part::Fixed(_) | Part::Subject(_))
    }
}

/// A generated name before it is written out: the pattern and the word for each slot.
#[derive(Debug)]
struct Generated {
    /// Index into [`PATTERNS`]; read by tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pattern: usize,
    parts: Vec<Part>,
    /// The text of the [`Part::Custom`] in `parts`, if any: an unknown word to include.
    custom: Option<String>,
    /// Which part is the word to include, if one was asked for.
    included: Option<usize>,
}

impl Generated {
    fn part_text(&self, part: &Part) -> String {
        match part {
            Part::Custom => self.custom.clone().expect("a custom part has its text"),
            part => part.text(),
        }
    }

    fn text(&self) -> String {
        self.parts
            .iter()
            .map(|part| self.part_text(part))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Whether one content word of the name is contained in another: "Wolf and the
    /// Werewolves", "Star and the Starlings", "Moon" beside "Moonharbor". Any form of one word
    /// counts (`wolves` in `Werewolves`).
    fn has_contained_words(&self) -> bool {
        let words: Vec<(Vec<String>, String)> = self
            .parts
            .iter()
            .filter(|part| part.keepable())
            .map(|part| {
                let text = self.part_text(part).to_lowercase();
                let mut forms: Vec<String> = part.forms().iter().map(|f| f.to_string()).collect();
                forms.push(text.clone());
                (forms, text)
            })
            .collect();
        words.iter().enumerate().any(|(i, (forms, _))| {
            words
                .iter()
                .enumerate()
                .any(|(j, (_, text))| i != j && forms.iter().any(|form| text.contains(form)))
        })
    }

    fn to_name(&self) -> BandName {
        BandName::parse(&self.text()).expect("a name made from the word lists is valid")
    }

    fn words(&self) -> Vec<NameWord> {
        self.parts
            .iter()
            .enumerate()
            .map(|(index, part)| NameWord {
                text: self.part_text(part),
                keepable: part.keepable(),
                included: self.included == Some(index),
            })
            .collect()
    }
}

/// A mood to generate names in (SPEC §6.5, ADR-21): [`Mood::Any`], or one of five.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mood {
    /// Any word: the default.
    #[default]
    Any,
    Dark,
    Dreamy,
    Raw,
    Folk,
    Cosmic,
}

impl Mood {
    /// Every mood, [`Mood::Any`] first.
    pub const ALL: [Mood; 6] = [
        Mood::Any,
        Mood::Dark,
        Mood::Dreamy,
        Mood::Raw,
        Mood::Folk,
        Mood::Cosmic,
    ];

    /// The mood's name, as the API spells it: `any`, `dark`, …
    pub fn as_str(self) -> &'static str {
        match self {
            Mood::Any => "any",
            mood => MOOD_NAMES[mood.index().expect("not any")],
        }
    }

    /// The index into [`MOOD_NAMES`]; `None` for [`Mood::Any`].
    fn index(self) -> Option<usize> {
        match self {
            Mood::Any => None,
            Mood::Dark => Some(0),
            Mood::Dreamy => Some(1),
            Mood::Raw => Some(2),
            Mood::Folk => Some(3),
            Mood::Cosmic => Some(4),
        }
    }

    /// The mood as a tag; `None` for [`Mood::Any`].
    fn tag(self) -> Option<Tags> {
        self.index().map(Tags::bit)
    }
}

impl std::fmt::Display for Mood {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Mood {
    type Err = UnknownMood;

    /// Parses a mood's name (`any`, `dark`, …), ignoring case.
    fn from_str(input: &str) -> Result<Mood, UnknownMood> {
        let input = input.trim();
        Mood::ALL
            .into_iter()
            .find(|mood| mood.as_str().eq_ignore_ascii_case(input))
            .ok_or(UnknownMood)
    }
}

/// A mood name that is not one of [`Mood::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownMood;

impl std::fmt::Display for UnknownMood {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the mood is not one of any, dark, dreamy, raw, folk, cosmic")
    }
}

impl std::error::Error for UnknownMood {}

/// The most letters a word to include may have.
pub const MAX_WORD_CHARS: usize = 20;

/// A word to include in generated names: one word of 1–20 letters (any script), trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedWord(String);

impl IncludedWord {
    /// Trims and validates `input`.
    pub fn parse(input: &str) -> Result<IncludedWord, WordError> {
        let word = input.trim();
        if word.is_empty() {
            return Err(WordError::Empty);
        }
        if word.chars().count() > MAX_WORD_CHARS {
            return Err(WordError::TooLong);
        }
        if !word.chars().all(char::is_alphabetic) {
            return Err(WordError::NotLetters);
        }
        Ok(IncludedWord(word.to_owned()))
    }

    /// The word as typed, trimmed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a word to include is refused. The API answers all of these with `400` (M5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordError {
    /// Nothing left after trimming.
    Empty,
    /// More than [`MAX_WORD_CHARS`] letters.
    TooLong,
    /// Something other than letters: a space, a digit, punctuation.
    NotLetters,
}

impl std::fmt::Display for WordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WordError::Empty => "the word is empty",
            WordError::TooLong => "the word is longer than 20 letters",
            WordError::NotLetters => "the word must be one word of letters only",
        })
    }
}

impl std::error::Error for WordError {}

/// What to generate: the seed, a mood and a word to include.
#[derive(Debug, Clone, Default)]
pub struct GenerateOptions {
    pub seed: u64,
    pub mood: Mood,
    pub word: Option<IncludedWord>,
}

/// A generated name and its words.
#[derive(Debug, Clone)]
pub struct GeneratedName {
    name: BandName,
    words: Vec<NameWord>,
}

impl GeneratedName {
    pub fn name(&self) -> &BandName {
        &self.name
    }

    /// The name's words in order; joined by spaces, they are the name.
    pub fn words(&self) -> &[NameWord] {
        &self.words
    }

    pub fn into_name(self) -> BandName {
        self.name
    }
}

/// One word of a generated name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameWord {
    /// The word as written in the name: `Wolves`, `of`, `Moonharbor`.
    pub text: String,
    /// Whether the page offers to keep it: a word of the lists or the included word, not a
    /// fixed word or pronoun of the pattern (`The`, `of`, `While`, `She`).
    pub keepable: bool,
    /// Whether it is the word the options asked to include, in the form shown (a typed
    /// `wolf` may show as `Wolves`).
    pub included: bool,
}

/// Makes a random band name from `seed`, in any mood and with no word to include: the same
/// seed always gives the same name. See [`generate_with`].
pub fn generate_name(seed: u64) -> BandName {
    generate_with(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    })
    .into_name()
}

/// Makes a random band name from `options`: the same options always give the same name.
///
/// The name is valid per [`BandName::parse`] with a non-empty key, its words are in Title
/// case (`of`, `the`, `and`, `as`, `with`, `to`, `beyond` and `across` inside it stay
/// lowercase), and it never uses the same word twice (`Crystal Crystals`) or one word inside
/// another (`Wolf and the Werewolves`).
///
/// With a mood, every word of the lists is of that mood or neutral, and at least one is of
/// that mood. With a word, the name contains it: a listed word in any of its forms (the typed
/// one preferred) where the generator could have put it, an unknown one as written, in front of
/// a noun. The included word is exempt from the mood. Generation never fails: when a mood and
/// a word leave too few choices, it falls back to `<Word> <Nouns>` or `<Adjective> <Nouns>`.
pub fn generate_with(options: &GenerateOptions) -> GeneratedName {
    let generated = build(options);
    GeneratedName {
        name: generated.to_name(),
        words: generated.words(),
    }
}

/// The name for `seed` in any mood, with no word: what most tests look at.
#[cfg(test)]
fn generate(seed: u64) -> Generated {
    build(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    })
}

/// How a word to include is placed.
enum Include {
    /// A word of the lists: every form of every entry with the word as one of its forms
    /// (`wolf` and `wolves` for `wolf`; `sleep`, `sleeps`, `slept`, `sleeping` for `slept`;
    /// `static` is an adjective and a noun), and the form typed, which is preferred.
    Listed { parts: Vec<Part>, typed: String },
    /// An unknown word, in Title case: it goes into a modifier slot.
    Unknown(String),
}

/// The forms of a verb, with how each is written.
fn verb_forms(verb: &'static Verb) -> [(&'static str, Written); 4] {
    [
        (verb.base, Written::Base),
        (verb.third, Written::Third),
        (verb.past, Written::Past),
        (verb.ing, Written::Ing),
    ]
}

impl Include {
    fn new(word: &IncludedWord, lexicon: &'static Lexicon) -> Include {
        let lower = word.as_str().to_lowercase();
        let mut parts = Vec::new();
        for adjective in &lexicon.adjectives {
            if adjective.word == lower {
                parts.push(Part::Adjective(adjective));
            }
        }
        for noun in &lexicon.nouns {
            if noun.singular == lower || noun.plural == Some(lower.as_str()) {
                parts.push(Part::Noun(noun));
                if noun.plural.is_some() {
                    parts.push(Part::Nouns(noun));
                }
            }
        }
        for verb in &lexicon.verbs {
            if verb_forms(verb).iter().any(|(form, _)| *form == lower) {
                for (_, written) in verb_forms(verb) {
                    parts.push(Part::Verb(verb, written));
                }
            }
        }
        if parts.is_empty() {
            Include::Unknown(word_case(word.as_str()))
        } else {
            Include::Listed {
                parts,
                typed: lower,
            }
        }
    }

    /// Picks where the word goes in `pattern`. The form typed gets half the draws when the
    /// pattern has a slot for it; otherwise any form that fits.
    fn place(&self, pattern: usize, rng: &mut SplitMix64) -> (usize, Part) {
        let placements = self.placements(pattern);
        if let Include::Listed { typed, .. } = self {
            let as_typed: Vec<(usize, Part)> = placements
                .iter()
                .copied()
                .filter(|(_, part)| part.text().to_lowercase() == *typed)
                .collect();
            if !as_typed.is_empty() && rng.below(2) == 0 {
                return pick(rng, as_typed.into_iter());
            }
        }
        pick(rng, placements.into_iter())
    }

    /// Where the word can go in `pattern`: a slot index and the part to put there.
    fn placements(&self, pattern: usize) -> Vec<(usize, Part)> {
        let slots = PATTERNS[pattern].slots;
        match self {
            Include::Listed { parts, .. } => slots
                .iter()
                .enumerate()
                .flat_map(|(index, slot)| {
                    parts
                        .iter()
                        .filter(|part| slot.accepts(part))
                        .map(move |part| (index, *part))
                })
                .collect(),
            Include::Unknown(_) => slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.is_modifier())
                .map(|(index, _)| (index, Part::Custom))
                .collect(),
        }
    }
}

/// How many patterns to try, and how many draws per pattern, before the fallback. Without a
/// mood or a word, the first draw almost always fits.
const PATTERN_TRIES: usize = 20;
const DRAWS_PER_PATTERN: usize = 10;

/// The pattern of the fallback: `<Adjective> <Nouns>`, with the word to include as the
/// modifier.
const FALLBACK_PATTERN: usize = 2;

fn build(options: &GenerateOptions) -> Generated {
    let lexicon = lexicon();
    let mut rng = SplitMix64(options.seed);
    let mood = options.mood.tag();
    let include = options
        .word
        .as_ref()
        .map(|word| Include::new(word, lexicon));
    // A listed word that fits no slot in any form goes in as written, like an unknown word.
    let include = match include {
        Some(Include::Listed { .. })
            if (0..PATTERNS.len()).all(|p| include.as_ref().unwrap().placements(p).is_empty()) =>
        {
            Some(Include::Unknown(word_case(
                options.word.as_ref().expect("a word").as_str(),
            )))
        }
        include => include,
    };

    // First with every rule. Then, if the word to include only fits frames with no room for
    // a word of the mood ("While He Sleeps" in `dark`), without needing one: the other words
    // still have the mood or none. Then the fallback.
    for carry in [true, false] {
        if !carry && mood.is_none() {
            break;
        }
        let rules = Rules { mood, carry };
        if let Some(generated) = stage(include.as_ref(), rules, lexicon, &mut rng) {
            return generated;
        }
    }
    fallback(options, mood, lexicon, &mut rng)
}

/// One stage of generation: a bounded number of patterns and draws under `rules`.
fn stage(
    include: Option<&Include>,
    rules: Rules,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Option<Generated> {
    let custom = match include {
        Some(Include::Unknown(text)) => Some(text.clone()),
        _ => None,
    };
    for _ in 0..PATTERN_TRIES {
        let pattern = match include {
            None => pick_pattern(rng, |_| true),
            Some(include) => pick_pattern(rng, |p| !include.placements(p).is_empty()),
        };
        for _ in 0..DRAWS_PER_PATTERN {
            let forced = include.map(|include| include.place(pattern, rng));
            if let Some(generated) = attempt(pattern, forced, &custom, rules, lexicon, rng) {
                return Some(generated);
            }
        }
    }
    None
}

/// The mood rules for one draw.
#[derive(Clone, Copy)]
struct Rules {
    /// Every drawn word is of this mood or neutral.
    mood: Option<Tags>,
    /// At least one word carries the mood.
    carry: bool,
}

/// One draw of words for `pattern`, with `forced` put in its slot. `None` when the draw
/// doesn't fit: a slot has no word of the mood, a word repeats, the name is a well-known one,
/// or (if `rules.carry`) no word carries the mood.
fn attempt(
    pattern: usize,
    forced: Option<(usize, Part)>,
    custom: &Option<String>,
    rules: Rules,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Option<Generated> {
    let mood = rules.mood;
    let slots = PATTERNS[pattern].slots;
    let mut parts: Vec<Part> = Vec::with_capacity(slots.len());
    for (index, slot) in slots.iter().enumerate() {
        let part = match forced {
            Some((at, part)) if at == index => part,
            _ => {
                // A pronoun before an included present verb agrees with it ("She Sleeps").
                let third = match (forced, slots.get(index + 1)) {
                    (Some((at, Part::Verb(_, written))), Some(V(Form::Present, _)))
                        if at == index + 1 =>
                    {
                        Some(written == Written::Third)
                    }
                    _ => None,
                };
                draw(*slot, parts.last(), third, mood, lexicon, rng)?
            }
        };
        parts.push(part);
    }
    resolve_articles(&mut parts);
    let mut stems: Vec<&str> = parts.iter().flat_map(Part::stems).collect();
    let count = stems.len();
    stems.sort_unstable();
    stems.dedup();
    if stems.len() != count {
        return None;
    }
    if let (Some(mood), true) = (mood, rules.carry) {
        let carries = parts
            .iter()
            .flat_map(Part::moods)
            .any(|moods| moods.contains(mood));
        if !carries {
            return None;
        }
    }
    let generated = Generated {
        pattern,
        parts,
        custom: custom.clone(),
        included: forced.map(|(at, _)| at),
    };
    (!is_avoided(&generated.text()) && !generated.has_contained_words()).then_some(generated)
}

/// The name when nothing else fits: `<Word> <Nouns>` with the word to include as written, or
/// `<Adjective> <Nouns>` without one. The noun carries the mood (every mood has many plural
/// nouns), so the mood rule holds whatever the first word is, and two words are never a
/// well-known sentence name.
fn fallback(
    options: &GenerateOptions,
    mood: Option<Tags>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Generated {
    let slot = PATTERNS[FALLBACK_PATTERN].slots[1];
    let carries = |moods: Tags| mood.is_none_or(|mood| moods.contains(mood));
    let (first, custom, included) = match &options.word {
        Some(word) => (Part::Custom, Some(word_case(word.as_str())), Some(0)),
        None => {
            let adjectives = lexicon.adjectives.iter().filter(|a| carries(a.moods));
            (Part::Adjective(pick(rng, adjectives)), None, None)
        }
    };
    // A noun that the first word is not in, and that is not in the first word.
    let candidate = |noun: &'static Noun| Generated {
        pattern: FALLBACK_PATTERN,
        parts: vec![first, Part::Nouns(noun)],
        custom: custom.clone(),
        included,
    };
    let nouns = lexicon
        .nouns
        .iter()
        .filter(|n| slot.takes(n) && carries(n.moods) && !candidate(n).has_contained_words());
    let noun = pick(rng, nouns);
    candidate(noun)
}

/// Whether `text` is one of [`AVOIDED_NAMES`].
fn is_avoided(text: &str) -> bool {
    AVOIDED_NAMES.contains(&text.to_ascii_lowercase().as_str())
}

/// Writes each article as `A` or `An`, by the word after it.
fn resolve_articles(parts: &mut [Part]) {
    for index in 0..parts.len() {
        if let Part::Fixed(ARTICLE) = parts[index] {
            let next = parts.get(index + 1).map(Part::text).unwrap_or_default();
            parts[index] = Part::Fixed(if takes_an(&next) { "An" } else { "A" });
        }
    }
}

/// Whether `word` (in Title case) starts with a vowel sound: a vowel letter, or a silent `h`
/// (`An Hour`). The lists have no words like `unicorn` in article slots.
fn takes_an(word: &str) -> bool {
    word.starts_with(['A', 'E', 'I', 'O', 'U'])
        || ["Hour", "Heir"].iter().any(|h| word.starts_with(h))
}

/// The placeholder for an article until the word after it is known.
const ARTICLE: &str = "A|An";

/// Picks a pattern by weight among those `allowed`. At least one pattern is allowed: every
/// word to include fits a modifier slot at least.
fn pick_pattern(rng: &mut SplitMix64, allowed: impl Fn(usize) -> bool) -> usize {
    let weight = |index: usize| {
        if allowed(index) {
            PATTERNS[index].weight
        } else {
            0
        }
    };
    let total: usize = (0..PATTERNS.len()).map(weight).sum();
    let mut pick = rng.below(total);
    for index in 0..PATTERNS.len() {
        if pick < weight(index) {
            return index;
        }
        pick -= weight(index);
    }
    unreachable!("the pick is below the total weight")
}

/// Draws a part for `slot`, of `mood` or neutral. `previous` is the part before it, which a
/// present-tense verb agrees with; `third` asks a subject pronoun for the third person
/// singular or not. `None` when no word of the mood fits.
fn draw(
    slot: Slot,
    previous: Option<&Part>,
    third: Option<bool>,
    mood: Option<Tags>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Option<Part> {
    let fits_mood = |moods: Tags| mood.is_none_or(|mood| moods.is_empty() || moods.contains(mood));
    let nouns = lexicon.nouns.iter().filter(|n| fits_mood(n.moods));
    Some(match slot {
        Fixed(word) => Part::Fixed(word),
        Choice(words) => Part::Fixed(pick(rng, words.iter())),
        Article => Part::Fixed(ARTICLE),
        Subject => Part::Subject(pick(
            rng,
            PRONOUNS
                .iter()
                .filter(|p| third.is_none_or(|third| p.third == third)),
        )),
        Adjective => Part::Adjective(try_pick(
            rng,
            lexicon.adjectives.iter().filter(|a| fits_mood(a.moods)),
        )?),
        V(form, _) => {
            let verbs = lexicon.verbs.iter();
            let verb = try_pick(
                rng,
                verbs.filter(|v| slot.takes_verb(v) && fits_mood(v.moods)),
            )?;
            let written = match form {
                Form::Base => Written::Base,
                Form::Past => Written::Past,
                Form::Ing => Written::Ing,
                Form::Present => match previous {
                    Some(Part::Subject(pronoun)) if pronoun.third => Written::Third,
                    Some(Part::Subject(_)) => Written::Base,
                    _ => unreachable!("a present-tense verb follows a subject"),
                },
            };
            Part::Verb(verb, written)
        }
        N(_) | Mass(_) | One(_) | Among(_) => {
            Part::Noun(try_pick(rng, nouns.filter(|n| slot.takes(n)))?)
        }
        Ns(_) => Part::Nouns(try_pick(rng, nouns.filter(|n| slot.takes(n)))?),
        Compound => {
            let firsts = nouns.clone().filter(|n| compound_first(n));
            let seconds = nouns.filter(|n| compound_second(n));
            // Most pairs join well; a few tries find one, or the draw fails.
            let mut found = None;
            for _ in 0..COMPOUND_TRIES {
                let first = try_pick(rng, firsts.clone())?;
                let second = try_pick(rng, seconds.clone())?;
                if joins_well(first.singular, second.singular) {
                    found = Some(Part::Compound(first, second));
                    break;
                }
            }
            found?
        }
    })
}

/// How many pairs a compound slot tries before the draw fails.
const COMPOUND_TRIES: usize = 50;

/// One of `items`, picked evenly; `None` if there are none.
fn try_pick<T>(rng: &mut SplitMix64, items: impl Iterator<Item = T> + Clone) -> Option<T> {
    let count = items.clone().count();
    if count == 0 {
        return None;
    }
    items.into_iter().nth(rng.below(count))
}

/// One of `items`, picked evenly, for lists known not to be empty: fixed words, pronouns,
/// placements, and the fallback's words, which every mood has many of.
fn pick<T>(rng: &mut SplitMix64, items: impl Iterator<Item = T> + Clone) -> T {
    try_pick(rng, items).expect("the list is not empty")
}

/// A word to include as it goes into a name: as written, with the first letter in upper case
/// (`zephyrine` → `Zephyrine`, `McKay` stays). A first letter whose upper case is another
/// letter (`µ`, the micro sign, would become a Greek `Μ`) stays as it is.
fn word_case(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let upper: String = first.to_uppercase().collect();
    let first = if upper.to_lowercase() == first.to_lowercase().to_string() {
        upper
    } else {
        first.to_string()
    };
    first + chars.as_str()
}

/// `wolves` → `Wolves`. The lists are lowercase ASCII.
fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// The word lists, parsed once.
struct Lexicon {
    adjectives: Vec<Word>,
    nouns: Vec<Noun>,
    verbs: Vec<Verb>,
}

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| Lexicon {
        adjectives: parse_all(ADJECTIVES_TXT, parse_word),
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

fn fields(line: &str) -> Vec<&str> {
    line.split('|').map(str::trim).collect()
}

fn check_word(word: &str) -> Result<(), String> {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()) {
        Ok(())
    } else {
        Err(format!("{word:?} is not a lowercase ASCII word"))
    }
}

/// `word` or `word | moods`.
fn parse_word(line: &'static str) -> Result<Word, String> {
    let (word, moods) = match fields(line)[..] {
        [word] => (word, ""),
        [word, moods] => (word, moods),
        _ => return Err("expected `word | moods`".into()),
    };
    check_word(word)?;
    Ok(Word {
        word,
        moods: Tags::parse(moods, &MOOD_NAMES)?,
    })
}

/// `singular [plural] | kinds` or `singular [plural] | kinds | moods`.
fn parse_noun(line: &'static str) -> Result<Noun, String> {
    let (forms, kinds, moods) = match fields(line)[..] {
        [forms, kinds] => (forms, kinds, ""),
        [forms, kinds, moods] => (forms, kinds, moods),
        _ => return Err("expected `forms | kinds | moods`".into()),
    };
    let (singular, plural) = match forms.split(' ').collect::<Vec<_>>()[..] {
        [singular] => (singular, None),
        [singular, plural] if singular != plural => (singular, Some(plural)),
        _ => return Err("expected a singular and an optional, different plural".into()),
    };
    check_word(singular)?;
    if let Some(plural) = plural {
        check_word(plural)?;
    }
    let kinds = Tags::parse(kinds, &KIND_NAMES)?;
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
        moods: Tags::parse(moods, &MOOD_NAMES)?,
    })
}

/// `base third past ing | uses` or `base third past ing | uses | moods`.
fn parse_verb(line: &'static str) -> Result<Verb, String> {
    let (forms, uses, moods) = match fields(line)[..] {
        [forms, uses] => (forms, uses, ""),
        [forms, uses, moods] => (forms, uses, moods),
        _ => return Err("expected `forms | uses | moods`".into()),
    };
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
    Ok(Verb {
        base,
        third,
        past,
        ing,
        uses,
        moods: Tags::parse(moods, &MOOD_NAMES)?,
    })
}

/// SplitMix64 (Steele, Lea and Flood, 2014): a tiny, fast PRNG with good statistical quality
/// for this use. Not for anything secret.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (`n > 0`), by multiplying instead of `%`: the bias is at most
    /// `n / 2^64`, nothing for lists of a few hundred words.
    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::HashSet;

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

    const PINNED: [&str; 5] = [
        "Paint Me the Alley",
        "The Honey Telescopes",
        "Starlight and the Dancers",
        "Scarlet Town",
        "Oars of the Glacier",
    ];

    #[test]
    fn ten_thousand_seeds_give_valid_names() {
        for seed in 0..10_000 {
            let name = generate_name(seed);
            // `BandName` is valid by construction; parsing the text again checks that the
            // name round-trips and keeps a non-empty key.
            let reparsed = BandName::parse(name.as_str())
                .unwrap_or_else(|e| panic!("seed {seed}: {:?} is invalid: {e}", name.as_str()));
            assert_eq!(reparsed, name);
            assert!(!name.normalized().key().is_empty());
        }
    }

    #[test]
    fn every_pattern_occurs() {
        let used: HashSet<usize> = (0..2_000).map(|seed| generate(seed).pattern).collect();
        assert_eq!(used.len(), PATTERNS.len(), "patterns used: {used:?}");
    }

    #[test]
    fn patterns_are_picked_by_their_weights() {
        let seeds = 100_000;
        let mut counts = [0usize; PATTERNS.len()];
        for seed in 0..seeds {
            counts[pick_pattern(&mut SplitMix64(seed), |_| true)] += 1;
        }
        let total: usize = PATTERNS.iter().map(|p| p.weight).sum();
        assert_eq!(total, 100, "weights are percentages");
        for (index, &count) in counts.iter().enumerate() {
            let expected = seeds as usize * PATTERNS[index].weight / total;
            assert!(
                count.abs_diff(expected) < expected / 10,
                "pattern {index} picked {count} times, expected about {expected}"
            );
        }
    }

    #[test]
    fn compounds_and_verb_phrases_are_rarer_than_two_word_shapes() {
        let two_words = PATTERNS
            .iter()
            .filter(|p| p.slots.len() == 2)
            .map(|p| p.weight)
            .min()
            .unwrap();
        for pattern in &PATTERNS {
            if pattern
                .slots
                .iter()
                .any(|s| matches!(s, Slot::Compound | Slot::Verb(..)))
            {
                assert!(pattern.weight < two_words, "{:?}", pattern.slots);
            }
        }
    }

    #[test]
    fn slots_get_words_of_their_kinds() {
        for seed in 0..10_000 {
            let generated = generate(seed);
            let slots = PATTERNS[generated.pattern].slots;
            assert_eq!(slots.len(), generated.parts.len());
            for (slot, part) in slots.iter().zip(&generated.parts) {
                let text = generated.text();
                // A plain noun only where the slot allows plain nouns.
                if let (
                    N(kinds) | Mass(kinds) | One(kinds) | Ns(kinds),
                    Part::Noun(noun) | Part::Nouns(noun),
                ) = (*slot, *part)
                {
                    assert!(
                        !noun.kinds.intersects(PLAIN) || kinds.intersects(PLAIN),
                        "{text:?}: plain {}",
                        noun.singular
                    );
                }
                match (*slot, *part) {
                    (Fixed(want), Part::Fixed(got)) => assert_eq!(want, got),
                    (Choice(words), Part::Fixed(got)) => assert!(words.contains(&got)),
                    (Article, Part::Fixed(got)) => assert!(["A", "An"].contains(&got)),
                    (Adjective, Part::Adjective(_)) | (Subject, Part::Subject(_)) => {}
                    (V(form, uses), Part::Verb(verb, written)) => {
                        assert!(verb.uses.intersects(uses), "{text:?}: {}", verb.base);
                        let forms: &[Written] = match form {
                            Form::Base => &[Written::Base],
                            Form::Present => &[Written::Base, Written::Third],
                            Form::Past => &[Written::Past],
                            Form::Ing => &[Written::Ing],
                        };
                        assert!(forms.contains(&written), "{text:?}");
                    }
                    (N(kinds), Part::Noun(noun)) => {
                        assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                    }
                    (Among(words), Part::Noun(noun)) => assert!(words.contains(&noun.singular)),
                    (One(kinds), Part::Noun(noun)) => {
                        assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                        assert!(noun.plural.is_some(), "{text:?}");
                    }
                    (Mass(kinds), Part::Noun(noun)) => {
                        assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                        assert!(noun.plural.is_none(), "{text:?}");
                    }
                    (Ns(kinds), Part::Nouns(noun)) => {
                        assert!(noun.kinds.intersects(kinds), "{text:?}: {}", noun.singular);
                        assert!(noun.plural.is_some(), "{text:?}");
                    }
                    (Compound, Part::Compound(first, second)) => {
                        assert!(compound_first(first), "{text:?}");
                        assert!(compound_second(second), "{text:?}");
                        assert!(joins_well(first.singular, second.singular), "{text:?}");
                    }
                    (slot, part) => panic!("{slot:?} got {part:?}"),
                }
            }
        }
    }

    #[test]
    fn the_of_pattern_takes_no_creature_or_person_after_of() {
        // "Daisies of Bee" was the reason for kinds (ADR-21).
        for seed in 0..10_000 {
            let generated = generate(seed);
            if let [_, Part::Fixed("of"), Part::Noun(tail)] = generated.parts[..] {
                assert!(
                    !tail.kinds.intersects(CREATURE.or(PERSON)),
                    "{}",
                    generated.text()
                );
            }
        }
    }

    #[test]
    fn plain_nouns_never_head_a_phrase() {
        // "Suitcases of the Crypt", "Haunt the Jacket", "Bottle and the Wolves", "The Glitter
        // Radios", "Wolves of the Street": plain nouns only follow an adjective or modify.
        let heads = |slots: &[Slot]| -> Vec<usize> {
            match slots {
                [Ns(_), Fixed("of"), ..] => vec![0, slots.len() - 1],
                [V(..), Fixed("the"), _] => vec![2],
                [Ns(_), V(..), Fixed("the"), _] => vec![0, 3],
                [V(..), Fixed("Me"), Fixed("the"), _] => vec![3],
                [Fixed("We"), V(..), Fixed("as"), _] => vec![3],
                [V(..), Fixed("with"), _] => vec![2],
                [Fixed("As"), Subject, V(..), Choice(_), Fixed("the"), _] => vec![5],
                [Article, _, Fixed("to"), _] => vec![1],
                [_, Fixed("and"), Fixed("the"), _] => vec![0, 3],
                [N(_), Ns(_)] => vec![1],
                [Fixed("The"), N(_), Ns(_)] => vec![2],
                _ => vec![],
            }
        };
        let mut checked = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            for index in heads(PATTERNS[generated.pattern].slots) {
                if let Part::Noun(noun) | Part::Nouns(noun) = generated.parts[index] {
                    assert!(!noun.kinds.intersects(PLAIN), "{}", generated.text());
                    checked += 1;
                }
            }
        }
        assert!(checked > 5_000, "only {checked} heads checked");
        let plain = lexicon().nouns.iter().filter(|n| n.kinds.intersects(PLAIN));
        assert!(plain.count() >= 40, "the plain marker is used");
    }

    #[test]
    fn verbs_never_take_a_person() {
        // The object of a verb is the last part of a pattern with a transitive verb.
        let mut checked = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            let transitive = PATTERNS[generated.pattern]
                .slots
                .iter()
                .any(|s| matches!(s, V(_, uses) if uses.intersects(TRANSITIVE.or(GIVING))));
            if let (true, Some(Part::Noun(noun) | Part::Nouns(noun))) =
                (transitive, generated.parts.last())
            {
                assert!(!noun.kinds.intersects(PERSON), "{}", generated.text());
                checked += 1;
            }
        }
        assert!(checked > 1_000, "only {checked} objects checked");
    }

    // Sentences (M5.5).

    #[test]
    fn transitive_verbs_have_an_object_and_intransitive_ones_none() {
        // In every pattern, a transitive verb is followed by "the" or "Me the" and a noun,
        // and an intransitive verb ends the name or is followed by "as" or "with".
        let mut sentences = 0;
        for pattern in &PATTERNS {
            for (index, slot) in pattern.slots.iter().enumerate() {
                let V(_, uses) = *slot else { continue };
                sentences += 1;
                let rest = &pattern.slots[index + 1..];
                let transitive = uses.intersects(TRANSITIVE.or(GIVING));
                assert!(
                    transitive != uses.intersects(INTRANSITIVE),
                    "a verb slot is either transitive or intransitive: {:?}",
                    pattern.slots
                );
                if transitive {
                    assert!(
                        matches!(
                            rest,
                            [Fixed("the"), N(_) | One(_) | Ns(_)]
                                | [Fixed("Me"), Fixed("the"), One(_)]
                        ),
                        "{:?}",
                        pattern.slots
                    );
                } else {
                    assert!(
                        matches!(
                            rest,
                            [] | [Fixed("as" | "with"), Ns(_)] | [Choice(_), Fixed("the"), One(_)]
                        ),
                        "{:?}",
                        pattern.slots
                    );
                }
            }
        }
        assert!(sentences >= 10, "{sentences} verb slots");
        // And the slots only get verbs with that use (checked per name in
        // `slots_get_words_of_their_kinds`).
        for seed in 0..10_000 {
            let generated = generate(seed);
            let slots = PATTERNS[generated.pattern].slots;
            for (slot, part) in slots.iter().zip(&generated.parts) {
                if let Part::Verb(verb, _) = part {
                    assert!(slot.takes_verb(verb), "{}", generated.text());
                }
            }
        }
    }

    #[test]
    fn giving_verbs_take_no_plain_object() {
        // "Send Me the Mountain", never "Sisters Sent the Maze".
        let lexicon = lexicon();
        let send = lexicon.verbs.iter().find(|v| v.base == "send").unwrap();
        let wake = lexicon.verbs.iter().find(|v| v.base == "wake").unwrap();
        assert!(V(Form::Base, GIVING).takes_verb(send));
        assert!(!V(Form::Past, TRANSITIVE).takes_verb(send));
        assert!(V(Form::Past, TRANSITIVE).takes_verb(wake));
        let sing = lexicon.verbs.iter().find(|v| v.base == "sing").unwrap();
        assert!(
            V(Form::Present, INTRANSITIVE).takes_verb(sing),
            "While She Sings"
        );
    }

    #[test]
    fn present_verbs_agree_with_their_pronoun() {
        // She sleeps, he sleeps; I, we, you, they sleep.
        let mut checked = 0;
        for seed in 0..20_000 {
            let generated = generate(seed);
            for pair in generated.parts.windows(2) {
                if let [Part::Subject(pronoun), Part::Verb(verb, written)] = *pair {
                    let slot = PATTERNS[generated.pattern]
                        .slots
                        .iter()
                        .find(|s| matches!(s, V(..)))
                        .unwrap();
                    if matches!(slot, V(Form::Present, _)) {
                        let third = ["She", "He"].contains(&pronoun.word);
                        let want = if third { Written::Third } else { Written::Base };
                        assert_eq!(written, want, "{}", generated.text());
                        let word = if third { verb.third } else { verb.base };
                        assert!(
                            generated.text().ends_with(&title_case(word)),
                            "{}",
                            generated.text()
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 200, "only {checked} present verbs checked");
    }

    #[test]
    fn articles_match_the_next_word() {
        assert!(takes_an("Eon") && takes_an("Hour") && takes_an("Undertow"));
        assert!(!takes_an("Season") && !takes_an("Harbor"));
        let mut checked = 0;
        for seed in 0..20_000 {
            let text = generate(seed).text();
            let words: Vec<&str> = text.split(' ').collect();
            if let ["A" | "An", next, ..] = words[..] {
                assert_eq!(words[0] == "An", takes_an(next), "{text}");
                checked += 1;
            }
        }
        assert!(checked > 100, "only {checked} articles checked");
    }

    #[test]
    fn avoided_names_never_come_out() {
        assert!(is_avoided("While She Sleeps"));
        assert!(is_avoided("A Day to Remember"));
        assert!(!is_avoided("While He Sleeps"));
        for seed in 0..10_000 {
            let text = generate(seed).text();
            assert!(!is_avoided(&text), "{text}");
        }
    }

    /// The sentence patterns are the last ones in the table.
    const FIRST_SENTENCE: usize = 11;

    #[test]
    fn sentences_are_about_a_quarter_of_the_weight() {
        for pattern in &PATTERNS[..FIRST_SENTENCE] {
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
        let sentences: usize = PATTERNS[FIRST_SENTENCE..].iter().map(|p| p.weight).sum();
        assert!((20..=30).contains(&sentences), "{sentences} of 100");
        assert_eq!(
            PATTERNS.len() - FIRST_SENTENCE,
            8,
            "eight sentence patterns"
        );
    }

    #[test]
    fn compounds_join_well() {
        assert!(joins_well("moon", "harbor"));
        assert!(joins_well("ash", "wolf"));
        assert!(!joins_well("moon", "nest"), "doubled letter at the seam");
        assert!(!joins_well("fire", "fox"), "blocked");
        assert!(!joins_well("water", "gate"), "blocked");
        assert_eq!(
            [
                "moon", "stone", "fire", "harbor", "maple", "comet", "galaxy"
            ]
            .map(syllables),
            [1, 1, 1, 2, 2, 2, 3]
        );
        let noun = |line| parse_noun(line).unwrap();
        assert!(compound_first(&noun("moon moons | nature")));
        assert!(!compound_first(&noun("jade | material")), "not elemental");
        assert!(!compound_first(&noun("wax | material")), "not elemental");
        assert!(compound_second(&noun("harbor harbors | place")));
        assert!(compound_second(&noun("raven ravens | creature")));
        assert!(
            !compound_second(&noun("beach beaches | place")),
            "not a built place"
        );
        assert!(
            !compound_second(&noun("museum museums | place plain")),
            "not a built place"
        );
        assert!(
            !compound_second(&noun("owl owls | creature")),
            "starts with a vowel"
        );
        assert!(
            !compound_second(&noun("panther panthers | creature")),
            "too long"
        );
        assert!(
            !compound_second(&noun("galaxy galaxies | nature place")),
            "nature"
        );
        assert!(!compound_second(&noun("bell bells | object")), "an object");
    }

    #[test]
    fn compound_word_lists_name_listed_nouns() {
        let nouns = &lexicon().nouns;
        let find = |word: &str| nouns.iter().find(|n| n.singular == word);
        for word in COMPOUND_FIRSTS {
            let noun = find(word).unwrap_or_else(|| panic!("{word:?} is not a noun"));
            assert!(noun.kinds.intersects(NATURE.or(MATERIAL)), "{word:?}");
        }
        for word in COMPOUND_BUILT {
            let noun = find(word).unwrap_or_else(|| panic!("{word:?} is not a noun"));
            assert!(noun.kinds.intersects(PLACE), "{word:?}");
            assert!(!noun.kinds.intersects(NATURE.or(PLAIN)), "{word:?}");
        }
    }

    #[test]
    fn nine_thousand_of_ten_thousand_seeds_give_different_names() {
        let names: HashSet<String> = (0..10_000)
            .map(|seed| generate_name(seed).as_str().to_owned())
            .collect();
        assert!(names.len() >= 9_000, "only {} distinct names", names.len());
    }

    #[test]
    fn words_are_in_title_case_except_the_small_words() {
        for seed in 0..2_000 {
            let name = generate_name(seed);
            for (i, word) in name.as_str().split(' ').enumerate() {
                let small = ["of", "the", "and", "as", "with", "to"].contains(&word)
                    || PREPOSITIONS.contains(&word);
                if i > 0 && small {
                    continue;
                }
                let first = word.chars().next().unwrap();
                assert!(first.is_ascii_uppercase(), "{:?}", name.as_str());
                assert!(
                    word[1..].chars().all(|c| c.is_ascii_lowercase()),
                    "{:?}",
                    name.as_str()
                );
            }
        }
    }

    #[test]
    fn a_name_never_uses_the_same_word_twice() {
        // Plurals count as their singular, and a compound as its two nouns, so
        // `Crystal Crystals` and `Moonwolf and the Wolves` repeat.
        for seed in 0..10_000 {
            let generated = generate(seed);
            let stems: Vec<&str> = generated.parts.iter().flat_map(Part::stems).collect();
            let unique: HashSet<&str> = stems.iter().copied().collect();
            assert_eq!(unique.len(), stems.len(), "{:?}", generated.text());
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

    // The word lists.

    #[test]
    fn every_line_parses() {
        for line in entries(ADJECTIVES_TXT) {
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
        assert!(parse_noun("wolf wolves | creature | dark folk").is_ok());
        assert!(parse_noun("rust | material").is_ok());
        assert!(parse_noun("wolf wolves").is_err(), "no kind");
        assert!(parse_noun("wolf wolves | | dark").is_err(), "empty kinds");
        assert!(parse_noun("wolf wolves | beast").is_err(), "unknown kind");
        assert!(
            parse_noun("wolf wolves | creature | gloomy").is_err(),
            "unknown mood"
        );
        assert!(
            parse_noun("wolf wolves | creature creature").is_err(),
            "tag twice"
        );
        assert!(
            parse_noun("sheep sheep | creature").is_err(),
            "plural is the singular"
        );
        assert!(parse_noun("a b c | creature").is_err(), "three forms");
        assert!(parse_noun("Wolf wolves | creature").is_err(), "uppercase");
        assert!(parse_noun("jacket jackets | object plain").is_ok());
        assert!(parse_noun("jacket jackets | plain").is_err(), "plain alone");
        assert!(parse_noun("weekend weekends | time plain").is_ok());
        assert!(
            parse_noun("wolf wolves | creature plain").is_err(),
            "a plain creature"
        );
        assert!(parse_verb("sleep sleeps slept sleeping | intransitive | dreamy").is_ok());
        assert!(parse_verb("read reads read reading | transitive giving").is_ok());
        assert!(
            parse_verb("sleep sleeps slept | intransitive").is_err(),
            "three forms"
        );
        assert!(parse_verb("sleep sleeps slept sleeping").is_err(), "no use");
        assert!(
            parse_verb("sleep sleeps slept sleeping | dreamy").is_err(),
            "a mood, not a use"
        );
        assert!(
            parse_verb("give gives gave giving | giving").is_err(),
            "giving alone"
        );
        assert!(
            parse_verb("Sleep sleeps slept sleeping | intransitive").is_err(),
            "uppercase"
        );
        assert!(parse_word("velvet | dreamy").is_ok());
        assert!(parse_word("velvet").is_ok());
        assert!(parse_word("velvet | dreamy | x").is_err());
        assert!(parse_word("old-fashioned").is_err());
        assert!(
            parse_word("velvet | creature").is_err(),
            "a kind is not a mood"
        );
    }

    #[test]
    fn lists_have_no_duplicates() {
        let lexicon = lexicon();
        for (list, words) in [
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
            lexicon.adjectives.len() >= 400,
            "{} adjectives",
            lexicon.adjectives.len()
        );
        assert!(lexicon.nouns.len() >= 600, "{} nouns", lexicon.nouns.len());
        let with = |uses: Tags| {
            lexicon
                .verbs
                .iter()
                .filter(|v| v.uses.intersects(uses))
                .count()
        };
        assert!(
            with(TRANSITIVE) >= 60,
            "{} transitive verbs",
            with(TRANSITIVE)
        );
        assert!(
            with(INTRANSITIVE) >= 40,
            "{} intransitive verbs",
            with(INTRANSITIVE)
        );
    }

    #[test]
    fn every_kind_has_enough_nouns() {
        for (index, kind) in KIND_NAMES[..KIND_COUNT].iter().enumerate() {
            let count = lexicon()
                .nouns
                .iter()
                .filter(|n| n.kinds.contains(Tags::bit(index)))
                .count();
            assert!(count >= 40, "{count} nouns of kind {kind}");
        }
    }

    #[test]
    fn every_mood_has_enough_words_of_each_part_and_kind() {
        let lexicon = lexicon();
        for (index, mood) in MOOD_NAMES.iter().enumerate() {
            let mood_bit = Tags::bit(index);
            let adjectives = lexicon
                .adjectives
                .iter()
                .filter(|w| w.moods.contains(mood_bit));
            let verbs = lexicon.verbs.iter().filter(|w| w.moods.contains(mood_bit));
            let nouns: Vec<&Noun> = lexicon
                .nouns
                .iter()
                .filter(|n| n.moods.contains(mood_bit))
                .collect();
            assert!(adjectives.count() >= 60, "{mood}: too few adjectives");
            assert!(verbs.count() >= 12, "{mood}: too few verbs");
            assert!(nouns.len() >= 100, "{mood}: {} nouns", nouns.len());
            // Spread over the kinds, so every slot can be filled in every mood.
            for (k, kind) in KIND_NAMES[..KIND_COUNT].iter().enumerate() {
                let count = nouns
                    .iter()
                    .filter(|n| n.kinds.contains(Tags::bit(k)))
                    .count();
                assert!(count >= 7, "{mood}: {count} nouns of kind {kind}");
            }
        }
    }

    #[test]
    fn every_slot_has_words() {
        let lexicon = lexicon();
        for pattern in &PATTERNS {
            for slot in pattern.slots {
                let count = match *slot {
                    Fixed(_) | Choice(_) | Subject | Article => continue,
                    Adjective => lexicon.adjectives.len(),
                    V(_, uses) => {
                        let count = lexicon.verbs.iter().filter(|v| slot.takes_verb(v)).count();
                        // "Bring Me the …" draws from the shorter list of giving verbs.
                        let least = if uses == GIVING { 10 } else { 40 };
                        assert!(count >= least, "{slot:?} has {count} verbs");
                        continue;
                    }
                    Among(words) => {
                        // A short list: every listed word is a time noun of the lists.
                        for word in words {
                            let noun = lexicon.nouns.iter().find(|n| n.singular == *word);
                            assert!(noun.is_some_and(|n| n.kinds.intersects(TIME)), "{word}");
                        }
                        assert!(words.len() >= 20, "{slot:?}");
                        continue;
                    }
                    N(_) | Mass(_) | One(_) | Ns(_) => {
                        // Every mood can fill a noun slot with words of its own.
                        for (index, mood) in MOOD_NAMES.iter().enumerate() {
                            let count = lexicon
                                .nouns
                                .iter()
                                .filter(|n| slot.takes(n) && n.moods.contains(Tags::bit(index)))
                                .count();
                            assert!(count >= 8, "{slot:?} has {count} {mood} nouns");
                        }
                        lexicon.nouns.iter().filter(|n| slot.takes(n)).count()
                    }
                    Compound => {
                        // A short list of first parts, so many seconds: over 1,000 compounds.
                        let firsts = lexicon.nouns.iter().filter(|n| compound_first(n)).count();
                        let seconds = lexicon.nouns.iter().filter(|n| compound_second(n)).count();
                        assert!(firsts >= 20, "{firsts} compound firsts");
                        seconds
                    }
                };
                assert!(count >= 40, "{slot:?} has {count} words");
            }
        }
    }

    /// Words left out on purpose (SPEC §6.5): hate-group words and slogans, drugs, weapons,
    /// slurs and brands. A word here must not come back in any list.
    const EXCLUDED: &[&str] = &[
        "black",
        "white",
        "grey",
        "gray",
        "proud",
        "dawn",
        "blood",
        "soil",
        "cross",
        "front",
        "guard",
        "order",
        "honor",
        "honour",
        "aryan",
        "pure",
        "holy",
        "savage",
        "tribal",
        "brother",
        "brotherhood",
        "knight",
        "soldier",
        "legion",
        "crusade",
        "crusader",
        "rune",
        "wheel",
        "hammer",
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
        "gun",
        "rifle",
        "bullet",
        "bomb",
        "knife",
        "dagger",
        "sword",
        "blade",
        "axe",
        "weed",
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
        "master",
        "lunatic",
        "crazy",
        "insane",
        "mad",
        "lame",
        "dumb",
        "dead",
        "dying",
        "red",
        "yellow",
        "brown",
        "angel",
        "devil",
        "demon",
        "satan",
        "hell",
        "god",
        "prophet",
        "martyr",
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
    ];

    #[test]
    fn excluded_words_stay_out() {
        let lexicon = lexicon();
        let words: Vec<&str> = lexicon
            .adjectives
            .iter()
            .map(|w| w.word)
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

    // Options: a mood and a word to include (M5.2).

    fn options(seed: u64, mood: Mood, word: Option<&str>) -> GenerateOptions {
        GenerateOptions {
            seed,
            mood,
            word: word.map(|w| IncludedWord::parse(w).unwrap()),
        }
    }

    /// The moods of a name's listed words, leaving out the included word.
    fn other_moods(generated: &Generated) -> Vec<Tags> {
        generated
            .parts
            .iter()
            .enumerate()
            .filter(|(index, _)| generated.included != Some(*index))
            .flat_map(|(_, part)| part.moods())
            .collect()
    }

    /// Listed words in several forms and parts of speech (`sent` fits no slot as a past, but
    /// its plain form does: "Send Me the Mountain"), and unknown words.
    const LISTED_WORDS: [&str; 10] = [
        "wolf", "wolves", "slept", "sleeps", "hollow", "static", "rust", "midnight", "foxes",
        "sent",
    ];
    const UNKNOWN_WORDS: [&str; 3] = ["Zephyrine", "Zoë", "kraken"];

    /// The forms `word` may take in a name, lowercase: every form of its entries, or the word
    /// itself if it is not listed.
    fn forms_of(word: &str) -> Vec<String> {
        match Include::new(&IncludedWord::parse(word).unwrap(), lexicon()) {
            Include::Listed { parts, .. } => {
                parts.iter().map(|p| p.text().to_lowercase()).collect()
            }
            Include::Unknown(text) => vec![text.to_lowercase()],
        }
    }

    #[test]
    fn moods_parse_and_print() {
        let names: Vec<&str> = Mood::ALL[1..].iter().map(|m| m.as_str()).collect();
        assert_eq!(names, MOOD_NAMES, "the moods of the lists");
        for mood in Mood::ALL {
            assert_eq!(mood.as_str().parse::<Mood>(), Ok(mood));
            assert_eq!(mood.to_string().to_uppercase().parse::<Mood>(), Ok(mood));
        }
        assert_eq!(Mood::default(), Mood::Any);
        assert_eq!("gloomy".parse::<Mood>(), Err(UnknownMood));
        assert_eq!("".parse::<Mood>(), Err(UnknownMood));
    }

    #[test]
    fn words_to_include_are_one_word_of_letters() {
        assert_eq!(IncludedWord::parse(" wolf ").unwrap().as_str(), "wolf");
        assert!(IncludedWord::parse("Zoë").is_ok(), "any script");
        assert!(IncludedWord::parse("Ωμέγα").is_ok());
        assert!(IncludedWord::parse(&"a".repeat(20)).is_ok());
        assert_eq!(IncludedWord::parse(""), Err(WordError::Empty));
        assert_eq!(IncludedWord::parse("   "), Err(WordError::Empty));
        assert_eq!(
            IncludedWord::parse(&"a".repeat(21)),
            Err(WordError::TooLong)
        );
        for bad in [
            "two words",
            "wolf1",
            "rock-n-roll",
            "wolf!",
            "o'neil",
            "a_b",
        ] {
            assert_eq!(
                IncludedWord::parse(bad),
                Err(WordError::NotLetters),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_default_options_give_the_plain_names() {
        for seed in 0..200 {
            let name = generate_with(&options(seed, Mood::Any, None));
            assert_eq!(name.name(), &generate_name(seed));
            assert!(name.words().iter().all(|w| !w.included));
        }
    }

    #[test]
    fn a_mood_takes_only_its_own_and_neutral_words() {
        for mood in &Mood::ALL[1..] {
            let tag = mood.tag().unwrap();
            for seed in 0..2_000 {
                let generated = build(&options(seed, *mood, None));
                let text = generated.text();
                let moods = other_moods(&generated);
                for moods in &moods {
                    assert!(moods.is_empty() || moods.contains(tag), "{mood}: {text}");
                }
                assert!(
                    moods.iter().any(|m| m.contains(tag)),
                    "{mood}: {text} has no {mood} word"
                );
            }
        }
    }

    #[test]
    fn every_mood_uses_many_patterns() {
        // A mood narrows the words, not the shapes: sentences come out in every mood.
        for mood in &Mood::ALL[1..] {
            let patterns: HashSet<usize> = (0..3_000)
                .map(|seed| build(&options(seed, *mood, None)).pattern)
                .collect();
            assert!(patterns.len() >= 15, "{mood}: {} patterns", patterns.len());
            assert!(
                patterns.iter().any(|p| *p >= FIRST_SENTENCE),
                "{mood}: no sentences"
            );
        }
    }

    #[test]
    fn an_included_word_is_always_in_the_name() {
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for mood in Mood::ALL {
                for seed in 0..200 {
                    let name = generate_with(&options(seed, mood, Some(word)));
                    let included: Vec<&NameWord> =
                        name.words().iter().filter(|w| w.included).collect();
                    assert_eq!(included.len(), 1, "{word} {mood}: {:?}", name.name());
                    // In one of its forms: "wolf" may come out as "Wolves".
                    assert!(
                        forms_of(word).contains(&included[0].text.to_lowercase()),
                        "{word} {mood}: {:?}",
                        name.name()
                    );
                    assert!(included[0].keepable);
                    let words: Vec<&str> = name.name().as_str().split(' ').collect();
                    assert!(words.contains(&included[0].text.as_str()));
                }
            }
        }
    }

    #[test]
    fn an_included_word_keeps_the_mood_rule_for_the_other_words() {
        // `wolf` is dark and folk: in `cosmic` it is exempt, but no other word is of a
        // mood other than cosmic.
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for mood in &Mood::ALL[1..] {
                let tag = mood.tag().unwrap();
                for seed in 0..200 {
                    let generated = build(&options(seed, *mood, Some(word)));
                    for moods in other_moods(&generated) {
                        assert!(
                            moods.is_empty() || moods.contains(tag),
                            "{word} {mood}: {}",
                            generated.text()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_listed_word_goes_where_the_generator_could_put_it() {
        let mut placed = 0;
        for word in LISTED_WORDS {
            for seed in 0..300 {
                let generated = build(&options(seed, Mood::Any, Some(word)));
                let index = generated.included.unwrap();
                let part = generated.parts[index];
                if generated.custom.is_none() {
                    let slot = PATTERNS[generated.pattern].slots[index];
                    assert!(slot.accepts(&part), "{word}: {}", generated.text());
                    placed += 1;
                }
            }
        }
        assert_eq!(placed, LISTED_WORDS.len() * 300, "no listed word fell back");
    }

    #[test]
    fn a_listed_word_takes_its_other_forms_too() {
        // "wolf" is not stuck in "<Adjective> Wolf": it comes out as "Wolves" in other shapes.
        let names: Vec<Generated> = (0..50)
            .map(|seed| build(&options(seed, Mood::Any, Some("wolf"))))
            .collect();
        let patterns: HashSet<usize> = names.iter().map(|g| g.pattern).collect();
        assert!(patterns.len() >= 4, "{} patterns", patterns.len());
        let texts: Vec<String> = names
            .iter()
            .map(|g| g.part_text(&g.parts[g.included.unwrap()]))
            .collect();
        let typed = texts.iter().filter(|t| *t == "Wolf").count();
        assert!(typed > 0 && typed < 50, "{typed} of 50 as typed");
        // The typed form is preferred: more than its plain share.
        let plural = (0..200)
            .filter(|seed| {
                let name = generate_with(&options(*seed, Mood::Any, Some("wolves")));
                name.words()
                    .iter()
                    .any(|w| w.included && w.text == "Wolves")
            })
            .count();
        assert!(plural > 120, "{plural} of 200 as typed");
    }

    #[test]
    fn an_included_present_verb_agrees_with_its_pronoun() {
        let mut checked = 0;
        for word in ["sleep", "sleeps", "slept"] {
            for seed in 0..300 {
                let text = generate_with(&options(seed, Mood::Any, Some(word)))
                    .into_name()
                    .as_str()
                    .to_owned();
                let words: Vec<&str> = text.split(' ').collect();
                for pair in words.windows(2) {
                    match pair {
                        ["She" | "He", verb] if verb.starts_with("Sleep") => {
                            assert_eq!(*verb, "Sleeps", "{text}");
                            checked += 1;
                        }
                        ["I" | "We" | "You" | "They", verb] if verb.starts_with("Sleep") => {
                            assert!(*verb == "Sleep" || *verb == "Slept", "{text}");
                        }
                        _ => {}
                    }
                }
                assert!(!is_avoided(&text), "{text}");
            }
        }
        assert!(checked > 10, "{checked} third person forms");
    }

    #[test]
    fn the_second_stage_varies() {
        // `sleeps` in `dark`: the frames without room for a dark word still vary.
        let include = Include::new(&IncludedWord::parse("sleeps").unwrap(), lexicon());
        let rules = Rules {
            mood: Mood::Dark.tag(),
            carry: false,
        };
        let names: HashSet<String> = (0..10)
            .map(|seed| {
                let generated = stage(Some(&include), rules, lexicon(), &mut SplitMix64(seed));
                let text = generated.unwrap().text();
                assert!(!is_avoided(&text), "{text}");
                text
            })
            .collect();
        assert!(names.len() >= 2, "{names:?}");
        let dark: HashSet<String> = (0..10)
            .map(|seed| {
                let name = generate_with(&options(seed, Mood::Dark, Some("sleeps")));
                name.into_name().as_str().to_owned()
            })
            .collect();
        assert!(dark.len() >= 5, "{dark:?}");
    }

    #[test]
    fn no_word_is_contained_in_another() {
        let generated = Generated {
            pattern: 0,
            parts: vec![],
            custom: None,
            included: None,
        };
        assert!(!generated.has_contained_words(), "an empty name");
        let lexicon = lexicon();
        let noun = |word: &str| lexicon.nouns.iter().find(|n| n.singular == word).unwrap();
        let name = |parts: Vec<Part>| Generated {
            pattern: 0,
            parts,
            custom: Some("Starlit".into()),
            included: None,
        };
        let and_the = |first: &str, second: &str| {
            name(vec![
                Part::Noun(noun(first)),
                Part::Fixed("and"),
                Part::Fixed("the"),
                Part::Nouns(noun(second)),
            ])
        };
        assert!(and_the("star", "starling").has_contained_words());
        assert!(and_the("wolf", "werewolf").has_contained_words(), "wolves");
        assert!(!and_the("star", "wolf").has_contained_words());
        assert!(
            name(vec![Part::Custom, Part::Nouns(noun("star"))]).has_contained_words(),
            "Starlit Stars"
        );
        for word in [None, Some("wolf"), Some("star"), Some("Zephyrine")] {
            for seed in 0..10_000 {
                let generated = build(&options(seed, Mood::Any, word));
                assert!(!generated.has_contained_words(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn an_unknown_word_goes_as_written_in_front_of_a_noun() {
        for seed in 0..300 {
            let generated = build(&options(seed, Mood::Dark, Some("zephyrine")));
            let index = generated.included.unwrap();
            assert!(matches!(generated.parts[index], Part::Custom));
            assert_eq!(generated.part_text(&generated.parts[index]), "Zephyrine");
            assert!(
                matches!(
                    generated.parts.get(index + 1),
                    Some(Part::Noun(_) | Part::Nouns(_))
                ),
                "{}",
                generated.text()
            );
        }
    }

    #[test]
    fn words_are_listed_with_what_can_be_kept() {
        let mut fixed = 0;
        for seed in 0..1_000 {
            let generated = build(&options(seed, Mood::Any, None));
            let words = generated.words();
            let joined: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(joined.join(" "), generated.text());
            for (word, part) in words.iter().zip(&generated.parts) {
                let frame = matches!(part, Part::Fixed(_) | Part::Subject(_));
                assert_eq!(word.keepable, !frame, "{}: {}", generated.text(), word.text);
                if frame {
                    fixed += 1;
                    assert!(
                        [
                            "The", "of", "the", "and", "While", "We", "as", "Me", "As", "I", "Lay"
                        ]
                        .contains(&word.text.as_str())
                            || ["A", "An", "with", "to", "beyond", "across", "She", "He"]
                                .contains(&word.text.as_str())
                            || ["You", "They"].contains(&word.text.as_str()),
                        "{}",
                        word.text
                    );
                }
            }
        }
        assert!(fixed > 500, "{fixed} frame words seen");
    }

    #[test]
    fn options_are_deterministic() {
        for seed in 0..100 {
            for mood in Mood::ALL {
                for word in [None, Some("wolf"), Some("Zephyrine")] {
                    let a = generate_with(&options(seed, mood, word));
                    let b = generate_with(&options(seed, mood, word));
                    assert_eq!(a.name(), b.name());
                    assert_eq!(a.words(), b.words());
                }
            }
        }
        // A word in one form fits a few shapes, with one or two other words to draw, so there
        // are hundreds of names rather than thousands; a mood narrows them further.
        for (mood, least) in [(Mood::Any, 500), (Mood::Folk, 200)] {
            let names: HashSet<String> = (0..1_000)
                .map(|seed| {
                    let name = generate_with(&options(seed, mood, Some("wolf")));
                    name.into_name().as_str().to_owned()
                })
                .collect();
            assert!(names.len() >= least, "{} {mood} wolf names", names.len());
        }
    }

    #[test]
    fn an_unknown_word_keeps_its_letters() {
        assert_eq!(word_case("zephyrine"), "Zephyrine");
        assert_eq!(word_case("McKay"), "McKay", "as written");
        assert_eq!(word_case("zoë"), "Zoë");
        assert_eq!(word_case("ωμέγα"), "Ωμέγα");
        assert_eq!(word_case("µ"), "µ", "no Greek Mu for the micro sign");
    }

    #[test]
    fn the_fallback_always_fits() {
        let lexicon = lexicon();
        for mood in Mood::ALL {
            for word in [None, Some("wolf"), Some("Zephyrine")] {
                for seed in 0..200 {
                    let options = options(seed, mood, word);
                    let generated = fallback(&options, mood.tag(), lexicon, &mut SplitMix64(seed));
                    let text = generated.text();
                    assert!(BandName::parse(&text).is_ok(), "{text}");
                    assert_eq!(generated.pattern, FALLBACK_PATTERN);
                    let Part::Nouns(noun) = generated.parts[1] else {
                        panic!("{text}")
                    };
                    if let Some(tag) = mood.tag() {
                        assert!(noun.moods.contains(tag), "{text}");
                    }
                    if let Some(word) = word {
                        assert!(text.starts_with(&word_case(word)), "{text}");
                        assert_ne!(noun.singular, word, "{text}");
                    }
                }
            }
        }
        assert!(
            matches!(
                PATTERNS[FALLBACK_PATTERN].slots,
                [Adjective, Ns(kinds)] if *kinds == DESCRIBED
            ),
            "the fallback is <Adjective> <Nouns>"
        );
    }

    proptest! {
        #[test]
        fn any_options_give_a_valid_name_with_the_word(
            seed in any::<u64>(),
            mood in 0..Mood::ALL.len(),
            word in prop_oneof![
                Just(None),
                proptest::sample::select(&LISTED_WORDS[..]).prop_map(|w| Some(w.to_owned())),
                "\\p{L}{1,20}".prop_map(Some),
            ],
        ) {
            let word = word.and_then(|w| IncludedWord::parse(&w).ok());
            let options = GenerateOptions { seed, mood: Mood::ALL[mood], word: word.clone() };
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
}
