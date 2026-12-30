//! The initials of a name as one sign, for names without an emblem (ADR-63): woven, each letter
//! passing over and under the one before it in turn, or mirrored in a frame.
//!
//! Which initials are codes of the far right is not known here: the caller asks `ubn-core` and
//! says whether a monogram may be drawn at all.

use std::f64::consts::PI;

use crate::brush::{End, Node, stroke};
use crate::geom::{Point, add, area, bounds, cross, distance, dot, length, mul, sub, unit};
use crate::letters::spell;
use crate::lines::is_small;
use crate::shape::{Shape, common, difference, parts, union};

use super::super::cast::{grown, mapped, moved};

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
    /// How far a corner is cut or rounded, of `wide`.
    pub reach: f64,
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

    /// The middle lines of the strokes of a letter, each closed or not.
    fn lines(&self, width: f64, lines: &[Line]) -> Vec<(bool, Vec<Point>)> {
        let inner = (width * self.wide - self.pen).max(0.0);
        let mut out = Vec::new();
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
            let points = cornered(&spots, closed, self.reach * self.wide, self.corners);
            out.push((closed, points));
        }
        out
    }

    fn strokes(&self, width: f64, lines: &[Line]) -> (Shape, f64) {
        let mut pieces = Shape::new();
        for (closed, points) in self.lines(width, lines) {
            let nodes: Vec<Node> = points
                .into_iter()
                .map(|at| Node { at, hard: false })
                .collect();
            stroke(&mut pieces, &nodes, closed, self.pen, End::Round);
        }
        let width = (width * self.wide - self.pen).max(0.0) + self.pen;
        (union(&pieces), width)
    }

    fn bones(&self, c: char) -> Bones {
        let (width, lines) = letter(c).unwrap_or((0.0, &[]));
        let lines = self.lines(width, lines);
        let points = || lines.iter().flat_map(|(_, points)| points);
        let frame = bounds(points()).unwrap_or_default();
        let foot = frame[3];
        let mut bones = Bones {
            letter: c,
            width: (width * self.wide - self.pen).max(0.0) + self.pen,
            frame,
            pieces: Vec::new(),
            joints: Vec::new(),
        };
        for (closed, points) in &lines {
            let n = points.len();
            for i in 0..if *closed { n } else { n - 1 } {
                let ends = [points[i], points[(i + 1) % n]];
                // The foot of a Z or an L stays whole: with a stem across it, it reads as a 4.
                let whole = "LZ".contains(c) && ends.iter().all(|p| p[1] >= foot - 1.0);
                bones.pieces.push((ends, whole));
            }
            for (i, &at) in points.iter().enumerate() {
                let end = !closed && (i == 0 || i == n - 1);
                bones.joints.push((at, end));
            }
        }
        // Where two strokes of the letter cross, as in an X.
        let crossed: Vec<(Point, bool)> = bones
            .pieces
            .iter()
            .enumerate()
            .flat_map(|(i, a)| bones.pieces[i + 1..].iter().map(move |b| (a.0, b.0)))
            .filter_map(|(a, b)| crossing(a, b))
            .map(|(at, _)| (at, false))
            .collect();
        bones.joints.extend(crossed);
        bones
    }
}

const SERIFED_I: &[Line] = &[
    (OPEN, &[(0.0, 0.0, 0), (1.0, 0.0, 0)]),
    (OPEN, &[(0.5, 0.0, 0), (0.5, 1.0, 0)]),
    (OPEN, &[(0.0, 1.0, 0), (1.0, 1.0, 0)]),
];

/// A letter as the search for a weave sees it: the middle lines of its strokes.
struct Bones {
    letter: char,
    width: f64,
    /// The box of its middle lines: left, top, right and bottom.
    frame: [f64; 4],
    /// The straight pieces of its strokes, and whether nothing may cross one.
    pieces: Vec<([Point; 2], bool)>,
    /// Its ends, its corners and where its own strokes meet, and whether each is an end.
    joints: Vec<(Point, bool)>,
}

/// The room that parts a stroke from the one that passes over it, in pens.
const GAP: f64 = 0.4;

