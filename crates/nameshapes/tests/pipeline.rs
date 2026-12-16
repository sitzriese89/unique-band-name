//! The tool on a tiny excerpt of the artist table (`tests/fixtures/artist-excerpt.tsv`): rows in
//! the dump's format, with the names the report looks for. No test reads or downloads a dump.

use std::io::{Cursor, Write};

use lzma_rust2::{XzOptions, XzWriter};
use nameshapes::dump::{self, ARTIST_TABLE, DUMP_SHA256, Rows};
use nameshapes::lexicon::Lexicon;
use nameshapes::report;
use nameshapes::shapes::{Survey, TARGETS, shapes};

const EXCERPT: &str = include_str!("fixtures/artist-excerpt.tsv");

/// A few words of the generator's lists and four of its patterns, written out, so that these tests
/// do not change when the committed lists are generated again.
fn lexicon() -> Lexicon {
    Lexicon::from_lists(
        "silent | sound | 100\ncold | temperature | 80\nhollow | size | 100\ngolden | light | 90\n",
        "",
        "wolf wolves | creature | 100\nstone stones | nature | 100\nrose roses | nature | 90\n\
         day days | time | 70\nyear years | time | 70\ncobra cobras | creature | 70\n\
         rainbow rainbows | nature | 80\nearring earrings | object | 65\namber | material | 90\n",
        "sleep sleeps slept sleeping | intransitive | 90\n\
         wander wanders wandered wandering | intransitive | 80\n\
         coast coasts coasted coasting | intransitive | 60\n",
    )
}

const PATTERNS: &str = "adjective-noun | A | A | 7 | phrase | <Adjective> <Noun:any>\n\
adjective-nouns | A | A | 4 | phrase | <Adjective> <Nouns:described>\n\
nouns-in-mass | N | N | 3 | phrase | <Nouns:head> in <Mass:material>\n\
verbing-with-nouns | V | V | 3 | sentence | <Verb:ing,intransitive> with <Nouns:band>\n";

fn survey_of(text: &str) -> (Survey, Rows) {
    let lexicon = lexicon();
    let patterns = shapes(PATTERNS).expect("the patterns parse");
    let mut survey = Survey::new();
    let rows = dump::group_names(Cursor::new(text.as_bytes()), |name| {
        survey.add(name, &lexicon, &patterns);
    })
    .expect("the excerpt reads");
    (survey, rows)
}

fn target(survey: &Survey, label_start: &str) -> usize {
    let at = TARGETS
        .iter()
        .position(|t| t.label.starts_with(label_start))
        .unwrap_or_else(|| panic!("no target {label_start:?}"));
    survey.targets[at]
        .top(usize::MAX)
        .iter()
        .map(|(_, count)| count.count)
        .sum()
}

#[test]
fn only_the_names_of_groups_are_read() {
    let (_, rows) = survey_of(EXCERPT);
    assert_eq!(rows.artists, 24);
    // 20 groups of the excerpt; a person, a choir, an artist of no type and a name with a
    // backslash are left out.
    assert_eq!(rows.groups, 20);
}

#[test]
fn the_names_are_counted_once_and_in_plain_letters_only() {
    let (survey, _) = survey_of(EXCERPT);
    // 20 groups, less `Sigur Rós` and `AC/DC` (not plain letters) and `cold wolves` (a repeat).
    assert_eq!(survey.names, 17);
    assert_eq!(
        survey.templates.get("Adj Nouns"),
        2,
        "Silent Wolves, Cold Wolves"
    );
    let cold = survey.templates.top(usize::MAX);
    let all: usize = cold.iter().map(|(_, c)| c.count).sum();
    assert_eq!(all, 17);
}

#[test]
fn the_shapes_of_the_issue_are_counted() {
    let (survey, _) = survey_of(EXCERPT);
    assert_eq!(
        target(&survey, "an adjective as a plural"),
        1,
        "The Hollows"
    );
    assert_eq!(
        target(&survey, "a person noun"),
        2,
        "The Wanderers, The Coasters"
    );
    assert_eq!(target(&survey, "a comparative"), 1, "Colder Than You");
    assert_eq!(target(&survey, "an ordinal"), 1, "Third Day");
    assert_eq!(
        target(&survey, "a time of the creature"),
        1,
        "Year of the Cobra"
    );
    assert_eq!(target(&survey, "`Nobody"), 1, "Nobody Sleeps");
    assert_eq!(
        target(&survey, "a single word"),
        1,
        "Rainbow, but not Eurythmics: it is in no list"
    );
}

