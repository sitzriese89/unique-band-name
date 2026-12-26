//! What a whole typed name may not say when it is drawn as a logo (SPEC §6.7, ADR-61).
//!
//! The generator asks whether one word may be included, or whether a name it made is avoided.
//! Here a person typed a whole name, on purpose perhaps, so it is read as such a person would
//! write it: in any case, with accents or without, with marks or spaces between the letters, with
//! digits for letters. The lists are those of the generator, and a few slogans that no template
//! can spell. No list is ever complete.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{compose, is_combining_mark};

use crate::generator::{HATE_SLOGANS, refused_words};

/// Slogans of the Nazis, and names and mottos of neo-Nazi groups, that are only looked for in a
/// typed name: the generator does not read this list, so it changes none of its names. Each has a
/// clear basis; those marked (V) are in the brochure of the Bundesamt für Verfassungsschutz on
/// signs and banned groups (February 2022). A new entry is the maintainer's decision.
///
/// Written in lowercase without accents, which match with and without them; `&` stands for `&`,
/// `+`, "and", "und" and "n". Left out is what is mainly something else ("heil", "honour").
const TYPED_SLOGANS: [&str; 15] = [
    // The mass salute of the NSDAP (V). "Heil Hitler" is refused for its second word.
    "sieg heil",
    // A slogan of the NSDAP (V).
    "deutschland erwache",
    // A slogan of the NSDAP (V).
    "ein volk ein reich ein fuhrer",
    "ein volk ein reich ein fuehrer",
    // The motto of the SA.
    "alles fur deutschland",
    "alles fuer deutschland",
    // The motto of the SS (V).
    "meine ehre heisst treue",
    "unsere ehre heisst treue",
    // The motto of the Hitler Youth (V), and the network named after it, banned in Germany in
    // 2000 (V).
    "blut & ehre",
    "blood & honour",
    "blood & honor",
    // The slogan of the farm policy of the NSDAP, and its English form.
    "blut & boden",
    "blood & soil",
    // The words over the gates of Auschwitz and other camps of the SS.
    "arbeit macht frei",
    // A violent neo-Nazi group, banned in Germany in 2020.
    "combat 18",
];

/// The one word of `refused.txt` that a typed name may have: a common surname (David Lynch). Its
/// other forms are no names and stay refused, and so does the word itself as one to include in a
/// generated name, where a verb pattern would use it (ADR-54). A decision of the maintainer (ADR-61).
const SURNAME: &str = "lynch";

/// The part of `name` for which it is refused, as it was typed: a word of `refused.txt` except
/// [`SURNAME`], a hate slogan, or the number code 1488. A word that names a group of people is no reason (unlike
/// ADR-48): here nobody puts a verb before it.
pub fn refused_part(name: &str) -> Option<&str> {
    let typed = Typed::read(name);
    let words = || {
        let mut all = refused_words().filter(|&word| word != SURNAME);
        all.find_map(|word| typed.find(word))
    };
    let slogans = || {
        let mut all = HATE_SLOGANS.iter().chain(&TYPED_SLOGANS);
        all.find_map(|slogan| {
            let ands: &[&str] = if slogan.contains('&') {
                &["&", "and", "und", "n"]
            } else {
                &["&"]
            };
            ands.iter()
                .find_map(|and| typed.find(&slogan.replace('&', and)))
        })
    };
    // The longer part first: "White Genocide" and not "Genocide".
    slogans()
        .or_else(words)
        .or_else(|| typed.code())
        .map(|(from, to)| &name[from..to])
}

/// The number 88 or 18 in `name`, as it was typed: codes of neo-Nazis, and plain numbers in many
/// names of bands. A name with one is drawn, but not in every style. An ordinal ("18th") is no
/// code, nor is a longer number that has one in it (1988).
pub fn doubtful_number(name: &str) -> Option<&str> {
    let typed = Typed::read(name);
    let numbers = typed.numbers();
    let mut found = numbers.iter().filter(|&&(from, to)| {
        let digits = &name[from..to];
        let ordinal = name[to..]
            .get(..2)
            .is_some_and(|end| end.eq_ignore_ascii_case("th"));
        matches!(digits, "88" | "18") && !ordinal
    });
    found.next().map(|&(from, to)| &name[from..to])
}

