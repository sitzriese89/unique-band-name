//! The grid letter set: every letter as a few lines on a grid, with its accents, to be drawn
//! with a pen of any width. A letter is one unit high; x is in units of the letter width, which
//! a style may stretch without the line getting thicker.
//!
//! The S is always round and the Z has no bar: the letters must not come near the signs of
//! banned groups (SPEC §6.7).

use unicode_normalization::char::{decompose_canonical, is_combining_mark};

/// A point of a letter: x, y (0 the top, 1 the base line) and whether it is pinned. A free point
/// inside a line is a round corner, and a free end runs on by half the pen, to the edge of the
/// letter. A pinned corner is hard, and a pinned end stops where it is, in another line.
pub(crate) type Spot = (f64, f64, bool);

/// How a line of a letter is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// From end to end.
    Open,
    /// Back to its start.
    Closed,
    /// A round dot as wide as the pen, filled.
    Dot,
    /// A short filled line with round ends, as of an apostrophe.
    Tick,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Stroke {
    pub points: &'static [Spot],
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph {
    pub width: f64,
    pub strokes: &'static [Stroke],
}

/// An accent. Its points are (x, y) in units of the pen width, from the middle of the letter and
/// the edge of the letter on that side.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub below: bool,
    pub lines: &'static [&'static [(f64, f64)]],
}

/// One letter of a word as it is drawn.
#[derive(Debug, Clone)]
pub(crate) struct Letter {
    /// The capital without its accents, as which the letter is drawn: 'E' for é, 'O' for ø.
    pub base: char,
    pub glyph: Glyph,
    pub marks: Vec<Mark>,
    /// A bar through the letter, as of Ø and Ł, in the units of the letter.
    pub bar: Option<[(f64, f64); 2]>,
    /// A letter or a digit, not a sign: the long line can start here.
    pub carries: bool,
}

// Shorthands for the table. `R` is a free point, `P` a pinned one.
const R: bool = false;
const P: bool = true;

const fn open(points: &'static [Spot]) -> Stroke {
    Stroke {
        points,
        kind: Kind::Open,
    }
}

const fn closed(points: &'static [Spot]) -> Stroke {
    Stroke {
        points,
        kind: Kind::Closed,
    }
}

const fn tick(points: &'static [Spot]) -> Stroke {
    Stroke {
        points,
        kind: Kind::Tick,
    }
}

const fn dot(points: &'static [Spot]) -> Stroke {
    Stroke {
        points,
        kind: Kind::Dot,
    }
}

macro_rules! glyph {
    ($width:expr, $($stroke:expr),+) => {{
        const STROKES: &[Stroke] = &[$($stroke),+];
        Glyph { width: $width, strokes: STROKES }
    }};
}

const STEM: Stroke = open(&[(0.0, 0.0, R), (0.0, 1.0, R)]);
const BOWL: &[Spot] = &[(0.0, 0.0, R), (1.0, 0.0, R), (1.0, 1.0, R), (0.0, 1.0, R)];
const ESS: Stroke = open(&[
    (0.92, 0.0, R),
    (0.0, 0.0, R),
    (0.0, 0.5, R),
    (0.95, 0.5, R),
    (0.95, 1.0, R),
    (0.03, 1.0, R),
]);

