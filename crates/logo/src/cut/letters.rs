//! The letters of Cut: a table of its own, since the letters of the shared set (`letters.rs`) are
//! round and wide, and these are tall, narrow and cut at the corners. The shared set still says
//! which characters exist and which letter an accented one is.
//!
//! A letter is a few lines on a grid: x from 0 (the middle of its left stroke) to 1 (of its right
//! one), y from 0 (the middle of the top stroke) to 1 (of the bottom one). Two rules hold for
//! every character, and a test checks the second:
//!
//! - No letter comes near a forbidden sign (ADR-61): S goes round in short pieces, Z and N have
//!   no bar, and no stem has three prongs at one end.
//! - No level stroke lies where the slash runs (from [`BARS_END`] down to the bottom stroke), so
//!   that a cut never takes a bar, and with it a letter's meaning.

/// The lowest a level stroke between the top and the bottom one may lie, on the grid.
#[cfg(test)]
pub(super) const BARS_END: f64 = 0.62;

/// How a corner of a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Corner {
    Hard,
    /// Cut off on the slant.
    Cut,
    /// Cut off far down, which makes a point of the top of an A or the side of a D.
    Deep,
}

pub(super) type Spot = (f64, f64, Corner);

#[derive(Debug, Clone, Copy)]
pub(super) enum Line {
    Open(&'static [Spot]),
    Closed(&'static [Spot]),
    /// A square dot around a place.
    Dot(f64, f64),
    /// A short wedge, as of an apostrophe, from its thick end to its thin one.
    Tick([f64; 2], [f64; 2]),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Glyph {
    /// The width of the letter, of the width of an A. 0 is a stroke alone.
    pub wide: f64,
    pub lines: &'static [Line],
    /// The places, from 0 to 1, where a stem stands on the base line and a long point can grow.
    pub feet: &'static [f64],
    /// A letter or a digit: its free ends are cut like a knife edge.
    pub letter: bool,
}

use Corner::{Cut as C, Deep as D, Hard as H};
use Line::{Closed, Dot, Open, Tick};

macro_rules! glyph {
    ($wide:expr, $feet:expr, $letter:expr, $($line:expr),+) => {{
        const LINES: &[Line] = &[$($line),+];
        Glyph {
            wide: $wide,
            lines: LINES,
            feet: &$feet,
            letter: $letter,
        }
    }};
}

const STEM: Line = Open(&[(0.0, 0.0, H), (0.0, 1.0, H)]);
const ESS: Line = Open(&[
    (1.0, 0.26, H),
    (1.0, 0.0, C),
    (0.0, 0.0, C),
    (0.0, 0.5, C),
    (1.0, 0.5, C),
    (1.0, 1.0, C),
    (0.0, 1.0, C),
    (0.0, 0.74, H),
]);
const RING: &[Spot] = &[(0.0, 0.0, C), (1.0, 0.0, C), (1.0, 1.0, C), (0.0, 1.0, C)];

/// The lines of a capital letter, a digit or a sign: every character of the shared set.
pub(super) fn glyph(c: char) -> Option<Glyph> {
    Some(match c {
        'A' => glyph!(
            1.0,
            [0.0, 1.0],
            true,
            Open(&[(0.0, 1.0, H), (0.0, 0.0, D), (1.0, 0.0, D), (1.0, 1.0, H)]),
            Open(&[(0.0, 0.6, H), (1.0, 0.6, H)])
        ),
        // No point grows under a B: with one it reads as a Greek beta.
        'B' => glyph!(
            1.0,
            [],
            true,
            Open(&[
                (0.0, 0.0, H),
                (0.95, 0.0, C),
                (0.95, 0.47, C),
                (0.0, 0.47, H)
            ]),
            Open(&[(0.0, 0.47, H), (1.0, 0.47, C), (1.0, 1.0, C), (0.0, 1.0, H)]),
            STEM
        ),
        'C' => glyph!(
            0.98,
            [],
            true,
            Open(&[
                (1.0, 0.3, H),
                (1.0, 0.0, C),
                (0.0, 0.0, C),
                (0.0, 1.0, C),
                (1.0, 1.0, C),
                (1.0, 0.7, H)
            ])
        ),
        'D' => glyph!(
            1.0,
            [0.0],
            true,
            Closed(&[(0.0, 0.0, H), (1.0, 0.0, D), (1.0, 1.0, D), (0.0, 1.0, H)])
        ),
        'E' => glyph!(
            0.88,
            [0.0],
            true,
            Open(&[(1.0, 0.0, H), (0.0, 0.0, H), (0.0, 1.0, H), (1.0, 1.0, H)]),
            Open(&[(0.0, 0.49, H), (0.84, 0.49, H)])
        ),
        'F' => glyph!(
            0.86,
            [0.0],
            true,
            Open(&[(1.0, 0.0, H), (0.0, 0.0, H), (0.0, 1.0, H)]),
            Open(&[(0.0, 0.49, H), (0.84, 0.49, H)])
        ),
        'G' => glyph!(
            1.02,
            [],
            true,
            Open(&[
                (1.0, 0.28, H),
                (1.0, 0.0, C),
                (0.0, 0.0, C),
                (0.0, 1.0, C),
                (1.0, 1.0, C),
                (1.0, 0.55, H),
                (0.45, 0.55, H)
            ])
        ),
        'H' => glyph!(
            1.0,
            [0.0, 1.0],
            true,
            STEM,
            Open(&[(1.0, 0.0, H), (1.0, 1.0, H)]),
            Open(&[(0.0, 0.49, H), (1.0, 0.49, H)])
        ),
        'I' => glyph!(0.0, [0.0], true, STEM),
        'J' => glyph!(
            0.9,
            [],
            true,
            Open(&[(1.0, 0.0, H), (1.0, 1.0, C), (0.0, 1.0, C), (0.0, 0.66, H)])
        ),
        'K' => glyph!(
            1.04,
            [0.0, 1.0],
            true,
            STEM,
            Open(&[(1.0, 0.0, H), (0.0, 0.58, H)]),
            Open(&[(0.34, 0.4, H), (1.0, 1.0, H)])
        ),
        // Its foot is long, or beside an I it reads as a U.
        'L' => glyph!(
            0.92,
            [0.0],
            true,
            Open(&[(0.0, 0.0, H), (0.0, 1.0, H), (1.0, 1.0, H)])
        ),
        'M' => glyph!(
            1.45,
            [0.0, 1.0],
            true,
            Open(&[
                (0.0, 1.0, H),
                (0.0, 0.0, H),
                (0.5, 0.52, H),
                (1.0, 0.0, H),
                (1.0, 1.0, H)
            ])
        ),
        'N' => glyph!(
            1.1,
            [0.0, 1.0],
            true,
            Open(&[(0.0, 1.0, H), (0.0, 0.0, H), (1.0, 1.0, H), (1.0, 0.0, H)])
        ),
        'O' => glyph!(1.02, [], true, Closed(RING)),
        'P' => glyph!(
            1.0,
            [0.0],
            true,
            Open(&[
                (0.0, 1.0, H),
                (0.0, 0.0, H),
                (1.0, 0.0, C),
                (1.0, 0.56, C),
                (0.0, 0.56, H)
            ])
        ),
        'Q' => glyph!(
            1.02,
            [],
            true,
            Closed(RING),
            Open(&[(0.66, 0.74, H), (1.2, 1.1, H)])
        ),
        'R' => glyph!(
            1.02,
            [0.0, 1.0],
            true,
            Open(&[
                (0.0, 1.0, H),
                (0.0, 0.0, H),
                (1.0, 0.0, C),
                (1.0, 0.54, C),
                (0.0, 0.54, H)
            ]),
            Open(&[(0.46, 0.54, H), (1.0, 1.0, H)])
        ),
        'S' => glyph!(0.98, [], true, ESS),
        'T' => glyph!(
            0.98,
            [0.5],
            true,
            Open(&[(0.0, 0.0, H), (1.0, 0.0, H)]),
            Open(&[(0.5, 0.0, H), (0.5, 1.0, H)])
        ),
        'U' => glyph!(
            1.0,
            [],
            true,
            Open(&[(0.0, 0.0, H), (0.0, 1.0, C), (1.0, 1.0, C), (1.0, 0.0, H)])
        ),
        'V' => glyph!(
            1.1,
            [],
            true,
            Open(&[(0.0, 0.0, H), (0.5, 1.0, H), (1.0, 0.0, H)])
        ),
        'W' => glyph!(
            1.5,
            [0.0, 1.0],
            true,
            Open(&[
                (0.0, 0.0, H),
                (0.0, 1.0, H),
                (0.5, 0.46, H),
                (1.0, 1.0, H),
                (1.0, 0.0, H)
            ])
        ),
        'X' => glyph!(
            1.04,
            [],
            true,
            Open(&[(0.0, 0.0, H), (1.0, 1.0, H)]),
            Open(&[(1.0, 0.0, H), (0.0, 1.0, H)])
        ),
        'Y' => glyph!(
            1.02,
            [0.5],
            true,
            Open(&[(0.0, 0.0, H), (0.0, 0.5, C), (1.0, 0.5, C), (1.0, 0.0, H)]),
            Open(&[(0.5, 0.5, H), (0.5, 1.0, H)])
        ),
        'Z' => glyph!(
            0.98,
            [],
            true,
            Open(&[(0.0, 0.0, H), (1.0, 0.0, H), (0.0, 1.0, H), (1.0, 1.0, H)])
        ),
        // Narrower than the O and cut deeper.
        '0' => glyph!(
            0.9,
            [],
            true,
            Closed(&[(0.0, 0.0, D), (1.0, 0.0, D), (1.0, 1.0, D), (0.0, 1.0, D)])
        ),
        // With a flag and a foot: a stem and a bar would be a 7.
        '1' => glyph!(
            0.82,
            [],
            true,
            Open(&[(0.0, 0.22, H), (0.55, 0.0, H), (0.55, 1.0, H)]),
            Open(&[(0.0, 1.0, H), (1.0, 1.0, H)])
        ),
        '2' => glyph!(
            0.95,
            [],
            true,
            Open(&[
                (0.0, 0.24, H),
                (0.0, 0.0, C),
                (1.0, 0.0, C),
                (1.0, 0.5, C),
                (0.0, 0.5, C),
                (0.0, 1.0, H),
                (1.0, 1.0, H)
            ])
        ),
        // Two bowls with a waist, or it is a bracket with a bar.
        '3' => glyph!(
            0.95,
            [],
            true,
            Open(&[
                (0.0, 0.0, H),
                (1.0, 0.0, C),
                (1.0, 0.49, C),
                (0.25, 0.49, H)
            ]),
            Open(&[
                (0.25, 0.49, H),
                (1.0, 0.49, C),
                (1.0, 1.0, C),
                (0.0, 1.0, H)
            ])
        ),
        '4' => glyph!(
            0.98,
            [1.0],
            true,
            Open(&[(0.0, 0.0, H), (0.0, 0.6, C), (1.0, 0.6, H)]),
            Open(&[(1.0, 0.0, H), (1.0, 1.0, H)])
        ),
        // Hard at the top left, unlike the S.
        '5' => glyph!(
            0.95,
            [],
            true,
            Open(&[
                (1.0, 0.0, H),
                (0.0, 0.0, H),
                (0.0, 0.47, H),
                (1.0, 0.47, C),
                (1.0, 1.0, C),
                (0.0, 1.0, H)
            ])
        ),
        '6' => glyph!(
            0.98,
            [],
            true,
            Open(&[
                (1.0, 0.0, H),
                (0.0, 0.0, C),
                (0.0, 1.0, C),
                (1.0, 1.0, C),
                (1.0, 0.49, C),
                (0.0, 0.49, H)
            ])
        ),
        '7' => glyph!(
            0.95,
            [],
            true,
            Open(&[(0.0, 0.0, H), (1.0, 0.0, C), (0.3, 1.0, H)])
        ),
        // Two rings, pinched where they meet.
        '8' => glyph!(
            0.98,
            [],
            true,
            Closed(&[(0.0, 0.0, C), (1.0, 0.0, C), (1.0, 0.49, C), (0.0, 0.49, C)]),
            Closed(&[(0.0, 0.49, C), (1.0, 0.49, C), (1.0, 1.0, C), (0.0, 1.0, C)])
        ),
        '9' => glyph!(
            0.98,
            [],
            true,
            Open(&[
                (1.0, 0.5, H),
                (0.0, 0.5, C),
                (0.0, 0.0, C),
                (1.0, 0.0, C),
                (1.0, 1.0, C),
                (0.0, 1.0, H)
            ])
        ),
        // Round at the top left and open at the bottom, unlike the B.
        'ẞ' => glyph!(
            1.0,
            [],
            true,
            Open(&[
                (0.0, 1.0, H),
                (0.0, 0.0, C),
                (0.9, 0.0, C),
                (0.9, 0.47, C),
                (0.42, 0.47, H)
            ]),
            Open(&[
                (0.42, 0.47, H),
                (1.0, 0.47, C),
                (1.0, 1.0, C),
                (0.55, 1.0, H)
            ])
        ),
        'Þ' => glyph!(
            1.0,
            [0.0],
            true,
            STEM,
            Open(&[(0.0, 0.2, H), (1.0, 0.2, C), (1.0, 0.6, C), (0.0, 0.6, H)])
        ),
        'Æ' => glyph!(
            1.75,
            [0.0],
            true,
            Open(&[(0.0, 1.0, H), (0.0, 0.0, D), (1.0, 0.0, H)]),
            Open(&[(0.52, 0.0, H), (0.52, 1.0, H), (1.0, 1.0, H)]),
            Open(&[(0.0, 0.6, H), (0.52, 0.6, H)]),
            Open(&[(0.52, 0.49, H), (0.92, 0.49, H)])
        ),
        'Œ' => glyph!(
            1.75,
            [],
            true,
            Open(&[(1.0, 0.0, H), (0.0, 0.0, C), (0.0, 1.0, C), (1.0, 1.0, H)]),
            Open(&[(0.52, 0.0, H), (0.52, 1.0, H)]),
            Open(&[(0.52, 0.49, H), (0.92, 0.49, H)])
        ),
        '&' => glyph!(
            1.3,
            [],
            false,
            Open(&[
                (1.0, 1.0, H),
                (0.18, 0.36, C),
                (0.18, 0.0, C),
                (0.76, 0.0, C),
                (0.76, 0.3, C),
                (0.0, 0.62, C),
                (0.0, 1.0, C),
                (0.6, 1.0, C),
                (1.0, 0.5, H)
            ])
        ),
        '+' => glyph!(
            0.95,
            [],
            false,
            Open(&[(0.5, 0.2, H), (0.5, 0.8, H)]),
            Open(&[(0.0, 0.5, H), (1.0, 0.5, H)])
        ),
        '-' => glyph!(0.72, [], false, Open(&[(0.0, 0.52, H), (1.0, 0.52, H)])),
        '_' => glyph!(0.85, [], false, Open(&[(0.0, 1.0, H), (1.0, 1.0, H)])),
        '=' => glyph!(
            0.85,
            [],
            false,
            Open(&[(0.0, 0.3, H), (1.0, 0.3, H)]),
            Open(&[(0.0, 0.6, H), (1.0, 0.6, H)])
        ),
        '.' => glyph!(0.0, [], false, Dot(0.0, 1.0)),
        ',' => glyph!(0.3, [], false, Tick([1.0, 0.94], [0.0, 1.2])),
        ':' => glyph!(0.0, [], false, Dot(0.0, 0.26), Dot(0.0, 1.0)),
        ';' => glyph!(
            0.3,
            [],
            false,
            Dot(1.0, 0.26),
            Tick([1.0, 0.9], [0.0, 1.16])
        ),
        '…' => glyph!(1.4, [], false, Dot(0.0, 1.0), Dot(0.5, 1.0), Dot(1.0, 1.0)),
        '!' => glyph!(
            0.0,
            [],
            false,
            Open(&[(0.0, 0.0, H), (0.0, 0.6, H)]),
            Dot(0.0, 1.0)
        ),
        '?' => glyph!(
            0.95,
            [],
            false,
            Open(&[
                (0.0, 0.22, H),
                (0.0, 0.0, C),
                (1.0, 0.0, C),
                (1.0, 0.44, C),
                (0.5, 0.44, C),
                (0.5, 0.62, H)
            ]),
            Dot(0.5, 1.0)
        ),
        '\'' => glyph!(0.3, [], false, Tick([1.0, 0.02], [0.0, 0.26])),
        '"' => glyph!(
            0.8,
            [],
            false,
            Tick([0.3, 0.02], [0.0, 0.26]),
            Tick([1.0, 0.02], [0.7, 0.26])
        ),
        '/' => glyph!(0.8, [], false, Open(&[(0.0, 1.0, H), (1.0, 0.0, H)])),
        '\\' => glyph!(0.8, [], false, Open(&[(0.0, 0.0, H), (1.0, 1.0, H)])),
        '(' => glyph!(
            0.6,
            [],
            false,
            Open(&[(1.0, 0.0, H), (0.0, 0.22, C), (0.0, 0.78, C), (1.0, 1.0, H)])
        ),
        ')' => glyph!(
            0.6,
            [],
            false,
            Open(&[(0.0, 0.0, H), (1.0, 0.22, C), (1.0, 0.78, C), (0.0, 1.0, H)])
        ),
        '#' => glyph!(
            1.35,
            [],
            false,
            Open(&[(0.42, 0.0, H), (0.28, 1.0, H)]),
            Open(&[(0.8, 0.0, H), (0.66, 1.0, H)]),
            Open(&[(0.0, 0.3, H), (1.0, 0.3, H)]),
            Open(&[(0.0, 0.6, H), (1.0, 0.6, H)])
        ),
        // Its bar lies level: with an upright one it has three prongs on a stem, as two runes do.
        '*' => glyph!(
            1.0,
            [],
            false,
            Open(&[(0.0, 0.28, H), (1.0, 0.28, H)]),
            Open(&[(0.2, 0.0, H), (0.8, 0.56, H)]),
            Open(&[(0.8, 0.0, H), (0.2, 0.56, H)])
        ),
        '%' => glyph!(
            1.35,
            [],
            false,
            Open(&[(0.3, 1.0, H), (0.7, 0.0, H)]),
            Dot(0.0, 0.14),
            Dot(1.0, 0.92)
        ),
        '$' => glyph!(
            0.98,
            [],
            false,
            ESS,
            Open(&[(0.5, -0.18, H), (0.5, 0.0, H)]),
            Open(&[(0.5, 1.0, H), (0.5, 1.18, H)])
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character of the shared set.
    pub(crate) const SET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ẞÞÆŒ&+-_=.,:;…!?'\"/\\()#*%$";

    #[test]
    fn every_character_of_the_shared_set_has_its_lines() {
        for c in SET.chars() {
            assert!(glyph(c).is_some(), "{c}");
            assert!(crate::letters::spell(&c.to_string()).is_ok(), "{c}");
        }
    }

    #[test]
    fn no_level_stroke_lies_where_the_slash_runs() {
        for c in SET.chars() {
            for line in glyph(c).unwrap().lines {
                let (spots, closed) = match *line {
                    Open(spots) => (spots, false),
                    Closed(spots) => (spots, true),
                    _ => continue,
                };
                let pieces = spots.len() - usize::from(!closed);
                for i in 0..pieces {
                    let (a, b) = (spots[i], spots[(i + 1) % spots.len()]);
                    let level = a.1 == b.1;
                    let inside = a.1 > BARS_END && a.1 < 1.0;
                    assert!(!(level && inside), "{c}: a bar at {}", a.1);
                }
            }
        }
    }

    #[test]
    fn a_foot_is_a_stroke_that_reaches_the_base_line() {
        for c in SET.chars() {
            let glyph = glyph(c).unwrap();
            for &foot in glyph.feet {
                let stands = glyph.lines.iter().any(|line| match *line {
                    Open(spots) | Closed(spots) => {
                        spots.iter().any(|&(x, y, _)| x == foot && y == 1.0)
                    }
                    _ => false,
                });
                assert!(stands, "{c} at {foot}");
            }
        }
    }
}
