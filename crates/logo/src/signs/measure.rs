//! How far a drawing is from a sign. Both are outlines, compared by place and direction under the
//! best shift, size, width and turn.
//!
//! 1. A sign is drawn with a pen of a few widths, and stretched a little both ways. Of these
//!    [`Pattern`]s only those about as heavy as the drawing are tried.
//! 2. A pattern is laid over the drawing in many places and sizes, and the best places are moved
//!    until nothing gets better. A point of one outline is as far from the other as the nearest
//!    point there that runs the same way with the ink on the same side; one that runs across
//!    counts as [`ACROSS`] farther. That tells a zigzag from round bowls through the same places.
//! 3. The distance is in heights of the sign, and has two parts. The larger one is the stroke of
//!    the sign that is met worst, so that a Y, which lacks the middle arm, is no life rune. The
//!    other, by [`EXTRA`], is what the drawing has besides, so that a sign with a thorn is found.

use std::f64::consts::TAU;

use crate::brush::{self, End, Node};
use crate::geom::{Point, area, bounds, distance};
use crate::metal::blade;
use crate::shape::{Contour, Shape, union};

/// Directions are told apart in so many steps of a full turn.
const WAYS: usize = 16;
/// What a right angle between two directions counts, in heights of the sign.
const ACROSS: f64 = 0.3;
/// No point counts as farther than this, or one thorn would hide a sign.
const CAP: f64 = 0.2;
/// How much an outline counts that is no part of the sign.
const EXTRA: f64 = 0.6;
/// How far around the sign other outlines are looked at.
const ROOM: f64 = 0.1;
/// The widths of the pens, in heights of the sign.
const WIDTHS: [f64; 6] = [0.05, 0.075, 0.11, 0.16, 0.23, 0.32];
/// Only patterns whose strokes are at most so many times as wide or as thin as those of a drawing
/// are tried on it.
const ALIKE: f64 = 1.32;
/// How much wider or narrower than it is described a sign may be.
pub(super) const STRETCH: &[f64] = &[0.84, 1.0, 1.19];
/// And how much more when it is moved to where it fits best.
const BROAD: [f64; 2] = [0.9, 1.1];
/// How high a sign is against the drawing where a comparison starts.
const SIZES: [f64; 2] = [1.0, 0.8];
/// The most a sign may be turned: about 11 degrees.
const TURN: f64 = 0.2;
/// Cells of a grid for the height of a sign, and for the longer side of a drawing, or for twice
/// the height of a wide one.
const FINE: f64 = 40.0;
const CELLS: f64 = 64.0;

/// Lines of a sign, each a stroke that has to be there. y goes down.
#[derive(Debug, Clone)]
pub(super) struct Sign {
    pub name: &'static str,
    pub strokes: Vec<Vec<Point>>,
    /// The widest pen it can be drawn with. With a wider one the holes of a sun close, and it is a
    /// disc.
    pub widest: f64,
    /// How much wider or narrower than described it is still the sign.
    pub stretch: &'static [f64],
}

impl Sign {
    pub(super) fn mapped(&self, map: impl Fn(Point) -> Point) -> Sign {
        let strokes = self.strokes.iter();
        Sign {
            strokes: strokes
                .map(|s| s.iter().map(|&p| map(p)).collect())
                .collect(),
            ..*self
        }
    }

    /// Drawn with a pen, 500 units to its own unit.
    pub(super) fn drawn(&self, pen: Pen, width: f64) -> Shape {
        let mut pieces = Shape::new();
        for stroke in &self.strokes {
            let points: Vec<Point> = stroke.iter().map(|p| p.map(|v| 500.0 * v)).collect();
            let (hard, end) = match pen {
                Pen::Flat => (true, End::Flat),
                Pen::Round => (false, End::Round),
                Pen::Blade => {
                    pieces.push(blade(&points, 500.0 * width));
                    continue;
                }
            };
            let nodes: Vec<Node> = points.iter().map(|&at| Node { at, hard }).collect();
            brush::stroke(&mut pieces, &nodes, false, 500.0 * width, end);
        }
        union(&pieces)
    }
}

