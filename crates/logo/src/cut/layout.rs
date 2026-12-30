//! A line of words in Cut's letters. Small words ("of", "the") are lower and lighter than the
//! others and hang at the top of the line.

use crate::LogoError;
use crate::geom::{Point, bounds};
use crate::letters::{Letter, spell};
use crate::lines::is_small;
use crate::shape::Shape;

use super::letters::{Glyph, glyph};
use super::pen::{Pen, draw};

/// How high a small word is, and how wide and heavy, of a large one.
const SMALL_HIGH: f64 = 0.52;
const SMALL_PEN: f64 = 0.62;

/// The room between two letters, and between two words.
#[derive(Debug, Clone, Copy)]
pub(super) struct Room {
    pub gap: f64,
    pub space: f64,
}

/// The pen of the letters of a small word.
pub(super) fn small(pen: &Pen) -> Pen {
    Pen {
        high: pen.high * SMALL_HIGH,
        ..pen.scaled(SMALL_PEN)
    }
}

/// The least room between an L and an I, in stems: nearer, the two read as a U.
const L_TO_I: f64 = 0.65;

/// Where a letter of a line is.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub glyph: Glyph,
    /// Its left edge.
    pub x: f64,
    pub wide: f64,
    pub pen: Pen,
    /// In a small word of a line that has large ones too.
    pub small: bool,
}

impl Slot {
    /// The middle of a stem at a place from 0 to 1 across the letter.
    pub(super) fn stem(&self, at: f64) -> f64 {
        self.x + self.pen.stem / 2.0 + at * (self.wide - self.pen.stem)
    }
}

/// A line of words as it is set, its left edge at 0 and the top of its large letters at 0.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub shape: Shape,
    pub wide: f64,
    pub slots: Vec<Slot>,
}

impl Row {
    /// Top and bottom of the ink.
    pub(super) fn reach(&self) -> (f64, f64) {
        let [_, top, _, bottom] = bounds(self.shape.iter().flatten()).unwrap_or_default();
        (top, bottom)
    }
}

/// A word of a line.
struct Word {
    letters: Vec<Letter>,
    small: bool,
}

/// The words of a line; a word is small only beside a large one.
fn words(text: &str) -> Result<Vec<Word>, LogoError> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let some_large = words.iter().any(|w| !is_small(w));
    words
        .into_iter()
        .map(|w| {
            Ok(Word {
                letters: spell(w).map_err(LogoError::MissingLetter)?,
                small: some_large && is_small(w),
            })
        })
        .collect()
}

/// A letter of a line with the word it is in.
pub(super) struct Sign {
    pub base: char,
    pub glyph: Glyph,
    pub small: bool,
}

/// The letters of a line in their order.
pub(super) fn signs(text: &str) -> Result<Vec<Sign>, LogoError> {
    let mut out = Vec::new();
    for word in words(text)? {
        for letter in word.letters {
            out.push(Sign {
                base: letter.base,
                glyph: glyph(letter.base).ok_or(LogoError::MissingLetter(letter.base))?,
                small: word.small,
            });
        }
    }
    Ok(out)
}

/// Sets a line. `other` gives a letter, by its number in the line, a pen of its own and moves it
/// down by so much.
pub(super) fn set(
    text: &str,
    pen: &Pen,
    room: Room,
    other: impl Fn(usize) -> Option<(Pen, f64)>,
) -> Result<Row, LogoError> {
    let mut row = Row {
        shape: Shape::new(),
        wide: 0.0,
        slots: Vec::new(),
    };
    let mut x = 0.0;
    for (w, word) in words(text)?.into_iter().enumerate() {
        if w > 0 {
            x += room.space;
        }
        let (word_pen, gap) = if word.small {
            (small(pen), room.gap * 0.75)
        } else {
            (*pen, room.gap)
        };
        for (i, letter) in word.letters.iter().enumerate() {
            if i > 0 {
                let l_to_i = word.letters[i - 1].base == 'L' && letter.base == 'I';
                x += if l_to_i {
                    gap.max(L_TO_I * word_pen.stem)
                } else {
                    gap
                };
            }
            let (pen, down) = other(row.slots.len()).unwrap_or((word_pen, 0.0));
            let missing = LogoError::MissingLetter(letter.base);
            let drawn = draw(letter, &pen).ok_or(missing)?;
            row.shape.extend(moved(drawn.shape, [x, down]));
            row.slots.push(Slot {
                glyph: glyph(letter.base).ok_or(missing)?,
                x,
                wide: drawn.wide,
                pen,
                small: word.small,
            });
            x += drawn.wide;
        }
    }
    row.wide = x;
    Ok(row)
}

/// The shape a way further on.
pub(super) fn moved(mut shape: Shape, by: Point) -> Shape {
    for p in shape.iter_mut().flatten() {
        *p = [p[0] + by[0], p[1] + by[1]];
    }
    shape
}

/// The lines under each other, each in the middle of the widest, `gap` apart where they are
/// nearest. Gives how far each was moved.
pub(super) fn stacked(rows: &[Row], gap: f64) -> Vec<Point> {
    let widest = rows.iter().map(|r| r.wide).fold(0.0, f64::max);
    let mut floor = None;
    rows.iter()
        .map(|row| {
            let (top, bottom) = row.reach();
            let down = floor.map_or(0.0, |floor: f64| floor + gap - top);
            floor = Some(down + bottom);
            [(widest - row.wide) / 2.0, down]
        })
        .collect()
}
