//! The initials of a name as one sign, for names without an emblem (ADR-63): woven, each letter
//! passing over and under the one before it in turn, or mirrored in a frame.
//!
//! Which initials are codes of the far right is not known here: the caller asks `ubn-core` and
//! says whether a monogram may be drawn at all.

use std::f64::consts::PI;

use crate::brush::{End, Node, stroke};
use crate::geom::{Point, add, area, bounds, distance, mul, sub, unit};
use crate::letters::spell;
use crate::lines::is_small;
use crate::shape::{Shape, common, difference, parts, union};

use super::super::cast::{grown, mapped, moved, without_crumbs, without_slivers};

/// No monogram has more letters than this.
const MOST: usize = 3;

/// The letters a monogram of `name` can be made of: the first letter of each word that is not a
/// small one ("of", "the"), as a capital without accents, `$` as an S. Of a name of small words
/// only, all count. Nothing for a name without letters, or where one of them would be a digit or a
/// letter that no monogram has: a number is never made into a sign.
///
/// All of them are given, though a monogram draws the first two or three: whoever checks them
/// against codes sees the whole row.
pub fn initials(name: &str) -> Option<String> {
    let words: Vec<(bool, char)> = name
        .split_whitespace()
        .filter_map(|word| {
            let first = word.chars().find(|&c| c.is_alphanumeric() || c == '$')?;
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
            Some((is_small(bare), first))
        })
        .collect();
    let some_large = words.iter().any(|w| !w.0);
    let letters: Option<String> = words
        .iter()
        .filter(|w| !some_large || !w.0)
        .map(|&(_, first)| capital(first))
        .collect();
    letters.filter(|letters| !letters.is_empty())
}

/// The plain capital of a letter, if a monogram has it.
fn capital(c: char) -> Option<char> {
    if c == '$' {
        return Some('S');
    }
    let base = spell(&c.to_string()).ok()?.first()?.base;
    base.is_ascii_uppercase().then_some(base)
}

/// A point of a letter: x, y (0 the top, 1 the base line) and how much its corner is cut: not at
/// all, a little or a lot.
type Spot = (f64, f64, u8);

