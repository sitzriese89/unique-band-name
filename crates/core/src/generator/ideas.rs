//! The ideas (`ideas.txt`, ADR-47): their words and templates, and the parser of the file. The
//! header of the file explains its format.

use std::sync::OnceLock;

use super::level::Level;

/// The ideas, their word lists and their templates.
const IDEAS_TXT: &str = include_str!("../../ideas.txt");

/// What a slot takes: which form of the word to include fits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A singular noun.
    Noun,
    /// A plural noun.
    Plural,
    Adjective,
    /// The plain form of a verb.
    Verb,
    /// The past form of a verb.
    Past,
    /// A noun that is a place: no typed word goes there but one of the list.
    Place,
}

impl Kind {
    const ALL: [(&'static str, Kind); 6] = [
        ("noun", Kind::Noun),
        ("plural", Kind::Plural),
        ("adjective", Kind::Adjective),
        ("verb", Kind::Verb),
        ("past", Kind::Past),
        ("place", Kind::Place),
    ];
}

/// A word of a list.
#[derive(Debug)]
pub(super) struct Word {
    /// As written in names.
    pub(super) text: &'static str,
    /// Marked with `*`: no skin colour comes directly before it.
    pub(super) person: bool,
}

#[derive(Debug)]
pub(super) struct List {
    pub(super) name: &'static str,
    pub(super) kind: Kind,
    pub(super) words: Vec<Word>,
}

/// A part of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Fixed(&'static str),
    /// A slot, by the index of its list in the idea.
    Slot(usize),
}

#[derive(Debug)]
pub(super) struct Template {
    /// The level of every name of the template: each token is one word (ADR-44).
    pub(super) level: Level,
    pub(super) tokens: Vec<Token>,
}

#[derive(Debug)]
pub(super) struct Idea {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) example: &'static str,
    pub(super) weight: u64,
    /// Its names are invented words (ADR-46); it has no lists and no templates.
    pub(super) invented: bool,
    pub(super) lists: Vec<List>,
    pub(super) templates: Vec<Template>,
}

impl Template {
    /// Whether it is a whole name (ADR-49): no slot, only the words as they stand.
    pub(super) fn is_whole(&self) -> bool {
        self.tokens.iter().all(|t| matches!(t, Token::Fixed(_)))
    }
}

impl Idea {
    /// Whether the idea has the whole name `name`, whatever the case.
    fn has_whole(&self, name: &str) -> bool {
        self.templates.iter().filter(|t| t.is_whole()).any(|t| {
            let words = t.tokens.iter().filter_map(|token| match token {
                Token::Fixed(word) => Some(*word),
                Token::Slot(_) => None,
            });
            words
                .map(str::to_ascii_lowercase)
                .eq(name.split_whitespace().map(str::to_ascii_lowercase))
        })
    }

    /// Whether the idea makes names of `level`, for some seed.
    pub(super) fn has_level(&self, level: Level) -> bool {
        if self.invented {
            level == Level::One
        } else {
            self.templates.iter().any(|t| t.level == level)
        }
    }
}

/// The compiled-in ideas, parsed once.
pub(super) fn table() -> &'static [Idea] {
    static IDEAS: OnceLock<Vec<Idea>> = OnceLock::new();
    IDEAS.get_or_init(|| parse(IDEAS_TXT).unwrap_or_else(|e| panic!("ideas.txt: {e}")))
}

/// Parses the text of an ideas file. An error names its line.
pub(super) fn parse(text: &'static str) -> Result<Vec<Idea>, String> {
    let mut ideas: Vec<Idea> = Vec::new();
    // The line each idea starts on, for what is only known at its end.
    let mut starts = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        parse_line(line, &mut ideas).map_err(|error| format!("line {number}: {error}"))?;
        if starts.len() < ideas.len() {
            starts.push(number);
        }
    }
    for (idea, number) in ideas.iter().zip(starts) {
        check_idea(idea).map_err(|error| format!("line {number}: {error}"))?;
    }
    Ok(ideas)
}

