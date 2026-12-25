//! The root looks: what grows from the knots without being a stroke of a letter, the roots
//! under the word and the boughs over it. All of it is made for the right half and mirrored.
//!
//! In the looks of a tree nothing crosses anything: a root or bough stops short of what is in
//! its way, so that roots of feet that stand close never close to a ring. The roots of Deep
//! roots knit, holes and all. Nowhere do two start or end close beside each other: side roots
//! at even small steps would stand like a comb, and twigs that meet make a dark clot.

use std::collections::BTreeMap;

use crate::geom::{Point, add, distance, mul, rotate, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, parts, union, without_specks};

use super::H;
use super::growth::{Knot, Lines, STEP};
use super::layout::Page;
use super::look::{Build, Look, Net};
use super::pen::{self, Limb, along, lerp, relaxed, smooth, through};

/// The least room between the starts of two side roots or twigs, and between their tips.
const STARTS: f64 = 0.08 * H;
const TIPS: f64 = 0.065 * H;
/// The room a root or bough keeps to everything else in the looks of a tree.
const CLEAR: f64 = 0.025 * H;
/// How far a root or bough is from its knot, or from the one it springs from, before it has to
/// keep clear.
const ROOTED: f64 = 0.24 * H;
/// Shorter than this a root or bough that was stopped is left out.
const SHORT: f64 = 0.075 * H;
const CELL: f64 = 0.1 * H;

/// Moves the points of the large letters a little, or the roots have machined letters over them.
pub(crate) fn crook(page: &Page, lines: &mut Lines, random: &mut Random) {
    for (slot, strokes) in page.slots.iter().zip(lines) {
        if slot.small {
            continue;
        }
        for p in strokes.iter_mut().flatten() {
            p[0] += random.between(-0.5, 0.5) * 0.02 * H;
            p[1] += random.between(-0.5, 0.5) * 0.02 * H;
        }
    }
}

/// A point of what has been drawn: where, half its width, and whom it belongs to.
type Ink = (Point, f64, usize);

/// What has been grown so far, and where the letters are, to keep off them.
#[derive(Debug, Default, Clone)]
pub(crate) struct Field {
    /// Points with their half width and whom they belong to, by the cell they are in. The
    /// letters are 0, folded onto the right half.
    cells: BTreeMap<(i32, i32), Vec<Ink>>,
    starts: Vec<Point>,
    tips: Vec<Point>,
    owners: usize,
    /// Whether what grows stops short of what is in its way.
    stops: bool,
    pub limbs: Vec<Limb>,
}

fn cell(p: Point) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

impl Field {
    pub(crate) fn new(letters: &Shape, stops: bool) -> Self {
        let mut field = Field {
            stops,
            ..Field::default()
        };
        if stops {
            for c in letters {
                for (i, &a) in c.iter().enumerate() {
                    let b = c[(i + 1) % c.len()];
                    let n = (distance(a, b) / (0.03 * H)).ceil().max(1.0) as usize;
                    for k in 0..n {
                        let p = add(a, mul(sub(b, a), k as f64 / n as f64));
                        field.put([libm::fabs(p[0]), p[1]], 0.0, 0);
                    }
                }
            }
        }
        field
    }

    fn put(&mut self, p: Point, half: f64, owner: usize) {
        self.cells
            .entry(cell(p))
            .or_default()
            .push((p, half, owner));
    }

    /// Whether ink `half` wide at `p` comes too near to anything but the letters, if `rooted`,
    /// and its `parent`.
    fn near(&self, p: Point, half: f64, parent: usize, rooted: bool) -> bool {
        let (x, y) = cell(p);
        // No root or bough is wider than a cell on either side.
        (x - 2..=x + 2).any(|i| {
            (y - 2..=y + 2).any(|j| {
                self.cells.get(&(i, j)).is_some_and(|points| {
                    points.iter().any(|&(q, other, owner)| {
                        // Off its parent too, once it has left it, or the two close a loop.
                        (owner != parent || !rooted)
                            && !(rooted && owner == 0)
                            && distance(p, q) < half + other + CLEAR
                    })
                })
            })
        })
    }