/// Where no gap is meant, an end or a corner stays this far from the strokes of another letter, in
/// pens, or they would touch.
const TOUCH: f64 = 1.4;

/// How far apart the middle lines of letters are that stand beside each other, in their heights:
/// close strokes would read as one letter, a Z and a stem as a 4, and the tail of a Q and an N as
/// a Wolfsangel.
const BESIDE: f64 = 0.18;

/// How much of a stroke is left between a gap and the end it cuts off, in pens: a clear part of
/// one, not a crumb.
const END: f64 = 2.0;

/// How much straight stroke is left between a gap and a corner, so that no gap lies on one.
const CORNER: f64 = 0.2;

/// How much is left of a stroke between two gaps.
const BETWEEN: f64 = 2.0;

/// Strokes that meet at less than this sine of the angle part each other over too long a way.
const SLANT: f64 = 0.45;

/// Where two straight pieces cross, and the sine of the angle between them.
fn crossing(a: [Point; 2], b: [Point; 2]) -> Option<(Point, f64)> {
    let (r, s) = (sub(a[1], a[0]), sub(b[1], b[0]));
    let turn = cross(r, s);
    if libm::fabs(turn) < 1e-6 {
        return None;
    }
    let from = sub(b[0], a[0]);
    let (t, u) = (cross(from, s) / turn, cross(from, r) / turn);
    let inside = 1e-6..=1.0 - 1e-6;
    (inside.contains(&t) && inside.contains(&u)).then(|| {
        let sine = libm::fabs(turn) / (length(r) * length(s));
        (add(a[0], mul(r, t)), sine)
    })
}