/// A line of a letter, closed or not.
type Line = (bool, &'static [Spot]);

const OPEN: bool = false;
const SHUT: bool = true;

/// The width of a capital against the others, and its lines. The S is cut from pieces that go
/// round, the Z has no bar.
fn letter(c: char) -> Option<(f64, &'static [Line])> {
    Some(match c {
        'A' => (
            1.0,
            &[
                (
                    OPEN,
                    &[(0.0, 1.0, 0), (0.0, 0.0, 2), (1.0, 0.0, 2), (1.0, 1.0, 0)],
                ),
                (OPEN, &[(0.0, 0.62, 0), (1.0, 0.62, 0)]),
            ],
        ),
        'B' => (
            1.0,
            &[
                (
                    OPEN,
                    &[(0.0, 0.0, 0), (1.0, 0.0, 1), (1.0, 0.47, 1), (0.0, 0.47, 0)],
                ),
                (
                    OPEN,
                    &[(0.0, 0.47, 0), (1.0, 0.47, 1), (1.0, 1.0, 1), (0.0, 1.0, 0)],
                ),
                (OPEN, &[(0.0, 0.0, 0), (0.0, 1.0, 0)]),
            ],
        ),
        'C' => (
            1.0,
            &[(
                OPEN,
                &[
                    (1.0, 0.3, 0),
                    (1.0, 0.0, 1),
                    (0.0, 0.0, 1),
                    (0.0, 1.0, 1),
                    (1.0, 1.0, 1),
                    (1.0, 0.7, 0),
                ],
            )],
        ),
        'D' => (
            1.0,
            &[(
                SHUT,
                &[(0.0, 0.0, 0), (1.0, 0.0, 2), (1.0, 1.0, 2), (0.0, 1.0, 0)],
            )],
        ),
        'E' => (
            0.86,
            &[
                (
                    OPEN,
                    &[(1.0, 0.0, 0), (0.0, 0.0, 0), (0.0, 1.0, 0), (1.0, 1.0, 0)],
                ),
                (OPEN, &[(0.0, 0.49, 0), (0.86, 0.49, 0)]),
            ],
        ),
        'F' => (
            0.86,
            &[
                (OPEN, &[(1.0, 0.0, 0), (0.0, 0.0, 0), (0.0, 1.0, 0)]),
                (OPEN, &[(0.0, 0.49, 0), (0.86, 0.49, 0)]),
            ],
        ),
        'G' => (
            1.0,
            &[(
                OPEN,
                &[
                    (1.0, 0.28, 0),
                    (1.0, 0.0, 1),
                    (0.0, 0.0, 1),
                    (0.0, 1.0, 1),
                    (1.0, 1.0, 1),
                    (1.0, 0.54, 0),
                    (0.5, 0.54, 0),
                ],
            )],
        ),
        'H' => (
            1.0,
            &[
                (OPEN, &[(0.0, 0.0, 0), (0.0, 1.0, 0)]),
                (OPEN, &[(1.0, 0.0, 0), (1.0, 1.0, 0)]),
                (OPEN, &[(0.0, 0.5, 0), (1.0, 0.5, 0)]),
            ],
        ),
        'I' => (0.0, &[(OPEN, &[(0.0, 0.0, 0), (0.0, 1.0, 0)])]),
        'J' => (
            0.9,
            &[(
                OPEN,
                &[(1.0, 0.0, 0), (1.0, 1.0, 1), (0.0, 1.0, 1), (0.0, 0.7, 0)],
            )],
        ),
        'K' => (
            1.0,
            &[
                (OPEN, &[(0.0, 0.0, 0), (0.0, 1.0, 0)]),
                (OPEN, &[(1.0, 0.0, 0), (0.0, 0.56, 0)]),
                (OPEN, &[(0.36, 0.4, 0), (1.0, 1.0, 0)]),
            ],
        ),
        'L' => (
            0.82,
            &[(OPEN, &[(0.0, 0.0, 0), (0.0, 1.0, 0), (1.0, 1.0, 0)])],
        ),
        'M' => (
            1.4,
            &[(
                OPEN,
                &[
                    (0.0, 1.0, 0),
                    (0.16, 0.0, 0),
                    (0.5, 0.66, 0),
                    (0.84, 0.0, 0),
                    (1.0, 1.0, 0),
                ],
            )],
        ),
        'N' => (
            1.08,
            &[(
                OPEN,
                &[(0.0, 1.0, 0), (0.0, 0.0, 0), (1.0, 1.0, 0), (1.0, 0.0, 0)],
            )],
        ),
        'O' => (
            1.0,
            &[(
                SHUT,
                &[(0.0, 0.0, 1), (1.0, 0.0, 1), (1.0, 1.0, 1), (0.0, 1.0, 1)],
            )],
        ),
        'P' => (
            1.0,
            &[(
                OPEN,
                &[
                    (0.0, 1.0, 0),
                    (0.0, 0.0, 0),
                    (1.0, 0.0, 1),
                    (1.0, 0.56, 1),
                    (0.0, 0.56, 0),
                ],
            )],
        ),
        'Q' => (
            1.0,
            &[
                (
                    SHUT,
                    &[(0.0, 0.0, 1), (1.0, 0.0, 1), (1.0, 1.0, 1), (0.0, 1.0, 1)],
                ),
                (OPEN, &[(0.55, 0.72, 0), (1.12, 1.08, 0)]),
            ],
        ),
        'R' => (
            1.0,
            &[
                (
                    OPEN,
                    &[
                        (0.0, 1.0, 0),
                        (0.0, 0.0, 0),
                        (1.0, 0.0, 1),
                        (1.0, 0.54, 1),
                        (0.0, 0.54, 0),
                    ],
                ),
                (OPEN, &[(0.5, 0.54, 0), (1.0, 1.0, 0)]),
            ],
        ),
        'S' => (
            1.0,
            &[(
                OPEN,
                &[
                    (1.0, 0.26, 0),
                    (1.0, 0.0, 1),
                    (0.0, 0.0, 1),
                    (0.0, 0.5, 1),
                    (1.0, 0.5, 1),
                    (1.0, 1.0, 1),
                    (0.0, 1.0, 1),
                    (0.0, 0.74, 0),
                ],
            )],
        ),
        'T' => (
            1.0,
            &[
                (OPEN, &[(0.0, 0.0, 0), (1.0, 0.0, 0)]),
                (OPEN, &[(0.5, 0.0, 0), (0.5, 1.0, 0)]),
            ],
        ),
        'U' => (
            1.0,
            &[(
                OPEN,
                &[(0.0, 0.0, 0), (0.0, 1.0, 1), (1.0, 1.0, 1), (1.0, 0.0, 0)],
            )],
        ),
        'V' => (
            1.0,
            &[(OPEN, &[(0.0, 0.0, 0), (0.5, 1.0, 0), (1.0, 0.0, 0)])],
        ),
        'W' => (
            1.5,
            &[(
                OPEN,
                &[
                    (0.0, 0.0, 0),
                    (0.24, 1.0, 0),
                    (0.5, 0.3, 0),
                    (0.76, 1.0, 0),
                    (1.0, 0.0, 0),
                ],
            )],
        ),
        'X' => (
            1.0,
            &[
                (OPEN, &[(0.0, 0.0, 0), (1.0, 1.0, 0)]),
                (OPEN, &[(1.0, 0.0, 0), (0.0, 1.0, 0)]),
            ],
        ),
        'Y' => (
            1.0,
            &[
                (
                    OPEN,
                    &[(0.0, 0.0, 0), (0.0, 0.5, 1), (1.0, 0.5, 1), (1.0, 0.0, 0)],
                ),
                (OPEN, &[(0.5, 0.5, 0), (0.5, 1.0, 0)]),
            ],
        ),
        'Z' => (
            1.0,
            &[(
                OPEN,
                &[(0.0, 0.0, 0), (1.0, 0.0, 0), (0.0, 1.0, 0), (1.0, 1.0, 0)],
            )],
        ),
        _ => return None,
    })
}

/// How the corners of the letters are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Corners {
    Round,
    Cut,
}

