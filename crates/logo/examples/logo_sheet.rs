//! Writes a folder of logos and its `key.tsv` for the blind sheet (`scripts/logo-sheet.mjs`,
//! CONTRIBUTING.md): one SVG for each name of a file, white and without a background, with seeds
//! in a row.
//!
//!     cargo run --release -p ubn-logo --example logo_sheet -- FOLDER NAMES.txt \
//!         [--style groove] [--run first] [--seed 500] [--slider 0.5]
//!
//! An existing file is never overwritten.

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ubn_core::refused_initials;
use ubn_logo::{Allowed, Fonts, Style, draw_allowed_with, initials};

const USAGE: &str = "usage: logo_sheet FOLDER NAMES.txt [--style groove] [--run first] \
[--seed 500] [--slider 0.5]";

struct Order {
    folder: String,
    names: String,
    style: Style,
    run: String,
    seed: u64,
    slider: f64,
}

fn order(arguments: impl Iterator<Item = String>) -> Result<Order, Box<dyn Error>> {
    let mut arguments = arguments;
    let (mut run, mut seed, mut slider) = ("first".to_string(), 500, 0.5);
    let mut style = Style::Groove;
    let mut plain = Vec::new();
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(USAGE);
        match argument.as_str() {
            "--style" => {
                let id = value()?;
                style = *Style::ALL.iter().find(|s| s.id() == id).ok_or(USAGE)?;
            }
            "--run" => run = value()?,
            "--seed" => seed = value()?.parse()?,
            "--slider" => slider = value()?.parse()?,
            _ => plain.push(argument),
        }
    }
    let [folder, names] = <[String; 2]>::try_from(plain).map_err(|_| USAGE)?;
    Ok(Order {
        folder,
        names,
        style,
        run,
        seed,
        slider,
    })
}

fn create(path: &Path, text: &str) -> Result<(), Box<dyn Error>> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(text.as_bytes())?;
    Ok(())
}

fn write(order: &Order) -> Result<usize, Box<dyn Error>> {
    let names = fs::read_to_string(&order.names)?;
    // A tab would part a line of the key.
    let names = names.replace('\t', " ");
    let names = names.lines().map(str::trim).filter(|n| !n.is_empty());
    let mut files = Vec::new();
    let mut key = String::from("# file\trun\tstyle\tname\tseed\n");
    // Every logo is drawn before the first file is written.
    for (name, seed) in names.zip(order.seed..) {
        let style = order.style.id();
        // As the logo page draws it.
        let monogram = initials(name).is_some_and(|initials| !refused_initials(&initials));
        let (fonts, allowed) = (Fonts::built_in(), Allowed { monogram });
        let svg = draw_allowed_with(&fonts, name, order.style, seed, order.slider, allowed)
            .map_err(|e| format!("{name}: {e}"))?
            .svg()
            .replacen("currentColor", "#fff", 1);
        let file = format!("{style}-{seed}.svg");
        key += &format!("{file}\t{}\t{style}\t{name}\t{seed}\n", order.run);
        files.push((file, svg));
    }
    let folder = Path::new(&order.folder);
    fs::create_dir_all(folder)?;
    let taken = files.iter().map(|f| f.0.as_str()).chain(["key.tsv"]);
    if let Some(file) = taken.map(|f| folder.join(f)).find(|f| f.exists()) {
        return Err(format!("{} exists and is not overwritten", file.display()).into());
    }
    for (file, svg) in &files {
        create(&folder.join(file), svg)?;
    }
    create(&folder.join("key.tsv"), &key)?;
    Ok(files.len())
}

fn main() -> ExitCode {
    match order(std::env::args().skip(1)).and_then(|o| write(&o)) {
        Ok(count) => {
            println!("{count} logos written");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
