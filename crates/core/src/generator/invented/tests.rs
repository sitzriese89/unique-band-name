use std::collections::HashSet;

use proptest::prelude::*;

use super::safety::{
    BLOCKLIST_TXT, FRAGMENTS_TXT, REAL_TXT, entries, has_fragment, is_blocked, is_real,
};
use super::sound::{
    ENDINGS, FIRST_PAIRS, INNER_PAIRS, LENGTH, VOWEL_PAIRS, is_sound, is_sound_start,
};
use super::*;
use crate::generator::{GenerateOptions, IdeaId, generate_list, group_words, refused_words};

fn assert_sound(words: &[&str]) {
    for word in words {
        assert!(is_sound(word), "{word} is refused");
    }
}

fn assert_unsound(words: &[&str]) {
    for word in words {
        assert!(!is_sound(word), "{word} passes");
    }
}

// One test per sound rule. Each refused word breaks that rule only.

#[test]
fn a_word_has_five_to_eight_letters() {
    assert_sound(&["tiama", "tiamaran"]);
    assert_unsound(&["tiam", "tiamarana"]);
    // The walk stops at the bound, so it can't go round the model for ever.
    assert!(!is_sound_start("tiamarana"));
}

#[test]
fn no_three_consonants_in_a_row() {
    assert_sound(&["arkan"]);
    assert_unsound(&["arktan", "anthros"]);
}

#[test]
fn no_three_vowels_in_a_row() {
    assert_sound(&["moiran"]);
    assert_unsound(&["moiaran", "karaia"]);
}

#[test]
fn only_listed_vowel_pairs() {
    assert_sound(&["kaira", "keiron"]);
    assert_unsound(&["maaton", "kiira", "keeron", "duuman", "taoran"]);
}

#[test]
fn a_word_starts_as_a_speaker_can_say_it() {
    assert_sound(&["thanar", "kraton", "rhemis", "yamar", "nyxar"]);
    assert_unsound(&["tnaran", "mnemos", "ptaron", "xanor", "qaran"]);
    // `y` before a consonant would be the first vowel: `Ymiat`.
    assert_unsound(&["ymiat"]);
}

#[test]
fn only_listed_consonant_pairs_inside_a_word() {
    assert_sound(&["namtar", "irkal", "eshan"]);
    assert_unsound(&["balduadb", "balduad", "utnaman", "agnan", "atbar", "admar"]);
    for pair in ["db", "tn", "gn"] {
        assert!(!INNER_PAIRS.contains(&pair), "{pair}");
    }
}

#[test]
fn only_listed_endings() {
    assert_sound(&["moirak", "moiral", "moirash"]);
    assert_unsound(&["moirab", "moirag", "moirav", "moirach", "moirard"]);
}

#[test]
fn no_word_ends_in_che_or_she() {
    // Is the last `e` spoken? The reader can't tell.
    assert_unsound(&["tialoche", "shareshe"]);
    assert_sound(&["moirathe", "moiraphe", "chenal", "shenor"]);
}

#[test]
fn nothing_is_said_twice_in_a_row() {
    assert_sound(&["mummu", "lilan"]);
    assert_unsound(&["nanara", "apopo", "heshesh"]);
}

#[test]
fn the_rule_lists_are_two_letters_of_their_kind() {
    let vowel = |c: char| "aeiouy".contains(c);
    for pair in VOWEL_PAIRS {
        assert!(pair.len() == 2 && pair.chars().all(vowel), "{pair}");
    }
    for pair in INNER_PAIRS.iter().chain(&FIRST_PAIRS) {
        assert!(pair.len() == 2 && !pair.chars().any(vowel), "{pair}");
    }
    // A consonant at the end follows a vowel.
    for ending in ENDINGS {
        let stem = ending.strip_suffix("sh").or(ending.strip_suffix("th"));
        let stem = stem.unwrap_or(&ending[..ending.len() - 1]);
        assert!(
            stem.chars().all(vowel) && (ending.len() > 1 || vowel(ending.chars().next().unwrap())),
            "{ending}"
        );
    }
}

