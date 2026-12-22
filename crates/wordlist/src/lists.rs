//! Turns WordNet entries into list lines: judges each sense, reads kinds and uses off it,
//! writes the forms, and applies the word filters (ADR-28).

use std::collections::{BTreeMap, HashSet};

use crate::blocklist::Blocklist;
use crate::boost::Boost;
use crate::classes::{self, Adjective, HandClass, Source};
use crate::forms;
use crate::rules::*;
use crate::scowl::Levels;
use crate::themes::{self, HandTheme};
use crate::wordnet::{Entry, Synset, WordNet};

/// The order kinds are written in, as core's `KIND_NAMES`.
pub const KIND_ORDER: [&str; 8] = [
    "creature", "person", "object", "place", "nature", "material", "abstract", "time",
];

/// A noun and its tags, before it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noun {
    pub singular: String,
    /// `None` for a mass noun.
    pub plural: Option<String>,
    pub kinds: Vec<&'static str>,
    pub plain: bool,
    /// 1 to 100 (ADR-37); 0 until the lists are scored.
    pub score: u8,
    /// The themes (ADR-41), in the order of `THEME_ORDER`.
    pub themes: Vec<&'static str>,
    /// Known, but never drawn (ADR-46): not on `strong-nouns.txt`. Set by [`crate::strong`].
    pub held: bool,
}

impl Noun {
    fn line(&self) -> String {
        let mut forms = self.singular.clone();
        if let Some(plural) = &self.plural {
            forms.push(' ');
            forms.push_str(plural);
        }
        let mut kinds = self.kinds.join(" ");
        if self.plain {
            kinds.push_str(" plain");
        }
        if self.held {
            kinds.push_str(" held");
        }
        format!(
            "{forms} | {kinds} | {}{}",
            self.score,
            crate::themes::field(&self.themes)
        )
    }
}

/// A verb with its four forms and uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verb {
    pub forms: [String; 4],
    pub transitive: bool,
    pub intransitive: bool,
    pub giving: bool,
    /// 1 to 100 (ADR-37); 0 until the lists are scored.
    pub score: u8,
    /// What the generator draws it as (ADR-46), of [`crate::strong::DRAWS`]; none for a verb
    /// that is held back. Set by [`crate::strong`].
    pub draws: Vec<&'static str>,
}

impl Verb {
    fn line(&self) -> String {
        let mut uses = Vec::new();
        if self.transitive {
            uses.push("transitive");
        }
        if self.intransitive {
            uses.push("intransitive");
        }
        if self.giving {
            uses.push("giving");
        }
        let mut line = format!(
            "{} | {} | {}",
            self.forms.join(" "),
            uses.join(" "),
            self.score
        );
        if !self.draws.is_empty() {
            line.push_str(" | ");
            line.push_str(&self.draws.join(" "));
        }
        line
    }
}

/// An adverb of manner and its score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adverb {
    pub word: String,
    /// 1 to 100 (ADR-37); 0 until the lists are scored.
    pub score: u8,
}

/// What the filters and mapping make of a WordNet file.
#[derive(Debug, Default)]
pub struct Lists {
    pub adjectives: Vec<Adjective>,
    pub adverbs: Vec<Adverb>,
    pub nouns: Vec<Noun>,
    pub verbs: Vec<Verb>,
}

pub struct Context<'a> {
    pub wordnet: &'a WordNet,
    pub levels: &'a Levels,
    pub blocklist: &'a Blocklist,
    /// The pinned nouns (`keep.txt`), tagged by hand.
    pub pins: &'a [Noun],
    /// The adjective classes set by hand (`adjective-classes.txt`).
    pub classes: &'a [HandClass],
    /// The words proven as band names, which get the top score (`boost.txt`).
    pub boost: &'a Boost,
    /// The themes set by hand (`themes.txt`), which win over the dictionary.
    pub themes: &'a [HandTheme],
}

