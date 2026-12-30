//! The pinned MusicBrainz dump and the stream of group names in it.
//!
//! The file is `mbdump-sample.tar.xz`, the smallest official dump with artist names (345 MiB,
//! against 2 GB for the JSON `artist.tar.xz` and 7 GB for `mbdump.tar.bz2`). Its `mbdump/artist`
//! table is core data, which MusicBrainz releases under CC0. It is read as a stream: the
//! archive is decompressed and walked entry by entry, and only that one table is read, line by
//! line, so nothing but a name is ever held in memory.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use lzma_rust2::XzReader;
use sha2::{Digest, Sha256};

/// The dump this tool is pinned to.
pub const DUMP_VERSION: &str = "MusicBrainz sample dump 20261201-000001";
/// Where to download it. One request, with a descriptive `User-Agent` (no scraping of the API).
pub const DUMP_URL: &str =
    "https://data.metabrainz.org/pub/musicbrainz/data/sample/20261201-000001/mbdump-sample.tar.xz";
/// The SHA-256 of the file, checked before anything is read.
pub const DUMP_SHA256: &str = "6d8d19356acb727a38e9f3e45d107d49f153c177f05b34d7e8e4893e11a730eb";
/// The size of the file, in bytes.
pub const DUMP_BYTES: u64 = 361_737_140;
/// The table with the artist names, inside the archive.
pub const ARTIST_TABLE: &str = "mbdump/artist";

/// `artist.type` of a group in the dump's `artist_type` table (1 is a person, 2 a group).
const GROUP: &str = "2";

/// The SHA-256 of a file, read in blocks.
pub fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut block = vec![0u8; 1 << 20];
    loop {
        let read = file
            .read(&mut block)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&block[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Checks the file against the pinned checksum.
pub fn verify(path: &Path) -> Result<(), String> {
    let checksum = sha256_of(path)?;
    if checksum == DUMP_SHA256 {
        Ok(())
    } else {
        Err(format!(
            "{} is not the pinned dump {DUMP_VERSION} (SHA-256 {checksum}, expected {DUMP_SHA256}); download {DUMP_URL}",
            path.display()
        ))
    }
}

/// How many artists the table had and how many of them are groups.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub artists: usize,
    pub groups: usize,
}

/// One row of the `artist` table, as far as this tool reads it.
#[derive(Debug, PartialEq, Eq)]
pub struct Artist<'a> {
    pub name: &'a str,
    pub is_group: bool,
}

/// Reads a row: tab-separated, the name is the third column (`id`, `gid`, `name`, `sort_name`,
/// the dates, then the type in the eleventh). A row with fewer columns, or a name with a
/// backslash (the dump escapes tabs and newlines with one), is skipped.
pub fn parse_row(line: &str) -> Option<Artist<'_>> {
    let fields: Vec<&str> = line.split('\t').collect();
    let (name, kind) = (*fields.get(2)?, *fields.get(10)?);
    if name.is_empty() || name.contains('\\') {
        return None;
    }
    Some(Artist {
        name,
        is_group: kind == GROUP,
    })
}

/// Calls `each` with the name of every group in an artist table, one per line.
pub fn group_names(table: impl BufRead, mut each: impl FnMut(&str)) -> Result<Rows, String> {
    artists(table, |artist| {
        if artist.is_group {
            each(artist.name);
        }
    })
}

/// Calls `each` with every artist of an artist table, of whatever type, one per line.
pub fn artists(table: impl BufRead, mut each: impl FnMut(Artist<'_>)) -> Result<Rows, String> {
    let mut rows = Rows::default();
    let mut line = Vec::new();
    let mut table = table;
    loop {
        line.clear();
        let read = table
            .read_until(b'\n', &mut line)
            .map_err(|e| format!("reading the artist table: {e}"))?;
        if read == 0 {
            return Ok(rows);
        }
        let Ok(text) = std::str::from_utf8(&line) else {
            continue;
        };
        rows.artists += 1;
        if let Some(artist) = parse_row(text.trim_end_matches(['\n', '\r'])) {
            rows.groups += usize::from(artist.is_group);
            each(artist);
        }
    }
}

/// Streams the `.tar.xz` archive, finds the artist table and reads the group names in it. The
/// rest of the archive is not read.
pub fn read_archive(archive: impl Read, mut each: impl FnMut(&str)) -> Result<Rows, String> {
    read_archive_artists(archive, |artist| {
        if artist.is_group {
            each(artist.name);
        }
    })
}

/// As [`read_archive`], with every artist of the table.
pub fn read_archive_artists(
    archive: impl Read,
    each: impl FnMut(Artist<'_>),
) -> Result<Rows, String> {
    let mut tar = tar::Archive::new(XzReader::new(BufReader::new(archive), false));
    let entries = tar.entries().map_err(|e| format!("the archive: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("the archive: {e}"))?;
        let path = entry.path().map_err(|e| format!("the archive: {e}"))?;
        if path.as_ref() == Path::new(ARTIST_TABLE) {
            return artists(BufReader::new(entry), each);
        }
    }
    Err(format!("the archive has no {ARTIST_TABLE}"))
}

/// Verifies the dump file and opens it.
fn open_pinned(path: &Path) -> Result<File, String> {
    verify(path)?;
    File::open(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Verifies the dump file and reads the group names in it.
pub fn read_dump(path: &Path, each: impl FnMut(&str)) -> Result<Rows, String> {
    read_archive(open_pinned(path)?, each)
}

/// Verifies the dump file and reads every artist in it.
pub fn read_dump_artists(path: &Path, each: impl FnMut(Artist<'_>)) -> Result<Rows, String> {
    read_archive_artists(open_pinned(path)?, each)
}
