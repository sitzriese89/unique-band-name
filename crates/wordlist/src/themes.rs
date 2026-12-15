//! The themes of a word (M8.4, ADR-41): a small fixed list of worlds (sea, night, forest, ...)
//! that nouns and adjectives belong to, so core can draw most of a name from one world.
//! Four sources, strongest first: the hand-written `themes.txt`, the hypernyms and the
//! field (domain topic) of the first two senses ([`THEME_SENSES`]), and keywords in the definition
//! of the first sense. A word
//! may have none, and it stays usable.

use std::collections::HashSet;

use crate::classes::{clause_words, keyword_matches};
use crate::wordnet::{Entry, Synset, WordNet};

/// The committed hand file, compiled in.
pub const COMMITTED: &str = include_str!("../themes.txt");

/// The themes, in the order core knows them (`THEME_NAMES` there).
pub const THEME_ORDER: [&str; 10] = [
    "sea", "night", "forest", "fire", "winter", "decay", "sacred", "machine", "space", "desert",
];

/// How many senses count for hypernyms and fields: `oak` is first the wood, then the tree. The
/// keywords read the first only.
pub const THEME_SENSES: usize = 2;

/// The most themes a word gets from the dictionary. The hand file may give more.
pub const MAX_THEMES: usize = 2;

/// What puts a word in a theme.
pub struct Rule {
    pub theme: &'static str,
    /// Lemmas of ancestors through hypernyms: a sense below one of them is in the theme.
    pub hypernyms: &'static [&'static str],
    /// Lemmas of the fields (domain topics) a sense belongs to.
    pub domains: &'static [&'static str],
    /// Words of the first clause of the definition; a `*` at the end matches the start of a word.
    pub keywords: &'static [&'static str],
}

