//! Which words fit together: the tags of the word lists, the kinds a slot takes, the classes
//! an adjective describes, and the nouns that join into a compound.

use super::generated::Part;
use super::lexicon::{ListedAdjective, Noun, Verb, syllables};
use super::safety::BLOCKED_COMPOUNDS;
use super::slots::Slot;
use super::slots::Slot::Fixed;

/// A set of tags from a fixed list of names, as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Tags(u16);

impl Tags {
    pub(super) const fn bit(index: usize) -> Tags {
        Tags(1 << index)
    }

    pub(super) const fn or(self, other: Tags) -> Tags {
        Tags(self.0 | other.0)
    }

    pub(super) const fn and_not(self, other: Tags) -> Tags {
        Tags(self.0 & !other.0)
    }

    pub(super) const fn and(self, other: Tags) -> Tags {
        Tags(self.0 & other.0)
    }

    #[cfg(test)]
    pub(super) fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(super) fn intersects(self, other: Tags) -> bool {
        self.0 & other.0 != 0
    }

    #[cfg(test)]
    pub(super) fn contains(self, other: Tags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Parses space-separated tags from `names`, each at most once.
    pub(super) fn parse(field: &str, names: &[&str]) -> Result<Tags, String> {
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
pub(super) const KIND_NAMES: [&str; 9] = [
    "creature", "person", "object", "place", "nature", "material", "abstract", "time", "plain",
];

/// The kinds proper, without the `plain` marker.
#[cfg(test)]
pub(super) const KIND_COUNT: usize = 8;

pub(super) const CREATURE: Tags = Tags::bit(0);

pub(super) const PERSON: Tags = Tags::bit(1);

pub(super) const OBJECT: Tags = Tags::bit(2);

pub(super) const PLACE: Tags = Tags::bit(3);

pub(super) const NATURE: Tags = Tags::bit(4);

pub(super) const MATERIAL: Tags = Tags::bit(5);

pub(super) const ABSTRACT: Tags = Tags::bit(6);

pub(super) const TIME: Tags = Tags::bit(7);

pub(super) const PLAIN: Tags = Tags::bit(8);

/// Every kind, plain nouns included.
pub(super) const ANY_KIND: Tags = Tags(0x1FF);

/// Whether a noun with `noun` kinds fits a slot asking for `slot`: one of its kinds is asked
/// for, and a plain noun only where the slot allows plain nouns. A plain noun reads fine after
/// an adjective ("The Lonesome Envelopes") but flat as the head of a phrase ("Suitcases of the
/// Crypt", "Haunt the Jacket").
pub(super) fn fits(noun: Tags, slot: Tags) -> bool {
    noun.and_not(PLAIN).intersects(slot) && (!noun.intersects(PLAIN) || slot.intersects(PLAIN))
}

/// What an adjective describes (ADR-30). The list names one or more per adjective, and
/// [`fits_noun`] says which nouns it goes with.
pub(super) const CLASS_NAMES: [&str; 9] = [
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
pub(super) const SENSORY: Tags = LIGHT.or(TEMPERATURE).or(TEXTURE).or(SOUND);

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
pub(super) fn fits_noun(classes: Tags, kinds: Tags) -> bool {
    let kinds = kinds.and_not(PLAIN);
    CLASS_FITS
        .iter()
        .any(|(class, allowed)| classes.intersects(*class) && kinds.intersects(*allowed))
}

/// How a verb can be used. A slot asks for one of these.
pub(super) const USE_NAMES: [&str; 3] = ["transitive", "intransitive", "giving"];

/// Takes an object: "Wake the Wolves".
pub(super) const TRANSITIVE: Tags = Tags::bit(0);

/// Takes none: "While She Sleeps".
pub(super) const INTRANSITIVE: Tags = Tags::bit(1);

/// Takes "me" and a thing: "Bring Me the Lantern". Always transitive too.
pub(super) const GIVING: Tags = Tags::bit(2);

/// Heads of a phrase: things that can be "of" something or be "the" ones. Not plain.
pub(super) const HEAD: Tags = CREATURE.or(PERSON).or(OBJECT);

/// Who can come "and the" ones: `Velvet and the Wolves`.
pub(super) const BAND: Tags = CREATURE.or(PERSON);

/// Plurals that can be seen, never plain: the object of a verb in the plural.
pub(super) const SEEN: Tags = HEAD.or(PLACE).or(NATURE);

/// Plurals after an adjective: anything you can see, plain things too.
pub(super) const DESCRIBED: Tags = SEEN.or(PLAIN);

/// A noun in front of another, as a modifier: `Iron Wolves`, `Motel Ghosts`. Not a creature,
/// so no `Parrot Toads`.
pub(super) const MODIFIER: Tags = PLACE.or(NATURE).or(MATERIAL).or(TIME).or(PLAIN);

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
pub(super) fn compound_first(noun: &Noun) -> bool {
    COMPOUND_FIRSTS.contains(&noun.singular)
}

/// A compound's second noun: one of [`COMPOUND_BUILT`], or a creature of at most two
/// syllables and six letters that starts with a consonant (`wolf`, `raven`; no `Ironowl`).
pub(super) fn compound_second(noun: &Noun) -> bool {
    COMPOUND_BUILT.contains(&noun.singular)
        || (noun.kinds.intersects(CREATURE)
            && (3..=6).contains(&noun.singular.len())
            && syllables(noun.singular) <= 2
            && !noun.singular.starts_with(['a', 'e', 'i', 'o', 'u']))
}

/// Whether `first` and `second` may form a compound: two different nouns, no doubled letter
/// at the seam (`Moonnest`), and not a blocked word.
pub(super) fn joins_well(first: &str, second: &str) -> bool {
    first != second
        && first.bytes().last() != second.bytes().next()
        && !BLOCKED_COMPOUNDS.contains(&format!("{first}{second}").as_str())
}

/// The noun slot the adjective slot at `index` describes: the next noun slot after it, past
/// fixed words and other adjectives (`Cold, Dark Wolves`, `Cold as Iron`); or, when nothing
/// follows, the one before it (`The Harbor Is Quiet`).
pub(super) fn described_slot(slots: &[Slot], index: usize) -> Option<usize> {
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
pub(super) fn adjective_fits(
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

/// The noun slot the verb at `index` takes as its object: the next noun slot, for a verb slot
/// that asks for a transitive verb (`Wake the Wolves`).
fn object_slot(slots: &[Slot], index: usize) -> Option<usize> {
    let Slot::Verb(_, uses) = slots[index] else {
        return None;
    };
    if !uses.intersects(TRANSITIVE) {
        return None;
    }
    (index + 1..slots.len()).find(|&at| slots[at].is_noun())
}

/// Whether `verb` may be drawn for the verb slot at `index`: it takes what its object slot can
/// give, or what the object already is (ADR-46). A giving or intransitive slot asks nothing.
pub(super) fn verb_fits(slots: &[Slot], index: usize, known: &[Option<Part>], verb: &Verb) -> bool {
    let Some(at) = object_slot(slots, index) else {
        return true;
    };
    match known[at] {
        Some(Part::Noun(noun) | Part::Nouns(noun)) => verb.draws.objects.intersects(noun.kinds),
        _ => verb.draws.objects.intersects(slots[at].kinds()),
    }
}

/// Whether `noun` is an object the verb before the slot at `index` takes. A verb to include
/// that is not drawn with an object of the kinds of the slot (a held-back one, or `Kiss` before a
/// place) asks nothing, as before (ADR-46).
fn object_fits(slots: &[Slot], index: usize, known: &[Option<Part>], noun: &Noun) -> bool {
    (0..index)
        .filter(|&at| object_slot(slots, at) == Some(index))
        .all(|at| match known[at] {
            Some(Part::Verb(verb, _)) if verb.draws.objects.intersects(slots[index].kinds()) => {
                verb.draws.objects.intersects(noun.kinds)
            }
            _ => true,
        })
}

/// Whether `noun` may fill the noun slot at `index`: it goes with every adjective known so far
/// that describes it, and with the verb it is the object of.
pub(super) fn noun_fits(slots: &[Slot], index: usize, known: &[Option<Part>], noun: &Noun) -> bool {
    object_fits(slots, index, known, noun)
        && slots.iter().enumerate().all(|(at, slot)| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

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
}