/// How the letters of a monogram are drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hand {
    /// The height of a letter.
    pub high: f64,
    /// The width of a letter of width 1.
    pub wide: f64,
    pub pen: f64,
    pub corners: Corners,
}

/// The points of a line with its corners cut or rounded.
fn cornered(spots: &[(Point, u8)], closed: bool, by: f64, corners: Corners) -> Vec<Point> {
    let n = spots.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p, level) = spots[i];
        if level == 0 || (!closed && (i == 0 || i == n - 1)) {
            out.push(p);
            continue;
        }
        let toward = |j: usize| {
            let q = spots[j].0;
            let reach = by * if level == 1 { 1.0 } else { 1.9 };
            add(p, mul(unit(sub(q, p)), reach.min(0.48 * distance(p, q))))
        };
        let (from, to) = (toward((i + n - 1) % n), toward((i + 1) % n));
        match corners {
            Corners::Cut => out.extend([from, to]),
            Corners::Round => {
                // Close to a quarter circle.
                let c = |a: Point| add(a, mul(sub(p, a), 0.5523));
                let (c1, c2) = (c(from), c(to));
                for step in 0..=10 {
                    let t = f64::from(step) / 10.0;
                    let s = 1.0 - t;
                    out.push(add(
                        add(mul(from, s * s * s), mul(c1, 3.0 * s * s * t)),
                        add(mul(c2, 3.0 * s * t * t), mul(to, t * t * t)),
                    ));
                }
            }
        }
    }
    out
}

impl Hand {
    /// A capital with its left and top edge at 0, and its width.
    fn draw(&self, c: char) -> (Shape, f64) {
        match letter(c) {
            Some((width, lines)) => self.strokes(width, lines),
            None => (Shape::new(), 0.0),
        }
    }

    /// A capital that stands alone, with its left and top edge at 0. An I gets serifs: without
    /// them one stroke reads as a bar.
    pub(super) fn alone(&self, c: char) -> Shape {
        if c == 'I' {
            self.strokes(0.6, SERIFED_I).0
        } else {
            self.draw(c).0
        }
    }