/// The rules of the committed themes. They were chosen by reading the words each one gives
/// (ADR-41); a word they get wrong goes in `themes.txt`.
pub const RULES: &[Rule] = &[
    Rule {
        theme: "sea",
        hypernyms: &[
            "sea",
            "ocean",
            "cetacean",
            "seabird",
            "shellfish",
            "bivalve",
            "crustacean",
            "ship",
            "boat",
            "sailing vessel",
            "seaport",
            "marine mammal",
            "sailor",
        ],
        domains: &["nautical"],
        keywords: &[
            "marine",
            "nautical",
            "maritime",
            "naval",
            "oceanic",
            "seafaring",
            "seaside",
            "seashore",
            "seawater",
            "ship*",
            "sail*",
            "ocean*",
            "sea",
            "seas",
        ],
    },
    Rule {
        theme: "night",
        hypernyms: &["night", "twilight"],
        domains: &[],
        keywords: &[
            "night",
            "nights",
            "nocturnal",
            "nighttime",
            "midnight",
            "dusk",
            "twilight",
            "moonlight",
            "moonlit",
        ],
    },
    Rule {
        theme: "forest",
        hypernyms: &[
            "tree",
            "woody plant",
            "shrub",
            "conifer",
            "forest",
            "woodland",
            "fern",
            "moss",
            "fungus",
        ],
        domains: &["forestry"],
        keywords: &[
            "forest*",
            "woodland*",
            "woods",
            "jungle",
            "thicket",
            "moss*",
            "fern*",
            "mushroom*",
            "foliage",
        ],
    },
    Rule {
        theme: "fire",
        hypernyms: &["fire", "flame", "combustion", "fuel", "volcano", "burning"],
        domains: &[],
        keywords: &[
            "fire",
            "fires",
            "flame*",
            "burn",
            "burns",
            "burning",
            "burnt",
            "blaz*",
            "ember*",
            "smolder*",
            "smoulder*",
            "volcan*",
            "lava",
            "spark*",
            "fiery",
            "scorch*",
            "ignite*",
            "inferno",
            "incandescent",
        ],
    },
    Rule {
        theme: "winter",
        hypernyms: &["winter", "snow", "ice", "frost"],
        domains: &[],
        keywords: &[
            "winter*",
            "snow*",
            "ice",
            "icy",
            "frost*",
            "frozen",
            "freez*",
            "arctic",
            "polar",
            "glacier*",
            "blizzard*",
            "sleet",
            "frigid",
            "icicle*",
        ],
    },
    Rule {
        theme: "decay",
        hypernyms: &[
            "decay",
            "decomposition",
            "rot",
            "ruin",
            "corpse",
            "grave",
            "mold",
        ],
        domains: &[],
        keywords: &[
            "decay*",
            "decompos*",
            "rot",
            "rots",
            "rotten",
            "rotting",
            "rusty",
            "rusted",
            "ruin*",
            "wither*",
            "crumbl*",
            "mold",
            "mould",
            "moldy",
            "corpse*",
            "grave*",
            "tomb*",
            "decrepit",
            "dilapidated",
            "derelict",
            "putrid",
            "putrefy*",
            "fester*",
            "tarnish*",
            "skeleton",
        ],
    },
    Rule {
        theme: "sacred",
        hypernyms: &[
            "religious person",
            "place of worship",
            "religious ceremony",
            "deity",
            "saint",
            "angel",
            "church",
        ],
        domains: &[
            "religion",
            "christianity",
            "theology",
            "judaism",
            "islam",
            "buddhism",
            "hinduism",
        ],
        keywords: &[
            "holy",
            "sacred",
            "divine",
            "god",
            "gods",
            "goddess*",
            "saint*",
            "angel*",
            "prayer*",
            "pray*",
            "church*",
            "temple*",
            "worship*",
            "religio*",
            "spiritual*",
            "heaven*",
            "bless*",
            "hallowed",
            "devout",
            "priest*",
            "monk",
            "monks",
            "altar*",
            "demon*",
            "devil*",
            "hell",
            "sacrament*",
            "pious",
        ],
    },
    Rule {
        theme: "machine",
        hypernyms: &[
            "machine",
            "engine",
            "motor",
            "motor vehicle",
            "robot",
            "automaton",
            "computer",
        ],
        domains: &["computing", "electronics"],
        keywords: &[
            "machine*",
            "mechanical",
            "engine*",
            "motor*",
            "electric*",
            "electronic*",
            "robot*",
            "gear*",
            "circuit*",
            "clockwork",
            "metallic",
        ],
    },
    Rule {
        theme: "space",
        hypernyms: &[
            "celestial body",
            "planet",
            "galaxy",
            "constellation",
            "spacecraft",
            "universe",
            "comet",
        ],
        domains: &["astronomy", "astronautics"],
        keywords: &[
            "star",
            "stars",
            "stellar",
            "planet*",
            "galax*",
            "cosmic",
            "cosmos",
            "universe",
            "orbit*",
            "lunar",
            "solar",
            "celestial",
            "comet*",
            "asteroid*",
            "eclipse*",
            "astronom*",
            "moon",
            "moons",
            "interstellar",
            "nebula*",
            "meteor*",
        ],
    },
    Rule {
        theme: "desert",
        hypernyms: &["desert", "dune", "cactus", "succulent", "scorpion", "camel"],
        domains: &[],
        keywords: &[
            "desert*",
            "arid",
            "dune*",
            "drought",
            "cactus",
            "cacti",
            "oasis",
            "parched",
            "camel*",
            "scorpion*",
            "mirage",
            "canyon*",
            "mesa",
            "sandstorm*",
        ],
    },
];

/// Where the themes of a word came from, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// `themes.txt`.
    Hand,
    /// An ancestor of one of the first [`THEME_SENSES`] senses.
    Hypernym,
    /// The field of one of the first [`THEME_SENSES`] senses.
    Domain,
    /// A keyword of the definition of the first sense.
    Keyword,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Hand => "hand file",
            Source::Hypernym => "hypernym",
            Source::Domain => "domain",
            Source::Keyword => "definition keyword",
        }
    }
}

/// One line of the hand file: the themes of one word as one part of speech, set by hand, and
/// why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandTheme {
    /// `n` or `a`.
    pub pos: char,
    pub word: String,
    /// Empty when the line takes the word's themes away (`none`).
    pub themes: Vec<&'static str>,
    pub reason: String,
}

/// Reads the hand file: `pos:word | themes`, with a reason as a third field when you want one, each
/// word once per part of speech, each theme known. `none` instead of themes gives the word no
/// theme and needs a reason.
pub fn parse(text: &str) -> Result<Vec<HandTheme>, String> {
    let mut found: Vec<HandTheme> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        let (entry, themes, reason) = match fields[..] {
            [entry, themes] => (entry, themes, ""),
            [entry, themes, reason] => (entry, themes, reason),
            _ => return Err(format!("{line:?}: expected `pos:word | themes [| reason]`")),
        };
        let (pos, word) = match entry.split_once(':') {
            Some(("n", word)) => ('n', word),
            Some(("a", word)) => ('a', word),
            _ => return Err(format!("{line:?}: the entry is n:word or a:word")),
        };
        if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(format!("{line:?}: the word is not lowercase ASCII letters"));
        }
        if themes == "none" && reason.is_empty() {
            return Err(format!("{line:?}: a line with `none` needs a reason"));
        }
        if found.iter().any(|h| h.pos == pos && h.word == word) {
            return Err(format!("{entry:?} twice in the hand file"));
        }
        let themes = if themes == "none" {
            Vec::new()
        } else {
            parse_themes(themes).map_err(|e| format!("{line:?}: {e}"))?
        };
        found.push(HandTheme {
            pos,
            word: word.to_owned(),
            themes,
            reason: reason.to_owned(),
        });
    }
    Ok(found)
}