/// How far `p` is from a straight piece.
fn off(p: Point, [a, b]: [Point; 2]) -> f64 {
    let along = sub(b, a);
    let t = (dot(sub(p, a), along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
    distance(p, add(a, mul(along, t)))
}

/// Whether a straight piece comes within `margin` of a box.
fn within([a, b]: [Point; 2], [left, top, right, bottom]: [f64; 4], margin: f64) -> bool {
    a[0].min(b[0]) <= right + margin
        && a[0].max(b[0]) >= left - margin
        && a[1].min(b[1]) <= bottom + margin
        && a[1].max(b[1]) >= top - margin
}

/// How often each letter of `placed` crosses the one before it, if the last one does and they all
/// cross cleanly: every gap on a straight part of both strokes, with a clear part of each beside it.
fn crossings(placed: &[(&Bones, Point)], pen: f64) -> Option<Vec<usize>> {
    // The crossings so far, each with how far its gap reaches.
    let mut found: Vec<(Point, f64)> = Vec::new();
    let mut before = Vec::new();
    for (j, &(next, to)) in placed.iter().enumerate() {
        for (i, &(letter, at)) in placed[..j].iter().enumerate() {
            let shift = sub(at, to);
            // Both letters from the place of the next one. Only what reaches the box of the other
            // letter can cross or touch it.
            let [left, top, right, bottom] = letter.frame;
            let other_frame = [
                left + shift[0],
                top + shift[1],
                right + shift[0],
                bottom + shift[1],
            ];
            let first: Vec<_> = letter
                .pieces
                .iter()
                .map(|&([a, b], whole)| ([add(a, shift), add(b, shift)], whole))
                .filter(|&(piece, _)| within(piece, next.frame, TOUCH * pen))
                .collect();
            let second: Vec<_> = next
                .pieces
                .iter()
                .copied()
                .filter(|&(piece, _)| within(piece, other_frame, TOUCH * pen))
                .collect();
            let joints: Vec<(Point, bool)> = letter
                .joints
                .iter()
                .map(|&(joint, end)| (add(joint, shift), end))
                .collect();
            let mut count = 0;
            for &(a, whole) in &first {
                for &(b, other) in &second {
                    let Some((point, sine)) = crossing(a, b) else {
                        continue;
                    };
                    // The gap reaches this far from the crossing, along the stroke it cuts.
                    let half = (0.5 + GAP) / sine.max(SLANT);
                    let cramped = joints.iter().chain(&next.joints).any(|&(joint, end)| {
                        distance(point, joint) < (half + if end { END } else { CORNER }) * pen
                    });
                    let placed_at = add(point, to);
                    let close = found
                        .iter()
                        .any(|&(p, other)| distance(p, placed_at) < (half + other + BETWEEN) * pen);
                    if whole || other || sine < SLANT || cramped || close {
                        return None;
                    }
                    found.push((placed_at, half));
                    count += 1;
                }
            }
            // The newest letter has to cross the one before it.
            if count == 0 && i + 1 == j && j + 1 == placed.len() {
                return None;
            }
            // Asked last: it costs the most, and most places fail before it.
            let touches = |joints: &[(Point, bool)], pieces: &[([Point; 2], bool)]| {
                joints.iter().any(|&(joint, _)| {
                    let near = |&(piece, _): &([Point; 2], bool)| off(joint, piece) < TOUCH * pen;
                    pieces.iter().any(near)
                })
            };
            if touches(&joints, &second) || touches(&next.joints, &first) {
                return None;
            }
            if i + 1 == j {
                before.push(count);
            }
        }
    }
    Some(before)
}

/// Where `next` stands when it is placed `step` from the last of `placed`: to the right in widths
/// of that one, and down in heights. An I is one stroke: in or on another letter it would be lost
/// in it, so it stands beside, and so does any letter for a `step` of no width.
fn place(placed: &[(&Bones, Point)], next: &Bones, hand: &Hand, step: [f64; 2]) -> Point {
    let Some(&(last, at)) = placed.last() else {
        return [0.0, 0.0];
    };
    let beside = step[0] == 0.0 || last.letter == 'I' || next.letter == 'I';
    let across = if beside {
        last.frame[2] - next.frame[0] + BESIDE * hand.high
    } else {
        last.width * step[0]
    };
    add(at, [across, hand.high * step[1]])
}

/// The places of the letters in a clean weave near the `step` asked for: each letter crossing the
/// one before, best twice, so that it passes over it once and under it once. Where a letter can't
/// cross cleanly, it stands beside: clean letters are better than a broken weave.
fn weave_places<'a>(bones: &'a [Bones], hand: &Hand, step: [f64; 2]) -> Vec<(&'a Bones, Point)> {
    let mut steps = Vec::new();
    for i in -10..=16 {
        for j in -12..=12 {
            let [x, y] = [0.05 * f64::from(i), 0.05 * f64::from(j)];
            // Never much closer across, or the letters lie inside each other; never upwards.
            let to = [step[0] + x, step[1] + y];
            if to[0] >= 0.4 && to[1] >= 0.0 {
                steps.push((libm::fabs(x) + 1.5 * libm::fabs(y), to));
            }
        }
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut placed: Vec<(&Bones, Point)> = Vec::new();
    for next in bones {
        let beside = placed
            .last()
            .is_none_or(|&(last, _)| last.letter == 'I' || next.letter == 'I');
        let mut best: Option<(f64, Point)> = None;
        for &(far, to) in steps.iter().filter(|_| !beside) {
            if best.is_some_and(|(least, _)| far >= least) {
                break;
            }
            let at = place(&placed, next, hand, to);
            placed.push((next, at));
            let counts = crossings(&placed, hand.pen);
            placed.pop();
            let Some(counts) = counts else {
                continue;
            };
            let count = counts.last().copied().unwrap_or_default();
            if counts.iter().sum::<usize>() > 2 * counts.len() {
                continue;
            }
            // Crossing once is half a weave.
            let cost = far + if count < 2 { 0.25 } else { 0.0 };
            if best.is_none_or(|(least, _)| cost < least) {
                best = Some((cost, at));
            }
        }
        let at = best.map_or_else(|| place(&placed, next, hand, [0.0, step[1]]), |(_, at)| at);
        placed.push((next, at));
    }
    placed
}

/// Letters placed each over the one before, about `step` apart. Where two cross, they pass over
/// and under each other in turn.
pub(super) fn woven(letters: &str, hand: &Hand, step: [f64; 2]) -> Shape {
    let gap = GAP * hand.pen;
    let ink = |shape: &Shape| -> f64 { shape.iter().map(|c| area(c)).sum() };
    let bones: Vec<Bones> = letters.chars().take(MOST).map(|c| hand.bones(c)).collect();
    // Three letters crowd each other more than two.
    let apart = if bones.len() > 2 { 0.12 } else { 0.0 };
    let mut placed: Vec<Shape> = Vec::new();
    for (bones, at) in weave_places(&bones, hand, [step[0] + apart, step[1]]) {
        let mut next = moved(&hand.draw(bones.letter).0, at);
        let before = union(&placed.concat());
        let mut crossed: Vec<(Point, Shape)> = parts(&common(&before, &next))
            .into_iter()
            .filter(|part| ink(part) > 0.05 * hand.pen * hand.pen)
            .map(|part| {
                let [left, top, right, bottom] = bounds(part.iter().flatten()).unwrap_or_default();
                ([(left + right) / 2.0, (top + bottom) / 2.0], part)
            })
            .collect();
        crossed.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]).then(a.0[0].total_cmp(&b.0[0])));
        let above = grown(&next, gap);
        let below = grown(&before, gap);
        for (i, (_, crossing)) in crossed.iter().enumerate() {
            let around = grown(crossing, gap + 0.6 * hand.pen);
            // The earlier letter is on top first: it is read first, so it stays whole where it can.
            if i % 2 == 0 {
                next = difference(next, &common(&below, &around));
            } else {
                let cut = common(&above, &around);
                for letter in &mut placed {
                    *letter = difference(std::mem::take(letter), &cut);
                }
            }
        }
        placed.push(next);
    }
    union(&placed.concat())
}

