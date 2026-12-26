//! What is made of a finished shape: a rim around it, a solid shadow, and shapes without the
//! slivers and crumbs that cutting leaves.

use crate::geom::{Point, add, angle, area, cross, distance, dot, mul, normal, rotate, sub, unit};
use crate::shape::{Contour, Shape, difference, parts, union, unlooped};

use super::H;

/// The turn between two pieces of a round corner, in radians (15 degrees).
const STEP: f64 = std::f64::consts::PI / 12.0;

/// A bend of less than this many radians stays one point.
const SLIGHT: f64 = 0.4;

/// `shape` with its edge moved outwards by `by`, or inwards for a negative one. Its outer
/// corners, or its inner ones, become round.
pub(super) fn grown(shape: &Shape, by: f64) -> Shape {
    let mut moved = Shape::new();
    for contour in shape {
        let mut line: Contour = Vec::with_capacity(contour.len());
        for &p in contour {
            if line.last().is_none_or(|&q| distance(p, q) > 0.01) {
                line.push(p);
            }
        }
        while line.len() > 1 && distance(line[0], line[line.len() - 1]) <= 0.01 {
            line.pop();
        }
        let n = line.len();
        if n < 3 {
            continue;
        }
        let side = |i: usize| mul(normal(unit(sub(line[(i + 1) % n], line[i]))), -by);
        let mut out = Contour::with_capacity(2 * n);
        for (i, &at) in line.iter().enumerate() {
            let (from, to) = (side((i + n - 1) % n), side(i));
            let turn = angle(from, to);
            if libm::fabs(turn) < SLIGHT {
                // One point where the two moved edges meet, or every pass would double them.
                let both = add(from, to);
                out.push(add(at, mul(both, by * by / dot(both, to))));
            } else if turn * by > 0.0 {
                let steps = (libm::fabs(turn) / STEP).ceil().max(1.0);
                for s in 0..=steps as usize {
                    out.push(add(at, rotate(from, turn * s as f64 / steps)));
                }
            } else {
                // Through the corner itself: what lies wrong then turns backwards.
                out.extend([add(at, from), at, add(at, to)]);
            }
        }
        moved.push(out);
    }
    unlooped(&moved)
}

/// `shape` without anything narrower than `width`: hairlines, slivers and specks.
pub(super) fn without_slivers(shape: &Shape, width: f64) -> Shape {
    grown(&grown(shape, -width / 2.0), width / 2.0)
}

/// As [`without_slivers`], and cracks narrower than `width` close too.
fn without_cracks(shape: &Shape, width: f64) -> Shape {
    let thick = grown(&grown(shape, -width / 2.0), width);
    grown(&thick, -width / 2.0)
}

/// `shape` without its parts of less than `crumb` area and its holes of less than `pinhole`.
pub(super) fn without_crumbs(shape: &Shape, crumb: f64, pinhole: f64) -> Shape {
    let mut kept = Shape::new();
    for part in parts(shape) {
        let ink: f64 = part.iter().map(|c| area(c)).sum();
        if ink >= crumb {
            let whole = |c: &Contour| area(c) > 0.0 || -area(c) >= pinhole;
            kept.extend(part.into_iter().filter(whole));
        }
    }
    kept
}

/// `shape` without its holes.
pub(super) fn filled(shape: &Shape) -> Shape {
    shape.iter().filter(|c| area(c) > 0.0).cloned().collect()
}

/// `shape` moved by `far`.
pub(super) fn moved(shape: &Shape, far: Point) -> Shape {
    mapped(shape, |p| add(p, far))
}

pub(super) fn mapped(shape: &[Contour], map: impl Fn(Point) -> Point) -> Shape {
    let map = &map;
    shape
        .iter()
        .map(|c| c.iter().map(|&p| map(p)).collect())
        .collect()
}

/// `shape` bent by `map`, with points added on its long edges so that they bend too.
pub(super) fn bent(shape: &Shape, map: impl Fn(Point) -> Point) -> Shape {
    let longest = 0.08 * H;
    let split = |c: &Contour| {
        let mut out = Contour::with_capacity(2 * c.len());
        for (i, &a) in c.iter().enumerate() {
            let b = c[(i + 1) % c.len()];
            let steps = (distance(a, b) / longest).ceil().max(1.0) as usize;
            for s in 0..steps {
                out.push(map(add(a, mul(sub(b, a), s as f64 / steps as f64))));
            }
        }
        out
    };
    shape.iter().map(split).collect()
}

/// All that `shape` covers on its way to where `to` puts it, each point on a straight line.
fn swept(shape: &Shape, to: impl Fn(Point) -> Point) -> Shape {
    let mut pieces = shape.clone();
    for contour in shape {
        let n = contour.len();
        // Runs of edges that the way crosses from the same side; each covers one plain area.
        let side = |i: usize| {
            let (a, b) = (contour[i % n], contour[(i + 1) % n]);
            cross(sub(b, a), sub(to(a), a)) > 0.0
        };
        let start = (0..n).find(|&i| side(i) != side(i + n - 1)).unwrap_or(0);
        let mut run = vec![contour[start]];
        for i in start..start + n {
            run.push(contour[(i + 1) % n]);
            // A run of everything would close on itself.
            if side(i) != side(i + 1) || i + 1 == start + n || run.len() > n / 2 + 1 {
                let mut piece = run.clone();
                piece.extend(run.iter().rev().map(|&p| to(p)));
                if area(&piece) < 0.0 {
                    piece.reverse();
                }
                run = vec![contour[(i + 1) % n]];
                pieces.push(piece);
            }
        }
    }
    pieces.extend(mapped(shape, to));
    union(&pieces)
}