    fn strokes(&self, width: f64, lines: &[Line]) -> (Shape, f64) {
        let inner = (width * self.wide - self.pen).max(0.0);
        let mut pieces = Shape::new();
        for &(closed, spots) in lines {
            let spots: Vec<(Point, u8)> = spots
                .iter()
                .map(|&(x, y, level)| {
                    let at = [
                        self.pen / 2.0 + x * inner,
                        self.pen / 2.0 + y * (self.high - self.pen),
                    ];
                    (at, level)
                })
                .collect();
            let points = cornered(&spots, closed, 0.27 * self.wide, self.corners);
            let nodes: Vec<Node> = points
                .into_iter()
                .map(|at| Node { at, hard: false })
                .collect();
            stroke(&mut pieces, &nodes, closed, self.pen, End::Round);
        }
        (union(&pieces), inner + self.pen)
    }
}

const SERIFED_I: &[Line] = &[
    (OPEN, &[(0.0, 0.0, 0), (1.0, 0.0, 0)]),
    (OPEN, &[(0.5, 0.0, 0), (0.5, 1.0, 0)]),
    (OPEN, &[(0.0, 1.0, 0), (1.0, 1.0, 0)]),
];

/// How much of each letter a woven sign has to keep. A letter that lies along the lines of
/// another loses whole strokes where it passes under, and then reads as a different one.
const KEPT: f64 = 0.87;

/// Letters placed each over the one before, `step` apart. Where two cross, they pass over and
/// under each other in turn. A letter that lies along the lines of another loses strokes where
/// it passes under, and then reads as a different one: the letters are moved against each other
/// until each keeps [`KEPT`] of its ink and all its ends, or as near to that as can be had.
pub(super) fn woven(letters: &str, hand: &Hand, step: [f64; 2]) -> Shape {
    // The step asked for first, then ever further from it, and never much closer across: letters
    // that lie inside each other can't be read.
    let nudges = [
        [0.0, 0.0],
        [0.07, 0.0],
        [0.0, 0.08],
        [-0.06, 0.04],
        [0.14, 0.0],
        [0.07, 0.12],
        [0.0, -0.1],
        [0.21, 0.06],
        [-0.06, 0.18],
        [0.28, 0.0],
        [0.14, 0.2],
        [0.38, 0.08],
        [0.5, 0.0],
        // Side by side, where nothing else leaves both whole.
        [0.75, 0.0],
    ];
    // Three letters crowd each other more than two.
    let apart = if letters.chars().count() > 2 {
        0.12
    } else {
        0.0
    };
    let mut best: Option<(f64, Shape)> = None;
    for [x, y] in nudges {
        let weave = weave(letters, hand, [step[0] + apart + x, step[1] + y]);
        // Letters that don't cross are not woven, and a lost end changes a letter.
        let lacking = [
            (weave.kept < KEPT).then_some(KEPT - weave.kept),
            (!weave.ends).then_some(0.5),
            (weave.crossings == 0 && letters.chars().count() > 1).then_some(0.3),
            (weave.along).then_some(0.35),
            (weave.stubs).then_some(0.35),
            // Twice between two letters is woven; more is a tangle.
            (weave.crossings > 2 * (letters.chars().count().min(MOST) - 1)).then_some(0.1),
        ];
        let lacking: f64 = lacking.into_iter().flatten().sum();
        if lacking == 0.0 {
            return without_hairs(weave.sign, hand.pen);
        }
        if best.as_ref().is_none_or(|(least, _)| lacking < *least) {
            best = Some((lacking, weave.sign));
        }
    }
    let sign = best.map(|(_, sign)| sign).unwrap_or_default();
    without_hairs(sign, hand.pen)
}

/// What is left of a stroke where another passes closely beside it: pieces thinner than a third of
/// the pen and longer than the pen is wide. The short tips of a slanting cut are none.
fn hairs(shape: &Shape, pen: f64) -> Shape {
    // A little more than the strokes without them, or the edges that don't quite meet count.
    let strokes = grown(&without_slivers(shape, 0.35 * pen), 0.008 * pen);
    parts(&difference(shape.clone(), &strokes))
        .into_iter()
        .filter(|part| {
            let [left, top, right, bottom] = bounds(part.iter().flatten()).unwrap_or_default();
            let ink: f64 = part.iter().map(|c| area(c)).sum();
            libm::hypot(right - left, bottom - top) > 1.2 * pen && ink > 0.04 * pen * pen
        })
        .flatten()
        .collect()
}

