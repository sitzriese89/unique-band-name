//! Drops that run down from the feet of the letters, some long, most short, each with a heavy
//! end. A drop hangs from ink: from a lower edge of a letter that is wide enough for its root.

use crate::geom::Point;
use crate::random::Random;
use crate::shape::{Shape, contains, union};

use super::H;
use super::growth::{STEP, grown};
use super::layout::Page;
use super::pen::{self, Limb};

/// The lengths of the drops in a row, in letter heights: never three alike side by side.
const LENGTHS: [f64; 6] = [0.55, 0.14, 0.31, 0.09, 0.42, 0.19];

/// The least room between the roots of two drops, in letter heights: closer ones read as a comb.
const APART: f64 = 0.2;
/// The same for the drops from bars and bowls, which are thinner and share one short edge.
const APART_INSIDE: f64 = 0.3;

/// Whether a drop from `root` has `room` to every one there is.
fn free(roots: &[Point], root: Point, room: f64) -> bool {
    roots
        .iter()
        .all(|r| libm::hypot(r[0] - root[0], r[1] - root[1]) >= room * H)
}

/// A drop that hangs from `from`: wide where it leaves, thin below and heavy at its end.
fn drop(from: Point, long: f64, wide: f64) -> Limb {
    let n = ((long / STEP).ceil() as usize).max(12);
    let line = (0..=n)
        .map(|i| [from[0], from[1] + long * i as f64 / n as f64])
        .collect();
    let half = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let d = t * long;
            let root = 0.75 * libm::exp(-d / (0.09 * H)) * (1.0 - t);
            let end = (long - d) / (0.12 * H);
            let body = (0.22 + 0.28 * libm::exp(-(end - 0.4) * (end - 0.4) * 2.5))
                * libm::sqrt((end * 2.2).min(1.0));
            wide / 2.0 * (root + body)
        })
        .collect();
    Limb { line, half }
}

/// The lower edges of the ink at `x`, from the top down.
fn undersides(shape: &Shape, x: f64) -> Vec<f64> {
    let mut hits = Vec::new();
    for c in shape {
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            if (a[0] <= x) != (b[0] <= x) {
                hits.push(a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]));
            }
        }
    }
    hits.sort_by(f64::total_cmp);
    hits.retain(|&y| contains(shape, [x, y - 0.02 * H]) && !contains(shape, [x, y + 0.02 * H]));
    hits
}