/// Where a solid shadow goes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Way {
    /// As far everywhere, by this much.
    Along(Point),
    /// Towards a point far off, this part of the way: it gets smaller as it goes.
    Towards(Point, f64),
}

/// A solid shadow.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shadow {
    pub way: Way,
    /// The clear line between the shape and its shadow.
    pub gap: f64,
    /// How far the shadow stands out around the whole shape.
    pub rim: f64,
}

/// The solid shadow of `shape`, without what is too thin or too small to print.
pub(super) fn shadow(shape: &Shape, how: &Shadow) -> Shape {
    let body = if how.rim > 0.0 {
        grown(shape, how.gap + how.rim)
    } else {
        shape.clone()
    };
    let body = swept(&body, |p| match how.way {
        Way::Along(far) => add(p, far),
        Way::Towards(goal, part) => add(p, mul(sub(goal, p), part)),
    });
    // Not through the holes either: a dark hole reads better, and a shadow in it is a crumb.
    let clear = filled(&grown(shape, how.gap));
    let cut = without_cracks(&difference(body, &clear), 0.016 * H);
    without_crumbs(&cut, 0.009 * H * H, 0.002 * H * H)
}

/// A line of changing width through points, each with its width there, smooth between them.
pub(super) fn ribbon(points: &[(Point, f64)]) -> Shape {
    const STEPS: usize = 14;
    let last = points.len() - 1;
    let mut line: Vec<(Point, f64)> = Vec::new();
    for i in 0..last {
        // The curve of Catmull and Rom, through every point.
        let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(last)].map(|k| {
            let ([x, y], width) = points[k];
            [x, y, width]
        });
        for s in 0..STEPS + usize::from(i + 1 == last) {
            let t = s as f64 / STEPS as f64;
            let [x, y, width] = [0, 1, 2].map(|k| {
                let bend = t
                    * (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]
                        + t * (3.0 * (b[k] - c[k]) + d[k] - a[k]));
                b[k] + 0.5 * t * (c[k] - a[k] + bend)
            });
            line.push(([x, y], width.max(0.0)));
        }
    }
    let side = |way: f64| {
        let line = &line;
        (0..line.len()).map(move |i| {
            let (before, after) = (i.saturating_sub(1), (i + 1).min(line.len() - 1));
            let along = unit(sub(line[after].0, line[before].0));
            add(line[i].0, mul(normal(along), way * line[i].1 / 2.0))
        })
    };
    let mut contour: Contour = side(1.0).collect();
    contour.extend(side(-1.0).rev());
    union(&vec![contour])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::bounds;

    fn ring() -> Shape {
        let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        let mut hole = square(100.0, 300.0);
        hole.reverse();
        vec![square(0.0, 400.0), hole]
    }

    fn total(shape: &Shape) -> f64 {
        shape.iter().map(|c| area(c)).sum()
    }

    #[test]
    fn a_grown_ring_is_wider_and_its_hole_smaller() {
        let shape = grown(&ring(), 10.0);
        assert_eq!(shape.len(), 2);
        let sides: Vec<f64> = shape
            .iter()
            .map(|c| bounds(c).map_or(0.0, |b| b[2] - b[0]))
            .collect();
        assert!(sides.iter().any(|s| (s - 420.0).abs() < 0.01), "{sides:?}");
        assert!(sides.iter().any(|s| (s - 180.0).abs() < 0.01), "{sides:?}");
        let back = grown(&shape, -10.0);
        assert!((total(&back) - total(&ring())).abs() < 100.0);
    }

    #[test]
    fn a_hole_closes_and_a_thin_bar_goes() {
        assert_eq!(grown(&ring(), 101.0).len(), 1);
        let mut shape = ring();
        shape.push(vec![
            [500.0, 0.0],
            [504.0, 0.0],
            [504.0, 400.0],
            [500.0, 400.0],
        ]);
        assert_eq!(without_slivers(&shape, 8.0).len(), 2);
        // A crack of 4 through one side of the ring closes.
        let crack = vec![vec![
            [-1.0, 200.0],
            [150.0, 200.0],
            [150.0, 204.0],
            [-1.0, 204.0],
        ]];
        let cracked = difference(ring(), &crack);
        assert_eq!(cracked.len(), 1);
        assert_eq!(without_cracks(&cracked, 8.0).len(), 2);
    }

    #[test]
    fn a_shadow_covers_the_whole_way() {
        let square = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]];
        let way = swept(&square, |p| add(p, [50.0, 50.0]));
        assert_eq!(way.len(), 1);
        // The square, and what its right and lower side pass over.
        assert!((total(&way) - 20_000.0).abs() < 1.0, "{}", total(&way));
        let smaller = swept(&square, |p| mul(p, 0.5));
        assert!((total(&smaller) - 10_000.0).abs() < 1.0);
    }
}
