//! Prints numbers about the names the generator makes (SPEC §6.5, M6.8), in two parts.
//!
//! First, single names, for seeds `0..N`: how many are distinct, how often each idea comes up
//! and how many distinct names it gives, how long the words are and which words repeat. Then the
//! lists, as a visitor sees them (M13.2): 300 visitors who each load 15 lists of 20, however
//! large `N` is: how many names come back, how many ideas a list has, and the lengths and
//! letters of the invented words. Both parts take only names with a word, of an idea or of a
//! level, when asked to.
//!
//! ```text
//! cargo run --release -q -p ubn-core --example generator_stats -- 1000
//! cargo run --release -q -p ubn-core --example generator_stats -- 1000 --word wolf
//! cargo run --release -q -p ubn-core --example generator_stats -- 1000 --level sentence
//! cargo run --release -q -p ubn-core --example generator_stats -- 1000 --idea world
//! ```
//!
//! The output is the same for the same ideas, so two runs can be diffed. Each PR that changes
//! the ideas or their words pastes it before and after, next to its samples
//! (`generator_samples`). Which names are taken is counted by `taken_names` of `nameshapes`.

use std::process::ExitCode;

use ubn_core::{
    GenerateOptions, GeneratorStats, IdeaId, IncludedWord, LIST_VISITORS, Level, ListStats, Sample,
    generate_with, visitor_lists,
};

const USAGE: &str = "usage: generator_stats [COUNT] [--word WORD] [--idea ID] [--level LEVEL]";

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
            "--idea" => {
                let id = args.next().ok_or("--idea needs a value")?;
                options.idea = Some(IdeaId::parse(&id).map_err(|e| e.to_string())?);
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
    let idea = options
        .idea
        .map_or(String::new(), |idea| format!(", idea {}", idea.as_str()));
    let title = match &options.word {
        Some(word) => format!(
            "Generator stats: seeds 0..{count}{idea}{level}, word {}",
            word.as_str()
        ),
        None => format!("Generator stats: seeds 0..{count}{idea}{level}"),
    };
    print!("{}", GeneratorStats::new(&samples).render(&title));

    let mut lists = ListStats::default();
    for visitor in 0..LIST_VISITORS {
        let loaded = visitor_lists(&options, visitor).map_err(|e| e.to_string())?;
        let samples: Vec<Vec<Sample>> = loaded
            .iter()
            .map(|names| names.iter().map(Sample::from).collect())
            .collect();
        lists.add_visitor(&samples);
    }
    print!("\n{}", lists.render());
    Ok(())
}