/// The pens of the crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Pen {
    /// One width, with square ends and sharp corners.
    Flat,
    /// One width, with round ends and corners.
    Round,
    /// That of the metal looks, pointed at both ends of a stroke.
    Blade,
}

impl Pen {
    pub(super) const ALL: [Pen; 3] = [Pen::Flat, Pen::Round, Pen::Blade];
}

/// About how wide the strokes of a shape are: a long thin stroke has twice its length around it.
fn heaviness(shape: &Shape) -> f64 {
    let around = |c: &Contour| -> f64 {
        let n = c.len();
        (0..n).map(|i| distance(c[i], c[(i + 1) % n])).sum()
    };
    let ink: f64 = shape.iter().map(|c| area(c)).sum();
    2.0 * ink.abs() / shape.iter().map(around).sum::<f64>()
}

/// A point of an outline and its direction in steps from 0, with the ink always on the same side.
type Edge = (Point, f32);

/// The outline of `shape` as points about `step` apart. What is rougher than `rough` is smoothed.
fn edges(shape: &Shape, step: f64, rough: f64) -> Vec<Edge> {
    let mut out = Vec::new();
    for contour in shape {
        let mut points = contour.clone();
        points.push(points[0]);
        // Halved at the point farthest from the start, since a ring has no two ends.
        let far = (0..points.len())
            .max_by(|&i, &j| {
                distance(points[0], points[i]).total_cmp(&distance(points[0], points[j]))
            })
            .unwrap_or(0);
        let mut kept = vec![points[0]];
        simple(&points[..=far], rough, &mut kept);
        simple(&points[far..], rough, &mut kept);
        for w in kept.windows(2) {
            let (a, b) = (w[0], w[1]);
            let long = distance(a, b);
            if long < 1e-9 {
                continue;
            }
            let way = steps((b[1] - a[1]).atan2(b[0] - a[0]).rem_euclid(TAU));
            let count = (long / step).round().max(1.0) as usize;
            out.extend((0..count).map(|i| {
                let t = (i as f64 + 0.5) / count as f64;
                ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], way)
            }));
        }
    }
    out
}

/// Adds the points that a line through `points` needs to be off by no more than `rough`, but the
/// first (Douglas and Peucker).
fn simple(points: &[Point], rough: f64, out: &mut Vec<Point>) {
    let (a, b) = (points[0], points[points.len() - 1]);
    let long = distance(a, b);
    let off = |p: Point| {
        if long < 1e-9 {
            distance(a, p)
        } else {
            ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / long
        }
    };
    let worst = (1..points.len().max(1) - 1)
        .map(|i| (off(points[i]), i))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match worst {
        Some((far, i)) if far > rough => {
            simple(&points[..=i], rough, out);
            simple(&points[i..], rough, out);
        }
        _ => out.push(b),
    }
}

/// For each place and direction, how far the nearest edge is that runs that way.
struct Field {
    wide: usize,
    high: usize,
    /// Where its corner is, and how many cells there are to a unit.
    corner: Point,
    scale: f64,
    /// In units, never more than the cap; by direction, line and column.
    far: Vec<f32>,
}

