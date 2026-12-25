//! The pen of the metal looks: a stroke with its own width at every point, which may run out to
//! nothing, as one contour. [`brush`](crate::brush) draws lines of one width; this one tapers.

use crate::geom::{Point, add, angle, area, distance, mul, normal, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape};

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub(crate) fn mix(a: Point, b: Point, t: f64) -> Point {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
}

/// From 0 at `from` to 1 at `to`, without a corner at either.
pub(crate) fn smooth(x: f64, from: f64, to: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A smooth line through `points` (centripetal Catmull-Rom), with a point every `step`.
pub(crate) fn through(points: &[Point], step: f64) -> Vec<Point> {
    let n = points.len();
    if n < 3 {
        let count = (distance(points[0], points[n - 1]) / step).ceil().max(2.0) as usize;
        return (0..=count)
            .map(|i| mix(points[0], points[n - 1], i as f64 / count as f64))
            .collect();
    }
    let get = |i: isize| -> Point {
        if i < 0 {
            sub(mul(points[0], 2.0), points[1])
        } else if i as usize >= n {
            sub(mul(points[n - 1], 2.0), points[n - 2])
        } else {
            points[i as usize]
        }
    };
    let mut out = vec![points[0]];
    for i in 0..n as isize - 1 {
        let p = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        let k = |a: Point, b: Point| libm::sqrt(distance(a, b)).max(1e-6);
        let (d0, d1, d2) = (k(p[0], p[1]), k(p[1], p[2]), k(p[2], p[3]));
        let tangent = |a: Point, b: Point, c: Point, x: f64, y: f64| {
            let (u, v) = (mul(sub(b, a), 1.0 / x), mul(sub(c, b), 1.0 / y));
            mul(add(mul(u, y), mul(v, x)), d1 / (x + y))
        };
        let m1 = tangent(p[0], p[1], p[2], d0, d1);
        let m2 = tangent(p[1], p[2], p[3], d1, d2);
        let count = (distance(p[1], p[2]) / step).ceil().max(2.0) as usize;
        for j in 1..=count {
            let t = j as f64 / count as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(add(
                add(
                    mul(p[1], 2.0 * t3 - 3.0 * t2 + 1.0),
                    mul(m1, t3 - 2.0 * t2 + t),
                ),
                add(mul(p[2], 3.0 * t2 - 2.0 * t3), mul(m2, t3 - t2)),
            ));
        }
    }
    out
}

/// A cubic curve as points every `step`, without its first point.
pub(crate) fn bezier(b: [Point; 4], step: f64) -> Vec<Point> {
    let l = distance(b[0], b[1]) + distance(b[1], b[2]) + distance(b[2], b[3]);
    let n = (l / step).ceil().clamp(4.0, 80.0) as usize;
    (1..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let s = 1.0 - t;
            let k = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            [0, 1].map(|a| (0..4).map(|j| b[j][a] * k[j]).sum())
        })
        .collect()
}

/// The direction of a line at point `i`.
pub(crate) fn heading(line: &[Point], i: usize) -> Point {
    let n = line.len();
    unit(sub(line[(i + 1).min(n - 1)], line[i.saturating_sub(1)]))
}

/// The direction across a line at point `i`.
pub(crate) fn normal_at(line: &[Point], i: usize) -> Point {
    normal(heading(line, i))
}

/// The length from the start of a line to each of its points.
pub(crate) fn along(line: &[Point]) -> Vec<f64> {
    let mut l = vec![0.0];
    for w in line.windows(2) {
        l.push(l[l.len() - 1] + distance(w[0], w[1]));
    }
    l
}

/// The line at even steps with its kinks ironed out; the ends stay where they are.
pub(crate) fn relaxed(line: &[Point], rounds: usize) -> Vec<Point> {
    let l = along(line);
    let total = l[l.len() - 1];
    let n = line.len().max(3);
    let mut j = 0;
    let mut even: Vec<Point> = (0..n)
        .map(|i| {
            let d = total * i as f64 / (n - 1) as f64;
            while j + 2 < line.len() && l[j + 1] < d {
                j += 1;
            }
            let t = (d - l[j]) / (l[j + 1] - l[j]).max(1e-9);
            mix(line[j], line[j + 1], t.clamp(0.0, 1.0))
        })
        .collect();
    for _ in 0..rounds {
        let old = even.clone();
        for i in 1..n - 1 {
            // Near an end over fewer points, so that the line keeps its length there.
            let k = i.min(n - 1 - i).min(2);
            even[i] = mix(old[i], mix(old[i - k], old[i + k], 0.5), 0.5);
        }
    }
    even
}

