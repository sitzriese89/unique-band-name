//! The pattern table: parsed from `patterns.txt`, which is compiled in like the word lists
//! (SPEC §6.5, ADR-36).
//!
//! The parser is pure: text in, patterns out, no IO. The table is parsed once, together with
//! the word lists, and the share each pattern is drawn with is computed from the size of its
//! pool of names ([`pool_size`], [`drawn_weight`]).

use std::sync::OnceLock;

use super::{
    ANY_KIND, BAND, DESCRIBED, Form, HEAD, KIND_NAMES, Lexicon, MODIFIER, PRONOUNS, SEEN, SENSORY,
    Slot, Tags, USE_NAMES, compound_first, compound_second, joins_well, lexicon,
};

/// The patterns, one per line: `id | label | example | weight | group | slots`.
pub(super) const PATTERNS_TXT: &str = include_str!("../../patterns.txt");

/// What a pattern is: a noun phrase or a clause. The file lists phrases first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    /// A noun phrase or an idiom: `Iron Wolves`, `Cold as Iron`, `Seven Lanterns`.
    Phrase,
    /// A name that reads as a clause: `While They Melt`, `The Harbor Is Quiet`.
    Sentence,
}

pub(super) struct Pattern {
    /// Stable, short and kebab-case: part of the API and of page URLs (ADR-32).
    pub(super) id: &'static str,
    /// Short English UI text.
    pub(super) label: &'static str,
    /// A name of this shape.
    pub(super) example: &'static str,
    /// The share of the patterns, out of 100 over all: what the file says.
    pub(super) weight: usize,
    /// Read by the tests; the complexity setting (M8.6) will choose by it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) group: Group,
    pub(super) slots: &'static [Slot],
    /// The difficulty limit of each slot, parallel to `slots`: at most this many syllables for the
    /// word drawn there (ADR-37). `None` for no limit.
    pub(super) limits: &'static [Option<usize>],
    /// An estimate of how many names the pattern can make ([`pool_size`]); set once the word
    /// lists are parsed.
    pub(super) pool: f64,
    /// The weight the pattern is drawn with: `weight` scaled by the pool ([`drawn_weight`]).
    pub(super) drawn: usize,
}

/// The pattern table, parsed once. A bad line is a bug in the compiled-in file: the tests
/// parse it too, so it is caught before it ships.
pub(super) fn table() -> &'static [Pattern] {
    static TABLE: OnceLock<Vec<Pattern>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut patterns =
            parse_table(PATTERNS_TXT).unwrap_or_else(|e| panic!("patterns.txt: {e}"));
        let lexicon = lexicon();
        for pattern in &mut patterns {
            pattern.pool = pool_size(pattern.slots, lexicon);
            pattern.drawn = drawn_weight(pattern.weight, pattern.pool);
        }
        patterns
    })
}

/// A pool of at least this many names counts in full. Below it, the weight a pattern is drawn
/// with falls with the square root of its pool (ADR-36).
pub(super) const FULL_POOL: f64 = 10_000.0;

/// What a unit of `weight` is worth when drawing, so that the factor stays an integer ratio.
const DRAW_SCALE: f64 = 1000.0;

/// The weight a pattern with this `weight` and `pool` is drawn with, in thousandths:
/// `weight × min(1, √(pool / FULL_POOL))`, never below 1. A pattern of a small pool (`As I Lay
/// …`, `Children of the …`) is drawn less, as it would repeat sooner; a pattern of 10,000
/// names or more keeps its weight.
pub(super) fn drawn_weight(weight: usize, pool: f64) -> usize {
    let factor = (pool / FULL_POOL).sqrt().min(1.0);
    ((weight as f64 * DRAW_SCALE * factor).round() as usize).max(1)
}

/// An estimate of how many different names a pattern can make: the product of the number of
/// words each slot can take. It ignores the rules that tie slots together (an adjective that
/// fits its noun, no word twice), so it is an upper bound, which is enough for weighing
/// patterns against each other. A compound counts every pair of first and second noun.
pub(super) fn pool_size(slots: &[Slot], lexicon: &Lexicon) -> f64 {
    slots
        .iter()
        .map(|slot| slot_pool(*slot, lexicon) as f64)
        .product()
}

