//! A worn surface: specks in clusters and a few scratches cut out of the letters, and small bites
//! out of their edges, as on an old print.
//!
//! The wear never costs a letter anything. A speck or a scratch keeps [`RIM`] of ink to every
//! edge and to every other one, so that no stroke is parted, no hole opened and no loose piece
//! left. A bite takes about a fifth of a bar from one edge at most, only where the ink behind it
//! is thick.

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::geom::{Point, add, area, bounds, distance, dot, mul, normal, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, difference};

/// The least ink between a speck or a scratch and the next edge, in units of the logo.
const RIM: f64 = 5.0;

/// The most specks and bites of one logo, so that a long name stays quick to draw and small to
/// keep.
const MOST: f64 = 420.0;

/// The side of a cell of the grid that edges and cuts are looked up in.
const CELL: f64 = 40.0;

/// A piece of a line from one point to another, and how wide it is to each side.
type Piece = (Point, Point, f64);

/// Pieces of lines by the cells they are near.
#[derive(Default)]
struct Grid {
    cells: HashMap<(i32, i32), Vec<Piece>>,
}

fn cell(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

impl Grid {
    /// Adds the line from `a` to `b`, `thick` wide to each side.
    fn add(&mut self, a: Point, b: Point, thick: f64) {
        let (left, right) = (a[0].min(b[0]) - thick, a[0].max(b[0]) + thick);
        let (top, bottom) = (a[1].min(b[1]) - thick, a[1].max(b[1]) + thick);
        for x in cell(left)..=cell(right) {
            for y in cell(top)..=cell(bottom) {
                self.cells.entry((x, y)).or_default().push((a, b, thick));
            }
        }
    }

    /// Whether a line is nearer to `p` than `far`.
    fn near(&self, p: Point, far: f64) -> bool {
        let mut cells = (cell(p[0] - far)..=cell(p[0] + far))
            .flat_map(|x| (cell(p[1] - far)..=cell(p[1] + far)).map(move |y| (x, y)));
        cells.any(|at| {
            self.cells
                .get(&at)
                .is_some_and(|near| near.iter().any(|&(a, b, w)| to_line(p, a, b) < far + w))
        })
    }
}

/// How far `p` is from the line between `a` and `b`.
fn to_line(p: Point, a: Point, b: Point) -> f64 {
    let side = sub(b, a);
    let long = dot(side, side);
    let t = if long < 1e-12 {
        0.0
    } else {
        (dot(sub(p, a), side) / long).clamp(0.0, 1.0)
    };
    distance(p, add(a, mul(side, t)))
}

/// A crooked round piece about `radius` large around `at`.
fn speck(random: &mut Random, at: Point, radius: f64) -> Contour {
    let corners = random.pick(&[4, 5, 6]);
    let from = random.between(0.0, TAU);
    (0..corners)
        .map(|i| {
            let angle = from + TAU * f64::from(i) / f64::from(corners);
            let far = radius * random.between(0.7, 1.0);
            add(at, [far * libm::cos(angle), far * libm::sin(angle)])
        })
        .collect()
}

/// A thin sliver from `a` to `b`, `thick` wide in its middle.
fn sliver(a: Point, b: Point, thick: f64) -> Contour {
    let side = mul(normal(unit(sub(b, a))), thick / 2.0);
    let middle = add(a, mul(sub(b, a), 0.4));
    vec![a, add(middle, side), b, sub(middle, side)]
}

struct Wear<'a> {
    random: Random,
    shape: &'a Shape,
    edges: Grid,
    taken: Grid,
    cuts: Shape,
}