// Newness.

#[test]
fn a_listed_word_is_not_new() {
    let lexicon = lexicon();
    let plural = lexicon.nouns.iter().find_map(|n| n.plural).unwrap();
    let past = lexicon.verbs[0].past;
    let adjective = lexicon.adjectives[0];
    let adverb = lexicon.adverbs[0];
    for word in [lexicon.nouns[0].singular, plural, past, adjective, adverb] {
        assert!(!is_new(word), "{word}");
    }
}

#[test]
fn a_source_name_and_a_word_one_letter_from_it_are_not_new() {
    for word in [
        "namtar", "namtor", "namta", "namtars", "anmtar", "namtra", "erebas",
    ] {
        assert!(!is_new(word), "{word}");
    }
    assert!(is_new("namtoran"));
}

#[test]
fn a_piece_of_a_source_name_is_not_new() {
    assert!(!is_new("ersephon"), "persephone");
    assert!(!is_new("gilgam"), "gilgamesh");
}

#[test]
fn a_word_with_a_whole_source_name_of_five_letters_in_it_is_not_new() {
    for word in ["khonsusa", "anzurvan", "yamasura"] {
        assert!(!is_new(word), "{word}");
    }
    // Shorter names occur by chance in harmless words: `hel`, `yam`, `nabu`.
    for word in ["helvaran", "yamorin", "nabutor"] {
        assert!(is_new(word), "{word}");
    }
}

#[test]
fn one_letter_means_one_added_left_out_replaced_or_swapped() {
    for (a, b) in [
        ("karon", "karon"),
        ("karon", "karun"),
        ("karon", "xaron"),
        ("karon", "karox"),
        ("karon", "aron"),
        ("karon", "karons"),
        ("karon", "akron"),
    ] {
        assert!(within_one_letter(a, b), "{a} {b}");
        assert!(within_one_letter(b, a), "{b} {a}");
    }
    for (a, b) in [
        ("karon", "karuk"),
        ("karon", "kar"),
        ("karon", "nrako"),
        ("karon", "oakrn"),
    ] {
        assert!(!within_one_letter(a, b), "{a} {b}");
    }
}

// Safety.

#[test]
fn a_blocked_word_is_refused_whole() {
    // Words of the blocklist with no fragment in them: refused as a whole only. "Heimat" was made
    // at seed 464 and is no refused word: a band may have it in its name (ADR-61).
    for word in ["front", "bunker", "heimat"] {
        assert!(is_blocked(word), "{word}");
        assert!(!has_fragment(word), "{word}");
    }
    // A part of speech on the entry does not let the word through.
    let tagged = entries(BLOCKLIST_TXT)
        .find_map(|line| line.split_once(':'))
        .unwrap()
        .1;
    assert!(is_blocked(tagged), "{tagged}");
    assert!(!is_blocked("frontan"));
}

#[test]
fn a_blocked_word_inside_is_refused() {
    for word in [
        "ashitan", "zorcunt", "niggara", "penisar", "azinazi", "torapen", "reshamas",
    ] {
        assert!(is_blocked(word), "{word}");
    }
}

#[test]
fn a_blocked_word_is_refused_by_ear() {
    for word in ["kuntar", "ashyta", "aphukan", "kumaran", "zorkok"] {
        assert!(is_blocked(word), "{word}");
    }
    // Soft `c` and `ch` are not `k`.
    for word in ["kadice", "kochan"] {
        assert!(!is_blocked(word), "{word}");
    }
}

