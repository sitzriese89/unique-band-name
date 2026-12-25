//! The root looks: the roots under the last line of the word and the boughs over its first.
//! They are no strokes of the letters: they leave the ink of a letter where that keeps it the
//! letter it is, and no stroke is bent for them.
//!
//! Every large letter carries growth, and what grows on one side of the middle grows on the
//! other. A main root or bough is never cut short; it is steered a little past its
//! neighbours. In the looks of a tree a side root or twig stops short of what is in its way,
//! or rings would close. Nowhere do two start or end close beside each other: side roots at
//! even small steps would stand like a comb, and twigs that meet make a dark clot.

use std::collections::BTreeMap;

use crate::geom::{Point, add, distance, mul, rotate, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, parts, union, without_specks};

use super::H;
use super::growth::{Lines, STEP};
use super::layout::Page;
use super::look::{Build, Look, Net};
use super::pen::{self, Limb, along, lerp, relaxed, smooth, through};

/// The least room between the starts of two side roots or twigs, and between their tips.
const STARTS: f64 = 0.08 * H;
const TIPS: f64 = 0.065 * H;
/// The room a side root or twig keeps to everything else in the looks of a tree.
const CLEAR: f64 = 0.025 * H;
/// How far a side root is from where its root left the letter before it has to keep clear.
const ROOTED: f64 = 0.24 * H;
/// Shorter than this a side root or twig that was stopped is left out.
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

/// Where growth leaves the ink of a letter.
#[derive(Debug, Clone, Copy)]
struct Foot {
    at: Point,
    /// The side of its letter it is on, -1 left and 1 right; 0 for the one foot of a letter
    /// that stands on one stem.
    lean: f64,
    /// On the side stroke of a V or W, above its point.
    point: bool,
    /// How thick the growth may be there, 1 on a wide letter: a narrow one is lost under it.
    thick: f64,
}

/// The points of the strokes of a letter, close together.
fn ink_of(lines: &Lines, slot: usize) -> Vec<Point> {
    let mut out = Vec::new();
    for stroke in &lines[slot] {
        for pair in stroke.windows(2) {
            out.extend(
                (0..8).map(|k| add(pair[0], mul(sub(pair[1], pair[0]), f64::from(k) / 8.0))),
            );
        }
        out.extend(stroke.last());
    }
    out
}

/// The places of a letter where growth may leave it at one edge, `sign` 1 below and -1 above:
/// one on a letter on a single stem, else two. From the point of a V or W and from the middle of
/// a bowl nothing grows: there they become a Y or a Q. The two are its feet, or its flanks or
/// corners where it has no two feet.
fn feet_of(base: char, ink: &[Point], sign: f64) -> Vec<Foot> {
    let depth = |p: &Point| sign * p[1];
    let deepest = |points: &mut dyn Iterator<Item = &Point>| {
        points.copied().max_by(|a, b| depth(a).total_cmp(&depth(b)))
    };
    let Some(lowest) = deepest(&mut ink.iter()) else {
        return Vec::new();
    };
    let left = ink.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let right = ink.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let wide = right - left;
    let thick = (wide / (0.6 * H)).clamp(0.6, 1.0);
    let stem = if sign > 0.0 { "ITYFP17" } else { "I1" };
    if stem.contains(base) || wide < 0.22 * H {
        return vec![Foot {
            at: lowest,
            lean: 0.0,
            point: false,
            thick,
        }];
    }
    let low = ink.iter().filter(|p| depth(p) > depth(&lowest) - 0.1 * H);
    let first = low.clone().min_by(|a, b| a[0].total_cmp(&b[0]));
    let last = low.max_by(|a, b| a[0].total_cmp(&b[0]));
    let feet = first
        .zip(last)
        .filter(|(a, b)| b[0] - a[0] > 0.5 * wide && !"VW".contains(base));
    let pair = match feet {
        Some((&a, &b)) => [Some(a), Some(b)],
        // Low on a V or W, just above its point.
        None => match base {
            'V' => [0.28, 0.72],
            // The two points of a W stand a quarter in.
            'W' => [0.07, 0.93],
            _ => [0.18, 0.82],
        }
        .map(|t| {
            let target = left + t * wide;
            deepest(
                &mut ink
                    .iter()
                    .filter(|p| libm::fabs(p[0] - target) < 0.14 * wide),
            )
        }),
    };
    pair.into_iter()
        .zip([-1.0, 1.0])
        .filter_map(|(at, lean)| {
            let point = "VW".contains(base);
            at.map(|at| Foot {
                at,
                lean,
                point,
                thick,
            })
        })
        .collect()
}