impl Context<'_> {
    /// A word that may be in a list at all: plain letters, a length, a frequency, and not
    /// blocked.
    fn word_ok(
        &self,
        word: &str,
        pos: char,
        band: &std::ops::RangeInclusive<u8>,
    ) -> Result<(), &'static str> {
        if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err("not lowercase ASCII letters");
        }
        if !LENGTH.contains(&word.len()) {
            return Err("length");
        }
        match self.levels.level(word) {
            None => return Err("not in SCOWL"),
            Some(level) if !band.contains(&level) => return Err("outside the frequency band"),
            Some(_) => {}
        }
        if self.blocklist.blocks(word, pos) {
            return Err("on the blocklist");
        }
        Ok(())
    }

    /// Whether SCOWL knows `form` as a word (any level up to 80), for the forms of a word.
    pub(crate) fn is_word(&self, form: &str) -> bool {
        self.levels.level(form).is_some_and(|l| l <= 80)
    }

    /// A reason to leave a sense out, whatever its part of speech: a label for slang or a
    /// region in its definition, or a field such as law.
    fn common_exclusion(&self, synset: &Synset) -> Option<&'static str> {
        if let Some(label) = leading_label(&synset.definition)
            && EXCLUDED_LABELS.iter().any(|l| label.contains(l))
        {
            return Some("excluded label");
        }
        if self.wordnet.in_domain(synset, EXCLUDED_DOMAINS) {
            return Some("excluded field");
        }
        None
    }

    fn synset(&self, id: &str) -> Result<&Synset, &'static str> {
        self.wordnet.synsets.get(id).ok_or("unknown synset")
    }

    /// The kinds of one noun sense, or why it is left out.
    pub fn noun_sense(&self, id: &str) -> Result<NounSense, &'static str> {
        let synset = self.synset(id)?;
        if let Some(reason) = self.common_exclusion(synset) {
            return Err(reason);
        }
        let Some(&(_, kind)) = NOUN_KINDS.iter().find(|(file, _)| *file == synset.lexfile) else {
            return Err("category left out");
        };
        let is_a = |families: &[&str]| self.wordnet.is_a(id, families);
        if (kind == "creature" && !is_a(&["animal"])) || (kind == "person" && !is_a(&["person"])) {
            return Err("not an animal or a person");
        }
        if kind == "person" && !is_a(PERSON_FAMILIES) {
            return Err("not a person that reads well in a name");
        }
        if is_a(EXCLUDED_NOUN_FAMILIES) {
            return Err("excluded family");
        }
        if synset.lexfile == "noun.phenomenon" && !is_a(PHENOMENA) {
            return Err("not weather, light or fire");
        }
        if (synset.lexfile == "noun.plant" && is_a(EXCLUDED_PLANTS))
            || (kind == "material" && is_a(EXCLUDED_SUBSTANCES))
        {
            return Err("excluded family");
        }
        if kind == "time" && !is_a(TIME_FAMILIES) {
            return Err("not a stretch of time");
        }
        let mut kinds = vec![kind];
        if kind == "object" && is_a(PLACE_ARTIFACTS) {
            kinds.push("place");
        }
        if synset.lexfile == "noun.object" && is_a(LARGE_NATURE) {
            kinds.push("place");
        }
        if kind == "object" && !is_a(EVOCATIVE) && !is_a(EVERYDAY) {
            return Err("not an everyday thing");
        }
        let plain = if kinds.contains(&"time") {
            is_a(PLAIN_TIME)
        } else {
            kind == "object" && !is_a(EVOCATIVE)
        };
        let mass = match kind {
            "material" => true,
            "nature" => synset.lexfile == "noun.phenomenon" && !is_a(COUNTABLE_PHENOMENA),
            "time" => is_a(MASS_TIME),
            "abstract" => true,
            _ => false,
        };
        Ok(NounSense { kinds, plain, mass })
    }

    /// The noun an entry makes, or why it is left out.
    pub fn noun(&self, entry: &Entry) -> Result<Noun, &'static str> {
        self.word_ok(&entry.lemma, 'n', &NOUN_BAND)?;
        if entry.senses.is_empty() {
            return Err("no sense");
        }
        let mut kinds: Vec<&'static str> = Vec::new();
        let mut mass = false;
        let mut evocative = false;
        let mut tags_plain = false;
        for (index, sense) in entry.senses.iter().take(NOUN_SENSES).enumerate() {
            let judged = self.noun_sense(&sense.synset);
            let judged = match judged {
                Ok(judged) => judged,
                // The most common sense decides: the word is dropped.
                Err(reason) if index == 0 => return Err(reason),
                Err(_) => continue,
            };
            for kind in judged.kinds.iter().copied() {
                // A rarer sense of `wolf` is a person, of `rose` a color: only the first
                // sense gives a creature or a person.
                let transferred = index > 0 && matches!(kind, "creature" | "person");
                if !transferred && !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            if index == 0 {
                mass = judged.mass;
            }
            if judged
                .kinds
                .iter()
                .any(|k| ["object", "place", "time"].contains(k))
            {
                tags_plain = true;
                evocative |= !judged.plain;
            }
        }
        kinds.sort_by_key(|k| KIND_ORDER.iter().position(|o| o == k));
        // Everyday creatures, nature and times (`wolf`, `moon`, `winter`) are not dull the way
        // everyday things are: they may be as common as level 10.
        if !COMMON_KINDS.contains(&kinds[0])
            && self.levels.level(&entry.lemma) < Some(*LEVEL_BAND.start())
        {
            return Err("too common");
        }
        let plain = tags_plain && !evocative;
        let plural = if mass {
            None
        } else {
            Some(
                forms::noun_plural(&entry.lemma, &entry.forms, |f| self.is_word(f))
                    .ok_or("no plural")?,
            )
        };
        if let Some(plural) = &plural
            && self.blocklist.blocks(plural, 'n')
        {
            return Err("on the blocklist");
        }
        // A plural nobody uses (`livestocks`, `cosmoses`) is dropped and the noun written without
        // one, as a mass noun (ADR-31). A blocked plural blocked the word above.
        let plural = plural.filter(|p| forms::plural_is_used(&entry.lemma, self.levels.level(p)));
        Ok(Noun {
            singular: entry.lemma.clone(),
            plural,
            kinds,
            plain,
            score: 0,
            themes: Vec::new(),
            held: false,
        })
    }

    /// The verb an entry makes, or why it is left out.
    pub fn verb(&self, entry: &Entry) -> Result<Verb, &'static str> {
        self.word_ok(&entry.lemma, 'v', &VERB_BAND)?;
        if EXCLUDED_VERB_ENDINGS
            .iter()
            .any(|e| entry.lemma.ends_with(e))
        {
            return Err("an ending left out");
        }
        // A verb of the giving list (ADR-31) skips the files and the frequency floor below.
        let listed = GIVING_VERBS.contains(&entry.lemma.as_str());
        let (mut transitive, mut intransitive, mut giving_frame) = (false, false, false);
        for (index, sense) in entry.senses.iter().take(VERB_SENSES).enumerate() {
            let synset = self.synset(&sense.synset)?;
            let reason = if !listed && EXCLUDED_VERB_FILES.contains(&synset.lexfile.as_str()) {
                Some("category left out")
            } else if index == 0
                && DENOMINAL_GLOSSES
                    .iter()
                    .any(|g| synset.definition.starts_with(g))
            {
                Some("made from a noun")
            } else {
                self.common_exclusion(synset)
            };
            if let Some(reason) = reason {
                if index == 0 {
                    return Err(reason);
                }
                continue;
            }
            let has = |frames: &[&str]| sense.frames.iter().any(|f| frames.contains(&f.as_str()));
            transitive |= has(TRANSITIVE_FRAMES);
            intransitive |= has(INTRANSITIVE_FRAMES);
            giving_frame |= has(GIVING_FRAMES);
        }
        // Everyday verbs of motion, the body and feeling (`sleep`, `fall`, `weep`) are no dull; the
        // other common ones (`add`, `call`, `look`) are.
        if !listed && self.levels.level(&entry.lemma) < Some(*LEVEL_BAND.start()) {
            let file = entry
                .senses
                .first()
                .and_then(|s| self.wordnet.synsets.get(&s.synset))
                .map_or("", |s| s.lexfile.as_str());
            if !COMMON_VERB_FILES.contains(&file) {
                return Err("too common");
            }
        }
        // A giving frame makes a verb transitive; only the list gives it `giving`, which is also
        // transitive (core's format).
        let giving = listed;
        transitive |= giving_frame || giving;
        if !transitive && !intransitive {
            return Err("no use");
        }
        let forms = forms::verb_forms(&entry.lemma, &entry.forms, |f| self.is_word(f))
            .ok_or("a form is no word")?;
        if forms.iter().any(|f| self.blocklist.blocks(f, 'v')) {
            return Err("on the blocklist");
        }
        Ok(Verb {
            forms,
            transitive,
            intransitive,
            giving,
            score: 0,
            draws: Vec::new(),
        })
    }

    /// Whether an adjective entry passes the filters, before its classes: the word and the
    /// sense. `Ok` holds the synset of the first sense.
    pub fn adjective_filters(&self, entry: &Entry) -> Result<&Synset, &'static str> {
        self.word_ok(&entry.lemma, 'a', &LEVEL_BAND)?;
        if EXCLUDED_ADJECTIVE_ENDINGS
            .iter()
            .any(|e| entry.lemma.ends_with(e))
        {
            return Err("an ending left out");
        }
        let sense = entry.senses.first().ok_or("no sense")?;
        let synset = self.synset(&sense.synset)?;
        if synset.lexfile != "adj.all" {
            return Err("category left out");
        }
        let definition = synset.definition.to_lowercase();
        if BODY_SHAMING_WORDS.iter().any(|w| definition.contains(w)) {
            return Err("describes a body unkindly");
        }
        match self.common_exclusion(synset) {
            Some(reason) => Err(reason),
            None => Ok(synset),
        }
    }

    /// The classes of an adjective entry that passes the filters, with where they came from
    /// and the facts behind them (`--explain`): the hand file first, then the attribute of the
    /// first sense (through its head, for a satellite), then keywords in its definition.
    pub fn classify(&self, entry: &Entry) -> (Option<Adjective>, Vec<String>) {
        let mut notes = Vec::new();
        let Ok(synset) = self.adjective_filters(entry) else {
            return (None, notes);
        };
        let make = |classes: Vec<&'static str>, source| {
            Some(Adjective {
                word: entry.lemma.clone(),
                classes: classes::in_order(classes),
                source,
                score: 0,
                themes: Vec::new(),
            })
        };
        if let Some(hand) = self.classes.iter().find(|h| h.word == entry.lemma) {
            notes.push(format!(
                "hand file: {} ({})",
                if hand.classes.is_empty() {
                    "left out".to_owned()
                } else {
                    hand.classes.join(" ")
                },
                hand.reason
            ));
            if hand.classes.is_empty() {
                return (None, notes);
            }
            return (make(hand.classes.clone(), Source::Hand), notes);
        }
        let sense = &entry.senses[0].synset;
        match self.wordnet.attribute(sense) {
            Some(attribute) => {
                let via = if attribute.head.is_some() {
                    " (through its head)"
                } else {
                    ""
                };
                let found = classes::attribute_classes(&attribute.lemmas);
                notes.push(format!(
                    "attribute{via}: {:?} gives {:?}",
                    attribute.lemmas,
                    found
                        .iter()
                        .map(|(c, n)| format!("{c} by {n}"))
                        .collect::<Vec<_>>()
                ));
                if !found.is_empty() {
                    let classes = found.iter().map(|(c, _)| *c).collect();
                    return (make(classes, Source::Attribute), notes);
                }
            }
            None => notes.push("attribute: none".into()),
        }
        let found = classes::definition_classes(&synset.definition);
        notes.push(format!(
            "definition keywords: {:?}",
            found
                .iter()
                .map(|(c, k)| format!("{c} by {k}"))
                .collect::<Vec<_>>()
        ));
        if found.is_empty() {
            return (None, notes);
        }
        let classes = found.iter().map(|(c, _)| *c).collect();
        (make(classes, Source::Definition), notes)
    }

    /// The adjective an entry makes, with its classes, or why it is left out. An adjective
    /// without a class is left out: nothing says which nouns it goes with.
    pub fn adjective(&self, entry: &Entry) -> Result<Adjective, &'static str> {
        self.adjective_filters(entry)?;
        self.classify(entry).0.ok_or("no class")
    }

    /// Checks a line of the hand file against the dictionary: the word is an adjective that
    /// passes the filters, so a line never goes stale.
    pub fn check_hand_class(&self, hand: &HandClass) -> Result<(), String> {
        let mut reasons = Vec::new();
        for entry in self
            .wordnet
            .entries
            .iter()
            .filter(|e| matches!(e.pos.as_str(), "a" | "s") && e.lemma == hand.word)
        {
            match self.adjective_filters(entry) {
                Ok(_) => return Ok(()),
                Err(reason) => reasons.push(reason),
            }
        }
        Err(format!(
            "{:?} is not an adjective the tool keeps ({})",
            hand.word,
            if reasons.is_empty() {
                "not in WordNet".to_owned()
            } else {
                reasons.join(", ")
            }
        ))
    }

    /// Whether an adverb entry is kept, or why not: the filters of an adjective (letters,
    /// length, the frequency band, the blocklist, a first sense that is no slang, region or
    /// field). Only adverbs of manner (`adv.manner`: `softly`, `gently`) read well in front of a
    /// verb; degree, time, place and the like (`very`, `often`, `abroad`) do not.
    pub fn adverb(&self, entry: &Entry) -> Result<(), &'static str> {
        self.word_ok(&entry.lemma, 'r', &LEVEL_BAND)?;
        let sense = entry.senses.first().ok_or("no sense")?;
        let synset = self.synset(&sense.synset)?;
        if synset.lexfile != "adv.manner" {
            return Err("category left out");
        }
        if !entry.lemma.ends_with(ADVERB_ENDING) {
            return Err("an ending left out");
        }
        match self.common_exclusion(synset) {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    /// Every list, from the whole of WordNet.
    pub fn build(&self) -> Result<Lists, String> {
        let mut lists = Lists::default();
        let mut seen_adjectives = HashSet::new();
        let mut seen_adverbs = HashSet::new();
        let mut seen_verbs = HashSet::new();
        let mut seen_nouns = HashSet::new();
        for hand in self.classes {
            self.check_hand_class(hand)?;
        }
        for pin in self.pins {
            self.check_pin(pin)?;
            seen_nouns.insert(pin.singular.clone());
            seen_nouns.extend(pin.plural.clone());
            let mut pin = pin.clone();
            if let Some(entry) = self
                .wordnet
                .entries
                .iter()
                .find(|e| e.pos == "n" && e.lemma == pin.singular)
            {
                pin.themes = self.themes(entry, 'n').0;
            }
            lists.nouns.push(pin);
        }
        for entry in &self.wordnet.entries {
            match entry.pos.as_str() {
                "a" | "s" => {
                    if let Ok(mut adjective) = self.adjective(entry)
                        && seen_adjectives.insert(entry.lemma.clone())
                    {
                        adjective.themes = self.themes(entry, 'a').0;
                        lists.adjectives.push(adjective);
                    }
                }
                "r" => {
                    if self.adverb(entry).is_ok() && seen_adverbs.insert(entry.lemma.clone()) {
                        lists.adverbs.push(Adverb {
                            word: entry.lemma.clone(),
                            score: 0,
                        });
                    }
                }
                "n" => {
                    let Ok(mut noun) = self.noun(entry) else {
                        continue;
                    };
                    // Every form of every noun appears once in the file.
                    let forms: Vec<&String> = std::iter::once(&noun.singular)
                        .chain(noun.plural.as_ref())
                        .collect();
                    if forms.iter().any(|f| seen_nouns.contains(*f)) {
                        continue;
                    }
                    seen_nouns.extend(forms.into_iter().cloned());
                    noun.themes = self.themes(entry, 'n').0;
                    lists.nouns.push(noun);
                }
                "v" => {
                    let Ok(verb) = self.verb(entry) else { continue };
                    if seen_verbs.insert(verb.forms[0].clone()) {
                        lists.verbs.push(verb);
                    }
                }
                _ => {}
            }
        }
        lists.adjectives.sort_by(|a, b| a.word.cmp(&b.word));
        lists.adverbs.sort_by(|a, b| a.word.cmp(&b.word));
        lists.nouns.sort_by(|a, b| a.singular.cmp(&b.singular));
        lists.verbs.sort_by(|a, b| a.forms[0].cmp(&b.forms[0]));
        self.check_hand_themes(&lists)?;
        self.score(&mut lists)?;
        Ok(lists)
    }
}