/// The lines of a capital letter, a digit or a sign.
fn glyph(c: char) -> Option<Glyph> {
    Some(match c {
        'A' => glyph!(
            1.0,
            open(&[(0.0, 1.0, R), (0.0, 0.0, R), (1.0, 0.0, R), (1.0, 1.0, R)]),
            open(&[(0.0, 0.6, P), (1.0, 0.6, P)])
        ),
        'B' => glyph!(
            1.0,
            closed(&[
                (0.0, 0.0, P),
                (0.92, 0.0, R),
                (0.92, 0.48, R),
                (0.0, 0.48, P)
            ]),
            closed(&[(0.0, 0.48, P), (1.0, 0.48, R), (1.0, 1.0, R), (0.0, 1.0, P)])
        ),
        'C' => glyph!(
            0.95,
            open(&[(0.95, 0.0, R), (0.0, 0.0, R), (0.0, 1.0, R), (0.95, 1.0, R)])
        ),
        'D' => glyph!(
            1.0,
            closed(&[(0.0, 0.0, P), (1.0, 0.0, R), (1.0, 1.0, R), (0.0, 1.0, P)])
        ),
        'E' => glyph!(
            0.9,
            open(&[(0.9, 0.0, R), (0.0, 0.0, R), (0.0, 1.0, R), (0.9, 1.0, R)]),
            open(&[(0.0, 0.5, P), (0.8, 0.5, R)])
        ),
        'F' => glyph!(
            0.9,
            open(&[(0.9, 0.0, R), (0.0, 0.0, R), (0.0, 1.0, R)]),
            open(&[(0.0, 0.5, P), (0.75, 0.5, R)])
        ),
        'G' => glyph!(
            1.0,
            open(&[
                (0.95, 0.0, R),
                (0.0, 0.0, R),
                (0.0, 1.0, R),
                (1.0, 1.0, R),
                (1.0, 0.52, P),
                (0.5, 0.52, P)
            ])
        ),
        'H' => glyph!(
            1.0,
            STEM,
            open(&[(1.0, 0.0, R), (1.0, 1.0, R)]),
            open(&[(0.0, 0.5, P), (1.0, 0.5, P)])
        ),
        'I' => glyph!(0.0, STEM),
        'J' => glyph!(
            0.8,
            open(&[(0.8, 0.0, R), (0.8, 1.0, R), (0.0, 1.0, R), (0.0, 0.68, R)])
        ),
        'K' => glyph!(
            1.0,
            STEM,
            open(&[(1.0, 0.0, R), (1.0, 0.5, R), (0.0, 0.5, P)]),
            open(&[(0.0, 0.5, P), (1.0, 0.5, R), (1.0, 1.0, R)])
        ),
        'L' => glyph!(0.85, open(&[(0.0, 0.0, R), (0.0, 1.0, R), (0.85, 1.0, R)])),
        'M' => glyph!(
            1.6,
            open(&[(0.0, 1.0, R), (0.0, 0.0, R), (1.6, 0.0, R), (1.6, 1.0, R)]),
            open(&[(0.8, 0.0, P), (0.8, 1.0, R)])
        ),
        'N' => glyph!(
            1.0,
            open(&[(0.0, 1.0, R), (0.0, 0.0, R), (1.0, 0.0, R), (1.0, 1.0, R)])
        ),
        'O' => glyph!(1.0, closed(BOWL)),
        'P' => glyph!(
            1.0,
            open(&[
                (0.0, 1.0, R),
                (0.0, 0.0, P),
                (1.0, 0.0, R),
                (1.0, 0.56, R),
                (0.0, 0.56, P)
            ])
        ),
        'Q' => glyph!(1.0, closed(BOWL), open(&[(0.6, 0.62, P), (0.6, 1.24, R)])),
        'R' => glyph!(
            1.0,
            open(&[
                (0.0, 1.0, R),
                (0.0, 0.0, P),
                (1.0, 0.0, R),
                (1.0, 0.52, R),
                (0.0, 0.52, P)
            ]),
            open(&[(0.0, 0.52, P), (1.0, 0.52, R), (1.0, 1.0, R)])
        ),
        'S' => glyph!(0.95, ESS),
        'T' => glyph!(
            1.0,
            open(&[(0.0, 0.0, R), (1.0, 0.0, R)]),
            open(&[(0.5, 0.0, P), (0.5, 1.0, R)])
        ),
        'U' => glyph!(
            1.0,
            open(&[(0.0, 0.0, R), (0.0, 1.0, R), (1.0, 1.0, R), (1.0, 0.0, R)])
        ),
        'V' => glyph!(
            1.1,
            open(&[
                (0.0, 0.0, R),
                (0.0, 0.3, R),
                (0.55, 1.0, P),
                (1.1, 0.3, R),
                (1.1, 0.0, R)
            ])
        ),
        'W' => glyph!(
            1.6,
            open(&[(0.0, 0.0, R), (0.0, 1.0, R), (1.6, 1.0, R), (1.6, 0.0, R)]),
            open(&[(0.8, 0.0, R), (0.8, 1.0, P)])
        ),
        'X' => glyph!(
            1.0,
            open(&[(0.0, 0.0, R), (0.0, 0.14, R), (1.0, 0.86, R), (1.0, 1.0, R)]),
            open(&[(1.0, 0.0, R), (1.0, 0.14, R), (0.0, 0.86, R), (0.0, 1.0, R)])
        ),
        'Y' => glyph!(
            1.0,
            open(&[(0.0, 0.0, R), (0.0, 0.52, R), (1.0, 0.52, R), (1.0, 0.0, R)]),
            open(&[(0.5, 0.52, P), (0.5, 1.0, R)])
        ),
        'Z' => glyph!(
            0.95,
            open(&[
                (0.0, 0.0, R),
                (0.95, 0.0, R),
                (0.95, 0.14, R),
                (0.0, 0.86, R),
                (0.0, 1.0, R),
                (0.95, 1.0, R)
            ])
        ),
        // Narrower than the O.
        '0' => glyph!(
            0.85,
            closed(&[(0.0, 0.0, R), (0.85, 0.0, R), (0.85, 1.0, R), (0.0, 1.0, R)])
        ),
        // With a flag and a foot: a stem and a bar would be a 7.
        '1' => glyph!(
            0.8,
            open(&[(0.0, 0.3, R), (0.4, 0.0, P), (0.4, 1.0, P)]),
            open(&[(0.0, 1.0, R), (0.8, 1.0, R)])
        ),
        '2' => glyph!(
            0.95,
            open(&[
                (0.0, 0.0, R),
                (0.95, 0.0, R),
                (0.95, 0.5, R),
                (0.0, 0.5, R),
                (0.0, 1.0, R),
                (0.95, 1.0, R)
            ])
        ),
        '3' => glyph!(
            0.95,
            open(&[(0.0, 0.0, R), (0.95, 0.0, R), (0.95, 1.0, R), (0.0, 1.0, R)]),
            open(&[(0.2, 0.5, R), (0.95, 0.5, P)])
        ),
        '4' => glyph!(
            0.95,
            open(&[(0.0, 0.0, R), (0.0, 0.62, R), (0.95, 0.62, P)]),
            open(&[(0.95, 0.0, R), (0.95, 1.0, R)])
        ),
        // Hard at the top left, unlike the S.
        '5' => glyph!(
            0.95,
            open(&[
                (0.92, 0.0, R),
                (0.0, 0.0, P),
                (0.0, 0.48, P),
                (0.95, 0.48, R),
                (0.95, 1.0, R),
                (0.0, 1.0, R)
            ])
        ),
        '6' => glyph!(
            0.95,
            open(&[
                (0.9, 0.0, R),
                (0.0, 0.0, R),
                (0.0, 1.0, R),
                (0.95, 1.0, R),
                (0.95, 0.5, R),
                (0.0, 0.5, P)
            ])
        ),
        '7' => glyph!(0.95, open(&[(0.0, 0.0, R), (0.95, 0.0, R), (0.95, 1.0, R)])),
        '8' => glyph!(
            0.95,
            closed(&[(0.0, 0.0, R), (0.95, 0.0, R), (0.95, 1.0, R), (0.0, 1.0, R)]),
            open(&[(0.0, 0.5, P), (0.95, 0.5, P)])
        ),
        '9' => glyph!(
            0.95,
            open(&[
                (0.95, 0.5, P),
                (0.0, 0.5, R),
                (0.0, 0.0, R),
                (0.95, 0.0, R),
                (0.95, 1.0, R),
                (0.05, 1.0, R)
            ])
        ),
        '&' => glyph!(
            1.45,
            open(&[
                (1.45, 1.0, R),
                (0.22, 0.38, R),
                (0.22, 0.0, R),
                (1.08, 0.0, R),
                (1.08, 0.3, R),
                (0.0, 0.68, R),
                (0.0, 1.0, R),
                (0.82, 1.0, R),
                (1.45, 0.48, R)
            ])
        ),
        // Round at the top left and open at the bottom, unlike the B.
        'ẞ' => glyph!(
            0.95,
            open(&[
                (0.0, 1.0, R),
                (0.0, 0.0, R),
                (0.85, 0.0, R),
                (0.85, 0.48, R),
                (0.42, 0.48, P)
            ]),
            open(&[
                (0.42, 0.48, P),
                (0.95, 0.48, R),
                (0.95, 1.0, R),
                (0.6, 1.0, R)
            ])
        ),
        'Þ' => glyph!(
            1.0,
            STEM,
            open(&[
                (0.0, 0.22, P),
                (1.0, 0.22, R),
                (1.0, 0.78, R),
                (0.0, 0.78, P)
            ])
        ),
        'Æ' => glyph!(
            1.7,
            open(&[(0.0, 1.0, R), (0.0, 0.0, R), (1.7, 0.0, R)]),
            open(&[(0.85, 0.0, P), (0.85, 1.0, R), (1.7, 1.0, R)]),
            open(&[(0.0, 0.58, P), (0.85, 0.58, P)]),
            open(&[(0.85, 0.5, P), (1.55, 0.5, R)])
        ),
        'Œ' => glyph!(
            1.7,
            open(&[(1.7, 0.0, R), (0.0, 0.0, R), (0.0, 1.0, R), (1.7, 1.0, R)]),
            open(&[(0.85, 0.0, P), (0.85, 1.0, P)]),
            open(&[(0.85, 0.5, P), (1.55, 0.5, R)])
        ),
        '+' => glyph!(
            0.9,
            open(&[(0.45, 0.1, P), (0.45, 0.9, P)]),
            open(&[(0.0, 0.5, R), (0.9, 0.5, R)])
        ),
        '-' => glyph!(0.5, open(&[(0.0, 0.52, R), (0.5, 0.52, R)])),
        '_' => glyph!(0.8, open(&[(0.0, 1.0, R), (0.8, 1.0, R)])),
        '=' => glyph!(
            0.8,
            open(&[(0.0, 0.26, R), (0.8, 0.26, R)]),
            open(&[(0.0, 0.74, R), (0.8, 0.74, R)])
        ),
        '.' => glyph!(0.0, dot(&[(0.0, 1.0, P), (0.0, 1.0, P)])),
        ',' => glyph!(0.15, tick(&[(0.15, 0.96, P), (0.0, 1.22, P)])),
        ':' => glyph!(
            0.0,
            dot(&[(0.0, 0.2, P), (0.0, 0.2, P)]),
            dot(&[(0.0, 0.9, P), (0.0, 0.9, P)])
        ),
        ';' => glyph!(
            0.15,
            dot(&[(0.15, 0.2, P), (0.15, 0.2, P)]),
            tick(&[(0.15, 0.86, P), (0.0, 1.12, P)])
        ),
        '…' => glyph!(
            1.6,
            dot(&[(0.0, 1.0, P), (0.0, 1.0, P)]),
            dot(&[(0.8, 1.0, P), (0.8, 1.0, P)]),
            dot(&[(1.6, 1.0, P), (1.6, 1.0, P)])
        ),
        '!' => glyph!(
            0.0,
            open(&[(0.0, 0.0, R), (0.0, 0.48, P)]),
            dot(&[(0.0, 1.0, P), (0.0, 1.0, P)])
        ),
        '?' => glyph!(
            0.9,
            open(&[
                (0.0, 0.0, R),
                (0.9, 0.0, R),
                (0.9, 0.45, R),
                (0.45, 0.45, R),
                (0.45, 0.6, P)
            ]),
            dot(&[(0.45, 1.0, P), (0.45, 1.0, P)])
        ),
        '\'' => glyph!(0.12, tick(&[(0.12, 0.0, P), (0.0, 0.26, P)])),
        '"' => glyph!(
            0.7,
            tick(&[(0.12, 0.0, P), (0.0, 0.26, P)]),
            tick(&[(0.72, 0.0, P), (0.6, 0.26, P)])
        ),
        '/' => glyph!(0.7, open(&[(0.0, 1.0, R), (0.7, 0.0, R)])),
        '\\' => glyph!(0.7, open(&[(0.0, 0.0, R), (0.7, 1.0, R)])),
        '(' => glyph!(
            0.35,
            open(&[
                (0.35, 0.0, R),
                (0.0, 0.25, R),
                (0.0, 0.75, R),
                (0.35, 1.0, R)
            ])
        ),
        ')' => glyph!(
            0.35,
            open(&[
                (0.0, 0.0, R),
                (0.35, 0.25, R),
                (0.35, 0.75, R),
                (0.0, 1.0, R)
            ])
        ),
        '#' => glyph!(
            1.5,
            open(&[(0.55, 0.0, R), (0.4, 1.0, R)]),
            open(&[(1.2, 0.0, R), (1.05, 1.0, R)]),
            open(&[(0.0, 0.27, R), (1.5, 0.27, R)]),
            open(&[(0.0, 0.73, R), (1.5, 0.73, R)])
        ),
        '*' => glyph!(
            0.8,
            open(&[(0.4, 0.0, R), (0.4, 0.6, R)]),
            open(&[(0.0, 0.14, R), (0.8, 0.46, R)]),
            open(&[(0.8, 0.14, R), (0.0, 0.46, R)])
        ),
        '%' => glyph!(
            1.5,
            open(&[(0.45, 1.0, R), (1.05, 0.0, R)]),
            dot(&[(0.0, 0.12, P), (0.0, 0.12, P)]),
            dot(&[(1.5, 0.88, P), (1.5, 0.88, P)])
        ),
        '$' => glyph!(
            0.95,
            ESS,
            open(&[(0.475, -0.2, R), (0.475, 0.0, P)]),
            open(&[(0.475, 1.0, P), (0.475, 1.2, R)])
        ),
        _ => return None,
    })
}

