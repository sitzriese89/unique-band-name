//! The blind review of generated names (SPEC §6.5, M10.2). The stats measure repeats, length and
//! our own scores; whether a name is good only a person can say. A review draws a **run** of
//! names from a build, mixes one or more runs into a shuffled **sheet** that shows the names
//! and nothing else, keeps what is hidden in a **key**, and counts the marks of the sheet by
//! run, idea, level and draw.
//!
//! Pure: text in, text or values out. The files are read and written by the
//! `generator_review` example. All three texts are lines, so they diff and open in any editor.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::{GenerateOptions, GeneratedName, IdeaId, IncludedWord, Level, generate_with};

/// The first line of a run file, before its label.
const RUN_HEADER: &str = "# generator review run: ";
/// The first line of a key.
const KEY_HEADER: &str = "# generator review key";
/// The line of a key that names the runs, in their order.
const KEY_RUNS: &str = "# runs";
/// The width of the cell of one run in a report.
const CELL: usize = 48;
/// The top of a sheet. It says nothing about the names.
const SHEET_HEADER: &str = "\
# Mark each name by typing one letter at the start of its line, before the number:
#   g = good   I'd consider it for a band
#   f = fine   a plausible name, but dull
#   b = bad    nonsense, broken, or silly in a way nobody would pick
# A line without a letter counts as unmarked. Don't change the numbers or the names.
";

/// One name of a run, with what the sheet hides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewName {
    pub name: String,
    /// The id of the idea. Text, not an [`IdeaId`]: the build that made the name may have
    /// ideas that this one does not, and a run of the old generator has pattern ids here.
    pub idea: String,
    pub level: Level,
    pub seed: u64,
    /// How the name was asked for: `default`, `level phrase`, `idea clash`.
    pub draw: String,
}

/// The names of one build, under a label such as `before`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRun {
    pub label: String,
    pub names: Vec<ReviewName>,
}

/// Which names a run draws.
#[derive(Debug, Clone, Default)]
pub struct DrawPlan {
    /// How many names, spread evenly over `ideas` when there are any.
    pub count: usize,
    /// On top of `count`: this many names of every level.
    pub per_level: usize,
    /// The first seed of each draw.
    pub from: u64,
    /// Draw `count` names of this level only.
    pub level: Option<Level>,
    /// Draw `count` names of these ideas only.
    pub ideas: Vec<IdeaId>,
    pub word: Option<IncludedWord>,
}

/// A sheet to mark and the key that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub sheet: String,
    pub key: String,
    /// How many names the sheet has.
    pub names: usize,
}

/// Why a review cannot be made or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewError(String);

impl std::fmt::Display for ReviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReviewError {}

/// The marks of a set of names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub good: usize,
    pub fine: usize,
    pub bad: usize,
    pub unmarked: usize,
}

/// The counts of a marked sheet. The maps have, per value, one tally for each run, in the order
/// of `runs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewReport {
    pub runs: Vec<String>,
    /// Names on the sheet; a name in two runs is one.
    pub names: usize,
    pub unmarked: usize,
    /// Names that are in more than one run.
    pub shared: usize,
    pub total: Vec<Tally>,
    /// By idea, or by pattern for the names of the old generator.
    pub ideas: BTreeMap<String, Vec<Tally>>,
    /// In the order of [`Level::ALL`].
    pub levels: Vec<(Level, Vec<Tally>)>,
    pub draws: BTreeMap<String, Vec<Tally>>,
}

