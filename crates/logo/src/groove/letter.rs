//! A letter in its place: its lines and what is drawn filled on it.

use crate::brush::{End, Node};
use crate::geom::{Point, distance};
use crate::letters::{Kind, Letter};
use crate::path::rounded;

use super::long::{From, Long};
use super::{H, Setup};

/// A line of a letter in place, with rounded corners.
pub(super) struct Path {
    pub(super) nodes: Vec<Node>,
    pub(super) closed: bool,
    pub(super) end: End,
    /// The width of the pen of a filled line; the letters' pen is the logo's.
    pub(super) width: f64,
}

/// A letter in place, with all that belongs to it.
#[derive(Default)]
pub(super) struct Piece {
    /// Drawn as parallel lines.
    pub(super) paths: Vec<Path>,
    /// Drawn filled, in a clear space cut out of the lines: accents, bars and dots.
    pub(super) solid: Vec<Path>,
}

/// A letter and where the left end of its lines is.
pub(super) struct Placed<'a> {
    pub(super) letter: &'a Letter,
    pub(super) x: f64,
    pub(super) wide: f64,
}

impl Placed<'_> {
    pub(super) fn at(&self, x: f64, y: f64, top: f64) -> Point {
        [self.x + x * self.wide, top + y * H]
    }

    pub(super) fn middle(&self) -> f64 {
        self.x + self.letter.glyph.width * self.wide / 2.0
    }
}

fn path(
    mut spots: Vec<(Point, bool)>,
    stroke: usize,
    placed: &Placed,
    long: Option<&Long>,
    setup: &Setup,
) -> Path {
    // A long line that leaves at an end of the stroke is the same stroke, carried on: drawn on
    // its own, the flat end of the letter would stick out of the bend.
    if let Some(long) = long {
        match long.from {
            From::Start(s) if s == stroke => {
                spots.splice(..1, long.way.iter().rev().copied());
            }
            From::End(s) if s == stroke => {
                spots.pop();
                spots.extend_from_slice(&long.way);
            }
            _ => {}
        }
    }
    let closed = placed.letter.glyph.strokes[stroke].kind == Kind::Closed;
    Path {
        nodes: rounded(&spots, closed, setup.round, setup.pen / 2.0),
        closed,
        end: End::Flat,
        width: setup.pen,
    }
}

/// The width of the pen of an accent.
pub(super) fn mark_pen(setup: &Setup) -> f64 {
    setup.pen * 0.4
}

/// A filled line with round ends through `points`.
fn filled(points: &[Point], width: f64) -> Path {
    // A dot is a line of no length; it gets a hair of one to have ends.
    let mut spots: Vec<(Point, bool)> = points.iter().map(|&p| (p, false)).collect();
    if let [(a, _), (b, pinned)] = &mut spots[..]
        && distance(*a, *b) < 0.01
    {
        *pinned = false;
        b[1] += 0.05;
    }
    Path {
        nodes: rounded(&spots, false, width * 0.5, 0.0),
        closed: false,
        end: End::Round,
        width,
    }
}

pub(super) fn piece(placed: &Placed, top: f64, long: Option<&Long>, setup: &Setup) -> Piece {
    let letter = placed.letter;
    let mut piece = Piece::default();
    for (i, stroke) in letter.glyph.strokes.iter().enumerate() {
        let spots = stroke.points.iter();
        let spots = spots.map(|&(x, y, pinned)| (placed.at(x, y, top), pinned));
        let points: Vec<Point> = spots.clone().map(|s| s.0).collect();
        match stroke.kind {
            Kind::Open | Kind::Closed => {
                piece
                    .paths
                    .push(path(spots.collect(), i, placed, long, setup));
            }
            Kind::Dot => piece.solid.push(filled(&points, setup.pen * 0.9)),
            Kind::Tick => piece.solid.push(filled(&points, setup.pen * 0.6)),
        }
    }
    // A long line that leaves beside the letter's ends is drawn on its own.
    if let Some(long) = long.filter(|l| l.from == From::Beside) {
        piece.paths.push(Path {
            nodes: rounded(&long.way, false, setup.round, setup.pen / 2.0),
            closed: false,
            end: End::Flat,
            width: setup.pen,
        });
    }
    let half = setup.pen / 2.0;
    for mark in &letter.marks {
        let edge = if mark.below {
            top + H + half + setup.pen * 0.14
        } else {
            top - half - setup.pen * 0.14
        };
        for line in mark.lines {
            let points: Vec<Point> = line
                .iter()
                .map(|&(x, y)| [placed.middle() + x * setup.pen, edge + y * setup.pen])
                .collect();
            piece.solid.push(filled(&points, mark_pen(setup)));
        }
    }
    if let Some(bar) = letter.bar {
        let points = bar.map(|(x, y)| placed.at(x, y, top));
        piece.solid.push(filled(&points, mark_pen(setup)));
    }
    piece
}
