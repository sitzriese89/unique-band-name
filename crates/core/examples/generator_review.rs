//! The blind review of generated names (SPEC §6.5, M10.2): writes a sheet of names to mark as
//! good, fine or bad, and counts the marks. The logic is in `ubn_core`'s `review` module; this
//! reads and writes the files. CONTRIBUTING.md has the workflow.
//!
//! ```text
//! # A sheet of this build, and its key: 120 names of the default draw and 20 of each level
//! cargo run -q -p ubn-core --example generator_review -- \
//!     sheet sheet.txt key.tsv --run baseline --count 120 --per-level 20
//! # The names of another build, to mix into a sheet
//! cargo run -q -p ubn-core --example generator_review -- export before.tsv --run before
//! cargo run -q -p ubn-core --example generator_review -- \
//!     sheet sheet.txt key.tsv --run after --mix before.tsv
//! # The counts of the marked sheet
//! cargo run -q -p ubn-core --example generator_review -- report sheet.txt key.tsv
//! ```
//!
//! The options of a draw are `--count N` (default 200), `--per-level N`, `--from SEED`,
//! `--level LEVEL`, `--pattern ID` (several share the count) and `--word WORD`. A file that
//! exists is never overwritten, so a marked sheet is safe.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ubn_core::{
    DrawPlan, IncludedWord, Level, PatternId, ReviewReport, ReviewRun, draw_run, make_sheet,
};

const USAGE: &str = "\
usage: generator_review export RUN_FILE --run LABEL [DRAW]
       generator_review sheet SHEET KEY [--run LABEL] [--mix RUN_FILE]... [--shuffle N] [DRAW]
       generator_review report SHEET KEY
DRAW:  [--count N] [--per-level N] [--from SEED] [--level LEVEL] [--pattern ID]... [--word WORD]
paths are relative to the directory cargo is run from";

/// The names of a draw without `--count`: about what one sitting can mark.
const DEFAULT_COUNT: usize = 200;

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    files: Vec<String>,
    label: Option<String>,
    mix: Vec<String>,
    shuffle: u64,
    plan: DrawPlan,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        files: Vec::new(),
        label: None,
        mix: Vec::new(),
        shuffle: 1,
        plan: DrawPlan {
            count: DEFAULT_COUNT,
            ..DrawPlan::default()
        },
    };
    while let Some(arg) = args.next() {
        if !arg.starts_with("--") {
            parsed.files.push(arg);
            continue;
        }
        let value = args.next().ok_or(format!("{arg} needs a value"))?;
        let number = || value.parse().map_err(|_| format!("not a count: {value:?}"));
        match arg.as_str() {
            "--run" => parsed.label = Some(value),
            "--mix" => parsed.mix.push(value),
            "--shuffle" => parsed.shuffle = number()? as u64,
            "--count" => parsed.plan.count = number()?,
            "--per-level" => parsed.plan.per_level = number()?,
            "--from" => parsed.plan.from = number()? as u64,
            "--level" => {
                parsed.plan.level = Some(Level::parse(&value).map_err(|e| e.to_string())?);
            }
            "--pattern" => {
                let id = PatternId::parse(&value).map_err(|e| e.to_string())?;
                parsed.plan.patterns.push(id);
            }
            "--word" => {
                let word = IncludedWord::parse(&value).map_err(|e| e.to_string())?;
                parsed.plan.word = Some(word);
            }
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    Ok(parsed)
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let usage = |message: &str| format!("{message}\n{USAGE}");
    let mode = args.next().ok_or_else(|| usage("no mode"))?;
    let args = parse(args).map_err(|message| usage(&message))?;
    match (mode.as_str(), args.files.as_slice()) {
        ("export", [out]) => {
            let label = args.label.ok_or_else(|| usage("export needs --run"))?;
            let run = draw_run(&label, &args.plan).map_err(|e| e.to_string())?;
            create(out, &run.to_text())?;
            println!("{} names of run {label} in {out}", run.names.len());
        }
        ("sheet", [sheet_file, key_file]) => {
            // The runs of the files first: the report shows before, then after.
            let mut runs = Vec::new();
            for file in &args.mix {
                runs.push(ReviewRun::parse(&read(file)?).map_err(|e| format!("{file}: {e}"))?);
            }
            // `--count 0` makes a sheet of the files alone.
            if args.plan.count > 0 || args.plan.per_level > 0 {
                let label = args.label.as_deref().unwrap_or("current");
                runs.push(draw_run(label, &args.plan).map_err(|e| e.to_string())?);
            }
            let sheet = make_sheet(&runs, args.shuffle).map_err(|e| e.to_string())?;
            for file in [sheet_file, key_file] {
                if Path::new(file).exists() {
                    return Err(format!("{file} exists; it is not overwritten"));
                }
            }
            create(key_file, &sheet.key)?;
            create(sheet_file, &sheet.sheet)?;
            println!(
                "{} names to mark in {sheet_file}; the key is {key_file}",
                sheet.names
            );
        }
        ("report", [sheet_file, key_file]) => {
            let report = ReviewReport::read(&read(sheet_file)?, &read(key_file)?)
                .map_err(|e| e.to_string())?;
            print!("{}", report.render());
        }
        _ => return Err(usage("unknown mode, or the wrong number of files")),
    }
    Ok(())
}

fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))
}

/// Writes a new file; an existing one is left alone.
fn create(file: &str, text: &str) -> Result<(), String> {
    fs::File::create_new(file)
        .and_then(|mut out| out.write_all(text.as_bytes()))
        .map_err(|e| format!("{file}: {e}"))
}