/// The slurs and profanity of the tool's blocklist are caught inside a word, so a word added
/// there is not forgotten here. These are not: mild insults and words about clothes and the
/// body that no band is embarrassed by inside another word.
#[test]
fn the_slurs_and_profanity_of_the_blocklist_are_caught_inside_a_word() {
    const MILD: &str = "albino ape bigot blockhead boor brat broad buffoon cad cretin crybaby \
        cur dolt dummy dunce dwarf fatso fatty floozy fool goon hag hick hillbilly imbecile jerk \
        jilt loony mistress monkey nitwit oaf parasite redneck ruffian scab screw shrimp sissy \
        skunk slob snitch spade spinster spook stud tart tramp trollop twit undesirable vermin \
        wanton weirdo wimp zany bloody bra lingerie loincloth negligee pantie";
    let mild: HashSet<&str> = MILD.split_whitespace().collect();
    let mut inside = false;
    let mut checked = 0;
    for line in BLOCKLIST_TXT.lines().map(str::trim) {
        if line.starts_with('#') {
            inside = line.starts_with("# Slurs") || line.starts_with("# Profanity");
            continue;
        }
        let word = line.split_once(':').map_or(line, |(_, word)| word);
        if inside && !word.is_empty() && !mild.contains(word) {
            assert!(has_fragment(word), "{word}: add it to fragments.txt");
            checked += 1;
        }
    }
    assert!(checked > 40, "{checked} words checked");
}

#[test]
fn a_fragment_is_one_lowercase_word() {
    let mut seen = HashSet::new();
    for fragment in entries(FRAGMENTS_TXT) {
        assert!(
            fragment.bytes().all(|b| b.is_ascii_lowercase()),
            "{fragment}"
        );
        assert!(seen.insert(fragment), "{fragment} twice");
    }
}

// The words of many seeds, checked with code of their own.

/// Every form of the four word lists, read from the files.
fn forms_in_the_files() -> HashSet<&'static str> {
    [
        include_str!("../../../words/adjectives.txt"),
        include_str!("../../../words/adverbs.txt"),
        include_str!("../../../words/nouns.txt"),
        include_str!("../../../words/verbs.txt"),
    ]
    .into_iter()
    .flat_map(entries)
    .flat_map(|line| line.split('|').next().unwrap().split_whitespace())
    .collect()
}

/// Letters added, left out, replaced or swapped to get from `a` to `b` (optimal string
/// alignment), by the full table.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut table = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            table[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let replaced = table[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let mut best = replaced.min(table[i - 1][j] + 1).min(table[i][j - 1] + 1);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(table[i - 2][j - 2] + 1);
                }
                best
            };
        }
    }
    table[a.len()][b.len()]
}

/// The sound rules, read letter by letter from the lists of `sound`.
fn check_sound(word: &str) {
    assert!(LENGTH.contains(&word.len()), "{word}: length");
    let chars: Vec<char> = word.chars().collect();
    let vowel: Vec<bool> = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| "aeiou".contains(c) || (c == 'y' && (i > 0 || !"aeiou".contains(chars[1]))))
        .collect();
    let mut run = 1;
    for i in 1..chars.len() {
        run = if vowel[i] == vowel[i - 1] { run + 1 } else { 1 };
        assert!(run < 3, "{word}: three in a row");
        let pair = &word[i - 1..=i];
        match (vowel[i - 1], vowel[i]) {
            (true, true) => assert!(VOWEL_PAIRS.contains(&pair), "{word}: {pair}"),
            (false, false) if i == 1 => assert!(FIRST_PAIRS.contains(&pair), "{word}: {pair}"),
            (false, false) => assert!(INNER_PAIRS.contains(&pair), "{word}: {pair}"),
            _ => {}
        }
    }
    for hard in ["db", "tn", "gn", "bd", "dg", "tb", "pk", "gm", "q"] {
        assert!(!word.contains(hard), "{word}: {hard}");
    }
    assert!(!(chars[0] == 'y' && vowel[0]), "{word}: starts with a y");
    for start in 0..chars.len() {
        for length in [2, 3] {
            let twice = chars.get(start..start + 2 * length);
            assert!(
                twice.is_none_or(|t| t[..length] != t[length..]),
                "{word}: stutter"
            );
        }
    }
    assert!(ENDINGS.iter().any(|e| word.ends_with(e)), "{word}: ending");
    assert!(
        !word.ends_with("che") && !word.ends_with("she"),
        "{word}: a last e that may be silent"
    );
}