    /// Takes a limb that leaves `parent` (0 a letter): all of it, or what is left of it before
    /// it would come too near to something, or nothing. A twig starts and ends clear of
    /// others. The number of what was taken.
    pub(crate) fn take(&mut self, mut limb: Limb, parent: usize, twig: bool) -> Option<usize> {
        let l = along(&limb.line);
        let total = l[l.len() - 1];
        if self.stops {
            let stop = (0..limb.line.len()).find(|&i| {
                let (p, half) = (limb.line[i], limb.half[i]);
                l[i] > 0.1 * H
                    && (p[0] < half + CLEAR
                        || l[i] > ROOTED && self.near(p, half, parent, false)
                        // Near its root it keeps off the others, not off what it springs from.
                        || l[i] <= ROOTED && self.near(p, half, parent, true))
            });
            if let Some(stop) = stop {
                if l[stop] < SHORT {
                    return None;
                }
                limb.line.truncate(stop);
                limb.half.truncate(stop);
                // It runs out to a point where it stops.
                let end = l[stop - 1];
                for (half, &d) in limb.half.iter_mut().zip(&l) {
                    *half *= libm::sqrt(((end - d) / end.min(0.25 * H)).clamp(0.0, 1.0));
                }
            }
        }
        let (start, tip) = (limb.line[0], limb.line[limb.line.len() - 1]);
        if twig {
            let close =
                |all: &[Point], p: Point, room: f64| all.iter().any(|&q| distance(p, q) < room);
            if total < SHORT || close(&self.starts, start, STARTS) || close(&self.tips, tip, TIPS) {
                return None;
            }
        }
        self.starts.push(start);
        self.tips.push(tip);
        self.owners += 1;
        for (&p, &half) in limb.line.iter().zip(&limb.half) {
            self.put(p, half, self.owners);
        }
        self.limbs.push(limb);
        Some(self.owners)
    }
}

/// A line that is `width` wide at its start and runs out into a point.
fn tapered(line: Vec<Point>, width: f64, fine: f64) -> Limb {
    let l = along(&line);
    let total = l[l.len() - 1];
    let half = l
        .iter()
        .map(|&d| width / 2.0 * libm::pow((1.0 - d / total).max(0.0), fine))
        .collect();
    Limb { line, half }
}

/// A bough that turns a little at every knee, `long` in all, and its side twigs.
struct Bough {
    from: Point,
    way: Point,
    long: f64,
    width: f64,
    forks: usize,
    pull: Point,
}

fn bough(b: &Bough, parent: usize, random: &mut Random, field: &mut Field) {
    let knees = 4;
    let piece = b.long / f64::from(knees);
    let mut way = unit(b.way);
    let mut at = b.from;
    let mut points = vec![at];
    let mut forks = Vec::new();
    let mut side = random.pick(&[-1.0, 1.0]);
    for k in 0..knees {
        way = unit(add(
            rotate(way, side * random.between(0.12, 0.42)),
            mul(b.pull, 0.22),
        ));
        side = -side;
        at = add(at, mul(way, piece * random.between(0.8, 1.2)));
        points.push(at);
        let left = 1.0 - f64::from(k + 1) / f64::from(knees);
        if b.forks > 0 && k + 1 < knees && (k > 0 || b.forks > 1) {
            // A side twig leaves where the bough bends, on the outside of the bend.
            forks.push(Bough {
                from: at,
                way: rotate(way, -side * random.between(0.55, 0.95)),
                long: b.long * lerp(0.35, 0.62, left) * random.between(0.8, 1.15),
                width: b.width * lerp(0.45, 0.8, left),
                forks: b.forks - 1,
                pull: b.pull,
            });
        }
    }
    let line = relaxed(&through(&points, STEP), 2);
    // A short bough forks once, cleanly.
    if b.long < 0.5 * H {
        forks.truncate(1);
    }
    if let Some(own) = field.take(tapered(line, b.width, 0.75), parent, parent > 0) {
        for fork in &forks {
            bough(fork, own, random, field);
        }
    }
}

/// A root: thick where it leaves, winding a little, thin at its far end, with side roots along
/// it. Angles are from straight down, outwards above 0.
#[derive(Clone, Copy)]
struct Root {
    from: Point,
    angle: f64,
    /// The angle it bends to.
    turn: f64,
    long: f64,
    width: f64,
    /// How far it winds, in radians.
    wind: f64,
    sides: usize,
    forks: usize,
}

