//! The pattern table: parsed from `patterns.txt`, which is compiled in like the word lists
//! (SPEC §6.5, ADR-36).
//!
//! The parser is pure: text in, patterns out, no IO. The table is parsed once, together with
//! the word lists, and the share each pattern is drawn with is computed from the size of its
//! pool of names ([`pool_size`], [`drawn_weight`]).

use std::sync::OnceLock;

use super::fit::{
    ANY_KIND, BAND, DESCRIBED, HEAD, KIND_NAMES, MODIFIER, SEEN, SENSORY, Tags, USE_NAMES,
    compound_first, compound_second, joins_well,
};
use super::level::Level;
use super::lexicon::{Lexicon, PRONOUNS, lexicon};
use super::slots::{Form, Slot};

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

/// The level of a shape of `words` words in a pattern of `group` (SPEC §6.5): one word, two words,
/// 3 to 5 words of a phrase, 3 words or more of a sentence. `None` for a phrase of 6 words or more.
pub(super) fn level_of(group: Group, words: usize) -> Option<Level> {
    match (words, group) {
        (0, _) => None,
        (1, _) => Some(Level::One),
        (2, _) => Some(Level::Short),
        (3..=5, Group::Phrase) => Some(Level::Phrase),
        (_, Group::Phrase) => None,
        (_, Group::Sentence) => Some(Level::Sentence),
    }
}

/// One list of slots a pattern can take. A fixed pattern has exactly one; a grammar pattern has
/// every expansion of its rules (ADR-44).
pub(super) struct Shape {
    pub(super) slots: &'static [Slot],
    /// The difficulty limit of each slot, parallel to `slots`: at most this many syllables for the
    /// word drawn there (ADR-37). `None` for no limit.
    pub(super) limits: &'static [Option<usize>],
    pub(super) level: Level,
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
    /// Read by the tests; a shape's level comes from it when the file is parsed.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) group: Group,
    /// The slots of the first shape, which is the only one of a fixed pattern.
    pub(super) slots: &'static [Slot],
    /// The limits of the first shape, parallel to `slots`.
    pub(super) limits: &'static [Option<usize>],
    /// Every shape of the pattern, at least one (ADR-44).
    pub(super) shapes: &'static [Shape],
    /// Whether the slots of the line hold rules: the pattern is drawn only when a level is asked
    /// for.
    pub(super) grammar: bool,
    /// An estimate of how many names the pattern can make ([`pool_size`], summed over its
    /// shapes); set once the word lists are parsed.
    pub(super) pool: f64,
    /// The weight the pattern is drawn with: `weight` scaled by the pool ([`drawn_weight`]).
    pub(super) drawn: usize,
}

struct Parsed {
    patterns: Vec<Pattern>,
    /// How many patterns come first that are not grammar patterns.
    fixed: usize,
}

fn parsed() -> &'static Parsed {
    static TABLE: OnceLock<Parsed> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut patterns =
            parse_table(PATTERNS_TXT).unwrap_or_else(|e| panic!("patterns.txt: {e}"));
        let lexicon = lexicon();
        for pattern in &mut patterns {
            pattern.pool = pattern
                .shapes
                .iter()
                .map(|shape| pool_size(shape.slots, lexicon))
                .sum();
            pattern.drawn = drawn_weight(pattern.weight, pattern.pool);
        }
        let fixed = patterns.iter().take_while(|p| !p.grammar).count();
        Parsed { patterns, fixed }
    })
}

/// Every pattern, parsed once: the fixed ones in file order, then the grammar ones. A bad line is
/// a bug in the compiled-in file: the tests parse it too, so it is caught before it ships.
pub(super) fn all() -> &'static [Pattern] {
    &parsed().patterns
}