impl Context<'_> {
    /// Gives every word its score (ADR-37): the formula of `rules.rs`, or [`SCORE_BOOST`] for a
    /// word on the boost list. A boost entry that is in no list is an error: it is a typo or a
    /// word a later filter dropped, and the list should say what it does.
    fn score(&self, lists: &mut Lists) -> Result<(), String> {
        let mut used: HashSet<String> = HashSet::new();
        let mut boosted = |word: &str, pos: char| {
            let hit = self.boost.boosts(word, pos);
            if hit {
                used.insert(word.to_owned());
                used.insert(format!("{pos}:{word}"));
            }
            hit
        };
        let level = |word: &str| self.levels.level(word).unwrap_or(80);
        for adjective in &mut lists.adjectives {
            adjective.score = if boosted(&adjective.word, 'a') {
                SCORE_BOOST
            } else {
                score(
                    &adjective.word,
                    level(&adjective.word),
                    class_points(&adjective.classes),
                )
            };
        }
        for adverb in &mut lists.adverbs {
            adverb.score = if boosted(&adverb.word, 'r') {
                SCORE_BOOST
            } else {
                score(&adverb.word, level(&adverb.word), 0)
            };
        }
        for noun in &mut lists.nouns {
            noun.score = if boosted(&noun.singular, 'n') {
                SCORE_BOOST
            } else {
                score(
                    &noun.singular,
                    level(&noun.singular),
                    kind_points(&noun.kinds),
                )
            };
        }
        for verb in &mut lists.verbs {
            verb.score = if boosted(&verb.forms[0], 'v') {
                SCORE_BOOST
            } else {
                score(&verb.forms[0], level(&verb.forms[0]), 0)
            };
        }
        for entry in self.boost.entries() {
            if !used.contains(entry) {
                return Err(format!(
                    "boost.txt: {entry:?} is in none of the lists (a typo, or a word the rules drop)"
                ));
            }
        }
        Ok(())
    }
}