/// Whether the first two letters may each stand beside their mirror image. Mirrored, an H is a
/// stem with three prongs, an F a cross with two bars, the arms of a K or a Y make arrows and
/// runes, an S or a Z and its image are a pair of the letter that is never drawn twice, and an I is
/// only two bars, which read as a numeral (ADR-61, ADR-63): such initials are woven. So are those
/// of an L over a letter with uprights in the middle: the foot of the L lies across them and makes a
/// cross. A J, M, T, V or W has none there.
pub(super) fn mirrorable(letters: &str) -> bool {
    let two: Vec<char> = letters.chars().take(2).collect();
    let sign = two.iter().any(|&c| "FHIKSXYZ".contains(c));
    let cross = matches!(two[..], ['L', below] if !"JMTVW".contains(below));
    !sign && !cross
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
    use crate::fonts::cast::without_slivers;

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

    /// What is left of a stroke where another passes closely beside it: pieces thinner than a
    /// third of the pen and longer than the pen is wide. The tips of a slanting cut are none.
    fn hairs(shape: &Shape, pen: f64) -> Shape {
        // A little more than the strokes without them, or the edges that don't quite meet count.
        let strokes = grown(&without_slivers(shape, 0.35 * pen), 0.008 * pen);
        parts(&difference(shape.clone(), &strokes))
            .into_iter()
            .filter(|part| {
                let [left, top, right, bottom] = bounds(part.iter().flatten()).unwrap_or_default();
                let size = libm::hypot(right - left, bottom - top);
                size > 1.2 * pen && ink(part) > 0.04 * pen * pen
            })
            .flatten()
            .collect()
    }

    fn hand() -> Hand {
        Hand {
            high: 4000.0,
            wide: 2200.0,
            pen: 320.0,
            corners: Corners::Round,
            reach: 0.27,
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
            "H", "HA", "AH", "F", "DF", "FW", "KB", "BY", "XO", "S", "SD", "DS", "Z", "AZ", "WI",
            // The foot of an L across the uprights of what stands under it.
            "LD", "LL", "LP", "LU", "LA",
        ] {
            assert!(!mirrorable(letters), "{letters}");
        }
        for letters in ["DB", "E", "P", "TT", "L", "DL", "LM", "LT"] {
            assert!(mirrorable(letters), "{letters}");
        }
        // Only the two that are drawn count.
        assert!(mirrorable("DBF"));
    }

    #[test]
    fn no_ring_stands_around_crossing_arms() {
        for c in ['X', 'T', 'Y', 'I', 'K'] {
            assert!(!ringable(c), "{c}");
        }
        assert!(ringable('M') && ringable('O'));
    }
}