/// How the width falls to nothing over the last `over` of a stroke: 1 far from the tip, 0 at it.
/// `belly` above 0 gives a full, leaf-like point, below 0 a thin, drawn-out one.
pub(crate) fn taper(from_tip: f64, over: f64, belly: f64) -> f64 {
    let t = (from_tip / over).clamp(0.0, 1.0);
    let edge = t * (1.0 + belly * (1.0 - t));
    // The shoulder is rounded so that no corner shows where the point begins.
    lerp(edge, 1.0 - (1.0 - t) * (1.0 - t), 0.35 * t)
}

/// A stroke before it is drawn: its middle line and half its width at each point.
#[derive(Debug, Clone)]
pub(crate) struct Limb {
    pub line: Vec<Point>,
    pub half: Vec<f64>,
}

impl Limb {
    /// A limb `width` wide at its start that runs out to a point, fullest where it leaves.
    pub(crate) fn blade(line: Vec<Point>, width: f64, belly: f64) -> Self {
        let l = along(&line);
        let total = l[l.len() - 1];
        let half = l
            .iter()
            .map(|&d| width / 2.0 * taper(total - d, total, belly))
            .collect();
        Limb { line, half }
    }

    /// The contour, `more` wider on every side; ends of some width are cut off square, or
    /// rounded where `more` makes them a gap.
    pub(crate) fn contour(&self, more: f64) -> Contour {
        let n = self.line.len();
        let (mut left, mut right) = (Vec::with_capacity(2 * n + 16), Vec::with_capacity(n));
        for i in 0..n {
            let side = mul(normal(heading(&self.line, i)), self.half[i] + more);
            left.push(add(self.line[i], side));
            right.push(sub(self.line[i], side));
        }
        right.reverse();
        if more > 0.0 {
            // Round caps, so that a gap ends in no step.
            let cap = |i: usize, back: bool| {
                let out = mul(heading(&self.line, i), if back { -1.0 } else { 1.0 });
                let h = self.half[i] + more;
                let side = mul(normal(out), h);
                let at = self.line[i];
                (1..6).map(move |k| {
                    let a = std::f64::consts::PI * f64::from(k) / 6.0;
                    add(at, add(mul(side, libm::cos(a)), mul(out, h * libm::sin(a))))
                })
            };
            left.extend(cap(n - 1, false));
            left.extend(right);
            left.extend(cap(0, true));
        } else {
            left.extend(right);
        }
        if area(&left) < 0.0 {
            left.reverse();
        }
        left
    }
}

/// Fills the corners between strokes a little, as ink does: every inner corner becomes a curve
/// that starts `size` before it and ends as far behind.
pub(crate) fn soften(shape: &Shape, size: f64) -> Shape {
    shape.iter().map(|c| soften_one(c, size)).collect()
}

fn soften_one(contour: &Contour, size: f64) -> Contour {
    let n = contour.len();
    if n < 4 {
        return contour.clone();
    }
    // i_overlay turns outer contours one way and holes the other, so ink is always on one side.
    let inner = |i: usize| {
        let (a, b, c) = (contour[(i + n - 1) % n], contour[i], contour[(i + 1) % n]);
        let t = angle(sub(b, a), sub(c, b));
        t < -0.5
    };
    let corners: Vec<usize> = (0..n).filter(|&i| inner(i)).collect();
    if corners.is_empty() {
        return contour.clone();
    }
    let step: Vec<f64> = (0..n)
        .map(|i| distance(contour[i], contour[(i + 1) % n]))
        .collect();
    let mut out = Vec::with_capacity(n + corners.len() * 6);
    let m = corners.len();
    // How far one may walk from corner k to the next one: half of the way.
    let room = |k: usize| {
        let (a, b) = (corners[k], corners[(k + 1) % m]);
        let mut i = a;
        let mut l = 0.0;
        loop {
            l += step[i];
            i = (i + 1) % n;
            if i == b {
                break;
            }
        }
        l * 0.48
    };
    let rooms: Vec<f64> = (0..m).map(room).collect();
    for k in 0..m {
        let c = corners[k];
        let next = corners[(k + 1) % m];
        let (back, ahead) = (size.min(rooms[(k + m - 1) % m]), size.min(rooms[k]));
        // Walk back and ahead along the outline.
        let walk = |mut i: usize, mut left: f64, forward: bool| {
            loop {
                let j = if forward {
                    (i + 1) % n
                } else {
                    (i + n - 1) % n
                };
                let l = if forward { step[i] } else { step[j] };
                if l >= left {
                    return (mix(contour[i], contour[j], left / l.max(1e-9)), i);
                }
                left -= l;
                i = j;
            }
        };
        let (from, _) = walk(c, back, false);
        let (to, last) = walk(c, ahead, true);
        for j in 0..=5 {
            let t = f64::from(j) / 5.0;
            let s = 1.0 - t;
            out.push(add(
                add(mul(from, s * s), mul(contour[c], 2.0 * s * t)),
                mul(to, t * t),
            ));
        }
        // The outline up to where the next corner's curve starts.
        let (_, stop) = walk(next, size.min(rooms[k]), false);
        let mut i = (last + 1) % n;
        let mut walked = 0;
        while i != stop && walked < n {
            out.push(contour[i]);
            i = (i + 1) % n;
            walked += 1;
        }
        if walked < n && stop != last {
            out.push(contour[stop]);
        }
    }
    out
}