impl Field {
    /// The field of `edges`, for signs about `tall` units high.
    fn of(edges: &[Edge], frame: [f64; 4], room: f64, scale: f64, tall: f64) -> Field {
        let [left, top, right, bottom] = frame;
        let side = |long: f64| ((long + 2.0 * room) * scale).ceil() as usize + 1;
        let (wide, high) = (side(right - left), side(bottom - top));
        let corner = [left - room, top - room];
        let cells = wide * high;
        let mut far = vec![f32::MAX; WAYS * cells];
        for &(p, way) in edges {
            let x = ((p[0] - corner[0]) * scale) as usize;
            let y = ((p[1] - corner[1]) * scale) as usize;
            far[step_of(way) * cells + y.min(high - 1) * wide + x.min(wide - 1)] = 0.0;
        }
        for layer in far.chunks_mut(cells) {
            spread(layer, wide, high);
        }
        // From direction to direction round and round, until nothing gets nearer.
        let turn = (ACROSS * tall * scale * 4.0 / WAYS as f64) as f32;
        for k in 0..2 * WAYS {
            for i in 0..cells {
                let there = far[(k + WAYS - 1) % WAYS * cells + i] + turn;
                let here = &mut far[k % WAYS * cells + i];
                *here = here.min(there);
            }
        }
        for k in (0..2 * WAYS).rev() {
            for i in 0..cells {
                let there = far[(k + 1) % WAYS * cells + i] + turn;
                let here = &mut far[k % WAYS * cells + i];
                *here = here.min(there);
            }
        }
        let cap = (CAP * tall) as f32;
        for v in &mut far {
            *v = (*v / scale as f32).min(cap);
        }
        Field {
            wide,
            high,
            corner,
            scale,
            far,
        }
    }

    fn at(&self, p: Point, way: usize) -> Option<f64> {
        let x = (p[0] - self.corner[0]) * self.scale;
        let y = (p[1] - self.corner[1]) * self.scale;
        if x < 0.0 || y < 0.0 || x >= self.wide as f64 || y >= self.high as f64 {
            return None;
        }
        let at = (way * self.high + y as usize) * self.wide + x as usize;
        Some(f64::from(self.far[at]))
    }
}

/// The number of a direction that is given in steps, not less than one turn below 0.
fn step_of(way: f32) -> usize {
    (way + WAYS as f32 + 0.5) as usize % WAYS
}

/// An angle in steps.
fn steps(angle: f64) -> f32 {
    (angle / TAU * WAYS as f64) as f32
}

/// From cells at 0 outwards: every cell gets its way to the nearest of them, in cells.
fn spread(layer: &mut [f32], wide: usize, high: usize) {
    const SLANT: f32 = 1.4;
    for y in 0..high {
        for x in 0..wide {
            let at = y * wide + x;
            let mut best = layer[at];
            if x > 0 {
                best = best.min(layer[at - 1] + 1.0);
            }
            if y > 0 {
                best = best.min(layer[at - wide] + 1.0);
                if x > 0 {
                    best = best.min(layer[at - wide - 1] + SLANT);
                }
                if x + 1 < wide {
                    best = best.min(layer[at - wide + 1] + SLANT);
                }
            }
            layer[at] = best;
        }
    }
    for y in (0..high).rev() {
        for x in (0..wide).rev() {
            let at = y * wide + x;
            let mut best = layer[at];
            if x + 1 < wide {
                best = best.min(layer[at + 1] + 1.0);
            }
            if y + 1 < high {
                best = best.min(layer[at + wide] + 1.0);
                if x + 1 < wide {
                    best = best.min(layer[at + wide + 1] + SLANT);
                }
                if x > 0 {
                    best = best.min(layer[at + wide - 1] + SLANT);
                }
            }
            layer[at] = best;
        }
    }
}

/// A sign drawn with one pen and stretched, one unit high around 0.
pub(super) struct Pattern {
    /// The number of the sign in its list.
    pub sign: usize,
    /// How wide its strokes are.
    weight: f64,
    wide: f64,
    /// The points of its outline, by the stroke they belong to.
    strokes: Vec<Vec<Edge>>,
    field: Field,
}

/// The patterns of all `signs`.
pub(super) fn patterns(signs: &[Sign]) -> Vec<Pattern> {
    let mut out = Vec::new();
    for (number, sign) in signs.iter().enumerate() {
        for pen in Pen::ALL {
            for width in WIDTHS.into_iter().filter(|&w| w <= sign.widest) {
                for &stretch in sign.stretch {
                    out.push(Pattern::of(number, sign, (pen, width), stretch));
                }
            }
        }
    }
    out
}