fn root(r: &Root, parent: usize, random: &mut Random, field: &mut Field) {
    let knees = 9;
    let start = random.between(0.0, std::f64::consts::TAU);
    let turns = random.between(0.9, 1.3) * std::f64::consts::TAU;
    let mut points = vec![r.from];
    let mut angles = vec![r.angle];
    let mut last = r.from;
    for k in 0..knees {
        let t = (f64::from(k) + 0.5) / f64::from(knees);
        let a = lerp(r.angle, r.turn, t * (2.0 - t))
            + r.wind * libm::sqrt(t) * libm::sin(start + turns * t);
        last = add(
            last,
            mul([libm::sin(a), libm::cos(a)], r.long / f64::from(knees)),
        );
        points.push(last);
        angles.push(a);
    }
    let line = relaxed(&through(&points, STEP), 3);
    let limb = tapered(line, r.width, 0.9);
    let l = along(&limb.line);
    let total = l[l.len() - 1];
    let Some(own) = field.take(limb.clone(), parent, parent > 0) else {
        return;
    };
    // What is left of it, if it was stopped.
    let kept = field.limbs.last().map_or(0, |l| l.line.len());
    let mut side = random.pick(&[-1.0, 1.0]);
    for i in 0..r.sides {
        // Uneven steps, the sides by turns, so that never two leave at one place.
        let t = lerp(
            0.16,
            0.80,
            (i as f64 + random.between(0.1, 0.8)) / r.sides as f64,
        );
        let k = l
            .partition_point(|&d| d < t * total)
            .clamp(1, limb.line.len() - 2);
        let on = angles[((t * f64::from(knees)) as usize + 1).min(knees as usize)];
        let next = Root {
            from: limb.line[k],
            angle: on + side * random.between(0.5, 0.8),
            turn: on * 0.6 + side * random.between(0.0, 0.35),
            long: ((1.0 - t) * r.long * random.between(0.6, 0.95)).max(0.14 * H),
            width: 2.7 * limb.half[k],
            wind: r.wind,
            sides: usize::from(r.forks > 0),
            forks: r.forks.saturating_sub(1),
        };
        if k + 2 < kept {
            root(&next, own, random, field);
        }
        side = -side;
    }
}

/// What the roots and boughs of one logo grow from.
pub(crate) struct Ground<'a> {
    pub page: &'a Page,
    pub look: &'a Look,
    pub build: &'a Build,
    pub knots: &'a [Knot],
    pub holes: &'a Shape,
    pub x: f64,
}