fn check_word(
    word: &str,
    listed: &HashSet<&str>,
    names: &[&str],
    blocked: &HashSet<&str>,
    fragments: &[&str],
) {
    check_sound(word);
    assert!(!listed.contains(word), "{word} is listed");
    for name in names {
        assert!(distance(word, name) > 1, "{word} is close to {name}");
        assert!(!name.contains(word), "{word} is a piece of {name}");
        assert!(name.len() < 5 || !word.contains(name), "{word} has {name}");
    }
    assert!(!blocked.contains(word), "{word} is blocked");
    for fragment in fragments {
        assert!(!word.contains(fragment), "{word} has {fragment} inside");
    }
}

fn check_words(words: impl IntoIterator<Item = String>) {
    let listed = forms_in_the_files();
    assert!(listed.len() > 5_000);
    let names: Vec<&str> = entries(NAMES_TXT).collect();
    let blocked: HashSet<&str> = entries(BLOCKLIST_TXT)
        .map(|line| line.rsplit(':').next().unwrap())
        .collect();
    let fragments: Vec<&str> = entries(FRAGMENTS_TXT).collect();
    for word in words {
        let mut letters = word.chars();
        assert!(letters.next().unwrap().is_ascii_uppercase(), "{word}");
        assert!(letters.all(|c| c.is_ascii_lowercase()), "{word}");
        check_word(
            &word.to_ascii_lowercase(),
            &listed,
            &names,
            &blocked,
            &fragments,
        );
    }
}

#[test]
fn ten_thousand_seeds_give_no_bad_word_and_many_different_ones() {
    let words: Vec<InventedWord> = (0..10_000).map(invented_word).collect();
    let distinct: HashSet<&str> = words.iter().map(|w| w.word.as_str()).collect();
    assert!(distinct.len() >= 5_000, "{} distinct words", distinct.len());
    // Far from the bound, so no seed takes a spare.
    let most = words.iter().map(|w| w.attempts).max().unwrap();
    assert!(most < MAX_ATTEMPTS / 10, "{most} walks");
    check_words(distinct.into_iter().map(str::to_owned));
}

#[test]
fn a_seed_always_gives_the_same_word() {
    for seed in [0, 1, 2, u64::MAX] {
        assert_eq!(invented_word(seed), invented_word(seed));
    }
    // Pinned: they change only with the names, the rules or the lists.
    let words: Vec<String> = (0..3).map(|seed| invented_word(seed).word).collect();
    assert_eq!(words, ["Moitu", "Naronsu", "Sesurte"]);
}

#[test]
fn a_seed_with_no_word_in_the_bound_takes_a_spare_that_keeps_every_rule() {
    for seed in 0..100 {
        let spare = make(seed, 0);
        assert!(SPARES.contains(&spare.word.to_ascii_lowercase().as_str()));
    }
    check_words(SPARES.map(title));
    for spare in SPARES {
        assert!(
            is_sound(spare) && is_new(spare) && !is_blocked(spare) && !is_real(spare),
            "{spare}"
        );
    }
}

#[test]
fn every_source_name_is_lowercase_letters_and_listed_once() {
    let mut seen = HashSet::new();
    for name in entries(NAMES_TXT) {
        assert!(name.bytes().all(|b| b.is_ascii_lowercase()), "{name}");
        assert!(seen.insert(name), "{name} twice");
    }
    assert!(seen.len() >= 170);
}

proptest! {
    #[test]
    fn any_seed_gives_a_good_word(seed: u64) {
        check_words([invented_word(seed).word]);
    }

    #[test]
    fn within_one_letter_is_a_distance_of_at_most_one(a in "[abc]{0,6}", b in "[abc]{0,6}") {
        prop_assert_eq!(within_one_letter(&a, &b), distance(&a, &b) <= 1);
    }
}

// The words of groups.txt and refused.txt (ADR-62).