impl Wear<'_> {
    /// Whether a disc around `p` is ink with room to all that is near.
    fn free(&self, p: Point, radius: f64) -> bool {
        !self.edges.near(p, radius + RIM)
            && !self.taken.near(p, radius + RIM)
            && contains(self.shape, p)
    }

    /// A speck inside the letters.
    fn speck(&mut self, at: Point, radius: f64) {
        if self.free(at, radius) {
            let cut = speck(&mut self.random, at, radius);
            self.cuts.push(cut);
            self.taken.add(at, at, radius);
        }
    }

    /// A bite out of the edge next to `at`, a point of an outline, `radius` deep.
    fn bite(&mut self, a: Point, b: Point, radius: f64) {
        let t = self.random.between(0.1, 0.9);
        let at = add(a, mul(sub(b, a), t));
        let across = normal(unit(sub(b, a)));
        let inward = if contains(self.shape, add(at, mul(across, 1.0))) {
            across
        } else {
            mul(across, -1.0)
        };
        // Thick behind it: a point or a hair would be bitten off.
        let behind = add(at, mul(inward, 2.8 * radius));
        let thick = contains(self.shape, behind) && !self.edges.near(behind, 1.6 * radius);
        if thick && !self.taken.near(at, radius + RIM) {
            let cut = speck(&mut self.random, at, radius);
            self.cuts.push(cut);
            self.taken.add(at, at, radius);
        }
    }

    /// A scratch of up to `long` from `from`, where it runs through ink.
    fn scratch(&mut self, from: Point, way: Point, long: f64, thick: f64) {
        const STEP: f64 = 5.0;
        let mut start = None;
        let steps = (long / STEP) as usize;
        for i in 0..=steps + 1 {
            let at = add(from, mul(way, i as f64 * STEP));
            if i <= steps && self.free(at, thick / 2.0) {
                start.get_or_insert(at);
            } else if let Some(a) = start.take() {
                let b = sub(at, mul(way, STEP));
                if distance(a, b) >= 3.0 * STEP {
                    self.cuts.push(sliver(a, b, thick));
                    self.taken.add(a, b, thick / 2.0);
                }
            }
        }
    }
}