impl Pattern {
    fn of(number: usize, sign: &Sign, (pen, width): (Pen, f64), stretch: f64) -> Pattern {
        let sign = sign.mapped(|[x, y]| [x * stretch, y]);
        let shape = sign.drawn(pen, width);
        let [l, t, r, b] = bounds(shape.iter().flatten()).expect("a sign has points");
        let tall = b - t;
        let place = |[x, y]: Point| [(x - (l + r) / 2.0) / tall, (y - (t + b) / 2.0) / tall];
        let shape: Shape = shape
            .iter()
            .map(|c| c.iter().map(|&p| place(p)).collect())
            .collect();
        let lines = sign.mapped(|p| place(p.map(|v| 500.0 * v))).strokes;
        let edges = edges(&shape, 0.035, 0.004);
        let mut strokes = vec![Vec::new(); lines.len()];
        for &edge in &edges {
            let near = |line: &Vec<Point>| {
                let pieces = line.windows(2).map(|w| to_piece(edge.0, w[0], w[1]));
                pieces.fold(f64::MAX, f64::min)
            };
            let nearest =
                (0..lines.len()).min_by(|&i, &j| near(&lines[i]).total_cmp(&near(&lines[j])));
            strokes[nearest.expect("a sign has strokes")].push(edge);
        }
        // A heavy pen can bury a short stroke in the others.
        strokes.retain(|s| s.len() > 2);
        let wide = (r - l) / tall;
        let frame = [-wide / 2.0, -0.5, wide / 2.0, 0.5];
        Pattern {
            sign: number,
            weight: heaviness(&shape),
            wide,
            strokes,
            field: Field::of(&edges, frame, 0.3, FINE, 1.0),
        }
    }
}

/// How far `p` is from the line between `a` and `b`.
fn to_piece(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-12);
    let t = t.clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Where a pattern lies on a drawing.
#[derive(Clone, Copy)]
struct Place {
    middle: Point,
    tall: f64,
    /// Its width against that of the pattern.
    broad: f64,
    turn: f64,
}

/// How far a pattern is in the place where a comparison starts, or nothing within reach.
type Start<'a> = (f64, Option<(&'a Pattern, Place)>);

/// The outline of a drawing.
pub(super) struct Drawing {
    edges: Vec<Edge>,
    field: Field,
    frame: [f64; 4],
    /// How wide its strokes are, in its height.
    weight: f64,
}

impl Drawing {
    pub(super) fn of(shape: &Shape) -> Option<Drawing> {
        let frame = bounds(shape.iter().flatten())?;
        let [left, top, right, bottom] = frame;
        let (wide, high) = (right - left, bottom - top);
        let long = wide.max(high);
        let edges = edges(
            shape,
            0.022 * high.min(1.6 * wide),
            0.008 * high.min(1.6 * wide),
        );
        Some(Drawing {
            field: Field::of(
                &edges,
                frame,
                0.1 * long,
                CELLS / long.min(2.0 * high),
                0.85 * high,
            ),
            edges,
            frame,
            weight: heaviness(shape) / high,
        })
    }

    /// How far `pattern` is from this drawing where it lies now; every `skip`th point is asked.
    /// Once it is no better than `best`, any number above that will do.
    fn off(&self, pattern: &Pattern, place: &Place, skip: usize, best: f64) -> f64 {
        let (sin, cos) = place.turn.sin_cos();
        let &Place {
            middle: [x, y],
            tall,
            broad,
            turn,
        } = place;
        let turn = steps(turn);
        let mut worst = 0.0f64;
        for stroke in &pattern.strokes {
            let (mut sum, mut count) = (0.0, 0);
            for &(p, way) in stroke.iter().step_by(skip) {
                let (u, v) = (p[0] * broad * tall, p[1] * tall);
                let at = [x + u * cos - v * sin, y + u * sin + v * cos];
                let far = self.field.at(at, step_of(way + turn));
                sum += far.map_or(CAP, |far| (far / tall).min(CAP));
                count += 1;
            }
            worst = worst.max(sum / f64::from(count));
            if worst >= best {
                return worst;
            }
        }
        let (mut sum, mut count) = (0.0, 0);
        let room = [pattern.wide / 2.0 + ROOM, 0.5 + ROOM];
        for &(p, way) in self.edges.iter().step_by(skip) {
            let (u, v) = ((p[0] - x) / tall, (p[1] - y) / tall);
            let (u, v) = ((u * cos + v * sin) / broad, v * cos - u * sin);
            if u.abs() > room[0] || v.abs() > room[1] {
                continue;
            }
            sum += pattern.field.at([u, v], step_of(way - turn)).unwrap_or(CAP);
            count += 1;
        }
        worst + EXTRA * sum / f64::from(count.max(1))
    }