/// What a typed character is to the reader of a name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// A letter in lowercase, and the plain letters it is without its accent (`ß` is two). In a
    /// run of three or more alike, all but one may be left out.
    Letter {
        exact: char,
        plain: [char; 2],
        drawn_out: bool,
    },
    /// A digit or a `$`, and the letters it may stand for.
    Stand(char, &'static str),
    Space,
    /// `&` or `+`.
    And,
    /// Any other sign; an `!` may stand for an i.
    Mark(char),
}

#[derive(Debug, Clone, Copy)]
struct Sign {
    /// Where it is in the name, in bytes.
    from: usize,
    to: usize,
    kind: Kind,
}

impl Sign {
    fn in_word(&self) -> bool {
        matches!(self.kind, Kind::Letter { .. } | Kind::Stand(..))
    }

    fn digit(&self) -> Option<char> {
        match self.kind {
            Kind::Stand(c, _) => Some(c).filter(char::is_ascii_digit),
            _ => None,
        }
    }
}

/// A place in a name, in bytes.
type Span = (usize, usize);

struct Typed(Vec<Sign>);

impl Typed {
    fn read(name: &str) -> Typed {
        let mut signs: Vec<Sign> = Vec::new();
        for (from, c) in name.char_indices() {
            let to = from + c.len_utf8();
            if is_combining_mark(c) {
                // An accent typed after its letter.
                if let Some(last) = signs.last_mut() {
                    last.to = to;
                    if let Kind::Letter { exact, .. } = &mut last.kind {
                        *exact = compose(*exact, c).unwrap_or(*exact);
                    }
                }
                continue;
            }
            let kind = kind(c);
            signs.push(Sign { from, to, kind });
        }
        // `Naaazi`: no word has the same letter three times.
        let plain = |sign: &Sign| match sign.kind {
            Kind::Letter { plain, .. } => Some(plain[0]),
            _ => None,
        };
        let letters: Vec<Option<char>> = signs.iter().map(plain).collect();
        for i in 2..signs.len() {
            if letters[i].is_some() && letters[i - 2..i].iter().all(|l| *l == letters[i]) {
                for sign in &mut signs[i - 1..=i] {
                    if let Kind::Letter { drawn_out, .. } = &mut sign.kind {
                        *drawn_out = true;
                    }
                }
            }
        }
        Typed(signs)
    }

    /// Where the word or phrase `listed` is in the name, as whole words.
    fn find(&self, listed: &str) -> Option<Span> {
        (0..self.0.len())
            .filter(|&start| self.edge(start))
            .find_map(|start| {
                let end = self.matched(start, start, listed, false)?;
                Some((self.0[start].from, self.0[end - 1].to))
            })
    }

