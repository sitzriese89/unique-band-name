//! The name as rows of letters, each row as wide as the widest.

use crate::LogoError;
use crate::letters::{Letter, spell};
use crate::lines::lines;

use super::letter::{Piece, Placed, mark_pen, piece};
use super::long::{Course, Long, grow};
use super::{H, LETTER_GAP, Setup};

/// How far up and down a line of words reaches from the top of its letters.
fn reach(letters: &[Letter], setup: &Setup) -> (f64, f64) {
    let half = setup.pen / 2.0;
    let (mut up, mut down) = (half, H + half);
    for letter in letters {
        let points = letter.glyph.strokes.iter().flat_map(|s| s.points);
        for &(_, y, _) in points {
            up = up.max(half - y * H);
            down = down.max(y * H + half);
        }
        for mark in &letter.marks {
            let far = mark.lines.iter().flat_map(|l| l.iter());
            let far = far.map(|p| p.1.abs()).fold(0.0, f64::max);
            let out = half + setup.pen * (0.14 + far) + mark_pen(setup) / 2.0;
            if mark.below {
                down = down.max(H + out);
            } else {
                up = up.max(out);
            }
        }
    }
    (up, down)
}

/// A line of words.
pub(super) struct Row {
    letters: Vec<Letter>,
    /// The letters that a space comes before.
    spaces: Vec<usize>,
}

pub(super) fn rows(name: &str) -> Result<Vec<Row>, LogoError> {
    lines(name)
        .iter()
        .map(|line| {
            let mut row = Row {
                letters: Vec::new(),
                spaces: Vec::new(),
            };
            for word in line.split(' ') {
                if !row.letters.is_empty() {
                    row.spaces.push(row.letters.len());
                }
                row.letters
                    .extend(spell(word).map_err(LogoError::MissingLetter)?);
            }
            Ok(row)
        })
        .collect()
}

/// The width of a row from the middle of the pen at its left to the middle at its right, as a
/// part that grows with the letters and a fixed part.
fn measure(row: &Row, setup: &Setup) -> (f64, f64) {
    let units: f64 = row.letters.iter().map(|l| l.glyph.width).sum();
    let count = row.letters.len().saturating_sub(1) as f64;
    let space = 0.5 * setup.pen + 0.35 * setup.wide;
    let fixed = count * setup.pen * (1.0 + LETTER_GAP) + row.spaces.len() as f64 * space;
    (units, fixed)
}

pub(super) fn place<'a>(row: &'a Row, wide: f64, start: f64, setup: &Setup) -> Vec<Placed<'a>> {
    let mut x = start;
    let space = 0.5 * setup.pen + 0.35 * setup.wide;
    row.letters
        .iter()
        .enumerate()
        .map(|(i, letter)| {
            if row.spaces.contains(&i) {
                x += space;
            }
            let placed = Placed { letter, x, wide };
            x += letter.glyph.width * wide + setup.pen * (1.0 + LETTER_GAP);
            placed
        })
        .collect()
}

/// All letters of the name in their places, with the long lines.
pub(super) fn set(rows: &[Row], setup: &Setup) -> Vec<Piece> {
    let width = |row: &Row| {
        let (units, fixed) = measure(row, setup);
        units * setup.wide + fixed
    };
    let block = rows.iter().map(width).fold(0.0, f64::max);
    let mut pieces: Vec<Piece> = Vec::new();
    let (mut floor, mut gap) = (0.0, 0.0);
    for (i, row) in rows.iter().enumerate() {
        let (units, fixed) = measure(row, setup);
        // Every line as wide as the widest, within what its letters can be stretched.
        let wide = if units > 0.0 {
            ((block - fixed) / units).clamp(setup.wide, setup.wide * 1.7)
        } else {
            setup.wide
        };
        let start = (block - units * wide - fixed) / 2.0;
        let (up, down) = reach(&row.letters, setup);
        let top = if i == 0 { up } else { floor + gap + up };
        floor = top + down;
        let hangs = row.letters.iter().any(|l| l.marks.iter().any(|m| m.below));
        gap = setup.pen * if hangs { 0.6 } else { 0.3 };

        let placed = place(row, wide, start, setup);
        let course = |below, level| Course {
            below,
            level,
            block: (0.0, block),
        };
        let off = setup.pen * 0.8;
        let mut grown = Vec::new();
        if setup.tail && i + 1 == rows.len() {
            grown.extend(grow(&placed, top, course(true, floor + off), setup));
        }
        if setup.lead && i == 0 {
            grown.extend(grow(&placed, top, course(false, top - up - off), setup));
        }
        for (j, letter) in placed.iter().enumerate() {
            let own = grown.iter().position(|g| g.0 == j);
            let own: Vec<Long> = own.map(|k| grown.remove(k).1).into_iter().collect();
            pieces.push(piece(letter, top, &own, setup));
        }
    }
    pieces
}