/// Draws the run `label` from this build.
pub fn draw_run(label: &str, plan: &DrawPlan) -> Result<ReviewRun, ReviewError> {
    check_label(label)?;
    if plan.per_level > 0 && (plan.level.is_some() || !plan.ideas.is_empty()) {
        return Err(ReviewError(
            "names per level are on top of the default draw: not with a level or an idea"
                .to_owned(),
        ));
    }
    let options = GenerateOptions {
        level: plan.level,
        word: plan.word.clone(),
        ..GenerateOptions::default()
    };
    let asked = plan.level.map(|level| format!("level {}", level.as_str()));
    let mut draws: Vec<(GenerateOptions, String, usize)> = Vec::new();
    if plan.ideas.is_empty() {
        let draw = asked.unwrap_or_else(|| "default".to_owned());
        draws.push((options, draw, plan.count));
    } else {
        for (index, &idea) in plan.ideas.iter().enumerate() {
            // An even share, the first ideas taking what is left over.
            let count =
                plan.count / plan.ideas.len() + usize::from(index < plan.count % plan.ideas.len());
            let draw = format!("idea {}", idea.as_str());
            let options = GenerateOptions {
                idea: Some(idea),
                ..options.clone()
            };
            draws.push((options, draw, count));
        }
    }
    if plan.per_level > 0 {
        for level in Level::ALL {
            let options = GenerateOptions {
                level: Some(level),
                word: plan.word.clone(),
                ..GenerateOptions::default()
            };
            let draw = format!("level {}", level.as_str());
            draws.push((options, draw, plan.per_level));
        }
    }

    let mut names: Vec<ReviewName> = Vec::new();
    let mut seen = BTreeSet::new();
    for (mut options, draw, count) in draws {
        let mut found = 0;
        // Far more seeds than a draw with that many names needs.
        let seeds = count.saturating_mul(100).saturating_add(1000);
        for seed in (plan.from..=u64::MAX).take(seeds) {
            if found == count {
                break;
            }
            options.seed = seed;
            let generated =
                generate_with(&options).map_err(|error| ReviewError(format!("{draw}: {error}")))?;
            if seen.insert(generated.name().as_str().to_owned()) {
                names.push(review_name(&generated, seed, &draw));
                found += 1;
            }
        }
        if found < count {
            return Err(ReviewError(format!(
                "{draw}: only {found} distinct names, {count} asked for"
            )));
        }
    }
    if names.is_empty() {
        return Err(ReviewError("no names asked for".to_owned()));
    }
    Ok(ReviewRun {
        label: label.to_owned(),
        names,
    })
}

impl ReviewRun {
    /// The run as a file, to carry it to another build.
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "{RUN_HEADER}{}\n# idea\tlevel\tseed\tdraw\tname\n",
            self.label
        );
        for name in &self.names {
            writeln!(text, "{}", fields(name)).expect("writing to a String");
        }
        text
    }

    pub fn parse(text: &str) -> Result<ReviewRun, ReviewError> {
        let mut lines = numbered_lines(text);
        let label = lines
            .next()
            .and_then(|(_, line)| line.strip_prefix(RUN_HEADER))
            .ok_or_else(|| ReviewError(format!("not a run file: no {RUN_HEADER:?} line")))?;
        check_label(label)?;
        let mut names = Vec::new();
        for (number, line) in lines {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let name = parse_fields(line)
                .ok_or_else(|| ReviewError(format!("line {number} of the run: {line:?}")))?;
            names.push(name);
        }
        Ok(ReviewRun {
            label: label.to_owned(),
            names,
        })
    }
}