impl Ground<'_> {
    /// `body` with its torn edge, the roots and the boughs.
    pub(crate) fn grow(&self, body: Shape, seed: u64, random: &mut Random) -> Shape {
        let body = if self.look.ragged > 0.0 {
            union(&pen::ragged(
                &body,
                self.look.ragged * H,
                0.021 * H,
                0.3 * H,
                seed,
            ))
        } else {
            body
        };
        let mut letters = body.clone();
        letters.extend(self.holes.iter().cloned());
        let net = self.look.net;
        // What grows on one side only keeps off the mirrored growth and off its own side,
        // each side in a field of its own.
        let mut mirrored = Field::new(&letters, net != Net::Deep);
        let grow = |i: usize, knot: &Knot, random: &mut Random, field: &mut Field| {
            if knot.up {
                self.crown(knot, i, random, field);
            } else if net == Net::Deep {
                self.deep(knot, i, random, field);
            } else {
                self.stand(knot, i, random, field);
            }
        };
        for (i, knot) in self.knots.iter().enumerate() {
            if knot.side.is_none() {
                grow(i, knot, random, &mut mirrored);
            }
        }
        let mut sides = [(-1.0, mirrored.clone()), (1.0, mirrored.clone())];
        for (i, knot) in self.knots.iter().enumerate() {
            if let Some(side) = knot.side {
                grow(i, knot, random, &mut sides[usize::from(side > 0.0)].1);
            }
        }
        // A limb on the left grows as one on the right, turned over.
        let turned = |limb: &Limb, side: f64| -> Contour {
            let mut contour = limb.contour(0.0);
            if side < 0.0 {
                contour.iter_mut().for_each(|p| p[0] = -p[0]);
                contour.reverse();
            }
            contour
        };
        let mut ink: Shape = Vec::new();
        for limb in &mirrored.limbs {
            ink.push(turned(limb, -1.0));
            ink.push(turned(limb, 1.0));
        }
        for (side, field) in &sides {
            let own = &field.limbs[mirrored.limbs.len()..];
            ink.extend(own.iter().map(|limb| turned(limb, *side)));
        }
        for knot in self.knots {
            for &from in &knot.ties {
                ink.push(self.tie(knot, from).contour(0.0));
            }
        }
        // A round joint where the stroke goes over into its root.
        for knot in self.knots {
            let half = net.stem(knot.up) * H / 2.0;
            for side in [-1.0, 1.0] {
                if knot.side.is_none_or(|s| s == side) {
                    ink.push(disc([side * knot.at[0], knot.at[1]], 0.9 * half));
                }
            }
        }
        let grown = union(&ink);
        let grown = crate::shape::difference(grown, self.holes);
        let mut all = grown;
        all.extend(body.iter().cloned());
        let all = union(&all);
        let all = without_specks(all, 0.0006 * H * H);
        let all = union(&pen::soften(
            &all,
            if net == Net::Deep { 0.035 } else { 0.05 } * H,
        ));
        // Nothing floats free: every part holds some of a letter.
        let anchors: Vec<Point> = body
            .iter()
            .filter(|c| crate::geom::area(c) > 0.0)
            .filter_map(|c| c.first().copied())
            .collect();
        parts(&all)
            .into_iter()
            .filter(|part| {
                anchors.iter().any(|&p| {
                    contains(part, p) || part[0].iter().any(|&q| distance(p, q) < 0.05 * H)
                })
            })
            .flatten()
            .collect()
    }

    /// How much is grown at this place of the slider, from a little to all.
    fn grown(&self) -> f64 {
        lerp(0.0, 0.7, smooth(self.x, 0.0, 0.5)) + 0.85 * smooth(self.x, 0.45, 1.0)
    }

    /// From the ink of a letter to a knot that no stroke reaches, on the side of `from`.
    fn tie(&self, knot: &Knot, from: Point) -> Limb {
        let stem = self.look.net.stem(knot.up) * H;
        let to = [knot.at[0] * from[0].signum(), knot.at[1]];
        // Aslant all the way: straight across and then down would be a hook.
        let turn = [lerp(from[0], to[0], 0.65), lerp(from[1], to[1], 0.35)];
        let line = through(&[from, turn, to], STEP);
        let n = line.len();
        let half = (0..n)
            .map(|i| stem * lerp(0.35, 0.5, smooth(i as f64 / (n - 1) as f64, 0.0, 0.4)))
            .collect();
        Limb { line, half }
    }

    /// Whether there are so many knots along the bottom that each must grow less, or a long
    /// name is a thicket.
    fn crowded(&self) -> bool {
        self.knots.iter().filter(|k| !k.up).count() > 7
    }

    /// The side roots that come on top towards the end of the slider.
    fn more(&self) -> usize {
        if self.crowded() {
            0
        } else {
            usize::from(self.x > 0.6) + usize::from(self.x > 0.85)
        }
    }

    /// The roots of a tree under a knot: a long one that runs outwards and a short one that
    /// goes down.
    fn stand(&self, knot: &Knot, i: usize, random: &mut Random, field: &mut Field) {
        let u = (knot.at[0] / self.page.half).min(1.0);
        let long = lerp(0.95, 1.25, u)
            * lerp(0.35, 1.0, self.grown())
            * self.build.reach[1].clamp(0.7, 1.35)
            * H;
        let main = Root {
            from: knot.at,
            angle: 0.15 + 0.35 * u + 0.6 * self.build.lean,
            turn: 0.55 + 0.75 * u + self.build.lean,
            long,
            width: self.look.net.stem(false) * H,
            wind: 0.38,
            sides: if self.crowded() { 3 } else { 4 } + self.more(),
            forks: usize::from(self.x > 0.35) + usize::from(self.x > 0.85 && !self.crowded()),
        };
        root(&main, 0, random, field);
        let short = Root {
            angle: -0.25 + 0.5 * self.build.sweep_to,
            turn: 0.15 * u - 0.1,
            long: 0.62 * long * [1.0, 0.7][i % 2],
            width: 0.75 * main.width,
            sides: 3,
            ..main
        };
        root(&short, 0, random, field);
    }

    /// The boughs over a knot, free: no arch ties them together over the word.
    fn crown(&self, knot: &Knot, i: usize, random: &mut Random, field: &mut Field) {
        let u = (knot.at[0] / self.page.half).min(1.0);
        let turn = i + self.build.shift[0];
        // The short ones stop growing early, or they make clots beside the long ones.
        let grown = if turn % 2 == 1 {
            self.grown().min(0.6)
        } else {
            self.grown()
        };
        let long = [1.0, 0.55, 0.8, 0.5][turn % 4]
            * lerp(0.3, 1.0, grown)
            * self.build.reach[0].clamp(0.8, 1.2)
            * H;
        let b = Bough {
            from: knot.at,
            way: [0.25 + 0.6 * u * u + self.build.lean, -1.0],
            long,
            width: 1.15 * self.look.net.stem(true) * H,
            forks: if self.x < 0.35 { 1 } else { 2 },
            pull: [0.5 * u - 0.15, -0.15],
        };
        bough(&b, 0, random, field);
    }

    /// The root of Deep roots from a knot: it runs in under the word and knits there with the
    /// others, the inner ones deepest.
    fn deep(&self, knot: &Knot, i: usize, random: &mut Random, field: &mut Field) {
        let half = self.page.half;
        let u = (knot.at[0] / half).min(1.0);
        let wild = self.grown();
        let deep = lerp(0.35, 1.3, wild)
            * H
            * (1.0 - 0.5 * u)
            * self.build.reach[1].clamp(0.65, 1.45)
            * random.between(0.85, 1.1);
        let [a, y] = knot.at;
        let turn = i + self.build.shift[1];
        let over = 0.13 * half * if turn.is_multiple_of(2) { -1.0 } else { 0.8 } * (0.3 + u);
        // Where the builds knit: further out or further in.
        let knit = 0.12 - 0.6 * libm::fabs(self.build.sweep_to);
        // The innermost root reaches the middle: all end in one.
        let inmost = self
            .knots
            .iter()
            .filter(|k| !k.up && k.side.is_none())
            .all(|k| knot.at[0] <= k.at[0]);
        let end = if inmost || knot.side.is_some() {
            -0.01 * H
        } else {
            // Past the middle or up to it, or the two halves hang apart.
            (a * knit + over).min(-0.04 * H)
        };
        // The outer ones turn in at once, or they frame an empty square box.
        let mut way = vec![
            [a, y],
            [a * lerp(0.96, 0.84, u), y + 0.2 * deep],
            [a * (lerp(0.58, 0.48, u) + self.build.lean), y + 0.55 * deep],
            [end, y + deep],
        ];
        let n = way.len();
        for p in &mut way[1..n - 1] {
            p[0] += random.between(-0.05, 0.05) * H;
            p[1] += random.between(-0.07, 0.07) * H;
        }
        let line = relaxed(&through(&way, STEP), 5);
        let width = 1.15 * self.look.net.stem(false) * H;
        let Some(own) = field.take(tapered(line.clone(), width, 0.75), 0, false) else {
            return;
        };
        let count = line.len();
        let twigs = if self.crowded() {
            1
        } else {
            1 + (2.6 * wild) as usize
        };
        for k in 0..twigs {
            let t = (k as f64 + random.between(0.3, 0.9)) / twigs as f64 * 0.85;
            let j = ((t * count as f64) as usize).clamp(1, count - 2);
            let way = sub(line[j + 1], line[j - 1]);
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let twig = Bough {
                from: line[j],
                way: rotate(way, side * random.between(0.5, 0.9)),
                long: random.between(0.22, 0.45) * H,
                width: width * lerp(0.75, 0.4, t),
                forks: 1,
                pull: [0.0, 0.0],
            };
            bough(&twig, own, random, field);
        }
    }
}

