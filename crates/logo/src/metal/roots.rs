//! The root looks: the roots under the last line of the word and the boughs over its first.
//!
//! A root is the letter's own stroke carried on. Feet left and right of the middle that stand
//! about as far out are stretched to two mirrored [`Knot`]s ([`knots`]), and all that grows is
//! made for the right half and mirrored, so the two sides answer each other. A knot that no
//! stroke reaches is tied to the nearest low ink by a stroke that leaves it the way it runs.

use std::collections::BTreeMap;

use crate::geom::{Point, add, area, distance, dot, mul, rotate, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, parts, without_specks};

use super::H;
use super::growth::{End, Growth, Lines, Plan, STEP};
use super::layout::Page;
use super::look::{Build, Look, Net};
use super::pen::{self, Limb, along, bezier, heading, lerp, relaxed, smooth, through};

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

/// Where a root or bough starts on both sides of the middle, or in the middle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Knot {
    /// How far from the middle; where it is, below 0 on the left, for one in the middle.
    pub x: f64,
    pub y: f64,
    pub up: bool,
    /// One in the middle, not two.
    pub one: bool,
    /// On which sides it is at the point of a V or W: roots go off flat there, or a stalk under
    /// the point makes a Y of the letter.
    pub point: [bool; 2],
    /// Of the length of what grows from it.
    pub scale: f64,
}

/// A place on a letter that a knot can take: an end of a stroke, or a flank without one.
#[derive(Debug, Clone, Copy)]
struct Foot {
    slot: usize,
    at: Point,
    end: Option<(usize, usize)>,
}

/// A point of a stroke and the way the stroke runs there.
type Ink = (Point, Point);

/// The points of the strokes of a letter, close together, without their thin ends.
fn ink_of(strokes: &[Vec<Point>]) -> Vec<Ink> {
    let mut out = Vec::new();
    for stroke in strokes {
        let line = through(stroke, STEP);
        let ends = 4.min(line.len() / 4);
        out.extend((ends..line.len() - ends).map(|i| (line[i], heading(&line, i))));
    }
    out
}

/// A stroke from the outermost `ink` near `to` out to that point, that leaves the ink the way
/// it runs. Nothing where only the middle of a letter is near.
fn tie(ink: &[Ink], to: Point, sign: f64, look: &Look) -> Option<Limb> {
    let near = |reach: f64| {
        ink.iter()
            .filter(move |p| (p.0[0] - to[0]).abs() < reach * H)
            .max_by(|a, b| (sign * a.0[1]).total_cmp(&(sign * b.0[1])))
            .filter(|p| (p.0[1] - to[1]).abs() < 0.4 * H)
    };
    let &(at, way) = [0.05, 0.12, 0.2, 0.3].into_iter().find_map(near)?;
    let way = if dot(way, sub(to, at)) < 0.0 {
        mul(way, -1.0)
    } else {
        way
    };
    let from = sub(at, mul(way, 0.08 * H));
    let l = distance(from, to);
    let mut line = vec![from];
    let ahead = add(from, mul(way, 0.45 * l));
    line.extend(bezier(
        [from, ahead, [to[0], to[1] - sign * 0.45 * l], to],
        STEP,
    ));
    let n = line.len();
    let (thick, thin) = (0.6 * look.weight * H, look.net.stem(sign < 0.0) * H);
    let half = (0..n)
        .map(|i| lerp(thick, thin, smooth(i as f64 / (n - 1) as f64, 0.0, 1.0)) / 2.0)
        .collect();
    Some(Limb { line, half })
}

/// The places of one edge of the word that can carry a knot, from the outside in, and its ink.
fn feet_of(
    page: &Page,
    lines: &Lines,
    ends: &[End],
    row: usize,
    up: bool,
) -> (Vec<Foot>, Vec<Ink>) {
    // A round letter stands on both flanks of its bowl: a stalk under it makes a Q of it.
    let round = |s: usize| !up && "OQU0".contains(page.slots[s].letter.base);
    let mut feet: Vec<Foot> = ends
        .iter()
        .filter(|e| !round(e.slot))
        .map(|e| Foot {
            slot: e.slot,
            at: e.at,
            end: Some((e.stroke, e.end)),
        })
        .collect();
    let mut ink: Vec<Ink> = Vec::new();
    for (s, slot) in page.slots.iter().enumerate() {
        if slot.row != row || slot.plain() {
            continue;
        }
        let own = ink_of(&lines[s]);
        // So does a letter without a foot, or it stands on its corners.
        if !up && !feet.iter().any(|f| f.slot == s) {
            feet.extend([0.22, 0.78].into_iter().filter_map(|t| {
                let x = slot.left + t * slot.width;
                let near = own.iter().filter(|p| (p.0[0] - x).abs() < 0.1 * H);
                let &(at, _) = near.max_by(|a, b| a.0[1].total_cmp(&b.0[1]))?;
                Some(Foot {
                    slot: s,
                    at,
                    end: None,
                })
            }));
        }
        ink.extend(own);
    }
    feet.sort_by(|a, b| b.at[0].abs().total_cmp(&a.at[0].abs()));
    (feet, ink)
}