/// Two places left and right of the middle that grow alike.
#[derive(Debug, Clone, Copy)]
struct Partners {
    left: Foot,
    right: Foot,
    /// Both are one foot, in the middle.
    one: bool,
}

/// The places of one edge of a line: one at least for every large letter, more where there is
/// `room`, and for each a partner across the middle, on the nearest lowest ink where no letter
/// has a foot there.
fn places(page: &Page, lines: &Lines, row: usize, sign: f64, room: f64) -> Vec<Partners> {
    let mut letters: Vec<(Vec<Foot>, f64)> = Vec::new();
    let mut all: Vec<Point> = Vec::new();
    for (s, slot) in page.slots.iter().enumerate() {
        if slot.row != row || slot.plain() {
            continue;
        }
        // A bough on a narrow letter in the middle, with its mirrored one, gives it two more
        // arms: a V becomes an X.
        let above = sign < 0.0;
        if above && page.slots.len() > 1 && libm::fabs(slot.middle()) < 0.25 * H {
            continue;
        }
        let ink = ink_of(lines, s);
        let mut feet = feet_of(slot.letter.base, &ink, sign);
        // The outer foot first.
        feet.sort_by(|a, b| libm::fabs(b.at[0]).total_cmp(&libm::fabs(a.at[0])));
        // Boughs on both arms of these make other letters of them.
        if above && "LUVWXY".contains(slot.letter.base) {
            feet.truncate(1);
        }
        letters.push((feet, slot.middle()));
        all.extend(ink);
    }
    letters.sort_by(|a, b| libm::fabs(b.1).total_cmp(&libm::fabs(a.1)));
    let mut chosen: Vec<Foot> = Vec::new();
    let clear = |chosen: &[Foot], f: &Foot, room: f64| {
        chosen.iter().all(|c| libm::fabs(c.at[0] - f.at[0]) >= room)
    };
    for (feet, _) in &letters {
        let free = feet.iter().find(|f| clear(&chosen, f, 0.6 * room));
        chosen.extend(free.or(feet.first()));
    }
    for (feet, _) in &letters {
        for f in feet {
            if clear(&chosen, f, room) {
                chosen.push(*f);
            }
        }
    }
    chosen.sort_by(|a, b| libm::fabs(b.at[0]).total_cmp(&libm::fabs(a.at[0])));
    let across = |f: &Foot| {
        // Low down, or a root leaves the middle of a letter and makes another of it.
        let x = -f.at[0];
        let lowest = all.iter().map(|p| sign * p[1]).fold(f64::MIN, f64::max);
        let low = || all.iter().filter(|p| sign * p[1] > lowest - 0.25 * H);
        let at = low()
            .filter(|p| libm::fabs(p[0] - x) < 0.15 * H)
            .max_by(|a, b| (sign * a[1]).total_cmp(&(sign * b[1])))
            .or_else(|| low().min_by(|a, b| libm::fabs(a[0] - x).total_cmp(&libm::fabs(b[0] - x))));
        at.map(|&at| Foot {
            at,
            lean: -f.lean,
            point: f.point,
            thick: f.thick,
        })
    };
    let mut used = vec![false; chosen.len()];
    let mut out = Vec::new();
    for i in 0..chosen.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let f = chosen[i];
        // One stem in the middle; the two flanks of a letter there are partners instead.
        let middle = f.lean == 0.0 && libm::fabs(f.at[0]) < 0.14 * H;
        let other = (i + 1..chosen.len())
            .filter(|&j| !used[j] && chosen[j].at[0] * f.at[0] <= 0.0)
            .map(|j| (j, libm::fabs(chosen[j].at[0] + f.at[0])))
            .filter(|&(_, d)| d < 0.35 * H && !middle)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let partner = match other {
            Some((j, _)) => {
                used[j] = true;
                Some(chosen[j])
            }
            None if middle => Some(f),
            None => across(&f),
        };
        let Some(partner) = partner else { continue };
        let (left, right) = if f.at[0] < partner.at[0] {
            (f, partner)
        } else {
            (partner, f)
        };
        out.push(Partners {
            left,
            right,
            one: middle && other.is_none(),
        });
    }
    out
}

/// A point of what has been drawn: where, half its width, and whom it belongs to.
type Ink = (Point, f64, usize);

/// What has been grown so far, and where the letters are, to keep off them.
#[derive(Debug, Default)]
struct Field {
    /// Points with their half width and whom they belong to, by the cell they are in. The
    /// letters are 0.
    cells: BTreeMap<(i32, i32), Vec<Ink>>,
    starts: Vec<Point>,
    tips: Vec<Point>,
    owners: usize,
    /// Whether side roots and twigs stop short of what is in their way.
    stops: bool,
    limbs: Vec<Limb>,
}

fn cell(p: Point) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

