//! The open fonts of the crate are shipped as their licence allows (ADR-59): each with its
//! licence, and one with a reserved name only as it was published.
//!
//! All of it is read from the font and from the licence beside it. A name may be reserved in the
//! licence, or only in the font's own records, as Coiny's is.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use ttf_parser::Face;

/// The characters a logo is drawn from (SPEC §6.7); a font is cut down to them.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
    &+-_=.,:;!?'\"’‘“”–—…/\\()#*%$\
    ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ\
    ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŖŗŘřŚśŞşŠšȘșŢţŤťȚțŪūŮůŰűŲųŸŹźŻżŽžẞ";

const COPYRIGHT: u16 = 0;
const LICENCE: u16 = 13;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every font of the crate: its folder's name, the font and the licence.
fn fonts() -> Vec<(String, Vec<u8>, String)> {
    let mut fonts = Vec::new();
    for folder in fs::read_dir(repository().join("crates/logo/fonts")).unwrap() {
        let folder = folder.unwrap().path();
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let licence = fs::read_to_string(folder.join("OFL.txt"));
        let licence = licence.unwrap_or_else(|e| panic!("{name} has no OFL.txt: {e}"));
        let files = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path());
        let files: Vec<PathBuf> = files.filter(|f| !f.ends_with("OFL.txt")).collect();
        assert_eq!(files.len(), 1, "{name}: one font beside its licence");
        fonts.push((name, fs::read(&files[0]).unwrap(), licence));
    }
    fonts
}