/// The knots of one edge of the word. The ends of the strokes are stretched to them in `plan`;
/// where no stroke reaches one, a tie does.
pub(crate) fn knots(
    page: &Page,
    lines: &Lines,
    ends: &[End],
    row: usize,
    (look, up): (&Look, bool),
    plan: &mut Plan,
) -> (Vec<Knot>, Vec<Limb>) {
    let sign = if up { -1.0 } else { 1.0 };
    let (feet, ink) = feet_of(page, lines, ends, row, up);
    let sharp = |f: &Foot| !up && "VW".contains(page.slots[f.slot].letter.base);
    let apart = match (look.net, up) {
        (Net::Deep, _) => 0.24,
        (_, false) => 0.42,
        _ => 0.36,
    } * H;
    // Two boughs close beside the middle would look like one arm with a hand.
    let least = if up { 0.25 } else { 0.0 } * H;
    let width = look.net.stem(up) * H;
    let mut used = vec![false; feet.len()];
    let (mut knots, mut ties): (Vec<Knot>, Vec<Limb>) = (Vec::new(), Vec::new());
    for (i, &a) in feet.iter().enumerate() {
        if used[i] {
            continue;
        }
        let nearest = (i + 1..feet.len())
            .filter(|&j| !used[j] && feet[j].at[0] * a.at[0] < 0.0)
            .map(|j| ((feet[j].at[0] + a.at[0]).abs(), j))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let tries = match nearest {
            Some((off, j)) if off < 0.4 * H => vec![Some(j)],
            // The outermost take one farther off before a side of the word ends bare.
            Some((off, j)) if off < 0.8 * H && knots.is_empty() => vec![None, Some(j)],
            _ => vec![None],
        };
        for partner in tries {
            let both: Vec<Foot> = [Some(i), partner]
                .into_iter()
                .flatten()
                .map(|j| feet[j])
                .collect();
            let far = both.iter().map(|f| f.at[0].abs()).sum::<f64>() / both.len() as f64;
            // A letter by itself that stands on one side, like a P, has nothing to tie on the
            // other.
            let alone = lines.len() == 1 && "FP479".contains(page.slots[a.slot].letter.base);
            let one = partner.is_none() && (far < 0.14 * H || alone && !up);
            if far < least || knots.iter().any(|k| (k.x.abs() - far).abs() < apart) {
                continue;
            }
            // Between the roots of its neighbours a V with its own reads as an X.
            if one && sharp(&a) && !knots.is_empty() {
                continue;
            }
            let level = both.iter().map(|f| sign * f.at[1]).fold(f64::MIN, f64::max);
            let stalk = if both.iter().any(sharp) { 0.0 } else { 0.14 };
            let y = sign * (level + stalk * H);
            // The places of the knot, each with the foot on its side.
            let places = if one {
                vec![(a.at[0], Some(a))]
            } else {
                let at = |x: f64| (x, both.iter().copied().find(|f| f.at[0] * x > 0.0));
                vec![at(-far), at(far)]
            };
            let own: Option<Vec<Limb>> = places
                .iter()
                .filter(|(_, foot)| foot.and_then(|f| f.end).is_none())
                .map(|&(x, _)| tie(&ink, [x, y], sign, look))
                .collect();
            let Some(own) = own else {
                continue;
            };
            if let Some(j) = partner {
                used[j] = true;
            }
            let mut point = [false; 2];
            for (x, foot) in places {
                let Some(f) = foot else {
                    continue;
                };
                point[usize::from(x > 0.0)] = sharp(&f);
                if let Some((stroke, end)) = f.end {
                    plan[f.slot][stroke][end] = Growth::Knot { at: [x, y], width };
                }
            }
            ties.extend(own);
            knots.push(Knot {
                x: if one { a.at[0] } else { far },
                y,
                up,
                one,
                point,
                scale: 1.0,
            });
            break;
        }
    }
    (knots, ties)
}

/// A limb that grows, what it is, and what may still branch off it.
struct Shoot<T> {
    limb: Limb,
    branches: Vec<T>,
}

/// Something that grows and branches: a root of a tree or a bough.
trait Grow: Sized {
    fn shoot(&self, random: &mut Random) -> Shoot<Self>;
}

/// A bough that turns a little at every knee, `long` in all, and its side twigs.
#[derive(Clone, Copy)]
struct Bough {
    from: Point,
    way: Point,
    long: f64,
    width: f64,
    /// So many more times it may fork.
    forks: usize,
    /// It bends towards this direction as it grows.
    pull: Point,
}

