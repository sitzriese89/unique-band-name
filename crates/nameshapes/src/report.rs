//! The report: a short markdown file with the top templates, the share the patterns cover, and
//! the words behind the shapes.

use std::fmt::Write;

use crate::dump::{DUMP_SHA256, DUMP_URL, DUMP_VERSION, Rows};
use crate::shapes::{Counts, Survey, TARGETS};

/// How many templates the tables list.
const TOP_TEMPLATES: usize = 40;
const TOP_UNCOVERED: usize = 25;
/// How many words of each class are listed.
const TOP_WORDS: usize = 30;
const TOP_UNKNOWN: usize = 60;
const TOP_MODIFIERS: usize = 120;

/// The classes whose words are listed, with what they are.
const WORD_CLASSES: [(&str, &str); 9] = [
    ("Adj", "adjectives"),
    ("Noun", "nouns, singular"),
    ("Nouns", "nouns, plural"),
    ("Verb", "verbs, any form"),
    ("Agents", "plural agent nouns made from a verb"),
    ("Cmp", "comparatives made from an adjective"),
    ("Sup", "superlatives made from an adjective"),
    ("Adjs", "adjectives written as a plural"),
    ("Ord", "ordinals"),
];

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "0.0%".into();
    }
    format!("{:.1}%", part as f64 * 100.0 / whole as f64)
}

fn examples(count: &crate::shapes::Count) -> String {
    count.examples.join(", ")
}

fn template_table(out: &mut String, counts: &Counts, limit: usize, whole: usize) {
    out.push_str("| Template | Names | Share | Examples |\n|---|---:|---:|---|\n");
    for (template, count) in counts.top(limit) {
        let _ = writeln!(
            out,
            "| `{template}` | {} | {} | {} |",
            count.count,
            percent(count.count, whole),
            examples(count)
        );
    }
    out.push('\n');
}