/// The fixed patterns: those without rules, which are drawn when no level is asked for.
pub(super) fn table() -> &'static [Pattern] {
    let parsed = parsed();
    &parsed.patterns[..parsed.fixed]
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
    let nouns = || lexicon.nouns.iter().filter(|n| n.drawn);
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
        Verb(..) => lexicon.verbs.iter().filter(|v| slot.draws_verb(v)).count(),
        Subject => PRONOUNS.len(),
    }
}

/// How deep rules nest, and how many words a shape has, when the file says nothing.
const DEFAULT_DEPTH: usize = 4;
const DEFAULT_WORDS: usize = 8;

/// The rules of the file and the limits of their expansion (ADR-44).
pub(super) struct Grammar {
    depth: usize,
    words: usize,
    /// `$Name = alternative | alternative`: the alternatives as lists of tokens.
    rules: Vec<(&'static str, Vec<Vec<&'static str>>)>,
}

impl Default for Grammar {
    fn default() -> Self {
        Grammar {
            depth: DEFAULT_DEPTH,
            words: DEFAULT_WORDS,
            rules: Vec::new(),
        }
    }
}

impl Grammar {
    /// `$Name = alternative | alternative`, without the `$`.
    fn add_rule(&mut self, line: &'static str) -> Result<(), String> {
        let (name, body) = line
            .strip_prefix('$')
            .and_then(|rest| rest.split_once('='))
            .ok_or_else(|| format!("{line:?}: expected `$Name = alternative | alternative`"))?;
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(format!("the rule name {name:?} is not letters"));
        }
        if self.rules.iter().any(|(known, _)| *known == name) {
            return Err(format!("the rule ${name} twice"));
        }
        let alternatives: Vec<Vec<&'static str>> = body
            .split('|')
            .map(|alternative| alternative.split_whitespace().collect())
            .collect();
        if alternatives.iter().any(|tokens| tokens.is_empty()) {
            return Err(format!("the rule ${name} has an empty alternative"));
        }
        self.rules.push((name, alternatives));
        Ok(())
    }

    /// `@depth N` or `@words N`.
    fn set(&mut self, line: &str) -> Result<(), String> {
        let (key, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let value: usize = value
            .trim()
            .parse()
            .ok()
            .filter(|value| *value >= 1)
            .ok_or_else(|| format!("{line:?}: expected a number of 1 or more"))?;
        match key {
            "@depth" => self.depth = value,
            "@words" => self.words = value,
            _ => return Err(format!("unknown setting {key:?} (@depth or @words)")),
        }
        Ok(())
    }

    /// Every list of tokens `tokens` can expand to, rules at `depth` (the first level is 1): a
    /// rule deeper than the limit has no expansion, and a list of more words than the limit is
    /// dropped. Each list once, in the order the alternatives are written.
    fn expand(
        &self,
        tokens: &[&'static str],
        depth: usize,
    ) -> Result<Vec<Vec<&'static str>>, String> {
        let mut lists: Vec<Vec<&'static str>> = vec![Vec::new()];
        for token in tokens {
            let options = match token.strip_prefix('$') {
                Some(name) => self.expand_rule(name, depth)?,
                None => vec![vec![*token]],
            };
            let mut next: Vec<Vec<&'static str>> = Vec::new();
            for list in &lists {
                for option in &options {
                    if list.len() + option.len() <= self.words {
                        let joined = [list.as_slice(), option.as_slice()].concat();
                        if !next.contains(&joined) {
                            next.push(joined);
                        }
                    }
                }
            }
            lists = next;
        }
        Ok(lists)
    }

    fn expand_rule(&self, name: &str, depth: usize) -> Result<Vec<Vec<&'static str>>, String> {
        let (_, alternatives) = self
            .rules
            .iter()
            .find(|(known, _)| *known == name)
            .ok_or_else(|| format!("unknown rule ${name}"))?;
        let mut out: Vec<Vec<&'static str>> = Vec::new();
        if depth > self.depth {
            return Ok(out);
        }
        for alternative in alternatives {
            for list in self.expand(alternative, depth + 1)? {
                if !out.contains(&list) {
                    out.push(list);
                }
            }
        }
        Ok(out)
    }
}

