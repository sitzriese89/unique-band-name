//! Which share of the generated names is the exact name of an artist in the MusicBrainz sample
//! dump, by idea (M13.2). The names are those of the lists `generator_stats` counts
//! (`ubn_core::visitor_lists`), so a change of the ideas shows in both.
//!
//! ```text
//! cargo run --release -q -p nameshapes --example taken_names -- --dump <mbdump-sample.tar.xz>
//! ```
//!
//! The dump is the pinned one of `nameshapes` (see its README): its SHA-256 is checked first. No
//! test or CI run reads it.

use std::path::Path;
use std::process::ExitCode;

use nameshapes::dump;
use nameshapes::taken::Taken;
use ubn_core::{GenerateOptions, LIST_VISITORS, visitor_lists};

const USAGE: &str = "usage: taken_names --dump <mbdump-sample.tar.xz>";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let [flag, path] = args.as_slice() else {
        return Err("--dump is required".into());
    };
    if flag != "--dump" {
        return Err(format!("unknown argument {flag:?}"));
    }
    let mut names = Vec::new();
    for visitor in 0..LIST_VISITORS {
        let lists =
            visitor_lists(&GenerateOptions::default(), visitor).map_err(|e| e.to_string())?;
        names.extend(lists.into_iter().flatten());
    }
    let mut taken = Taken::new(
        names
            .iter()
            .map(|name| (name.idea().as_str(), name.name().as_str())),
    );
    eprintln!("checking {path} against the pinned SHA-256, then reading it ...");
    let rows = dump::read_dump_artists(Path::new(path), |artist| taken.artist(artist.name))?;
    print!("{}", taken.render(&rows));
    Ok(())
}