/// `shape` worn by `amount`, about 1 for a plain worn surface. `bar` is the width of the thinnest
/// strokes of the large letters, and `height` their height.
pub(super) fn worn(shape: Shape, amount: f64, bar: f64, height: f64, seed: u64) -> Shape {
    let Some([left, top, right, bottom]) = bounds(shape.iter().flatten()) else {
        return shape;
    };
    if amount <= 0.0 {
        return shape;
    }
    let mut edges = Grid::default();
    let outline: Vec<(Point, Point)> = shape
        .iter()
        .flat_map(|c| (0..c.len()).map(|i| (c[i], c[(i + 1) % c.len()])))
        .collect();
    for &(a, b) in &outline {
        edges.add(a, b, 0.0);
    }
    let mut wear = Wear {
        random: Random::new(seed ^ 0x776f_726e),
        shape: &shape,
        edges,
        taken: Grid::default(),
        cuts: Shape::new(),
    };
    let ink = libm::fabs(shape.iter().map(|c| area(c)).sum::<f64>());
    let letters = ink / (height * height);
    let count = (letters * 110.0 * amount).min(MOST) as usize;
    let (wide, high) = (right - left, bottom - top);
    // Where the print is worn most.
    let spots: Vec<(Point, f64)> = (0..(wide / height) as usize + 2)
        .map(|_| {
            let at = [
                wear.random.between(left, right),
                wear.random.between(top, bottom),
            ];
            (at, wear.random.between(0.15, 0.4) * height)
        })
        .collect();
    // Scratches first: they need long free ways.
    for _ in 0..(wide / height * 14.0 * amount) as usize + 4 {
        let from = [
            wear.random.between(left, right),
            wear.random.between(top, bottom),
        ];
        let angle = wear.random.between(-1.1, -0.3);
        let way = [libm::cos(angle), libm::sin(angle)];
        let long = wear.random.between(0.1, 0.5) * height;
        let thick = wear.random.between(4.0, 7.0);
        wear.scratch(from, way, long, thick);
    }
    let mut tried = 0;
    while wear.cuts.len() < count && tried < 6 * count {
        tried += 1;
        let at = if wear.random.between(0.0, 1.0) < 0.8 {
            let (centre, radius) = wear.random.pick(&spots);
            let by = |random: &mut Random| random.between(-1.0, 1.0) + random.between(-1.0, 1.0);
            add(
                centre,
                [
                    by(&mut wear.random) * radius,
                    by(&mut wear.random) * radius * 0.7,
                ],
            )
        } else {
            [
                wear.random.between(left, right.max(left + 1.0)),
                wear.random.between(top, top + high.max(1.0)),
            ]
        };
        // Most are small.
        let t = wear.random.between(0.0, 1.0);
        let radius = 3.5 + 11.0 * t * t * t;
        wear.speck(at, radius);
    }
    let bites = (count / 3).min(outline.len());
    for _ in 0..bites {
        let i = wear.random.between(0.0, outline.len() as f64) as usize;
        let (a, b) = outline[i.min(outline.len() - 1)];
        let radius = wear.random.between(0.6, 1.0) * bar * 0.21;
        wear.bite(a, b, radius);
    }
    let cuts = wear.cuts;
    difference(shape, &cuts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::union;

    /// Two letters' worth of ink: a bar, a ring and a thin stroke.
    fn shape() -> Shape {
        let square = |x: f64, y: f64, wide: f64, high: f64| {
            vec![[x, y], [x + wide, y], [x + wide, y + high], [x, y + high]]
        };
        let mut ring = square(200.0, 0.0, 250.0, 500.0);
        let mut hole = square(260.0, 50.0, 130.0, 400.0);
        hole.reverse();
        let thin = square(500.0, 0.0, 18.0, 500.0);
        let bar = std::mem::take(&mut ring);
        union(&vec![square(0.0, 0.0, 120.0, 500.0), bar, hole, thin])
    }

    fn counts(shape: &Shape) -> (usize, usize) {
        let outer = shape.iter().filter(|c| area(c) > 0.0).count();
        (outer, shape.len() - outer)
    }

    #[test]
    fn wear_takes_ink_but_no_piece_and_no_stroke() {
        let whole = shape();
        let (outer, holes) = counts(&whole);
        for seed in 0..40 {
            let worn = worn(whole.clone(), 2.0, 40.0, 500.0, seed);
            let ink = |s: &Shape| s.iter().map(|c| area(c)).sum::<f64>().abs();
            let left = ink(&worn) / ink(&whole);
            assert!(left < 0.995, "seed {seed}: nothing worn, {left}");
            assert!(left > 0.85, "seed {seed}: {left} left");
            let (worn_outer, worn_holes) = counts(&worn);
            assert_eq!(worn_outer, outer, "seed {seed}: parted or loose");
            assert!(worn_holes >= holes, "seed {seed}: a hole lost");
        }
    }

    #[test]
    fn specks_keep_a_rim_of_ink() {
        let whole = shape();
        let worn = worn(whole.clone(), 2.0, 40.0, 500.0, 3);
        // Every hole that the wear made is away from the outline that there was.
        let mut inner = 0;
        for contour in worn.iter().filter(|c| area(c) < 0.0) {
            let near = |p: Point| {
                whole.iter().any(|c| {
                    (0..c.len()).any(|i| to_line(p, c[i], c[(i + 1) % c.len()]) < RIM - 0.5)
                })
            };
            if area(contour).abs() < 1000.0 {
                inner += 1;
                assert!(!contour.iter().any(|&p| near(p)), "{contour:?}");
            }
        }
        assert!(inner > 5, "{inner}");
    }

    #[test]
    fn the_wear_of_a_seed_is_the_same_and_none_is_none() {
        let worn_by = |amount, seed| worn(shape(), amount, 40.0, 500.0, seed);
        assert_eq!(worn_by(1.0, 7), worn_by(1.0, 7));
        assert_ne!(worn_by(1.0, 7), worn_by(1.0, 8));
        assert_eq!(worn_by(0.0, 7), shape());
    }
}
