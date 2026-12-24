//! A pen of even width: the pieces that a line drawn with it covers, to be joined by
//! [`union`](crate::shape::union).

use crate::geom::{Point, add, angle, area, mul, normal, rotate, sub, unit};
use crate::shape::{Contour, Shape};

/// One point of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Node {
    pub at: Point,
    /// A hard corner gets a sharp outer edge, any other bend a round one.
    pub hard: bool,
}

/// How a line that isn't closed ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Flat,
    Round,
}

/// The turn between two pieces of an arc, in radians (7.5 degrees).
const STEP: f64 = std::f64::consts::PI / 24.0;

/// A bend of less than this many radians needs no piece of its own.
const SLIGHT: f64 = 0.2;

/// A sharp corner reaches at most this many half widths past its point; a sharper one is cut.
const MITER_LIMIT: f64 = 2.0;

/// Points around `center`, from `center + from` turned by `turn`.
fn arc(center: Point, from: Point, turn: f64) -> impl Iterator<Item = Point> {
    let steps = (libm::fabs(turn) / STEP).ceil().max(1.0) as usize;
    (0..=steps).map(move |i| add(center, rotate(from, turn * i as f64 / steps as f64)))
}

fn push(pieces: &mut Shape, mut piece: Contour) {
    let a = area(&piece);
    if a.abs() > 1e-6 {
        if a < 0.0 {
            piece.reverse();
        }
        pieces.push(piece);
    }
}

/// Adds the pieces of the line through `nodes`, `width` wide.
pub(crate) fn stroke(pieces: &mut Shape, nodes: &[Node], closed: bool, width: f64, end: End) {
    let half = width / 2.0;
    let mut line: Vec<Node> = Vec::with_capacity(nodes.len());
    for &node in nodes {
        match line.last() {
            Some(last) if crate::geom::distance(last.at, node.at) < 1e-6 => {}
            _ => line.push(node),
        }
    }
    let n = line.len();
    if n < 2 {
        return;
    }
    let segments = if closed { n } else { n - 1 };
    let direction = |i: usize| unit(sub(line[(i + 1) % n].at, line[i % n].at));
    // The turn at a point inside the line.
    let turn = |i: usize| {
        if closed || (i > 0 && i < n - 1) {
            angle(direction((i + n - 1) % n), direction(i))
        } else {
            0.0
        }
    };
    // Where the side of segment `s` is at its end `i`, from that point. At a slight bend both
    // segments end in the same place; a gap or a sliver there would open a hairline crack when
    // the union rounds it.
    let side = |s: usize, i: usize| {
        let bend = turn(i);
        if libm::fabs(bend) < SLIGHT {
            let (before, after) = (direction((i + n - 1) % n), direction(i % n));
            let inside = closed || (i > 0 && i < n - 1);
            let middle = if inside {
                unit(add(normal(before), normal(after)))
            } else {
                normal(direction(s))
            };
            mul(middle, half / libm::cos(bend / 2.0))
        } else {
            mul(normal(direction(s)), half)
        }
    };
    for s in 0..segments {
        let (i, j) = (s, (s + 1) % n);
        let (a, b) = (line[i].at, line[j].at);
        let (from, to) = (side(s, i), side(s, j));
        // `a` and `b` are corners too, so that the pieces of a bend share whole edges with it.
        push(
            pieces,
            vec![add(a, from), add(b, to), b, sub(b, to), sub(a, from), a],
        );
    }
    // The gap on the outer side of each sharp bend.
    let bends = if closed { 0..n } else { 1..n - 1 };
    for i in bends {
        let (before, after) = (direction((i + n - 1) % n), direction(i));
        let turn = turn(i);
        if libm::fabs(turn) < SLIGHT {
            continue;
        }
        let at = line[i].at;
        // Outside is to the other side of the turn.
        let out = if turn > 0.0 { -half } else { half };
        let (from, to) = (mul(normal(before), out), mul(normal(after), out));
        let mut piece = vec![at];
        if line[i].hard {
            // The two outer edges, continued until they meet.
            let middle = unit(add(from, to));
            let reach = half / libm::cos(turn / 2.0);
            piece.push(add(at, from));
            if reach <= half * MITER_LIMIT {
                piece.push(add(at, mul(middle, reach)));
            }
            piece.push(add(at, to));
        } else {
            piece.extend(arc(at, from, turn));
        }
        push(pieces, piece);
    }
    if !closed && end == End::Round {
        for (at, direction, turn) in [
            (line[0].at, direction(0), half),
            (line[n - 1].at, direction(n - 2), -half),
        ] {
            let from = mul(normal(direction), turn);
            let cap = arc(at, from, std::f64::consts::PI).chain([at]);
            push(pieces, cap.collect());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::union;

    fn drawn(points: &[Point], hard: bool, end: End) -> (usize, f64) {
        let nodes: Vec<Node> = points.iter().map(|&at| Node { at, hard }).collect();
        let mut pieces = Shape::new();
        stroke(&mut pieces, &nodes, false, 2.0, end);
        let shape = union(&pieces);
        (
            shape.len(),
            shape.iter().map(|c| area(c)).sum::<f64>().abs(),
        )
    }

    #[test]
    fn flat_and_round_ends() {
        let line = [[0.0, 0.0], [10.0, 0.0]];
        let (_, flat) = drawn(&line, false, End::Flat);
        let (_, round) = drawn(&line, false, End::Round);
        assert!((flat - 20.0).abs() < 0.01, "{flat}");
        assert!(
            (round - 20.0 - std::f64::consts::PI).abs() < 0.05,
            "{round}"
        );
    }

    #[test]
    fn a_hard_corner_is_square_and_another_is_round() {
        let corner = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        let (_, square) = drawn(&corner, true, End::Flat);
        let (_, round) = drawn(&corner, false, End::Flat);
        assert!((square - 40.0).abs() < 0.01, "{square}");
        assert!(round < square, "{round}");
    }
}