impl Grow for Bough {
    fn shoot(&self, random: &mut Random) -> Shoot<Bough> {
        let knees = 4;
        let piece = self.long / f64::from(knees);
        let mut way = unit(self.way);
        let mut at = self.from;
        let mut points = vec![at];
        let mut branches = Vec::new();
        let mut turn = random.pick(&[-1.0, 1.0]);
        for k in 0..knees {
            way = unit(add(
                rotate(way, turn * random.between(0.12, 0.42)),
                mul(self.pull, 0.22),
            ));
            turn = -turn;
            at = add(at, mul(way, piece * random.between(0.8, 1.2)));
            points.push(at);
            let left = 1.0 - f64::from(k + 1) / f64::from(knees);
            if self.forks > 0 && k + 1 < knees && (k > 0 || self.forks > 1) {
                // A side twig leaves where the bough bends, on the outside of the bend.
                branches.push(Bough {
                    from: at,
                    way: rotate(way, -turn * random.between(0.55, 0.95)),
                    long: self.long * lerp(0.35, 0.62, left) * random.between(0.8, 1.15),
                    width: self.width * lerp(0.45, 0.8, left),
                    forks: self.forks - 1,
                    pull: self.pull,
                });
            }
        }
        let line = relaxed(&through(&points, STEP), 2);
        Shoot {
            limb: tapered(line, self.width, 0.75),
            branches,
        }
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
    sides: usize,
    forks: usize,
}

impl Grow for Root {
    fn shoot(&self, random: &mut Random) -> Shoot<Root> {
        const KNEES: usize = 9;
        let start = random.between(0.0, std::f64::consts::TAU);
        let turns = random.between(0.9, 1.3) * std::f64::consts::TAU;
        let mut points = vec![self.from];
        let mut angles = vec![self.angle];
        for k in 0..KNEES {
            let t = (k as f64 + 0.5) / KNEES as f64;
            // It winds more towards its end.
            let a = lerp(self.angle, self.turn, t * (2.0 - t))
                + 0.38 * libm::sqrt(t) * libm::sin(start + turns * t);
            let piece = mul([libm::sin(a), libm::cos(a)], self.long / KNEES as f64);
            points.push(add(points[k], piece));
            angles.push(a);
        }
        let limb = tapered(relaxed(&through(&points, STEP), 3), self.width, 0.85);
        let count = limb.line.len();
        let mut turn = random.pick(&[-1.0, 1.0]);
        let branches = (0..self.sides)
            .map(|i| {
                // Uneven steps, the sides by turns, so that never two leave at one place.
                let step = (i as f64 + random.between(0.1, 0.8)) / self.sides as f64;
                let t = lerp(0.16, 0.80, step);
                let k = ((t * count as f64) as usize).clamp(1, count - 2);
                let on = angles[((t * KNEES as f64) as usize + 1).min(KNEES)];
                turn = -turn;
                Root {
                    from: limb.line[k],
                    angle: on + turn * random.between(0.6, 0.95),
                    turn: on * 0.7 + turn * random.between(0.2, 0.5),
                    long: ((1.0 - t) * self.long * random.between(0.6, 0.95)).max(0.14 * H),
                    width: 1.35 * limb.half[k],
                    sides: usize::from(self.forks > 0),
                    forks: self.forks.saturating_sub(1),
                }
            })
            .collect();
        Shoot { limb, branches }
    }
}

/// The room between the starts and the tips of two that branch off.
const STARTS: f64 = 0.08 * H;
const TIPS: f64 = 0.07 * H;
/// How far a branch keeps off the middle: with its mirrored one it would be a bar across.
const MIDDLE: f64 = 0.05 * H;
/// How far from its start a branch has to be clear of everything, and of what it leaves.
const LEAVING: f64 = 0.13 * H;
const ROOTED: f64 = 0.3 * H;
/// A branch that would be stopped sooner than this is left out.
const SHORT: f64 = 0.14 * H;
const CELL: f64 = 0.1 * H;

/// A point of a limb with half its width there, and the limb.
type Taken = (Point, f64, usize);

/// What has been grown on the right side. A main root or bough is never cut; it takes the
/// best of a few turns. What branches off stops short of what is in its way: roots that close
/// a ring look like letters, twigs that meet make a dark clot, and many side by side stand like
/// a comb.
#[derive(Default)]
struct Field {
    /// Points with half their width and the limb they are of, by the cell they are in.
    cells: BTreeMap<(i32, i32), Vec<Taken>>,
    starts: Vec<Point>,
    tips: Vec<Point>,
    limbs: Vec<Limb>,
    /// The room between two limbs.
    clear: f64,
}

fn cell(p: Point) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

impl Field {
    /// Whether ink `half` wide at `p` comes too near to a limb, or to the middle, where its
    /// mirrored one comes to meet it.
    fn near(&self, p: Point, half: f64, but: Option<usize>) -> bool {
        let (x, y) = cell(p);
        but.is_none() && p[0] < half + MIDDLE
            || (x - 1..=x + 1).any(|i| {
                (y - 1..=y + 1).any(|j| {
                    self.cells.get(&(i, j)).is_some_and(|points| {
                        points.iter().any(|&(q, other, of)| {
                            Some(of) != but && distance(p, q) < half + other + self.clear
                        })
                    })
                })
            })
    }

    fn take(&mut self, limb: Limb) -> usize {
        let of = self.limbs.len();
        for (&p, &half) in limb.line.iter().zip(&limb.half) {
            self.cells.entry(cell(p)).or_default().push((p, half, of));
        }
        self.starts.push(limb.line[0]);
        self.tips.push(limb.line[limb.line.len() - 1]);
        self.limbs.push(limb);
        of
    }

