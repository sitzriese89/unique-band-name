//! The parts of a pattern: what a slot is, what it takes and what it writes.

use super::fit::{
    GIVING, INTRANSITIVE, MODIFIER, SENSORY, TRANSITIVE, Tags, compound_first, compound_second,
    fits,
};
use super::generated::Part;
use super::lexicon::{Lexicon, ListedAdjective, Noun, Verb};

/// Which form of a verb a slot asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// The plain form: "Wake the Wolves", "A Night to Wander".
    Base,
    /// The present, agreeing with the subject pronoun just before: "She Sleeps", "They Sleep".
    Present,
    Past,
    Ing,
}

/// A form as chosen for a name: [`Form::Present`] becomes one of the two present forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Written {
    Base,
    Third,
    Past,
    Ing,
}

/// One part of a pattern.
#[derive(Debug, Clone, Copy)]
pub(super) enum Slot {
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
    pub(super) fn takes(self, noun: &Noun) -> bool {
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

    /// Whether the generator draws `verb` for this slot: the verb has one of the uses asked
    /// for and is drawn in that use (ADR-46). A word to include needs only [`Self::takes_verb`].
    pub(super) fn draws_verb(self, verb: &Verb) -> bool {
        let V(_, uses) = self else { return false };
        self.takes_verb(verb)
            && ((uses.intersects(TRANSITIVE) && verb.draws.objects != Tags::default())
                || (uses.intersects(INTRANSITIVE) && verb.draws.alone)
                || (uses.intersects(GIVING) && verb.draws.giving))
    }

    /// The kinds of noun this slot takes; none for a slot that takes no noun, or one of a list.
    pub(super) fn kinds(self) -> Tags {
        match self {
            N(kinds) | Mass(kinds) | One(kinds) | Possessive(kinds) | Ns(kinds) => kinds,
            _ => Tags::default(),
        }
    }

    /// Whether `verb` may fill this slot: it has one of the uses asked for. A giving verb
    /// fills only giving and intransitive slots: its object is told or handed over, which
    /// reads wrong with "the" alone ("Sisters Sent the Maze").
    pub(super) fn takes_verb(self, verb: &Verb) -> bool {
        let V(_, uses) = self else { return false };
        verb.uses.intersects(uses) && !(uses == TRANSITIVE && verb.uses.intersects(GIVING))
    }

    /// Whether this slot could have drawn `part`: a word to include goes only where the
    /// generator could have put it itself, in that form (`wolves` in a plural slot, `slept` in
    /// a past one). Never a slot that writes punctuation after its word (`Wolf's`, `Cold,`): the
    /// word to include is letters only, and so is every word the page offers to keep.
    pub(super) fn accepts(self, part: &Part) -> bool {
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
    pub(super) fn is_modifier(self) -> bool {
        matches!(self, Adjective) || matches!(self, N(kinds) if kinds == MODIFIER)
    }

    /// Whether this slot takes a noun, in any form.
    pub(super) fn is_noun(self) -> bool {
        matches!(
            self,
            N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) | Ns(_)
        )
    }

    /// Whether this slot draws a word that can have a theme (ADR-41): an adjective, a noun or a
    /// compound, not a verb or an adverb.
    pub(super) fn takes_theme(self) -> bool {
        self.is_adjective() || self.is_noun() || matches!(self, Compound)
    }

    /// Whether this slot has a word of `theme` it could draw: a slot of creatures and people takes
    /// no lantern or gear, and "A Time to" takes only times (ADR-42). A theme that no
    /// slot of a pattern can hold is not drawn for it, rather than drawn and missed.
    pub(super) fn can_hold(self, theme: Tags, lexicon: &Lexicon) -> bool {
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
                .any(|n| n.drawn && on(n.themes) && (compound_first(n) || compound_second(n))),
            N(_) | Mass(_) | One(_) | Possessive(_) | Among(_) | Ns(_) => lexicon
                .nouns
                .iter()
                .any(|n| n.drawn && on(n.themes) && self.takes(n)),
            Fixed(_) | Choice(_) | Adverb | V(..) | Subject | Article => false,
        }
    }

    /// What is written right after the word of this slot, without a space: `'s`, `,`.
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Possessive(_) => "'s",
            AdjectiveComma => ",",
            _ => "",
        }
    }
}

