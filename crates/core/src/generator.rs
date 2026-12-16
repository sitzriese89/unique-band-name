//! Random band names from tagged word lists and patterns (SPEC §6.5, ADR-19, ADR-21).
//!
//! A name is a pure function of a seed: a small PRNG (SplitMix64) seeded with it picks a
//! pattern by weight, then a word for each of the pattern's slots. A slot can ask for nouns of
//! certain kinds (`<Nouns> of <material|abstract|time>`), so the words fit their place. The
//! caller (the server) draws the seed; nothing here touches the OS.
//!
//! Generation first builds a [`Generated`] (the pattern and the words chosen for it), then
//! writes it out as a [`BandName`]. Options steer it: a word to include takes a slot that fits
//! it, and a chosen pattern replaces the draw by weight ([`generate_with`], ADR-32). The
//! patterns are a data file, `patterns.txt` (ADR-36), parsed in `patterns.rs`.
//! The file also has a small grammar, expanded into shapes when it is parsed, and a level asks for
//! names of one word, two, a phrase or a sentence (ADR-44).

use std::sync::OnceLock;

use crate::name::BandName;

mod patterns;
mod score;
mod theme;
use patterns::{Shape, all, table};
use theme::{Preference, THEME_NAMES, Weights};

/// Adjectives, one per line: `word | classes | score`, then `| themes` if it has any.
const ADJECTIVES_TXT: &str = include_str!("../words/adjectives.txt");
/// Adverbs, one per line: `word`.
const ADVERBS_TXT: &str = include_str!("../words/adverbs.txt");
/// Nouns, one per line: `singular plural | kinds | score`, then `| themes` if it has any.
const NOUNS_TXT: &str = include_str!("../words/nouns.txt");
/// Verbs, one per line: `base third past ing | uses`.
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

    const fn and(self, other: Tags) -> Tags {
        Tags(self.0 & other.0)
    }

    fn intersects(self, other: Tags) -> bool {
        self.0 & other.0 != 0
    }

    #[cfg(test)]
    fn contains(self, other: Tags) -> bool {
        self.0 & other.0 == other.0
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

/// An adverb: one form.
#[derive(Debug)]
struct Word {
    word: &'static str,
    score: u8,
    /// Counted once when the list is parsed: the slot limits ask for it on every draw.
    syllables: u8,
}

/// An adjective: one form and what it describes.
#[derive(Debug)]
struct ListedAdjective {
    word: &'static str,
    classes: Tags,
    score: u8,
    syllables: u8,
    /// The themes it belongs to (ADR-41); none for most words.
    themes: Tags,
}

/// What an adjective describes (ADR-30). The list names one or more per adjective, and
/// [`fits_noun`] says which nouns it goes with.
const CLASS_NAMES: [&str; 9] = [
    "light",
    "temperature",
    "texture",
    "sound",
    "age",
    "size",
    "mood",
    "character",
    "sacred",
];
/// Colour and brightness: `pale`, `golden`, `dim`.
const LIGHT: Tags = Tags::bit(0);
/// `cold`, `frozen`.
const TEMPERATURE: Tags = Tags::bit(1);
/// Surface and substance: `rocky`, `foamy`, `brittle`.
const TEXTURE: Tags = Tags::bit(2);
/// `quiet`, `silent`.
const SOUND: Tags = Tags::bit(3);
/// Time and decay: `ancient`, `young`.
const AGE: Tags = Tags::bit(4);
/// Size and shape: `tiny`, `vast`, `crooked`.
const SIZE: Tags = Tags::bit(5);
/// Feeling and atmosphere: `lonely`, `mellow`, `restless`.
const MOOD: Tags = Tags::bit(6);
/// Temperament and conduct: `rebellious`, `nosy`, `graceless`.
const CHARACTER: Tags = Tags::bit(7);
/// Holy and profane: `hallowed`, `blasphemous`.
const SACRED: Tags = Tags::bit(8);
/// The classes of the senses, the only ones that follow "as": `Cold as Iron`.
const SENSORY: Tags = LIGHT.or(TEMPERATURE).or(TEXTURE).or(SOUND);

/// Every kind of noun, plain ones aside.
const EVERY_KIND: Tags = Tags(0xFF);

/// The kinds of noun each class goes with (ADR-30).
const CLASS_FITS: [(Tags, Tags); 9] = [
    (
        LIGHT,
        CREATURE
            .or(OBJECT)
            .or(PLACE)
            .or(NATURE)
            .or(MATERIAL)
            .or(TIME),
    ),
    (
        TEMPERATURE,
        CREATURE
            .or(OBJECT)
            .or(PLACE)
            .or(NATURE)
            .or(MATERIAL)
            .or(TIME),
    ),
    (TEXTURE, OBJECT.or(PLACE).or(NATURE).or(MATERIAL)),
    (
        SOUND,
        CREATURE.or(PERSON).or(OBJECT).or(PLACE).or(NATURE).or(TIME),
    ),
    (AGE, EVERY_KIND),
    (SIZE, CREATURE.or(OBJECT).or(PLACE).or(NATURE)),
    (
        MOOD,
        PERSON
            .or(CREATURE)
            .or(PLACE)
            .or(NATURE)
            .or(TIME)
            .or(ABSTRACT),
    ),
    (CHARACTER, PERSON.or(CREATURE)),
    (SACRED, PERSON.or(OBJECT).or(PLACE).or(ABSTRACT)),
];

/// Whether an adjective with `classes` goes with a noun with `kinds`: one of its classes allows
/// one of the noun's kinds. A plain noun counts by its kind (`Rusty Envelopes` is an object).
/// Adjectives are never drawn for a noun they do not fit, so "Runny Snipe" and "Gummy
/// Goldfishes" do not come out.
fn fits_noun(classes: Tags, kinds: Tags) -> bool {
    let kinds = kinds.and_not(PLAIN);
    CLASS_FITS
        .iter()
        .any(|(class, allowed)| classes.intersects(*class) && kinds.intersects(*allowed))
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
    score: u8,
    /// Of the plain form.
    syllables: u8,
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
    score: u8,
    /// Of the singular, and of the plural (0 for a noun with none).
    syllables: u8,
    plural_syllables: u8,
    /// The themes it belongs to (ADR-41); none for most words.
    themes: Tags,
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
    /// An adjective that goes with the noun it describes (`fits_noun`).
    Adjective,
    /// An adjective written with a comma after it: `Cold, Dark Wolves`. The next adjective
    /// has other classes.
    AdjectiveComma,
    /// An adjective of a sensory class only (`Cold as Iron`, not `Dramatic as Carbon`).
    Sensory,
    /// An adverb of manner: `Slowly Dying`.
    Adverb,
    /// A noun of one of these kinds, in the singular.
    Noun(Tags),
    /// A noun of one of these kinds that has no plural (`ash`, `midnight`, `sorrow`): the
    /// nouns that read well after "of".
    Mass(Tags),
    /// A noun of one of these kinds that has a plural, in the singular: something countable,
    /// for "the" or "a" (`A Season`, `the Harbor`).
    One(Tags),
    /// Like `One`, written with `'s` after it: `Wolf's Orchards`.
    Possessive(Tags),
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
    Adjective, AdjectiveComma, Adverb, Among, Article, Choice, Compound, Fixed, Mass, Noun as N,
    Nouns as Ns, One, Possessive, Sensory, Subject, Verb as V,
};

impl Slot {
    /// Whether `noun` may fill this slot; never for a slot that takes no single noun.
    fn takes(self, noun: &Noun) -> bool {
        match self {
            N(kinds) => fits(noun.kinds, kinds),
            Mass(kinds) => noun.plural.is_none() && fits(noun.kinds, kinds),
            One(kinds) | Possessive(kinds) => noun.plural.is_some() && fits(noun.kinds, kinds),
            Among(words) => words.contains(&noun.singular),
            Ns(kinds) => noun.plural.is_some() && fits(noun.kinds, kinds),
            Fixed(_) | Choice(_) | Adjective | AdjectiveComma | Sensory | Adverb | Compound
            | V(..) | Subject | Article => false,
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
    /// a past one). Never a slot that writes punctuation after its word (`Wolf's`, `Cold,`): the
    /// word to include is letters only, and so is every word the page offers to keep.
    fn accepts(self, part: &Part) -> bool {
        match (self, *part) {
            (Adjective, Part::Adjective(_)) | (Adverb, Part::Adverb(_)) => true,
            (Sensory, Part::Adjective(adjective)) => adjective.classes.intersects(SENSORY),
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

    /// Whether this slot takes a noun, in any form.
    fn is_noun(self) -> bool {
        matches!(
            self,
            N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) | Ns(_)
        )
    }

    /// Whether this slot draws a word that can have a theme (ADR-41): an adjective, a noun or a
    /// compound, not a verb or an adverb.
    fn takes_theme(self) -> bool {
        self.is_adjective() || self.is_noun() || matches!(self, Compound)
    }

    /// Whether this slot has a word of `theme` it could draw: a slot of creatures and people takes
    /// no lantern or gear, and "A Time to" takes only times (ADR-42). A theme that no
    /// slot of a pattern can hold is not drawn for it, rather than drawn and missed.
    fn can_hold(self, theme: Tags, lexicon: &Lexicon) -> bool {
        let on = |themes: Tags| themes.intersects(theme);
        match self {
            Adjective | AdjectiveComma => lexicon.adjectives.iter().any(|a| on(a.themes)),
            Sensory => lexicon
                .adjectives
                .iter()
                .any(|a| on(a.themes) && a.classes.intersects(SENSORY)),
            Compound => lexicon
                .nouns
                .iter()
                .any(|n| on(n.themes) && (compound_first(n) || compound_second(n))),
            N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) | Ns(_) => {
                lexicon.nouns.iter().any(|n| on(n.themes) && self.takes(n))
            }
            Fixed(_) | Choice(_) | Adverb | V(..) | Subject | Article => false,
        }
    }

    /// What is written right after the word of this slot, without a space: `'s`, `,`.
    fn suffix(self) -> &'static str {
        match self {
            Possessive(_) => "'s",
            AdjectiveComma => ",",
            _ => "",
        }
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

/// Well-known band names and titles a pattern could spell word for word: the sentence patterns, and
/// the idioms, ordinals, agents and "Year of the …" of M8.5 (ADR-43). A name that matches one
/// (ignoring case) is drawn again; the check would mark it red anyway.
const AVOIDED_NAMES: [&str; 23] = [
    "a day to remember",
    "a night to remember",
    "as i lay dying",
    "blood and soil",
    "bring me the horizon",
    "children of the corn",
    "dancing with wolves",
    "dark horse",
    "day of the jackal",
    "golden earring",
    "hour of the wolf",
    "night of the iguana",
    "sleeping with sirens",
    "the drifters",
    "the fallen angels",
    "the ninth gate",
    "the seekers",
    "the wild horses",
    "we came as romans",
    "while she sleeps",
    "year of the cat",
    "year of the dragon",
    "year of the locust",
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
    "ash", "ice", "mist", "ember", "fire", "frost", "gold", "iron", "moon", "sky", "rain", "rust",
    "salt", "sea", "smoke", "snow", "star", "steel", "stone", "storm", "sun", "thorn", "tide",
    "wind",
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

/// The form of a verb as written, in lower case.
fn verb_text(verb: &'static Verb, form: Written) -> &'static str {
    match form {
        Written::Base => verb.base,
        Written::Third => verb.third,
        Written::Past => verb.past,
        Written::Ing => verb.ing,
    }
}

/// A word chosen for a slot.
#[derive(Debug, Clone, Copy)]
enum Part {
    Fixed(&'static str),
    Adjective(&'static ListedAdjective),
    Adverb(&'static Word),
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
            Part::Adjective(adjective) => title_case(adjective.word),
            Part::Adverb(word) => title_case(word.word),
            Part::Noun(noun) => title_case(noun.singular),
            Part::Nouns(noun) => title_case(noun.plural.expect("a plural slot gets a plural")),
            Part::Compound(first, second) => title_case(first.singular) + second.singular,
            Part::Verb(verb, form) => title_case(verb_text(verb, form)),
            Part::Subject(pronoun) => pronoun.word.to_owned(),
            Part::Custom => String::new(),
        }
    }

    /// The listed words in this part, by their base form; none for a fixed word or pronoun.
    fn stems(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(adjective) => vec![adjective.word],
            Part::Adverb(word) => vec![word.word],
            Part::Verb(verb, _) => vec![verb.base],
            Part::Noun(noun) | Part::Nouns(noun) => vec![noun.singular],
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// Every form of the listed words in this part (`wolf`, `wolves`; the four forms of a
    /// verb); none for fixed words, pronouns and a custom word.
    fn forms(&self) -> Vec<&'static str> {
        match *self {
            Part::Fixed(_) | Part::Subject(_) | Part::Custom => vec![],
            Part::Adjective(adjective) => vec![adjective.word],
            Part::Adverb(word) => vec![word.word],
            Part::Verb(verb, _) => verb_forms(verb).iter().map(|(form, _)| *form).collect(),
            Part::Noun(noun) | Part::Nouns(noun) => {
                std::iter::once(noun.singular).chain(noun.plural).collect()
            }
            Part::Compound(first, second) => vec![first.singular, second.singular],
        }
    }

    /// The listed words in this part as [`Lemma`]s: their base forms and the lists they come
    /// from. A custom word is its own lemma, in no list. None for fixed words and pronouns.
    fn lemmas(&self, custom: Option<&str>) -> Vec<Lemma> {
        let lemma = |list, word: &str| Lemma {
            list: Some(list),
            word: word.to_owned(),
        };
        match *self {
            Part::Fixed(_) | Part::Subject(_) => vec![],
            Part::Custom => vec![Lemma {
                list: None,
                word: custom.unwrap_or_default().to_lowercase(),
            }],
            Part::Adjective(adjective) => vec![lemma(WordList::Adjectives, adjective.word)],
            Part::Adverb(word) => vec![lemma(WordList::Adverbs, word.word)],
            Part::Verb(verb, _) => vec![lemma(WordList::Verbs, verb.base)],
            Part::Noun(noun) | Part::Nouns(noun) => vec![lemma(WordList::Nouns, noun.singular)],
            Part::Compound(first, second) => vec![
                lemma(WordList::Nouns, first.singular),
                lemma(WordList::Nouns, second.singular),
            ],
        }
    }

    /// Whether the part is a word of the lists (or the custom word), which the page offers to
    /// keep; fixed words and pronouns ("The", "of", "While", "She") are not.
    fn keepable(&self) -> bool {
        !matches!(self, Part::Fixed(_) | Part::Subject(_))
    }
}

/// A generated name before it is written out: the pattern and the word for each slot.
#[derive(Debug, Clone)]
struct Generated {
    /// Index into the patterns (`all()`).
    pattern: usize,
    /// Which shape of the pattern the parts fill; 0 for a fixed pattern (ADR-44).
    variant: usize,
    parts: Vec<Part>,
    /// The text of the [`Part::Custom`] in `parts`, if any: an unknown word to include.
    custom: Option<String>,
    /// Which part is the word to include, if one was asked for.
    included: Option<usize>,
    /// The theme the name was drawn with (an index into [`THEME_NAMES`]), if any (ADR-41).
    theme: Option<usize>,
}

impl Generated {
    /// The slots the parts fill.
    fn slots(&self) -> &'static [Slot] {
        all()[self.pattern].shapes[self.variant].slots
    }

    /// The word of the part at `index`, without what its slot writes after it.
    fn word_text(&self, index: usize) -> String {
        match &self.parts[index] {
            Part::Custom => self.custom.clone().expect("a custom part has its text"),
            part => part.text(),
        }
    }

    /// The text of the part at `index` as written in the name, with what its slot writes after
    /// it (`Wolf's`, `Cold,`).
    fn part_text(&self, index: usize) -> String {
        self.word_text(index) + self.suffix(index)
    }

    /// What the slot of the part at `index` writes right after it.
    fn suffix(&self, index: usize) -> &'static str {
        self.slots().get(index).map_or("", |slot| slot.suffix())
    }

    fn text(&self) -> String {
        (0..self.parts.len())
            .map(|index| self.part_text(index))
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
            .enumerate()
            .filter(|(_, part)| part.keepable())
            .map(|(index, part)| {
                let text = self.part_text(index).to_lowercase();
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

    /// The words of the name as the score reads them (ADR-38): content words with the score
    /// of their list entry, frame words and the unlisted word to include without.
    fn units(&self) -> Vec<score::Unit<'_>> {
        let count = |text: &str| u8::try_from(syllables(text)).unwrap_or(u8::MAX);
        let unit = |text, syllables, content, score| score::Unit {
            text,
            syllables,
            content,
            score,
        };
        self.parts
            .iter()
            .map(|part| match *part {
                Part::Fixed(text) => unit(text, count(text), false, None),
                Part::Subject(pronoun) => unit(pronoun.word, count(pronoun.word), false, None),
                Part::Custom => {
                    let text = self.custom.as_deref().unwrap_or_default();
                    unit(text, count(text), true, None)
                }
                Part::Adjective(a) => unit(a.word, a.syllables, true, Some(a.score)),
                Part::Adverb(a) => unit(a.word, a.syllables, true, Some(a.score)),
                Part::Noun(n) => unit(n.singular, n.syllables, true, Some(n.score)),
                Part::Nouns(n) => {
                    let plural = n.plural.expect("a plural slot gets a plural");
                    unit(plural, n.plural_syllables, true, Some(n.score))
                }
                // One word: it reads as its first noun, and is as long and as good as both.
                Part::Compound(a, b) => unit(
                    a.singular,
                    a.syllables.saturating_add(b.syllables),
                    true,
                    Some(
                        u8::try_from((u16::from(a.score) + u16::from(b.score)) / 2)
                            .expect("a mean"),
                    ),
                ),
                Part::Verb(verb, written) => {
                    let text = verb_text(verb, written);
                    unit(text, count(text), true, Some(verb.score))
                }
            })
            .collect()
    }

    /// The score of the name (ADR-38), less [`score::theme_missed`] when it drew a theme and no
    /// word of its adjectives and nouns is of it (ADR-41).
    fn score(&self) -> u32 {
        let score = score::score(&self.units());
        if self.theme.is_some() && !self.parts.iter().any(|part| self.is_on_theme(part)) {
            score::theme_missed(score)
        } else {
            score
        }
    }

    fn to_name(&self) -> BandName {
        BandName::parse(&self.text()).expect("a name made from the word lists is valid")
    }

    /// The content words in order (see [`ContentWord`]).
    fn content_words(&self) -> Vec<ContentWord> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.keepable())
            .map(|(index, part)| ContentWord {
                text: self.word_text(index).to_lowercase(),
                lemmas: part.lemmas(self.custom.as_deref()),
                on_theme: self.is_on_theme(part),
            })
            .collect()
    }

    /// Whether a word of the name has the theme of the name (a compound: one of its nouns).
    fn is_on_theme(&self, part: &Part) -> bool {
        let Some(theme) = self.theme.map(Tags::bit) else {
            return false;
        };
        match *part {
            Part::Adjective(adjective) => adjective.themes.intersects(theme),
            Part::Noun(noun) | Part::Nouns(noun) => noun.themes.intersects(theme),
            Part::Compound(first, second) => {
                first.themes.intersects(theme) || second.themes.intersects(theme)
            }
            _ => false,
        }
    }

    fn words(&self) -> Vec<NameWord> {
        self.parts
            .iter()
            .enumerate()
            .map(|(index, part)| NameWord {
                text: self.part_text(index),
                // A word with punctuation (`Wolf's`, `Cold,`) is not one the page can send back
                // as a word to include: it is letters only (§6.5).
                keepable: part.keepable() && self.suffix(index).is_empty(),
                included: self.included == Some(index),
            })
            .collect()
    }
}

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

/// A pattern the visitor chose, by its id (SPEC §6.5, ADR-32). Parse it with
/// [`PatternId::parse`]; [`patterns`] lists them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternId(usize);

impl PatternId {
    /// The pattern with this id, after trimming; ids are lowercase and exact.
    pub fn parse(input: &str) -> Result<PatternId, PatternError> {
        let id = input.trim();
        if id.is_empty() {
            return Err(PatternError::Empty);
        }
        all()
            .iter()
            .position(|pattern| pattern.id == id)
            .map(PatternId)
            .ok_or(PatternError::Unknown)
    }

    /// The id, as the API and the page URL spell it.
    pub fn as_str(&self) -> &'static str {
        all()[self.0].id
    }

    /// The label for the page.
    pub fn label(&self) -> &'static str {
        all()[self.0].label
    }

    /// The weight of the pattern in `patterns.txt`, out of 100 over all patterns: the share it
    /// should have when the pattern is drawn rather than chosen. The share it has is lower for
    /// a small pool of names ([`PatternId::pool`], ADR-36).
    pub fn weight(&self) -> usize {
        all()[self.0].weight
    }

    /// An estimate of how many names the pattern can make: the product of the number of words
    /// each slot takes, ignoring the rules between slots. It sets the weight the pattern is
    /// drawn with (ADR-36).
    pub fn pool(&self) -> u64 {
        all()[self.0].pool as u64
    }
}

/// Why a pattern id is refused. The API answers both with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternError {
    /// Nothing left after trimming.
    Empty,
    /// Not the id of any pattern.
    Unknown,
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PatternError::Empty => "the pattern is empty",
            PatternError::Unknown => "there is no pattern with that id",
        })
    }
}