fn disc(at: Point, r: f64) -> Contour {
    let mut out: Contour = (0..12)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0;
            add(at, [r * libm::cos(a), r * libm::sin(a)])
        })
        .collect();
    if crate::geom::area(&out) < 0.0 {
        out.reverse();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn twig(from: Point, to: Point) -> Limb {
        tapered(through(&[from, to], STEP), 30.0, 0.9)
    }

    #[test]
    fn two_twigs_neither_start_nor_end_close_beside_each_other() {
        let mut field = Field::new(&Shape::new(), false);
        assert!(
            field
                .take(twig([100.0, 0.0], [300.0, 0.0]), 1, true)
                .is_some()
        );
        let beside = twig([100.0 + STARTS / 2.0, 20.0], [300.0, 300.0]);
        assert!(field.take(beside, 1, true).is_none(), "the start");
        let meeting = twig([100.0, 200.0], [300.0, TIPS / 2.0]);
        assert!(field.take(meeting, 1, true).is_none(), "the tip");
        let apart = twig([200.0, 200.0], [400.0, 300.0]);
        assert!(field.take(apart, 1, true).is_some());
    }

    #[test]
    fn a_root_of_a_tree_stops_short_of_another_so_that_no_ring_closes() {
        let crossing = || twig([400.0, 0.0], [100.0, 300.0]);
        let first = || twig([100.0, 0.0], [400.0, 300.0]);
        let mut tree = Field::new(&Shape::new(), true);
        tree.take(first(), 0, false);
        tree.take(crossing(), 0, false);
        let end = tree.limbs[1].line[tree.limbs[1].line.len() - 1];
        assert!(end[0] > 250.0 && end[1] < 150.0, "{end:?}");
        // The roots of Deep roots knit.
        let mut deep = Field::new(&Shape::new(), false);
        deep.take(first(), 0, false);
        deep.take(crossing(), 0, false);
        assert_eq!(deep.limbs[1].line.len(), crossing().line.len());
    }
}