/// Mixes the runs into one sheet in an order given by `shuffle`, and its key.
pub fn make_sheet(runs: &[ReviewRun], shuffle: u64) -> Result<Sheet, ReviewError> {
    let mut labels = BTreeSet::new();
    for run in runs {
        check_label(&run.label)?;
        if !labels.insert(run.label.as_str()) {
            return Err(ReviewError(format!("two runs are called {:?}", run.label)));
        }
    }
    // Each name once, in an order that does not depend on the order of the runs; then shuffled.
    let mut names: Vec<&str> = runs
        .iter()
        .flat_map(|run| run.names.iter().map(|name| name.name.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if names.is_empty() {
        return Err(ReviewError("no names for a sheet".to_owned()));
    }
    let mut rng = SplitMix64(shuffle);
    for last in (1..names.len()).rev() {
        names.swap(last, rng.below(last + 1));
    }

    let width = names.len().to_string().len().max(3);
    let mut sheet = SHEET_HEADER.to_owned();
    let mut key = format!("{KEY_HEADER}\n{KEY_RUNS}");
    for run in runs {
        key.push('\t');
        key.push_str(&run.label);
    }
    key.push_str("\n# line\trun\tidea\tlevel\tseed\tdraw\tname\n");
    for (index, &text) in names.iter().enumerate() {
        let id = index + 1;
        // The room in front of the number is for the mark.
        writeln!(sheet, "  {id:0width$}  {text}").expect("writing to a String");
        for run in runs {
            if let Some(name) = run.names.iter().find(|name| name.name == text) {
                writeln!(key, "{id}\t{}\t{}", run.label, fields(name))
                    .expect("writing to a String");
            }
        }
    }
    Ok(Sheet {
        sheet,
        key,
        names: names.len(),
    })
}

impl ReviewReport {
    /// Reads a marked sheet with its key.
    pub fn read(sheet: &str, key: &str) -> Result<ReviewReport, ReviewError> {
        let (runs, mut lines) = read_key(key)?;
        let marks = read_marks(sheet, &lines)?;

        let none = vec![Tally::default(); runs.len()];
        let mut report = ReviewReport {
            names: lines.len(),
            unmarked: 0,
            shared: 0,
            total: none.clone(),
            ideas: BTreeMap::new(),
            levels: Vec::new(),
            draws: BTreeMap::new(),
            runs,
        };
        let mut levels = vec![None; Level::ALL.len()];
        for (id, line) in &mut lines {
            let mark = marks[id];
            report.unmarked += usize::from(mark.is_none());
            report.shared += usize::from(line.len() > 1);
            for (run, name) in line {
                let run = *run;
                report.total[run].add(mark);
                report
                    .ideas
                    .entry(name.idea.clone())
                    .or_insert_with(|| none.clone())[run]
                    .add(mark);
                report
                    .draws
                    .entry(name.draw.clone())
                    .or_insert_with(|| none.clone())[run]
                    .add(mark);
                let level = Level::ALL
                    .iter()
                    .position(|&level| level == name.level)
                    .expect("every level is in ALL");
                levels[level].get_or_insert_with(|| none.clone())[run].add(mark);
            }
        }
        report.levels = Level::ALL
            .into_iter()
            .zip(levels)
            .filter_map(|(level, tallies)| Some((level, tallies?)))
            .collect();
        Ok(report)
    }

    /// The report as text, the runs side by side.
    pub fn render(&self) -> String {
        let mut out = format!(
            "Blind review: {} names on the sheet, {} marked, {} unmarked, {} in more than one run.\n\
             The shares are of the marked names. A few names say little: read the counts.\n\n",
            self.names,
            self.names - self.unmarked,
            self.unmarked,
            self.shared,
        );
        let ideas = self.ideas.keys().map(String::len);
        let draws = self.draws.keys().map(String::len);
        let first = ideas.chain(draws).max().unwrap_or(0).max("all names".len());

        let row = |out: &mut String, label: &str, cells: &[String]| {
            write!(out, "{label:<first$}").expect("writing to a String");
            for cell in cells {
                write!(out, " | {cell:<CELL$}").expect("writing to a String");
            }
            out.truncate(out.trim_end().len());
            out.push('\n');
        };
        row(&mut out, "", &self.runs);
        let heading = format!(
            "{:>6} {:>10} {:>10} {:>10} {:>8}",
            "marked", "good", "fine", "bad", "unmarked"
        );
        row(&mut out, "", &vec![heading; self.runs.len()]);
        let section = |out: &mut String, title: &str, rows: Vec<(&str, &Vec<Tally>)>| {
            out.push_str(title);
            out.push('\n');
            for (label, tallies) in rows {
                let cells: Vec<String> = tallies.iter().map(Tally::cell).collect();
                row(out, label, &cells);
            }
        };
        section(&mut out, "Total", vec![("all names", &self.total)]);
        let by_idea = self.ideas.iter().map(|(id, t)| (id.as_str(), t));
        section(
            &mut out,
            "By idea (or pattern, of the old generator)",
            by_idea.collect(),
        );
        let by_level = self.levels.iter().map(|(level, t)| (level.as_str(), t));
        section(&mut out, "By level", by_level.collect());
        let by_draw = self.draws.iter().map(|(draw, t)| (draw.as_str(), t));
        section(
            &mut out,
            "By draw (how the name was asked for)",
            by_draw.collect(),
        );
        out
    }
}

impl Tally {
    fn add(&mut self, mark: Option<Mark>) {
        match mark {
            Some(Mark::Good) => self.good += 1,
            Some(Mark::Fine) => self.fine += 1,
            Some(Mark::Bad) => self.bad += 1,
            None => self.unmarked += 1,
        }
    }

    /// The tally as the columns of a report: the marked names, good, fine and bad with their
    /// shares of the marked, and the unmarked.
    fn cell(&self) -> String {
        let marked = self.good + self.fine + self.bad;
        let share = |count: usize| match marked {
            0 => format!("{count}       "),
            // Rounded half up.
            _ => format!(
                "{count} {:>6}",
                format!("({}%)", (200 * count + marked) / (2 * marked))
            ),
        };
        format!(
            "{marked:>6} {:>10} {:>10} {:>10} {:>8}",
            share(self.good),
            share(self.fine),
            share(self.bad),
            self.unmarked
        )
    }
}

#[derive(Debug, Clone, Copy)]
enum Mark {
    Good,
    Fine,
    Bad,
}

/// The names of a key by line id, each with the index of its run.
type KeyLines = BTreeMap<usize, Vec<(usize, ReviewName)>>;

fn read_key(key: &str) -> Result<(Vec<String>, KeyLines), ReviewError> {
    let mut rows = numbered_lines(key);
    if rows.next().map(|(_, line)| line) != Some(KEY_HEADER) {
        return Err(ReviewError(format!("not a key: no {KEY_HEADER:?} line")));
    }
    let runs: Vec<String> = rows
        .next()
        .and_then(|(_, line)| line.strip_prefix(KEY_RUNS)?.strip_prefix('\t'))
        .ok_or_else(|| ReviewError("the key does not name its runs".to_owned()))?
        .split('\t')
        .map(str::to_owned)
        .collect();
    let mut lines = KeyLines::new();
    for (number, row) in rows {
        if row.starts_with('#') || row.trim().is_empty() {
            continue;
        }
        let parsed = row.split_once('\t').and_then(|(id, rest)| {
            let (label, rest) = rest.split_once('\t')?;
            let run = runs.iter().position(|run| run == label)?;
            Some((id.parse::<usize>().ok()?, run, parse_fields(rest)?))
        });
        let (id, run, name) =
            parsed.ok_or_else(|| ReviewError(format!("line {number} of the key: {row:?}")))?;
        lines.entry(id).or_default().push((run, name));
    }
    Ok((runs, lines))
}

/// The mark of every line of the sheet, which must have the lines of the key and no others.
fn read_marks(sheet: &str, key: &KeyLines) -> Result<BTreeMap<usize, Option<Mark>>, ReviewError> {
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut marks = BTreeMap::new();
    for (number, line) in numbered_lines(sheet) {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let error =
            |what: &str| ReviewError(format!("line {number} of the sheet: {what}: {line:?}"));
        // The mark is what stands in front of the number.
        let at = text
            .find(|c: char| c.is_ascii_digit())
            .ok_or_else(|| error("no line number"))?;
        let (mark, rest) = text.split_at(at);
        let mark = match mark.trim().to_ascii_lowercase().as_str() {
            "" => None,
            "g" => Some(Mark::Good),
            "f" => Some(Mark::Fine),
            "b" => Some(Mark::Bad),
            _ => return Err(error("the mark is not g, f or b")),
        };
        let (id, name) = rest
            .split_once(char::is_whitespace)
            .ok_or_else(|| error("no name"))?;
        let id: usize = id.parse().map_err(|_| error("no line number"))?;
        let expected = key
            .get(&id)
            .and_then(|line| line.first())
            .ok_or_else(|| error("the key has no such line; is it the key of this sheet?"))?;
        if words(&expected.1.name) != words(name) {
            return Err(error(
                "the key has another name here; is it the key of this sheet?",
            ));
        }
        if marks.insert(id, mark).is_some() {
            return Err(error("the line number is there twice"));
        }
    }
    if let Some(missing) = key.keys().find(|id| !marks.contains_key(id)) {
        return Err(ReviewError(format!(
            "line number {missing} of the key is not on the sheet"
        )));
    }
    Ok(marks)
}

/// The lines of a text with their numbers from 1, without the byte order mark and the carriage
/// returns that an editor may add.
fn numbered_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    text.lines().zip(1..).map(|(line, number)| (number, line))
}

/// What a run file and a key say about a name. The name is last.
fn fields(name: &ReviewName) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}",
        name.idea,
        name.level.as_str(),
        name.seed,
        name.draw,
        name.name
    )
}

