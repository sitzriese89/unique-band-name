//! Names and word pairs that never come out (SPEC §6.5, ADR-28).

use super::fit::PERSON;
use super::generated::Part;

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
pub(super) const BLOCKED_COMPOUNDS: [&str; 8] = [
    "firefox",
    "moonbat",
    "moonraker",
    "seagate",
    "stargate",
    "stonewall",
    "waterfox",
    "watergate",
];

/// Colour words that never stand directly before a person noun: `White Brothers` and `Yellow
/// Sons` read as something else (SPEC §6.5, ADR-28). `Black Cathedral` and `Red Ravens` are fine.
const SKIN_COLOURS: [&str; 7] = ["black", "white", "grey", "gray", "red", "yellow", "brown"];

/// Whether a colour adjective (or an included word that is one) is directly followed by a noun of kind person.
pub(super) fn colour_before_person(parts: &[Part], custom: Option<&str>) -> bool {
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
pub(super) fn is_avoided(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    AVOIDED_NAMES.contains(&lower.as_str()) || (lower.contains("blood") && lower.contains("soil"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::test_util::*;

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
}
