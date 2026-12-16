//! Prints numbers about the names the generator makes (SPEC §6.5, M6.8): for seeds `0..N`, how
//! many names are distinct, how often each pattern comes up, how long the words are, which
//! words repeat and how much of each word list is used. Optionally only names with a word.
//!
//! ```text
//! cargo run -q -p ubn-core --example generator_stats -- 1000
//! cargo run -q -p ubn-core --example generator_stats -- 1000 --word wolf
//! cargo run -q -p ubn-core --example generator_stats -- 1000 --level sentence
//! cargo run -q -p ubn-core --example generator_stats -- 1000 --candidates 1
//! ```
//!
//! The output is the same for the same lists and patterns, so two runs can be diffed. Each PR
//! that changes the word lists or the patterns pastes it before and after, next to its
//! samples (`generator_samples`).

use std::process::ExitCode;

use ubn_core::{GenerateOptions, GeneratorStats, IncludedWord, Level, Sample, generate_with};

const USAGE: &str = "usage: generator_stats [COUNT] [--word WORD] [--level LEVEL] [--candidates N]";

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
    let mut count = 1000;
    let mut options = GenerateOptions::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--candidates" => {
                let count = args.next().ok_or("--candidates needs a value")?;
                options.candidates = Some(
                    count
                        .parse()
                        .map_err(|_| format!("not a count: {count:?}"))?,
                );
            }
            "--level" => {
                let level = args.next().ok_or("--level needs a value")?;
                options.level = Some(Level::parse(&level).map_err(|e| e.to_string())?);
            }
            "--word" => {
                let word = args.next().ok_or("--word needs a value")?;
                options.word = Some(IncludedWord::parse(&word).map_err(|e| e.to_string())?);
            }
            _ => count = arg.parse().map_err(|_| format!("not a count: {arg:?}"))?,
        }
    }
    let mut samples = Vec::new();
    for seed in 0..count {
        options.seed = seed;
        let generated = generate_with(&options).map_err(|e| e.to_string())?;
        samples.push(Sample::from(&generated));
    }
    let level = options
        .level
        .map_or(String::new(), |level| format!(", level {}", level.as_str()));
    let title = match &options.word {
        Some(word) => format!(
            "Generator stats: seeds 0..{count}{level}, word {}",
            word.as_str()
        ),
        None => format!("Generator stats: seeds 0..{count}{level}"),
    };
    print!("{}", GeneratorStats::new(&samples).render(&title));
    Ok(())
}