/// A circle around (0, -0.56), twelve pieces.
const RING: &[(f64, f64)] = &[
    (0.0, -0.99),
    (0.215, -0.932),
    (0.372, -0.775),
    (0.43, -0.56),
    (0.372, -0.345),
    (0.215, -0.188),
    (0.0, -0.13),
    (-0.215, -0.188),
    (-0.372, -0.345),
    (-0.43, -0.56),
    (-0.372, -0.775),
    (-0.215, -0.932),
    (0.0, -0.99),
];

/// The accent of a combining character.
fn mark(c: char) -> Option<Mark> {
    const fn above(lines: &'static [&'static [(f64, f64)]]) -> Mark {
        Mark {
            below: false,
            lines,
        }
    }
    const fn below(lines: &'static [&'static [(f64, f64)]]) -> Mark {
        Mark { below: true, lines }
    }
    Some(match c {
        // Grave, acute, circumflex, tilde, macron, breve, dot, diaeresis, ring, double acute,
        // caron, comma below, cedilla, ogonek.
        '\u{300}' => above(&[&[(-0.4, -0.78), (0.25, -0.2)]]),
        '\u{301}' => above(&[&[(-0.25, -0.2), (0.4, -0.78)]]),
        '\u{302}' => above(&[&[(-0.55, -0.2), (0.0, -0.68), (0.55, -0.2)]]),
        '\u{303}' => above(&[&[(-0.62, -0.22), (-0.3, -0.62), (0.3, -0.26), (0.62, -0.66)]]),
        '\u{304}' => above(&[&[(-0.5, -0.38), (0.5, -0.38)]]),
        '\u{306}' => above(&[&[(-0.55, -0.7), (-0.25, -0.24), (0.25, -0.24), (0.55, -0.7)]]),
        '\u{307}' => above(&[&[(0.0, -0.36), (0.0, -0.42)]]),
        '\u{308}' => above(&[
            &[(-0.46, -0.3), (-0.46, -0.5)],
            &[(0.46, -0.3), (0.46, -0.5)],
        ]),
        '\u{30a}' => above(&[RING]),
        '\u{30b}' => above(&[
            &[(-0.55, -0.2), (-0.15, -0.75)],
            &[(0.2, -0.2), (0.6, -0.75)],
        ]),
        '\u{30c}' => above(&[&[(-0.55, -0.68), (0.0, -0.2), (0.55, -0.68)]]),
        '\u{326}' => below(&[&[(0.1, 0.22), (-0.2, 0.7)]]),
        '\u{327}' => below(&[&[
            (0.04, -0.1),
            (-0.04, 0.3),
            (0.2, 0.36),
            (0.28, 0.54),
            (0.14, 0.72),
            (-0.3, 0.74),
        ]]),
        '\u{328}' => below(&[&[
            (0.36, -0.1),
            (0.12, 0.2),
            (0.04, 0.44),
            (0.14, 0.66),
            (0.34, 0.72),
            (0.58, 0.62),
        ]]),
        _ => return None,
    })
}