/// `sign` without the hairs that the cuts left.
fn without_hairs(sign: Shape, pen: f64) -> Shape {
    let found = hairs(&sign, pen);
    if found.is_empty() {
        sign
    } else {
        difference(sign, &grown(&found, 0.02 * pen))
    }
}

/// A woven sign and what became of its letters.
struct Weave {
    sign: Shape,
    /// The least share of its ink that a letter keeps.
    kept: f64,
    /// Whether every letter still reaches as far as it did to each side.
    ends: bool,
    crossings: usize,
    /// Whether two strokes run along each other, which leaves slivers.
    along: bool,
    /// Whether a stroke is left as a short piece of its own.
    stubs: bool,
}

/// The woven sign at one `step`.
fn weave(letters: &str, hand: &Hand, step: [f64; 2]) -> Weave {
    let gap = 0.55 * hand.pen;
    let crumb = 1.3 * hand.pen * hand.pen;
    let ink = |shape: &Shape| -> f64 { shape.iter().map(|c| area(c)).sum() };
    // Each letter with what it was before anything passed over it.
    let mut placed: Vec<(Shape, Shape)> = Vec::new();
    let mut count = 0;
    let mut along = false;
    let mut at = [0.0, 0.0];
    let drawn: Vec<char> = letters.chars().take(MOST).collect();
    for (i, &c) in drawn.iter().enumerate() {
        let (mut next, width) = hand.draw(c);
        next = moved(&next, at);
        let whole = next.clone();
        let before = union(&placed.iter().flat_map(|p| p.0.clone()).collect());
        let mut crossings: Vec<(Point, Shape)> = parts(&common(&before, &next))
            .into_iter()
            .filter(|part| ink(part) > 0.05 * hand.pen * hand.pen)
            .map(|part| {
                let [left, top, right, bottom] = bounds(part.iter().flatten()).unwrap_or_default();
                ([(left + right) / 2.0, (top + bottom) / 2.0], part)
            })
            .collect();
        crossings.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]).then(a.0[0].total_cmp(&b.0[0])));
        count += crossings.len();
        let above = grown(&next, gap);
        let below = grown(&before, gap);
        for (i, (_, crossing)) in crossings.iter().enumerate() {
            let around = grown(crossing, 2.0 * gap);
            // The earlier letter is on top first: it is read first, so it stays whole where it can.
            let mut taken = 0.0;
            if i % 2 == 0 {
                let was = ink(&next);
                next = difference(next, &common(&below, &around));
                taken = was - ink(&next);
            } else {
                let cut = common(&above, &around);
                for (letter, _) in &mut placed {
                    let was = ink(letter);
                    *letter = difference(std::mem::take(letter), &cut);
                    taken += was - ink(letter);
                }
            }
            // A stroke that crosses another loses 2 to 3 squares of the pen there. More is lost
            // where the two run along each other, and with it the shape of the letter.
            along |= taken > 3.6 * hand.pen * hand.pen;
        }
        placed.push((next, whole));
        // An I is one stroke: in or on another letter it would be lost in it, so it stands beside.
        let across = if c == 'I' || drawn.get(i + 1) == Some(&'I') {
            width + 1.1 * hand.pen
        } else {
            width * step[0]
        };
        at = [at[0] + across, at[1] + hand.high * step[1]];
    }
    let mut out = Weave {
        sign: Shape::new(),
        kept: 1.0,
        ends: true,
        crossings: count,
        along,
        stubs: false,
    };
    for (letter, whole) in placed {
        // What is cut off an end is no part of the letter any more.
        let letter = without_crumbs(&letter, crumb, 0.0);
        out.kept = out.kept.min(ink(&letter) / ink(&whole).max(1.0));
        let was = bounds(whole.iter().flatten()).unwrap_or_default();
        let is = bounds(letter.iter().flatten()).unwrap_or_default();
        out.ends &= (0..4).all(|side| (was[side] - is[side]).abs() < 0.6 * hand.pen);
        out.stubs |= parts(&letter)
            .iter()
            .any(|part| ink(part) < 3.0 * hand.pen * hand.pen);
        out.sign.extend(letter);
    }
    out.sign = union(&out.sign);
    out
}

