//! Prints generated band names for review (SPEC §6.5, ADR-21): the names for seeds `0..N`, each
//! with its idea, optionally with a word to include, an idea and a level.
//!
//! ```text
//! cargo run -q -p ubn-core --example generator_samples -- 60
//! cargo run -q -p ubn-core --example generator_samples -- 20 --word wolf
//! cargo run -q -p ubn-core --example generator_samples -- 10 --idea clash
//! cargo run -q -p ubn-core --example generator_samples -- 20 --level phrase
//! ```

use std::process::ExitCode;

use ubn_core::{GenerateOptions, IdeaId, IncludedWord, Level, generate_with};

const USAGE: &str = "usage: generator_samples [COUNT] [--word WORD] [--idea ID] [--level LEVEL]";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut count = 20;
    let mut options = GenerateOptions::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--word" => {
                let word = args.next().ok_or("--word needs a value")?;
                options.word = Some(IncludedWord::parse(&word).map_err(|e| e.to_string())?);
            }
            "--idea" => {
                let id = args.next().ok_or("--idea needs a value")?;
                options.idea = Some(IdeaId::parse(&id).map_err(|e| e.to_string())?);
            }
            "--level" => {
                let level = args.next().ok_or("--level needs a value")?;
                options.level = Some(Level::parse(&level).map_err(|e| e.to_string())?);
            }
            _ => count = arg.parse().map_err(|_| format!("not a count: {arg:?}"))?,
        }
    }
    for seed in 0..count {
        options.seed = seed;
        let generated = generate_with(&options).map_err(|e| e.to_string())?;
        println!(
            "{seed:>4}  {:<32} [{}]",
            generated.name().as_str(),
            generated.idea().as_str()
        );
    }
    Ok(())
}