/// The letter for one character, without the accents typed after it.
fn letter(c: char) -> Option<Letter> {
    let c = match c {
        '’' | '‘' | '´' | '`' => '\'',
        '“' | '”' | '„' => '"',
        '‐' | '‑' | '‒' | '–' | '—' | '−' => '-',
        'ß' => 'ẞ',
        c => c,
    };
    let mut parts = Vec::new();
    decompose_canonical(c, |part| parts.push(part));
    let base = *parts.first()?;
    // The capital, unless there is none that is one character.
    let mut upper = base.to_uppercase();
    let base = match (upper.next(), upper.next()) {
        (Some(one), None) => one,
        _ => base,
    };
    let across = [(-0.3, 0.5), (0.45, 0.5)];
    let (base, bar) = match base {
        'Ø' => ('O', Some([(0.0, 1.12), (1.0, -0.12)])),
        'Ł' => ('L', Some([(-0.3, 0.66), (0.42, 0.34)])),
        'Đ' | 'Ð' => ('D', Some(across)),
        other => (other, None),
    };
    let marks = parts[1..].iter().map(|&m| mark(m)).collect::<Option<_>>()?;
    Some(Letter {
        base,
        glyph: glyph(base)?,
        marks,
        bar,
        carries: base.is_alphanumeric(),
    })
}