    /// The distance of the nearest of `patterns`, for each of the `count` signs. A sign is at least
    /// `least` of the drawing's height high. A place that starts no nearer than `from` is left out,
    /// which saves nearly all of the time: a sign without any other is `from` away, or farther.
    pub(super) fn distances(
        &self,
        patterns: &[Pattern],
        count: usize,
        least: f64,
        from: f64,
    ) -> Vec<f64> {
        let [left, top, right, bottom] = self.frame;
        let (wide, high) = (right - left, bottom - top);
        // For each sign the three places it is nearest from, the nearest first.
        let mut starts: Vec<[Start; 3]> = vec![[(from, None); 3]; count];
        for pattern in patterns {
            let best = &mut starts[pattern.sign];
            for size in SIZES.into_iter().filter(|&size| size >= least) {
                let ratio = self.weight / size / pattern.weight;
                if !(1.0 / ALIKE..=ALIKE).contains(&ratio) {
                    continue;
                }
                let tall = size * high;
                let spare = wide - pattern.wide * tall;
                // Not far wider than the drawing.
                if spare < -0.35 * wide {
                    continue;
                }
                let steps = (spare / (0.2 * tall)).ceil().clamp(1.0, 12.0);
                let down: &[f64] = if size == 1.0 {
                    &[0.0]
                } else {
                    &[0.0, 0.5, 1.0]
                };
                for i in 0..=steps as usize {
                    for y in down {
                        let x = (left + right) / 2.0 + spare * (i as f64 / steps - 0.5);
                        let y = top + tall / 2.0 + (high - tall) * y;
                        let place = Place {
                            middle: [x, y],
                            tall,
                            broad: 1.0,
                            turn: 0.0,
                        };
                        let off = self.off(pattern, &place, 4, best[2].0);
                        if off < best[2].0 {
                            best[2] = (off, Some((pattern, place)));
                            best.sort_by(|a, b| a.0.total_cmp(&b.0));
                        }
                    }
                }
            }
        }
        let nearest = |best: [Start; 3]| {
            let starts = best.into_iter().filter_map(|(_, start)| start);
            let settled = starts.map(|(pattern, place)| self.settled(pattern, place, least * high));
            settled.fold(from, f64::min)
        };
        starts.into_iter().map(nearest).collect()
    }

    /// The distance of a pattern after it was moved to where it fits best near `place`.
    fn settled(&self, pattern: &Pattern, mut place: Place, least: f64) -> f64 {
        let mut now = self.off(pattern, &place, 1, f64::MAX);
        let mut step = 0.06;
        while step > 0.012 {
            let mut moved = false;
            for k in 0..5 {
                for by in [-step, step] {
                    let mut to = place;
                    match k {
                        0 => to.middle[0] += by * to.tall,
                        1 => to.middle[1] += by * to.tall,
                        2 => to.tall *= 1.0 + by,
                        3 => to.broad = (to.broad + by).clamp(BROAD[0], BROAD[1]),
                        _ => to.turn = (to.turn + by).clamp(-TURN, TURN),
                    }
                    if to.tall < least {
                        continue;
                    }
                    let there = self.off(pattern, &to, 1, now);
                    if there < now {
                        (now, place, moved) = (there, to, true);
                    }
                }
            }
            if !moved {
                step /= 2.0;
            }
        }
        now
    }
}
