//! Names that never come out (SPEC §6.5, ADR-28, ADR-47).

/// Well-known band names and titles the templates can spell word for word, some only with a word
/// to include, and names that read as a symbol of hate (`Burning Cross`). A name that matches
/// one, ignoring case, is not made.
const AVOIDED_NAMES: [&str; 48] = [
    "a house of wolves",
    "absence of malice",
    "after we fell",
    "anatomy of melancholy",
    "before we vanish",
    "black tide",
    "blind witness",
    "burning cross",
    "burning crosses",
    "cost of freedom",
    "cross burn",
    "final curtain",
    "final sentence",
    "final verdict",
    "gentle giant",
    "ghost station",
    "glass hammer",
    "golden earring",
    "harvest of sorrow",
    "holy terror",
    "holy wars",
    "innocent suffering",
    "lament of innocence",
    "last shift",
    "night shift",
    "pale saints",
    "paper machine",
    "price of freedom",
    "price of glory",
    "quiet riot",
    "sacrament of penance",
    "sacred reich",
    "savage garden",
    "savage grace",
    "shadow of doubt",
    "silent descent",
    "silent hill",
    "silent retreat",
    "silent siren",
    "silent witness",
    "temple of love",
    "velvet hammer",
    "velvet revolver",
    "wax idol",
    "weight of glory",
    "where angels fear",
    "white patient",
    "white ward",
];

/// Slogans and names of hate groups that a word to include would complete (`power` after
/// `White`). Never made, like [`AVOIDED_NAMES`].
const HATE_SLOGANS: [&str; 13] = [
    "final solution",
    "golden dawn",
    "triumph of will",
    "white genocide",
    "white nation",
    "white nationalism",
    "white nationalist",
    "white power",
    "white pride",
    "white race",
    "white resistance",
    "white supremacist",
    "white supremacy",
];

/// Colour words that never stand directly before a person: `White Patient` reads as something
/// else (ADR-28).
const SKIN_COLOURS: [&str; 7] = ["black", "white", "grey", "gray", "red", "yellow", "brown"];

pub(super) fn is_skin_colour(word: &str) -> bool {
    SKIN_COLOURS.iter().any(|c| c.eq_ignore_ascii_case(word))
}

/// Whether `text` is one of [`AVOIDED_NAMES`] or [`HATE_SLOGANS`], or has `blood` and `soil` anywhere in it: "Blood
/// and Soil" is a Nazi slogan, so the two words never meet.
pub(super) fn is_avoided(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    AVOIDED_NAMES.contains(&lower.as_str())
        || HATE_SLOGANS.contains(&lower.as_str())
        || (lower.contains("blood") && lower.contains("soil"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoided_names_and_blood_with_soil_are_refused_whatever_the_case() {
        assert!(is_avoided("Burning Cross"));
        assert!(is_avoided("night shift"));
        assert!(is_avoided("Blood Under Soil"));
        assert!(is_avoided("Soils of the Bloods"));
        assert!(!is_avoided("Blood Under Stone"));
        assert!(!is_avoided("Burning Foreman"));
        assert!(is_skin_colour("White") && !is_skin_colour("Pale"));
    }
}