impl std::error::Error for PatternError {}

/// A pattern as the page lists it: the id (stable, kebab-case), a short label and a name of
/// that shape. The weight stays inside the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub example: &'static str,
}

/// Every pattern, in table order.
pub fn patterns() -> Vec<PatternInfo> {
    all()
        .iter()
        .map(|pattern| PatternInfo {
            id: pattern.id,
            label: pattern.label,
            example: pattern.example,
        })
        .collect()
}

/// How long a name is (SPEC §6.5, ADR-44). The level of a name is its word count: a word is a part
/// separated by spaces (a compound, `Wolf's` and `Cold,` are one each); 3 to 5 words of a phrase are
/// `Phrase`, 3 words or more of a clause are `Sentence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// One word: `Ember`, `Sunbear`.
    One,
    /// Two words: `Scarlet Town`.
    Short,
    /// A noun phrase or idiom of 3 to 5 words: `Wolves of the Moon`.
    Phrase,
    /// A clause of 3 words or more: `While They Melt`.
    Sentence,
}

impl Level {
    /// Every level, shortest first.
    pub const ALL: [Level; 4] = [Level::One, Level::Short, Level::Phrase, Level::Sentence];

    /// The level with this id, after trimming; ids are lowercase and exact.
    pub fn parse(input: &str) -> Result<Level, LevelError> {
        let id = input.trim();
        if id.is_empty() {
            return Err(LevelError::Empty);
        }
        Level::ALL
            .into_iter()
            .find(|level| level.as_str() == id)
            .ok_or(LevelError::Unknown)
    }

    /// The id, as the API spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::One => "one",
            Level::Short => "short",
            Level::Phrase => "phrase",
            Level::Sentence => "sentence",
        }
    }

    /// Short English UI text.
    pub fn label(self) -> &'static str {
        match self {
            Level::One => "One word",
            Level::Short => "Short",
            Level::Phrase => "Phrase",
            Level::Sentence => "Sentence",
        }
    }

    /// A name of this level.
    pub fn example(self) -> &'static str {
        match self {
            Level::One => "Sunbear",
            Level::Short => "Scarlet Town",
            Level::Phrase => "Wolves of the Moon",
            Level::Sentence => "While They Melt",
        }
    }

    /// The words of a name of this level, for the UI: `1`, `2`, `3 to 5`, `3 or more`.
    pub fn words(self) -> &'static str {
        match self {
            Level::One => "1",
            Level::Short => "2",
            Level::Phrase => "3 to 5",
            Level::Sentence => "3 or more",
        }
    }
}

/// Why a level id is refused. The API answers both with `400`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelError {
    /// Nothing left after trimming.
    Empty,
    /// Not the id of any level.
    Unknown,
}

impl std::fmt::Display for LevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LevelError::Empty => "the level is empty",
            LevelError::Unknown => "there is no level with that id (one, short, phrase, sentence)",
        })
    }
}

impl std::error::Error for LevelError {}

/// A level as the page lists it: the id, a label, a name of that level and its word count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub example: &'static str,
    pub words: &'static str,
}

/// Every level, shortest first.
pub fn levels() -> Vec<LevelInfo> {
    Level::ALL
        .into_iter()
        .map(|level| LevelInfo {
            id: level.as_str(),
            label: level.label(),
            example: level.example(),
            words: level.words(),
        })
        .collect()
}

/// What to generate: the seed, a word to include and a pattern to use.
#[derive(Debug, Clone, Default)]
pub struct GenerateOptions {
    pub seed: u64,
    pub word: Option<IncludedWord>,
    /// Without one, the pattern is drawn by weight. With one, the name always has that shape.
    pub pattern: Option<PatternId>,
    /// Patterns not to draw, when the pattern is drawn: the server passes the patterns of the
    /// earlier tries of a request, so the tries differ in shape. Ignored with a chosen
    /// pattern. When every pattern that can take the word is avoided, the avoiding is dropped.
    /// The fallback (`<Word> <Nouns>`, only when a word leaves too few choices) ignores it.
    pub avoid: Vec<PatternId>,
    /// How long the name is (ADR-44). Without one, the pattern is drawn as always and the name has
    /// the shape of a fixed pattern. With one, the name has that level, from the fixed patterns and
    /// the grammar ones by weight. With a chosen pattern, the pattern is used as always and the
    /// level must be one of its shapes: otherwise [`GenerateError::LevelDoesNotFit`].
    pub level: Option<Level>,
    /// How many candidate names are built for the seed before one is kept (ADR-38); without
    /// a value, [`CANDIDATES`](score::CANDIDATES). 1 keeps the first, as before best of N.
    /// For measuring the step: no caller of the API sets it. 0 counts as 1.
    pub candidates: Option<usize>,
}

impl GenerateOptions {
    /// Whether these options can give a name, whatever the seed: `Err` only for a chosen
    /// pattern that cannot hold the word, or a level that no name can have with the pattern or the
    /// word (see [`GenerateError`]). [`generate_with`] gives an
    /// error for exactly these options and for no others, so a caller can refuse a request
    /// before it starts.
    pub fn check(&self) -> Result<(), GenerateError> {
        let one = GenerateOptions {
            candidates: Some(1),
            ..self.clone()
        };
        try_build(&one).map(drop)
    }
}

/// Why a name cannot be made from the options (ADR-32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerateError {
    /// The chosen pattern has no slot the word can go into, or none where a name can be made
    /// with it. Never given without both a pattern and a word.
    WordDoesNotFit,
    /// The level asks for what the pattern cannot make (a chosen pattern with no shape of the
    /// level), or no name of the level can hold the word. Never given without a level.
    LevelDoesNotFit,
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GenerateError::WordDoesNotFit => "the word does not fit the pattern",
            GenerateError::LevelDoesNotFit => "no name of that level fits",
        })
    }
}

impl std::error::Error for GenerateError {}

/// A generated name and its words.
#[derive(Debug, Clone)]
pub struct GeneratedName {
    name: BandName,
    pattern: PatternId,
    words: Vec<NameWord>,
    content_words: Vec<ContentWord>,
    score: u32,
    theme: Option<Theme>,
}

impl GeneratedName {
    pub fn name(&self) -> &BandName {
        &self.name
    }

    /// The name's words in order; joined by spaces, they are the name.
    pub fn words(&self) -> &[NameWord] {
        &self.words
    }

    /// The pattern the name was made from, drawn or chosen.
    pub fn pattern(&self) -> PatternId {
        self.pattern
    }

    /// The content words in order, for measuring the generator (SPEC §6.5).
    pub fn content_words(&self) -> &[ContentWord] {
        &self.content_words
    }

    /// The score of the name (ADR-38), 1 or more: what the candidates of a seed were
    /// ranked by. For measuring the generator.
    pub fn score(&self) -> u32 {
        self.score
    }

    /// The theme the name was drawn with (ADR-41), if it has one: most of its words are of it,
    /// but not all (a word may be off the theme, and a slot may have no word of it). For
    /// measuring the generator; the API does not show it.
    pub fn theme(&self) -> Option<Theme> {
        self.theme
    }

    pub fn into_name(self) -> BandName {
        self.name
    }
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

/// A word of a generated name that is not a frame word: one drawn from the lists, or the
/// word to include when it is not in them. The fixed words of a pattern (`The`, `of`, `As`,
/// `Seven`, `A`), pronouns and numbers are not content words, and neither is the punctuation
/// a slot writes after a word (`'s`, `,`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentWord {
    /// The word as written in the name, in lowercase and without punctuation: `wolves`,
    /// `sunbear` (a compound is one word).
    pub text: String,
    /// The words of the lists it is made of, by base form: `wolf`; `sun` and `bear`. The
    /// included word, when it is not listed, is its own lemma.
    pub lemmas: Vec<Lemma>,
    /// Whether the word is of the theme of the name (ADR-41): one of its words, for a compound.
    /// Always false in a name without a theme, and for the word to include when it is not
    /// listed.
    pub on_theme: bool,
}

impl ContentWord {
    /// Whether the word is of a list whose words can have a theme: an adjective or a noun (a
    /// compound too). Verbs, adverbs and a word to include that is not listed cannot.
    pub fn can_have_theme(&self) -> bool {
        self.lemmas
            .iter()
            .any(|lemma| matches!(lemma.list, Some(WordList::Adjectives | WordList::Nouns)))
    }
}

/// A theme of the word lists (ADR-41): a world, such as the sea or the night, that a name draws
/// most of its words from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Theme(usize);

impl Theme {
    /// Every theme, in the order of the word lists.
    pub fn all() -> impl Iterator<Item = Theme> {
        (0..THEME_NAMES.len()).map(Theme)
    }

    /// The name as written in the lists: `sea`.
    pub fn as_str(&self) -> &'static str {
        THEME_NAMES[self.0]
    }
}

/// A word by its base form and the list it is from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lemma {
    /// `None` for a word to include that is not in the lists.
    pub list: Option<WordList>,
    /// The base form: the singular of a noun, the plain form of a verb.
    pub word: String,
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

/// Makes a random band name from `seed`, with no word to include: the same
/// seed always gives the same name. See [`generate_with`].
pub fn generate_name(seed: u64) -> BandName {
    let generated = build(&GenerateOptions {
        seed,
        ..GenerateOptions::default()
    });
    generated.to_name()
}

/// Makes a random band name from `options`: the same options always give the same name.
///
/// The name is valid per [`BandName::parse`] with a non-empty key, its words are in Title
/// case (`of`, `the`, `and`, `as`, `with`, `to`, `beyond` and `across` inside it stay
/// lowercase), and it never uses the same word twice (`Crystal Crystals`) or one word inside
/// another (`Wolf and the Werewolves`).
///
/// With a word, the name contains it: a listed word in any of its forms (the typed
/// one preferred) where the generator could have put it, an unknown one as written, in front of
/// a noun. Without a pattern, generation never fails: when a word leaves too few choices, it
/// falls back to `<Word> <Nouns>`. With a pattern, the name always has its shape and there is
/// no fallback: a word that fits no slot of it is [`GenerateError::WordDoesNotFit`], the same
/// for every seed (ADR-32).
pub fn generate_with(options: &GenerateOptions) -> Result<GeneratedName, GenerateError> {
    let generated = try_build(options)?;
    Ok(GeneratedName {
        name: generated.to_name(),
        pattern: PatternId(generated.pattern),
        words: generated.words(),
        content_words: generated.content_words(),
        score: generated.score(),
        theme: generated.theme.map(Theme),
    })
}

