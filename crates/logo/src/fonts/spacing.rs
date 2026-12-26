//! Letters set by the room between them, as a sign painter does it, and not by the table of the
//! font: every pair has about the same area of ground between its letters.

use crate::geom::{area, bounds};
use crate::shape::{Contour, Shape};

use super::cast::moved;
use super::{H, frame};

/// How letters are set. All in units of the logo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Room {
    /// The mean room between two letters.
    pub air: f64,
    /// The least distance; letters with a negative one lie over each other.
    pub least: f64,
    /// More room between two words.
    pub space: f64,
}

/// The height of a band a letter is measured in.
const BAND: f64 = 0.05 * H;
const TOP: f64 = -1.5 * H;
const BANDS: usize = 42;
/// How far the ground reaches into a letter that is open or slants back.
const DEPTH: f64 = 0.15 * H;
/// How far a hole keeps from the letter beside it: the clear line around that letter, and enough
/// of a wall that the hole stays closed.
const HOLE: f64 = 0.11 * H;

/// How far shapes reach to one side in each band; nothing in a band without them.
struct Side([Option<f64>; BANDS]);

impl Side {
    /// The right side, or the left one with `way` -1. `axis` 1 looks down instead of right.
    fn of<'a>(
        contours: impl Iterator<Item = &'a Contour>,
        axis: usize,
        start: f64,
        way: f64,
    ) -> Side {
        let mut side = Side([None; BANDS]);
        for c in contours {
            for (i, &a) in c.iter().enumerate() {
                let b = c[(i + 1) % c.len()];
                let (low, high) = if a[1 - axis] <= b[1 - axis] {
                    (a, b)
                } else {
                    (b, a)
                };
                let band =
                    |v: f64| ((v - start) / BAND).floor().clamp(0.0, BANDS as f64 - 1.0) as usize;
                let along = high[1 - axis] - low[1 - axis];
                // Where the edge is at a height, or at its nearer end.
                let at = |v: f64| {
                    let t = ((v - low[1 - axis]) / along).clamp(0.0, 1.0);
                    low[axis] + (high[axis] - low[axis]) * t
                };
                let bands = side.0.iter_mut().enumerate();
                let bands = bands.take(band(high[1 - axis]) + 1);
                for (k, reach) in bands.skip(band(low[1 - axis])) {
                    let edge = start + k as f64 * BAND;
                    let ends = if along > 1e-9 {
                        [at(edge), at(edge + BAND)]
                    } else {
                        [a[axis], b[axis]]
                    };
                    let far = (ends[0] * way).max(ends[1] * way);
                    *reach = Some(reach.map_or(far, |v| v.max(far)));
                }
            }
        }
        side
    }

    fn farthest(&self) -> f64 {
        self.0.iter().flatten().fold(f64::MIN, |a, &b| a.max(b))
    }

    /// How far `next` has to move away for the two not to come nearer than touching.
    fn clash(&self, next: &Side) -> Option<f64> {
        let mut worst: Option<f64> = None;
        for (i, mine) in self.0.iter().enumerate() {
            let Some(mine) = mine else { continue };
            // The bands beside it too, or a corner would touch a slope.
            let beside = &next.0[i.saturating_sub(1)..(i + 2).min(BANDS)];
            for other in beside.iter().flatten() {
                let need = mine + other;
                worst = Some(worst.map_or(need, |w| w.max(need)));
            }
        }
        worst
    }

    /// How far `next` has to move for a mean room of nothing between the two.
    fn room(&self, next: &Side) -> f64 {
        let (mine, other) = (self.farthest(), next.farthest());
        let (mut sum, mut count) = (0.0, 0.0);
        for (a, b) in self.0.iter().zip(&next.0) {
            if a.is_some() || b.is_some() {
                sum += a.unwrap_or(f64::MIN).max(mine - DEPTH)
                    + b.unwrap_or(f64::MIN).max(other - DEPTH);
                count += 1.0;
            }
        }
        sum / f64::max(count, 1.0)
    }
}

fn holes(shape: &Shape) -> impl Iterator<Item = &Contour> {
    shape.iter().filter(|c| area(c) < 0.0)
}

/// The letters of a line in their places, the first at 0. Each word is a list of letters, which
/// stand on the line y = 0.
pub(super) fn row(words: Vec<Vec<Shape>>, room: &Room) -> Vec<Vec<Shape>> {
    let mut before: Option<(Side, Option<Side>, f64)> = None;
    let mut out = Vec::with_capacity(words.len());
    for word in words {
        let mut placed = Vec::with_capacity(word.len());
        for (i, letter) in word.into_iter().enumerate() {
            let left = Side::of(letter.iter(), 0, TOP, -1.0);
            let [l, _, r, _] = frame(&letter);
            let far = match &before {
                None => left.farthest(),
                Some((right, right_holes, wide)) => {
                    // A narrow letter would all but vanish under its neighbour.
                    let least = room.least.max(-0.2 * wide.min(r - l));
                    let mut far = right.room(&left) + room.air;
                    if let Some(clash) = right.clash(&left) {
                        far = far.max(clash + least);
                    }
                    if i == 0 {
                        far =
                            far.max(right.farthest() + left.farthest() - 2.0 * DEPTH) + room.space;
                    } else if room.least < 0.0 {
                        // Letters may lie over each other, but not over a hole.
                        let own = Side::of(holes(&letter), 0, TOP, -1.0);
                        let clash = [
                            right.clash(&own),
                            right_holes.as_ref().and_then(|h| h.clash(&left)),
                        ];
                        for clash in clash.into_iter().flatten() {
                            far = far.max(clash + HOLE);
                        }
                    }
                    far
                }
            };
            let letter = moved(&letter, [far, 0.0]);
            let right_holes = (room.least < 0.0).then(|| Side::of(holes(&letter), 0, TOP, 1.0));
            before = Some((Side::of(letter.iter(), 0, TOP, 1.0), right_holes, r - l));
            placed.push(letter);
        }
        out.push(placed);
    }
    out
}

/// How far `lower` has to move down so that `gap` is between it and `upper`, which are both seen
/// from the side in columns; a negative gap lets them lie over each other, but not over holes.
pub(super) fn below(upper: &Shape, lower: &Shape, gap: f64) -> f64 {
    let all = upper.iter().chain(lower).flatten();
    let [left, _, right, _] = bounds(all).unwrap_or_default();
    // Columns of any width: the shapes are squeezed into the bands.
    let squeeze = (BAND * BANDS as f64 / (right - left).max(1.0)).min(1.0);
    let narrow = |shape: &Shape| super::cast::mapped(shape, |p| [(p[0] - left) * squeeze, p[1]]);
    let (upper, lower) = (narrow(upper), narrow(lower));
    let (floor, roof) = (
        Side::of(upper.iter(), 1, 0.0, 1.0),
        Side::of(lower.iter(), 1, 0.0, -1.0),
    );
    let mut far = floor.clash(&roof).unwrap_or(0.0) + gap;
    if gap < 0.0 {
        let clash = [
            floor.clash(&Side::of(holes(&lower), 1, 0.0, -1.0)),
            Side::of(holes(&upper), 1, 0.0, 1.0).clash(&roof),
        ];
        for clash in clash.into_iter().flatten() {
            far = far.max(clash + HOLE);
        }
    }
    far
}