/// Writes the report for a survey of a dump.
pub fn render(survey: &Survey, rows: &Rows) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# The shapes of real band names\n\n\
         Written by `cargo run -p nameshapes` (M8.5, ADR-43); do not edit by hand. It counts how the\n\
         names of groups in a MusicBrainz data dump are built, word by word, with the generator's own\n\
         word lists, to choose the shapes the generator should make and how often (SPEC §6.5).\n"
    );
    let _ = writeln!(
        out,
        "## The dump\n\n\
         - {DUMP_VERSION}: `{DUMP_URL}`\n\
         - SHA-256 `{DUMP_SHA256}`\n\
         - Core data, CC0. Only the `artist` table is read. {} artists, {} of them groups.\n\
         - A name is looked at once (case ignored) if it is 1 to 5 words of plain letters with an\n\
           \x20\x20apostrophe at most: no accents, digits, punctuation or acronyms. **{} names** are left.\n\
         - The sample dump holds only a part of MusicBrainz, and many of its names are not English, so\n\
           \x20\x20the counts are small and the shares are for the shape of a name, not for how often a\n\
           \x20\x20shape is used in the world. The share the patterns cover is for the patterns of this commit.\n",
        rows.artists, rows.groups, survey.names
    );
    let _ = writeln!(
        out,
        "## How a word is tagged\n\n\
         Every word is lowercased and looked up in the generator's lists (`crates/core/words`):\n\
         `Noun` and `Nouns` (singular and plural; `Noun:creature` with the first kind in the fine\n\
         view), `Adj`, `Adv`, `Verb.base`, `Verb.3rd`, `Verb.past`, `Verb.ing`. Besides these:\n\
         `Pron` (I, we, you, they, she, he), `Num` and `Ord` (seven, seventh), `Noun's`, `Compound`\n\
         (two listed nouns in one word), and the words the lists have no form for, made from a\n\
         listed one: `Agent`/`Agents` (a verb with -er: wanderers), `Cmp` and `Sup` (an adjective with\n\
         -er and -est: colder, coldest), `Adjs` (an adjective with -s: hollows). Closed words (the, of,\n\
         and, than, who, nobody, …) stand for themselves, and a word in no list is `?`. A word in\n\
         several lists has all its tags and shows its first in a template (noun, adjective,\n\
         verb, then the made forms).\n"
    );
    let _ = writeln!(
        out,
        "## What the patterns cover\n\n\
         - Names with every word tagged (no `?`): **{}** of {} ({}).\n\
         - Names that have the shape of at least one pattern of the generator: **{}** ({}); among the\n\
           \x20\x20tagged names **{}** of {} ({}). A shape means the same words in the same order and forms;\n\
           \x20\x20the kinds of noun and the uses of verb are not checked, so this is an upper bound.\n\
         - Different templates: {}.\n",
        survey.known,
        survey.names,
        percent(survey.known, survey.names),
        survey.covered,
        percent(survey.covered, survey.names),
        survey.covered_known,
        survey.known,
        percent(survey.covered_known, survey.known),
        survey.templates.len()
    );
    let _ = writeln!(out, "## The shapes M8.5 considers\n");
    out.push_str("| Shape | Names | Share of all | Examples |\n|---|---:|---:|---|\n");
    for (target, counts) in TARGETS.iter().zip(&survey.targets) {
        let total: usize = counts.top(usize::MAX).iter().map(|(_, c)| c.count).sum();
        let samples: Vec<String> = counts
            .top(3)
            .iter()
            .flat_map(|(_, c)| c.examples.first().cloned())
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            target.label,
            total,
            percent(total, survey.names),
            samples.join(", ")
        );
    }
    out.push('\n');
    let _ = writeln!(out, "## The top templates, all names\n");
    template_table(&mut out, &survey.templates, TOP_TEMPLATES, survey.names);
    let _ = writeln!(out, "## The top templates, names with every word tagged\n");
    template_table(
        &mut out,
        &survey.known_templates,
        TOP_TEMPLATES,
        survey.known,
    );
    let _ = writeln!(
        out,
        "## The top templates no pattern covers (every word tagged)\n"
    );
    template_table(&mut out, &survey.uncovered, TOP_UNCOVERED, survey.known);
    let _ = writeln!(
        out,
        "## The shapes with a noun kind: the top of the fine view\n"
    );
    template_table(&mut out, &survey.fine, TOP_TEMPLATES, survey.names);
    let _ = writeln!(out, "## How many names have the shape of each pattern\n");
    out.push_str("| Pattern | Names | Share |\n|---|---:|---:|\n");
    let mut per_pattern: Vec<_> = survey.per_pattern.iter().collect();
    per_pattern.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (id, count) in per_pattern {
        let _ = writeln!(
            out,
            "| `{id}` | {count} | {} |",
            percent(*count, survey.names)
        );
    }
    out.push('\n');
    let _ = writeln!(out, "## The most common words by class\n");
    for (class, what) in WORD_CLASSES {
        let Some(counts) = survey.words.get(class) else {
            continue;
        };
        let words: Vec<String> = counts
            .top(TOP_WORDS)
            .iter()
            .map(|(word, count)| format!("{word} {}", count.count))
            .collect();
        let _ = writeln!(out, "- **{what}** ({class}): {}", words.join(", "));
    }
    let _ = writeln!(
        out,
        "\n## Idioms: words in front of a noun, and words in no list\n"
    );
    let list = |counts: &Counts, limit: usize| {
        counts
            .top(limit)
            .iter()
            .map(|(word, count)| format!("{word} {}", count.count))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(
        out,
        "- **before a noun** (`Word Noun`, `Word Nouns`, `The Word Noun`, any word): {}",
        list(&survey.modifiers, TOP_MODIFIERS)
    );
    let _ = writeln!(
        out,
        "- **before `of the`** (`Word of the Word`): {}",
        list(&survey.before_of_the, TOP_WORDS)
    );
    if let Some(counts) = survey.words.get("?") {
        let words: Vec<String> = counts
            .top(TOP_UNKNOWN)
            .iter()
            .map(|(word, count)| format!("{word} {}", count.count))
            .collect();
        let _ = writeln!(
            out,
            "- **words in no list** (`?`, names of two words or more): {}",
            words.join(", ")
        );
    }
    out
}
