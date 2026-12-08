//! Prints generated band names for review (SPEC §6.5, ADR-21): the names for seeds `0..N`.
//!
//! ```text
//! cargo run -q -p ubn-core --example generator_samples -- 50
//! ```
//!
//! Each PR that changes the word lists or the patterns lists such samples.

use std::process::ExitCode;

fn main() -> ExitCode {
    let count = match std::env::args().nth(1) {
        None => 20,
        Some(arg) => match arg.parse::<u64>() {
            Ok(count) => count,
            Err(_) => {
                eprintln!("usage: generator_samples [COUNT]");
                return ExitCode::FAILURE;
            }
        },
    };
    for seed in 0..count {
        println!("{seed:>4}  {}", ubn_core::generate_name(seed).as_str());
    }
    ExitCode::SUCCESS
}