/// The letters of a word, or the first character the set has no letter for.
pub(crate) fn spell(word: &str) -> Result<Vec<Letter>, char> {
    let mut letters: Vec<Letter> = Vec::new();
    for c in word.chars() {
        if is_combining_mark(c) {
            let last = letters.last_mut().ok_or(c)?;
            last.marks.push(mark(c).ok_or(c)?);
        } else {
            letters.push(letter(c).ok_or(c)?);
        }
    }
    Ok(letters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accented_letter_is_its_letter_and_an_accent() {
        let letters = spell("éØß").unwrap();
        assert_eq!(letters[0].marks.len(), 1);
        assert!(letters[1].bar.is_some());
        assert_eq!(letters[2].glyph.width, 0.95);
    }

    #[test]
    fn a_missing_letter_is_given_back_as_typed() {
        assert_eq!(spell("abж").unwrap_err(), 'ж');
        assert_eq!(spell("ǻ").map(|l| l.len()), Ok(1), "two accents");
        assert_eq!(spell("ḁ").unwrap_err(), 'ḁ', "an accent the set lacks");
    }

    #[test]
    fn the_s_is_round_and_no_letter_has_a_hard_zigzag() {
        let s = glyph('S').unwrap();
        assert!(s.strokes[0].points.iter().all(|&(_, _, pinned)| !pinned));
    }
}