/// The kinds and marks of one noun sense.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NounSense {
    pub kinds: Vec<&'static str>,
    pub plain: bool,
    pub mass: bool,
}

/// The label a definition starts with: `(slang)` gives `slang`, lowercased.
fn leading_label(definition: &str) -> Option<String> {
    let rest = definition.strip_prefix('(')?;
    let (label, _) = rest.split_once(')')?;
    Some(label.to_lowercase())
}

impl Lists {
    /// The adjective file's entry lines.
    pub fn adjective_lines(&self) -> Vec<String> {
        self.adjectives.iter().map(Adjective::line).collect()
    }

    /// The adverb file's entry lines.
    pub fn adverb_lines(&self) -> Vec<String> {
        self.adverbs
            .iter()
            .map(|a| format!("{} | {}", a.word, a.score))
            .collect()
    }

    /// The noun file's entry lines, grouped by main kind, each group with a comment line.
    pub fn noun_lines(&self) -> Vec<String> {
        let mut groups: BTreeMap<usize, Vec<&Noun>> = BTreeMap::new();
        for noun in &self.nouns {
            let main = KIND_ORDER
                .iter()
                .position(|k| *k == noun.kinds[0])
                .unwrap_or(0);
            groups.entry(main).or_default().push(noun);
        }
        let mut lines = Vec::new();
        for (main, nouns) in groups {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(format!("# {}", KIND_ORDER[main]));
            lines.extend(nouns.iter().map(|n| n.line()));
        }
        lines
    }

