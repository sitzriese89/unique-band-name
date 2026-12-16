//! Prints generated band names for review (SPEC §6.5, ADR-21): the names for seeds `0..N`,
//! optionally with a word to include and a pattern. Each line ends with the theme of the name
//! and its words that are on it (ADR-41): `[sea: harbor, gulls]`, or nothing for a name
//! without a theme.
//!
//! ```text
//! cargo run -q -p ubn-core --example generator_samples -- 50
//! cargo run -q -p ubn-core --example generator_samples -- 20 --word wolf
//! cargo run -q -p ubn-core --example generator_samples -- 20 --pattern nouns-of-mass
//! cargo run -q -p ubn-core --example generator_samples -- 20 --level phrase
//! cargo run -q -p ubn-core --example generator_samples -- 20 --candidates 1
//! cargo run -q -p ubn-core --example generator_samples -- 8 --theme sea
//! cargo run -q -p ubn-core --example generator_samples -- 8 --theme all
//! ```
//!
//! `--theme NAME` prints the first N names, over the seeds from 0 on, that have that theme;
//! `--theme all` does so for every theme. Each PR that changes the word lists, the patterns or
//! the themes lists such samples.

use std::process::ExitCode;

use ubn_core::{
    GenerateOptions, GeneratedName, IncludedWord, Level, PatternId, Theme, generate_with,
};

const USAGE: &str = "usage: generator_samples [COUNT] [--word WORD] [--pattern ID] [--level LEVEL] [--candidates N] [--theme NAME|all]";

/// How many seeds `--theme` looks at, per theme, before it gives up.
const THEME_SEED_LIMIT: u64 = 200_000;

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
    let mut theme: Option<String> = None;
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
            "--word" => {
                let word = args.next().ok_or("--word needs a value")?;
                options.word = Some(IncludedWord::parse(&word).map_err(|e| e.to_string())?);
            }
            "--pattern" => {
                let id = args.next().ok_or("--pattern needs a value")?;
                options.pattern = Some(PatternId::parse(&id).map_err(|e| e.to_string())?);
            }
            "--level" => {
                let level = args.next().ok_or("--level needs a value")?;
                options.level = Some(Level::parse(&level).map_err(|e| e.to_string())?);
            }
            "--theme" => theme = Some(args.next().ok_or("--theme needs a value")?),
            _ => count = arg.parse().map_err(|_| format!("not a count: {arg:?}"))?,
        }
    }
    let Some(theme) = theme else {
        for seed in 0..count {
            options.seed = seed;
            let generated = generate_with(&options).map_err(|e| e.to_string())?;
            println!("{seed:>4}  {}", line(&generated));
        }
        return Ok(());
    };
    let wanted: Vec<Theme> = if theme == "all" {
        Theme::all().collect()
    } else {
        vec![
            Theme::all()
                .find(|t| t.as_str() == theme)
                .ok_or_else(|| format!("not a theme: {theme:?}"))?,
        ]
    };
    for theme in wanted {
        println!("{}:", theme.as_str());
        let mut shown = 0;
        for seed in 0..THEME_SEED_LIMIT {
            if shown == count {
                break;
            }
            options.seed = seed;
            let generated = generate_with(&options).map_err(|e| e.to_string())?;
            if generated.theme() == Some(theme) {
                println!("{seed:>6}  {}", line(&generated));
                shown += 1;
            }
        }
    }
    Ok(())
}

/// The name, then its theme and the words of it that are on the theme.
fn line(generated: &GeneratedName) -> String {
    let name = generated.name().as_str();
    match generated.theme() {
        Some(theme) => {
            let on: Vec<&str> = generated
                .content_words()
                .iter()
                .filter(|word| word.on_theme)
                .map(|word| word.text.as_str())
                .collect();
            format!("{name:<40} [{}: {}]", theme.as_str(), on.join(", "))
        }
        None => name.to_owned(),
    }
}