/// Space-separated themes: at least one, each known and once, in the order of [`THEME_ORDER`].
pub fn parse_themes(field: &str) -> Result<Vec<&'static str>, String> {
    let mut themes = Vec::new();
    for name in field.split_whitespace() {
        let theme = THEME_ORDER
            .iter()
            .find(|t| **t == name)
            .ok_or_else(|| format!("{name:?} is not a theme"))?;
        if themes.contains(theme) {
            return Err(format!("{name:?} twice"));
        }
        themes.push(*theme);
    }
    if themes.is_empty() {
        return Err("a word needs a theme".into());
    }
    Ok(in_order(themes))
}

/// Orders themes as [`THEME_ORDER`].
pub fn in_order(mut themes: Vec<&'static str>) -> Vec<&'static str> {
    themes.sort_by_key(|t| THEME_ORDER.iter().position(|o| o == t));
    themes
}

/// A theme of a word with what gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub theme: &'static str,
    pub source: Source,
    /// The lemma, field or keyword that matched.
    pub because: String,
}

impl WordNet {
    /// The themes the dictionary gives an entry through `rules`, from its first two senses (keywords from the first): for each
    /// theme the strongest source that applies (hypernym, then field, then keyword), then the
    /// [`MAX_THEMES`] with the strongest source stay (a tie goes to the theme listed first in
    /// `rules`).
    pub fn themes_by(&self, entry: &Entry, rules: &[Rule]) -> Vec<Found> {
        let Some(first) = entry
            .senses
            .first()
            .and_then(|s| self.synsets.get(&s.synset))
        else {
            return Vec::new();
        };
        let senses: Vec<(&str, &Synset)> = entry
            .senses
            .iter()
            .take(THEME_SENSES)
            .filter_map(|s| Some((s.synset.as_str(), self.synsets.get(&s.synset)?)))
            .collect();
        let words = clause_words(&first.definition);
        let mut found: Vec<Found> = Vec::new();
        for rule in rules {
            let by_hypernym = rule
                .hypernyms
                .iter()
                .find(|lemma| senses.iter().any(|(id, _)| self.is_a_proper(id, lemma)));
            let by_domain = rule
                .domains
                .iter()
                .find(|field| senses.iter().any(|(_, s)| self.in_domain(s, &[field])));
            let by_keyword = rule
                .keywords
                .iter()
                .find(|keyword| words.iter().any(|word| keyword_matches(keyword, word)));
            let hit = by_hypernym
                .map(|l| (Source::Hypernym, *l))
                .or(by_domain.map(|f| (Source::Domain, *f)))
                .or(by_keyword.map(|k| (Source::Keyword, *k)));
            if let Some((source, because)) = hit {
                found.push(Found {
                    theme: rule.theme,
                    source,
                    because: because.to_owned(),
                });
            }
        }
        found.sort_by_key(|f| f.source);
        found.truncate(MAX_THEMES);
        found.sort_by_key(|f| THEME_ORDER.iter().position(|o| *o == f.theme));
        found
    }

    /// Whether an ancestor of the synset, not the synset itself, has the lemma: a `wolf` is
    /// below `canine`, and `canine` itself is not below `canine`.
    fn is_a_proper(&self, synset: &str, lemma: &str) -> bool {
        let Some(start) = self.synsets.get(synset) else {
            return false;
        };
        let mut seen = HashSet::new();
        let mut todo: Vec<&str> = start.hypernyms.iter().map(String::as_str).collect();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(ancestor) = self.synsets.get(id) else {
                continue;
            };
            if self.lemmas(ancestor).any(|l| l == lemma) {
                return true;
            }
            todo.extend(ancestor.hypernyms.iter().map(String::as_str));
        }
        false
    }
}

/// The trailing field of a list line: ` | sea night`, or nothing for a word without themes.
pub fn field(themes: &[&str]) -> String {
    if themes.is_empty() {
        String::new()
    } else {
        format!(" | {}", themes.join(" "))
    }
}