    pub fn verb_lines(&self) -> Vec<String> {
        self.verbs.iter().map(Verb::line).collect()
    }
}

impl Context<'_> {
    /// What the tool makes of a word, sense by sense, for `--explain`.
    pub fn explain(&self, word: &str) -> Vec<String> {
        let mut lines = Vec::new();
        for entry in self.wordnet.entries.iter().filter(|e| e.lemma == word) {
            lines.push(format!(
                "{} ({}), forms {:?}",
                entry.lemma, entry.pos, entry.forms
            ));
            for (index, sense) in entry.senses.iter().enumerate() {
                let synset = self.wordnet.synsets.get(&sense.synset);
                let verdict = match (entry.pos.as_str(), synset) {
                    ("n", _) => format!("{:?}", self.noun_sense(&sense.synset)),
                    (_, Some(s)) => format!("{:?}", self.common_exclusion(s)),
                    (_, None) => "unknown synset".into(),
                };
                lines.push(format!(
                    "  sense {index}: {} {:?} frames {:?}: {verdict}",
                    synset.map_or("?", |s| s.lexfile.as_str()),
                    synset.map_or("", |s| s.definition.as_str()),
                    sense.frames,
                ));
                if index == 0 {
                    lines.push(format!(
                        "    lineage: {}",
                        self.wordnet.lineage(&sense.synset).join(" < ")
                    ));
                }
            }
            if let Some(pos) = match entry.pos.as_str() {
                "n" => Some('n'),
                "a" | "s" => Some('a'),
                _ => None,
            } {
                for note in self.themes(entry, pos).1 {
                    lines.push(format!("    {note}"));
                }
            }
            let result = match entry.pos.as_str() {
                "n" => format!("{:?}", self.noun(entry).map(|n| n.line())),
                "v" => format!("{:?}", self.verb(entry).map(|v| v.line())),
                "a" | "s" => {
                    for note in self.classify(entry).1 {
                        lines.push(format!("    {note}"));
                    }
                    format!("{:?}", self.adjective(entry).map(|a| a.line()))
                }
                "r" => format!("{:?}", self.adverb(entry)),
                _ => "not used".into(),
            };
            lines.push(format!("  => {result}"));
        }
        if lines.is_empty() {
            lines.push(format!("{word:?} is not in WordNet"));
        }
        lines
    }
}

