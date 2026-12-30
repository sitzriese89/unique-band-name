//! What an emblem is drawn with: a pen of one width with round ends, on a square of 200, y down.

use std::f64::consts::{PI, TAU};

use crate::brush::{End, Node, stroke};
use crate::geom::{Point, add, mul};
use crate::shape::{Shape, difference, union};

/// The units of the drawing to one of the square, so that the polygons stay smooth when an emblem
/// is set large.
pub(super) const UNIT: f64 = 10.0;

/// Pieces of a full circle.
const ROUND: usize = 72;

type At = (f64, f64);

pub(super) struct Pen {
    width: f64,
    pieces: Shape,
}

fn point((x, y): At) -> Point {
    [x * UNIT, y * UNIT]
}

/// A circle or an oval around (x, y), turned by `lean` degrees, from one angle to another.
fn bow(x: f64, y: f64, rx: f64, ry: f64, lean: f64, from: f64, to: f64) -> Vec<Point> {
    let (sin, cos) = (libm::sin(lean.to_radians()), libm::cos(lean.to_radians()));
    let turn = (to - from).to_radians();
    let steps = (libm::fabs(turn) / TAU * ROUND as f64).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = from.to_radians() + turn * i as f64 / steps as f64;
            let (u, v) = (rx * libm::cos(a), ry * libm::sin(a));
            point((x + u * cos - v * sin, y + u * sin + v * cos))
        })
        .collect()
}

/// A smooth line through `points` (Catmull and Rom), back to its start when `closed`.
fn smooth(points: &[At], closed: bool) -> Vec<Point> {
    const STEPS: usize = 10;
    let n = points.len();
    let at = |i: isize| {
        let i = if closed {
            i.rem_euclid(n as isize)
        } else {
            i.clamp(0, n as isize - 1)
        };
        point(points[i as usize])
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * STEPS + 1);
    for span in 0..spans {
        let i = span as isize;
        let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        for s in 0..STEPS {
            let t = s as f64 / STEPS as f64;
            let along = |k: usize| {
                let bend = t
                    * (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]
                        + t * (3.0 * (b[k] - c[k]) + d[k] - a[k]));
                b[k] + 0.5 * t * (c[k] - a[k] + bend)
            };
            out.push([along(0), along(1)]);
        }
    }
    if !closed {
        out.push(point(points[n - 1]));
    }
    out
}

impl Pen {
    pub(super) fn new(width: f64) -> Pen {
        Pen {
            width,
            pieces: Shape::new(),
        }
    }

    pub(super) fn shape(self) -> Shape {
        union(&self.pieces)
    }

    fn draw(&mut self, points: &[Point], closed: bool, width: f64) {
        let nodes: Vec<Node> = points.iter().map(|&at| Node { at, hard: false }).collect();
        stroke(&mut self.pieces, &nodes, closed, width * UNIT, End::Round);
    }

    pub(super) fn line(&mut self, points: &[At]) {
        let points: Vec<Point> = points.iter().copied().map(point).collect();
        self.draw(&points, false, self.width);
    }

    /// A closed line with straight sides.
    pub(super) fn outline(&mut self, points: &[At]) {
        let points: Vec<Point> = points.iter().copied().map(point).collect();
        self.draw(&points, true, self.width);
    }

    /// A closed line of which the right half mirrors `half`, from the top to the bottom.
    pub(super) fn mirrored_outline(&mut self, half: &[At]) {
        let back = half[1..half.len() - 1].iter().rev();
        let all: Vec<At> = half
            .iter()
            .copied()
            .chain(back.map(|&(x, y)| (200.0 - x, y)))
            .collect();
        self.outline(&all);
    }

    pub(super) fn curve(&mut self, points: &[At]) {
        self.draw(&smooth(points, false), false, self.width);
    }

    /// A smooth closed line.
    pub(super) fn blob(&mut self, points: &[At]) {
        self.draw(&smooth(points, true), true, self.width);
    }

    pub(super) fn circle(&mut self, x: f64, y: f64, r: f64) {
        self.oval(x, y, r, r, 0.0);
    }

    pub(super) fn oval(&mut self, x: f64, y: f64, rx: f64, ry: f64, lean: f64) {
        let mut ring = bow(x, y, rx, ry, lean, 0.0, 360.0);
        ring.pop();
        self.draw(&ring, true, self.width);
    }

    /// A part of a circle, in degrees: 180 to 360 is the upper half.
    pub(super) fn arc(&mut self, x: f64, y: f64, r: f64, from: f64, to: f64) {
        self.draw(&bow(x, y, r, r, 0.0, from, to), false, self.width);
    }