/// How many words a slot can take.
fn slot_pool(slot: Slot, lexicon: &Lexicon) -> usize {
    use Slot::*;
    let nouns = || lexicon.nouns.iter();
    match slot {
        Fixed(_) | Article => 1,
        Choice(words) => words.len(),
        Adjective | AdjectiveComma => lexicon.adjectives.len(),
        Sensory => lexicon
            .adjectives
            .iter()
            .filter(|a| a.classes.intersects(SENSORY))
            .count(),
        Adverb => lexicon.adverbs.len(),
        Noun(_) | Mass(_) | One(_) | Possessive(_) | Among(_) | Nouns(_) => {
            nouns().filter(|noun| slot.takes(noun)).count()
        }
        Compound => {
            let firsts = nouns().filter(|n| compound_first(n)).collect::<Vec<_>>();
            let seconds = nouns().filter(|n| compound_second(n)).collect::<Vec<_>>();
            firsts
                .iter()
                .map(|first| {
                    seconds
                        .iter()
                        .filter(|second| joins_well(first.singular, second.singular))
                        .count()
                })
                .sum()
        }
        Verb(..) => lexicon.verbs.iter().filter(|v| slot.takes_verb(v)).count(),
        Subject => PRONOUNS.len(),
    }
}

/// Parses the whole file: every line, every id once. The error names the line.
pub(super) fn parse_table(text: &'static str) -> Result<Vec<Pattern>, String> {
    let mut patterns: Vec<Pattern> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let pattern = parse_pattern(line).map_err(|e| format!("line {}: {e}", number + 1))?;
        if patterns.iter().any(|p| p.id == pattern.id) {
            return Err(format!(
                "line {}: the id {:?} twice",
                number + 1,
                pattern.id
            ));
        }
        patterns.push(pattern);
    }
    if patterns.is_empty() {
        return Err("no patterns".into());
    }
    Ok(patterns)
}

/// One line: `id | label | example | weight | group | slots`. Its pool is not known yet.
pub(super) fn parse_pattern(line: &'static str) -> Result<Pattern, String> {
    let [id, label, example, weight, group, slots] = super::fields(line)[..] else {
        return Err("expected `id | label | example | weight | group | slots`".into());
    };
    check_id(id)?;
    if label.is_empty() || example.is_empty() {
        return Err("the label and the example cannot be empty".into());
    }
    let weight: usize = weight
        .parse()
        .map_err(|_| format!("the weight {weight:?} is not a number"))?;
    if weight == 0 {
        return Err("the weight is at least 1".into());
    }
    let group = match group {
        "phrase" => Group::Phrase,
        "sentence" => Group::Sentence,
        other => return Err(format!("unknown group {other:?} (phrase or sentence)")),
    };
    let (slots, limits): (Vec<Slot>, Vec<Option<usize>>) = slots
        .split_whitespace()
        .map(parse_slot)
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    if slots.is_empty() {
        return Err("a pattern needs at least one slot".into());
    }
    Ok(Pattern {
        id,
        label,
        example,
        weight,
        group,
        // Slots live as long as the table, which lives as long as the program.
        slots: Box::leak(slots.into_boxed_slice()),
        limits: Box::leak(limits.into_boxed_slice()),
        pool: 0.0,
        drawn: 0,
    })
}

/// Lowercase letters and digits in groups separated by single hyphens.
fn check_id(id: &str) -> Result<(), String> {
    let ok = !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    if ok {
        Ok(())
    } else {
        Err(format!("the id {id:?} is not lowercase kebab-case"))
    }
}