/// Whether a letter may stand beside its mirror image. Mirrored, an H is a stem with three prongs,
/// the arms of a K or a Y make arrows and runes, an S or a Z and its image are a pair of the
/// letter that is never drawn twice, and an I is only two bars, which read as a numeral (ADR-61,
/// ADR-63): such initials are woven.
pub(super) fn mirrorable(letters: &str) -> bool {
    !letters.chars().take(2).any(|c| "HIKSXYZ".contains(c))
}

/// Whether a letter and its image share the stem at their left: only where the two still read as
/// letters. With a bar at the stem they would make a cross of it, and a D or a C would become a
/// split ring or an I, so those stand apart.
fn joined(c: char) -> bool {
    "UV".contains(c)
}

/// Each of the first two letters beside its mirror image, one pair over the other, with `gap`
/// between what stands apart.
pub(super) fn mirrored(letters: &str, hand: &Hand, gap: f64) -> Shape {
    let mut sign = Shape::new();
    let mut top = 0.0;
    for c in letters.chars().take(2) {
        let (image, _) = hand.draw(c);
        let axis = if joined(c) {
            hand.pen / 2.0
        } else {
            -gap / 2.0
        };
        let mut other = mapped(&image, |[x, y]| [2.0 * axis - x, y]);
        other.iter_mut().for_each(|c| c.reverse());
        let mut pair = image;
        pair.extend(other);
        // Centred on x = 0, whatever its axis is.
        let pair = union(&moved(&pair, [-axis, top]));
        sign.extend(pair);
        top += hand.high + gap;
    }
    union(&sign)
}

/// A closed line of `pen` width along a box around the middle, with corners of radius `corner`:
/// round ones, or cut ones.
pub(super) fn frame(half: [f64; 2], corner: f64, pen: f64, corners: Corners) -> Shape {
    let [x, y] = half;
    let spots = [([-x, -y], 1), ([x, -y], 1), ([x, y], 1), ([-x, y], 1)];
    let points = cornered(&spots, true, corner, corners);
    let nodes: Vec<Node> = points
        .into_iter()
        .map(|at| Node { at, hard: true })
        .collect();
    let mut pieces = Shape::new();
    stroke(&mut pieces, &nodes, true, pen, End::Flat);
    union(&pieces)
}

/// A ring of `pen` width around the middle.
pub(super) fn ring(radius: f64, pen: f64) -> Shape {
    let nodes: Vec<Node> = (0..120)
        .map(|i| {
            let a = f64::from(i) / 120.0 * 2.0 * PI;
            Node {
                at: [radius * libm::cos(a), radius * libm::sin(a)],
                hard: false,
            }
        })
        .collect();
    let mut pieces = Shape::new();
    stroke(&mut pieces, &nodes, true, pen, End::Flat);
    union(&pieces)
}

