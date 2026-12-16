//! Tags words with the generator's own lists: noun kind and form, adjective, verb form, adverb,
//! number, and the closed words of a name ("the", "of", "and").
//!
//! A word can be several things (`light` is a noun, an adjective and a verb), so it gets every
//! tag, in a fixed order of preference: the first one is the word's tag in a template, the
//! others only count when asking whether a pattern could have made a name. Words that are not
//! listed but are made from a listed one are tagged too, with the forms the generator has no
//! list for: an **agent** noun from a verb (`wanderers`), a **comparative** and a
//! **superlative** from an adjective (`colder`, `coldest`), an adjective as a **plural**
//! (`hollows`).

use std::collections::HashMap;

pub const ADJECTIVES: &str = include_str!("../../core/words/adjectives.txt");
pub const ADVERBS: &str = include_str!("../../core/words/adverbs.txt");
pub const NOUNS: &str = include_str!("../../core/words/nouns.txt");
pub const VERBS: &str = include_str!("../../core/words/verbs.txt");

/// A tag no listed word has.
pub const UNKNOWN: &str = "?";

/// The words a name is built around besides content words: articles, prepositions, the ones that
/// make a clause. They stand for themselves in a template.
const CLOSED_WORDS: [&str; 62] = [
    "a", "above", "after", "against", "all", "always", "among", "an", "and", "as", "at", "before",
    "behind", "below", "beneath", "between", "beyond", "but", "by", "for", "forever", "from",
    "how", "if", "in", "into", "me", "more", "my", "near", "never", "no", "nobody", "nothing",
    "of", "on", "once", "or", "our", "over", "than", "that", "the", "their", "them", "then",
    "this", "through", "to", "too", "under", "until", "upon", "us", "when", "where", "while",
    "who", "with", "within", "without", "your",
];

/// Subject pronouns, as in the `<Pronoun>` slot.
const PRONOUNS: [&str; 6] = ["i", "we", "you", "they", "she", "he"];

const NUMBERS: [&str; 33] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
    "dozen",
    "zero",
    "half",
];

const ORDINALS: [&str; 20] = [
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
    "twentieth",
];

/// The words the tool knows, by lowercase word.
#[derive(Debug, Default)]
pub struct Lexicon {
    tags: HashMap<String, Vec<String>>,
}

/// The part of a tag before the kind: `Noun:creature` is a `Noun`.
pub fn class_of(tag: &str) -> &str {
    tag.split_once(':').map_or(tag, |(class, _)| class)
}

/// The order a word's tags are kept in: the first is the one a template shows.
fn rank(tag: &str) -> usize {
    const ORDER: [&str; 17] = [
        "Pron",
        "Num",
        "Ord",
        "Nouns",
        "Noun",
        "Mass",
        "Adj",
        "Adv",
        "Verb.ing",
        "Verb.past",
        "Verb.3rd",
        "Verb.base",
        "Agents",
        "Agent",
        "Cmp",
        "Sup",
        "Adjs",
    ];
    ORDER
        .iter()
        .position(|class| *class == class_of(tag))
        .unwrap_or(ORDER.len())
}

/// The lines of a list file: comments and blank lines left out, fields split on `|`.
fn entries(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('|').map(str::trim).collect())
}

fn is_vowel(c: char) -> bool {
    "aeiou".contains(c)
}

/// The spellings a word may take with `ending` (`er`, `est`, `ers`, `ests`): `cold` has `colder`,
/// `nice` `nicer`, `happy` `happier`, `big` `bigger`. A few extra spellings are made that no
/// word has (`listenner`); they never match a name.
pub fn with_ending(word: &str, ending: &str) -> Vec<String> {
    let mut forms = vec![format!("{word}{ending}")];
    let chars: Vec<char> = word.chars().collect();
    let last = *chars.last().unwrap_or(&' ');
    if last == 'e' {
        forms.push(format!("{word}{}", ending.trim_start_matches('e')));
    }
    if last == 'y' && chars.len() > 2 && !is_vowel(chars[chars.len() - 2]) {
        forms.push(format!("{}i{ending}", &word[..word.len() - 1]));
    }
    if chars.len() >= 3
        && !is_vowel(last)
        && !"wxy".contains(last)
        && is_vowel(chars[chars.len() - 2])
        && !is_vowel(chars[chars.len() - 3])
    {
        forms.push(format!("{word}{last}{ending}"));
    }
    forms
}

