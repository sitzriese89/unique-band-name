//! Prints invented words for review (SPEC §6.5, ADR-46): the words of seeds `0..N`, one per
//! line, unfiltered. `--stats` prints numbers over the same seeds instead.
//!
//! ```text
//! cargo run -q -p ubn-core --example invented_samples -- 40
//! cargo run -q -p ubn-core --example invented_samples -- 10000 --stats
//! ```

use std::collections::HashSet;
use std::process::ExitCode;

use ubn_core::invented_word;

const USAGE: &str = "usage: invented_samples [COUNT] [--stats]";

fn main() -> ExitCode {
    let mut count: u64 = 20;
    let mut stats = false;
    for arg in std::env::args().skip(1) {
        match arg.parse() {
            Ok(number) => count = number,
            Err(_) if arg == "--stats" => stats = true,
            Err(_) => {
                eprintln!("not a count: {arg:?}\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    if !stats {
        for seed in 0..count {
            println!("{seed:>4}  {}", invented_word(seed).word);
        }
        return ExitCode::SUCCESS;
    }
    let words: Vec<_> = (0..count).map(invented_word).collect();
    let distinct: HashSet<&str> = words.iter().map(|w| w.word.as_str()).collect();
    let attempts: u64 = words.iter().map(|w| u64::from(w.attempts)).sum();
    let most = words.iter().map(|w| w.attempts).max().unwrap_or(0);
    println!("seeds: {count}");
    println!("distinct words: {}", distinct.len());
    println!(
        "walks per word: {:.2} on average, {most} at most",
        attempts as f64 / count.max(1) as f64
    );
    ExitCode::SUCCESS
}