/// Every word of the two files and its plural.
fn group_and_refused_words() -> HashSet<String> {
    group_words()
        .chain(refused_words())
        .flat_map(|word| [word.to_owned(), format!("{word}s"), format!("{word}es")])
        .collect()
}

#[test]
fn no_seed_gives_a_word_of_the_group_or_refused_lists() {
    let listed = group_and_refused_words();
    assert!(listed.contains("irish") && listed.contains("amishes"));
    let listed_word = |word: &str| listed.contains(&word.to_ascii_lowercase());
    for seed in 0..30_000 {
        let word = invented_word(seed).word;
        assert!(!listed_word(&word), "seed {seed}: {word}");
    }
    // A list draws its invented words with seeds of its own.
    for seed in 0..20 {
        let options = GenerateOptions {
            seed,
            idea: Some(IdeaId::parse("invented-word").unwrap()),
            ..GenerateOptions::default()
        };
        for name in generate_list(&options, 100).unwrap() {
            let word = name.name().as_str();
            assert!(!listed_word(word), "list of seed {seed}: {word}");
        }
    }
}

#[test]
fn a_word_of_the_group_or_refused_lists_and_its_plural_are_blocked() {
    for word in [
        "irish", "irishes", "amish", "danish", "balochi", "balochis", "goebbels", "shoahs",
    ] {
        assert!(is_blocked(word), "{word}");
        assert!(!has_fragment(word), "{word}: blocked for another reason");
    }
    // Only a plural is read back to its singular: "illegal" is not on the list, "illegals" is.
    assert!(!is_blocked("illegal"));
}

// Real words and names (ADR-62).

#[test]
fn no_seed_gives_a_real_word_or_name() {
    let real: HashSet<&str> = entries(REAL_TXT).collect();
    // Words the walk gave before, by level of SCOWL: 10, 35, 50 (a word and a name) and 70.
    for word in ["legal", "prone", "pales", "humus", "nathan", "nepos"] {
        assert!(real.contains(word) && is_real(word), "{word}");
    }
    for seed in 0..30_000 {
        let word = invented_word(seed).word;
        assert!(
            !real.contains(word.to_ascii_lowercase().as_str()),
            "seed {seed}: {word}"
        );
    }
}

#[test]
fn every_walk_gives_a_possible_word_or_one_near_a_source_name() {
    let possible = possible_invented_words();
    assert!(possible.is_sorted_by(|a, b| a < b));
    let mut walked = 0;
    for seed in 0..20_000 {
        let Some(word) = walk(&mut SplitMix64(seed)) else {
            continue;
        };
        walked += 1;
        assert_eq!(
            possible.binary_search(&word).is_ok(),
            !is_near_a_name(&word),
            "{word}"
        );
    }
    assert!(walked > 10_000, "{walked} walks gave a word");
}

/// `words/real.txt` holds only words a walk can give, so it has to be made again when the names
/// or the rules change what that is.
#[test]
fn the_list_of_real_words_is_not_out_of_date() {
    let possible = possible_invented_words();
    let stamp = format!("# {}", invented_stamp(&possible));
    assert!(
        REAL_TXT.lines().any(|line| line == stamp),
        "words/real.txt is out of date: make it again with `cargo run -p wordlist` \
         (crates/wordlist/README.md). Expected the line {stamp:?}"
    );
    for word in entries(REAL_TXT) {
        assert!(
            possible.binary_search_by(|p| p.as_str().cmp(word)).is_ok(),
            "{word} is no possible word"
        );
    }
}

#[test]
fn the_stamp_changes_with_the_words() {
    let words = |list: &[&str]| list.iter().map(|&w| w.to_owned()).collect::<Vec<_>>();
    let stamp = |list: &[&str]| invented_stamp(&words(list));
    assert_ne!(stamp(&["karon"]), stamp(&["karun"]));
    assert_ne!(stamp(&["ab", "c"]), stamp(&["a", "bc"]));
    // FNV-1a, the same on every machine and every Rust release.
    assert_eq!(stamp(&[]), "0 possible words, fingerprint cbf29ce484222325");
}
