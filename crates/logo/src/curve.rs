//! A polygon as few lines and cubic curves. Long edges stay lines, corners stay corners, and each
//! run of short edges between them becomes as few curves as fit it (after P. J. Schneider,
//! "An algorithm for automatically fitting digitized curves", Graphics Gems, 1990).

use crate::geom::{Point, add, angle, distance, dot, mul, sub, unit};

/// One piece of an outline, from where the one before it ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Piece {
    Line(Point),
    Curve(Point, Point, Point),
}

/// A vertex that turns by more than this many radians is a corner.
const CORNER: f64 = 0.45;

/// The first point and the pieces that close the contour again, or nothing for a speck.
/// `height` is the height of a letter in the units of the points.
pub(crate) fn fit(contour: &[Point], height: f64) -> Option<(Point, Vec<Piece>)> {
    let points = simplified(contour, height);
    let n = points.len();
    if n < 3 {
        return None;
    }
    let at = |i: usize| points[i % n];
    let edge = |i: usize| distance(at(i), at(i + 1));
    let turn = |i: usize| angle(sub(at(i), at(i + n - 1)), sub(at(i + 1), at(i)));
    // A long edge is a straight line; arcs are drawn in shorter pieces than this.
    let straight: Vec<bool> = (0..n).map(|i| edge(i) > height * 0.12).collect();
    let corner: Vec<bool> = (0..n).map(|i| libm::fabs(turn(i)) > CORNER).collect();
    let mut breaks: Vec<usize> = (0..n)
        .filter(|&i| corner[i] || straight[i] || straight[(i + n - 1) % n])
        .collect();
    if breaks.len() < 2 {
        let first = breaks.first().copied().unwrap_or(0);
        breaks = vec![first, first + n / 2];
    }
    let start = breaks[0] % n;
    let mut pieces = Vec::new();
    for (k, &from) in breaks.iter().enumerate() {
        let to = breaks.get(k + 1).copied().unwrap_or(breaks[0] + n);
        if to - from == 1 {
            pieces.push(Piece::Line(at(to)));
            continue;
        }
        let run: Vec<Point> = (from..=to).map(at).collect();
        let m = run.len();
        // The direction the curve leaves its first point in: that of the line before, of the
        // curve before, or at a corner of the run itself, carried back to the point.
        let leave = |v: usize, before: Point, first: Point, second: Point, is_straight: bool| {
            if !corner[v % n] && is_straight {
                unit(sub(at(v), before))
            } else if !corner[v % n] {
                unit(sub(first, before))
            } else {
                let a = unit(sub(first, at(v)));
                let b = unit(sub(second, first));
                // Only for an even bend: a very short edge would send the curve far off.
                if libm::fabs(angle(a, b)) < 0.25 {
                    unit(sub(mul(a, 1.5), mul(b, 0.5)))
                } else {
                    a
                }
            }
        };
        let t1 = leave(
            from,
            at(from + n - 1),
            run[1],
            run[2],
            straight[(from + n - 1) % n],
        );
        let t2 = leave(to, at(to + 1), run[m - 2], run[m - 3], straight[to % n]);
        fit_run(&run, t1, t2, height * 0.0025, &mut pieces);
    }
    Some((at(start), pieces))
}

/// Without points that say nothing: next to their neighbour, or on the straight line past it.
/// The second test is strict, or the points of a wide arc would go one after the other.
fn simplified(contour: &[Point], height: f64) -> Vec<Point> {
    let (near, on_line) = (height * 0.004, height * 0.0004);
    let mut points: Vec<Point> = Vec::with_capacity(contour.len());
    for &p in contour {
        if points.last().is_none_or(|&q| distance(p, q) > near) {
            points.push(p);
        }
    }
    while points.len() > 1 && distance(points[0], points[points.len() - 1]) <= near {
        points.pop();
    }
    let mut i = 0;
    while points.len() > 3 && i < points.len() {
        let n = points.len();
        let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let chord = unit(sub(b, a));
        let off = sub(p, a);
        let between = dot(off, chord) > 0.0 && dot(sub(p, b), chord) < 0.0;
        if between && libm::fabs(crate::geom::cross(chord, off)) < on_line {
            points.remove(i);
        } else {
            i += 1;
        }
    }
    points
}