/// `body` with drops from the feet of the last line of large words and some from bars and bowls,
/// longer the further the slider is at `x`.
pub(crate) fn hang(body: Shape, page: &Page, amount: f64, x: f64, random: &mut Random) -> Shape {
    let Some(base) = page.rows.iter().rev().find(|r| !r.small).map(|r| r.bottom) else {
        return body;
    };
    // Under the middle of a T or an I a drop would make a cross of it, and under that of an O
    // a Q or a Y.
    // Signs and small words stay plain.
    let barred = |at: f64| {
        page.slots.iter().any(|slot| {
            let off = (slot.middle() - at).abs();
            "TIOUQ0".contains(slot.letter.base) && off < 0.3 * slot.width
                || slot.plain() && off < 0.5 * slot.width
        })
    };
    // Room for the shoulders of a drop: not on the side of a blade or past the last foot.
    let broad = |x: f64, y: f64, side: f64| {
        [-side, side].iter().all(|d| {
            undersides(&body, x + d)
                .iter()
                .any(|e| (e - y).abs() < 1.6 * side)
        })
    };
    let long = amount * grown(x) * H;
    let mut drops = Vec::new();
    let mut roots: Vec<Point> = Vec::new();
    let mut at = random.between(0.02, 0.10) * H;
    let mut beat = random.pick(&[0usize, 1, 2, 3, 4, 5]);
    while at < page.half * 1.02 {
        let length = LENGTHS[beat % LENGTHS.len()] * long * random.between(0.85, 1.15);
        let mut placed = false;
        for side in [-1.0, 1.0] {
            let x = side * at;
            if barred(x) {
                continue;
            }
            let edges = undersides(&body, x);
            if let Some(&y) = edges
                .last()
                .filter(|&&y| y > base - 0.14 * H && broad(x, y, 0.065 * H))
                .filter(|&&y| free(&roots, [x, y], APART))
            {
                let wide = if length > 0.25 * H { 0.15 } else { 0.11 };
                drops.push(drop([x, y - 0.07 * H], length + 0.1 * H, wide * H));
                roots.push([x, y]);
                placed = true;
            }
            // Short ones inside, from bars and bowls.
            for (k, w) in edges.windows(2).enumerate() {
                if (beat + k).is_multiple_of(3)
                    && w[1] - w[0] > 0.34 * H
                    && broad(x, w[0], 0.04 * H)
                    && free(&roots, [x, w[0]], APART_INSIDE)
                {
                    let inner = (0.16 * long).min(w[1] - w[0] - 0.14 * H);
                    drops.push(drop([x, w[0] - 0.06 * H], inner + 0.06 * H, 0.09 * H));
                    roots.push([x, w[0]]);
                }
            }
        }
        at += if placed {
            random.between(APART, 0.32)
        } else {
            0.05
        } * H;
        beat += usize::from(placed);
    }
    let mut pieces: Shape = drops.iter().map(|d| d.contour(0.0)).collect();
    pieces.extend(body);
    union(&pen::soften(&union(&pieces), 0.04 * H))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::layout::Row;

    fn bar(top: f64, bottom: f64) -> Vec<Point> {
        let half = 1.5 * H;
        vec![[-half, top], [half, top], [half, bottom], [-half, bottom]]
    }

    /// A page with one line of large words that stands on `base`.
    fn line(base: f64) -> Page {
        let row = Row {
            top: 0.0,
            bottom: base,
            small: false,
        };
        Page {
            slots: Vec::new(),
            rows: vec![row],
            half: 1.5 * H,
        }
    }

    /// Where the drops cross the height `y`, from left to right.
    fn crossed(shape: &Shape, y: f64) -> Vec<f64> {
        let step = 0.005 * H;
        let mut middles = Vec::new();
        let mut from = None;
        for i in -320..=320 {
            let x = f64::from(i) * step;
            match (contains(shape, [x, y]), from) {
                (true, None) => from = Some(x),
                (false, Some(start)) => {
                    middles.push((start + x) / 2.0);
                    from = None;
                }
                _ => {}
            }
        }
        middles
    }

    #[test]
    fn drops_side_by_side_leave_room_between_them() {
        for seed in 0..40 {
            // One bar at the foot of the line, and two far above it with room between them.
            for (bars, base, room) in [
                (vec![bar(0.0, 0.2 * H)], 0.2 * H, APART),
                (
                    vec![bar(0.0, 0.2 * H), bar(0.7 * H, 0.9 * H)],
                    2.0 * H,
                    APART_INSIDE,
                ),
            ] {
                let shape = hang(bars, &line(base), 1.0, 0.5, &mut Random::new(seed));
                let drops = crossed(&shape, 0.235 * H);
                for two in drops.windows(2) {
                    let apart = (two[1] - two[0]) / H;
                    assert!(apart > room - 0.02, "seed {seed}: {apart} of {room}");
                }
            }
        }
    }

    #[test]
    fn drops_hang_from_a_foot_and_from_a_bar() {
        // Without this the test above would pass with no drop at all.
        let count = |bars: Shape, base: f64| {
            (0..40)
                .map(|seed| {
                    let shape = hang(bars.clone(), &line(base), 1.0, 0.5, &mut Random::new(seed));
                    crossed(&shape, 0.235 * H).len()
                })
                .max()
        };
        assert!(count(vec![bar(0.0, 0.2 * H)], 0.2 * H) >= Some(6));
        let bars = vec![bar(0.0, 0.2 * H), bar(0.7 * H, 0.9 * H)];
        assert!(count(bars, 2.0 * H) >= Some(4));
    }

    #[test]
    fn a_drop_has_a_heavy_end_and_no_three_in_a_row_are_alike() {
        let limb = drop([0.0, 0.0], 250.0, 60.0);
        let at = |y: f64| limb.half[(y / 250.0 * (limb.half.len() - 1) as f64) as usize];
        assert!(at(220.0) > 1.5 * at(150.0), "{} {}", at(220.0), at(150.0));
        let n = LENGTHS.len();
        for i in 0..n {
            let three = [0, 1, 2].map(|k| LENGTHS[(i + k) % n]);
            let low = three.iter().copied().fold(f64::MAX, f64::min);
            let high = three.iter().copied().fold(0.0, f64::max);
            assert!(high > 2.0 * low, "{three:?}");
        }
    }
}
