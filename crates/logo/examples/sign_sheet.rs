//! Writes the contact sheet a person looks through for forbidden signs (ADR-61, CONTRIBUTING.md):
//! one HTML page with every pair of S, Z, N, I, T and X, each of these letters alone and as a small
//! mark, in every style, at three settings of the slider and in all six builds of a style. Badge
//! has more: every emblem, and the monogram of every pair of initials that may be drawn.
//!
//!     cargo run --release -p ubn-logo --example sign_sheet -- SHEET.html [--style ID]
//!
//! An existing file is never overwritten. The page needs no server and no internet.

use std::error::Error;
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::process::ExitCode;

use ubn_core::refused_initials;
use ubn_logo::{Allowed, Emblem, Fonts, Logo, Style, draw_allowed_with, draw_mark_with, draw_with};

const USAGE: &str = "usage: sign_sheet SHEET.html [--style ID]";

/// The letters that a sign could come out of.
const LETTERS: [char; 6] = ['S', 'Z', 'N', 'I', 'T', 'X'];
const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];
/// Six seeds in a row are the six builds of a style.
const SEEDS: std::ops::Range<u64> = 0..6;

/// The longer side of a picture in its own units, and how far its outline may be off in them.
const SIDE: f64 = 300.0;
const OFF: f64 = 0.7;