impl Lexicon {
    /// Builds the lexicon from the generator's four lists.
    pub fn from_lists(adjectives: &str, adverbs: &str, nouns: &str, verbs: &str) -> Lexicon {
        let mut lexicon = Lexicon::default();
        let mut derived: Vec<(String, String)> = Vec::new();
        for word in CLOSED_WORDS {
            lexicon.add(word, word.to_owned());
        }
        for word in PRONOUNS {
            lexicon.add(word, "Pron".into());
        }
        for word in NUMBERS {
            lexicon.add(word, "Num".into());
        }
        for word in ORDINALS {
            lexicon.add(word, "Ord".into());
        }
        for fields in entries(nouns) {
            let [forms, kinds, ..] = fields[..] else {
                continue;
            };
            let kind = kinds.split_whitespace().next().unwrap_or("object");
            let mut forms = forms.split_whitespace();
            let Some(singular) = forms.next() else {
                continue;
            };
            lexicon.add(singular, format!("Noun:{kind}"));
            match forms.next() {
                Some(plural) => lexicon.add(plural, format!("Nouns:{kind}")),
                None => lexicon.add(singular, "Mass".into()),
            }
        }
        for fields in entries(adjectives) {
            let word = fields[0];
            lexicon.add(word, "Adj".into());
            for form in with_ending(word, "er") {
                derived.push((form, "Cmp".into()));
            }
            for form in with_ending(word, "est") {
                derived.push((form, "Sup".into()));
            }
            if word.len() >= 4 {
                derived.push((format!("{word}s"), "Adjs".into()));
            }
        }
        for fields in entries(adverbs) {
            lexicon.add(fields[0], "Adv".into());
        }
        for fields in entries(verbs) {
            let forms: Vec<&str> = fields[0].split_whitespace().collect();
            let [base, third, past, ing] = forms[..] else {
                continue;
            };
            lexicon.add(base, "Verb.base".into());
            lexicon.add(third, "Verb.3rd".into());
            lexicon.add(past, "Verb.past".into());
            lexicon.add(ing, "Verb.ing".into());
            if base.len() >= 3 {
                for form in with_ending(base, "er") {
                    derived.push((form, "Agent".into()));
                }
                for form in with_ending(base, "ers") {
                    derived.push((form, "Agents".into()));
                }
            }
        }
        // Made forms come last, and only count where the word has no listed tag of that class.
        for (word, tag) in derived {
            lexicon.add(&word, tag);
        }
        for tags in lexicon.tags.values_mut() {
            tags.sort_by_key(|tag| rank(tag));
            tags.dedup();
        }
        lexicon
    }

    /// The lexicon of the generator's committed lists.
    pub fn committed() -> Lexicon {
        Lexicon::from_lists(ADJECTIVES, ADVERBS, NOUNS, VERBS)
    }

    fn add(&mut self, word: &str, tag: String) {
        let tags = self.tags.entry(word.to_owned()).or_default();
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }

    /// The tags of a lowercase word in order of preference; `?` for a word no list has.
    pub fn tags(&self, word: &str) -> Vec<String> {
        if let Some(tags) = self.tags.get(word) {
            return tags.clone();
        }
        if let Some(stem) = word.strip_suffix("'s")
            && self.is_noun(stem)
        {
            return vec!["Noun's".into()];
        }
        if self.is_compound(word) {
            return vec!["Compound".into()];
        }
        vec![UNKNOWN.into()]
    }

    /// Whether the word is a listed noun in the singular (a mass noun too).
    pub fn is_noun(&self, word: &str) -> bool {
        self.tags
            .get(word)
            .is_some_and(|tags| tags.iter().any(|tag| class_of(tag) == "Noun"))
    }