/// What only the whole of an idea shows.
fn check_idea(idea: &Idea) -> Result<(), String> {
    if idea.invented {
        if !idea.lists.is_empty() || !idea.templates.is_empty() {
            return Err(format!("{}: `invented` has no lists or templates", idea.id));
        }
        return Ok(());
    }
    if idea.templates.is_empty() {
        return Err(format!("{}: no template", idea.id));
    }
    let used = |index| {
        idea.templates
            .iter()
            .any(|t| t.tokens.contains(&Token::Slot(index)))
    };
    match (0..idea.lists.len()).find(|&index| !used(index)) {
        Some(index) => Err(format!(
            "{}: the list {:?} is in no template",
            idea.id, idea.lists[index].name
        )),
        None => Ok(()),
    }
}

fn parse_line(line: &'static str, ideas: &mut Vec<Idea>) -> Result<(), String> {
    let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
    if first == "idea" {
        let idea = parse_idea(rest)?;
        if ideas.iter().any(|other| other.id == idea.id) {
            return Err(format!("the id {:?} is there twice", idea.id));
        }
        ideas.push(idea);
        return Ok(());
    }
    if ideas.is_empty() {
        return Err("expected `idea` first".into());
    }
    if first == "whole" {
        let (template, name) = parse_whole(rest)?;
        if ideas.iter().any(|idea| idea.has_whole(name)) {
            return Err(format!("the name {name:?} is there twice"));
        }
        ideas
            .last_mut()
            .expect("checked above")
            .templates
            .push(template);
        return Ok(());
    }
    let idea = ideas.last_mut().expect("checked above");
    match first {
        "invented" if rest.is_empty() => idea.invented = true,
        "phrase" | "clause" => {
            idea.templates
                .push(parse_template(rest, first == "clause", &idea.lists)?)
        }
        _ => {
            let kind = Kind::ALL
                .iter()
                .find(|(name, _)| *name == first)
                .map(|&(_, kind)| kind)
                .ok_or_else(|| format!("unknown line {first:?}"))?;
            let list = parse_list(rest, kind)?;
            if idea.lists.iter().any(|other| other.name == list.name) {
                return Err(format!("the list {:?} is there twice", list.name));
            }
            idea.lists.push(list);
        }
    }
    Ok(())
}

/// `<id> | <label> | <example> | <weight>`.
fn parse_idea(text: &'static str) -> Result<Idea, String> {
    let fields: Vec<&str> = text.split('|').map(str::trim).collect();
    let [id, label, example, weight] = fields[..] else {
        return Err("expected `idea id | label | example | weight`".into());
    };
    let kebab = id
        .split('-')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase()));
    if !kebab {
        return Err(format!("the id {id:?} is not kebab-case"));
    }
    if label.is_empty() || example.is_empty() {
        return Err("an idea needs a label and an example".into());
    }
    let weight = match weight.parse() {
        Ok(weight @ 1..=100) => weight,
        _ => {
            return Err(format!(
                "the weight {weight:?} is not a number from 1 to 100"
            ));
        }
    };
    Ok(Idea {
        id,
        label,
        example,
        weight,
        invented: false,
        lists: Vec::new(),
        templates: Vec::new(),
    })
}

/// `<name> = <word> <word> ...`, after the kind.
fn parse_list(text: &'static str, kind: Kind) -> Result<List, String> {
    let (name, words) = text.split_once('=').ok_or("expected `name = words`")?;
    let name = name.trim();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(format!("the list name {name:?} is not a lowercase word"));
    }
    let mut list = List {
        name,
        kind,
        words: Vec::new(),
    };
    for word in words.split_whitespace() {
        let (text, person) = word
            .strip_suffix('*')
            .map_or((word, false), |text| (text, true));
        check_word(text)?;
        if list.words.iter().any(|other| other.text == text) {
            return Err(format!("{text:?} is twice in the list"));
        }
        list.words.push(Word { text, person });
    }
    if list.words.is_empty() {
        return Err("the list is empty".into());
    }
    Ok(list)
}

/// A word of a list: ASCII letters only, so it can be sent back as the word to include.
fn check_word(word: &str) -> Result<(), String> {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphabetic()) {
        Ok(())
    } else {
        Err(format!("{word:?} is not a word of letters"))
    }
}