fn bezier(b: &[Point; 4], t: f64) -> Point {
    let s = 1.0 - t;
    let k = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
    [0, 1].map(|i| (0..4).map(|j| b[j][i] * k[j]).sum())
}

/// Curves through `run` that leave its ends in the directions `t1` and `t2`, both into the run,
/// and stay within `tolerance` of its points.
fn fit_run(run: &[Point], t1: Point, t2: Point, tolerance: f64, out: &mut Vec<Piece>) {
    let n = run.len();
    let (a, d) = (run[0], run[n - 1]);
    if n == 2 {
        out.push(Piece::Line(d));
        return;
    }
    // Where each point lies along the run, from 0 to 1.
    let mut along = vec![0.0];
    for i in 1..n {
        along.push(along[i - 1] + distance(run[i], run[i - 1]));
    }
    let total = along[n - 1];
    along.iter_mut().for_each(|u| *u /= total);
    // The lengths of the two handles by least squares.
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&p, &t) in run.iter().zip(&along) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let (v1, v2) = (mul(t1, b1), mul(t2, b2));
        let rest = sub(p, add(mul(a, b0 + b1), mul(d, b2 + b3)));
        c00 += dot(v1, v1);
        c01 += dot(v1, v2);
        c11 += dot(v2, v2);
        x0 += dot(v1, rest);
        x1 += dot(v2, rest);
    }
    let det = c00 * c11 - c01 * c01;
    let chord = distance(a, d);
    let third = total / 3.0;
    let (mut left, mut right) = if det.abs() > 1e-9 {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    } else {
        (third, third)
    };
    let fits = |h: f64| h > 1e-3 * chord && h < total;
    if !fits(left) || !fits(right) {
        (left, right) = (third, third);
    }
    let curve = [a, add(a, mul(t1, left)), add(d, mul(t2, right)), d];
    // The farthest point from the curve, found among samples of the curve.
    let samples: Vec<Point> = (0..=4 * n)
        .map(|i| bezier(&curve, i as f64 / (4 * n) as f64))
        .collect();
    let off = |p: Point| {
        samples
            .windows(2)
            .map(|w| {
                let side = sub(w[1], w[0]);
                let t = (dot(sub(p, w[0]), side) / dot(side, side).max(1e-12)).clamp(0.0, 1.0);
                distance(p, add(w[0], mul(side, t)))
            })
            .fold(f64::MAX, f64::min)
    };
    let (mut worst, mut split) = (0.0, n / 2);
    for (i, &p) in run.iter().enumerate().take(n - 1).skip(1) {
        let d = off(p);
        if d > worst {
            (worst, split) = (d, i);
        }
    }
    if worst <= tolerance {
        out.push(Piece::Curve(curve[1], curve[2], curve[3]));
        return;
    }
    let split = split.clamp(1, n - 2);
    let back = unit(sub(run[split - 1], run[split + 1]));
    fit_run(&run[..=split], t1, back, tolerance, out);
    fit_run(&run[split..], mul(back, -1.0), t2, tolerance, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_stays_four_lines() {
        let square = [
            [0.0, 0.0],
            [50.0, 0.0],
            [100.0, 0.0],
            [100.0, 100.0],
            [0.0, 100.0],
        ];
        let (_, pieces) = fit(&square, 100.0).unwrap();
        assert_eq!(pieces.len(), 4);
        assert!(pieces.iter().all(|p| matches!(p, Piece::Line(_))));
    }

    #[test]
    fn a_circle_becomes_few_curves() {
        let circle: Vec<Point> = (0..96)
            .map(|i| crate::geom::rotate([50.0, 0.0], i as f64 * std::f64::consts::TAU / 96.0))
            .collect();
        let (_, pieces) = fit(&circle, 100.0).unwrap();
        assert!(pieces.len() <= 8, "{}", pieces.len());
        assert!(pieces.iter().all(|p| matches!(p, Piece::Curve(..))));
    }

    #[test]
    fn a_speck_is_nothing() {
        assert_eq!(fit(&[[0.0, 0.0], [0.1, 0.0], [0.1, 0.1]], 100.0), None);
    }
}