/// The name for `seed` with no word and one candidate: what most tests look at. They check the
/// rules of the draws (kinds, forms, agreement), which every candidate follows, over many seeds;
/// with the default six candidates each would cost six times as much. The tests of the
/// public path ([`generate_name`], [`generate_with`]) and of the selection use the default.
#[cfg(test)]
fn generate(seed: u64) -> Generated {
    build(&GenerateOptions {
        seed,
        candidates: Some(1),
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
        for adverb in &lexicon.adverbs {
            if adverb.word == lower {
                parts.push(Part::Adverb(adverb));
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

    /// Picks where the word goes in `slots`. The form typed gets half the draws when the
    /// slots have one for it; otherwise any form that fits.
    fn place(&self, slots: &[Slot], rng: &mut SplitMix64) -> (usize, Part) {
        let placements = self.placements_in(slots);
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

    /// Where the word can go in the first shape of `pattern` (tests).
    #[cfg(test)]
    fn placements(&self, pattern: usize) -> Vec<(usize, Part)> {
        self.placements_in(all()[pattern].slots)
    }

    /// Where the word can go in `slots`: a slot index and the part to put there.
    fn placements_in(&self, slots: &[Slot]) -> Vec<(usize, Part)> {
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
                // In front of a noun, not after "Is" or "as" ("The Harbor Is Zephyrine").
                .filter(|&(index, slot)| {
                    slot.is_modifier() && slots.get(index + 1).is_some_and(|next| next.is_noun())
                })
                .map(|(index, _)| (index, Part::Custom))
                .collect(),
        }
    }
}

/// How many patterns to try, and how many draws per pattern, before the fallback. Without a
/// word, the first draw almost always fits.
const PATTERN_TRIES: usize = 20;
const DRAWS_PER_PATTERN: usize = 10;

/// The pattern of the fallback: `<Adjective> <Nouns>`, with the word to include as the
/// modifier.
const FALLBACK_PATTERN: usize = 2;

/// Draws for a chosen pattern from the seed, before the witness takes over (see
/// [`witness`]).
const CHOSEN_DRAWS: usize = 100;

/// How many fixed seeds the search for a witness name tries. Each is one draw; nearly every
/// pattern and word succeeds with the first.
const WITNESS_SEEDS: u64 = 500;

/// The name for options without a pattern: never fails.
fn build(options: &GenerateOptions) -> Generated {
    try_build(&GenerateOptions {
        pattern: None,
        ..options.clone()
    })
    .expect("a name without a chosen pattern is always made")
}

/// How the word to include of `options` is placed: a listed word that fits no slot of any
/// fixed pattern in any form goes in as written, like an unknown word.
fn include_for(options: &GenerateOptions, lexicon: &'static Lexicon) -> Option<Include> {
    let include = options
        .word
        .as_ref()
        .map(|word| Include::new(word, lexicon));
    match include {
        Some(Include::Listed { .. })
            if (0..table().len()).all(|p| usable_shapes(p, None, include.as_ref()).is_empty()) =>
        {
            Some(Include::Unknown(word_case(
                options.word.as_ref().expect("a word").as_str(),
            )))
        }
        include => include,
    }
}

/// The shapes of `pattern` a name may have (ADR-44): those of `level` if one is asked for, all of
/// them otherwise, and with a word to include those with a slot for it. A fixed pattern has one
/// shape, so for it this is `[0]` or nothing.
fn usable_shapes(pattern: usize, level: Option<Level>, include: Option<&Include>) -> Vec<usize> {
    all()[pattern]
        .shapes
        .iter()
        .enumerate()
        .filter(|(_, shape)| level.is_none_or(|level| shape.level == level))
        .filter(|(_, shape)| include.is_none_or(|i| !i.placements_in(shape.slots).is_empty()))
        .map(|(index, _)| index)
        .collect()
}

/// Whether the draw by weight may pick `pattern`: without a level only the fixed patterns, as
/// before the grammar; with one, any pattern that has a shape of the level.
fn drawable(pattern: usize, level: Option<Level>) -> bool {
    match level {
        None => !all()[pattern].grammar,
        Some(level) => all()[pattern]
            .shapes
            .iter()
            .any(|shape| shape.level == level),
    }
}

/// The name for `options`: the best of several candidates (ADR-38), one kept by the weight of
/// its score. The pick and the candidates draw from the one random stream of the seed, so the
/// name is the same every time.
fn try_build(options: &GenerateOptions) -> Result<Generated, GenerateError> {
    let mut rng = SplitMix64(options.seed);
    let made = candidates(options, &mut rng)?;
    Ok(keep_one(made, &mut rng))
}

/// The candidates for `options`, at least one. Each is made the way a single name was before
/// best of N: a drawn pattern (not one of `avoid`) or the chosen pattern, the word to include in
/// it, and the fallback when a drawn pattern finds nothing, so every rule of the options holds
/// for every candidate. With a level, a name of the level is a witness when nothing is drawn.
fn candidates(
    options: &GenerateOptions,
    rng: &mut SplitMix64,
) -> Result<Vec<Generated>, GenerateError> {
    let lexicon = lexicon();
    let include = include_for(options, lexicon);
    let level = options.level;
    let count = options.candidates.unwrap_or(score::CANDIDATES).max(1);
    let mut made = Vec::with_capacity(count);
    if let Some(PatternId(pattern)) = options.pattern {
        // The witness is the same for every candidate, and it decides the error: find it once.
        let witness = witness(pattern, level, include.as_ref(), lexicon)?;
        let custom = custom_of(include.as_ref());
        for _ in 0..count {
            made.push(
                {
                    let theme = draw_theme(lexicon, rng);
                    draws(
                        pattern,
                        level,
                        include.as_ref(),
                        &custom,
                        lexicon,
                        rng,
                        CHOSEN_DRAWS,
                        theme,
                    )
                }
                .unwrap_or_else(|| witness.clone()),
            );
        }
    } else {
        // Like the chosen pattern's, it decides the error and does not depend on the seed.
        let level_witness = level
            .map(|level| level_witness(level, include.as_ref(), lexicon))
            .transpose()?;
        for _ in 0..count {
            made.push({
                let theme = draw_theme(lexicon, rng);
                stage(include.as_ref(), level, &options.avoid, lexicon, rng, theme).unwrap_or_else(
                    || match &level_witness {
                        Some(witness) => witness.clone(),
                        None => fallback(options, lexicon, rng),
                    },
                )
            });
        }
    }
    Ok(made)
}

/// The theme of one candidate (ADR-41): three draws from the random stream whether or not it has
/// one, so that what comes after does not depend on it. `None` when no word has a theme.
fn draw_theme(lexicon: &'static Lexicon, rng: &mut SplitMix64) -> Option<theme::Drawn> {
    let total: usize = lexicon.theme_sizes.iter().sum();
    let chance = rng.below(100);
    let off_chance = rng.below(100);
    if total == 0 {
        return None;
    }
    let pick = rng.below(total);
    theme::drawn(chance, pick, off_chance, &lexicon.theme_sizes)
}

/// One of `candidates`, kept by the weight of its score ([`score::selection_weight`]): not
/// always the best, so names do not converge. With one candidate nothing is drawn.
fn keep_one(mut candidates: Vec<Generated>, rng: &mut SplitMix64) -> Generated {
    if candidates.len() == 1 {
        return candidates.remove(0);
    }
    let weights: Vec<u64> = candidates
        .iter()
        .map(|candidate| score::selection_weight(candidate.score()))
        .collect();
    let total: u64 = weights.iter().sum();
    let mut pick = rng.next_u64() % total;
    let kept = weights
        .iter()
        .position(|&weight| {
            let hit = pick < weight;
            pick -= weight.min(pick);
            hit
        })
        .expect("the pick is below the total weight");
    candidates.swap_remove(kept)
}

/// The text of an unknown word to include, as written.
fn custom_of(include: Option<&Include>) -> Option<String> {
    match include {
        Some(Include::Unknown(text)) => Some(text.clone()),
        _ => None,
    }
}

/// One candidate in the chosen `pattern`, never in another (ADR-32): a bounded number of random
/// draws from the seed, and the [`witness`] when they all fail. What [`try_build`] does for each
/// candidate with a chosen pattern; the tests call it to count the draws.
#[cfg(test)]
fn in_pattern(
    pattern: usize,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    random_draws: usize,
) -> Result<Generated, GenerateError> {
    let witness = witness(pattern, None, include, lexicon)?;
    let custom = custom_of(include);
    Ok(draws(
        pattern,
        None,
        include,
        &custom,
        lexicon,
        rng,
        random_draws,
        None,
    )
    .unwrap_or(witness))
}

/// The first name over fixed seeds that has the chosen `pattern` (and a shape of `level`) and
/// holds the word to include: it does not depend on the seed of the request, so it exists for
/// every seed or for none. A level the pattern has no shape of is [`GenerateError::LevelDoesNotFit`],
/// checked first.
fn witness(
    pattern: usize,
    level: Option<Level>,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
) -> Result<Generated, GenerateError> {
    if usable_shapes(pattern, level, None).is_empty() {
        return Err(GenerateError::LevelDoesNotFit);
    }
    if include.is_some() && usable_shapes(pattern, level, include).is_empty() {
        return Err(GenerateError::WordDoesNotFit);
    }
    let custom = custom_of(include);
    (0..WITNESS_SEEDS)
        .find_map(|seed| {
            draws(
                pattern,
                level,
                include,
                &custom,
                lexicon,
                &mut SplitMix64(seed),
                1,
                None,
            )
        })
        .ok_or(GenerateError::WordDoesNotFit)
}

/// The first name of `level` over fixed seeds, from the first pattern that can make one with the
/// word to include; the answer when a drawn pattern finds nothing. `LevelDoesNotFit` when no pattern
/// of the level can hold the word.
fn level_witness(
    level: Level,
    include: Option<&Include>,
    lexicon: &'static Lexicon,
) -> Result<Generated, GenerateError> {
    (0..all().len())
        .filter(|&pattern| drawable(pattern, Some(level)))
        .find_map(|pattern| witness(pattern, Some(level), include, lexicon).ok())
        .ok_or(GenerateError::LevelDoesNotFit)
}

/// One stage of generation: a bounded number of patterns, none of `avoid` (unless that leaves
/// none), and draws for each.
fn stage(
    include: Option<&Include>,
    level: Option<Level>,
    avoid: &[PatternId],
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    let custom = custom_of(include);
    let fits = |p: usize| {
        drawable(p, level) && (include.is_none() || !usable_shapes(p, level, include).is_empty())
    };
    let avoided = |p: usize, avoid: &[PatternId]| avoid.iter().any(|a| a.0 == p);
    let avoid = if (0..all().len()).any(|p| fits(p) && !avoided(p, avoid)) {
        avoid
    } else {
        &[]
    };
    for _ in 0..PATTERN_TRIES {
        let pattern = pick_pattern(rng, |p| fits(p) && !avoided(p, avoid));
        if let Some(generated) = draws(
            pattern,
            level,
            include,
            &custom,
            lexicon,
            rng,
            DRAWS_PER_PATTERN,
            theme,
        ) {
            return Some(generated);
        }
    }
    None
}

/// Up to `count` draws of words for `pattern`, the word to include placed each time. A pattern of
/// several shapes (ADR-44) draws one by chance each time, among those of `level` that have a slot for
/// the word; a pattern of one shape draws nothing for it.
#[allow(clippy::too_many_arguments)]
fn draws(
    pattern: usize,
    level: Option<Level>,
    include: Option<&Include>,
    custom: &Option<String>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    count: usize,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    for _ in 0..count {
        let usable = usable_shapes(pattern, level, include);
        let shape = match usable.len() {
            0 => return None,
            1 => usable[0],
            n => usable[rng.below(n)],
        };
        let forced = include.map(|include| include.place(all()[pattern].shapes[shape].slots, rng));
        if let Some(generated) = attempt(pattern, shape, forced, custom, lexicon, rng, theme) {
            return Some(generated);
        }
    }
    None
}

/// One draw of words for `shape` of `pattern`, with `forced` put in its slot. `None` when the draw
/// doesn't fit: a word repeats or the name is a well-known one.
fn attempt(
    pattern: usize,
    shape: usize,
    forced: Option<(usize, Part)>,
    custom: &Option<String>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
    theme: Option<theme::Drawn>,
) -> Option<Generated> {
    let Shape { slots, limits, .. } = &all()[pattern].shapes[shape];
    // The words chosen so far, and the word to include from the start: an adjective is drawn
    // for the noun it describes, and a noun for the adjectives that describe it, whichever
    // of the two comes first.
    let mut known: Vec<Option<Part>> = vec![None; slots.len()];
    if let Some((at, part)) = forced {
        known[at] = Some(part);
    }
    // The slots a theme can fill: drawn, not the word to include, and with a word of the theme
    // that fits. A pattern with none has no theme (ADR-41, ADR-42): "Slowly Dying" cannot take
    // one, nor can "Nouns and the Nouns" take a machine, and the name is not scored as if it had
    // missed.
    let themable: Vec<usize> = (0..slots.len())
        .filter(|&index| {
            known[index].is_none()
                && theme.is_some_and(|drawn| slots[index].can_hold(drawn.tag(), lexicon))
        })
        .collect();
    let theme = theme.filter(|_| !themable.is_empty());
    // The one slot without the theme, when the name has two or more such slots.
    let off_slot = theme
        .filter(|drawn| drawn.off && themable.len() >= 2)
        .map(|_| themable[rng.below(themable.len())]);
    for index in 0..slots.len() {
        if known[index].is_some() {
            continue;
        }
        // A pronoun before an included present verb agrees with it ("She Sleeps").
        let third = match (forced, slots.get(index + 1)) {
            (Some((at, Part::Verb(_, written))), Some(V(Form::Present, _))) if at == index + 1 => {
                Some(written == Written::Third)
            }
            _ => None,
        };
        let preference = match theme {
            Some(drawn) if slots[index].takes_theme() && off_slot == Some(index) => {
                Preference::Avoid(drawn.tag())
            }
            Some(drawn) if slots[index].takes_theme() => Preference::Prefer(drawn.tag()),
            _ => Preference::Any,
        };
        let how = Drawing {
            limit: limits[index],
            preference,
        };
        known[index] = Some(draw(slots, index, how, &known, third, lexicon, rng)?);
    }
    let mut parts: Vec<Part> = known
        .into_iter()
        .map(|part| part.expect("every slot has a word"))
        .collect();
    if colour_before_person(&parts, custom.as_deref()) {
        return None;
    }
    resolve_articles(&mut parts);
    let mut stems: Vec<&str> = parts.iter().flat_map(Part::stems).collect();
    let count = stems.len();
    stems.sort_unstable();
    stems.dedup();
    if stems.len() != count {
        return None;
    }
    let generated = Generated {
        pattern,
        variant: shape,
        parts,
        custom: custom.clone(),
        included: forced.map(|(at, _)| at),
        theme: theme.map(|drawn| drawn.index),
    };
    (!is_avoided(&generated.text()) && !generated.has_contained_words()).then_some(generated)
}

/// The name when nothing else fits: `<Word> <Nouns>` with the word to include as written, or
/// `<Adjective> <Nouns>` without one. Two words are never a well-known sentence name.
fn fallback(
    options: &GenerateOptions,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Generated {
    let slot = table()[FALLBACK_PATTERN].slots[1];
    // The limits of the pattern hold for the words the fallback draws, not for the word to include.
    let limits = table()[FALLBACK_PATTERN].limits;
    // What the first word describes, when it is a listed adjective: the noun must fit it.
    let (first, custom, included, classes) = match &options.word {
        Some(word) => {
            let lower = word.as_str().to_lowercase();
            let classes = lexicon
                .adjectives
                .iter()
                .find(|a| a.word == lower)
                .map(|a| a.classes);
            (
                Part::Custom,
                Some(word_case(word.as_str())),
                Some(0),
                classes,
            )
        }
        None => {
            let adjective = pick_scored(
                rng,
                lexicon
                    .adjectives
                    .iter()
                    .filter(|a| within(a.syllables, limits[0])),
            );
            (
                Part::Adjective(adjective),
                None,
                None,
                Some(adjective.classes),
            )
        }
    };
    // A noun that the first word is not in, and that is not in the first word.
    let candidate = |noun: &'static Noun| Generated {
        variant: 0,
        pattern: FALLBACK_PATTERN,
        parts: vec![first, Part::Nouns(noun)],
        custom: custom.clone(),
        included,
        theme: None,
    };
    let nouns = lexicon.nouns.iter().filter(|n| {
        slot.takes(n)
            && n.plural.is_some()
            && within(n.plural_syllables, limits[1])
            && classes.is_none_or(|classes| fits_noun(classes, n.kinds))
            && !candidate(n).has_contained_words()
            && !colour_before_person(&candidate(n).parts, custom.as_deref())
            && !is_avoided(&candidate(n).text())
    });
    let noun = pick_scored(rng, nouns);
    candidate(noun)
}

/// Colour words that never stand directly before a person noun: `White Brothers` and `Yellow
/// Sons` read as something else (SPEC §6.5, ADR-28). `Black Cathedral` and `Red Ravens` are fine.
const SKIN_COLOURS: [&str; 7] = ["black", "white", "grey", "gray", "red", "yellow", "brown"];

/// Whether a colour adjective (or an included word that is one) is directly followed by a noun of kind person.
fn colour_before_person(parts: &[Part], custom: Option<&str>) -> bool {
    let is_colour = |word: &str| SKIN_COLOURS.contains(&word.to_ascii_lowercase().as_str());
    parts.windows(2).any(|pair| match pair {
        [
            Part::Adjective(adjective),
            Part::Noun(noun) | Part::Nouns(noun),
        ] => is_colour(adjective.word) && noun.kinds.intersects(PERSON),
        [Part::Custom, Part::Noun(noun) | Part::Nouns(noun)] => {
            custom.is_some_and(is_colour) && noun.kinds.intersects(PERSON)
        }
        _ => false,
    })
}

/// Whether `text` is one of [`AVOIDED_NAMES`], or has `blood` and `soil` anywhere in it (in any
/// order, as a word or a plural, with an included word too): "Blood and Soil" is a Nazi slogan,
/// so the two words never meet (SPEC §6.5, ADR-28).
fn is_avoided(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    AVOIDED_NAMES.contains(&lower.as_str()) || (lower.contains("blood") && lower.contains("soil"))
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

/// Picks a pattern among those `allowed`, by the weight it is drawn with: its weight in the file
/// scaled by the size of its pool (ADR-36). At least one pattern is allowed: every word to
/// include fits a modifier slot at least.
fn pick_pattern(rng: &mut SplitMix64, allowed: impl Fn(usize) -> bool) -> usize {
    let weight = |index: usize| {
        if allowed(index) {
            all()[index].drawn
        } else {
            0
        }
    };
    let total: usize = (0..all().len()).map(weight).sum();
    let mut pick = rng.below(total);
    for index in 0..all().len() {
        if pick < weight(index) {
            return index;
        }
        pick -= weight(index);
    }
    unreachable!("the pick is below the total weight")
}

impl Slot {
    /// Whether this slot takes an adjective that describes a noun.
    fn is_adjective(self) -> bool {
        matches!(self, Adjective | AdjectiveComma | Sensory)
    }

    /// The classes of `adjective` that count in this slot: all of them, but in front of "as"
    /// only the sensory ones (`Cold as Iron`, not `Dramatic as Carbon`).
    fn classes_of(self, adjective: &ListedAdjective) -> Tags {
        match self {
            Sensory => adjective.classes.and(SENSORY),
            _ => adjective.classes,
        }
    }
}

/// The noun slot the adjective slot at `index` describes: the next noun slot after it, past
/// fixed words and other adjectives (`Cold, Dark Wolves`, `Cold as Iron`); or, when nothing
/// follows, the one before it (`The Harbor Is Quiet`).
fn described_slot(slots: &[Slot], index: usize) -> Option<usize> {
    for (at, slot) in slots.iter().enumerate().skip(index + 1) {
        if slot.is_noun() {
            return Some(at);
        }
        if !slot.is_adjective() && !matches!(slot, Fixed(_)) {
            break;
        }
    }
    for (at, slot) in slots.iter().enumerate().take(index).rev() {
        if slot.is_noun() {
            return Some(at);
        }
        if !matches!(slot, Fixed(_)) {
            break;
        }
    }
    None
}

/// Whether `adjective` may fill the adjective slot at `index`, given the parts known so far: it
/// goes with the noun it describes if that is known, and shares no class with another
/// adjective of the same noun (`Cold, Dark Wolves`, not `Pale, Golden Wolves`).
fn adjective_fits(
    slots: &[Slot],
    index: usize,
    known: &[Option<Part>],
    adjective: &ListedAdjective,
) -> bool {
    let classes = slots[index].classes_of(adjective);
    if classes == Tags::default() {
        return false;
    }
    let Some(noun_at) = described_slot(slots, index) else {
        return true;
    };
    if let Some(Part::Noun(noun) | Part::Nouns(noun)) = known[noun_at]
        && !fits_noun(classes, noun.kinds)
    {
        return false;
    }
    slots.iter().enumerate().all(|(other, slot)| {
        other == index
            || !slot.is_adjective()
            || described_slot(slots, other) != Some(noun_at)
            || match known[other] {
                Some(Part::Adjective(sibling)) => !classes.intersects(slot.classes_of(sibling)),
                _ => true,
            }
    })
}

/// Whether `noun` may fill the noun slot at `index`: it goes with every adjective known so far
/// that describes it.
fn noun_fits(slots: &[Slot], index: usize, known: &[Option<Part>], noun: &Noun) -> bool {
    slots.iter().enumerate().all(|(at, slot)| {
        !slot.is_adjective()
            || described_slot(slots, at) != Some(index)
            || match known[at] {
                Some(Part::Adjective(adjective)) => {
                    fits_noun(slot.classes_of(adjective), noun.kinds)
                }
                _ => true,
            }
    })
}

/// What a slot asks of the words it draws, besides what it takes: at most so many syllables
/// (ADR-37) and a preference for the theme of the name (ADR-41).
#[derive(Debug, Clone, Copy)]
struct Drawing {
    limit: Option<usize>,
    preference: Preference,
}

/// Draws a part for the slot at `index` of `slots`. `known` holds the parts chosen so far
/// (and the word to include), the part before the slot among them, which a present-tense
/// verb agrees with; `third` asks a subject pronoun for the third person singular or not.
/// An adjective is drawn from those that fit the noun it describes if that is known, a noun
/// from those that fit its adjectives, so no draw is thrown away for a pair that does not
/// fit (ADR-30). `None` when no word fits.
fn draw(
    slots: &[Slot],
    index: usize,
    how: Drawing,
    known: &[Option<Part>],
    third: Option<bool>,
    lexicon: &'static Lexicon,
    rng: &mut SplitMix64,
) -> Option<Part> {
    let Drawing { limit, preference } = how;
    let slot = slots[index];
    let previous = index.checked_sub(1).and_then(|i| known[i].as_ref());
    let nouns = lexicon.nouns.iter();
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
        Adjective | AdjectiveComma | Sensory => Part::Adjective(try_pick_themed(
            rng,
            lexicon
                .adjectives
                .iter()
                .filter(|a| within(a.syllables, limit) && adjective_fits(slots, index, known, a)),
            preference,
        )?),
        Adverb => Part::Adverb(try_pick_scored(
            rng,
            lexicon
                .adverbs
                .iter()
                .filter(|a| within(a.syllables, limit)),
        )?),
        V(form, _) => {
            let verbs = lexicon.verbs.iter();
            let verb = try_pick_scored(
                rng,
                verbs.filter(|v| slot.takes_verb(v) && within(v.syllables, limit)),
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
        N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) => Part::Noun(try_pick_themed(
            rng,
            nouns.filter(|n| {
                within(n.syllables, limit) && slot.takes(n) && noun_fits(slots, index, known, n)
            }),
            preference,
        )?),
        Ns(_) => Part::Nouns(try_pick_themed(
            rng,
            nouns.filter(|n| {
                n.plural.is_some()
                    && within(n.plural_syllables, limit)
                    && slot.takes(n)
                    && noun_fits(slots, index, known, n)
            }),
            preference,
        )?),
        Compound => {
            let firsts = nouns.clone().filter(|n| compound_first(n));
            let seconds = nouns.filter(|n| compound_second(n));
            // Most pairs join well; a few tries find one, or the draw fails.
            let mut found = None;
            for _ in 0..COMPOUND_TRIES {
                let first = try_pick_themed(rng, firsts.clone(), preference)?;
                let second = try_pick_themed(rng, seconds.clone(), preference)?;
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

/// A listed word and its score (ADR-37).
trait Scored {
    fn score(&self) -> u8;

    /// The themes of the word (ADR-41); none for a word of a list without themes.
    fn themes(&self) -> Tags {
        Tags::default()
    }
}

macro_rules! scored {
    ($($word:ty $(=> $themes:ident)?),*) => {
        $(impl Scored for $word {
            fn score(&self) -> u8 {
                self.score
            }
            $(
                fn themes(&self) -> Tags {
                    self.$themes
                }
            )?
        })*
    };
}

scored!(ListedAdjective => themes, Word, Noun => themes, Verb);

/// The weight a word is drawn with, from its score (ADR-37): the square, so that a word of 100 is
/// drawn four times as often as one of 50 and a hundred times as often as one of 10, and a word
/// of 1 still has a weight of 1 and can come up.
fn draw_weight(score: u8) -> usize {
    usize::from(score).pow(2)
}

/// One of `items`, picked by the weight of its score; `None` if there are none.
fn try_pick_scored<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
) -> Option<&'a T> {
    try_pick_themed(rng, items, Preference::Any)
}

/// Like [`try_pick_scored`], with the weights changed by the theme of the name (ADR-41, ADR-42). A
/// slot that avoids the theme and has nothing but words of it picks among them as if it had no
/// preference: a theme is never a reason for a draw to fail.
fn try_pick_themed<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
    preference: Preference,
) -> Option<&'a T> {
    let weights = |preference| {
        Weights::new(
            items.clone().map(|item| (item.score(), item.themes())),
            preference,
        )
    };
    let total = |weights: Weights| -> usize {
        items
            .clone()
            .map(|item| weights.of(item.score(), item.themes()))
            .sum()
    };
    let (total, weights) = match total(weights(preference)) {
        0 => (total(Weights::ANY), Weights::ANY),
        total => (total, weights(preference)),
    };
    if total == 0 {
        return None;
    }
    Some(pick_at(items, rng.below(total), weights))
}

/// The item at position `pick` of the weights laid end to end: an item of weight `w` owns `w`
/// consecutive values of `pick`. `pick` is below the total weight.
fn pick_at<'a, T: Scored + 'a>(
    items: impl Iterator<Item = &'a T>,
    mut pick: usize,
    weights: Weights,
) -> &'a T {
    for item in items {
        let weight = weights.of(item.score(), item.themes());
        if pick < weight {
            return item;
        }
        pick -= weight;
    }
    unreachable!("the pick is below the total weight")
}

/// Like [`try_pick_scored`], for lists known not to be empty.
fn pick_scored<'a, T: Scored + 'a>(
    rng: &mut SplitMix64,
    items: impl Iterator<Item = &'a T> + Clone,
) -> &'a T {
    try_pick_scored(rng, items).expect("the list is not empty")
}

/// The syllables of a word of the lists, for the field each entry keeps.
fn count_syllables(word: &str) -> u8 {
    u8::try_from(syllables(word)).expect("a word of a list is short")
}

/// Whether a word of `count` syllables is within the difficulty limit of a slot (ADR-37).
fn within(count: u8, limit: Option<usize>) -> bool {
    limit.is_none_or(|most| usize::from(count) <= most)
}

/// One of `items`, picked evenly; `None` if there are none.
fn try_pick<T>(rng: &mut SplitMix64, items: impl Iterator<Item = T> + Clone) -> Option<T> {
    let count = items.clone().count();
    if count == 0 {
        return None;
    }
    items.into_iter().nth(rng.below(count))
}

/// One of `items`, picked evenly, for lists known not to be empty: fixed words, pronouns,
/// placements, and the fallback's words.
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
    adjectives: Vec<ListedAdjective>,
    adverbs: Vec<Word>,
    nouns: Vec<Noun>,
    verbs: Vec<Verb>,
    /// How many nouns and adjectives each theme has, in the order of [`THEME_NAMES`]: a theme is
    /// drawn by its size (ADR-41).
    theme_sizes: [usize; THEME_NAMES.len()],
}

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| {
        let adjectives = parse_all(ADJECTIVES_TXT, parse_adjective);
        let nouns = parse_all(NOUNS_TXT, parse_noun);
        let theme_sizes = std::array::from_fn(|index| {
            let has = |themes: Tags| themes.intersects(Tags::bit(index));
            adjectives.iter().filter(|a| has(a.themes)).count()
                + nouns.iter().filter(|n| has(n.themes)).count()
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

fn fields(line: &str) -> Vec<&str> {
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
fn parse_adjective(line: &'static str) -> Result<ListedAdjective, String> {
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
fn parse_word(line: &'static str) -> Result<Word, String> {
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

/// `singular [plural] | kinds | score [| themes]`.
fn parse_noun(line: &'static str) -> Result<Noun, String> {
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
        score,
        syllables: count_syllables(singular),
        plural_syllables: plural.map_or(0, count_syllables),
        themes,
    })
}

/// `base third past ing | uses | score`.
fn parse_verb(line: &'static str) -> Result<Verb, String> {
    let [forms, uses, score] = fields(line)[..] else {
        return Err("expected `forms | uses | score`".into());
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
    Ok(Verb {
        base,
        third,
        past,
        ing,
        uses,
        score,
        syllables: count_syllables(base),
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

    /// The fixed words of the first `{a/b}` slot of the pattern with this id.
    fn choice_of(id: &str) -> &'static [&'static str] {
        let pattern = table()
            .iter()
            .find(|p| p.id == id)
            .expect("a pattern with that id");
        pattern
            .slots
            .iter()
            .find_map(|slot| match slot {
                Choice(words) => Some(*words),
                _ => None,
            })
            .expect("a choice slot")
    }

    fn numbers() -> &'static [&'static str] {
        choice_of("number-nouns")
    }

    fn prepositions() -> &'static [&'static str] {
        choice_of("as-pronoun-verb-beyond-the-noun")
    }

    /// Options without a pattern never fail; the tests that choose one call `super::generate_with`.
    fn generate_with(options: &GenerateOptions) -> GeneratedName {
        super::generate_with(options).expect("options without a pattern always give a name")
    }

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
    const PINNED: [&str; 5] = [
        "The Glen Is Smoky",
        "Worm's Quagmires",
        "The Survivors",
        "Forges of Soot",
        "Iron as Crepe",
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
    fn patterns_are_picked_by_the_weights_they_are_drawn_with() {
        let seeds = 100_000;
        let mut counts = vec![0usize; table().len()];
        for seed in 0..seeds {
            counts[pick_pattern(&mut SplitMix64(seed), |p| drawable(p, None))] += 1;
        }
        let total: usize = table().iter().map(|p| p.drawn).sum();
        for (index, &count) in counts.iter().enumerate() {
            let expected = seeds as usize * table()[index].drawn / total;
            assert!(
                count.abs_diff(expected) < expected / 10 + 20,
                "pattern {index} picked {count} times, expected about {expected}"
            );
        }
    }

    #[test]
    fn a_small_pool_is_drawn_less_than_its_weight_says() {
        let total_drawn: usize = table().iter().map(|p| p.drawn).sum();
        let share = |p: &patterns::Pattern| p.drawn as f64 / total_drawn as f64;
        let by_id = |id: &str| table().iter().find(|p| p.id == id).expect(id);
        // A pattern of a large pool keeps its weight: its drawn weight is the weight in 1000ths.
        let large = by_id("adjective-noun");
        assert_eq!(large.drawn, large.weight * 1000);
        // "As I Lay …" and "Children of the …" can make under a thousand names.
        for id in ["as-i-lay-verbing", "children-of-the-noun", "no-nouns"] {
            let small = by_id(id);
            assert!(small.pool < 1_100.0, "{id}: pool {}", small.pool);
            assert!(
                small.drawn < small.weight * 1000 / 2,
                "{id}: drawn {}",
                small.drawn
            );
            assert!(share(small) < small.weight as f64 / 100.0 / 2.0, "{id}");
        }
        // A smaller pool is never drawn more than a bigger one of the same weight.
        for a in table() {
            for b in table() {
                if a.weight == b.weight && a.pool <= b.pool {
                    assert!(a.drawn <= b.drawn, "{} vs {}", a.id, b.id);
                }
            }
        }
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

    #[test]
    fn slots_get_words_of_their_kinds() {
        check_slots(generate, 0..10_000);
    }

    /// Every word of the names `make` gives for these seeds is of the kind and the form its slot
    /// asks for.
    fn check_slots(make: impl Fn(u64) -> Generated, seeds: std::ops::Range<u64>) {
        for seed in seeds {
            let generated = make(seed);
            let slots = table()[generated.pattern].slots;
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
                    (Adjective | AdjectiveComma, Part::Adjective(_))
                    | (Adverb, Part::Adverb(_))
                    | (Subject, Part::Subject(_)) => {}
                    (Sensory, Part::Adjective(adjective)) => {
                        assert!(adjective.classes.intersects(SENSORY), "{text:?}");
                    }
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
                    (One(kinds) | Possessive(kinds), Part::Noun(noun)) => {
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
            for index in heads(table()[generated.pattern].slots) {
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
            let transitive = table()[generated.pattern]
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
        assert!(checked > 800, "only {checked} objects checked");
    }

    // Sentences (M5.5).

    #[test]
    fn transitive_verbs_have_an_object_and_intransitive_ones_none() {
        // In every pattern, a transitive verb is followed by "the" or "Me the" and a noun,
        // and an intransitive verb ends the name or is followed by "as" or "with".
        let mut sentences = 0;
        for pattern in table() {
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
            let slots = table()[generated.pattern].slots;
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
                    let slot = table()[generated.pattern]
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

    /// The sentence patterns are the last ones in the table.
    const FIRST_SENTENCE: usize = 26;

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
        assert!(compound_first(&noun("moon moons | nature | 50")));
        assert!(
            !compound_first(&noun("jade | material | 50")),
            "not elemental"
        );
        assert!(
            !compound_first(&noun("wax | material | 50")),
            "not elemental"
        );
        assert!(compound_second(&noun("harbor harbors | place | 50")));
        assert!(compound_second(&noun("raven ravens | creature | 50")));
        assert!(
            !compound_second(&noun("beach beaches | place | 50")),
            "not a built place"
        );
        assert!(
            !compound_second(&noun("museum museums | place plain | 50")),
            "not a built place"
        );
        assert!(
            !compound_second(&noun("owl owls | creature | 50")),
            "starts with a vowel"
        );
        assert!(
            !compound_second(&noun("panther panthers | creature | 50")),
            "too long"
        );
        assert!(
            !compound_second(&noun("galaxy galaxies | nature place | 50")),
            "nature"
        );
        assert!(
            !compound_second(&noun("bell bells | object | 50")),
            "an object"
        );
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
    fn words_are_in_title_case_except_the_small_words() {
        for seed in 0..2_000 {
            let name = generate_name(seed);
            for (i, word) in name.as_str().split(' ').enumerate() {
                // A word may end in a comma or `'s` (`Cold,`, `Wolf's`).
                let word = word.trim_end_matches(',').trim_end_matches("'s");
                let small = ["of", "the", "and", "as", "in", "with", "to"].contains(&word)
                    || prepositions().contains(&word);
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

    // The patterns of M6.3 (ADR-29).

    /// The patterns M6.3 added, found by their shape.
    const AS_MASS: usize = 11;
    const NUMBER: usize = 12;
    const POSSESSIVE: usize = 13;
    const IN_MASS: usize = 14;
    const CHILDREN: usize = 15;
    const NO: usize = 16;
    const COMMA: usize = 17;
    const IS: usize = FIRST_SENTENCE + 8;
    const ADVERB: usize = FIRST_SENTENCE + 9;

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
    fn possessors_are_creatures_and_persons() {
        // ADR-31: "Widow's Orchards", "Wolf's Lanterns", never "Hillside's Oilfields" or
        // "Tributary's Giraffes". No nature noun stays: the plants and the weather that are not
        // places read as badly as a stump or a sliver ("Stump's Flashlights").
        assert!(
            matches!(table()[POSSESSIVE].slots[0], Possessive(kinds) if kinds == CREATURE.or(PERSON))
        );
        let mut seen = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            if generated.pattern != POSSESSIVE {
                continue;
            }
            let Part::Noun(owner) = generated.parts[0] else {
                panic!("{}", generated.text())
            };
            assert!(
                owner.kinds.intersects(CREATURE.or(PERSON)),
                "{}",
                generated.text()
            );
            assert!(
                !owner.kinds.intersects(PLACE.or(PLAIN)),
                "{}",
                generated.text()
            );
            seen += 1;
        }
        assert!(seen >= 100, "{seen} possessives");
    }

    /// The verbs that may have the giving use, the same list as `GIVING_VERBS` in
    /// `crates/wordlist/src/rules.rs` (ADR-31). The tool gives a verb outside it no `giving`.
    const GIVING_LIST: &[&str] = &[
        "bring", "give", "show", "send", "tell", "sing", "hand", "lend", "offer", "teach", "grant",
        "fetch", "read", "write",
    ];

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

    #[test]
    fn every_verb_in_a_giving_slot_is_on_the_list() {
        let mut seen = HashSet::new();
        for seed in 0..10_000 {
            let generated = generate(seed);
            let slots = table()[generated.pattern].slots;
            for (slot, part) in slots.iter().zip(&generated.parts) {
                if let (V(_, GIVING), Part::Verb(verb, _)) = (slot, part) {
                    assert!(
                        GIVING_LIST.contains(&verb.base),
                        "{} is no giving verb",
                        generated.text()
                    );
                    seen.insert(verb.base);
                }
            }
        }
        assert!(seen.len() >= 10, "giving slots drew only {seen:?}");
    }

    #[test]
    fn the_name_rules_accept_the_apostrophe_and_the_comma() {
        // `BandName::parse` drops punctuation, so `Wolf's Orchards` is `wolfs orchards` and
        // `Cold, Dark Wolves` is `cold dark wolves`: one key word per written word.
        for seed in 0..20_000 {
            let generated = generate(seed);
            if ![POSSESSIVE, COMMA].contains(&generated.pattern) {
                continue;
            }
            let name = generated.to_name();
            let written = name.as_str().split(' ').count();
            let key = name.normalized().key();
            assert_eq!(key.split(' ').count(), written, "{}", name.as_str());
            assert!(!key.contains(['\'', ',']), "{key}");
        }
        let name = BandName::parse("Saturn's Orchards").unwrap();
        assert_eq!(name.normalized().key(), "saturns orchards");
        let name = BandName::parse("Cold, Dark Wolves").unwrap();
        assert_eq!(name.normalized().key(), "cold dark wolves");
    }

    #[test]
    fn words_with_punctuation_are_never_the_included_word() {
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for seed in 0..500 {
                let generated = build(&options(seed, Some(word)));
                let index = generated.included.unwrap();
                assert!(generated.suffix(index).is_empty(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn an_included_adverb_goes_before_a_verb() {
        let mut placed = 0;
        for seed in 0..500 {
            let generated = build(&options(seed, Some("gently")));
            if generated.pattern == ADVERB {
                assert_eq!(generated.part_text(0), "Gently");
                assert_eq!(generated.included, Some(0));
                placed += 1;
            }
        }
        assert!(placed > 0, "gently never went before a verb");
    }

    #[test]
    fn colours_hold_in_every_pattern() {
        // `Red, Brown Sons` and `Seven Black Sons` are one rule: no colour directly before
        // a person, with and without an included colour, in every pattern (SPEC §6.5).
        for seed in 0..20_000 {
            let generated = generate(seed);
            assert!(
                !colour_before_person(&generated.parts, None),
                "{}",
                generated.text()
            );
        }
        // The colours are not in the adjective list, so one only comes as the word to include,
        // and it goes before a noun, in the slot after the comma too (`Hollow, White Bards`).
        let lexicon = lexicon();
        let other = lexicon
            .adjectives
            .iter()
            .find(|a| a.word == "hollow")
            .unwrap();
        let bard = lexicon.nouns.iter().find(|n| n.singular == "bard").unwrap();
        let comma = [Part::Adjective(other), Part::Custom, Part::Nouns(bard)];
        assert!(
            colour_before_person(&comma, Some("White")),
            "Hollow, White Bards"
        );
        for colour in ["white", "red", "brown"] {
            let mut commas = 0;
            let mut numbers = 0;
            for seed in 0..5_000 {
                let generated = build(&options(seed, Some(colour)));
                assert!(
                    !colour_before_person(&generated.parts, generated.custom.as_deref()),
                    "{}",
                    generated.text()
                );
                commas += usize::from(generated.pattern == COMMA);
                numbers += usize::from(generated.pattern == NUMBER);
            }
            assert!(
                commas > 0,
                "{colour} never went into `<Adjective>, <Adjective> <Nouns>`"
            );
            assert_eq!(numbers, 0, "{colour} has no slot in `<Number> <Nouns>`");
        }
        // Blood and soil, through the new shapes too.
        assert!(is_avoided("Blood in Soil") && is_avoided("Soil's Blood"));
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
    fn every_slot_has_words() {
        let lexicon = lexicon();
        for pattern in table() {
            for slot in pattern.slots {
                let count = match *slot {
                    Fixed(_) | Choice(_) | Subject | Article => continue,
                    Adjective | AdjectiveComma => lexicon.adjectives.len(),
                    Sensory => lexicon
                        .adjectives
                        .iter()
                        .filter(|a| a.classes.intersects(SENSORY))
                        .count(),
                    Adverb => lexicon.adverbs.len(),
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
                        assert!(words.len() >= 5, "{slot:?}");
                        continue;
                    }
                    N(_) | Mass(_) | One(_) | Possessive(_) | Ns(_) => {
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
        for line in include_str!("../../wordlist/blocklist.txt")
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

    // Options: a word to include (M5.2).

    /// Options for the rule tests, with one candidate: they check the rules of the draws over
    /// many seeds, which every candidate follows, and six candidates would cost six times as
    /// much (see [`generate`]). [`best_of`] has the default number.
    fn options(seed: u64, word: Option<&str>) -> GenerateOptions {
        GenerateOptions {
            seed,
            word: word.map(|w| IncludedWord::parse(w).unwrap()),
            pattern: None,
            avoid: vec![],
            candidates: Some(1),
            level: None,
        }
    }

    /// Options with the default number of candidates.
    fn best_of(seed: u64, word: Option<&str>) -> GenerateOptions {
        GenerateOptions {
            candidates: None,
            ..options(seed, word)
        }
    }

    /// Listed words in several forms and parts of speech (`sent` fits no slot as a past, but
    /// its plain form does: "Send Me the Mountain"), and unknown words.
    const LISTED_WORDS: [&str; 11] = [
        "wolf", "wolves", "slept", "sleeps", "hollow", "iron", "rust", "midnight", "foxes", "sent",
        "gently",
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
            let name = generate_with(&best_of(seed, None));
            assert_eq!(name.name(), &generate_name(seed));
            assert!(name.words().iter().all(|w| !w.included));
        }
    }

    #[test]
    fn an_included_word_is_always_in_the_name() {
        for word in LISTED_WORDS.iter().chain(&UNKNOWN_WORDS) {
            for seed in 0..200 {
                let name = generate_with(&options(seed, Some(word)));
                let included: Vec<&NameWord> = name.words().iter().filter(|w| w.included).collect();
                assert_eq!(included.len(), 1, "{word}: {:?}", name.name());
                // In one of its forms: "wolf" may come out as "Wolves".
                assert!(
                    forms_of(word).contains(&included[0].text.to_lowercase()),
                    "{word}: {:?}",
                    name.name()
                );
                assert!(included[0].keepable);
                let words: Vec<&str> = name.name().as_str().split(' ').collect();
                assert!(words.contains(&included[0].text.as_str()));
            }
        }
    }

    #[test]
    fn a_listed_word_goes_where_the_generator_could_put_it() {
        let mut placed = 0;
        for word in LISTED_WORDS {
            for seed in 0..300 {
                let generated = build(&options(seed, Some(word)));
                let index = generated.included.unwrap();
                let part = generated.parts[index];
                if generated.custom.is_none() {
                    let slot = table()[generated.pattern].slots[index];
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
            .map(|seed| build(&options(seed, Some("wolf"))))
            .collect();
        let patterns: HashSet<usize> = names.iter().map(|g| g.pattern).collect();
        assert!(patterns.len() >= 4, "{} patterns", patterns.len());
        let texts: Vec<String> = names
            .iter()
            .map(|g| g.word_text(g.included.unwrap()))
            .collect();
        let typed = texts.iter().filter(|t| *t == "Wolf").count();
        assert!(typed > 0 && typed < 50, "{typed} of 50 as typed");
        // The typed form is preferred: more than its plain share.
        let plural = (0..200)
            .filter(|seed| {
                let name = generate_with(&options(*seed, Some("wolves")));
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
                let text = generate_with(&options(seed, Some(word)))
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
    fn no_word_is_contained_in_another() {
        let generated = Generated {
            pattern: 0,
            variant: 0,
            parts: vec![],
            custom: None,
            included: None,
            theme: None,
        };
        assert!(!generated.has_contained_words(), "an empty name");
        let lexicon = lexicon();
        let noun = |word: &str| lexicon.nouns.iter().find(|n| n.singular == word).unwrap();
        let name = |parts: Vec<Part>| Generated {
            pattern: 0,
            variant: 0,
            parts,
            custom: Some("Starlit".into()),
            included: None,
            theme: None,
        };
        let and_the = |first: &str, second: &str| {
            name(vec![
                Part::Noun(noun(first)),
                Part::Fixed("and"),
                Part::Fixed("the"),
                Part::Nouns(noun(second)),
            ])
        };
        assert!(and_the("star", "starfish").has_contained_words());
        assert!(and_the("louse", "chalice").has_contained_words(), "lice");
        assert!(!and_the("star", "wolf").has_contained_words());
        assert!(
            name(vec![Part::Custom, Part::Nouns(noun("star"))]).has_contained_words(),
            "Starlit Stars"
        );
        for word in [None, Some("wolf"), Some("star"), Some("Zephyrine")] {
            for seed in 0..10_000 {
                let generated = build(&options(seed, word));
                assert!(!generated.has_contained_words(), "{}", generated.text());
            }
        }
    }

    /// A skin colour never comes directly before a person noun (`White Brothers`), while the same
    /// colour before a creature, an object or a place is fine (`Red Ravens`, `Black Cathedral`).
    #[test]
    fn a_colour_never_stands_before_a_person() {
        let lexicon = lexicon();
        let noun = |word: &str| lexicon.nouns.iter().find(|n| n.singular == word).unwrap();
        let (bard, raven) = (noun("bard"), noun("raven"));
        assert!(bard.kinds.intersects(PERSON) && !raven.kinds.intersects(PERSON));
        let colour =
            |word: &str, noun| colour_before_person(&[Part::Custom, Part::Nouns(noun)], Some(word));
        assert!(colour("White", bard));
        assert!(colour("yellow", bard));
        assert!(!colour("Red", raven));
        assert!(!colour("Scarlet", bard));
        for word in ["white", "black", "red", "grey", "yellow", "brown"] {
            for seed in 0..10_000 {
                let generated = build(&options(seed, Some(word)));
                let custom = generated.custom.clone();
                assert!(
                    !colour_before_person(&generated.parts, custom.as_deref()),
                    "{}",
                    generated.text()
                );
            }
        }
    }

    /// "Blood and Soil" is a Nazi slogan: `blood` and `soil` are never in the same name, also
    /// when one of them is the word to include (`?word=blood`).
    #[test]
    fn blood_and_soil_never_meet() {
        assert!(is_avoided("Blood and Soil"));
        assert!(is_avoided("Soils of the Bloods"));
        assert!(!is_avoided("Blood and Roses"));
        for word in [
            None,
            Some("blood"),
            Some("soil"),
            Some("Blood"),
            Some("soils"),
        ] {
            for seed in 0..10_000 {
                let text = build(&options(seed, word)).text().to_lowercase();
                assert!(!(text.contains("blood") && text.contains("soil")), "{text}");
            }
        }
    }

    #[test]
    fn an_unknown_word_goes_as_written_in_front_of_a_noun() {
        for seed in 0..300 {
            let generated = build(&options(seed, Some("zephyrine")));
            let index = generated.included.unwrap();
            assert!(matches!(generated.parts[index], Part::Custom));
            assert_eq!(generated.word_text(index), "Zephyrine");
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
            let generated = build(&options(seed, None));
            let words = generated.words();
            let joined: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(joined.join(" "), generated.text());
            for (word, part) in words.iter().zip(&generated.parts) {
                let frame = matches!(part, Part::Fixed(_) | Part::Subject(_));
                // A word with punctuation (`Wolf's`, `Cold,`) is not offered either.
                let punctuated = word.text.ends_with("'s") || word.text.ends_with(',');
                assert_eq!(
                    word.keepable,
                    !frame && !punctuated,
                    "{}: {}",
                    generated.text(),
                    word.text
                );
                if frame {
                    fixed += 1;
                    assert!(
                        [
                            "The", "of", "the", "and", "While", "We", "as", "Me", "As", "I", "Lay"
                        ]
                        .contains(&word.text.as_str())
                            || ["A", "An", "with", "to", "beyond", "across", "She", "He"]
                                .contains(&word.text.as_str())
                            || ["You", "They", "in", "Is", "No", "Children"]
                                .contains(&word.text.as_str())
                            || numbers().contains(&word.text.as_str())
                            // The idiom, ordinal and agent lists (M8.5).
                            || table().iter().flat_map(|p| p.slots).any(|slot| {
                                matches!(slot, Choice(words) if words.contains(&word.text.as_str()))
                            }),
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

    // Adjective classes and noun fit (M6.6, ADR-30).

    fn class_tags(names: &str) -> Tags {
        Tags::parse(names, &CLASS_NAMES).unwrap()
    }

    fn kind_tags(names: &str) -> Tags {
        Tags::parse(names, &KIND_NAMES).unwrap()
    }

    /// Each adjective of a name with the noun it describes: the next noun after it, or in a
    /// sentence ("The Harbor Is Quiet") the one before it.
    fn described(generated: &Generated) -> Vec<(&'static ListedAdjective, &'static Noun)> {
        let noun_of = |part: &Part| match *part {
            Part::Noun(noun) | Part::Nouns(noun) => Some(noun),
            _ => None,
        };
        let mut pairs = Vec::new();
        for (index, part) in generated.parts.iter().enumerate() {
            let Part::Adjective(adjective) = *part else {
                continue;
            };
            let noun = generated.parts[index + 1..]
                .iter()
                .find_map(noun_of)
                .or_else(|| generated.parts[..index].iter().rev().find_map(noun_of));
            if let Some(noun) = noun {
                pairs.push((adjective, noun));
            }
        }
        pairs
    }

    #[test]
    fn the_fit_table_says_which_nouns_a_class_goes_with() {
        // The table of ADR-30, row by row: (class, kinds it fits, kinds it does not).
        let table = [
            (
                "light",
                "creature object place nature material time",
                "person abstract",
            ),
            (
                "temperature",
                "creature object place nature material time",
                "person abstract",
            ),
            (
                "size",
                "creature object place nature",
                "person material abstract time",
            ),
            (
                "texture",
                "object place nature material",
                "creature person abstract time",
            ),
            (
                "sound",
                "creature person object place nature time",
                "material abstract",
            ),
            (
                "age",
                "creature person object place nature material abstract time",
                "",
            ),
            (
                "mood",
                "creature person place nature abstract time",
                "object material",
            ),
            (
                "character",
                "creature person",
                "object place nature material abstract time",
            ),
            (
                "sacred",
                "person object place abstract",
                "creature nature material time",
            ),
        ];
        for (class, fits_kinds, not_kinds) in table {
            for kind in fits_kinds.split_whitespace() {
                assert!(
                    fits_noun(class_tags(class), kind_tags(kind)),
                    "{class} should fit {kind}"
                );
            }
            for kind in not_kinds.split_whitespace() {
                assert!(
                    !fits_noun(class_tags(class), kind_tags(kind)),
                    "{class} should not fit {kind}"
                );
            }
        }
        // One class of several is enough; a noun with several kinds fits if one kind does.
        assert!(fits_noun(
            class_tags("character sound"),
            kind_tags("object")
        ));
        assert!(fits_noun(
            class_tags("character"),
            kind_tags("person place")
        ));
        // A plain noun counts by its kind.
        assert!(fits_noun(class_tags("texture"), kind_tags("object plain")));
        assert!(!fits_noun(
            class_tags("character"),
            kind_tags("object plain")
        ));
        // No class fits nothing.
        assert!(!fits_noun(Tags::default(), kind_tags("object")));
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
    fn every_adjective_noun_pair_fits() {
        let mut pairs = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            for (adjective, noun) in described(&generated) {
                pairs += 1;
                assert!(
                    fits_noun(adjective.classes, noun.kinds),
                    "{}: {} does not go with {}",
                    generated.text(),
                    adjective.word,
                    noun.singular
                );
            }
        }
        assert!(pairs > 2_500, "{pairs} pairs seen");
    }

    #[test]
    fn adjectives_after_as_are_sensory() {
        let mut seen = 0;
        for seed in 0..20_000 {
            let generated = generate(seed);
            if generated.pattern != AS_MASS {
                continue;
            }
            seen += 1;
            let (Part::Adjective(adjective), Part::Noun(noun)) =
                (generated.parts[0], generated.parts[2])
            else {
                panic!("{}", generated.text())
            };
            let sensory = adjective.classes.and(SENSORY);
            assert_ne!(sensory, Tags::default(), "{}", generated.text());
            // The class that makes it fit is a sensory one: "Dramatic as Carbon" is out.
            assert!(fits_noun(sensory, noun.kinds), "{}", generated.text());
        }
        assert!(seen > 100, "{seen} names of the shape");
    }

    #[test]
    fn the_two_comma_adjectives_differ_in_class() {
        let mut seen = 0;
        for seed in 0..30_000 {
            let generated = generate(seed);
            if generated.pattern != COMMA {
                continue;
            }
            seen += 1;
            let (Part::Adjective(first), Part::Adjective(second), Part::Nouns(noun)) =
                (generated.parts[0], generated.parts[1], generated.parts[2])
            else {
                panic!("{}", generated.text())
            };
            assert!(
                !first.classes.intersects(second.classes),
                "{}: {:?} and {:?}",
                generated.text(),
                first.classes,
                second.classes
            );
            assert!(fits_noun(first.classes, noun.kinds), "{}", generated.text());
            assert!(
                fits_noun(second.classes, noun.kinds),
                "{}",
                generated.text()
            );
        }
        assert!(seen > 100, "{seen} names of the shape");
    }

    #[test]
    fn a_sentence_adjective_fits_its_subject() {
        let mut seen = 0;
        for seed in 0..30_000 {
            let generated = generate(seed);
            if generated.pattern != IS {
                continue;
            }
            seen += 1;
            let (Part::Noun(subject), Part::Adjective(adjective)) =
                (generated.parts[1], generated.parts[3])
            else {
                panic!("{}", generated.text())
            };
            assert!(
                fits_noun(adjective.classes, subject.kinds),
                "{}",
                generated.text()
            );
        }
        assert!(seen > 100, "{seen} names of the shape");
    }

    #[test]
    fn a_listed_adjective_keeps_its_classes_and_the_other_words_fit_it() {
        let lexicon = lexicon();
        // `loud` is sound, `holy` sacred, `rocky` texture, `pale` light.
        for word in ["loud", "holy", "rocky", "pale", "lonely", "hollow"] {
            let adjective = lexicon
                .adjectives
                .iter()
                .find(|a| a.word == word)
                .unwrap_or_else(|| panic!("{word} is not in the list"));
            let mut as_adjective = 0;
            for seed in 0..400 {
                let generated = build(&options(seed, Some(word)));
                let index = generated.included.unwrap();
                if let Part::Adjective(included) = generated.parts[index] {
                    assert!(std::ptr::eq(included, adjective), "{}", generated.text());
                    as_adjective += 1;
                }
                for (a, noun) in described(&generated) {
                    assert!(
                        fits_noun(a.classes, noun.kinds),
                        "{word}: {} does not go with {}",
                        a.word,
                        noun.singular
                    );
                }
            }
            assert!(
                as_adjective > 50,
                "{word} was an adjective {as_adjective} times"
            );
        }
    }

    #[test]
    fn a_listed_noun_gets_adjectives_that_fit_it() {
        for word in ["wolf", "midnight", "harbor", "sorrow", "wizard", "iron"] {
            let mut pairs = 0;
            for seed in 0..400 {
                let generated = build(&options(seed, Some(word)));
                for (adjective, noun) in described(&generated) {
                    pairs += 1;
                    assert!(
                        fits_noun(adjective.classes, noun.kinds),
                        "{}: {} does not go with {}",
                        generated.text(),
                        adjective.word,
                        noun.singular
                    );
                }
            }
            assert!(pairs > 20, "{word} met {pairs} adjectives");
        }
    }

    #[test]
    fn an_unknown_word_fits_any_noun() {
        // An unknown word has no class, so any noun may follow it and the other adjective of a
        // comma pair is free.
        let mut kinds = Tags::default();
        let mut comma = 0;
        for seed in 0..3_000 {
            let generated = build(&options(seed, Some("zephyrine")));
            let index = generated.included.unwrap();
            assert!(matches!(generated.parts[index], Part::Custom));
            if let Some(Part::Noun(noun) | Part::Nouns(noun)) = generated.parts.get(index + 1) {
                kinds = kinds.or(noun.kinds.and_not(PLAIN));
            }
            comma += usize::from(generated.pattern == COMMA);
            for (adjective, noun) in described(&generated) {
                assert!(
                    fits_noun(adjective.classes, noun.kinds),
                    "{}",
                    generated.text()
                );
            }
        }
        // Creatures, persons, objects, places, nature, materials and times all came after it.
        assert!(kinds.contains(kind_tags("creature person object place nature time")));
        assert!(comma > 0, "an unknown word never went into the comma shape");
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
                let generated =
                    fallback(&options(seed, Some(word)), lexicon, &mut SplitMix64(seed));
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
        fn adjective_noun_pairs_fit_for_any_seed_and_word(
            seed in any::<u64>(),
            word in prop_oneof![
                Just(None),
                proptest::sample::select(&LISTED_WORDS[..]).prop_map(|w| Some(w.to_owned())),
                proptest::sample::select(&["loud", "holy", "rocky", "lonely"][..])
                    .prop_map(|w| Some(w.to_owned())),
                "\\p{L}{1,20}".prop_map(Some),
            ],
        ) {
            let word = word.and_then(|w| IncludedWord::parse(&w).ok());
            let generated = build(&GenerateOptions { seed, word, pattern: None, avoid: vec![], candidates: None, level: None });
            for (adjective, noun) in described(&generated) {
                prop_assert!(
                    fits_noun(adjective.classes, noun.kinds),
                    "{}: {} with {}",
                    generated.text(),
                    adjective.word,
                    noun.singular
                );
            }
        }

        #[test]
        fn a_class_that_goes_with_every_kind_fits_every_noun(
            kinds in 1u16..0x100,
            extra in 0u16..0x200,
        ) {
            // `age` goes with every kind, whatever else the adjective is.
            let classes = class_tags("age").or(Tags(extra).and(Tags(0x1FF)));
            prop_assert!(fits_noun(classes, Tags(kinds)));
        }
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

    // Pattern choice (M6.4, ADR-32).

    /// The id of every pattern, in table order. Ids are part of the API and of page URLs: a
    /// change here is a breaking change.
    const PATTERN_IDS: [&str; 36] = [
        "adjective-noun",
        "the-adjective-nouns",
        "adjective-nouns",
        "nouns-of-mass",
        "nouns-of-the-noun",
        "noun-nouns",
        "the-noun-nouns",
        "noun-and-the-nouns",
        "compound",
        "verb-the-noun",
        "verb-the-nouns",
        "adjective-as-mass",
        "number-nouns",
        "possessive-nouns",
        "nouns-in-mass",
        "children-of-the-noun",
        "no-nouns",
        "two-adjectives-nouns",
        "the-idiom-nouns",
        "idiom-noun",
        "the-ordinal-noun",
        "the-adjective-plural",
        "the-agents",
        "the-noun-agents",
        "year-of-the-creature",
        "single-noun",
        "while-pronoun-verb",
        "nouns-verb-the-noun",
        "we-verb-as-nouns",
        "verb-me-the-noun",
        "as-pronoun-verb-beyond-the-noun",
        "as-i-lay-verbing",
        "verbing-with-nouns",
        "a-time-to-verb",
        "the-noun-is-adjective",
        "adverb-verbing",
    ];

    fn chosen(seed: u64, word: Option<&str>, id: &str) -> GenerateOptions {
        GenerateOptions {
            pattern: Some(PatternId::parse(id).unwrap()),
            ..options(seed, word)
        }
    }

    #[test]
    fn pattern_ids_are_stable_unique_and_kebab_case() {
        let ids: Vec<&str> = patterns().iter().map(|p| p.id).collect();
        assert_eq!(ids[..PATTERN_IDS.len()], PATTERN_IDS);
        assert_eq!(
            ids[PATTERN_IDS.len()..],
            ["phrase-grammar", "sentence-grammar"]
        );
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        for id in ids {
            assert!(
                id.split('-')
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase())),
                "{id}"
            );
        }
    }

    #[test]
    fn every_pattern_has_a_label_and_an_example_of_its_shape() {
        for (pattern, info) in table().iter().zip(patterns()) {
            assert!(
                !info.label.is_empty() && info.label.len() <= 40,
                "{}",
                info.id
            );
            assert_eq!(info.label, pattern.label);
            // One written word per slot: the example has the shape of the pattern.
            assert_eq!(
                info.example.split(' ').count(),
                pattern.slots.len(),
                "{}: {}",
                info.id,
                info.example
            );
            assert!(BandName::parse(info.example).is_ok(), "{}", info.id);
        }
    }

    #[test]
    fn a_pattern_id_is_trimmed_and_exact() {
        for (index, id) in PATTERN_IDS.iter().enumerate() {
            let parsed = PatternId::parse(id).unwrap();
            assert_eq!(parsed, PatternId(index));
            assert_eq!(parsed.as_str(), *id);
            assert_eq!(parsed.label(), table()[index].label);
        }
        assert_eq!(PatternId::parse("  nouns-of-mass\n"), Ok(PatternId(3)));
        assert_eq!(PatternId::parse(""), Err(PatternError::Empty));
        assert_eq!(PatternId::parse("  "), Err(PatternError::Empty));
        for bad in [
            "nope",
            "Adjective-Noun",
            "adjective_noun",
            "adjective noun",
            "0",
        ] {
            assert_eq!(PatternId::parse(bad), Err(PatternError::Unknown), "{bad}");
        }
    }

    #[test]
    fn without_a_pattern_the_names_are_those_of_before() {
        // Pins the names without a pattern: a choice of pattern (M6.4) must not move any other name.
        // Repinned by M8.2, which draws words by their score, by M8.4 (themes, ADR-41), by M8.8
        // (ADR-42) and by M8.5 (ADR-43). With one candidate (`options`), as since M8.3 (best of N)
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
                "Briskly Floating",
                "Hug the Buds",
                "While We Freak",
                "Faint Quagmire",
                "Iron as Crepe",
                "The Droll Goldfishes",
            ]
        );
        assert_eq!(
            names(Some("wolf")),
            [
                "Floating with Wolves",
                "The Clay Wolves",
                "Glossy, Sage Wolves",
                "Dank Wolf",
                "Wolf and the Mariners",
                "Willful Wolf",
            ]
        );
        assert_eq!(
            names(Some("zephyrine")),
            [
                "Furry, Zephyrine Halls",
                "The Zephyrine Ridges",
                "Zephyrine Owls",
                "Zephyrine Quagmire",
                "The Zephyrine Rockets",
                "Zephyrine Grove",
            ]
        );
        assert_eq!(
            names(Some("slept")),
            [
                "Fiercely Sleeping",
                "As I Lay Sleeping",
                "A Midnight to Sleep",
                "While You Sleep",
                "Sleeping with Piglets",
                "While We Sleep",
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
            let a = super::generate_with(&chosen(7, Some("wolf"), id));
            let b = super::generate_with(&chosen(7, Some("wolf"), id));
            assert_eq!(a.map(|n| n.name().clone()), b.map(|n| n.name().clone()));
        }
    }

    #[test]
    fn a_word_goes_into_the_slot_of_the_chosen_pattern() {
        let name = |id: &str, word: &str| {
            generate_with(&chosen(3, Some(word), id))
                .name()
                .as_str()
                .to_owned()
        };
        assert_eq!(
            name("nouns-of-mass", "wolf").split(' ').next(),
            Some("Wolves")
        );
        assert_eq!(
            name("adjective-noun", "zephyrine").split(' ').next(),
            Some("Zephyrine")
        );
        assert!(name("two-adjectives-nouns", "cold").contains("Cold"));
        assert!(name("verb-me-the-noun", "sent").starts_with("Send Me the "));
        assert!(name("adverb-verbing", "gently").starts_with("Gently "));
    }

    fn fits(id: &str, word: &str) -> bool {
        chosen(0, Some(word), id).check().is_ok()
    }

    #[test]
    fn a_word_that_fits_no_slot_of_the_pattern_is_refused() {
        // A pattern with no noun slot, or no slot of the part of speech of the word.
        assert!(!fits("compound", "wolf"));
        assert!(!fits("compound", "zephyrine"));
        assert!(!fits("while-pronoun-verb", "wolf"));
        assert!(!fits("number-nouns", "hollow"));
        assert!(!fits("adverb-verbing", "wolf"));
        // A noun that is a mass noun fits no plural slot, a countable one no mass slot.
        assert!(!fits("nouns-in-mass", "midnight"));
        assert!(fits("nouns-of-mass", "midnight"));
        assert!(!fits("nouns-of-mass", "hollow"));
        // Never in a slot that writes punctuation (ADR-29).
        assert!(!fits("possessive-nouns", "zephyrine"));
        assert!(fits("possessive-nouns", "wolf"));
        assert!(fits("two-adjectives-nouns", "cold"));
        // The kinds of the slot: no person is the object of a verb.
        assert!(!fits("verb-the-noun", "widow"));
        assert!(fits("verb-the-noun", "wolf"));
    }

    #[test]
    fn an_unknown_word_fills_only_a_modifier_in_front_of_a_noun() {
        for (id, fit) in [
            ("adjective-noun", true),
            ("the-adjective-nouns", true),
            ("two-adjectives-nouns", true),
            ("noun-nouns", true),
            ("the-noun-nouns", true),
            ("the-noun-is-adjective", false),
            ("adjective-as-mass", false),
            ("no-nouns", false),
            ("nouns-of-mass", false),
            ("compound", false),
            ("while-pronoun-verb", false),
        ] {
            assert_eq!(fits(id, "Zephyrine"), fit, "{id}");
        }
    }

    #[test]
    fn an_adjective_fits_a_pattern_that_has_a_noun_it_suits() {
        // `rebellious` is a `character` adjective: it fits a person or a creature (ADR-30).
        assert!(fits("the-adjective-nouns", "rebellious"));
        let name = generate_with(&chosen(1, Some("rebellious"), "adjective-nouns"));
        assert!(name.name().as_str().contains("Rebellious"));
        // In `The <Noun> Is <Adjective>` the subject is never a person: a creature, an
        // object, a place or nature carries it.
        assert!(fits("the-noun-is-adjective", "rebellious"));
    }

    #[test]
    fn a_pattern_without_a_word_always_gives_a_name() {
        for id in PATTERN_IDS {
            assert!(chosen(0, None, id).check().is_ok(), "{id}");
        }
    }

    #[test]
    fn the_answer_does_not_depend_on_the_seed() {
        let words = [
            "wolf",
            "wolves",
            "slept",
            "hollow",
            "midnight",
            "gently",
            "zephyrine",
            "sent",
        ];
        for id in PATTERN_IDS {
            for word in words {
                let expected = fits(id, word);
                for seed in [1, 2, 3, 99, u64::MAX] {
                    let result = super::generate_with(&chosen(seed, Some(word), id));
                    assert_eq!(result.is_ok(), expected, "{id} {word} seed {seed}");
                    if let Err(error) = result {
                        assert_eq!(error, GenerateError::WordDoesNotFit);
                    }
                }
            }
        }
    }

    /// Every form of every word of the lists.
    fn every_listed_word() -> Vec<&'static str> {
        let lexicon = lexicon();
        let mut words: Vec<&str> = lexicon.adjectives.iter().map(|a| a.word).collect();
        words.extend(lexicon.adverbs.iter().map(|a| a.word));
        for noun in &lexicon.nouns {
            words.push(noun.singular);
            words.extend(noun.plural);
        }
        for verb in &lexicon.verbs {
            words.extend(verb_forms(verb).map(|(form, _)| form));
        }
        words
    }

    #[test]
    fn a_word_that_has_a_slot_always_gives_a_name_in_that_pattern() {
        // The core of ADR-32: for every word of the lists and every pattern, either no slot
        // takes the word, or a name is found, and it is found by the witness alone, so no seed
        // can leave the pattern without one.
        let lexicon = lexicon();
        let (mut fitting, mut refused) = (0, 0);
        for word in every_listed_word() {
            let options = options(0, Some(word));
            let include = include_for(&options, lexicon);
            let custom = custom_of(include.as_ref());
            for (index, pattern) in table().iter().enumerate() {
                if include.as_ref().unwrap().placements(index).is_empty() {
                    refused += 1;
                    continue;
                }
                fitting += 1;
                let generated = in_pattern(index, include.as_ref(), lexicon, &mut SplitMix64(0), 0)
                    .unwrap_or_else(|_| panic!("{word} in {}: no witness", pattern.id));
                assert_eq!(generated.pattern, index);
                assert!(custom.is_some() || generated.included.is_some());
            }
        }
        assert!(
            fitting > 10_000 && refused > 10_000,
            "{fitting} fit, {refused} do not"
        );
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
                let texts: Vec<String> =
                    candidates_for(&options).iter().map(|c| c.text()).collect();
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
    fn the_units_of_a_name_are_its_words() {
        // The syllables of the units add up to those of the words as written (compounds are
        // counted noun by noun, so they are left out).
        for seed in 0..400 {
            let generated = generate(seed);
            if table()[generated.pattern].id == "compound" {
                continue;
            }
            let units = generated.units();
            assert_eq!(units.len(), generated.parts.len());
            let written: usize = generated
                .text()
                .split_whitespace()
                .map(|word| {
                    syllables(
                        &word
                            .trim_end_matches([','])
                            .trim_end_matches("'s")
                            .to_lowercase(),
                    )
                })
                .sum();
            let counted: usize = units.iter().map(|u| usize::from(u.syllables)).sum();
            assert_eq!(counted, written, "{}", generated.text());
            for (unit, part) in units.iter().zip(&generated.parts) {
                assert_eq!(unit.content, part.keepable(), "{}", generated.text());
                assert_eq!(
                    unit.score.is_some(),
                    part.keepable() && !matches!(part, Part::Custom)
                );
            }
        }
    }

    #[test]
    fn the_score_of_a_name_is_what_the_score_function_gives_its_words() {
        // "The Hollow Wolves" built by hand: hollow (score 100 in the list), wolf (100), the
        // frame word "The". 1 + 2 + 1 = 4 syllables, no shared letter, and "o" as the first vowel of both: 100 and 5.
        let adjective = lexicon()
            .adjectives
            .iter()
            .find(|a| a.word == "hollow")
            .unwrap();
        let noun = lexicon()
            .nouns
            .iter()
            .find(|n| n.singular == "wolf")
            .unwrap();
        let name = Generated {
            pattern: 0,
            variant: 0,
            parts: vec![
                Part::Fixed("The"),
                Part::Adjective(adjective),
                Part::Nouns(noun),
            ],
            custom: None,
            included: None,
            theme: None,
        };
        assert_eq!(name.score(), 105);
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
            match (super::generate_with(&options), word) {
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

    // Word scores, weighted picks and slot limits (M8.2, ADR-37).

    /// A word that is only a score, to test the weighted pick on its own.
    #[derive(Debug)]
    struct Scoreful(u8);

    impl Scored for Scoreful {
        fn score(&self) -> u8 {
            self.0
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

    #[test]
    fn a_higher_score_has_a_higher_weight_and_none_has_none() {
        let weights: Vec<usize> = (1..=100).map(draw_weight).collect();
        assert!(weights.iter().all(|&w| w >= 1));
        assert!(weights.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn every_word_can_be_drawn() {
        // An item owns the values of `pick` from the weights before it up to its own: the first
        // of them picks it. So no word is out of reach, whatever its score.
        fn reachable<T: Scored>(items: &[T]) {
            let mut start = 0;
            for (index, item) in items.iter().enumerate() {
                let found = pick_at(items.iter(), start, Weights::ANY);
                assert!(std::ptr::eq(found, item), "item {index}");
                let found = pick_at(
                    items.iter(),
                    start + draw_weight(item.score()) - 1,
                    Weights::ANY,
                );
                assert!(std::ptr::eq(found, item), "item {index}, last value");
                start += draw_weight(item.score());
            }
        }
        let lexicon = lexicon();
        reachable(&lexicon.adjectives);
        reachable(&lexicon.adverbs);
        reachable(&lexicon.nouns);
        reachable(&lexicon.verbs);
        // And through the random pick: the lowest score is drawn too.
        let items = [Scoreful(1), Scoreful(100)];
        let mut rng = SplitMix64(7);
        let seen: HashSet<u8> = (0..400_000)
            .map(|_| pick_scored(&mut rng, items.iter()).0)
            .collect();
        assert_eq!(seen, HashSet::from([1, 100]));
    }

    #[test]
    fn picks_follow_the_weights() {
        // The weight is the square of the score: 100, 2,500 and 10,000 out of 12,600. A linear
        // weight would give 6%, 31% and 62%; an even pick a third each.
        let scores = [10, 50, 100];
        let expected = [100.0 / 12_600.0, 2_500.0 / 12_600.0, 10_000.0 / 12_600.0];
        let items = scores.map(Scoreful);
        let mut counts = [0usize; 3];
        let mut rng = SplitMix64(2024);
        let draws = 200_000;
        for _ in 0..draws {
            let picked = pick_scored(&mut rng, items.iter());
            counts[scores.iter().position(|&s| s == picked.0).unwrap()] += 1;
        }
        for (index, &score) in scores.iter().enumerate() {
            let seen = counts[index] as f64 / draws as f64;
            assert!(
                (seen - expected[index]).abs() < 0.005,
                "score {score}: {seen:.4} against {:.4}",
                expected[index]
            );
        }
        // Nothing to pick from.
        let none: [Scoreful; 0] = [];
        assert!(try_pick_scored(&mut rng, none.iter()).is_none());
    }

    #[test]
    fn names_are_made_of_words_of_a_higher_score_than_the_list() {
        // The drawn nouns of 2,000 names score higher on average than the nouns of the list:
        // good names are the common case. (The list average is about 55.)
        let lexicon = lexicon();
        let list_mean = lexicon
            .nouns
            .iter()
            .map(|n| usize::from(n.score))
            .sum::<usize>() as f64
            / lexicon.nouns.len() as f64;
        let (mut sum, mut count) = (0, 0);
        for seed in 0..2_000 {
            for part in &generate(seed).parts {
                if let Part::Noun(noun) | Part::Nouns(noun) = part {
                    sum += usize::from(noun.score);
                    count += 1;
                }
            }
        }
        let drawn_mean = sum as f64 / count as f64;
        assert!(
            drawn_mean > list_mean + 8.0,
            "{drawn_mean} against {list_mean}"
        );
    }

    proptest! {
        #[test]
        fn a_pick_lands_in_the_interval_of_its_item(
            scores in proptest::collection::vec(1u8..=100, 1..40),
            at in 0.0f64..1.0,
        ) {
            let items: Vec<Scoreful> = scores.iter().copied().map(Scoreful).collect();
            let total: usize = scores.iter().map(|&s| draw_weight(s)).sum();
            let pick = ((at * total as f64) as usize).min(total - 1);
            let found = pick_at(items.iter(), pick, Weights::ANY);
            let index = items.iter().position(|i| std::ptr::eq(i, found)).unwrap();
            let before: usize = scores[..index].iter().map(|&s| draw_weight(s)).sum();
            prop_assert!(before <= pick && pick < before + draw_weight(scores[index]));
        }
    }

    /// The word of a part as a slot limit counts it: the form written for nouns and the
    /// dictionary form of a verb. `None` for a part with no limit to hold (fixed words,
    /// pronouns, compounds).
    fn counted(part: &Part) -> Option<&'static str> {
        match *part {
            Part::Adjective(adjective) => Some(adjective.word),
            Part::Adverb(adverb) => Some(adverb.word),
            Part::Noun(noun) => Some(noun.singular),
            Part::Nouns(noun) => noun.plural,
            Part::Verb(verb, _) => Some(verb.base),
            _ => None,
        }
    }

    #[test]
    fn slot_limits_hold_in_ten_thousand_seeds() {
        let mut limited = 0;
        for seed in 0..10_000 {
            let generated = generate(seed);
            let pattern = &table()[generated.pattern];
            for ((part, limit), slot) in generated
                .parts
                .iter()
                .zip(pattern.limits)
                .zip(pattern.slots)
            {
                let Some(limit) = limit else { continue };
                let word = counted(part).unwrap_or_else(|| panic!("{slot:?} has a limit"));
                assert!(
                    syllables(word) <= *limit,
                    "seed {seed}: {word:?} in {} has {} syllables, over {limit}",
                    pattern.id,
                    syllables(word)
                );
                limited += 1;
            }
        }
        assert!(
            limited > 10_000,
            "{limited} limited words: the limits are in use"
        );
    }

    #[test]
    fn the_limits_of_the_file_are_where_the_samples_wanted_them() {
        let limits_of = |id: &str| {
            table()
                .iter()
                .find(|p| p.id == id)
                .map(|p| (p.slots, p.limits))
                .expect("a pattern")
        };
        // An adjective in front of a noun has at most three syllables, and so has the noun.
        let (slots, limits) = limits_of("adjective-noun");
        assert!(matches!(slots, [Adjective, N(_)]));
        assert_eq!(limits, [Some(3), Some(3)]);
        // Long abstract nouns stay possible after "of": the mass noun there has no limit.
        let (slots, limits) = limits_of("nouns-of-mass");
        assert!(matches!(slots, [Ns(_), Fixed("of"), Mass(_)]));
        assert_eq!(limits, [Some(3), None, None]);
        assert!(
            lexicon().nouns.iter().any(|n| n.plural.is_none()
                && n.kinds.intersects(ABSTRACT)
                && syllables(n.singular) > 3),
            "there are such nouns"
        );
        // A compound and fixed words have none.
        assert_eq!(limits_of("compound").1, [None]);
        // Each pattern has as many limits as slots.
        for pattern in table() {
            assert_eq!(pattern.limits.len(), pattern.slots.len(), "{}", pattern.id);
        }
    }

    #[test]
    fn a_word_to_include_ignores_the_limits() {
        // "Inveterate" has four syllables, over the limit of an adjective slot, and goes in.
        let name = super::generate_with(&GenerateOptions {
            seed: 3,
            word: Some(IncludedWord::parse("inveterate").unwrap()),
            pattern: Some(PatternId::parse("adjective-noun").unwrap()),
            ..GenerateOptions::default()
        })
        .unwrap();
        assert!(
            name.name().as_str().contains("Inveterate"),
            "{}",
            name.name().as_str()
        );
    }

    // The idioms and new shapes of M8.5 (ADR-43).

    /// `count` names of the pattern, from one candidate each.
    fn names_of(id: &str, count: u64) -> Vec<Generated> {
        (0..count)
            .map(|seed| {
                try_build(&chosen(seed, None, id)).expect("a pattern with no word gives a name")
            })
            .collect()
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
            assert!(super::fits(noun.kinds, SEEN), "{}", generated.text());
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
                super::fits(noun.kinds, SEEN) && noun.plural.is_some(),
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
            let [Part::Fixed("The"), Part::Fixed(word), Part::Noun(noun)] = generated.parts[..]
            else {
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
            let [Part::Fixed("The"), Part::Noun(noun), Part::Fixed(agent)] = generated.parts[..]
            else {
                panic!("{}", generated.text());
            };
            assert!(agents.contains(&agent), "{}", generated.text());
            assert!(
                super::fits(noun.kinds, MODIFIER.and_not(PLAIN)),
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
    fn famous_names_the_new_shapes_could_spell_are_avoided() {
        for name in [
            "Year of the Cat",
            "Day of the Jackal",
            "The Drifters",
            "The Seekers",
            "Golden Earring",
            "Dark Horse",
            "The Ninth Gate",
        ] {
            assert!(is_avoided(name), "{name}");
        }
        // They stay out of the lists the shapes draw from, so none is ever drawn.
        for (id, name) in [
            ("the-agents", "The Drifters"),
            ("the-agents", "The Seekers"),
            ("year-of-the-creature", "Year of the Cat"),
            ("year-of-the-creature", "Day of the Jackal"),
            ("year-of-the-creature", "Year of the Dragon"),
        ] {
            let drawn: HashSet<String> = names_of(id, 5_000).iter().map(Generated::text).collect();
            assert!(!drawn.contains(name), "{name}");
            assert!(
                drawn.len() > 10,
                "{id} drew {} different names",
                drawn.len()
            );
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
                let name = super::generate_with(&GenerateOptions {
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
                let name = super::generate_with(&GenerateOptions {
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
}

/// The levels and the grammar (SPEC §6.5, ADR-44).
#[cfg(test)]
mod level_tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::HashSet;

    /// One candidate, as most tests look at: the rules of the draws, not the pick of the best.
    fn at(level: Level, seed: u64) -> GenerateOptions {
        GenerateOptions {
            seed,
            level: Some(level),
            candidates: Some(1),
            ..GenerateOptions::default()
        }
    }

    fn words(name: &str) -> usize {
        name.split_whitespace().count()
    }

    /// The words a level allows in a name: the most is the limit of the file.
    fn range(level: Level) -> std::ops::RangeInclusive<usize> {
        match level {
            Level::One => 1..=1,
            Level::Short => 2..=2,
            Level::Phrase => 3..=5,
            Level::Sentence => 3..=8,
        }
    }

    #[test]
    fn a_level_has_an_id_a_label_an_example_and_a_word_count() {
        let ids: Vec<&str> = levels().iter().map(|level| level.id).collect();
        assert_eq!(ids, ["one", "short", "phrase", "sentence"]);
        for level in Level::ALL {
            assert_eq!(Level::parse(level.as_str()), Ok(level));
            assert_eq!(Level::parse(&format!(" {} ", level.as_str())), Ok(level));
            assert!(!level.label().is_empty() && !level.words().is_empty());
            // The example is a name of the level, by the rule that counts the words.
            assert!(range(level).contains(&words(level.example())), "{level:?}");
        }
        assert_eq!(Level::parse(""), Err(LevelError::Empty));
        assert_eq!(Level::parse("  "), Err(LevelError::Empty));
        for bad in ["Short", "words", "two", "1", "phrase,sentence"] {
            assert_eq!(Level::parse(bad), Err(LevelError::Unknown), "{bad}");
        }
    }

    #[test]
    fn every_level_gives_names_in_its_word_range() {
        for level in Level::ALL {
            for seed in 0..400 {
                let generated = try_build(&at(level, seed)).unwrap();
                let text = generated.text();
                assert!(range(level).contains(&words(&text)), "{level:?}: {text}");
                // A slot is one word: the name has as many words as the shape has slots.
                assert_eq!(words(&text), generated.slots().len(), "{text}");
                assert_eq!(
                    patterns::level_of(all()[generated.pattern].group, generated.slots().len()),
                    Some(level),
                    "{text}"
                );
                assert!(BandName::parse(&text).is_ok(), "{text}");
                assert!(!is_avoided(&text), "{text}");
            }
        }
    }

    #[test]
    fn a_level_with_the_default_candidates_still_has_its_word_range() {
        for level in Level::ALL {
            for seed in 0..60 {
                let name = generate_with(&GenerateOptions {
                    seed,
                    level: Some(level),
                    ..GenerateOptions::default()
                })
                .unwrap();
                let count = words(name.name().as_str());
                assert!(
                    range(level).contains(&count),
                    "{level:?}: {}",
                    name.name().as_str()
                );
                assert_eq!(name.words().len(), count);
            }
        }
    }

    #[test]
    fn the_same_level_and_seed_give_the_same_name() {
        for level in Level::ALL {
            let options = GenerateOptions {
                seed: 7,
                level: Some(level),
                ..GenerateOptions::default()
            };
            let a = generate_with(&options).unwrap();
            let b = generate_with(&options).unwrap();
            assert_eq!(a.name().as_str(), b.name().as_str());
            assert_eq!(a.pattern(), b.pattern());
        }
    }

    #[test]
    fn without_a_level_no_grammar_pattern_is_drawn_and_a_level_of_none_changes_nothing() {
        for seed in 0..400 {
            let generated = build(&GenerateOptions {
                seed,
                ..GenerateOptions::default()
            });
            assert!(!all()[generated.pattern].grammar, "seed {seed}");
        }
        // The draw for the same seed is the one of before the grammar, whatever the level of the
        // options is, once it is `None`: the pinned names of `known_seeds_give_pinned_names`.
        assert_eq!(table().len(), 36);
    }

    #[test]
    fn a_level_draws_fixed_and_grammar_patterns_alike() {
        for level in [Level::Short, Level::Phrase, Level::Sentence] {
            let used: HashSet<&str> = (0..600)
                .map(|seed| {
                    let generated = try_build(&at(level, seed)).unwrap();
                    all()[generated.pattern].id
                })
                .collect();
            assert!(used.len() > 5, "{level:?}: {used:?}");
            assert!(
                used.iter().any(|id| id.ends_with("-grammar")),
                "{level:?}: {used:?}"
            );
            assert!(
                used.iter().any(|id| !id.ends_with("-grammar")),
                "{level:?}: {used:?}"
            );
        }
    }

    #[test]
    fn every_pattern_belongs_to_a_level_and_every_level_has_patterns() {
        for pattern in all() {
            for shape in pattern.shapes {
                assert_eq!(
                    patterns::level_of(pattern.group, shape.slots.len()),
                    Some(shape.level),
                    "{}",
                    pattern.id
                );
            }
        }
        for level in Level::ALL {
            let count = (0..all().len())
                .filter(|&p| drawable(p, Some(level)))
                .count();
            assert!(count >= 2, "{level:?} has {count} patterns");
        }
        // A fixed pattern has one level, so a level is a set of fixed patterns and shapes.
        assert!(table().iter().all(|pattern| pattern.shapes.len() == 1));
    }

    #[test]
    fn the_names_of_a_level_are_distinct_enough() {
        // 2,000 seeds with the default six candidates (the 10,000 of the PR is in its text).
        for (level, least) in [
            (Level::One, 1000),
            (Level::Short, 1800),
            (Level::Phrase, 1850),
            (Level::Sentence, 1850),
        ] {
            let names: HashSet<String> = (0..2000)
                .map(|seed| {
                    generate_with(&GenerateOptions {
                        seed,
                        level: Some(level),
                        ..GenerateOptions::default()
                    })
                    .unwrap()
                    .name()
                    .as_str()
                    .to_owned()
                })
                .collect();
            assert!(names.len() >= least, "{level:?}: {} distinct", names.len());
        }
    }

    #[test]
    fn a_grammar_name_has_adjectives_that_fit_their_nouns_and_nouns_that_fit_each_other() {
        for level in Level::ALL {
            for seed in 0..500 {
                let generated = try_build(&at(level, seed)).unwrap();
                let slots = generated.slots();
                for (index, slot) in slots.iter().enumerate() {
                    let Part::Adjective(adjective) = generated.parts[index] else {
                        continue;
                    };
                    if let Some(at) = described_slot(slots, index)
                        && let Part::Noun(noun) | Part::Nouns(noun) = generated.parts[at]
                    {
                        assert!(
                            fits_noun(slot.classes_of(adjective), noun.kinds),
                            "{}",
                            generated.text()
                        );
                    }
                }
                // No word twice and none inside another, as for every name.
                assert!(!generated.has_contained_words(), "{}", generated.text());
            }
        }
    }

    #[test]
    fn a_themed_grammar_name_has_a_word_of_its_theme_and_the_syllable_limits_hold() {
        let mut themed = 0;
        for level in Level::ALL {
            for seed in 0..300 {
                let name = generate_with(&GenerateOptions {
                    seed,
                    level: Some(level),
                    ..GenerateOptions::default()
                })
                .unwrap();
                if name.theme().is_some() {
                    themed += 1;
                    assert!(
                        name.content_words().iter().any(|word| word.on_theme),
                        "{level:?}: {} has no word of its theme",
                        name.name().as_str()
                    );
                }
            }
        }
        assert!(themed > 200, "{themed} themed names");
        // Every word of every shape holds the limit of 3 syllables of the file, but the mass noun.
        for pattern in all().iter().filter(|p| p.grammar) {
            for shape in pattern.shapes {
                for (slot, limit) in shape.slots.iter().zip(shape.limits) {
                    if matches!(slot, Adjective | Ns(_) | One(_) | V(..)) {
                        assert!(limit.is_some(), "{}", pattern.id);
                    }
                }
            }
        }
    }

    #[test]
    fn a_word_to_include_goes_into_a_name_of_the_level() {
        for level in [Level::Short, Level::Phrase, Level::Sentence] {
            for word in ["wolf", "ember", "silent"] {
                for seed in 0..40 {
                    let name = generate_with(&GenerateOptions {
                        word: Some(IncludedWord::parse(word).unwrap()),
                        ..at(level, seed)
                    })
                    .unwrap();
                    let text = name.name().as_str().to_owned();
                    assert!(range(level).contains(&words(&text)), "{level:?}: {text}");
                    assert!(name.words().iter().any(|w| w.included), "{word}: {text}");
                }
            }
        }
        // A word of the lists in one word: "ember" is a noun a single-noun slot takes.
        let name = generate_with(&GenerateOptions {
            word: Some(IncludedWord::parse("ember").unwrap()),
            ..at(Level::One, 3)
        })
        .unwrap();
        assert_eq!(name.name().as_str(), "Ember");
    }

    #[test]
    fn a_word_no_name_of_the_level_can_hold_is_a_level_error_for_every_seed() {
        // An unknown word goes in front of a noun, which a name of one word has none of.
        let options = |seed| GenerateOptions {
            word: Some(IncludedWord::parse("Zephyrine").unwrap()),
            ..at(Level::One, seed)
        };
        for seed in 0..20 {
            assert_eq!(
                generate_with(&options(seed)).err(),
                Some(GenerateError::LevelDoesNotFit)
            );
        }
        assert_eq!(options(0).check(), Err(GenerateError::LevelDoesNotFit));
        // In two words it goes in.
        let ok = GenerateOptions {
            word: Some(IncludedWord::parse("Zephyrine").unwrap()),
            ..at(Level::Short, 1)
        };
        assert!(ok.check().is_ok());
    }

    #[test]
    fn a_chosen_pattern_with_a_level_it_has_a_shape_of_is_used_as_always() {
        let id = |id: &str| PatternId::parse(id).unwrap();
        // A fixed pattern has one level.
        for (pattern, level) in [
            ("adjective-noun", Level::Short),
            ("nouns-of-mass", Level::Phrase),
            ("compound", Level::One),
            ("the-noun-is-adjective", Level::Sentence),
        ] {
            for seed in 0..20 {
                let name = generate_with(&GenerateOptions {
                    pattern: Some(id(pattern)),
                    ..at(level, seed)
                })
                .unwrap();
                assert_eq!(name.pattern(), id(pattern));
            }
        }
        // A grammar pattern has shapes of several levels: the level picks among them.
        for level in [Level::Short, Level::Phrase] {
            for seed in 0..60 {
                let name = generate_with(&GenerateOptions {
                    pattern: Some(id("phrase-grammar")),
                    ..at(level, seed)
                })
                .unwrap();
                assert_eq!(name.pattern(), id("phrase-grammar"));
                assert!(range(level).contains(&words(name.name().as_str())));
            }
        }
        // Without a level, a chosen grammar pattern draws any shape of it.
        let counts: HashSet<usize> = (0..200)
            .map(|seed| {
                let options = GenerateOptions {
                    seed,
                    pattern: Some(id("phrase-grammar")),
                    candidates: Some(1),
                    ..GenerateOptions::default()
                };
                words(generate_with(&options).unwrap().name().as_str())
            })
            .collect();
        assert!(counts.len() >= 3, "{counts:?}");
    }

    #[test]
    fn a_chosen_pattern_and_a_level_that_conflict_are_a_level_error_for_every_seed() {
        let id = |id: &str| PatternId::parse(id).unwrap();
        for (pattern, level) in [
            ("adjective-noun", Level::Sentence),
            ("adjective-noun", Level::One),
            ("the-noun-is-adjective", Level::Short),
            ("compound", Level::Phrase),
            // The grammar has no shape of one word, nor does its sentence a 2-word phrase one.
            ("phrase-grammar", Level::One),
            ("phrase-grammar", Level::Sentence),
        ] {
            for seed in 0..5 {
                let options = GenerateOptions {
                    pattern: Some(id(pattern)),
                    ..at(level, seed)
                };
                assert_eq!(
                    generate_with(&options).err(),
                    Some(GenerateError::LevelDoesNotFit),
                    "{pattern} {level:?}"
                );
                assert_eq!(options.check(), Err(GenerateError::LevelDoesNotFit));
            }
        }
        // The level is judged before the word: a word that fits no shape of the level is the
        // word's error only when the pattern has a shape of the level.
        let word = Some(IncludedWord::parse("wolf").unwrap());
        let options = GenerateOptions {
            pattern: Some(id("adjective-noun")),
            word: word.clone(),
            ..at(Level::Sentence, 0)
        };
        assert_eq!(options.check(), Err(GenerateError::LevelDoesNotFit));
        let options = GenerateOptions {
            pattern: Some(id("the-agents")),
            word,
            ..at(Level::Short, 0)
        };
        assert_eq!(options.check(), Err(GenerateError::WordDoesNotFit));
    }

    #[test]
    fn avoiding_patterns_works_with_a_level() {
        let avoid = vec![PatternId::parse("phrase-grammar").unwrap()];
        for seed in 0..100 {
            let name = generate_with(&GenerateOptions {
                avoid: avoid.clone(),
                ..at(Level::Short, seed)
            })
            .unwrap();
            assert_ne!(name.pattern(), avoid[0]);
        }
        // Avoiding every pattern of the level changes nothing.
        let every: Vec<PatternId> = (0..all().len()).map(PatternId).collect();
        let name = generate_with(&GenerateOptions {
            avoid: every,
            ..at(Level::Sentence, 1)
        })
        .unwrap();
        assert!(words(name.name().as_str()) >= 3);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_level_and_seed_give_a_valid_deterministic_name_in_range(
            seed in any::<u64>(),
            level in 0usize..4,
        ) {
            let level = Level::ALL[level];
            let options = GenerateOptions { seed, level: Some(level), ..GenerateOptions::default() };
            let first = generate_with(&options).unwrap();
            let text = first.name().as_str().to_owned();
            prop_assert!(BandName::parse(&text).is_ok(), "{}", text);
            prop_assert!(!is_avoided(&text), "{}", text);
            prop_assert!(range(level).contains(&words(&text)), "{:?}: {}", level, text);
            let second = generate_with(&options).unwrap();
            prop_assert_eq!(text.as_str(), second.name().as_str());
        }
    }
}

#[cfg(test)]
mod grammar_adjective_tests {
    use super::*;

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
}