/// Whether a ring may stand around a letter. Around crossing or spreading arms it would make a
/// wheel cross or a rune (ADR-61), and around an A, C, P or R a sign that means something else.
pub(super) fn ringable(c: char) -> bool {
    !"XTYIKZACPR+&*#".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_those_of_the_words_that_are_not_small() {
        for (name, expected) in [
            ("Dear Silence", Some("DS")),
            ("Weekend at the Lemon", Some("WL")),
            ("The Night We Danced", Some("NWD")),
            ("Morydi", Some("M")),
            ("Éclat d'Or", Some("ED")),
            ("Øde Łąka", Some("OL")),
            ("$ilver $pring", Some("SS")),
            ("Sons of Satan", Some("SS")),
            ("...And Oceans", Some("O")),
            ("The The", Some("TT")),
            ("Strike While the Night Is Young", Some("SWNIY")),
            ("Ash & Bone", Some("AB")),
            ("Class of '18", None),
            ("1349", None),
            ("Þór", None),
            ("!!!", None),
            ("", None),
        ] {
            assert_eq!(initials(name).as_deref(), expected, "{name}");
        }
    }

    #[test]
    fn every_capital_has_a_monogram_letter_and_no_digit_has() {
        for c in 'A'..='Z' {
            assert!(letter(c).is_some(), "{c}");
        }
        assert!(('0'..='9').all(|c| letter(c).is_none()));
    }

    fn hand() -> Hand {
        Hand {
            high: 4000.0,
            wide: 2200.0,
            pen: 320.0,
            corners: Corners::Round,
        }
    }

    fn ink(shape: &Shape) -> f64 {
        shape.iter().map(|c| area(c)).sum()
    }

    #[test]
    fn crossing_letters_are_parted_where_they_cross() {
        let hand = hand();
        let first = ink(&hand.draw('D').0);
        let second = ink(&hand.draw('S').0);
        let both = woven("DS", &hand, [0.52, 0.22]);
        assert!(ink(&both) < first + second);
        assert!(ink(&both) > 0.7 * (first + second));
        assert!(parts(&both).len() > 1, "a letter passes under");
    }

    /// A letter that lies along another's lines would lose them: the P of "PH" its bowl.
    #[test]
    fn each_woven_letter_keeps_most_of_itself() {
        for letters in ["PH", "DS", "BD", "EF", "OO", "MW", "SWN", "LLL", "HHH"] {
            for step in [[0.52, 0.22], [0.68, 0.0], [0.34, 0.4]] {
                for corners in [Corners::Round, Corners::Cut] {
                    let hand = Hand { corners, ..hand() };
                    let count = letters.len() as f64;
                    let whole: f64 =
                        letters.chars().map(|c| ink(&hand.draw(c).0)).sum::<f64>() / count;
                    let sign = ink(&woven(letters, &hand, step)) / count;
                    assert!(sign > 0.8 * whole, "{letters} {step:?}: {}", sign / whole);
                }
            }
        }
    }

    /// Where a letter passes closely beside another, the cut must not leave a hair of it.
    #[test]
    fn a_woven_sign_has_no_hairs() {
        // Letters with bowls, stems and slopes: those that pass closest beside each other.
        const LETTERS: &str = "ADHMPSVW";
        let mut left = Vec::new();
        for a in LETTERS.chars() {
            for b in LETTERS.chars() {
                for step in [[0.7, 0.42], [0.86, 0.08], [0.66, 0.52]] {
                    // The pen in the middle of the slider and at its end.
                    for weight in [0.092, 0.112] {
                        let hand = Hand {
                            wide: 2240.0,
                            pen: weight * 4000.0,
                            ..hand()
                        };
                        let sign = woven(&format!("{a}{b}"), &hand, step);
                        if !hairs(&sign, hand.pen).is_empty() {
                            left.push(format!("{a}{b} {step:?} {weight}"));
                        }
                    }
                }
            }
        }
        assert!(left.is_empty(), "{} with hairs: {left:?}", left.len());
    }

    #[test]
    fn a_woven_sign_has_at_most_three_letters() {
        let hand = hand();
        assert_eq!(
            woven("SWNIY", &hand, [0.52, 0.22]),
            woven("SWN", &hand, [0.52, 0.22])
        );
    }

    #[test]
    fn a_mirrored_pair_is_alike_on_both_sides() {
        for letters in ["DS", "M", "EG", "QJ"] {
            let sign = mirrored(letters, &hand(), 250.0);
            let [left, _, right, _] = bounds(sign.iter().flatten()).unwrap();
            assert!((left + right).abs() < 1.0, "{letters}: {left} {right}");
        }
    }

    #[test]
    fn letters_that_make_a_sign_beside_their_image_are_not_mirrored() {
        for letters in [
            "H", "HA", "AH", "KB", "BY", "XO", "S", "SD", "DS", "Z", "AZ", "WI",
        ] {
            assert!(!mirrorable(letters), "{letters}");
        }
        assert!(mirrorable("DB"));
        // Only the two that are drawn count.
        assert!(mirrorable("DBH"));
    }

    #[test]
    fn no_ring_stands_around_crossing_arms() {
        for c in ['X', 'T', 'Y', 'I', 'K'] {
            assert!(!ringable(c), "{c}");
        }
        assert!(ringable('M') && ringable('O'));
    }
}