#[test]
fn the_patterns_cover_the_names_of_their_shape() {
    let (survey, _) = survey_of(EXCERPT);
    assert_eq!(
        survey.covered, 5,
        "Silent Wolves, Cold Wolves, Golden Earring, and two more"
    );
    assert_eq!(survey.covered_known, 5);
    assert!(survey.covered_known <= survey.known);
    assert!(survey.known <= survey.names);
    assert_eq!(survey.per_pattern["adjective-nouns"], 2);
}

#[test]
fn the_report_names_the_dump_and_lists_the_templates_in_a_fixed_order() {
    let (survey, rows) = survey_of(EXCERPT);
    let text = report::render(&survey, &rows);
    for part in [
        "# The shapes of real band names",
        "MusicBrainz sample dump 20261201-000001",
        DUMP_SHA256,
        "24 artists, 20 of them groups",
        "**17 names**",
        "## What the patterns cover",
        "## The shapes M8.5 considers",
        "## The top templates, all names",
        "## The most common words by class",
        "`Adj Nouns`",
        "Silent Wolves, Cold Wolves",
    ] {
        assert!(
            text.contains(part),
            "{part:?} is not in the report:\n{text}"
        );
    }
    let (again, rows) = survey_of(EXCERPT);
    assert_eq!(
        text,
        report::render(&again, &rows),
        "the same names, the same report"
    );
}

/// The excerpt as the dump has it: a `.tar.xz` with a table in `mbdump/`.
fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (path, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, path, *data).unwrap();
    }
    let tar = tar.into_inner().unwrap();
    let mut xz = XzWriter::new(Vec::new(), XzOptions::with_preset(1)).unwrap();
    xz.write_all(&tar).unwrap();
    xz.finish().unwrap()
}

#[test]
fn the_archive_is_read_as_a_stream_and_only_the_artist_table_is_used() {
    let bytes = archive(&[
        ("README", b"not a table\n"),
        ("mbdump/area", b"1\tnot an artist\n"),
        (ARTIST_TABLE, EXCERPT.as_bytes()),
        ("mbdump/artist_alias", b"1\t2\tOther Name\n"),
    ]);
    let mut names = Vec::new();
    let rows = dump::read_archive(Cursor::new(bytes), |name| names.push(name.to_owned())).unwrap();
    assert_eq!(
        rows,
        Rows {
            artists: 24,
            groups: 20
        }
    );
    assert_eq!(names[0], "The Hollows");
    assert_eq!(names.len(), 20);
}

#[test]
fn an_archive_without_the_artist_table_is_an_error() {
    let bytes = archive(&[("mbdump/area", b"1\tx\n")]);
    let error = dump::read_archive(Cursor::new(bytes), |_| {}).unwrap_err();
    assert!(error.contains("no mbdump/artist"), "{error}");
    assert!(dump::read_archive(Cursor::new(b"not xz at all".to_vec()), |_| {}).is_err());
}

#[test]
fn a_file_that_is_not_the_pinned_dump_is_refused_before_it_is_read() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mbdump-sample.tar.xz");
    std::fs::write(&path, archive(&[(ARTIST_TABLE, EXCERPT.as_bytes())])).unwrap();
    let error = dump::read_dump(&path, |_| panic!("a name was read")).unwrap_err();
    assert!(error.contains("is not the pinned dump"), "{error}");
    assert!(
        error.contains(DUMP_SHA256) && error.contains("data.metabrainz.org"),
        "{error}"
    );
    let missing = directory.path().join("missing");
    assert!(dump::sha256_of(&missing).is_err());
}

#[test]
fn a_row_needs_its_columns_and_no_backslash() {
    let row = |name: &str, kind: &str| {
        format!("1\tgid\t{name}\t{name}\t\\N\t\\N\t\\N\t\\N\t\\N\t\\N\t{kind}\t222")
    };
    let line = row("Wolf Parade", "2");
    let parsed = dump::parse_row(&line).unwrap();
    assert_eq!((parsed.name, parsed.is_group), ("Wolf Parade", true));
    assert!(!dump::parse_row(&row("Jane Wolf", "1")).unwrap().is_group);
    assert!(!dump::parse_row(&row("Choir", "\\N")).unwrap().is_group);
    assert!(dump::parse_row(&row("Tab\\tName", "2")).is_none());
    assert!(dump::parse_row(&row("", "2")).is_none());
    assert!(dump::parse_row("1\tgid\tShort").is_none());
}