    pub(super) fn rounded(&mut self, left: f64, top: f64, right: f64, bottom: f64, r: f64) {
        let corner = |x: f64, y: f64, from: f64| bow(x, y, r, r, 0.0, from, from + 90.0);
        let ring: Vec<Point> = [
            corner(right - r, top + r, 270.0),
            corner(right - r, bottom - r, 0.0),
            corner(left + r, bottom - r, 90.0),
            corner(left + r, top + r, 180.0),
        ]
        .concat();
        self.draw(&ring, true, self.width);
    }

    /// A filled area, with the rounded edge of the pen's line along it, half as wide.
    pub(super) fn fill(&mut self, points: &[At]) {
        let mut area: Vec<Point> = points.iter().copied().map(point).collect();
        self.draw(&area, true, self.width / 2.0);
        if crate::geom::area(&area) < 0.0 {
            area.reverse();
        }
        self.pieces.push(area);
    }

    /// A filled area with a smooth edge through the points.
    pub(super) fn smooth_fill(&mut self, points: &[At]) {
        let mut area = smooth(points, true);
        if crate::geom::area(&area) < 0.0 {
            area.reverse();
        }
        self.pieces.push(area);
    }

    pub(super) fn dot(&mut self, x: f64, y: f64, r: f64) {
        self.oval_filled(x, y, r, r);
    }

    pub(super) fn oval_filled(&mut self, x: f64, y: f64, rx: f64, ry: f64) {
        let mut ring = bow(x, y, rx, ry, 0.0, 0.0, 360.0);
        ring.pop();
        self.pieces.push(ring);
    }

    /// A star of four points with hollow sides, filled: a glint.
    pub(super) fn sparkle(&mut self, x: f64, y: f64, r: f64) {
        let mut star = Vec::new();
        for quarter in 0..4 {
            let turn = f64::from(quarter) * PI / 2.0 - PI / 2.0;
            let tip = |a: f64| [libm::cos(a) * r, libm::sin(a) * r];
            let (from, to) = (tip(turn), tip(turn + PI / 2.0));
            for s in 0..10 {
                // A curve from tip to tip that bends to the middle.
                let t = f64::from(s) / 10.0;
                let at = add(
                    mul(from, (1.0 - t) * (1.0 - t)),
                    add(
                        mul(tip(turn + PI / 4.0), 0.32 * t * (1.0 - t)),
                        mul(to, t * t),
                    ),
                );
                star.push([(x + at[0]) * UNIT, (y + at[1]) * UNIT]);
            }
        }
        self.pieces.push(star);
    }

    /// The line around what a circle leaves of another one, both as (x, y, r).
    pub(super) fn crescent(&mut self, of: (f64, f64, f64), without: (f64, f64, f64)) {
        let disc = |(x, y, r): (f64, f64, f64)| {
            let mut ring = bow(x, y, r, r, 0.0, 0.0, 360.0);
            ring.pop();
            vec![ring]
        };
        for contour in difference(disc(of), &disc(without)) {
            self.draw(&contour, true, self.width);
        }
    }

    /// A ball of `ball` with a flat ring of `rx` by `ry` around it.
    pub(super) fn ring_behind(&mut self, x: f64, y: f64, rx: f64, ry: f64, lean: f64, ball: f64) {
        self.circle(x, y, ball);
        // The near half of the ring clears the ball where it passes in front.
        let near = bow(x, y, rx, ry, lean, 20.0, 160.0);
        self.clear(&near, self.width * 2.6);
        self.draw(&near, false, self.width);
        // The far half ends at the ball.
        self.draw(&bow(x, y, rx, ry, lean, 160.0, 203.0), false, self.width);
        self.draw(&bow(x, y, rx, ry, lean, 337.0, 380.0), false, self.width);
    }

    /// Takes away what a line of `width` through `points` would cover.
    fn clear(&mut self, points: &[Point], width: f64) {
        let mut cut = Pen::new(width);
        cut.draw(points, false, width);
        self.pieces = difference(union(&self.pieces), &cut.shape());
    }

    pub(super) fn clear_line(&mut self, points: &[At], width: f64) {
        let points: Vec<Point> = points.iter().copied().map(point).collect();
        self.clear(&points, width);
    }

    pub(super) fn clear_disc(&mut self, x: f64, y: f64, r: f64) {
        let mut ring = bow(x, y, r, r, 0.0, 0.0, 360.0);
        ring.pop();
        self.pieces = difference(union(&self.pieces), &vec![ring]);
    }
}
