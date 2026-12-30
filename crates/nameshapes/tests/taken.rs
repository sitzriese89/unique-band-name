//! The taken names, on the small excerpt of the artist table and on a `.tar.xz` made of it. No
//! test reads or downloads a dump.

use std::io::{Cursor, Write};

use lzma_rust2::{XzOptions, XzWriter};
use nameshapes::dump::{self, ARTIST_TABLE, Rows};
use nameshapes::taken::Taken;

const EXCERPT: &str = include_str!("fixtures/artist-excerpt.tsv");

/// The names shown and the artists of the excerpt, then the report.
fn report(shown: &[(&'static str, &str)]) -> String {
    let mut taken = Taken::new(shown.iter().copied());
    let rows = dump::artists(Cursor::new(EXCERPT.as_bytes()), |artist| {
        taken.artist(artist.name);
    })
    .expect("the excerpt reads");
    taken.render(&rows)
}

/// The cells of the row that starts with `first`.
fn row(text: &str, first: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            line.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .find(|cells| cells.first().is_some_and(|cell| cell == first))
        .unwrap_or_else(|| panic!("no row {first:?} in\n{text}"))
}

#[test]
fn a_name_is_taken_when_an_artist_has_the_same_normalized_name() {
    // Taken: a group's name, its case and a leading "the" aside, accents aside, a person's and
    // that of an artist of no type. Not taken: a part of a name and a longer one.
    let shown = [
        ("clash", "Wolf Parade"),
        ("clash", "WOLF PARADE"),
        ("clash", "Hollows"),
        ("clash", "Sigur Ros"),
        ("clash", "Parade"),
        ("world", "Jane Wolf"),
        ("world", "The Cold Wolves Tribute"),
        ("world", "Silent Wolves Rise"),
    ];
    let text = report(&shown);
    // Shown: names, taken, share; then the same of distinct names ("Wolf Parade" once).
    assert_eq!(
        row(&text, "clash"),
        ["clash", "5", "4", "80.0%", "4", "3", "75.0%"]
    );
    assert_eq!(
        row(&text, "world"),
        ["world", "3", "2", "66.7%", "3", "2", "66.7%"]
    );
    assert_eq!(
        row(&text, "all"),
        ["all", "8", "6", "75.0%", "7", "5", "71.4%"]
    );
    // Every idea has a row, also one with no names.
    for idea in ubn_core::ideas() {
        row(&text, idea.id);
    }
    assert_eq!(
        row(&text, "sunny-side"),
        ["sunny-side", "0", "0", "0.0%", "0", "0", "0.0%"]
    );
    assert!(text.contains("24 artists"), "{text}");
    assert_eq!(text, report(&shown), "the same names, the same report");
}

#[test]
fn every_artist_of_the_table_is_read_not_only_groups() {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(EXCERPT.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(&mut header, ARTIST_TABLE, EXCERPT.as_bytes())
        .unwrap();
    let mut xz = XzWriter::new(Vec::new(), XzOptions::with_preset(1)).unwrap();
    xz.write_all(&tar.into_inner().unwrap()).unwrap();
    let bytes = xz.finish().unwrap();

    let mut names = Vec::new();
    let rows = dump::read_archive_artists(Cursor::new(bytes), |artist| {
        names.push(artist.name.to_owned());
    })
    .unwrap();
    assert_eq!(
        rows,
        Rows {
            artists: 24,
            groups: 20
        }
    );
    // All but the name with a backslash.
    assert_eq!(names.len(), 23);
    assert!(names.contains(&"Jane Wolf".to_owned()));
}