    /// Two listed nouns written as one word (`moonharbor`), each of three letters or more.
    fn is_compound(&self, word: &str) -> bool {
        word.len() >= 6
            && word.is_ascii()
            && (3..=word.len() - 3).any(|at| self.is_noun(&word[..at]) && self.is_noun(&word[at..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lexicon() -> Lexicon {
        Lexicon::from_lists(
            "cold | temperature | 80\nhollow | size | 100\nbig | size | 60\nsilent | sound | 70\n",
            "gently | 100\n",
            "wolf wolves | creature | 100\nmidnight | time | 80\nharbor harbors | place | 90 | sea\nlight lights | nature | 70\n",
            "wander wanders wandered wandering | intransitive | 80\nlight lights lit lighting | transitive | 60\nsing sings sang singing | intransitive | 70\nstop stops stopped stopping | transitive | 50\nlove loves loved loving | transitive | 50\n",
        )
    }

    #[test]
    fn closed_words_pronouns_numbers_and_ordinals_stand_apart() {
        let lexicon = lexicon();
        assert_eq!(lexicon.tags("the"), ["the"]);
        assert_eq!(lexicon.tags("of"), ["of"]);
        assert_eq!(lexicon.tags("they"), ["Pron"]);
        assert_eq!(lexicon.tags("seven"), ["Num"]);
        assert_eq!(lexicon.tags("seventh"), ["Ord"]);
    }

    #[test]
    fn nouns_carry_their_form_and_their_first_kind() {
        let lexicon = lexicon();
        assert_eq!(lexicon.tags("wolf"), ["Noun:creature"]);
        assert_eq!(lexicon.tags("wolves"), ["Nouns:creature"]);
        assert_eq!(lexicon.tags("midnight"), ["Noun:time", "Mass"]);
        assert_eq!(lexicon.tags("wolf's"), ["Noun's"]);
    }

    #[test]
    fn a_word_in_several_lists_gets_every_tag_in_order_of_preference() {
        let lexicon = lexicon();
        assert_eq!(
            lexicon.tags("light"),
            ["Noun:nature", "Verb.base"],
            "a noun before a verb"
        );
        assert_eq!(lexicon.tags("lights"), ["Nouns:nature", "Verb.3rd"]);
        assert_eq!(lexicon.tags("lit"), ["Verb.past"]);
        assert_eq!(lexicon.tags("hollow"), ["Adj"]);
        assert_eq!(lexicon.tags("gently"), ["Adv"]);
    }

    #[test]
    fn made_forms_are_tagged_from_the_lists() {
        let lexicon = lexicon();
        assert_eq!(lexicon.tags("wanderers"), ["Agents"]);
        assert_eq!(lexicon.tags("wanderer"), ["Agent"]);
        assert_eq!(lexicon.tags("singer"), ["Agent"]);
        assert_eq!(lexicon.tags("stoppers"), ["Agents"], "a doubled consonant");
        assert_eq!(lexicon.tags("lover"), ["Agent"], "a final e");
        assert_eq!(lexicon.tags("colder"), ["Cmp"]);
        assert_eq!(lexicon.tags("coldest"), ["Sup"]);
        assert_eq!(lexicon.tags("bigger"), ["Cmp"]);
        assert_eq!(lexicon.tags("hollows"), ["Adjs"]);
        assert_eq!(lexicon.tags("silentest"), ["Sup"]);
    }

    #[test]
    fn a_listed_word_keeps_its_listed_tag_before_a_made_one() {
        // `lights` is a listed plural and the plural agent of nothing; `light` + `ers` would not be.
        let lexicon = Lexicon::from_lists(
            "",
            "",
            "singer singers | person | 50\n",
            "sing sings sang singing | intransitive | 70\n",
        );
        assert_eq!(lexicon.tags("singers"), ["Nouns:person", "Agents"]);
    }

    #[test]
    fn compounds_and_unknown_words() {
        let lexicon = Lexicon::from_lists(
            "",
            "",
            "moon moons | nature | 100\nharbor harbors | place | 100\n",
            "",
        );
        assert_eq!(lexicon.tags("moonharbor"), ["Compound"]);
        assert_eq!(lexicon.tags("moonxyz"), ["?"]);
        assert_eq!(lexicon.tags("xyzzy"), ["?"]);
    }

    #[test]
    fn spellings_of_an_ending() {
        assert_eq!(with_ending("cold", "er"), ["colder"]);
        assert!(with_ending("nice", "er").contains(&"nicer".to_string()));
        assert!(with_ending("happy", "er").contains(&"happier".to_string()));
        assert!(with_ending("big", "est").contains(&"biggest".to_string()));
        assert!(!with_ending("play", "er").contains(&"plaier".to_string()));
    }

    #[test]
    fn the_committed_lists_parse_and_know_common_words() {
        let lexicon = Lexicon::committed();
        assert_eq!(class_of(&lexicon.tags("wolf")[0]), "Noun");
        assert_eq!(class_of(&lexicon.tags("wolves")[0]), "Nouns");
        assert_eq!(lexicon.tags("golden")[0], "Adj");
        assert_eq!(lexicon.tags("zzzz"), ["?"]);
    }
}