impl Context<'_> {
    /// The themes of an entry (ADR-41) and the facts behind them (`--explain`): the line of the
    /// hand file for the word as this part of speech when there is one, else what the
    /// dictionary gives through [`RULES`].
    pub fn themes(&self, entry: &Entry, pos: char) -> (Vec<&'static str>, Vec<String>) {
        if let Some(hand) = self
            .themes
            .iter()
            .find(|h| h.pos == pos && h.word == entry.lemma)
        {
            let note = format!(
                "themes by hand: {} ({})",
                if hand.themes.is_empty() {
                    "none".to_owned()
                } else {
                    hand.themes.join(" ")
                },
                hand.reason
            );
            return (hand.themes.clone(), vec![note]);
        }
        let found = self.wordnet.themes_by(entry, themes::RULES);
        let notes = found
            .iter()
            .map(|f| format!("theme {} by {}: {}", f.theme, f.source.name(), f.because))
            .collect();
        (found.iter().map(|f| f.theme).collect(), notes)
    }

    /// Checks the hand file against the lists: every line is a word of the list of its part of
    /// speech, so a line never goes stale.
    fn check_hand_themes(&self, lists: &Lists) -> Result<(), String> {
        let missing: Vec<String> = self
            .themes
            .iter()
            .filter(|hand| match hand.pos {
                'n' => !lists.nouns.iter().any(|n| n.singular == hand.word),
                _ => !lists.adjectives.iter().any(|a| a.word == hand.word),
            })
            .map(|hand| format!("{}:{}", hand.pos, hand.word))
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "themes.txt: {} are in no list (a typo, or words the rules drop)",
                missing.join(", ")
            ))
        }
    }
}