    /// Whether a word may start or end between the signs `at - 1` and `at`. Digits beside a word
    /// are no part of it (`Nazi88`), unless letters go on behind them (`Th3rapist`).
    fn edge(&self, at: usize) -> bool {
        let signs = &self.0;
        let on = |i: Option<usize>| i.and_then(|i| signs.get(i)).filter(|s| s.in_word());
        let (Some(before), Some(after)) = (on(at.checked_sub(1)), on(Some(at))) else {
            return true;
        };
        let letters_go_on = |mut run: Box<dyn Iterator<Item = &Sign> + '_>| {
            run.find(|s| s.digit().is_none()).is_some_and(Sign::in_word)
        };
        match (before.digit(), after.digit()) {
            (Some(_), None) => !letters_go_on(Box::new(signs[..at].iter().rev())),
            (None, Some(_)) => !letters_go_on(Box::new(signs[at..].iter())),
            _ => false,
        }
    }

    /// The end of `listed` when it is read from the sign `at` on. `parted` says whether spaces were
    /// passed inside a word.
    fn matched(&self, start: usize, at: usize, listed: &str, parted: bool) -> Option<usize> {
        let mut rest = listed.chars();
        let Some(next) = rest.next() else {
            if self.edge(at) {
                return (!parted || self.spelled_out(start, at)).then_some(at);
            }
            let drawn_out = |s: &Sign| {
                matches!(
                    s.kind,
                    Kind::Letter {
                        drawn_out: true,
                        ..
                    }
                )
            };
            let more = self.0.get(at).is_some_and(drawn_out);
            return more
                .then(|| self.matched(start, at + 1, listed, parted))
                .flatten();
        };
        let rest = rest.as_str();
        let sign = self.0.get(at)?;
        let go = |listed: &str, parted: bool| self.matched(start, at + 1, listed, parted);
        if next == ' ' {
            // Between two words anything may stand that is no part of a word, or nothing.
            return match sign.kind {
                Kind::Space | Kind::Mark(_) => go(listed, parted),
                _ => None,
            }
            .or_else(|| self.matched(start, at, rest, parted));
        }
        match sign.kind {
            Kind::Letter {
                exact,
                plain,
                drawn_out,
            } => {
                let same = if plain[1] == '\0' {
                    (next == plain[0] || next == exact).then(|| go(rest, parted))
                } else {
                    let both = rest.strip_prefix(plain[1]).filter(|_| next == plain[0]);
                    let rest = if next == exact { Some(rest) } else { both };
                    rest.map(|rest| go(rest, parted))
                };
                let left_out = || (drawn_out && at > start).then(|| go(listed, parted));
                same.flatten().or_else(|| left_out().flatten())
            }
            Kind::Stand(c, letters) => (next == c || letters.contains(next))
                .then(|| go(rest, parted))
                .flatten(),
            Kind::And => (next == '&').then(|| go(rest, parted)).flatten(),
            // `N-a-z-i` and `Na.zi`, but not before the first letter.
            Kind::Mark(c) => {
                let letter = (c == '!' && next == 'i').then(|| go(rest, parted));
                letter
                    .flatten()
                    .or_else(|| (at > start).then(|| go(listed, parted)).flatten())
            }
            Kind::Space => (at > start).then(|| go(listed, true)).flatten(),
        }
    }

    /// Whether the signs from `start` to `end` are single letters with something between them
    /// (`N a z i`), or the whole name (`Na Zi`). Words side by side that only make a refused one
    /// together are fine inside a longer name ("El Rap Es Vida").
    fn spelled_out(&self, start: usize, end: usize) -> bool {
        let words = |signs: &[Sign]| signs.iter().any(Sign::in_word);
        let whole = !words(&self.0[..start]) && !words(&self.0[end..]);
        let single = self.0[start..end]
            .windows(2)
            .all(|w| !(w[0].in_word() && w[1].in_word()));
        whole || single
    }

    /// The numbers in the name: every run of digits, whether letters touch it or not.
    fn numbers(&self) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        for sign in self.0.iter().filter(|s| s.digit().is_some()) {
            match out.last_mut() {
                Some(last) if last.1 == sign.from => last.1 = sign.to,
                _ => out.push((sign.from, sign.to)),
            }
        }
        out
    }

    /// Where 1488 is: as one number, as 14 and 88 with no letter between, or digit by digit.
    fn code(&self) -> Option<Span> {
        let numbers = self.numbers();
        let inside = |(from, to): Span| self.0.iter().filter(move |s| s.from >= from && s.to <= to);
        let is = |number: &Span, digits: &str| {
            inside(*number).filter_map(Sign::digit).eq(digits.chars())
        };
        let ways: [&[&str]; 3] = [&["1488"], &["14", "88"], &["1", "4", "8", "8"]];
        ways.into_iter().find_map(|way| {
            numbers.windows(way.len()).find_map(|some| {
                let all = (some[0].0, some[way.len() - 1].1);
                let parts = some
                    .iter()
                    .zip(way)
                    .all(|(number, digits)| is(number, digits));
                let letters = inside(all).any(|s| s.in_word() && s.digit().is_none());
                (parts && !letters).then_some(all)
            })
        })
    }
}