    /// Grows the main root or bough that crowds the others least, and returns what branches off
    /// it.
    fn grow<T: Grow>(&mut self, main: &T, random: &mut Random) -> Vec<(T, usize)> {
        let mut best: Option<(usize, Shoot<T>)> = None;
        for _ in 0..4 {
            let shoot = main.shoot(random);
            let points = shoot.limb.line.iter().zip(&shoot.limb.half);
            let crowded = points
                .filter(|&(&p, &half)| self.near(p, half, None))
                .count();
            if best.as_ref().is_none_or(|b| crowded < b.0) {
                best = Some((crowded, shoot));
            }
        }
        best.map_or_else(Vec::new, |(_, shoot)| {
            let of = self.take(shoot.limb);
            shoot.branches.into_iter().map(|b| (b, of)).collect()
        })
    }

    /// Grows all branches, and those that leave them in turn.
    fn branch<T: Grow>(&mut self, mut branches: Vec<(T, usize)>, random: &mut Random) {
        while !branches.is_empty() {
            let mut next = Vec::new();
            for (branch, parent) in branches {
                for _ in 0..3 {
                    let Shoot { limb, branches } = branch.shoot(random);
                    if let Some(of) = self.fit(limb, parent) {
                        next.extend(branches.into_iter().map(|b| (b, of)));
                        break;
                    }
                }
            }
            branches = next;
        }
    }

    /// Takes what is left of a branch of `parent` before it comes too near to something.
    fn fit(&mut self, mut limb: Limb, parent: usize) -> Option<usize> {
        let l = along(&limb.line);
        let stop = (0..limb.line.len()).find(|&i| {
            let but = (l[i] < ROOTED).then_some(parent);
            l[i] > LEAVING && self.near(limb.line[i], limb.half[i], but)
        });
        if let Some(stop) = stop {
            if l[stop - 1] < SHORT {
                return None;
            }
            limb = tapered(limb.line[..stop].to_vec(), 2.0 * limb.half[0], 0.75);
        }
        let close = |all: &[Point], p: Point, room: f64| all.iter().any(|&q| distance(p, q) < room);
        let (start, tip) = (limb.line[0], limb.line[limb.line.len() - 1]);
        if close(&self.starts, start, STARTS) || close(&self.tips, tip, TIPS) {
            return None;
        }
        Some(self.take(limb))
    }
}

/// What the roots and boughs of one logo grow from.
pub(crate) struct Ground<'a> {
    pub page: &'a Page,
    pub look: &'a Look,
    pub build: &'a Build,
    pub knots: &'a [Knot],
    pub ties: Vec<Limb>,
    pub x: f64,
}

