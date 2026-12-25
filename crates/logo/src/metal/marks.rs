//! The accents of letters and the bars through Ø, Ł and Đ, drawn with the pen of a metal look.

use crate::geom::{Point, distance};
use crate::letters::Mark;

use super::H;
use super::growth::STEP;
use super::layout::Slot;
use super::pen::{Limb, along, mix, taper, through};

/// A short stroke that runs out to a point at both ends, or at its end only.
fn sliver(points: &[Point], width: f64, both: bool) -> Limb {
    let line = through(points, 0.4 * STEP);
    let l = along(&line);
    let total = l[l.len() - 1];
    let half = l
        .iter()
        .map(|&d| {
            let start = if both {
                taper(d, 0.45 * total, 0.6)
            } else {
                1.0
            };
            width / 2.0 * start * taper(total - d, total * if both { 0.45 } else { 0.8 }, 0.6)
        })
        .collect();
    Limb { line, half }
}

/// An accent, centred on `x`, above the cap line `edge` or below the base line `edge`, with a
/// pen `pen` wide.
pub(crate) fn accent(mark: &Mark, x: f64, edge: f64, pen: f64) -> Vec<Limb> {
    mark.lines
        .iter()
        .map(|line| {
            let points: Vec<Point> = line
                .iter()
                .map(|&(mx, my)| [x + mx * pen * 1.5, edge + my * pen * 1.5])
                .collect();
            let (a, b) = (points[0], points[points.len() - 1]);
            if points.len() == 2 && distance(a, b) < 0.6 * pen {
                // A dot: a wedge that stands on its point.
                let low = a[1].max(b[1]) + 0.3 * pen;
                let high = a[1].min(b[1]) - 0.4 * pen;
                return sliver(&[[a[0], high], [a[0], low]], 0.9 * pen, true);
            }
            let ring = points.len() > 8;
            if ring {
                let line = through(&points, 0.4 * STEP);
                let half = vec![0.22 * pen; line.len()];
                return Limb { line, half };
            }
            sliver(&points, 0.7 * pen, points.len() > 2)
        })
        .collect()
}

/// The bar through a letter, in the box of the letter.
pub(crate) fn bar(ends: [(f64, f64); 2], at: impl Fn(Point) -> Point) -> Limb {
    let [a, b] = ends.map(|(x, y)| at([x, y]));
    sliver(&[a, mix(a, b, 0.5), b], 0.06 * H, true)
}

/// The height of the letter `slot` in `lines`, from its highest or to its lowest point.
pub(crate) fn edge(slot: &Slot, lines: &[Vec<Point>], below: bool, fallback: f64) -> f64 {
    // Only what stands under the accent, and no horn beside it.
    let near = lines
        .iter()
        .flatten()
        .filter(|p| libm::fabs(p[0] - slot.middle()) < 0.3 * slot.width + 0.05 * H)
        .map(|p| p[1]);
    if below {
        near.fold(fallback, f64::max)
    } else {
        near.fold(fallback, f64::min)
    }
}
