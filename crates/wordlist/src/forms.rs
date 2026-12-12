//! The forms of a word: a noun's plural and a verb's third person, past and -ing form.
//!
//! WordNet lists the forms that are not the plain rule (`wolves`, `stopped`, `stopping`, `gave`
//! and `given`) but not which of two is the past (it lists them alphabetically) and not every
//! British spelling difference. So the tool takes its candidates from WordNet and from the
//! spelling rules below, and keeps one that SCOWL knows as a word. The committed lists have
//! every form written out, so core needs none of this.

use crate::rules::{NO_PLURAL, PLURAL_MAX_LEVEL};

/// The simple past of the strong verbs. WordNet gives `gave given` or `took taken` without
/// saying which is which; this table does.
const IRREGULAR_PAST: &[(&str, &str)] = &[
    ("arise", "arose"),
    ("awake", "awoke"),
    ("bear", "bore"),
    ("beat", "beat"),
    ("become", "became"),
    ("beget", "begot"),
    ("begin", "began"),
    ("behold", "beheld"),
    ("bend", "bent"),
    ("bind", "bound"),
    ("bite", "bit"),
    ("bleed", "bled"),
    ("blow", "blew"),
    ("break", "broke"),
    ("breed", "bred"),
    ("bring", "brought"),
    ("build", "built"),
    ("burst", "burst"),
    ("buy", "bought"),
    ("cast", "cast"),
    ("catch", "caught"),
    ("choose", "chose"),
    ("cling", "clung"),
    ("come", "came"),
    ("creep", "crept"),
    ("cut", "cut"),
    ("deal", "dealt"),
    ("dig", "dug"),
    ("do", "did"),
    ("draw", "drew"),
    ("drink", "drank"),
    ("drive", "drove"),
    ("eat", "ate"),
    ("fall", "fell"),
    ("feed", "fed"),
    ("feel", "felt"),
    ("fight", "fought"),
    ("find", "found"),
    ("flee", "fled"),
    ("fling", "flung"),
    ("fly", "flew"),
    ("forbid", "forbade"),
    ("forget", "forgot"),
    ("forgive", "forgave"),
    ("forsake", "forsook"),
    ("freeze", "froze"),
    ("get", "got"),
    ("give", "gave"),
    ("go", "went"),
    ("grind", "ground"),
    ("grow", "grew"),
    ("hang", "hung"),
    ("have", "had"),
    ("hear", "heard"),
    ("hide", "hid"),
    ("hit", "hit"),
    ("hold", "held"),
    ("hurt", "hurt"),
    ("keep", "kept"),
    ("kneel", "knelt"),
    ("know", "knew"),
    ("lay", "laid"),
    ("lead", "led"),
    ("leave", "left"),
    ("lend", "lent"),
    ("let", "let"),
    ("lie", "lay"),
    ("light", "lit"),
    ("lose", "lost"),
    ("make", "made"),
    ("mean", "meant"),
    ("meet", "met"),
    ("pay", "paid"),
    ("put", "put"),
    ("quit", "quit"),
    ("read", "read"),
    ("ride", "rode"),
    ("ring", "rang"),
    ("rise", "rose"),
    ("run", "ran"),
    ("say", "said"),
    ("see", "saw"),
    ("seek", "sought"),
    ("sell", "sold"),
    ("send", "sent"),
    ("set", "set"),
    ("shake", "shook"),
    ("shed", "shed"),
    ("shine", "shone"),
    ("shoot", "shot"),
    ("shrink", "shrank"),
    ("shut", "shut"),
    ("sing", "sang"),
    ("sink", "sank"),
    ("sit", "sat"),
    ("slay", "slew"),
    ("sleep", "slept"),
    ("slide", "slid"),
    ("sling", "slung"),
    ("smite", "smote"),
    ("speak", "spoke"),
    ("speed", "sped"),
    ("spend", "spent"),
    ("spin", "spun"),
    ("spit", "spat"),
    ("split", "split"),
    ("spread", "spread"),
    ("spring", "sprang"),
    ("stand", "stood"),
    ("steal", "stole"),
    ("stick", "stuck"),
    ("sting", "stung"),
    ("stink", "stank"),
    ("stride", "strode"),
    ("strike", "struck"),
    ("string", "strung"),
    ("strive", "strove"),
    ("swear", "swore"),
    ("sweep", "swept"),
    ("swim", "swam"),
    ("swing", "swung"),
    ("take", "took"),
    ("teach", "taught"),
    ("tear", "tore"),
    ("tell", "told"),
    ("think", "thought"),
    ("throw", "threw"),
    ("thrust", "thrust"),
    ("tread", "trod"),
    ("wake", "woke"),
    ("wear", "wore"),
    ("weave", "wove"),
    ("weep", "wept"),
    ("win", "won"),
    ("wind", "wound"),
    ("wring", "wrung"),
    ("write", "wrote"),
];

