//! `cargo run -p wordlist -- --wordnet <english-wordnet-2026.xml.gz> --scowl <scowl-2020.12.07>`
//!
//! Writes `crates/core/words/{adjectives,adverbs,nouns,verbs}.txt` (ADR-28) and
//! `real.txt` (ADR-62). Options:
//!
//! - `--out <dir>`: where to write (default `crates/core/words`);
//! - `--explain <word>`: say what the tool makes of a word and why, and write nothing.

use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use ubn_core::{invented_stamp, possible_invented_words};
use wordlist::blocklist::{self, Blocklist};
use wordlist::boost::{self, Boost};
use wordlist::classes::{self, Source};
use wordlist::keep;
use wordlist::lists::Context;
use wordlist::output;
use wordlist::real;
use wordlist::scowl::Levels;
use wordlist::themes;
use wordlist::wordnet;

const USAGE: &str = "usage: wordlist --wordnet <english-wordnet-2026.xml.gz> --scowl <scowl-2020.12.07 directory> [--out <directory>] [--explain <word>]";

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
    let (mut wordnet_path, mut scowl_path, mut out, mut explain) =
        (None, None, PathBuf::from("crates/core/words"), None);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--wordnet" => wordnet_path = Some(PathBuf::from(value("--wordnet")?)),
            "--scowl" => scowl_path = Some(PathBuf::from(value("--scowl")?)),
            "--out" => out = PathBuf::from(value("--out")?),
            "--explain" => explain = Some(value("--explain")?),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let wordnet_path = wordnet_path.ok_or("--wordnet is required")?;
    let scowl_path = scowl_path.ok_or("--scowl is required")?;

    let bytes =
        std::fs::read(&wordnet_path).map_err(|e| format!("{}: {e}", wordnet_path.display()))?;
    let checksum: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if checksum != output::WORDNET_SHA256 {
        return Err(format!(
            "{} is not the pinned release {} (SHA-256 {checksum}, expected {}); download {}",
            wordnet_path.display(),
            output::WORDNET_VERSION,
            output::WORDNET_SHA256,
            output::WORDNET_URL
        ));
    }
    let mut xml = String::new();
    GzDecoder::new(&bytes[..])
        .read_to_string(&mut xml)
        .map_err(|e| format!("{}: {e}", wordnet_path.display()))?;
    let wordnet = wordnet::read(BufReader::new(xml.as_bytes()))?;

    let version = std::fs::read_to_string(scowl_path.join("VERSION")).unwrap_or_default();
    if version.trim() != output::SCOWL_VERSION {
        return Err(format!(
            "{} is not SCOWL {} (VERSION says {:?}); download {}",
            scowl_path.display(),
            output::SCOWL_VERSION,
            version.trim(),
            output::SCOWL_URL
        ));
    }
    let levels = Levels::load(&scowl_path.join("final"))?;
    let blocklist = Blocklist::parse(blocklist::COMMITTED)?;
    let pins = keep::parse(keep::COMMITTED)?;
    let hand_classes = classes::parse(classes::COMMITTED)?;
    let boost = Boost::parse(boost::COMMITTED)?;
    let hand_themes = themes::parse(themes::COMMITTED)?;
    let context = Context {
        wordnet: &wordnet,
        levels: &levels,
        blocklist: &blocklist,
        pins: &pins,
        classes: &hand_classes,
        boost: &boost,
        themes: &hand_themes,
    };

    if let Some(word) = explain {
        for line in context.explain(&word) {
            println!("{line}");
        }
        return Ok(());
    }

    let lists = context.build()?;
    let possible = possible_invented_words();
    let real = real::load(&scowl_path.join("final"), &possible)?;
    write(&out, "adjectives.txt", &output::adjectives(&lists))?;
    write(&out, "adverbs.txt", &output::adverbs(&lists))?;
    write(&out, "nouns.txt", &output::nouns(&lists))?;
    write(&out, "verbs.txt", &output::verbs(&lists))?;
    let stamp = invented_stamp(&possible);
    write(&out, "real.txt", &output::real(&real, &stamp))?;
    let from = |source: Source| {
        lists
            .adjectives
            .iter()
            .filter(|a| a.source == source)
            .count()
    };
    println!(
        "{} adjectives ({} by attribute, {} by definition, {} by hand), {} adverbs, {} nouns, \
         {} verbs, {} real words and names",
        lists.adjectives.len(),
        from(Source::Attribute),
        from(Source::Definition),
        from(Source::Hand),
        lists.adverbs.len(),
        lists.nouns.len(),
        lists.verbs.len(),
        real.len()
    );
    Ok(())
}

fn write(directory: &Path, name: &str, text: &str) -> Result<(), String> {
    let path = directory.join(name);
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}