impl Ground<'_> {
    /// `body` with its torn edge, the roots and the boughs.
    pub(crate) fn grow(self, body: Shape, seed: u64) -> Shape {
        let body = if self.look.ragged > 0.0 {
            pen::ragged(&body, self.look.ragged * H, 0.024 * H, 0.3 * H, seed)
        } else {
            body
        };
        let mut ink: Shape = body.clone();
        let grown = self.sprout(seed);
        ink.extend(grown.iter().map(|limb| sparse(limb).contour(0.0)));
        ink.extend(self.ties.iter().map(|limb| limb.contour(0.0)));
        // A stroke goes over into a root round, without a nick.
        for knot in self.knots {
            let r = self.look.net.stem(knot.up) * H / 2.0;
            let sides: &[f64] = if knot.one { &[1.0] } else { &[-1.0, 1.0] };
            ink.extend(sides.iter().map(|side| disc([side * knot.x, knot.y], r)));
        }
        // Nothing floats free: every part holds some of a letter.
        let anchors: Vec<Point> = body
            .iter()
            .filter(|c| area(c) > 0.0)
            .filter_map(|c| c.first().copied())
            .collect();
        let mut all: Shape = parts(&ink)
            .into_iter()
            .filter(|part| {
                anchors.iter().any(|&p| {
                    contains(part, p) || part.iter().flatten().any(|&q| distance(p, q) < 0.05 * H)
                })
            })
            .flatten()
            .collect();
        // Points this close together only cost time, and all that follows takes long names.
        for c in &mut all {
            c.dedup_by(|p, q| distance(*p, *q) < 0.024 * H);
        }
        let round = if self.look.net == Net::Deep {
            0.035
        } else {
            0.05
        };
        pen::soften(&without_specks(all, 0.0006 * H * H), round * H)
    }

    /// Everything that grows, both sides.
    fn sprout(&self, seed: u64) -> Vec<Limb> {
        // Both sides draw the same numbers, so that they mirror each other.
        let right = self.side(1, seed);
        let alike = |k: &Knot| !k.one && k.point[0] == k.point[1];
        let mut all: Vec<Limb> = if self.knots.iter().all(alike) {
            right.iter().map(mirrored).collect()
        } else {
            self.side(0, seed).iter().map(mirrored).collect()
        };
        all.extend(right);
        all
    }

    /// What grows on one side, drawn on the right.
    fn side(&self, side: usize, seed: u64) -> Vec<Limb> {
        let mut limbs = Vec::new();
        for up in [false, true] {
            let mut random = Random::new(seed ^ 0x9E37 << u32::from(up));
            let mut field = Field {
                // The knit of Deep roots is close.
                clear: if self.look.net == Net::Deep {
                    0.012
                } else {
                    0.03
                } * H,
                ..Field::default()
            };
            // A foot in the middle grows to both sides, but further on one, or it would stand on
            // even prongs.
            let short = usize::from(seed.is_multiple_of(2));
            let knots = self.knots.iter().filter(|k| k.up == up).map(|k| Knot {
                x: if k.one && side == 0 { -k.x } else { k.x },
                scale: if k.one && side == short { 0.7 } else { 1.0 },
                ..*k
            });
            if up {
                let mut twigs = Vec::new();
                for (i, knot) in knots.enumerate() {
                    twigs.extend(field.grow(&self.bough(&knot, i), &mut random));
                }
                field.branch(twigs, &mut random);
            } else if self.look.net == Net::Deep && self.page.slots.len() > 1 {
                let mut twigs = Vec::new();
                for (i, knot) in knots.enumerate() {
                    twigs.extend(self.runner(&knot, i, &mut random, &mut field));
                }
                field.branch(twigs, &mut random);
            } else {
                let mut sides = Vec::new();
                for (i, knot) in knots.enumerate() {
                    for root in self.roots(&knot, i, knot.point[side]) {
                        sides.extend(field.grow(&root, &mut random));
                    }
                }
                field.branch(sides, &mut random);
            }
            limbs.extend(field.limbs);
        }
        limbs
    }

    /// The ground that the roots go down to: how much deeper it is for a knot than for the
    /// lowest.
    fn drop(&self, knot: &Knot) -> f64 {
        let below = self.knots.iter().filter(|k| !k.up);
        below.map(|k| k.y).fold(knot.y, f64::max) - knot.y
    }

    /// How far out a knot is, up to the edge of the word.
    fn out(&self, knot: &Knot) -> f64 {
        (knot.x.abs() / self.page.half).min(1.0)
    }

    /// How much is grown at this place of the slider, from a little to all.
    fn grown(&self) -> f64 {
        lerp(0.0, 0.7, smooth(self.x, 0.0, 0.5)) + 0.85 * smooth(self.x, 0.5, 1.0)
    }

    /// The side roots that come on top towards the end of the slider.
    fn more(&self) -> usize {
        usize::from(self.x > 0.6) + usize::from(self.x > 0.85)
    }

    /// The two roots of a tree from a knot: a long one that runs outwards and a short one that
    /// goes down.
    fn roots(&self, knot: &Knot, i: usize, point: bool) -> Vec<Root> {
        let u = self.out(knot);
        // Flat under its neighbours a long one would strike them out.
        let short = if point && u < 0.6 { 0.65 } else { 1.0 };
        let long = short
            * knot.scale
            * (lerp(0.95, 1.25, u) * lerp(0.35, 1.0, self.grown()) * self.build.reach[1] * H
                + 0.8 * self.drop(knot));
        let main = Root {
            from: [knot.x, knot.y],
            angle: if point { 1.35 } else { 0.15 + 0.35 * u },
            turn: if point { 1.15 } else { 0.55 + 0.75 * u } + self.build.lean,
            long,
            // A letter by itself has no knit under it, but the roots of a tree.
            width: self.look.net.stem(false).max(0.11) * H * if point { 0.75 } else { 1.0 },
            sides: 3 + usize::from(u > 0.6) + self.more(),
            forks: usize::from(self.x > 0.35) + usize::from(self.x > 0.85),
        };
        if knot.one {
            // One on each side, right from the foot: no stalk first.
            return vec![Root {
                angle: if point { 1.35 } else { 0.55 },
                turn: if point { 1.15 } else { 0.75 },
                ..main
            }];
        }
        let short = Root {
            angle: if point { -1.35 } else { -0.25 },
            turn: 0.15 * u - 0.1,
            long: 0.62 * long * [1.0, 0.7][(i + self.build.shift[1]) % 2],
            width: 0.75 * main.width,
            sides: 2,
            ..main
        };
        vec![main, short]
    }

    /// The bough over a knot, free: no arch ties them together over the word.
    fn bough(&self, knot: &Knot, i: usize) -> Bough {
        let u = self.out(knot);
        let grown = self.grown();
        // The short ones stop growing early, or they close to rings with their neighbours.
        let turn = if i == 0 {
            0
        } else {
            1 + (i + self.build.shift[0]) % 3
        };
        let grown = if turn % 2 == 1 { grown.min(0.6) } else { grown };
        let long = [1.0, 0.5, 0.8, 0.42][turn] * lerp(0.3, 1.0, grown) * self.build.reach[0];
        Bough {
            from: [knot.x, knot.y],
            way: [0.25 + 0.6 * u * u, -1.0],
            long: long * H,
            width: 1.15 * self.look.net.stem(true) * H,
            // A short one forks once, cleanly.
            forks: if self.x < 0.35 || long < 0.5 { 1 } else { 2 },
            pull: [0.5 * u - 0.15, -0.15],
        }
    }

    /// The root of Deep roots: it runs in under the word and knits there with the others. What
    /// branches off it.
    fn runner(
        &self,
        knot: &Knot,
        i: usize,
        random: &mut Random,
        field: &mut Field,
    ) -> Vec<(Bough, usize)> {
        let half = self.page.half;
        let u = self.out(knot);
        let wild = self.grown();
        // Under a wide word they run deeper, or they lie flat along it.
        let deep = lerp(0.35, 1.25, wild.min(0.7 + 0.4 * (wild - 0.7)))
            * (half / (1.8 * H)).clamp(0.8, 1.25)
            * (1.0 - 0.35 * u)
            * self.build.reach[1]
            * random.between(0.9, 1.1)
            * H
            + self.drop(knot);
        let (a, y) = (knot.x, knot.y);
        // The outermost runs on past the middle and holds the others; the rest by turns.
        let over = 0.13
            * half
            * if i == 0 || (i + self.build.shift[1]).is_multiple_of(2) {
                -1.0
            } else {
                0.8
            }
            * (0.3 + u);
        // Two that part from a foot in the middle, or it would make a cross with its twigs.
        let end = if knot.one {
            a + 0.55 * knot.scale * H
        } else {
            a * 0.12 + over
        };
        // Two close beside the middle bow out, or they look like one stake.
        let bow = 0.12 * H * smooth(a, 0.35 * H, 0.1 * H);
        // Between a round bowl and a straight line.
        let way: Vec<Point> = (0..=6)
            .map(|k| {
                let t = f64::from(k) / 6.0;
                let turn = t * std::f64::consts::FRAC_PI_2;
                let (down, inward) = (libm::sin(turn), 1.0 - libm::cos(turn));
                let wave = if k == 0 || k == 6 {
                    0.0
                } else {
                    random.between(-0.03, 0.03) * H
                };
                [
                    lerp(a, end, lerp(t, inward, 0.6)) + bow * libm::sin(2.0 * turn) + wave,
                    y + deep * lerp(t, down, 0.6) - wave,
                ]
            })
            .collect();
        let width = 1.15 * self.look.net.stem(false) * H;
        let limb = tapered(relaxed(&through(&way, STEP), 5), width, 0.75);
        let count = limb.line.len();
        let many = 2 + (2.6 * wild) as usize;
        let twigs: Vec<Bough> = (0..many)
            .filter_map(|k| {
                let t = (k as f64 + random.between(0.3, 0.9)) / many as f64 * 0.92;
                let j = ((t * count as f64) as usize).clamp(1, count - 2);
                let turn = if k % 2 == 0 { 1.0 } else { -1.0 };
                let from = limb.line[j];
                let mut way = rotate(heading(&limb.line, j), turn * random.between(0.5, 0.9));
                if from[0].abs() < 0.25 * H {
                    // Beside the middle twigs only fan out downwards, low in the knit: with
                    // their mirrored ones they make a cross of a runner.
                    if t < 0.6 {
                        return None;
                    }
                    way = rotate([0.0, 1.0], -random.between(0.25, 0.9));
                }
                Some(Bough {
                    from,
                    way,
                    long: random.between(0.22, 0.45) * H,
                    width: width * lerp(0.75, 0.4, t),
                    forks: 1 + usize::from(self.x > 0.85),
                    pull: [0.0, if from[0].abs() < 0.25 * H { 1.0 } else { 0.0 }],
                })
            })
            .collect();
        let of = field.take(limb);
        twigs.into_iter().map(|t| (t, of)).collect()
    }
}