/// The words of a template.
fn parse_template(text: &'static str, clause: bool, lists: &[List]) -> Result<Template, String> {
    let tokens = text
        .split_whitespace()
        .map(|word| {
            match word
                .strip_prefix('{')
                .and_then(|rest| rest.strip_suffix('}'))
            {
                Some(name) => lists
                    .iter()
                    .position(|list| list.name == name)
                    .map(Token::Slot)
                    .ok_or_else(|| format!("no list {name:?} above in this idea")),
                None => check_fixed_word(word).map(|()| Token::Fixed(word)),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !tokens.iter().any(|token| matches!(token, Token::Slot(_))) {
        return Err("a template needs a slot; a whole name starts with `whole`".into());
    }
    let level = level_of(tokens.len(), clause)?;
    Ok(Template { level, tokens })
}

/// A whole name, after `whole`: `phrase <name>` or `clause <name>`. Returns its template and
/// the name.
fn parse_whole(text: &'static str) -> Result<(Template, &'static str), String> {
    let expected = "expected `whole phrase <name>` or `whole clause <name>`";
    let (group, name) = text.split_once(' ').ok_or(expected)?;
    let clause = match group {
        "phrase" => false,
        "clause" => true,
        _ => return Err(expected.into()),
    };
    let name = name.trim();
    let tokens = name
        .split_whitespace()
        .map(|word| check_fixed_word(word).map(|()| Token::Fixed(word)))
        .collect::<Result<Vec<_>, _>>()?;
    let level = level_of(tokens.len(), clause)?;
    Ok((Template { level, tokens }, name))
}

/// A fixed word of a template or a word of a whole name: ASCII letters, with apostrophes between
/// them. It is never sent back as the word to include, so it may have what [`check_word`]
/// refuses.
fn check_fixed_word(word: &str) -> Result<(), String> {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    if letter(word.chars().next())
        && letter(word.chars().last())
        && word.chars().all(|c| c.is_ascii_alphabetic() || c == '\'')
    {
        Ok(())
    } else {
        Err(format!("{word:?} is not a word of letters and apostrophes"))
    }
}

/// The level of a template of `words` words (ADR-44).
fn level_of(words: usize, clause: bool) -> Result<Level, String> {
    match words {
        1 => Ok(Level::One),
        2 => Ok(Level::Short),
        3.. if clause => Ok(Level::Sentence),
        3..=5 => Ok(Level::Phrase),
        words => Err(format!("a phrase of {words} words has no level")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_in_file_parses() {
        if let Err(error) = parse(IDEAS_TXT) {
            panic!("ideas.txt: {error}");
        }
    }

    #[test]
    fn the_ten_ideas_are_there_and_their_weights_add_up_to_a_hundred() {
        let ids: Vec<&str> = table().iter().map(|idea| idea.id).collect();
        assert_eq!(
            ids,
            [
                "invented-word",
                "sunny-side",
                "colour-and-taste",
                "small-story",
                "state-falling-apart",
                "clash",
                "world",
                "unfinished-scene",
                "shifted-saying",
                "found-phrase",
            ]
        );
        assert_eq!(table().iter().map(|idea| idea.weight).sum::<u64>(), 100);
    }

    #[test]
    fn a_template_takes_its_level_from_its_words_and_its_group() {
        let ideas = parse(
            "idea a | A | A | 1\nnoun x = Ash*\nphrase {x} {x}\nphrase {x} of {x}\nclause {x} of {x}",
        )
        .unwrap();
        let levels: Vec<Level> = ideas[0].templates.iter().map(|t| t.level).collect();
        assert_eq!(levels, [Level::Short, Level::Phrase, Level::Sentence]);
        assert!(ideas[0].lists[0].words[0].person);
    }

    #[test]
    fn a_place_list_is_a_kind_of_its_own() {
        let ideas = parse("idea a | A | A | 1\nplace x = Moon\nphrase At the {x}").unwrap();
        assert_eq!(ideas[0].lists[0].kind, Kind::Place);
    }

    #[test]
    fn a_whole_name_is_a_template_without_a_slot() {
        let ideas = parse(
            "idea a | A | A | 1\nwhole phrase Lemon Zest\nwhole phrase A Wolf in Wolf's Clothing\n\
             whole clause Don't Stop the Sunrise\nwhole clause Out of Sight Out of Time",
        )
        .unwrap();
        let levels: Vec<Level> = ideas[0].templates.iter().map(|t| t.level).collect();
        assert_eq!(
            levels,
            [
                Level::Short,
                Level::Phrase,
                Level::Sentence,
                Level::Sentence
            ]
        );
        assert_eq!(
            ideas[0].templates[0].tokens,
            [Token::Fixed("Lemon"), Token::Fixed("Zest")]
        );
        assert_eq!(ideas[0].templates[1].tokens[3], Token::Fixed("Wolf's"));
    }

    /// A fixed word is never sent back as the word to include, so it may have an apostrophe.
    #[test]
    fn a_fixed_word_of_a_template_may_have_an_apostrophe() {
        let ideas = parse("idea a | A | A | 1\nverb v = Sing\nclause Robots Can't {v}").unwrap();
        assert_eq!(ideas[0].templates[0].tokens[1], Token::Fixed("Can't"));
        assert!(!ideas[0].templates[0].is_whole());
    }

    #[test]
    fn a_bad_whole_line_is_an_error_with_its_number() {
        let cases: [(&str, usize); 13] = [
            ("idea a | A | A | 1\nwhole Lemon Zest", 2),
            ("idea a | A | A | 1\nwhole phrase", 2),
            ("idea a | A | A | 1\nwhole verb Lemon Zest", 2),
            (
                "idea a | A | A | 1\nnoun x = Ash\nwhole phrase Lemon {x}",
                3,
            ),
            ("idea a | A | A | 1\nwhole phrase Lemon-Zest Pie", 2),
            ("idea a | A | A | 1\nwhole phrase 'Tis Zest", 2),
            ("idea a | A | A | 1\nwhole phrase Kings' Zest", 2),
            // Six words are a clause.
            (
                "idea a | A | A | 1\nwhole phrase Out of Sight Out of Time",
                2,
            ),
            // The same whole name twice, in one idea or two, whatever the case.
            (
                "idea a | A | A | 1\nwhole phrase Lemon Zest\nwhole clause Lemon Zest",
                3,
            ),
            (
                "idea a | A | A | 1\nwhole phrase Lemon Zest\nidea b | B | B | 1\nwhole phrase lemon zest",
                4,
            ),
            // A list takes no apostrophe, and a fixed word only between letters.
            ("idea a | A | A | 1\nnoun x = Wolf's\nphrase {x}", 2),
            ("idea a | A | A | 1\nnoun x = Ash\nphrase 'Tis {x}", 3),
            ("idea a | A | A | 1\nnoun x = Ash\nphrase Kings' {x}", 3),
        ];
        for (text, line) in cases {
            let error = parse(text).expect_err(text);
            assert!(
                error.starts_with(&format!("line {line}: ")),
                "{text:?}: {error}"
            );
        }
    }

    #[test]
    fn a_bad_line_is_an_error_with_its_number() {
        let cases: [(&str, usize); 16] = [
            ("noun x = Ash", 1),
            ("idea a | A | A\n", 1),
            ("idea A | A | A | 1", 1),
            ("idea a | A | A | 0", 1),
            ("idea a | A | A | 1\nnoun x = Ash\nidea a | A | A | 1", 3),
            ("idea a | A | A | 1\n\n# c\nverbs x = Ash", 4),
            ("idea a | A | A | 1\nnoun x Ash", 2),
            ("idea a | A | A | 1\nnoun x =", 2),
            ("idea a | A | A | 1\nnoun x = Ash Ash", 2),
            ("idea a | A | A | 1\nnoun x = Old-Ash", 2),
            ("idea a | A | A | 1\nnoun x = Ash\nnoun x = Oak", 3),
            ("idea a | A | A | 1\nnoun x = Ash\nphrase {y}", 3),
            ("idea a | A | A | 1\nnoun x = Ash\nphrase Ash", 3),
            ("idea a | A | A | 1\nnoun x = Ash\nphrase A b c d e {x}", 3),
            // Known at the end of the idea: the number of its first line.
            ("# c\nidea a | A | A | 1\nnoun x = Ash", 2),
            (
                "idea a | A | A | 1\nnoun x = Ash\nnoun y = Oak\nphrase {x}",
                1,
            ),
        ];
        for (text, line) in cases {
            let error = parse(text).expect_err(text);
            assert!(
                error.starts_with(&format!("line {line}: ")),
                "{text:?}: {error}"
            );
        }
    }
}