/// The texts of the font's own records of one kind.
fn records(face: &Face, kind: u16) -> String {
    let names = face.names().into_iter().filter(|n| n.name_id == kind);
    let texts = names.map(|n| {
        n.to_string()
            .unwrap_or_else(|| n.name.iter().map(|&b| char::from(b)).collect())
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// What stands in a licence before its terms, which explain what a reserved name is.
fn head(licence: &str) -> &str {
    let terms = licence.find("This Font Software is licensed");
    &licence[..terms.unwrap_or(licence.len())]
}

/// Whether a text reserves a name.
fn reserves(text: &str) -> bool {
    let text = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        // Written as one word now and then.
        .replace("reservedfont", "reserved font");
    ["reserved font name", "reserved fontname"]
        .iter()
        .any(|phrase| {
            text.match_indices(phrase)
                .any(|(at, _)| !text[..at].ends_with("no "))
        })
}

/// Whether the font has nothing but the letters of the logos, or none of its tables for text.
fn is_cut_down(face: &Face) -> bool {
    let letters: BTreeSet<u32> = LETTERS.chars().map(u32::from).collect();
    let mut others = 0;
    for table in face.tables().cmap.into_iter().flat_map(|c| c.subtables) {
        table.codepoints(|c| others += usize::from(!letters.contains(&c)));
    }
    let text = [b"GSUB", b"GPOS", b"kern"].map(|tag| {
        let tag = ttf_parser::Tag::from_bytes(tag);
        face.raw_face().table(tag).is_some()
    });
    others == 0 || !text.contains(&true)
}

/// What is wrong with shipping this font beside this licence.
fn fault(font: &[u8], licence: &str) -> Option<String> {
    let face = Face::parse(font, 0).expect("a font");
    if !licence.contains("SIL OPEN FONT LICENSE Version 1.1")
        || !head(licence).contains("Copyright")
    {
        return Some("the licence is not whole".into());
    }
    if !records(&face, COPYRIGHT).contains("Copyright") {
        return Some("the font has lost its copyright line".into());
    }
    // A reservation may stand only there, so a font without it could hide one.
    if records(&face, LICENCE).is_empty() {
        return Some("the font has lost its licence record".into());
    }
    let reserved = [
        head(licence).to_string(),
        records(&face, COPYRIGHT),
        records(&face, LICENCE),
    ];
    if !reserved.iter().any(|text| reserves(text)) {
        return None;
    }
    if is_cut_down(&face) {
        return Some("it has a reserved name and is cut down".into());
    }
    // The script that fetches the fonts has the hashes of the published files.
    let script = repository().join("tools/letters/logo_fonts.py");
    let hash: String = Sha256::digest(font)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let published = fs::read_to_string(script).unwrap().contains(&hash);
    (!published).then(|| "it has a reserved name and is not the published file".into())
}

#[test]
fn every_font_has_its_licence_and_none_with_a_reserved_name_is_changed() {
    let fonts = fonts();
    assert!(!fonts.is_empty());
    for (name, font, licence) in &fonts {
        assert_eq!(fault(font, licence), None, "{name}");
    }
}

#[test]
fn every_font_of_the_crate_is_built_in() {
    let source = fs::read_to_string(repository().join("crates/logo/src/fonts/face.rs")).unwrap();
    for (name, ..) in fonts() {
        assert!(
            source.contains(&format!("fonts/{name}/")),
            "{name} is not used"
        );
    }
}

fn number(value: usize, bytes: usize) -> Vec<u8> {
    value.to_be_bytes()[8 - bytes..].to_vec()
}

/// The font with only `letters` in its table of characters, and without its tables for text:
/// what a tool that cuts fonts down leaves of them. Made here and never written, since such a
/// file may not be passed on.
fn cut(font: &[u8], letters: &str, keep_text: bool) -> Vec<u8> {
    let face = Face::parse(font, 0).unwrap();
    let mut wanted: Vec<char> = letters.chars().collect();
    wanted.sort_unstable();
    wanted.dedup();
    let groups: Vec<u8> = wanted
        .iter()
        .filter_map(|&c| Some((c, face.glyph_index(c)?)))
        .flat_map(|(c, glyph)| {
            let c = c as usize;
            [number(c, 4), number(c, 4), number(usize::from(glyph.0), 4)].concat()
        })
        .collect();
    // A table of the one format 12, for Windows and all of Unicode.
    let mut cmap = [
        number(0, 2),
        number(1, 2),
        number(3, 2),
        number(10, 2),
        number(12, 4),
    ]
    .concat();
    cmap.extend([number(12, 2), number(0, 2), number(16 + groups.len(), 4)].concat());
    cmap.extend([number(0, 4), number(groups.len() / 12, 4), groups].concat());

    let mut tables: Vec<(ttf_parser::Tag, Vec<u8>)> = Vec::new();
    for record in face.raw_face().table_records {
        let tag = record.tag;
        let is_text = [b"GSUB", b"GPOS", b"kern"]
            .map(ttf_parser::Tag::from_bytes)
            .contains(&tag);
        if tag == ttf_parser::Tag::from_bytes(b"cmap") {
            tables.push((tag, cmap.clone()));
        } else if keep_text || !is_text {
            tables.push((tag, face.raw_face().table(tag).unwrap().to_vec()));
        }
    }
    let mut out = [font[..4].to_vec(), number(tables.len(), 2), vec![0; 6]].concat();
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend(
            [
                tag.to_bytes().to_vec(),
                vec![0; 4],
                number(at, 4),
                number(data.len(), 4),
            ]
            .concat(),
        );
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// The font without its records of one kind, as some tools leave them out.
fn without_record(font: &[u8], kind: u16) -> Vec<u8> {
    let mut out = font.to_vec();
    let entry = (12..).step_by(16).find(|&at| &font[at..at + 4] == b"name");
    let entry = entry.unwrap();
    let at = u32::from_be_bytes(font[entry + 8..entry + 12].try_into().unwrap()) as usize;
    let word = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let entries = font[at + 6..at + 6 + 12 * usize::from(word(at + 2))].chunks(12);
    let kept: Vec<&[u8]> = entries.filter(|e| e[6..8] != kind.to_be_bytes()).collect();
    // The texts stay where they are; nothing names them any more.
    out[at + 2..at + 4].copy_from_slice(&number(kept.len(), 2));
    out[at + 6..at + 6 + 12 * kept.len()].copy_from_slice(&kept.concat());
    out
}

#[test]
fn a_cut_down_coiny_or_oleo_script_would_be_found() {
    for (name, own_only) in [("coiny", true), ("oleoscript", false)] {
        let (_, font, licence) = fonts().into_iter().find(|f| f.0 == name).unwrap();
        // Coiny's licence says nothing of a reserved name; the font itself does.
        assert_eq!(!reserves(head(&licence)), own_only, "{name}");
        let fault_of = |font: &[u8]| fault(font, &licence).unwrap_or_default();
        let cut_down = "it has a reserved name and is cut down";
        assert_eq!(fault_of(&cut(&font, LETTERS, false)), cut_down, "{name}");
        assert_eq!(fault_of(&cut(&font, LETTERS, true)), cut_down, "{name}");
        let silent = without_record(&cut(&font, LETTERS, false), LICENCE);
        assert_eq!(
            fault_of(&silent),
            "the font has lost its licence record",
            "{name}"
        );
        // Cut to other letters, it is still not what was published.
        let other = cut(&font, &format!("{LETTERS}€©"), true);
        assert!(
            fault_of(&other).ends_with("not the published file"),
            "{name}"
        );
    }
}

#[test]
fn a_name_is_reserved_in_any_wording() {
    let rest = "This Font Software is licensed under … \"Reserved Font Name\" refers to";
    for (line, expected) in [
        ("Copyright 2020 A", false),
        ("Copyright 2020 A, with Reserved\nFont Names \"B\".", true),
        ("Copyright 2020 A, with reserved fontname 'B'", true),
        // Righteous has a carriage return there, which a terminal hides.
        (
            "Copyright 2020 A, with Reserved\rFont Name \"Righteous\"",
            true,
        ),
        (
            "Copyright 2020 A, with ReservedFont Name \"Righteous\"",
            true,
        ),
        ("Copyright 2020 A,\nwith no Reserved Font Name.", false),
    ] {
        assert_eq!(
            reserves(head(&format!("{line}\n{rest}"))),
            expected,
            "{line}"
        );
    }
}