fn hash(x: i64, y: i64, seed: u64) -> f64 {
    let z = (x as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(seed);
    Random::new(z).between(-1.0, 1.0)
}

/// Smooth noise from -1 to 1 that is the same left and right of the middle.
fn noise(p: Point, size: f64, seed: u64) -> f64 {
    let (x, y) = (p[0].abs() / size, p[1] / size);
    let (i, j) = (x.floor(), y.floor());
    let f = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (f(x - i), f(y - j));
    let at = |a: f64, b: f64| hash((i + a) as i64, (j + b) as i64, seed);
    lerp(
        lerp(at(0.0, 0.0), at(1.0, 0.0), u),
        lerp(at(0.0, 1.0), at(1.0, 1.0), u),
        v,
    )
}

/// An edge like bark: every point moves in or out by up to `depth`, in steps about `size` long,
/// in patches about `patch` long with a clean edge between.
pub(crate) fn ragged(shape: &Shape, depth: f64, size: f64, patch: f64, seed: u64) -> Shape {
    shape
        .iter()
        .map(|c| {
            let n = c.len();
            let mut fine = Vec::new();
            for i in 0..n {
                let (a, b) = (c[i], c[(i + 1) % n]);
                let k = (distance(a, b) / size).round().max(1.0) as usize;
                for j in 0..k {
                    // Uneven steps, or the edge looks machined.
                    let t = j as f64 / k as f64;
                    let slip = if j == 0 {
                        0.0
                    } else {
                        0.35 * noise(mix(a, b, t), size * 1.7, seed ^ 5) / k as f64
                    };
                    fine.push(mix(a, b, t + slip));
                }
            }
            let m = fine.len();
            // Towards the tip of a blade the edge gets smooth, or the tip is chewed off.
            const REACH: usize = 14;
            let tip: Vec<bool> = (0..m)
                .map(|i| {
                    let a = sub(fine[i], fine[(i + 3 * m - 3) % m]);
                    let b = sub(fine[(i + 3) % m], fine[i]);
                    libm::fabs(angle(a, b)) > 1.9
                })
                .collect();
            let calm = |i: usize| {
                (0..REACH)
                    .find(|&k| tip[(i + k) % m] || tip[(i + m * REACH - k) % m])
                    .map_or(1.0, |k| k as f64 / REACH as f64)
            };
            (0..m)
                .map(|i| {
                    let d = unit(sub(fine[(i + 1) % m], fine[(i + m - 1) % m]));
                    // Mostly a calm wave; here and there a small thorn, more seldom a bite.
                    let n = noise(fine[i], size * 1.1, seed);
                    let tooth = if n > 0.3 {
                        (n - 0.3) * 2.6
                    } else if n < -0.45 {
                        (n + 0.45) * 1.8
                    } else {
                        0.0
                    };
                    let e = tooth + noise(fine[i], size * 7.0, seed ^ 9) * 0.45;
                    let torn = smooth(noise(fine[i], patch, seed ^ 21), -0.15, 0.3);
                    sub(fine[i], mul(normal(d), depth * e * calm(i) * torn))
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blade_is_widest_where_it_leaves_and_ends_in_a_point() {
        let limb = Limb::blade(through(&[[0.0, 0.0], [100.0, 0.0]], 5.0), 10.0, 0.3);
        assert_eq!(limb.half[0], 5.0);
        assert_eq!(*limb.half.last().unwrap(), 0.0);
        assert!(limb.half.windows(2).all(|w| w[1] <= w[0] + 1e-9));
    }
}