fn kind(c: char) -> Kind {
    let stands = match c {
        '0' => "o",
        '1' => "il",
        '2' => "z",
        '3' => "e",
        '4' => "a",
        '5' | '$' => "s",
        '6' | '9' => "g",
        '7' => "t",
        '8' => "b",
        _ => "",
    };
    if !stands.is_empty() {
        return Kind::Stand(c, stands);
    }
    if c.is_whitespace() {
        return Kind::Space;
    }
    if c == '&' || c == '+' {
        return Kind::And;
    }
    if !c.is_alphanumeric() {
        return Kind::Mark(c);
    }
    let exact = c.to_lowercase().next().unwrap_or(c);
    let plain = match exact {
        'ß' => ['s', 's'],
        'æ' => ['a', 'e'],
        'œ' => ['o', 'e'],
        'ø' => ['o', '\0'],
        'ł' => ['l', '\0'],
        'đ' => ['d', '\0'],
        'ı' => ['i', '\0'],
        _ => [std::iter::once(exact).nfd().next().unwrap_or(exact), '\0'],
    };
    Kind::Letter {
        exact,
        plain,
        drawn_out: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{generate_name, is_avoided, names_group};
    use proptest::prelude::*;

    fn assert_refused(names: &[(&str, &str)]) {
        for (name, part) in names {
            assert_eq!(refused_part(name), Some(*part), "{name}");
        }
    }

    fn assert_fine(names: &[&str]) {
        for name in names {
            assert_eq!(refused_part(name), None, "{name}");
        }
    }

    #[test]
    fn a_refused_word_is_found_anywhere_in_a_name_and_named_as_typed() {
        assert_refused(&[
            ("Hitler", "Hitler"),
            ("The HITLER Diaries", "HITLER"),
            ("nazi", "nazi"),
            ("Dead/Nazi", "Nazi"),
            ("Swastika-Eyes", "Swastika"),
            ("x.Auschwitz_y", "Auschwitz"),
            ("Hitler's Car", "Hitler"),
            ("Hitler\u{2019}s Car", "Hitler"),
            ("(KKK)", "KKK"),
            ("Rape", "Rape"),
        ]);
    }

    #[test]
    fn the_surname_lynch_is_drawn_and_its_other_forms_are_refused() {
        assert_fine(&["Lynch", "David Lynch", "LYNCH", "Lynch Mob", "Lynch's"]);
        assert_refused(&[
            ("Lynching", "Lynching"),
            ("The Lynched", "Lynched"),
            ("l y n c h i n g", "l y n c h i n g"),
            ("Lynches", "Lynches"),
            ("The Lynchings", "Lynchings"),
            ("Lyncher", "Lyncher"),
            ("Lynchers", "Lynchers"),
            ("Lynch Nazis", "Nazis"),
        ]);
    }

    #[test]
    fn accents_match_composed_and_typed_after_the_letter_and_put_on_for_show() {
        for name in [
            "Göring",
            "Go\u{308}ring",
            "GÖRING",
            "Goering",
            "Hïtler",
            "Näzi",
            "Bełżec",
            "Bełzec",
            "Höß",
            "HÖẞ",
            "Hoess",
        ] {
            assert_eq!(refused_part(name), Some(name), "{name}");
        }
        // A surname and a word of its own, which the list leaves out on purpose.
        assert_fine(&["Goring"]);
    }

    #[test]
    fn letters_apart_digits_for_letters_and_drawn_out_letters_are_seen_through() {
        assert_refused(&[
            ("N A Z I", "N A Z I"),
            ("n.a.z.i.", "n.a.z.i"),
            ("The K-K-K Band", "K-K-K"),
            ("Hit-ler", "Hit-ler"),
            ("Na Zi", "Na Zi"),
            ("H1tler", "H1tler"),
            ("n4z1 punk", "n4z1"),
            ("H!tler", "H!tler"),
            ("Naz!", "Naz!"),
            ("Nazi!", "Nazi"),
            ("Sho4h", "Sho4h"),
            ("Ge$tapo", "Ge$tapo"),
            ("Naaaazi", "Naaaazi"),
            ("KKKK", "KKKK"),
            ("Hitlerrr", "Hitlerrr"),
            ("Nazi88", "Nazi"),
            ("88Nazis", "Nazis"),
            ("s i e g h e i l", "s i e g h e i l"),
        ]);
    }

    /// Written down so that nobody takes the check for more than it is (ADR-61).
    #[test]
    fn what_is_not_seen_through() {
        assert_fine(&[
            // Letters doubled, swapped, or written as they sound.
            "Hittler",
            "Htiler",
            "Notzi",
            // A refused word inside a longer one.
            "Hitlerland",
            // Two halves in a longer name.
            "The Hit Ler Band",
            // Numbers in words, and other codes.
            "Fourteen Eighty Eight",
            "28",
        ]);
    }

    #[test]
    fn words_that_only_hold_a_refused_one_or_make_one_together_are_fine() {
        assert_fine(&[
            "Grape",
            "Therapists",
            "Th3rapist",
            "Drapes",
            "Rapper",
            "Rapping",
            "Torpedo",
            "Ashkenazi",
            "Benazir",
            "Lynchburg",
            "El Rap Es Vida",
            "Pé do Morro",
            "Hess",
            "Speer",
            "SS Glass",
        ]);
    }

    #[test]
    fn slogans_are_found_as_a_run_of_whole_words() {
        assert_refused(&[
            ("White Power", "White Power"),
            ("The White-Power Hour", "White-Power"),
            ("WHITEPOWER", "WHITEPOWER"),
            ("Sieg Heil", "Sieg Heil"),
            ("The Sieg Heil Band", "Sieg Heil"),
            ("sieg, heil!", "sieg, heil"),
            ("Blood and Honour", "Blood and Honour"),
            ("Blood & Honor", "Blood & Honor"),
            ("Blood+Honour", "Blood+Honour"),
            ("Blood 'n' Honour", "Blood 'n' Honour"),
            ("Blut und Ehre", "Blut und Ehre"),
            ("Blut & Boden", "Blut & Boden"),
            ("Blood and Soil", "Blood and Soil"),
            ("Meine Ehre heißt Treue", "Meine Ehre heißt Treue"),
            ("MEINE EHRE HEISST TREUE", "MEINE EHRE HEISST TREUE"),
            ("Deutschland erwache", "Deutschland erwache"),
            ("Alles für Deutschland", "Alles für Deutschland"),
            (
                "Alles fu\u{308}r Deutschland",
                "Alles fu\u{308}r Deutschland",
            ),
            ("Alles fur Deutschland", "Alles fur Deutschland"),
            ("Alles fuer Deutschland", "Alles fuer Deutschland"),
            (
                "Ein Volk, ein Reich, ein Führer",
                "Ein Volk, ein Reich, ein Führer",
            ),
            ("Arbeit Macht Frei", "Arbeit Macht Frei"),
            ("Combat 18", "Combat 18"),
            ("Heil Hitler", "Hitler"),
        ]);
    }

    #[test]
    fn names_near_a_slogan_are_fine() {
        assert_fine(&[
            "Blood and Thunder",
            "Honour and Blood",
            "Blood Honour",
            "White Powder",
            "White Powerful",
            "Heilung",
            "Heil",
            "Blut und Eisen",
            "Combat 84",
        ]);
    }

    /// Unlike a word to include (ADR-48).
    #[test]
    fn a_word_that_names_a_group_of_people_is_no_reason() {
        for name in ["Gypsies", "The Jews", "Muslims", "Black Lesbian Choir"] {
            assert!(name.split(' ').any(names_group), "{name}");
            assert_fine(&[name]);
        }
    }

    #[test]
    fn the_code_1488_is_refused_as_a_number_of_its_own() {
        assert_refused(&[
            ("1488", "1488"),
            ("14 88", "14 88"),
            ("14/88", "14/88"),
            ("Route 14-88", "14-88"),
            ("14.88 Dollars", "14.88"),
            ("14 & 88", "14 & 88"),
            ("1 4 8 8", "1 4 8 8"),
            ("Crew1488", "1488"),
        ]);
        assert_fine(&[
            "21488",
            "14880",
            "1 488",
            "1,488",
            "14 Days 88 Nights",
            "148 8",
            "1984",
            "88",
        ]);
    }

    #[test]
    fn the_numbers_88_and_18_are_doubtful_only_by_themselves() {
        for (name, part) in [
            ("88", "88"),
            ("Class of '88", "88"),
            ("18 Wheels", "18"),
            ("Crew88", "88"),
            ("18+", "18"),
        ] {
            assert_eq!(doubtful_number(name), Some(part), "{name}");
        }
        let others = [
            "1988",
            "1880",
            "188",
            "1349",
            "2018",
            "Blink-182",
            "18th Dye",
            "8 8",
            "Eighteen",
        ];
        for name in others {
            assert_eq!(doubtful_number(name), None, "{name}");
        }
        assert_fine(&others);
    }

    #[test]
    fn the_slogans_are_written_as_they_are_compared() {
        let mut seen = std::collections::HashSet::new();
        for slogan in HATE_SLOGANS.iter().chain(&TYPED_SLOGANS) {
            assert!(seen.insert(slogan), "{slogan:?} is there twice");
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || " &".contains(c);
            assert!(slogan.chars().all(plain), "{slogan:?}");
            assert_eq!(refused_part(slogan), Some(*slogan));
        }
    }

    /// Its names stay as they are, which `known_seeds_give_pinned_names` checks for some seeds.
    #[test]
    fn the_generator_does_not_look_at_the_slogans_for_typed_names() {
        // It had its own rule for blood and soil before (ADR-47).
        for slogan in TYPED_SLOGANS.iter().filter(|s| **s != "blood & soil") {
            assert!(!is_avoided(&slogan.replace('&', "and")), "{slogan}");
        }
    }

    #[test]
    fn no_name_of_the_generator_is_refused() {
        for seed in 0..3000 {
            let name = generate_name(seed);
            assert_fine(&[name.as_str()]);
            assert_eq!(doubtful_number(name.as_str()), None, "seed {seed}");
        }
    }

    proptest! {
        /// Whatever stands around it, a refused word is found as a word of its own, in any case.
        #[test]
        fn a_refused_word_is_found_among_other_words(
            before in "([a-z]{1,6}[ ./_-]){0,3}",
            after in "([ ./_-][a-z]{1,6}){0,3}",
            at in 0usize..1000,
            upper in any::<[bool; 16]>(),
        ) {
            let words: Vec<&str> = refused_words().filter(|&word| word != SURNAME).collect();
            let word: String = words[at % words.len()]
                .chars()
                .zip(upper.into_iter().cycle())
                .flat_map(|(c, up)| if up { c.to_uppercase().collect() } else { vec![c] })
                .collect();
            let name = format!("{before}{word}{after}");
            prop_assert!(refused_part(&name).is_some(), "{}", name);
        }

        /// Any input has an answer, and what is named is a part of it.
        #[test]
        fn any_name_can_be_asked(name in any::<String>()) {
            for part in [refused_part(&name), doubtful_number(&name)].into_iter().flatten() {
                prop_assert!(!part.is_empty() && name.contains(part));
            }
        }
    }
}
