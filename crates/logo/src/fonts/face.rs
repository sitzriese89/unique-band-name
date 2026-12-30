//! The letters of the open fonts as shapes. A letter that a font lacks is made of its base
//! letter and the crate's own accents, so that every style draws the same characters.

use std::borrow::Cow;

use ttf_parser::{Face, OutlineBuilder};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{decompose_canonical, is_combining_mark};

use crate::LogoError;
use crate::brush::{End, Node, stroke};
use crate::geom::{Point, add, angle, distance, mul, sub};
use crate::letters::spell;
use crate::shape::{Contour, Shape, union};

use super::cast::{bent, mapped, moved};
use super::{H, frame};

/// An open font of `crates/logo/fonts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Anton,
    Shrikhand,
    Bevan,
    DelaGothicOne,
    OleoScript,
    BagelFatOne,
    Coiny,
    Outfit,
}

impl Font {
    pub const ALL: [Font; 8] = [
        Font::Anton,
        Font::Shrikhand,
        Font::Bevan,
        Font::DelaGothicOne,
        Font::OleoScript,
        Font::BagelFatOne,
        Font::Coiny,
        Font::Outfit,
    ];

    /// The name of its folder in `crates/logo/fonts`.
    pub fn id(self) -> &'static str {
        match self {
            Font::Anton => "anton",
            Font::Shrikhand => "shrikhand",
            Font::Bevan => "bevan",
            Font::DelaGothicOne => "delagothicone",
            Font::OleoScript => "oleoscript",
            Font::BagelFatOne => "bagelfatone",
            Font::Coiny => "coiny",
            Font::Outfit => "outfit",
        }
    }

    fn file(self) -> &'static [u8] {
        match self {
            Font::Anton => include_bytes!("../../fonts/anton/Anton-Regular.ttf"),
            Font::Shrikhand => include_bytes!("../../fonts/shrikhand/Shrikhand-Regular.ttf"),
            Font::Bevan => include_bytes!("../../fonts/bevan/Bevan-Regular.ttf"),
            Font::DelaGothicOne => {
                include_bytes!("../../fonts/delagothicone/DelaGothicOne-Regular.ttf")
            }
            Font::OleoScript => include_bytes!("../../fonts/oleoscript/OleoScript-Bold.ttf"),
            Font::BagelFatOne => include_bytes!("../../fonts/bagelfatone/BagelFatOne-Regular.ttf"),
            Font::Coiny => include_bytes!("../../fonts/coiny/Coiny-Regular.ttf"),
            Font::Outfit => include_bytes!("../../fonts/outfit/Outfit-Medium.ttf"),
        }
    }
}

/// The fonts that are there to draw with. All of them are built into the crate; a program that
/// is loaded over a network starts with none and adds each when a logo asks for it.
#[derive(Debug, Clone, Default)]
pub struct Fonts([Option<Cow<'static, [u8]>>; Font::ALL.len()]);

impl Fonts {
    pub fn none() -> Fonts {
        Fonts::default()
    }

    pub fn built_in() -> Fonts {
        Fonts(Font::ALL.map(|font| Some(Cow::Borrowed(font.file()))))
    }

    /// Adds the file of a font. Says whether it is one.
    pub fn add(&mut self, font: Font, file: Vec<u8>) -> bool {
        let sound = Face::parse(&file, 0).is_ok();
        if sound {
            self.0[font as usize] = Some(Cow::Owned(file));
        }
        sound
    }
}

/// One letter of a word as typed, with the accents typed after it that it has no form with.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sign {
    pub letter: char,
    marks: Vec<char>,
}

/// The canonical parts of a letter: its base and its accents.
fn taken_apart(c: char) -> Vec<char> {
    let mut parts = Vec::new();
    decompose_canonical(c, |part| parts.push(part));
    parts
}

/// The base of `parts` with as many of the accents as there is one character for.
fn put_together(parts: impl Iterator<Item = char>) -> Option<Sign> {
    let mut parts = parts.nfc();
    Some(Sign {
        letter: parts.next()?,
        marks: parts.collect(),
    })
}

/// The capital of a letter, or the character itself.
pub(crate) fn capital(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(one), None) => one,
        _ if c == 'ß' => 'ẞ',
        _ => c,
    }
}

impl Sign {
    pub(super) fn upper(&self) -> Sign {
        let mut parts = taken_apart(self.letter);
        parts[0] = capital(parts[0]);
        let parts = parts.into_iter().chain(self.marks.iter().copied());
        put_together(parts).unwrap_or_else(|| self.clone())
    }

    pub(super) fn lower(&self) -> Sign {
        let mut parts = taken_apart(self.letter);
        let mut lower = parts[0].to_lowercase();
        if let (Some(one), None) = (lower.next(), lower.next()) {
            parts[0] = one;
        }
        let parts = parts.into_iter().chain(self.marks.iter().copied());
        put_together(parts).unwrap_or_else(|| self.clone())
    }
}

