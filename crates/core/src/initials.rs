//! Which initials are never drawn as a monogram (SPEC §6.7, ADR-61, ADR-63).
//!
//! A monogram draws the first letters of a name large, without the words they stand for. Letters
//! that are harmless in a name read as a code then: "Sad Sunday" gives SS. Such a name is drawn
//! with its words only.

/// Codes of the Nazis and of the far right, as they would stand in a monogram. Each has a clear
/// basis. A new entry is the maintainer's decision.
///
/// Left out are letters that are mainly something else: AB and AN, which also stand for groups of
/// the far right in the United States.
#[rustfmt::skip] // One group per comment: rustfmt would move the comments to the group before.
const REFUSED_INITIALS: [&str; 14] = [
    // The Schutzstaffel and the Sturmabteilung of the NSDAP.
    "SS",
    "SA",
    // National Socialism, which covers NSDAP and the murderers of the NSU.
    "NS",
    // "Heil Hitler" (88), "Adolf Hitler" (18) and the Hitler Youth.
    "HH",
    "AH",
    "HJ",
    // "Sieg Heil".
    "SH",
    // A concentration camp, refused on German number plates for this reason.
    "KZ",
    // The Ku Klux Klan.
    "KKK",
    // "Blood & Honour", banned in Germany in 2000.
    "BH",
    // "White Power", which covers "White Pride World Wide" (WPWW).
    "WP",
    // White Aryan Resistance.
    "WAR",
    // "Zionist Occupied Government", an antisemitic conspiracy theory.
    "ZOG",
    // A party of the far right in Germany.
    "NPD",
];

/// Whether `initials`, the first letters of the words of a name in their order, hold a code of
/// [`REFUSED_INITIALS`]. Anywhere in them: a code that the drawing would leave out is refused too.
pub fn refused_initials(initials: &str) -> bool {
    let initials = initials.to_uppercase();
    REFUSED_INITIALS.iter().any(|code| initials.contains(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_of_the_far_right_are_refused() {
        for code in [
            "SS", "SA", "NS", "HH", "AH", "HJ", "SH", "KZ", "KKK", "BH", "WP", "WPWW", "WAR",
            "ZOG", "NPD", "NSU", "NSDAP",
        ] {
            assert!(refused_initials(code), "{code}");
        }
    }

    #[test]
    fn a_code_counts_among_other_letters_and_in_any_case() {
        for initials in ["SSB", "BSS", "TAH", "nsx", "Hh", "AKKKB"] {
            assert!(refused_initials(initials), "{initials}");
        }
    }

    #[test]
    fn other_initials_are_free() {
        // "S" alone, two K, the reverse of a code and letters apart from each other.
        for initials in [
            "", "S", "H", "A", "KK", "HA", "AS", "SOS", "BTS", "MM", "PH", "DS", "AB", "AN",
        ] {
            assert!(!refused_initials(initials), "{initials}");
        }
    }
}