fn mirrored(limb: &Limb) -> Limb {
    Limb {
        line: limb.line.iter().map(|p| [-p[0], p[1]]).collect(),
        half: limb.half.clone(),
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
    (0..16)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 16.0;
            add(at, [r * libm::cos(a), r * libm::sin(a)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::growth::plan;
    use crate::metal::layout::place;
    use crate::metal::look::{DEEP_ROOTS, TREE, TREE_ROOTS};

    const ROOTS: [Look; 3] = [DEEP_ROOTS, TREE, TREE_ROOTS];
    const X: f64 = 0.5;

    /// The page of `name`, its knots and ties, and the roots and boughs without the letters.
    fn sprouted(name: &str, look: &Look, seed: u64) -> (Page, Vec<Knot>, Vec<Limb>, Vec<Limb>) {
        let page = place(name, look, X).expect("a name of known letters");
        let build = look.builds[(seed % 6) as usize];
        let how = (look, &build);
        let lines: Lines = page
            .slots
            .iter()
            .map(|slot| {
                let warp = |&p: &Point| page.warp(slot, p, how, X, false);
                let strokes = slot.glyph.strokes.iter();
                strokes
                    .map(|s| s.points.iter().map(warp).collect())
                    .collect()
            })
            .collect();
        let planned = plan(&page, &lines, how, X, &mut Random::new(seed));
        let ground = Ground {
            page: &page,
            look,
            build: &build,
            knots: &planned.knots,
            ties: Vec::new(),
            x: X,
        };
        let limbs = ground.sprout(seed);
        (page, planned.knots, planned.ties, limbs)
    }

    fn long(limb: &Limb) -> f64 {
        along(&limb.line)[limb.line.len() - 1]
    }

    fn end(limb: &Limb) -> Point {
        limb.line[limb.line.len() - 1]
    }

    /// The outer letters most of all: a side of the word that ends bare looks cut off.
    #[test]
    fn roots_start_under_every_outer_letter() {
        for look in ROOTS {
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
                for name in [
                    format!("{c}OA"),
                    format!("OA{c}"),
                    format!("M{c}"),
                    c.into(),
                ] {
                    let (page, _, _, limbs) = sprouted(&name, &look, 1);
                    let last = page.slots.len() - 1;
                    for i in [0, last] {
                        let slot = &page.slots[i];
                        let under = limbs.iter().any(|root| {
                            let [x, y] = root.line[0];
                            y > 0.4 * H
                                && x > slot.left - 0.15 * H
                                && x < slot.left + slot.width + 0.15 * H
                        });
                        assert!(under, "{name}: letter {i} of {:?}", look.net);
                    }
                }
            }
        }
    }

    #[test]
    fn every_large_letter_of_a_wide_word_stands_on_a_root() {
        for name in ["Hammer", "Bardok", "Neph", "Murkwell"] {
            let (page, knots, ..) = sprouted(name, &DEEP_ROOTS, 1);
            for (i, slot) in page.slots.iter().enumerate() {
                let under = knots.iter().any(|k| {
                    [-k.x, k.x].iter().any(|x| {
                        (slot.left - 0.15 * H..slot.left + slot.width + 0.15 * H).contains(x)
                    })
                });
                assert!(under, "{name}: letter {i}");
            }
        }
    }

    #[test]
    fn neither_side_of_the_word_ends_bare() {
        for look in ROOTS {
            for name in ["Thorne Abbot", "The Low Mire", "Murkwell", "Winter Mill"] {
                let (page, knots, ..) = sprouted(name, &look, 1);
                let down = knots.iter().filter(|k| !k.up).map(|k| k.x.abs());
                let out = down.fold(0.0, f64::max) / page.half;
                assert!(out > 0.85, "{name}: bare from {out:.2} on");
            }
        }
    }

    /// The knots stand on both sides alike, and so does what grows from them.
    #[test]
    fn the_two_sides_mirror_each_other() {
        for look in ROOTS {
            for name in ["Kettle", "Lime Gravity", "Bell", "Old Field", "Quill"] {
                for seed in 0..3 {
                    let (_, _, _, limbs) = sprouted(name, &look, seed);
                    let mut sum = [0.0, 0.0];
                    for limb in &limbs {
                        let [x, _] = limb.line[limb.line.len() / 2];
                        sum[usize::from(x > 0.0)] += long(limb);
                    }
                    let share = sum[0] / (sum[0] + sum[1]);
                    assert!(
                        (0.4..0.6).contains(&share),
                        "{name} seed {seed}: {share:.2} on the left"
                    );
                }
            }
        }
    }

    /// Two or three even straight prongs under a stem are a rune or a trident.
    #[test]
    fn no_letter_by_itself_stands_on_even_prongs() {
        for look in ROOTS {
            for name in ["I", "T", "Y", "1", "7"] {
                for seed in 0..6 {
                    let (_, _, _, limbs) = sprouted(name, &look, seed);
                    let mut feet: Vec<f64> = limbs
                        .iter()
                        .filter(|l| l.line[0][1] > 0.4 * H && l.line[0] == limbs[0].line[0])
                        .map(long)
                        .collect();
                    if feet.len() < 2 {
                        // The other side starts at the same foot, counted from the right.
                        feet = limbs.iter().map(long).collect();
                    }
                    feet.sort_by(|a, b| b.total_cmp(a));
                    assert!(feet[1] < 0.8 * feet[0], "{name} seed {seed}: {feet:?}");
                }
            }
        }
    }

    /// A stalk under the point of a V makes a Y of it, one under a ring a Q.
    #[test]
    fn a_v_has_no_stalk_and_a_ring_none_in_its_middle() {
        for look in ROOTS {
            let (_, knots, ..) = sprouted("V", &look, 1);
            let foot = knots.iter().find(|k| !k.up).expect("a V has a root");
            let (page, ..) = sprouted("V", &look, 1);
            assert!(foot.point.contains(&true) && foot.y < page.rows[0].bottom + 0.08 * H);
            for name in ["O", "0", "Q", "U"] {
                let (_, knots, ..) = sprouted(name, &look, 1);
                let down: Vec<&Knot> = knots.iter().filter(|k| !k.up).collect();
                assert!(down.iter().all(|k| !k.one && k.x > 0.04 * H), "{name}");
                assert!(!down.is_empty(), "{name}");
            }
        }
    }

    /// The runners of the middle letters go down nearly as far as those of the outer ones, or
    /// the word stands over an empty bowl; the outermost hold the knit together.
    #[test]
    fn deep_roots_meet_low_under_the_middle() {
        for name in ["Hammer", "Gesishel", "Lime Gravity", "Bardok"] {
            for seed in 0..6 {
                let (page, knots, _, limbs) = sprouted(name, &DEEP_ROOTS, seed);
                let top = knots.iter().map(|k| k.y).fold(f64::MIN, f64::max);
                let runners: Vec<&Limb> = limbs
                    .iter()
                    .filter(|l| {
                        let [x, y] = l.line[0];
                        knots
                            .iter()
                            .any(|k| (k.x - x.abs()).abs() < 1.0 && (k.y - y).abs() < 1.0)
                    })
                    .collect();
                assert_eq!(runners.len(), 2 * knots.len(), "{name} seed {seed}");
                let deepest = runners.iter().map(|l| end(l)[1]).fold(f64::MIN, f64::max);
                for l in runners {
                    let share = (end(l)[1] - top) / (deepest - top);
                    assert!(share > 0.45, "{name} seed {seed}: only {share:.2} as deep");
                    let inward = end(l)[0].abs() < 0.45 * page.half;
                    assert!(inward, "{name} seed {seed}: ends at {:?}", end(l));
                    if (l.line[0][0].abs() - knots[0].x).abs() < 1.0 {
                        assert!(l.line[0][0] * end(l)[0] < 0.0, "{name}: past the middle");
                    }
                }
            }
        }
    }

    /// With its mirrored one it would make a cross of the runner beside the middle.
    #[test]
    fn no_twig_leaves_sideways_beside_the_middle_of_deep_roots() {
        for name in ["MIN", "SOS", "MTN", "Fox", "Gesishel"] {
            for seed in 0..6 {
                let (_, knots, _, limbs) = sprouted(name, &DEEP_ROOTS, seed);
                let main = |l: &Limb| {
                    let [x, y] = l.line[0];
                    knots
                        .iter()
                        .any(|k| (k.x - x.abs()).abs() < 1.0 && (k.y - y).abs() < 1.0)
                };
                let runners: Vec<&Limb> = limbs.iter().filter(|l| main(l)).collect();
                for l in &limbs {
                    let from = l.line[0];
                    let leaves = runners.iter().any(|r| r.line[1..].contains(&from));
                    if from[0].abs() < 0.2 * H && leaves {
                        let way = sub(l.line[l.line.len() / 3], l.line[0]);
                        assert!(way[1] > 0.0, "{name} seed {seed}: {way:?}");
                        let top = knots.iter().map(|k| k.y).fold(f64::MIN, f64::max);
                        let low = runners.iter().map(|r| end(r)[1]).fold(f64::MIN, f64::max);
                        let deep = (from[1] - top) / (low - top);
                        assert!(deep > 0.5, "{name} seed {seed}: at {deep:.2} of the depth");
                    }
                }
            }
        }
    }

    /// No knob, no waist and no blunt end: a tie, or a stretched stroke, arrives as wide as the
    /// root leaves, and all that grows gets thinner all along and ends in a point.
    #[test]
    fn a_root_carries_the_stroke_on_and_runs_out_into_a_point() {
        for look in ROOTS {
            for name in ["Gesishel", "Fox", "Thorne", "SOS"] {
                let (_, _, ties, limbs) = sprouted(name, &look, 2);
                for tie in &ties {
                    let stem = look.net.stem(end(tie)[1] < 0.4 * H) * H;
                    let last = 2.0 * tie.half[tie.half.len() - 1];
                    assert!((last - stem).abs() < 0.01 * H, "{name}: {last:.0}");
                    let least = tie.half.iter().copied().fold(f64::MAX, f64::min);
                    assert!(
                        least >= tie.half[0].min(last / 2.0) - 1e-9,
                        "{name}: a waist"
                    );
                }
                for l in &limbs {
                    assert!(l.half.windows(2).all(|w| w[1] <= w[0] + 1e-9), "{name}");
                    assert!(l.half[l.half.len() - 1] < 0.004 * H, "{name}");
                    let first = 2.0 * l.half[0];
                    let stem = look.net.stem(l.line[0][1] < 0.4 * H) * H;
                    assert!(first < 1.3 * stem, "{name}: a knob of {first:.0}");
                }
            }
        }
    }

    fn twig(from: Point, to: Point) -> Limb {
        tapered(through(&[from, to], STEP), 30.0, 0.9)
    }

    /// Side roots at even small steps stand like a comb, and twigs that meet make a clot.
    #[test]
    fn two_twigs_neither_start_nor_end_close_beside_each_other() {
        let mut field = Field::default();
        let main = field.take(twig([100.0, 0.0], [600.0, 0.0]));
        let mut fit = |from, to| field.fit(twig(from, to), main).is_some();
        assert!(fit([200.0, 0.0], [300.0, 200.0]));
        assert!(!fit([200.0 + STARTS / 2.0, 0.0], [450.0, 250.0]), "start");
        assert!(!fit([400.0, 0.0], [300.0 + TIPS / 2.0, 200.0]), "tip");
        assert!(fit([400.0, 0.0], [500.0, 200.0]));
    }

    #[test]
    fn a_side_root_stops_short_of_another_and_of_the_middle() {
        let mut field = Field::default();
        let main = field.take(twig([100.0, 0.0], [600.0, 0.0]));
        field.take(twig([300.0, 50.0], [300.0, 400.0]));
        let of = field.fit(twig([500.0, 0.0], [150.0, 350.0]), main);
        assert!(end(&field.limbs[of.expect("long enough")])[0] > 300.0);
        let of = field.fit(twig([200.0, 0.0], [-100.0, 200.0]), main);
        assert!(end(&field.limbs[of.expect("long enough")])[0] > 0.0);
    }
}
