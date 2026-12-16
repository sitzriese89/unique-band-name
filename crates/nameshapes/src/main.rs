//! `cargo run -p nameshapes -- --dump <mbdump-sample.tar.xz> [--out docs/band-name-shapes.md]`
//!
//! Reads the group names of the pinned MusicBrainz sample dump and writes the report of their
//! shapes (ADR-43). Download the dump once, outside the repository; the tool checks its SHA-256
//! first. It is never run by a test or by CI, and the dump is never committed.

use std::path::PathBuf;
use std::process::ExitCode;

use nameshapes::dump::{self, DUMP_BYTES, DUMP_URL, DUMP_VERSION};
use nameshapes::lexicon::Lexicon;
use nameshapes::report;
use nameshapes::shapes::{PATTERNS, Survey, shapes};

const USAGE: &str = "usage: nameshapes --dump <mbdump-sample.tar.xz> [--out <report.md>]";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!(
                "{message}\n{USAGE}\nThe pinned dump: {DUMP_VERSION}, {DUMP_BYTES} bytes, {DUMP_URL}"
            );
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let (mut dump_path, mut out) = (None, PathBuf::from("docs/band-name-shapes.md"));
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--dump" => dump_path = Some(PathBuf::from(value("--dump")?)),
            "--out" => out = PathBuf::from(value("--out")?),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let dump_path = dump_path.ok_or("--dump is required")?;
    let lexicon = Lexicon::committed();
    let patterns = shapes(PATTERNS)?;
    let mut survey = Survey::new();
    eprintln!(
        "checking {} against the pinned SHA-256 ...",
        dump_path.display()
    );
    let rows = dump::read_dump(&dump_path, |name| survey.add(name, &lexicon, &patterns))?;
    eprintln!(
        "{} artists, {} groups, {} names looked at",
        rows.artists, rows.groups, survey.names
    );
    std::fs::write(&out, report::render(&survey, &rows))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    eprintln!("wrote {}", out.display());
    Ok(())
}