/// Prefixes that make a verb from a strong one (`overtake`, `forgive`, `withdraw`): the past
/// is the strong verb's with the prefix in front.
const PREFIXES: &[&str] = &[
    "a", "be", "fore", "mis", "out", "over", "re", "under", "up", "with",
];

const VOWELS: &[u8] = b"aeiou";

fn ends_in_consonant_y(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() >= 2 && bytes[bytes.len() - 1] == b'y' && !VOWELS.contains(&bytes[bytes.len() - 2])
}

/// The regular `-s` form: plural of a noun, third person of a verb.
pub fn regular_s(word: &str) -> String {
    if ends_in_consonant_y(word) {
        format!("{}ies", &word[..word.len() - 1])
    } else if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| word.ends_with(e))
    {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

/// The third person singular of a verb. Like [`regular_s`], and `-es` after a consonant and
/// `o` (`goes`, `echoes`).
pub fn third_person(verb: &str) -> String {
    let bytes = verb.as_bytes();
    if verb.ends_with('o') && bytes.len() >= 2 && !VOWELS.contains(&bytes[bytes.len() - 2]) {
        format!("{verb}es")
    } else {
        regular_s(verb)
    }
}

/// The regular past: `-d` after `e`, `-ied` after a consonant and `y`, else `-ed`. Doubled
/// consonants (`stopped`) come from WordNet's own forms.
pub fn regular_past(verb: &str) -> String {
    if verb.ends_with('e') {
        format!("{verb}d")
    } else if ends_in_consonant_y(verb) {
        format!("{}ied", &verb[..verb.len() - 1])
    } else {
        format!("{verb}ed")
    }
}

/// The regular -ing form: `-ying` for `ie`, the `e` dropped (not after `ee`, `oe` or `ye`).
pub fn regular_ing(verb: &str) -> String {
    if let Some(stem) = verb.strip_suffix("ie") {
        format!("{stem}ying")
    } else if verb.ends_with('e') && !["ee", "oe", "ye"].iter().any(|e| verb.ends_with(e)) {
        format!("{}ing", &verb[..verb.len() - 1])
    } else {
        format!("{verb}ing")
    }
}

/// The simple past of a strong verb from the table, with or without a prefix.
fn strong_past(verb: &str) -> Option<String> {
    let find = |v: &str| {
        IRREGULAR_PAST
            .iter()
            .find(|(b, _)| *b == v)
            .map(|(_, p)| *p)
    };
    if let Some(past) = find(verb) {
        return Some(past.to_owned());
    }
    PREFIXES.iter().find_map(|prefix| {
        let rest = verb.strip_prefix(prefix)?;
        (rest.len() >= 3)
            .then(|| find(rest))
            .flatten()
            .map(|past| format!("{prefix}{past}"))
    })
}

/// The plural of a noun: WordNet's irregular form or the `-s` rule, the first that is a word
/// (`exists`). `None` if there is none, or if it is the singular (`sheep`).
/// Nouns whose plural is the singular (`sheep`, `deer`), which SCOWL still lists with a regular
/// `-s` (`swines`, `mooses`): they get no plural and so no place in the lists.
const INVARIANT: &[&str] = &[
    "bison",
    "cod",
    "deer",
    "grouse",
    "moose",
    "salmon",
    "sheep",
    "shrimp",
    "squid",
    "swine",
    "trout",
    "series",
    "species",
    "aircraft",
    "offspring",
    "cattle",
    "tuna",
    "carp",
];

/// Nouns for which WordNet lists a learned plural that nobody writes (`tubae`, `irides`): the
/// regular one wins.
const REGULAR_PLURAL: &[&str] = &["tuba", "iris", "stigma"];

/// A noun whose plural is its singular: one of [`INVARIANT`], or a compound ending in one
/// (`reindeer`).
fn is_invariant(lemma: &str) -> bool {
    INVARIANT.contains(&lemma)
        || ["deer", "sheep", "moose", "swine"]
            .iter()
            .any(|w| lemma.ends_with(w))
}

pub fn noun_plural(
    lemma: &str,
    wordnet_forms: &[String],
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    if is_invariant(lemma) {
        return None;
    }
    let regular = regular_s(lemma);
    // The rule wins when WordNet lists it too (`cactuses` next to `cacti`).
    let mut candidates: Vec<&str> = Vec::new();
    if wordnet_forms.is_empty()
        || REGULAR_PLURAL.contains(&lemma)
        || wordnet_forms.contains(&regular)
    {
        candidates.push(&regular);
    }
    candidates.extend(wordnet_forms.iter().map(String::as_str));
    candidates.push(&regular);
    candidates
        .into_iter()
        .find(|c| *c != lemma && exists(c))
        .map(str::to_owned)
}

/// Whether people write the plural of `lemma`, which SCOWL rates at `level` (`None` if it does
/// not know it): no rarer than [`PLURAL_MAX_LEVEL`], and the noun not one of [`NO_PLURAL`]. A
/// noun without such a plural is written without one (`cosmos`, `livestock`).
pub fn plural_is_used(lemma: &str, level: Option<u8>) -> bool {
    !NO_PLURAL.contains(&lemma) && level.is_some_and(|l| l <= PLURAL_MAX_LEVEL)
}

/// The four forms of a verb, written out: plain, third person, past, -ing. `None` if a form
/// is no word (a British spelling, a typo) or the past is unclear.
pub fn verb_forms(
    lemma: &str,
    wordnet_forms: &[String],
    exists: impl Fn(&str) -> bool,
) -> Option<[String; 4]> {
    let third = third_person(lemma);
    let ing = wordnet_forms
        .iter()
        .find(|f| f.ends_with("ing") && exists(f))
        .cloned()
        .unwrap_or_else(|| regular_ing(lemma));
    // Forms WordNet lists that are neither the -ing form nor the third person.
    let others: Vec<&String> = wordnet_forms
        .iter()
        .filter(|f| !f.ends_with("ing") && **f != third)
        .collect();
    let regular = regular_past(lemma);
    let past = match strong_past(lemma) {
        Some(past) => past,
        None => match others[..] {
            [] => regular,
            // A participle only (`shown`, `sewn`): the past is regular.
            [form] if form.ends_with('n') => regular,
            // `dreamt`, `burnt` next to `dreamed`, `burned`: the American spelling.
            [form] if form.ends_with('t') && exists(&regular) => regular,
            // `hung`, `stopped`, `carried`.
            [form] if exists(form) => form.clone(),
            [_] => regular,
            // Two forms and no table entry: which one is the past is unknown.
            _ => return None,
        },
    };
    let forms = [lemma.to_owned(), third, past, ing];
    forms.iter().all(|f| exists(f)).then_some(forms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: &str) -> bool {
        true
    }

    fn forms(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_plural_rarer_than_the_level_or_on_the_list_is_not_used() {
        // SCOWL levels: 35 `lanterns`, 40 `painters`, 50 `aardvarks`, 80 `furnitures`.
        assert!(plural_is_used("lantern", Some(35)));
        assert!(plural_is_used("painter", Some(40)));
        assert!(!plural_is_used("aardvark", Some(50)));
        assert!(!plural_is_used("furniture", Some(80)));
        assert!(!plural_is_used("lantern", None), "SCOWL does not know it");
        // Common in SCOWL (level 35), and nobody writes them.
        assert!(!plural_is_used("cosmos", Some(35)));
        assert!(!plural_is_used("countryside", Some(35)));
    }

    #[test]
    fn plurals_follow_the_spelling_rules() {
        let plural = |word: &str| noun_plural(word, &[], all).unwrap();
        assert_eq!(plural("wolf"), "wolfs", "irregular ones come from WordNet");
        assert_eq!(plural("lantern"), "lanterns");
        assert_eq!(plural("fox"), "foxes");
        assert_eq!(plural("church"), "churches");
        assert_eq!(plural("lash"), "lashes");
        assert_eq!(plural("buzz"), "buzzes");
        assert_eq!(plural("lady"), "ladies");
        assert_eq!(plural("day"), "days");
    }

    #[test]
    fn nouns_with_the_plural_of_the_singular_get_none() {
        // SCOWL knows `swines` and `mooses`, but they are no plurals.
        for word in ["swine", "deer", "moose", "sheep", "reindeer", "salmon"] {
            assert_eq!(noun_plural(word, &[], all), None, "{word}");
        }
        assert!(noun_plural("wolf", &forms(&["wolves"]), all).is_some());
        assert_eq!(
            noun_plural("tuba", &forms(&["tubae"]), all).as_deref(),
            Some("tubas")
        );
    }

    #[test]
    fn plurals_prefer_wordnet_irregulars_and_known_words() {
        assert_eq!(
            noun_plural("wolf", &forms(&["wolves"]), all).as_deref(),
            Some("wolves")
        );
        assert_eq!(
            noun_plural("cactus", &forms(&["cacti", "cactuses"]), all).as_deref(),
            Some("cactuses"),
            "the rule wins when WordNet lists it"
        );
        // A form SCOWL does not know is skipped for the next candidate.
        assert_eq!(
            noun_plural("fish", &forms(&["fishes"]), |w| w != "fishes"),
            None,
            "no candidate is a word"
        );
        assert_eq!(
            noun_plural("sheep", &forms(&["sheep"]), |w| w != "sheeps"),
            None,
            "the plural is the singular"
        );
    }

    #[test]
    fn verb_forms_are_written_out() {
        let verb = |word: &str, given: &[&str]| verb_forms(word, &forms(given), all);
        let sleep = verb("sleep", &[]).unwrap();
        assert_eq!(sleep, ["sleep", "sleeps", "slept", "sleeping"]);
        assert_eq!(
            verb("dance", &[]).unwrap(),
            ["dance", "dances", "danced", "dancing"]
        );
        assert_eq!(
            verb("carry", &["carried"]).unwrap(),
            ["carry", "carries", "carried", "carrying"]
        );
        assert_eq!(
            verb("stop", &["stopped", "stopping"]).unwrap(),
            ["stop", "stops", "stopped", "stopping"]
        );
        assert_eq!(
            verb("give", &["gave", "given"]).unwrap(),
            ["give", "gives", "gave", "giving"],
            "the table says gave is the past, not given"
        );
        assert_eq!(
            verb("lie", &["lain", "lay", "lying"]).unwrap(),
            ["lie", "lies", "lay", "lying"]
        );
        assert_eq!(
            verb("show", &["shown"]).unwrap(),
            ["show", "shows", "showed", "showing"],
            "a lone participle is not the past"
        );
        assert_eq!(
            verb("overtake", &["overtaken", "overtook"]).unwrap()[2],
            "overtook",
            "a strong verb with a prefix"
        );
        assert_eq!(verb("go", &["gone", "went"]).unwrap()[1], "goes");
        assert_eq!(verb("die", &[]).unwrap()[3], "dying");
        assert_eq!(verb("see", &["saw", "seen"]).unwrap()[3], "seeing");
        assert_eq!(verb("dye", &[]).unwrap()[3], "dyeing");
        assert_eq!(
            verb("blorp", &["blorpt", "blorpn"]),
            None,
            "two unknown forms"
        );
    }

    #[test]
    fn a_form_that_is_no_word_drops_the_verb() {
        let known = |w: &str| w != "travelled";
        // The British double l is no word; the rule's spelling is.
        let forms = verb_forms("travel", &forms(&["travelled", "travelling"]), |w| {
            known(w) && w != "travelling"
        });
        assert_eq!(
            forms.unwrap(),
            ["travel", "travels", "traveled", "traveling"]
        );
        assert_eq!(verb_forms("flarb", &[], |w| w != "flarbs"), None);
    }

    #[test]
    fn american_spelling_beats_the_t_forms() {
        assert_eq!(
            verb_forms("dream", &forms(&["dreamt"]), all).unwrap()[2],
            "dreamed"
        );
        assert_eq!(
            verb_forms("dream", &forms(&["dreamt"]), |w| w != "dreamed").unwrap()[2],
            "dreamt"
        );
    }
}
