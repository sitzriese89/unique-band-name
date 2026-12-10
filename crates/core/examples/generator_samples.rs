//! Prints generated band names for review (SPEC §6.5, ADR-21): the names for seeds `0..N`,
//! optionally in a mood and with a word to include.
//!
//! ```text
//! cargo run -q -p ubn-core --example generator_samples -- 50
//! cargo run -q -p ubn-core --example generator_samples -- 20 --mood dark --word wolf
//! ```
//!
//! Each PR that changes the word lists or the patterns lists such samples.

use std::process::ExitCode;

use ubn_core::{GenerateOptions, IncludedWord, Mood, generate_with};

const USAGE: &str = "usage: generator_samples [COUNT] [--mood MOOD] [--word WORD]";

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
            "--mood" => {
                let mood = args.next().ok_or("--mood needs a value")?;
                options.mood = mood.parse::<Mood>().map_err(|e| e.to_string())?;
            }
            "--word" => {
                let word = args.next().ok_or("--word needs a value")?;
                options.word = Some(IncludedWord::parse(&word).map_err(|e| e.to_string())?);
            }
            _ => count = arg.parse().map_err(|_| format!("not a count: {arg:?}"))?,
        }
    }
    for seed in 0..count {
        options.seed = seed;
        println!("{seed:>4}  {}", generate_with(&options).name().as_str());
    }
    Ok(())
}