/// One slot, as the file spells it (see the top of `patterns.txt`).
fn parse_slot(token: &'static str) -> Result<(Slot, Option<usize>), String> {
    if let Some(list) = token.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        return Ok((Slot::Choice(word_list(list, token)?), None));
    }
    if let Some(list) = token.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return Ok((Slot::Among(word_list(list, token)?), None));
    }
    let Some(rest) = token.strip_prefix('<') else {
        return Ok((fixed_word(token).map(Slot::Fixed)?, None));
    };
    let (body, suffix) = rest
        .split_once('>')
        .ok_or_else(|| format!("{token:?} has no closing `>`"))?;
    let (name, args) = match body.split_once(':') {
        Some((name, args)) => (name, Some(args)),
        None => (body, None),
    };
    let (args, limit) = take_limit(args).map_err(|e| format!("{token:?}: {e}"))?;
    let args = args.as_deref();
    let no_args = |slot: Slot| match args {
        None => Ok(slot),
        Some(_) => Err(format!("{token:?}: <{name}> takes no arguments")),
    };
    let kinds = || -> Result<Tags, String> {
        parse_kinds(args.ok_or_else(|| format!("{token:?}: <{name}> needs kinds"))?)
            .map_err(|e| format!("{token:?}: {e}"))
    };
    let slot = match name {
        "Adjective" if suffix == "," => no_args(Slot::AdjectiveComma)?,
        "Adjective" => no_args(Slot::Adjective)?,
        "Sensory" => no_args(Slot::Sensory)?,
        "Adverb" => no_args(Slot::Adverb)?,
        "Pronoun" => no_args(Slot::Subject)?,
        "Article" => no_args(Slot::Article)?,
        "Compound" => no_args(Slot::Compound)?,
        "Noun" => Slot::Noun(kinds()?),
        "Nouns" => Slot::Nouns(kinds()?),
        "Mass" => Slot::Mass(kinds()?),
        "One" if suffix == "'s" => Slot::Possessive(kinds()?),
        "One" => Slot::One(kinds()?),
        "Verb" => parse_verb_slot(args, token)?,
        _ => return Err(format!("{token:?}: unknown slot <{name}>")),
    };
    if limit.is_some() && matches!(slot, Slot::Subject | Slot::Article | Slot::Compound) {
        return Err(format!("{token:?}: <{name}> takes no difficulty limit"));
    }
    // What a slot writes after its word: only these two exist.
    let allowed = match slot {
        Slot::AdjectiveComma => ",",
        Slot::Possessive(_) => "'s",
        _ => "",
    };
    if suffix != allowed {
        return Err(format!(
            "{token:?}: <{name}> cannot be followed by {suffix:?} (only `<Adjective>,` and `<One:kinds>'s`)"
        ));
    }
    Ok((slot, limit))
}

/// Takes a difficulty limit, `max<N>`, out of a slot's arguments (`any,max3`, `max2`): at most N
/// syllables for the word the slot draws (ADR-37). Returns the other arguments, `None` when
/// there are none, and the limit.
fn take_limit(args: Option<&str>) -> Result<(Option<String>, Option<usize>), String> {
    let Some(args) = args else {
        return Ok((None, None));
    };
    let mut limit = None;
    let mut rest = Vec::new();
    for item in args.split(',') {
        match item.strip_prefix("max") {
            Some(count) => {
                let count: usize = count
                    .parse()
                    .ok()
                    .filter(|count| (1..=9).contains(count))
                    .ok_or_else(|| format!("{item:?} is not a limit (max1 to max9 syllables)"))?;
                if limit.replace(count).is_some() {
                    return Err("a slot has one difficulty limit".into());
                }
            }
            None => rest.push(item),
        }
    }
    let rest = rest.join(",");
    Ok(((!rest.is_empty()).then_some(rest), limit))
}

/// `form,use[,use]`: `base,transitive`, `present,intransitive`.
fn parse_verb_slot(args: Option<&str>, token: &str) -> Result<Slot, String> {
    let args = args.ok_or_else(|| format!("{token:?}: <Verb> needs a form and a use"))?;
    let (form, uses) = args
        .split_once(',')
        .ok_or_else(|| format!("{token:?}: <Verb> needs a form and a use"))?;
    let form = match form {
        "base" => Form::Base,
        "present" => Form::Present,
        "past" => Form::Past,
        "ing" => Form::Ing,
        other => {
            return Err(format!(
                "{token:?}: unknown verb form {other:?} (base, present, past or ing)"
            ));
        }
    };
    let uses =
        Tags::parse(&uses.replace(',', " "), &USE_NAMES).map_err(|e| format!("{token:?}: {e}"))?;
    if uses == Tags::default() {
        return Err(format!("{token:?}: <Verb> needs a use"));
    }
    Ok(Slot::Verb(form, uses))
}

/// Kinds and sets of kinds, comma-separated, with `-` in front of what is taken out.
fn parse_kinds(args: &str) -> Result<Tags, String> {
    let mut included = Tags::default();
    let mut removed = Tags::default();
    for item in args.split(',') {
        let (minus, name) = match item.strip_prefix('-') {
            Some(name) => (true, name),
            None => (false, item),
        };
        let tags = if let Some(index) = KIND_NAMES.iter().position(|kind| *kind == name) {
            Tags::bit(index)
        } else {
            match name {
                "head" => HEAD,
                "band" => BAND,
                "seen" => SEEN,
                "described" => DESCRIBED,
                "modifier" => MODIFIER,
                "any" => ANY_KIND,
                _ => return Err(format!("unknown kind {name:?}")),
            }
        };
        if minus {
            removed = removed.or(tags);
        } else {
            included = included.or(tags);
        }
    }
    let kinds = included.and_not(removed);
    if kinds == Tags::default() {
        return Err("no kinds left".into());
    }
    Ok(kinds)
}