impl Field {
    fn new(letters: &Shape, stops: bool) -> Self {
        let mut field = Field {
            stops,
            ..Field::default()
        };
        for c in letters {
            for (i, &a) in c.iter().enumerate() {
                let b = c[(i + 1) % c.len()];
                let n = (distance(a, b) / (0.03 * H)).ceil().max(1.0) as usize;
                for k in 0..n {
                    field.put(add(a, mul(sub(b, a), k as f64 / n as f64)), 0.0, 0);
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

    /// Whether ink `half` wide at `p`, of a limb that started at `root` on `parent`, comes too
    /// near to anything but, close to its start, the letters and the parent.
    fn near(&self, p: Point, half: f64, parent: usize, root: Point) -> bool {
        let (x, y) = cell(p);
        let rooted = distance(p, root) < ROOTED;
        // No root or bough is wider than a cell on either side.
        (x - 2..=x + 2).any(|i| {
            (y - 2..=y + 2).any(|j| {
                self.cells.get(&(i, j)).is_some_and(|points| {
                    points.iter().any(|&(q, other, owner)| {
                        !(rooted && (owner == parent || owner == 0))
                            && distance(p, q) < half + other + CLEAR
                    })
                })
            })
        })
    }

    /// How much of a main root or bough would run into or along something.
    fn crowding(&self, limb: &Limb) -> usize {
        limb.line
            .iter()
            .zip(&limb.half)
            .filter(|&(&p, &half)| self.near(p, half, 0, limb.line[0]))
            .count()
    }

    /// Takes a main root or bough, all of it.
    fn take(&mut self, limb: Limb) -> usize {
        self.starts.push(limb.line[0]);
        self.tips.push(limb.line[limb.line.len() - 1]);
        self.owners += 1;
        for (&p, &half) in limb.line.iter().zip(&limb.half) {
            self.put(p, half, self.owners);
        }
        self.limbs.push(limb);
        self.owners
    }

    /// Takes a side root or twig of `parent`, or what is left of it before it would come too
    /// near to something, or nothing: it starts and ends clear of others.
    fn branch(&mut self, mut limb: Limb, parent: usize) -> Option<usize> {
        let l = along(&limb.line);
        let mut total = l[l.len() - 1];
        if self.stops {
            let stop = (0..limb.line.len()).find(|&i| {
                l[i] > 0.1 * H && self.near(limb.line[i], limb.half[i], parent, limb.line[0])
            });
            if let Some(stop) = stop {
                if l[stop] < SHORT {
                    return None;
                }
                limb.line.truncate(stop);
                limb.half.truncate(stop);
                // It runs out to a point where it stops.
                total = l[stop - 1];
                for (half, &d) in limb.half.iter_mut().zip(&l) {
                    *half *= libm::sqrt(((total - d) / total.min(0.25 * H)).clamp(0.0, 1.0));
                }
            }
        }
        let (start, tip) = (limb.line[0], limb.line[limb.line.len() - 1]);
        let close = |all: &[Point], p: Point, room: f64| all.iter().any(|&q| distance(p, q) < room);
        if total < SHORT || close(&self.starts, start, STARTS) || close(&self.tips, tip, TIPS) {
            return None;
        }
        Some(self.take(limb))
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

/// A bough that turns a little at every knee, `long` in all, and its side twigs. `way` and
/// `pull` are as on the right; `side` -1 turns it over to the left.
#[derive(Clone, Copy)]
struct Bough {
    from: Point,
    side: f64,
    way: Point,
    long: f64,
    width: f64,
    forks: usize,
    pull: Point,
}

fn bough(b: &Bough, random: &mut Random) -> (Limb, Vec<Bough>) {
    let knees = 4;
    let piece = b.long / f64::from(knees);
    let mut way = unit(b.way);
    let mut at = b.from;
    let turned = |v: Point| [b.side * v[0], v[1]];
    let mut points = vec![at];
    let mut forks = Vec::new();
    let mut turn = random.pick(&[-1.0, 1.0]);
    for k in 0..knees {
        way = unit(add(
            rotate(way, turn * random.between(0.12, 0.42)),
            mul(b.pull, 0.22),
        ));
        turn = -turn;
        at = add(at, turned(mul(way, piece * random.between(0.8, 1.2))));
        points.push(at);
        let left = 1.0 - f64::from(k + 1) / f64::from(knees);
        if b.forks > 0 && k + 1 < knees && (k > 0 || b.forks > 1) {
            // A side twig leaves where the bough bends, on the outside of the bend.
            forks.push(Bough {
                from: at,
                way: rotate(way, -turn * random.between(0.55, 0.95)),
                long: b.long * lerp(0.35, 0.62, left) * random.between(0.8, 1.15),
                width: b.width * lerp(0.45, 0.8, left),
                forks: b.forks - 1,
                ..*b
            });
        }
    }
    let line = relaxed(&through(&points, STEP), 2);
    // A short bough forks once, cleanly.
    if b.long < 0.5 * H {
        forks.truncate(1);
    }
    (tapered(line, b.width, 0.75), forks)
}

fn twigs(forks: &[Bough], parent: usize, random: &mut Random, field: &mut Field) {
    for fork in forks {
        let (limb, more) = bough(fork, random);
        if let Some(own) = field.branch(limb, parent) {
            twigs(&more, own, random, field);
        }
    }
}

/// A root: thick where it leaves, winding a little, thin at its far end, with side roots along
/// it. Angles are from straight down, outwards above 0; `side` is where outwards is.
#[derive(Clone, Copy)]
struct Root {
    from: Point,
    side: f64,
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

/// The middle of a root and the angle at each of its knees.
fn winding(r: &Root, random: &mut Random) -> (Limb, Vec<f64>) {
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
            mul(
                [r.side * libm::sin(a), libm::cos(a)],
                r.long / f64::from(knees),
            ),
        );
        points.push(last);
        angles.push(a);
    }
    let line = relaxed(&through(&points, STEP), 3);
    (tapered(line, r.width, 0.7), angles)
}

fn side_roots(
    r: &Root,
    limb: &Limb,
    angles: &[f64],
    own: usize,
    random: &mut Random,
    field: &mut Field,
) {
    let l = along(&limb.line);
    let total = l[l.len() - 1];
    let mut turn = random.pick(&[-1.0, 1.0]);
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
        let on = angles[((t * (angles.len() - 1) as f64) as usize + 1).min(angles.len() - 1)];
        let next = Root {
            from: limb.line[k],
            angle: on + turn * random.between(0.5, 0.8),
            turn: on * 0.6 + turn * random.between(0.0, 0.35),
            long: ((1.0 - t) * r.long * random.between(0.6, 0.95)).max(0.14 * H),
            width: 2.7 * limb.half[k],
            sides: usize::from(r.forks > 0),
            forks: r.forks.saturating_sub(1),
            ..*r
        };
        let (side_limb, side_angles) = winding(&next, random);
        if let Some(kept) = field.branch(side_limb, own) {
            let drawn = field.limbs.last().cloned();
            if let Some(drawn) = drawn {
                side_roots(&next, &drawn, &side_angles, kept, random, field);
            }
        }
        turn = -turn;
    }
}

/// How far a main root or bough may be turned to get past what is in its way.
const STEER: [f64; 5] = [0.0, 0.18, -0.18, 0.36, -0.36];

fn root(r: &Root, random: &mut Random, field: &mut Field) {
    let mut best: Option<(usize, Root, Limb, Vec<f64>, Random)> = None;
    for turn in STEER {
        let tried = Root {
            angle: r.angle + 0.5 * turn,
            turn: r.turn + turn,
            ..*r
        };
        let mut random = random.clone();
        let (limb, angles) = winding(&tried, &mut random);
        let crowding = field.crowding(&limb);
        if best.as_ref().is_none_or(|b| crowding < b.0) {
            best = Some((crowding, tried, limb, angles, random));
        }
        if crowding == 0 {
            break;
        }
    }
    if let Some((_, r, limb, angles, after)) = best {
        *random = after;
        let own = field.take(limb.clone());
        side_roots(&r, &limb, &angles, own, random, field);
    }
}

/// What the roots and boughs of one logo grow from.
pub(crate) struct Ground<'a> {
    pub page: &'a Page,
    pub lines: &'a Lines,
    pub look: &'a Look,
    pub build: &'a Build,
    pub holes: &'a Shape,
    pub x: f64,
}

impl Ground<'_> {
    /// The places below the last line of large letters, or, `up`, above the first.
    fn edge(&self, up: bool) -> Vec<Partners> {
        let large = (0..self.page.rows.len()).filter(|&r| !self.page.rows[r].small);
        let row = if up {
            large.min_by_key(|&r| r)
        } else {
            large.max()
        };
        // Under a wide word the runners of Deep roots would lie side by side.
        let room = match self.look.net {
            Net::Deep => (self.page.half / H / 3.0).max(0.45),
            _ if up => 0.34,
            _ => 0.45,
        };
        row.map_or_else(Vec::new, |row| {
            let sign = if up { -1.0 } else { 1.0 };
            places(self.page, self.lines, row, sign, room * H)
        })
    }

    /// `body` with its torn edge, the roots and the boughs.
    pub(crate) fn grow(&self, body: Shape, seed: u64) -> Shape {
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
        let net = self.look.net;
        let mut letters = body.clone();
        letters.extend(self.holes.iter().cloned());
        let (field, joints) = self.sprout(&letters, seed);
        let mut ink: Shape = field.limbs.iter().map(|l| sparse(l).contour(0.0)).collect();
        ink.extend(joints.iter().map(|&(at, width)| disc(at, 0.45 * width)));
        let grown = crate::shape::difference(union(&ink), self.holes);
        let mut all = grown;
        all.extend(body.iter().cloned());
        let all = union(&all);
        let all = without_specks(all, 0.0006 * H * H);
        let all = union(&pen::soften(
            &all,
            if net == Net::Deep { 0.03 } else { 0.04 } * H,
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

    /// The roots and boughs around `letters`, and where each leaves one, with its width there.
    fn sprout(&self, letters: &Shape, seed: u64) -> (Field, Vec<(Point, f64)>) {
        let net = self.look.net;
        let mut field = Field::new(letters, net != Net::Deep);
        let mut joints = Vec::new();
        for up in [false, true] {
            if self.x <= 0.0 || !net.knots(up) {
                continue;
            }
            let places = self.edge(up);
            for (i, pair) in places.iter().enumerate() {
                // Both partners draw the same numbers, so that they mirror each other.
                let mine = seed ^ (0x9E37 * (2 * i as u64 + u64::from(up) + 1));
                for (foot, side) in [(pair.left, -1.0), (pair.right, 1.0)] {
                    let mut random = Random::new(mine);
                    // A foot in the middle is its own partner: its two sides must not be
                    // even, or they stand like the prongs of a sign.
                    let scale = if pair.one && side < 0.0 { 0.72 } else { 1.0 };
                    let inmost = i + 1 == places.len();
                    let width = if up {
                        self.crown(foot, side, i, scale, &mut random, &mut field)
                    } else if net == Net::Deep && self.page.slots.len() > 1 {
                        self.deep(foot, side, i, inmost, &mut random, &mut field)
                    } else {
                        self.stand(foot, side, i, scale, &mut random, &mut field)
                    };
                    joints.push((self.start(foot, up), width));
                }
            }
        }
        (field, joints)
    }

    /// Where the growth of a foot starts: inside the stroke.
    fn start(&self, foot: Foot, up: bool) -> Point {
        let inside = if up { 0.04 } else { 0.01 };
        [foot.at[0], foot.at[1] + inside * H]
    }

    /// How much is grown at this place of the slider, from a little to all.
    fn grown(&self) -> f64 {
        lerp(0.0, 0.7, smooth(self.x, 0.0, 0.5)) + 0.85 * smooth(self.x, 0.45, 1.0)
    }

    /// How far out a foot is, up to the edge of the word.
    fn out(&self, foot: Foot) -> f64 {
        (libm::fabs(foot.at[0]) / self.page.half).min(1.0)
    }

    /// The side roots that come on top towards the end of the slider.
    fn more(&self) -> usize {
        usize::from(self.x > 0.6) + usize::from(self.x > 0.85)
    }

    /// Whether there are so many letters that each foot must grow less, or a long name is a
    /// thicket.
    fn crowded(&self) -> bool {
        self.page.slots.iter().filter(|s| !s.plain()).count() > 14
    }

    /// The two roots of a tree from a foot: a long one that runs outwards and a short one that
    /// goes down. Its width at the foot.
    fn stand(
        &self,
        foot: Foot,
        side: f64,
        i: usize,
        scale: f64,
        random: &mut Random,
        field: &mut Field,
    ) -> f64 {
        let u = self.out(foot);
        let long = lerp(1.0, 1.45, u)
            * lerp(0.5, 1.0, self.grown())
            * self.build.reach[1].clamp(0.8, 1.3)
            * scale
            // In the middle they stay short, or they hide the letter between its neighbours.
            * lerp(0.7, 1.0, smooth(u, 0.05, 0.4))
            * H;
        let width = 1.15 * self.look.net.stem(false) * foot.thick * H;
        // The inner foot of a letter near the middle spreads inwards, away from the other.
        let inner = foot.lean * side < 0.0;
        let (angle, turn) = if foot.point {
            // Flat and away from the point, or a stalk under it makes a Y or an X.
            let away = foot.lean * side;
            (0.9 * away, 0.8 * away)
        } else if inner && u > 0.15 {
            (-0.05, -0.1 - 0.2 * u)
        } else {
            (0.2 + 0.3 * u, 0.45 + 0.5 * u)
        };
        let lean = self.build.lean;
        let main = Root {
            from: self.start(foot, false),
            side,
            angle: angle + 0.6 * lean,
            turn: turn + lean,
            long,
            width,
            wind: 0.38,
            sides: if self.crowded() { 3 } else { 4 + self.more() },
            forks: 1 + usize::from(self.x > 0.6),
        };
        root(&main, random, field);
        let (angle, turn) = match (foot.point, inner) {
            (true, _) => (0.6 * foot.lean * side, 0.3 * foot.lean * side),
            (false, true) => (0.3, 0.1),
            (false, false) => (-0.3, -0.15),
        };
        let short = Root {
            angle: angle
                + if foot.point {
                    0.0
                } else {
                    0.4 * self.build.sweep_to
                },
            turn,
            long: 0.62 * long * [1.0, 0.75][i % 2],
            width: 0.75 * width,
            sides: if self.crowded() { 2 } else { 3 },
            ..main
        };
        root(&short, random, field);
        width
    }

    /// The bough over a foot, free: no arch ties them together over the word.
    fn crown(
        &self,
        foot: Foot,
        side: f64,
        i: usize,
        scale: f64,
        random: &mut Random,
        field: &mut Field,
    ) -> f64 {
        let u = self.out(foot);
        let long = [1.1, 0.65, 0.9, 0.6][(i + self.build.shift[0]) % 4]
            * lerp(0.4, 1.0, self.grown())
            * self.build.reach[0].clamp(0.85, 1.2)
            * scale
            * H;
        let width = 1.3 * self.look.net.stem(true) * H;
        let b = Bough {
            from: self.start(foot, true),
            side,
            way: [0.2 + 0.6 * u * u + self.build.lean, -1.0],
            long,
            width,
            forks: if self.x < 0.35 { 1 } else { 2 },
            pull: [0.5 * u - 0.15, -0.15],
        };
        let mut best: Option<(usize, Limb, Vec<Bough>, Random)> = None;
        for turn in STEER {
            let tried = Bough {
                way: rotate(b.way, turn),
                ..b
            };
            let mut random = random.clone();
            let (limb, forks) = bough(&tried, &mut random);
            let crowding = field.crowding(&limb);
            if best.as_ref().is_none_or(|b| crowding < b.0) {
                best = Some((crowding, limb, forks, random));
            }
            if crowding == 0 {
                break;
            }
        }
        if let Some((_, limb, forks, after)) = best {
            *random = after;
            let own = field.take(limb);
            twigs(&forks, own, random, field);
        }
        width
    }

    /// The root of Deep roots from a foot: it runs in under the word and knits there with the
    /// others, the inner ones deepest.
    fn deep(
        &self,
        foot: Foot,
        side: f64,
        i: usize,
        inmost: bool,
        random: &mut Random,
        field: &mut Field,
    ) -> f64 {
        let half = self.page.half;
        let u = self.out(foot);
        let wild = self.grown();
        let deep = lerp(0.5, 1.35, wild)
            * H
            * (1.0 - 0.45 * u)
            * self.build.reach[1].clamp(0.75, 1.35)
            // Under a very wide word they run deeper, or they lie flat along it.
            * (half / (4.0 * H)).clamp(1.0, 2.5)
            * random.between(0.85, 1.1);
        let [x, y] = self.start(foot, false);
        let a = libm::fabs(x);
        let turn = i + self.build.shift[1];
        let over = 0.13 * half * if turn.is_multiple_of(2) { -1.0 } else { 0.8 } * (0.3 + u);
        // Where the builds knit: further out or further in.
        let knit = 0.12 - 0.6 * libm::fabs(self.build.sweep_to);
        // The innermost root reaches the middle: all end in one. The others run past it or up
        // to it, or the two halves hang apart.
        let end = if inmost {
            -0.01 * H
        } else {
            (a * knit + over).clamp(-0.25 * H, -0.04 * H)
        };
        // The outer ones turn in at once, or they frame an empty square box.
        // All run down from the foot of the word, wherever their letter stands.
        let line = self.page.rows.iter().rfind(|r| !r.small);
        let low = line.map_or(y, |r| r.bottom);
        let mut way = vec![
            [a, y],
            [a * lerp(0.96, 0.84, u), lerp(y, low, 0.5) + 0.2 * deep],
            [
                a * (lerp(0.58, 0.48, u) + self.build.lean),
                low + 0.55 * deep,
            ],
            [end, low + deep],
        ];
        // A foot in the middle stands on two roots that part, or one runner straight down
        // makes a cross of it and its twigs.
        if a < 0.25 * H {
            let long = if side < 0.0 { 0.65 } else { 1.0 };
            way = vec![
                [a, y],
                [a + 0.1 * H, lerp(y, low, 0.5) + 0.15 * deep],
                [a + 0.25 * H * long, low + 0.4 * deep * long],
                [a + 0.65 * H * long, low + 0.65 * deep * long],
            ];
        }
        let n = way.len();
        for p in &mut way[1..n - 1] {
            p[0] += random.between(-0.05, 0.05) * H;
            p[1] += random.between(-0.07, 0.07) * H;
        }
        for p in &mut way {
            p[0] *= side;
        }
        let line = relaxed(&through(&way, STEP), 5);
        let width = 0.13 * foot.thick * H;
        // Thick at the letter, then a root of one width that runs out at its end.
        let l = along(&line);
        let total = l[l.len() - 1];
        let halves = l
            .iter()
            .map(|&d| {
                let thick = lerp(width / 2.0, 0.038 * H, smooth(d, 0.0, 0.55 * H));
                thick * libm::sqrt(((total - d) / (0.3 * H)).clamp(0.05, 1.0))
            })
            .collect();
        let count = line.len();
        let own = field.take(Limb {
            line: line.clone(),
            half: halves,
        });
        let many = if self.crowded() {
            1
        } else {
            1 + (2.6 * wild) as usize
        };
        for k in 0..many {
            let t = (k as f64 + random.between(0.3, 0.9)) / many as f64 * 0.85;
            let j = ((t * count as f64) as usize).clamp(1, count - 2);
            let way = sub(line[j + 1], line[j - 1]);
            let turn = if k % 2 == 0 { 1.0 } else { -1.0 };
            let (limb, forks) = bough(
                &Bough {
                    from: line[j],
                    side: 1.0,
                    way: rotate(way, turn * random.between(0.5, 0.9)),
                    long: random.between(0.25, 0.5) * H,
                    width: 0.085 * H * lerp(1.0, 0.6, t),
                    forks: 1,
                    pull: [0.0, 0.0],
                },
                random,
            );
            if let Some(twig) = field.branch(limb, own) {
                twigs(&forks, twig, random, field);
            }
        }
        width
    }
}

/// Every second point of a limb, or a long name takes seconds; the ends stay.
fn sparse(limb: &Limb) -> Limb {
    let n = limb.line.len();
    let kept = (0..n).filter(|&i| i % 2 == 0 || i + 1 == n);
    Limb {
        line: kept.clone().map(|i| limb.line[i]).collect(),
        half: kept.map(|i| limb.half[i]).collect(),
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
    use crate::metal::layout::place;
    use crate::metal::look::{DEEP_ROOTS, TREE, TREE_ROOTS};

    const ROOTS: [Look; 3] = [DEEP_ROOTS, TREE, TREE_ROOTS];

    /// The letters of `name` in their places.
    fn set(name: &str, look: &Look) -> (Page, Lines) {
        let page = place(name, look, 0.5).expect("a name of known letters");
        let build = look.builds[1];
        let lines = page
            .slots
            .iter()
            .map(|slot| {
                let warp = |&p: &Point| page.warp(slot, p, (look, &build), 0.5, false);
                slot.glyph
                    .strokes
                    .iter()
                    .map(|s| s.points.iter().map(warp).collect())
                    .collect()
            })
            .collect();
        (page, lines)
    }

    /// The roots and boughs of `name`, without the letters.
    fn sprouted(name: &str, look: &Look, seed: u64) -> Vec<Limb> {
        let (page, lines) = set(name, look);
        let build = look.builds[(seed % 6) as usize];
        let ground = Ground {
            page: &page,
            lines: &lines,
            look,
            build: &build,
            holes: &Shape::new(),
            x: 0.5,
        };
        ground.sprout(&Shape::new(), seed).0.limbs
    }

    #[test]
    fn every_large_letter_of_the_last_line_carries_growth() {
        for look in ROOTS {
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
                for name in [format!("M{c}N"), format!("{c}OA"), format!("OA{c}")] {
                    let (page, _) = set(&name, &look);
                    let roots = sprouted(&name, &look, 1);
                    for (i, slot) in page.slots.iter().enumerate() {
                        let under = roots.iter().any(|root| {
                            let [x, y] = root.line[0];
                            y > 0.4 * H
                                && x > slot.left - 0.08 * H
                                && x < slot.left + slot.width + 0.08 * H
                        });
                        assert!(under, "{name}: letter {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn as_much_grows_left_of_the_middle_as_right_of_it() {
        for look in ROOTS {
            for name in [
                "Kettle",
                "Lime Gravity",
                "Winter Mill",
                "Bell",
                "SOS",
                "X",
                "Old Field",
            ] {
                for seed in 0..3 {
                    let mut long = [0.0, 0.0];
                    for limb in sprouted(name, &look, seed) {
                        let [x, _] = limb.line[limb.line.len() / 2];
                        long[usize::from(x > 0.0)] += along(&limb.line)[limb.line.len() - 1];
                    }
                    let share = long[0] / (long[0] + long[1]);
                    assert!(
                        (0.35..0.65).contains(&share),
                        "{name} seed {seed}: {share:.2} on the left"
                    );
                }
            }
        }
    }

    /// Two or three even straight prongs under a stem are a rune or a trident.
    #[test]
    fn no_foot_stands_on_even_prongs() {
        for look in [TREE, TREE_ROOTS] {
            for name in ["I", "T", "Y", "TIP", "PIT"] {
                let limbs = sprouted(name, &look, 2);
                let feet: Vec<&Limb> = limbs.iter().filter(|l| l.line[0][1] > 0.4 * H).collect();
                for (i, a) in feet.iter().enumerate() {
                    for b in feet[i + 1..]
                        .iter()
                        .filter(|b| distance(a.line[0], b.line[0]) < 1.0)
                    {
                        let [p, q] = [a, b].map(|l| along(&l.line)[l.line.len() - 1]);
                        assert!(
                            libm::fabs(p - q) > 0.08 * p.max(q),
                            "{name}: {p:.0} and {q:.0}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_round_letter_alone_stands_on_both_its_flanks() {
        for look in ROOTS {
            for name in ["O", "0", "Q", "C", "S"] {
                let starts: Vec<Point> = sprouted(name, &look, 0)
                    .iter()
                    .map(|l| l.line[0])
                    .filter(|p| p[1] > 0.4 * H)
                    .collect();
                for side in [-1.0, 1.0] {
                    assert!(starts.iter().any(|p| side * p[0] > 0.05 * H), "{name}");
                }
            }
        }
    }

    /// One runner straight down under the middle, with its twigs, makes a cross.
    #[test]
    fn a_foot_in_the_middle_of_deep_roots_parts_into_two() {
        for name in ["MIN", "MYN", "MTN"] {
            for root in sprouted(name, &DEEP_ROOTS, 1) {
                let ([x, y], end) = (root.line[0], root.line[root.line.len() - 1]);
                let long = along(&root.line)[root.line.len() - 1];
                if libm::fabs(x) < 0.05 * H && y > 0.4 * H && long > 0.5 * H {
                    assert!(libm::fabs(end[0]) > 0.25 * H, "{name}: {end:?}");
                }
            }
        }
    }

    #[test]
    fn a_v_and_a_w_have_no_stalk_under_their_points() {
        for look in ROOTS {
            for name in ["V", "W"] {
                let (_, lines) = set(name, &look);
                let ink = ink_of(&lines, 0);
                let lowest = ink.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
                let points: Vec<Point> = ink
                    .iter()
                    .copied()
                    .filter(|p| p[1] > lowest - 0.02 * H)
                    .collect();
                let feet = feet_of(name.chars().next().unwrap_or('V'), &ink, 1.0);
                assert_eq!(feet.len(), 2, "{name}");
                for foot in feet {
                    let off = points.iter().all(|&p| distance(p, foot.at) > 0.1 * H);
                    assert!(off && foot.point, "{name}: {:?}", foot.at);
                }
            }
        }
    }

    fn twig(from: Point, to: Point) -> Limb {
        tapered(through(&[from, to], STEP), 30.0, 0.9)
    }

    /// Side roots at even small steps would stand like a comb, and twigs that meet make a
    /// clot.
    #[test]
    fn two_twigs_neither_start_nor_end_close_beside_each_other() {
        let mut field = Field::new(&Shape::new(), false);
        assert!(field.branch(twig([100.0, 0.0], [300.0, 0.0]), 1).is_some());
        let beside = twig([100.0 + STARTS / 2.0, 20.0], [300.0, 300.0]);
        assert!(field.branch(beside, 1).is_none(), "the start");
        let meeting = twig([100.0, 200.0], [300.0, TIPS / 2.0]);
        assert!(field.branch(meeting, 1).is_none(), "the tip");
        let apart = twig([200.0, 200.0], [400.0, 300.0]);
        assert!(field.branch(apart, 1).is_some());
    }

    #[test]
    fn a_side_root_of_a_tree_stops_short_and_a_main_root_never_does() {
        let crossing = || twig([400.0, 0.0], [100.0, 300.0]);
        let first = || twig([100.0, 0.0], [400.0, 300.0]);
        let mut tree = Field::new(&Shape::new(), true);
        tree.take(first());
        tree.branch(crossing(), 0);
        let end = tree.limbs[1].line[tree.limbs[1].line.len() - 1];
        assert!(end[0] > 250.0 && end[1] < 150.0, "{end:?}");
        tree.take(crossing());
        assert_eq!(tree.limbs[2].line.len(), crossing().line.len());
    }
}