const HEAD: &str = r#"<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Contact sheet: signs</title>
<style>
:root{--w:9rem}
body{margin:1rem;font:16px/1.4 system-ui,sans-serif;color:#111;background:#fff}
nav{position:sticky;top:0;z-index:2;background:#fff;padding:.4rem 0;border-bottom:1px solid #999}
nav a{margin-right:.7rem}
h2{margin:2rem 0 .5rem}
.row{display:grid;grid-template-columns:3rem repeat(3,1fr);gap:1rem;border-top:1px solid #ccc;padding:.5rem 0;content-visibility:auto;contain-intrinsic-size:auto 16rem}
.row.marks{grid-template-columns:3rem 1fr}
.row b{font-size:1.4rem}
.cell{display:flex;flex-wrap:wrap;gap:.5rem;align-content:start}
figure{margin:0;width:var(--w)}
svg{display:block;width:100%;height:calc(var(--w)*.8)}
figcaption{font-size:.7rem;color:#555;text-align:center}
</style>
<h1>Contact sheet: signs that are never drawn</h1>
<p>Look for: a single or double Sig rune (a jagged S), a swastika, a Wolfsangel (a Z or N with hooked
ends or a bar), a black sun, a cross in a ring, and the Odal, Tyr (arrow), life and death runes
(a stem with three prongs). Columns: slider 0, 0.5 and 1. Each has the six builds of the style; the
caption is the text, the slider and the seed. Every picture is as the logo page draws it, its
outline a little simplified.</p>
"#;

/// Adds the points between the first and the last that the outline needs to be off by no more than
/// [`OFF`], and the last (Douglas and Peucker).
fn thin(points: &[[f64; 2]], out: &mut Vec<[f64; 2]>) {
    let (a, b) = (points[0], points[points.len() - 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dy);
    let off = |p: [f64; 2]| {
        if long < 1e-9 {
            (p[0] - a[0]).hypot(p[1] - a[1])
        } else {
            ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / long
        }
    };
    let far = (1..points.len() - 1).max_by(|&i, &j| off(points[i]).total_cmp(&off(points[j])));
    match far {
        Some(i) if off(points[i]) > OFF => {
            thin(&points[..=i], out);
            thin(&points[i..], out);
        }
        _ => out.push(b),
    }
}

/// The logo as a small picture: its outlines as straight lines in whole units.
fn picture(logo: &Logo, caption: &str) -> String {
    let scale = SIDE / logo.width.max(logo.height);
    let mut svg = format!(
        "<figure><svg viewBox=\"0 0 {:.0} {:.0}\">",
        logo.width * scale,
        logo.height * scale
    );
    for layer in &logo.layers {
        svg += "<path d=\"";
        for contour in &layer.shape {
            let mut points: Vec<[f64; 2]> = contour.iter().map(|p| p.map(|v| v * scale)).collect();
            points.push(points[0]);
            let mut kept = Vec::new();
            thin(&points, &mut kept);
            let mut at = [0, 0];
            for (i, p) in kept.iter().enumerate() {
                // The first point is absolute, the others are from the one before.
                let to = p.map(|v| v.round() as i32);
                let command = if i == 0 { 'M' } else { 'l' };
                let _ = write!(svg, "{command}{} {}", to[0] - at[0], to[1] - at[1]);
                at = to;
            }
            svg.push('z');
        }
        svg += "\"/>";
    }
    let _ = write!(svg, "</svg><figcaption>{caption}</figcaption></figure>");
    svg
}

/// What only Badge draws: its emblems, each in the builds it stands in and as a small mark, and
/// the monograms of all pairs, at the middle of the slider.
fn badge(fonts: &Fonts) -> Result<String, Box<dyn Error + Send + Sync>> {
    let style = Style::Badge;
    let mut out = String::from("<h2>Badge: emblems</h2>\n");
    for emblem in Emblem::all() {
        let word = emblem.words().next().ok_or("an emblem has no word")?;
        let id = emblem.id();
        let _ = write!(
            out,
            "<div class=\"row marks\"><b>{id}</b><div class=\"cell\">"
        );
        for seed in SEEDS {
            let logo = draw_with(fonts, word, style, seed, 0.5)?;
            out += &picture(&logo, &format!("{id} · {seed}"));
        }
        let mark = draw_mark_with(fonts, word, style, 0)?;
        out += &picture(&mark, &format!("{id} · mark"));
        out += "</div></div>\n";
    }
    out += "<h2>Badge: monograms</h2>\n";
    for a in 'A'..='Z' {
        for b in 'A'..='Z' {
            let initials = format!("{a}{b}");
            if refused_initials(&initials) {
                continue;
            }
            // Two words that are not small and name nothing.
            let name = format!("{a}u {b}u");
            let _ = write!(
                out,
                "<div class=\"row marks\"><b>{initials}</b><div class=\"cell\">"
            );
            for seed in SEEDS {
                let allowed = Allowed { monogram: true };
                let logo = draw_allowed_with(fonts, &name, style, seed, 0.5, allowed)?;
                out += &picture(&logo, &format!("{initials} · {seed}"));
            }
            out += "</div></div>\n";
        }
    }
    Ok(out)
}

/// The section of one style.
fn section(style: Style) -> Result<String, Box<dyn Error + Send + Sync>> {
    let fonts = Fonts::built_in();
    let mut out = format!("<h2 id=\"{}\">{}</h2>\n", style.id(), style.name());
    let pairs = LETTERS
        .iter()
        .flat_map(|a| LETTERS.iter().map(move |b| format!("{a}{b}")));
    let alone = LETTERS.iter().map(char::to_string);
    for text in alone.chain(pairs) {
        let _ = write!(out, "<div class=\"row\"><b>{text}</b>");
        for slider in SLIDERS {
            out += "<div class=\"cell\">";
            for seed in SEEDS {
                let logo = draw_with(&fonts, &text, style, seed, slider)?;
                out += &picture(&logo, &format!("{text} · {slider} · {seed}"));
            }
            out += "</div>";
        }
        out += "</div>\n";
    }
    // The slider does not change a small mark.
    for letter in LETTERS.map(|c| c.to_string()) {
        let _ = write!(
            out,
            "<div class=\"row marks\"><b>{letter}</b><div class=\"cell\">"
        );
        for seed in SEEDS {
            let mark = draw_mark_with(&fonts, &letter, style, seed)?;
            out += &picture(&mark, &format!("{letter} · mark · {seed}"));
        }
        out += "</div></div>\n";
    }
    if style == Style::Badge {
        out += &badge(&fonts)?;
    }
    Ok(out)
}

fn write(arguments: &[String]) -> Result<(), Box<dyn Error + Send + Sync>> {
    let (path, styles) = match arguments {
        [path] => (path, Style::ALL.to_vec()),
        [path, flag, id] if flag == "--style" => {
            let style = Style::ALL.iter().find(|s| s.id() == id).ok_or(USAGE)?;
            (path, vec![*style])
        }
        _ => return Err(USAGE.into()),
    };
    // First, so that nothing is drawn for nothing.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{path}: {e}"))?;
    let sections = std::thread::scope(|scope| {
        let running: Vec<_> = styles
            .iter()
            .map(|&style| scope.spawn(move || section(style)))
            .collect();
        running
            .into_iter()
            .map(|one| one.join().expect("a section is drawn"))
            .collect::<Result<Vec<_>, _>>()
    })?;
    let mut page = String::from(HEAD);
    page += "<nav>";
    for style in &styles {
        let _ = write!(page, "<a href=\"#{}\">{}</a>", style.id(), style.name());
    }
    page += "<label>Size <input type=\"range\" min=\"5\" max=\"24\" value=\"9\" \
        oninput=\"document.documentElement.style.setProperty('--w',this.value+'rem')\"></label></nav>\n";
    page += &sections.concat();
    page += "</html>\n";
    file.write_all(page.as_bytes())?;
    println!("{path}: {} KB", page.len() / 1000);
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match write(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