/// Parses the whole file: the rules, the limits and every pattern, every id once. The error
/// names the line. Rules and limits can come anywhere before the patterns that use them.
pub(super) fn parse_table(text: &'static str) -> Result<Vec<Pattern>, String> {
    let mut grammar = Grammar::default();
    let mut lines: Vec<(usize, &'static str)> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let (number, line) = (number + 1, line.trim());
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('@') {
            grammar
                .set(line)
                .map_err(|e| format!("line {number}: {e}"))?;
        } else if line.starts_with('$') {
            grammar
                .add_rule(line)
                .map_err(|e| format!("line {number}: {e}"))?;
        } else {
            lines.push((number, line));
        }
    }
    let mut patterns: Vec<Pattern> = Vec::new();
    for (number, line) in lines {
        let pattern =
            parse_pattern_with(line, &grammar).map_err(|e| format!("line {number}: {e}"))?;
        if patterns.iter().any(|p| p.id == pattern.id) {
            return Err(format!("line {number}: the id {:?} twice", pattern.id));
        }
        if !pattern.grammar && patterns.last().is_some_and(|last| last.grammar) {
            return Err(format!(
                "line {number}: {:?} comes after a grammar pattern (they come last)",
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

/// One line without rules: `id | label | example | weight | group | slots`. Its pool is not known
/// yet.
#[cfg(test)]
pub(super) fn parse_pattern(line: &'static str) -> Result<Pattern, String> {
    parse_pattern_with(line, &Grammar::default())
}

/// One line, its rules expanded by `grammar`.
fn parse_pattern_with(line: &'static str, grammar: &Grammar) -> Result<Pattern, String> {
    let [id, label, example, weight, group, slots] = super::lexicon::fields(line)[..] else {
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
    let tokens: Vec<&'static str> = slots.split_whitespace().collect();
    if tokens.is_empty() {
        return Err("a pattern needs at least one slot".into());
    }
    let is_grammar = tokens.iter().any(|token| token.starts_with('$'));
    let lists = if is_grammar {
        grammar.expand(&tokens, 1)?
    } else {
        vec![tokens]
    };
    let mut shapes: Vec<Shape> = Vec::new();
    for list in lists {
        let Some(level) = level_of(group, list.len()) else {
            if is_grammar {
                continue;
            }
            return Err(format!(
                "{} words is too long for a phrase (5 at most)",
                list.len()
            ));
        };
        let (slots, limits): (Vec<Slot>, Vec<Option<usize>>) = list
            .into_iter()
            .map(parse_slot)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .unzip();
        // Slots live as long as the table, which lives as long as the program.
        shapes.push(Shape {
            slots: Box::leak(slots.into_boxed_slice()),
            limits: Box::leak(limits.into_boxed_slice()),
            level,
        });
    }
    let first = shapes
        .first()
        .ok_or("the rules give no shape that has a level")?;
    Ok(Pattern {
        id,
        label,
        example,
        weight,
        group,
        slots: first.slots,
        limits: first.limits,
        shapes: Box::leak(shapes.into_boxed_slice()),
        grammar: is_grammar,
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
mod shape_tests;
#[cfg(test)]
mod tests {
    use super::super::fit::{
        ABSTRACT, CREATURE, GIVING, INTRANSITIVE, MATERIAL, NATURE, OBJECT, PERSON, PLACE, PLAIN,
        TIME, TRANSITIVE,
    };
    use super::*;

    fn slots(text: &'static str) -> Vec<Slot> {
        parse_pattern(Box::leak(
            format!("x | X | X | 1 | sentence | {text}").into_boxed_str(),
        ))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .slots
        .to_vec()
    }

    fn error(text: &'static str) -> String {
        match parse_pattern(Box::leak(
            format!("x | X | X | 1 | sentence | {text}").into_boxed_str(),
        )) {
            Ok(_) => panic!("{text:?} parsed"),
            Err(e) => e,
        }
    }

    #[test]
    fn the_file_parses_with_unique_ids_and_weights_of_100() {
        let patterns = parse_table(PATTERNS_TXT).expect("the compiled-in file parses");
        assert_eq!(patterns.len(), 38);
        // The 36 fixed patterns add up to 100; the two grammar ones come last (ADR-44).
        let fixed: Vec<_> = patterns.iter().filter(|p| !p.grammar).collect();
        assert_eq!(fixed.len(), 36);
        assert_eq!(fixed.iter().map(|p| p.weight).sum::<usize>(), 100);
        assert!(patterns[36..].iter().all(|p| p.grammar));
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
            format!("x | X | X | 1 | sentence | {text}").into_boxed_str(),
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

    // The grammar (ADR-44).

    /// The shapes of the pattern `x` of a small file, as the slots' text would be written.
    fn shapes_of(text: &'static str) -> Vec<usize> {
        let patterns = parse_table(text).unwrap_or_else(|e| panic!("{e}"));
        patterns[0].shapes.iter().map(|s| s.slots.len()).collect()
    }

    #[test]
    fn a_rule_expands_into_every_alternative_once() {
        let counts = shapes_of(
            "$Mods = <Adjective> | <Adjective> <Adverb>\n\
             $NP = $Mods <Nouns:head> | <Nouns:head>\n\
             x | X | X | 1 | phrase | $NP of <Mass:any>\n",
        );
        // 2-word shapes of the pattern are 3, 4 and 2 slots: two of the three are `short`.
        assert_eq!(counts, [4, 5, 3]);
        // The same shape from two alternatives is one shape.
        let counts = shapes_of(
            "$A = <Adjective> | <Adjective>\n\
             x | X | X | 1 | phrase | $A <Nouns:head>\n",
        );
        assert_eq!(counts, [2]);
    }

    #[test]
    fn the_depth_limit_stops_a_rule_that_uses_itself() {
        let text = |depth: &'static str| -> &'static str {
            Box::leak(
                format!(
                    "@depth {depth}\n$R = <Adjective> | <Adjective> $R\n\
                     x | X | X | 1 | sentence | $R <Nouns:head>\n"
                )
                .into_boxed_str(),
            )
        };
        // At depth 1, `$R` is used once: one adjective. Each level of depth adds one adjective.
        assert_eq!(shapes_of(text("1")), [2]);
        assert_eq!(shapes_of(text("2")), [2, 3]);
        assert_eq!(shapes_of(text("4")), [2, 3, 4, 5]);
    }

    #[test]
    fn the_word_limit_drops_a_shape_that_is_too_long() {
        let text: &'static str = "@words 3\n$R = <Adjective> | <Adjective> $R\n\
                                  x | X | X | 1 | sentence | $R <Nouns:head>\n";
        assert_eq!(shapes_of(text), [2, 3]);
    }

    #[test]
    fn a_grammar_phrase_of_six_words_has_no_level_and_is_dropped() {
        let counts = shapes_of(
            "$R = <Adjective> | <Adjective> <Adjective> <Adjective> <Adjective> <Adjective>\n\
             x | X | X | 1 | phrase | $R <Nouns:head>\n",
        );
        assert_eq!(counts, [2]);
        // A sentence of the same words has the level.
        let counts = shapes_of(
            "$R = <Adjective> | <Adjective> <Adjective> <Adjective> <Adjective> <Adjective>\n\
             x | X | X | 1 | sentence | $R <Nouns:head>\n",
        );
        assert_eq!(counts, [2, 6]);
    }

    #[test]
    fn levels_come_from_the_word_count_and_the_group() {
        use Group::{Phrase, Sentence};
        use Level::{One, Phrase as LPhrase, Sentence as LSentence, Short};
        for (group, words, level) in [
            (Phrase, 1, Some(One)),
            (Sentence, 1, Some(One)),
            (Phrase, 2, Some(Short)),
            (Sentence, 2, Some(Short)),
            (Phrase, 3, Some(LPhrase)),
            (Phrase, 5, Some(LPhrase)),
            (Phrase, 6, None),
            (Sentence, 3, Some(LSentence)),
            (Sentence, 8, Some(LSentence)),
            (Phrase, 0, None),
        ] {
            assert_eq!(level_of(group, words), level, "{group:?} {words}");
        }
    }

    #[test]
    fn a_fixed_pattern_too_long_for_a_phrase_is_an_error() {
        let message = parse_table(
            "x | X | X | 1 | phrase | <Adjective> <Adjective> <Adjective> <Adjective> <Adjective> <Adjective>\n",
        )
        .err()
        .expect("six words");
        assert!(
            message.contains("line 1") && message.contains("6 words"),
            "{message}"
        );
    }

    #[test]
    fn grammar_errors_name_the_line() {
        let bad = |text: &'static str| parse_table(text).err().expect(text);
        for (text, part) in [
            (
                "x | X | X | 1 | phrase | $Nope <Nouns:head>\n",
                "unknown rule $Nope",
            ),
            ("$A = <Adjective>\n$A = <Adverb>\n", "the rule $A twice"),
            ("$A = <Adjective> |\n", "empty alternative"),
            ("$A <Adjective>\n", "expected `$Name = "),
            ("$1 = <Adjective>\n", "not letters"),
            ("@depth 0\n", "1 or more"),
            ("@depth x\n", "1 or more"),
            ("@size 3\n", "unknown setting"),
            (
                "$A = <Adjectiv>\nx | X | X | 1 | phrase | $A <Nouns:head>\n",
                "unknown slot",
            ),
            (
                "$A = <Adjective>\nx | X | X | 1 | phrase | $A\ny | Y | Y | 1 | phrase | <Adverb>\n",
                "comes after a grammar pattern",
            ),
            (
                "$A = <Adjective> <Adjective> <Adjective> <Adjective> <Adjective> <Adjective>\nx | X | X | 1 | phrase | $A\n",
                "no shape that has a level",
            ),
        ] {
            let message = bad(text);
            assert!(message.starts_with("line "), "{message}");
            assert!(message.contains(part), "{part:?} not in {message:?}");
        }
    }

    #[test]
    fn the_file_has_grammar_patterns_after_the_fixed_ones_within_its_limits() {
        let patterns = parse_table(PATTERNS_TXT).expect("the compiled-in file parses");
        let (fixed, grammar): (Vec<_>, Vec<_>) = patterns.iter().partition(|p| !p.grammar);
        assert!(!grammar.is_empty());
        assert!(patterns[fixed.len()..].iter().all(|p| p.grammar));
        for pattern in &fixed {
            assert_eq!(pattern.shapes.len(), 1, "{}", pattern.id);
        }
        for pattern in &grammar {
            assert!(
                pattern.shapes.len() > 10,
                "{}: {} shapes",
                pattern.id,
                pattern.shapes.len()
            );
            for shape in pattern.shapes {
                // The limits of the file (`@words 8`), and the level of the group.
                assert!(shape.slots.len() <= DEFAULT_WORDS, "{}", pattern.id);
                assert_eq!(
                    level_of(pattern.group, shape.slots.len()),
                    Some(shape.level)
                );
                assert_eq!(shape.slots.len(), shape.limits.len());
            }
            // The pattern's first shape is the one `slots` holds.
            assert_eq!(pattern.slots.len(), pattern.shapes[0].slots.len());
        }
        // Every level has a shape in the compiled-in file, fixed or from a rule.
        for level in Level::ALL {
            assert!(
                patterns
                    .iter()
                    .any(|p| p.shapes.iter().any(|s| s.level == level)),
                "{level:?}"
            );
        }
    }
}