/// The signs of a word. The characters are those of the crate's own letters, so that no style
/// refuses what another draws; the first one that is not among them is named.
pub(super) fn read(word: &str) -> Result<Vec<Sign>, LogoError> {
    spell(word).map_err(LogoError::MissingLetter)?;
    let mut signs: Vec<Sign> = Vec::new();
    for c in word.nfc() {
        match signs.last_mut() {
            Some(last) if is_combining_mark(c) => last.marks.push(c),
            _ => signs.push(Sign {
                letter: match c {
                    '´' | '`' => '\'',
                    '„' => '"',
                    '‐' | '‑' | '‒' | '−' => '-',
                    'ſ' => 's',
                    c => c,
                },
                marks: Vec::new(),
            }),
        }
    }
    Ok(signs)
}

/// The outline of a glyph as short lines, y down.
struct Outline {
    scale: f64,
    shape: Shape,
    line: Contour,
}

impl Outline {
    fn point(&self, x: f32, y: f32) -> Point {
        [f64::from(x) * self.scale, -f64::from(y) * self.scale]
    }

    fn curve(&mut self, controls: &[Point]) {
        let Some(&from) = self.line.last() else {
            return;
        };
        let points: Vec<Point> = [&[from], controls].concat();
        let last = points.len() - 1;
        let turn: f64 = (1..last)
            .map(|i| angle(sub(points[i], points[i - 1]), sub(points[i + 1], points[i])))
            .map(libm::fabs)
            .sum();
        let length: f64 = points.windows(2).map(|w| distance(w[0], w[1])).sum();
        // Pieces short enough for the SVG to see a curve in them.
        let steps = (turn / 0.2)
            .max(length / (0.09 * H))
            .ceil()
            .clamp(1.0, 24.0);
        for s in 1..=steps as usize {
            let t = s as f64 / steps;
            let mut row = points.clone();
            while row.len() > 1 {
                row = row
                    .windows(2)
                    .map(|w| add(w[0], mul(sub(w[1], w[0]), t)))
                    .collect();
            }
            self.line.push(row[0]);
        }
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.line = vec![self.point(x, y)];
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.line.push(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.curve(&[self.point(x1, y1), self.point(x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.curve(&[self.point(x1, y1), self.point(x2, y2), self.point(x, y)]);
    }

    fn close(&mut self) {
        let line = std::mem::take(&mut self.line);
        if line.len() > 2 {
            self.shape.push(line);
        }
    }
}

/// An opened font, scaled so that its capitals are as high as those of every style.
pub(super) struct Letters<'a> {
    face: Face<'a>,
    /// How much narrower a V gets towards its foot: Coiny's own reads as a U.
    taper: f64,
    scale: f64,
    /// The width of an upright stroke.
    stem: f64,
}

impl<'a> Letters<'a> {
    pub(super) fn of(fonts: &'a Fonts, font: Font) -> Result<Letters<'a>, LogoError> {
        let file = fonts.0[font as usize].as_deref();
        let face = file.and_then(|file| Face::parse(file, 0).ok());
        let face = face.ok_or(LogoError::MissingFont(font))?;
        let mut letters = Letters {
            face,
            taper: if font == Font::Coiny { 0.5 } else { 0.0 },
            scale: 1.0,
            stem: 0.0,
        };
        let [_, top, _, bottom] = frame(&letters.outline('H').unwrap_or_default());
        letters.scale = H / (bottom - top);
        let [left, _, right, _] = frame(&letters.outline('l').unwrap_or_default());
        letters.stem = (right - left).min(0.4 * H);
        Ok(letters)
    }

    /// The font's own drawing of a character, on the line y = 0.
    fn outline(&self, c: char) -> Option<Shape> {
        let mut outline = Outline {
            scale: self.scale,
            shape: Shape::new(),
            line: Contour::new(),
        };
        self.face
            .outline_glyph(self.face.glyph_index(c)?, &mut outline)?;
        // Parts that lie over each other become one, and holes turn the other way.
        let shape = union(&outline.shape);
        if self.taper > 0.0 && matches!(c, 'V' | 'v') {
            let [left, top, right, bottom] = frame(&shape);
            let middle = (left + right) / 2.0;
            return Some(bent(&shape, |[x, y]| {
                let down = (y - top) / (bottom - top);
                [middle + (x - middle) * (1.0 - self.taper * down), y]
            }));
        }
        Some(shape).filter(|shape| !shape.is_empty())
    }

    /// The shape of a letter. A sign has always one: [`read`] refuses the others.
    pub(super) fn letter(&self, sign: &Sign) -> Shape {
        if sign.marks.is_empty()
            && let Some(shape) = self.outline(sign.letter).or_else(|| self.made(sign.letter))
        {
            return shape;
        }
        let mut parts = vec![sign.letter];
        if self.outline(sign.letter).is_none() {
            parts = taken_apart(sign.letter);
        }
        parts.extend(&sign.marks);
        let base = match parts[0] {
            'i' if parts.len() > 1 && above(parts[1]) => 'ı',
            other => other,
        };
        let shape = self
            .outline(base)
            .or_else(|| self.made(base))
            .or_else(|| self.outline(capital(base)))
            .unwrap_or_default();
        self.marked(shape, parts[0], &parts[1..])
    }

    /// Characters that are made of others of the font.
    fn made(&self, c: char) -> Option<Shape> {
        let barred = |c: char, middle: f64, tilt: f64| {
            let shape = self.outline(c)?;
            let [left, _, right, _] = frame(&shape);
            let (x, far) = if c == 'd' {
                (right - 0.5 * self.stem, 0.8 * self.stem)
            } else {
                (left + 0.5 * self.stem, 0.85 * self.stem)
            };
            let ends = [
                [x - far, -middle * H + tilt * H],
                [x + far, -middle * H - tilt * H],
            ];
            Some(self.with_lines(shape, &[&ends], 0.34))
        };
        match c {
            '…' => {
                let dot = self.outline('.')?;
                let [left, _, right, _] = frame(&dot);
                let step = 1.35 * (right - left);
                let dots = (0..3).map(|i| moved(&dot, [f64::from(i) * step, 0.0]));
                Some(dots.flatten().collect())
            }
            'ẞ' => self.outline('ß'),
            'Đ' => self.outline('Ð'),
            'đ' => barred('d', 0.84, 0.0),
            'ł' => barred('l', 0.55, 0.07),
            'Ł' => barred('L', 0.5, 0.07),
            _ => None,
        }
    }

    /// `shape` joined with round-ended lines, `width` of a stem wide.
    fn with_lines(&self, mut shape: Shape, lines: &[&[Point]], width: f64) -> Shape {
        for line in lines {
            let nodes: Vec<Node> = line.iter().map(|&at| Node { at, hard: false }).collect();
            stroke(&mut shape, &nodes, false, width * self.stem, End::Round);
        }
        union(&shape)
    }

    /// `shape`, the letter `base`, with accents of the crate's own.
    fn marked(&self, mut shape: Shape, base: char, marks: &[char]) -> Shape {
        for &mark in marks {
            let [left, top, right, _] = frame(&shape);
            // Beside a high letter, a caron is a small stroke.
            if mark == '\u{30c}' && "dtlL".contains(base) {
                if let Some(tick) = self.outline('’') {
                    let tick = mapped(&tick, |p| mul(p, 0.8));
                    let [l, t, _, _] = frame(&tick);
                    let high: f64 = if base == 'L' {
                        left + 1.35 * self.stem
                    } else {
                        right
                    };
                    shape.extend(moved(&tick, [high + 0.04 * H - l, top.min(-0.9 * H) - t]));
                }
                continue;
            }
            let comma = mark == '\u{327}' && "GKLNRgklnr".contains(base);
            let (mark, turned) = match (comma, base) {
                (true, 'g') => ('\u{326}', true),
                (true, _) => ('\u{326}', false),
                _ => (mark, false),
            };
            // The accents of the crate's letters, around the letter's middle.
            let Ok(own) = spell(&format!("O{mark}")) else {
                continue;
            };
            let unit = 0.75 * self.stem;
            // A slanted letter has its top to the right of its middle.
            let upper = shape.iter().flatten().filter(|p| p[1] < 0.75 * top);
            let upper = crate::geom::bounds(upper).unwrap_or([left, top, right, top]);
            let middle = (left + right) / 2.0;
            for mark in &own[0].marks {
                let [x, y] = if mark.below && !turned {
                    [middle, 0.0]
                } else {
                    [(middle + (upper[0] + upper[2]) / 2.0) / 2.0, top]
                };
                let lines: Vec<Vec<Point>> = mark
                    .lines
                    .iter()
                    .map(|line| {
                        let turn = if turned { -1.0 } else { 1.0 };
                        line.iter()
                            .map(|&(a, b)| [x + turn * a * unit, y + turn * b * unit])
                            .collect()
                    })
                    .collect();
                let lines: Vec<&[Point]> = lines.iter().map(Vec::as_slice).collect();
                // A line this short is a dot, and those are heavier.
                let dots = matches!(mark.lines, [[a, b], ..] if a.0 == b.0);
                shape = self.with_lines(shape, &lines, if dots { 0.5 } else { 0.34 });
            }
        }
        shape
    }
}

/// Whether an accent stands above its letter.
fn above(mark: char) -> bool {
    !matches!(mark, '\u{326}' | '\u{327}' | '\u{328}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_v_is_narrower_at_its_foot_than_a_u() {
        let fonts = Fonts::built_in();
        for font in Font::ALL {
            let letters = Letters::of(&fonts, font).unwrap();
            // The width of the ink near the base line, of the width of the letter.
            let foot = |c: &str| {
                let shape = letters.letter(&read(c).unwrap()[0]);
                let [left, _, right, _] = frame(&shape);
                let low = shape.iter().flatten().filter(|p| p[1] > -0.15 * H);
                let [from, _, to, _] = crate::geom::bounds(low).unwrap();
                (to - from) / (right - left)
            };
            assert!(
                foot("V") < 0.85 * foot("U"),
                "{font:?}: {} {}",
                foot("V"),
                foot("U")
            );
        }
    }
}