/// The form of a verb as written, in lower case.
pub(super) fn verb_text(verb: &'static Verb, form: Written) -> &'static str {
    match form {
        Written::Base => verb.base,
        Written::Third => verb.third,
        Written::Past => verb.past,
        Written::Ing => verb.ing,
    }
}

/// The forms of a verb, with how each is written.
pub(super) fn verb_forms(verb: &'static Verb) -> [(&'static str, Written); 4] {
    [
        (verb.base, Written::Base),
        (verb.third, Written::Third),
        (verb.past, Written::Past),
        (verb.ing, Written::Ing),
    ]
}

impl Slot {
    /// Whether this slot takes an adjective that describes a noun.
    pub(super) fn is_adjective(self) -> bool {
        matches!(self, Adjective | AdjectiveComma | Sensory)
    }

    /// The classes of `adjective` that count in this slot: all of them, but in front of "as"
    /// only the sensory ones (`Cold as Iron`, not `Dramatic as Carbon`).
    pub(super) fn classes_of(self, adjective: &ListedAdjective) -> Tags {
        match self {
            Sensory => adjective.classes.and(SENSORY),
            _ => adjective.classes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

    #[test]
    fn slots_get_words_of_their_kinds() {
        check_slots(generate, 0..10_000);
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

    /// The kinds of the noun slot the verb at `index` of `slots` takes as its object.
    fn object_of(slots: &[Slot], index: usize) -> Option<usize> {
        (index + 1..slots.len()).find(|&at| slots[at].is_noun())
    }

    /// Every drawn name keeps to the hand-written lists (ADR-46): no held-back noun, a verb only
    /// in a use it is drawn with, and an object only of a kind the verb takes.
    fn check_drawn(generated: &Generated) -> usize {
        let slots = all()[generated.pattern].shapes[generated.variant].slots;
        let mut objects = 0;
        for (index, (slot, part)) in slots.iter().zip(&generated.parts).enumerate() {
            if generated.included == Some(index) {
                continue;
            }
            match *part {
                Part::Noun(noun) | Part::Nouns(noun) => {
                    assert!(noun.drawn, "{}: {}", noun.singular, generated.text())
                }
                Part::Compound(first, second) => {
                    assert!(first.drawn && second.drawn, "{}", generated.text())
                }
                Part::Verb(verb, _) => {
                    assert!(slot.draws_verb(verb), "{}", generated.text());
                    let V(_, uses) = *slot else {
                        unreachable!("a verb is in a verb slot")
                    };
                    if uses == TRANSITIVE {
                        let at = object_of(slots, index).expect("an object");
                        let (Part::Noun(noun) | Part::Nouns(noun)) = generated.parts[at] else {
                            panic!("{}", generated.text())
                        };
                        assert!(
                            noun.kinds.intersects(verb.draws.objects),
                            "{} takes no {}: {}",
                            verb.base,
                            noun.singular,
                            generated.text()
                        );
                        objects += 1;
                    }
                }
                _ => {}
            }
        }
        objects
    }

    #[test]
    fn no_verb_is_drawn_with_an_object_it_does_not_take() {
        let mut objects = 0;
        for seed in 0..20_000 {
            objects += check_drawn(&generate(seed));
        }
        // And in every pattern that has a verb and an object, chosen.
        for pattern in ["verb-the-noun", "verb-the-nouns", "nouns-verb-the-noun"] {
            for seed in 0..2_000 {
                objects += check_drawn(&try_build(&chosen(seed, None, pattern)).unwrap());
            }
        }
        for seed in 0..5_000 {
            objects += check_drawn(&try_build(&chosen(seed, None, "sentence-grammar")).unwrap());
        }
        assert!(objects > 6_000, "only {objects} objects checked");
    }

    #[test]
    fn a_word_to_include_keeps_the_fit_of_the_words_around_it() {
        // The included noun picks a verb that takes it, and an included verb that is drawn with
        // objects picks a noun of those kinds.
        for seed in 0..500 {
            for word in ["moth", "harbor", "haunt", "gerbil"] {
                let generated =
                    try_build(&chosen(seed, Some(word), "verb-the-noun")).expect("fits");
                let slots = table()[generated.pattern].slots;
                let (Part::Verb(verb, _), Part::Noun(noun) | Part::Nouns(noun)) =
                    (generated.parts[0], generated.parts[slots.len() - 1])
                else {
                    panic!("{}", generated.text())
                };
                if generated.included != Some(0) || !verb.draws.objects.is_empty() {
                    assert!(
                        noun.kinds.intersects(verb.draws.objects),
                        "{}",
                        generated.text()
                    );
                }
            }
        }
    }

    #[test]
    fn a_word_is_drawn_only_from_the_hand_written_lists() {
        for seed in 0..20_000 {
            check_drawn(&generate(seed));
        }
    }
}