/// A fixed word: letters only, written as it is in the name.
fn fixed_word(word: &'static str) -> Result<&'static str, String> {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphabetic()) {
        Ok(word)
    } else {
        Err(format!(
            "{word:?} is not a word of letters (a slot is `<Kind:…>`, `{{a/b}}` or `[a/b]`)"
        ))
    }
}

/// Two or more different words, separated by `/`.
fn word_list(list: &'static str, token: &str) -> Result<&'static [&'static str], String> {
    let words = list
        .split('/')
        .map(|word| fixed_word(word).map_err(|e| format!("{token:?}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let mut sorted = words.clone();
    sorted.sort_unstable();
    sorted.dedup();
    if words.len() < 2 || sorted.len() != words.len() {
        return Err(format!("{token:?}: expected two or more different words"));
    }
    Ok(Box::leak(words.into_boxed_slice()))
}

#[cfg(test)]
mod tests {
    use super::super::{
        ABSTRACT, CREATURE, GIVING, INTRANSITIVE, MATERIAL, NATURE, OBJECT, PERSON, PLACE, PLAIN,
        TIME, TRANSITIVE,
    };
    use super::*;

    fn slots(text: &'static str) -> Vec<Slot> {
        parse_pattern(Box::leak(
            format!("x | X | X | 1 | phrase | {text}").into_boxed_str(),
        ))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .slots
        .to_vec()
    }

    fn error(text: &'static str) -> String {
        match parse_pattern(Box::leak(
            format!("x | X | X | 1 | phrase | {text}").into_boxed_str(),
        )) {
            Ok(_) => panic!("{text:?} parsed"),
            Err(e) => e,
        }
    }

    #[test]
    fn the_file_parses_with_unique_ids_and_weights_of_100() {
        let patterns = parse_table(PATTERNS_TXT).expect("the compiled-in file parses");
        assert_eq!(patterns.len(), 36);
        assert_eq!(patterns.iter().map(|p| p.weight).sum::<usize>(), 100);
    }

    #[test]
    fn fixed_words_are_kept_as_written() {
        let parsed = slots("The of Me");
        assert!(matches!(
            parsed[..],
            [Slot::Fixed("The"), Slot::Fixed("of"), Slot::Fixed("Me")]
        ));
    }

    #[test]
    fn choices_and_lists() {
        let parsed = slots("{beyond/across} [night/year]");
        match parsed[..] {
            [Slot::Choice(words), Slot::Among(nouns)] => {
                assert_eq!(words, ["beyond", "across"]);
                assert_eq!(nouns, ["night", "year"]);
            }
            _ => panic!("{parsed:?}"),
        }
    }

    #[test]
    fn words_without_arguments() {
        let parsed = slots("<Adjective> <Sensory> <Adverb> <Pronoun> <Article> <Compound>");
        assert!(matches!(
            parsed[..],
            [
                Slot::Adjective,
                Slot::Sensory,
                Slot::Adverb,
                Slot::Subject,
                Slot::Article,
                Slot::Compound
            ]
        ));
    }

    #[test]
    fn punctuation_a_slot_writes() {
        let parsed = slots("<Adjective>, <One:creature,person>'s");
        assert!(matches!(parsed[0], Slot::AdjectiveComma));
        assert!(matches!(parsed[1], Slot::Possessive(kinds) if kinds == CREATURE.or(PERSON)));
    }

    #[test]
    fn noun_slots_and_kinds() {
        let parsed = slots("<Noun:place> <Nouns:head> <Mass:material,abstract,time> <One:nature>");
        assert!(matches!(parsed[0], Slot::Noun(kinds) if kinds == PLACE));
        assert!(matches!(parsed[1], Slot::Nouns(kinds) if kinds == CREATURE.or(PERSON).or(OBJECT)));
        assert!(matches!(parsed[2], Slot::Mass(kinds) if kinds == MATERIAL.or(ABSTRACT).or(TIME)));
        assert!(matches!(parsed[3], Slot::One(kinds) if kinds == NATURE));
    }

    #[test]
    fn sets_of_kinds_and_taking_kinds_out() {
        let any = slots("<Noun:any>");
        assert!(matches!(any[0], Slot::Noun(kinds) if kinds == ANY_KIND));
        let parsed =
            slots("<Noun:any,-person,-material,-plain> <Nouns:seen,-person> <Noun:modifier>");
        assert!(matches!(parsed[0], Slot::Noun(kinds)
            if kinds == ANY_KIND.and_not(PERSON).and_not(MATERIAL).and_not(PLAIN)));
        assert!(matches!(parsed[1], Slot::Nouns(kinds) if kinds == SEEN.and_not(PERSON)));
        assert!(matches!(parsed[2], Slot::Noun(kinds) if kinds == MODIFIER));
        let sets = slots("<Nouns:band> <Nouns:described>");
        assert!(matches!(sets[0], Slot::Nouns(kinds) if kinds == BAND));
        assert!(matches!(sets[1], Slot::Nouns(kinds) if kinds == DESCRIBED));
    }

    #[test]
    fn verbs_with_form_and_use() {
        let parsed = slots(
            "<Verb:base,transitive> <Verb:present,intransitive> <Verb:past,transitive> <Verb:ing,intransitive> <Verb:base,giving>",
        );
        assert!(matches!(parsed[0], Slot::Verb(Form::Base, uses) if uses == TRANSITIVE));
        assert!(matches!(parsed[1], Slot::Verb(Form::Present, uses) if uses == INTRANSITIVE));
        assert!(matches!(parsed[2], Slot::Verb(Form::Past, uses) if uses == TRANSITIVE));
        assert!(matches!(parsed[3], Slot::Verb(Form::Ing, uses) if uses == INTRANSITIVE));
        assert!(matches!(parsed[4], Slot::Verb(Form::Base, uses) if uses == GIVING));
    }

    #[test]
    fn slot_errors() {
        for (text, part) in [
            ("<Noun>", "needs kinds"),
            ("<Noun:wolf>", "unknown kind"),
            ("<Noun:place,-place>", "no kinds left"),
            ("<Noun:place", "no closing"),
            ("<Adjective:light>", "no arguments"),
            ("<Colour>", "unknown slot"),
            ("<Verb>", "needs a form"),
            ("<Verb:base>", "needs a form"),
            ("<Verb:future,transitive>", "unknown verb form"),
            ("<Verb:base,sleepy>", "unknown tag"),
            ("<Noun:place>,", "cannot be followed"),
            ("<Nouns:head>'s", "cannot be followed"),
            ("<Adjective>'s", "cannot be followed"),
            ("{beyond}", "two or more"),
            ("{beyond/beyond}", "two or more"),
            ("{be-yond/across}", "not a word"),
            ("[]", "not a word"),
            ("it's", "not a word"),
        ] {
            let message = error(text);
            assert!(message.contains(part), "{text}: {message}");
        }
    }

    #[test]
    fn line_errors() {
        let bad = |line: &'static str| parse_pattern(line).err().expect(line);
        assert!(bad("a | A | A | 1 | phrase").contains("expected `id"));
        assert!(bad("a | A | A | 1 | phrase | <Adverb> | more").contains("expected `id"));
        assert!(bad("Bad Id | A | A | 1 | phrase | <Adverb>").contains("kebab-case"));
        assert!(bad("a--b | A | A | 1 | phrase | <Adverb>").contains("kebab-case"));
        assert!(bad(" | A | A | 1 | phrase | <Adverb>").contains("kebab-case"));
        assert!(bad("a |  | A | 1 | phrase | <Adverb>").contains("empty"));
        assert!(bad("a | A |  | 1 | phrase | <Adverb>").contains("empty"));
        assert!(bad("a | A | A | many | phrase | <Adverb>").contains("not a number"));
        assert!(bad("a | A | A | 0 | phrase | <Adverb>").contains("at least 1"));
        assert!(bad("a | A | A | 1 | idiom | <Adverb>").contains("unknown group"));
        assert!(bad("a | A | A | 1 | phrase | ").contains("at least one slot"));
    }

    #[test]
    fn table_errors_name_the_line() {
        let message = parse_table(
            "# a comment\n\nx | X | X | 1 | phrase | <Adverb>\ny | Y | Y | 1 | phrase | <Noun>\n",
        )
        .err()
        .expect("a bad line");
        assert!(message.starts_with("line 4:"), "{message}");
        let message =
            parse_table("x | X | X | 1 | phrase | <Adverb>\nx | Y | Y | 1 | phrase | <Adverb>\n")
                .err()
                .expect("a repeated id");
        assert!(
            message.contains("line 2") && message.contains("twice"),
            "{message}"
        );
        assert!(parse_table("# nothing\n").is_err());
    }

    #[test]
    fn the_drawn_weight_falls_with_the_pool_and_stops_at_the_full_pool() {
        assert_eq!(drawn_weight(4, FULL_POOL), 4000);
        assert_eq!(drawn_weight(4, FULL_POOL * 50.0), 4000);
        assert_eq!(drawn_weight(4, FULL_POOL / 4.0), 2000);
        assert_eq!(drawn_weight(4, FULL_POOL / 100.0), 400);
        assert_eq!(
            drawn_weight(1, 0.0),
            1,
            "never zero: the pattern stays reachable"
        );
        assert!(drawn_weight(2, 1000.0) < drawn_weight(2, 5000.0));
    }

    // Difficulty limits (M8.2, ADR-37).

    fn limits(text: &'static str) -> Vec<Option<usize>> {
        parse_pattern(Box::leak(
            format!("x | X | X | 1 | phrase | {text}").into_boxed_str(),
        ))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .limits
        .to_vec()
    }

    #[test]
    fn a_slot_has_no_limit_unless_the_file_gives_one() {
        assert_eq!(
            limits("The <Adjective> <Noun:any> {a/b} [x/y] <Compound>"),
            [None; 6]
        );
    }

    #[test]
    fn max_and_a_number_limit_the_syllables_of_a_slot() {
        assert_eq!(
            limits("<Adjective:max3> <Noun:any,max2> <Nouns:max1,head> <Mass:material,max9>"),
            [Some(3), Some(2), Some(1), Some(9)]
        );
        assert_eq!(
            limits("<Sensory:max2> <Adverb:max3> <One:creature,max2>'s <Adjective:max3>,"),
            [Some(2), Some(3), Some(2), Some(3)]
        );
        // The limit does not change the slot.
        let parsed = slots("<Noun:any,-person,max3> <Adjective:max3>, <Verb:base,transitive,max2>");
        assert!(matches!(parsed[0], Slot::Noun(kinds) if kinds == ANY_KIND.and_not(PERSON)));
        assert!(matches!(parsed[1], Slot::AdjectiveComma));
        assert!(matches!(parsed[2], Slot::Verb(Form::Base, uses) if uses == TRANSITIVE));
        assert_eq!(
            limits("<Verb:past,transitive,max2> <Verb:ing,intransitive,giving,max1>"),
            [Some(2), Some(1)]
        );
    }

    #[test]
    fn a_bad_limit_is_an_error() {
        for (text, part) in [
            ("<Adjective:max0>", "not a limit"),
            ("<Adjective:max10>", "not a limit"),
            ("<Adjective:max>", "not a limit"),
            ("<Adjective:maxx>", "not a limit"),
            ("<Adjective:max-1>", "not a limit"),
            ("<Adjective:max2,max3>", "one difficulty limit"),
            ("<Noun:any,max2,max3>", "one difficulty limit"),
            ("<Noun:max3>", "needs kinds"),
            ("<Verb:max3>", "needs a form"),
            ("<Verb:base,max3>", "needs a form and a use"),
            ("<Pronoun:max2>", "no difficulty limit"),
            ("<Article:max2>", "no difficulty limit"),
            ("<Compound:max2>", "no difficulty limit"),
            ("{beyond/across:max2}", "not a word"),
        ] {
            let message = error(text);
            assert!(message.contains(part), "{text}: {message}");
        }
    }

    #[test]
    fn the_file_limits_adjectives_and_nouns_and_the_pool_ignores_it() {
        let patterns = parse_table(PATTERNS_TXT).expect("the compiled-in file parses");
        let limited = patterns
            .iter()
            .flat_map(|p| p.limits.iter())
            .filter(|l| l.is_some())
            .count();
        assert!(limited > 30, "{limited}");
        for pattern in &patterns {
            assert_eq!(pattern.limits.len(), pattern.slots.len(), "{}", pattern.id);
        }
        // The pool is the same with and without the limits (ADR-37): they change how often
        // words come up, and the estimate only ranks patterns.
        let lexicon = lexicon();
        let unlimited = parse_pattern("x | X | X | 1 | phrase | <Adjective> <Noun:any>").unwrap();
        let limited =
            parse_pattern("x | X | X | 1 | phrase | <Adjective:max1> <Noun:any,max1>").unwrap();
        assert_eq!(
            pool_size(unlimited.slots, lexicon),
            pool_size(limited.slots, lexicon)
        );
    }
}