fn parse_fields(line: &str) -> Option<ReviewName> {
    let mut fields = line.split('\t');
    let name = ReviewName {
        idea: fields.next()?.to_owned(),
        level: Level::parse(fields.next()?).ok()?,
        seed: fields.next()?.parse().ok()?,
        draw: fields.next()?.to_owned(),
        name: fields.next()?.to_owned(),
    };
    fields.next().is_none().then_some(name)
}

fn check_label(label: &str) -> Result<(), ReviewError> {
    if label.trim() != label || label.is_empty() || label.chars().any(char::is_control) {
        return Err(ReviewError(format!("not a run label: {label:?}")));
    }
    Ok(())
}

fn review_name(generated: &GeneratedName, seed: u64, draw: &str) -> ReviewName {
    ReviewName {
        name: generated.name().as_str().to_owned(),
        idea: generated.idea().as_str().to_owned(),
        level: generated.level(),
        seed,
        draw: draw.to_owned(),
    }
}

/// SplitMix64, as the generator uses it (SPEC §6.5): the same shuffle on every platform.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (`n > 0`).
    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str, idea: &str, level: Level) -> ReviewName {
        ReviewName {
            name: text.to_owned(),
            idea: idea.to_owned(),
            level,
            seed: 7,
            draw: "default".to_owned(),
        }
    }

    fn run(label: &str, names: &[&str]) -> ReviewRun {
        ReviewRun {
            label: label.to_owned(),
            names: names
                .iter()
                .map(|n| name(n, "clash", Level::Short))
                .collect(),
        }
    }

    fn numbered(label: &str, count: usize) -> ReviewRun {
        let names: Vec<String> = (0..count).map(|i| format!("{label} Name {i}")).collect();
        run(label, &names.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The names of the sheet, in order.
    fn sheet_names(sheet: &str) -> Vec<String> {
        sheet
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                line.split_whitespace()
                    .skip(1)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    /// Puts the mark of `marks` in front of the line of its name.
    fn mark(sheet: &str, marks: &[(&str, &str)]) -> String {
        sheet
            .lines()
            .map(|line| {
                let found = marks.iter().find(|(name, _)| {
                    !line.starts_with('#') && line.ends_with(&format!("  {name}"))
                });
                match found {
                    Some((_, mark)) => format!("{mark}{line}\n"),
                    None => format!("{line}\n"),
                }
            })
            .collect()
    }

    #[test]
    fn the_same_seed_gives_the_same_sheet() {
        let runs = [numbered("before", 20), numbered("after", 20)];
        assert_eq!(make_sheet(&runs, 5), make_sheet(&runs, 5));
        let one = make_sheet(&runs, 5).unwrap();
        let other = make_sheet(&runs, 6).unwrap();
        assert_ne!(sheet_names(&one.sheet), sheet_names(&other.sheet));
        // The order of the runs does not change the sheet.
        let swapped = [runs[1].clone(), runs[0].clone()];
        assert_eq!(make_sheet(&swapped, 5).unwrap().sheet, one.sheet);
    }

    #[test]
    fn the_sheet_has_every_name_once_and_mixes_the_runs() {
        let runs = [numbered("before", 20), numbered("after", 20)];
        let sheet = make_sheet(&runs, 1).unwrap();
        assert_eq!(sheet.names, 40);
        let names = sheet_names(&sheet.sheet);
        assert_eq!(names.len(), 40);
        assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), 40);
        let switches = names
            .windows(2)
            .filter(|pair| pair[0].starts_with("before") != pair[1].starts_with("before"))
            .count();
        assert!(switches > 10, "{switches} switches: {names:?}");
    }

    #[test]
    fn the_sheet_hides_the_run_idea_level_seed_and_draw() {
        let runs = [ReviewRun {
            label: "before".to_owned(),
            names: vec![ReviewName {
                seed: 987_654,
                ..name("Scarlet Town", "adjective-noun", Level::Short)
            }],
        }];
        let sheet = make_sheet(&runs, 1).unwrap().sheet;
        // Under the fixed explanation there is the number and the name, nothing else.
        assert_eq!(sheet, format!("{SHEET_HEADER}  001  Scarlet Town\n"));
    }

    #[test]
    fn a_written_sheet_reads_back_with_its_marks() {
        let runs = [run(
            "one",
            &["Cold Iron", "Wolf's Teeth", "Cold, Dark Wolves"],
        )];
        let sheet = make_sheet(&runs, 1).unwrap();
        // Case and spaces don't matter, nor the line ends of Windows or a byte order mark.
        let marked = mark(
            &sheet.sheet,
            &[
                ("Cold Iron", "G"),
                ("Wolf's Teeth", "  f "),
                ("Cold, Dark Wolves", "b"),
            ],
        );
        let windows = format!("\u{feff}{}", marked.replace('\n', "\r\n"));
        let report = ReviewReport::read(&windows, &sheet.key).unwrap();
        assert_eq!(
            report.total,
            [Tally {
                good: 1,
                fine: 1,
                bad: 1,
                unmarked: 0
            }]
        );
        assert_eq!(report.names, 3);
    }

    #[test]
    fn a_bad_mark_is_an_error_with_the_line_number_and_text() {
        let sheet = make_sheet(&[run("one", &["Cold Iron"])], 1).unwrap();
        let line = SHEET_HEADER.lines().count() + 1;
        for bad in ["x", "good", "gf", "g?"] {
            let marked = mark(&sheet.sheet, &[("Cold Iron", bad)]);
            let error = ReviewReport::read(&marked, &sheet.key)
                .unwrap_err()
                .to_string();
            assert!(error.contains(&format!("line {line}")), "{error}");
            assert!(error.contains(&format!("{bad}  001  Cold Iron")), "{error}");
        }
    }

    #[test]
    fn a_key_of_another_sheet_is_an_error() {
        let sheet = make_sheet(&[run("one", &["Cold Iron", "Red Moth"])], 1).unwrap();
        let other = make_sheet(&[run("one", &["Cold Iron", "Red Owl"])], 1).unwrap();
        let shorter = make_sheet(&[run("one", &["Cold Iron"])], 1).unwrap();
        for key in [&other.key, &shorter.key, &sheet.sheet, &String::new()] {
            assert!(ReviewReport::read(&sheet.sheet, key).is_err(), "{key}");
        }
    }

    #[test]
    fn a_missing_or_repeated_line_is_an_error() {
        let sheet = make_sheet(&[run("one", &["Cold Iron", "Red Moth"])], 1).unwrap();
        let without: String = sheet
            .sheet
            .lines()
            .filter(|line| !line.ends_with("Red Moth"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert!(ReviewReport::read(&without, &sheet.key).is_err());
        let twice = format!("{}{}", sheet.sheet, sheet.sheet.lines().last().unwrap());
        assert!(ReviewReport::read(&twice, &sheet.key).is_err());
    }

    #[test]
    fn unmarked_names_are_counted() {
        let sheet = make_sheet(&[run("one", &["Cold Iron", "Red Moth", "Red Owl"])], 1).unwrap();
        let marked = mark(&sheet.sheet, &[("Red Moth", "g")]);
        let report = ReviewReport::read(&marked, &sheet.key).unwrap();
        assert_eq!(report.unmarked, 2);
        assert_eq!(
            report.total,
            [Tally {
                good: 1,
                fine: 0,
                bad: 0,
                unmarked: 2
            }]
        );
        assert!(
            report.render().contains("2 unmarked"),
            "{}",
            report.render()
        );
    }

    #[test]
    fn a_name_in_both_runs_is_listed_once_and_counts_for_both() {
        let runs = [
            run("before", &["Cold Iron", "Red Moth"]),
            run("after", &["Cold Iron", "Red Owl"]),
        ];
        let sheet = make_sheet(&runs, 1).unwrap();
        assert_eq!(sheet.names, 3);
        let marked = mark(&sheet.sheet, &[("Cold Iron", "g")]);
        let report = ReviewReport::read(&marked, &sheet.key).unwrap();
        assert_eq!((report.names, report.shared, report.unmarked), (3, 1, 2));
        assert_eq!(report.runs, ["before", "after"]);
        for tally in &report.total {
            assert_eq!((tally.good, tally.unmarked), (1, 1));
        }
    }

    #[test]
    fn the_counts_of_a_small_review() {
        let drawn = |text: &str, idea: &str, level, draw: &str| ReviewName {
            draw: draw.to_owned(),
            ..name(text, idea, level)
        };
        let runs = [
            ReviewRun {
                label: "before".to_owned(),
                names: vec![
                    drawn("Cold Iron", "adjective-noun", Level::Short, "default"),
                    drawn("Red Moth", "adjective-noun", Level::Short, "default"),
                    drawn("Red Owl", "adjective-noun", Level::Short, "default"),
                    drawn("Ember", "single-noun", Level::One, "level one"),
                ],
            },
            ReviewRun {
                label: "after".to_owned(),
                names: vec![
                    drawn("Cold Iron", "adjective-noun", Level::Short, "default"),
                    drawn("While They Melt", "while", Level::Sentence, "default"),
                ],
            },
        ];
        let sheet = make_sheet(&runs, 3).unwrap();
        let marked = mark(
            &sheet.sheet,
            &[
                ("Cold Iron", "g"),
                ("Red Moth", "f"),
                ("Red Owl", "b"),
                ("While They Melt", "g"),
            ],
        );
        let report = ReviewReport::read(&marked, &sheet.key).unwrap();
        let tally = |good, fine, bad, unmarked| Tally {
            good,
            fine,
            bad,
            unmarked,
        };
        // The runs are in the order given: before, after.
        assert_eq!(report.total, [tally(1, 1, 1, 1), tally(2, 0, 0, 0)]);
        assert_eq!(
            report.ideas["adjective-noun"],
            [tally(1, 1, 1, 0), tally(1, 0, 0, 0)]
        );
        assert_eq!(
            report.ideas["single-noun"],
            [tally(0, 0, 0, 1), tally(0, 0, 0, 0)]
        );
        assert_eq!(
            report.levels,
            [
                (Level::One, vec![tally(0, 0, 0, 1), tally(0, 0, 0, 0)]),
                (Level::Short, vec![tally(1, 1, 1, 0), tally(1, 0, 0, 0)]),
                (Level::Sentence, vec![tally(0, 0, 0, 0), tally(1, 0, 0, 0)]),
            ]
        );
        assert_eq!(
            report.draws["default"],
            [tally(1, 1, 1, 0), tally(2, 0, 0, 0)]
        );
        let text = report.render();
        let row = |start: &str| {
            text.lines()
                .find(|line| line.starts_with(start))
                .unwrap_or_else(|| panic!("no row {start}: {text}"))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        // Per run: marked, good, fine, bad (shares of the marked), unmarked.
        assert_eq!(
            row("all names"),
            "all names | 3 1 (33%) 1 (33%) 1 (33%) 1 | 2 2 (100%) 0 (0%) 0 (0%) 0"
        );
        assert_eq!(row("single-noun"), "single-noun | 0 0 0 0 1 | 0 0 0 0 0");
    }

    #[test]
    fn two_runs_with_one_label_or_no_names_are_an_error() {
        assert!(make_sheet(&[run("a", &["Red Owl"]), run("a", &["Red Moth"])], 1).is_err());
        assert!(make_sheet(&[run("a", &[])], 1).is_err());
        assert!(make_sheet(&[], 1).is_err());
    }

    #[test]
    fn a_run_file_reads_back() {
        let mut original = run("before", &["Cold, Dark Wolves", "Wolf's Teeth"]);
        original.names[1].level = Level::Phrase;
        original.names[1].draw = "level phrase".to_owned();
        let text = original.to_text();
        assert_eq!(ReviewRun::parse(&text).unwrap(), original);
        assert_eq!(
            ReviewRun::parse(&text.replace('\n', "\r\n")).unwrap(),
            original
        );
    }

    #[test]
    fn a_broken_run_file_is_an_error_with_the_line_number() {
        assert!(ReviewRun::parse("Cold Iron\n").is_err());
        for line in [
            "a\tb\tc",
            "p\thuge\t1\tdefault\tRed Owl",
            "p\tone\tx\tdefault\tOwl",
        ] {
            let text = format!("{RUN_HEADER}before\n{line}\n");
            let error = ReviewRun::parse(&text).unwrap_err().to_string();
            assert!(error.contains("line 2"), "{error}");
        }
    }

    #[test]
    fn a_run_draws_what_the_plan_asks_for() {
        let plan = DrawPlan {
            count: 6,
            per_level: 3,
            ..DrawPlan::default()
        };
        let drawn = draw_run("now", &plan).unwrap();
        assert_eq!(drawn, draw_run("now", &plan).unwrap());
        assert_eq!(drawn.names.len(), 6 + 3 * Level::ALL.len());
        let distinct: BTreeSet<&str> = drawn.names.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(distinct.len(), drawn.names.len());
        assert_eq!(
            drawn.names.iter().filter(|n| n.draw == "default").count(),
            6
        );
        for level in Level::ALL {
            let draw = format!("level {}", level.as_str());
            let of: Vec<_> = drawn.names.iter().filter(|n| n.draw == draw).collect();
            assert_eq!(of.len(), 3, "{draw}");
            // The level read from the name is the one asked for.
            assert!(of.iter().all(|n| n.level == level), "{of:?}");
        }
    }

    #[test]
    fn a_run_of_chosen_ideas_spreads_the_count_over_them() {
        let ideas = ["clash", "world"]
            .map(|id| IdeaId::parse(id).unwrap())
            .to_vec();
        let drawn = draw_run(
            "now",
            &DrawPlan {
                count: 5,
                ideas,
                ..DrawPlan::default()
            },
        )
        .unwrap();
        let of = |id: &str| drawn.names.iter().filter(|n| n.idea == id).count();
        assert_eq!((of("clash"), of("world")), (3, 2));
        assert!(
            drawn
                .names
                .iter()
                .all(|n| n.draw == format!("idea {}", n.idea))
        );
    }

    /// The sheet of a review has names of the generator before M10.5: a run file or a key of that
    /// build has pattern ids in the idea's column.
    #[test]
    fn a_run_and_a_key_of_the_old_generator_are_read_and_mixed_in() {
        let old = "# generator review run: before\n\
                   # pattern\tlevel\tseed\tdraw\tname\n\
                   adjective-noun\tshort\t3\tdefault\tCold Wolves\n\
                   the-noun-is-adjective\tsentence\t4\tpattern the-noun-is-adjective\tThe Glen Is Smoky\n";
        let old = ReviewRun::parse(old).unwrap();
        assert_eq!(old.names[1].idea, "the-noun-is-adjective");
        let new = draw_run(
            "after",
            &DrawPlan {
                count: 3,
                ..DrawPlan::default()
            },
        )
        .unwrap();
        let sheet = make_sheet(&[old, new], 1).unwrap();
        assert_eq!(sheet.names, 5);
        let marked = mark(&sheet.sheet, &[("Cold Wolves", "b")]);
        let report = ReviewReport::read(&marked, &sheet.key).unwrap();
        assert_eq!(report.runs, ["before", "after"]);
        assert_eq!(report.ideas["adjective-noun"][0].bad, 1);

        let key = "# generator review key\n# runs\tbefore\n\
                   # line\trun\tpattern\tlevel\tseed\tdraw\tname\n\
                   1\tbefore\tcompound\tone\t9\tdefault\tSunbear\n";
        let report = ReviewReport::read("g 001  Sunbear\n", key).unwrap();
        assert_eq!(report.ideas["compound"][0].good, 1);
    }

    #[test]
    fn a_plan_that_cannot_be_drawn_is_an_error() {
        let idea = IdeaId::parse("clash").unwrap();
        for plan in [
            DrawPlan::default(),
            DrawPlan {
                count: 1,
                level: Some(Level::One),
                ideas: vec![idea],
                ..DrawPlan::default()
            },
            DrawPlan {
                count: 1,
                per_level: 1,
                level: Some(Level::One),
                ..DrawPlan::default()
            },
        ] {
            assert!(draw_run("now", &plan).is_err(), "{plan:?}");
        }
        assert!(
            draw_run(
                "two\nlines",
                &DrawPlan {
                    count: 1,
                    ..DrawPlan::default()
                }
            )
            .is_err()
        );
    }
}
