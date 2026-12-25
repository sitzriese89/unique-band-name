//! Growth: which ends of the strokes run on into blades and where their tips go, and the
//! strokes as limbs of the pen. A blade is always the letter's own stroke carried on.
//!
//! Ends left and right of the middle are paired and grow alike. All blades of an edge bend the
//! same way, outwards, so that no stroke ends in two opposite hooks, as a rune would.

use crate::geom::{Point, add, distance, mul, sub, unit};
use crate::random::Random;

use super::H;
use super::glyphs::{Stroke, Sweep, Tip};
use super::layout::{Page, Slot};
use super::look::{Build, Look, Net};
use super::pen::{Limb, along, bezier, heading, lerp, relaxed, smooth, taper, through};

/// The space between points of a drawn line.
pub(crate) const STEP: f64 = 0.028 * H;

/// Letters that a long blade below would turn into something else: a sword, a cross, a Y,
/// a p or a q.
const NO_SPEAR: &str = "TVCGOQSJ03689";

/// The middle lines of all strokes in the logo, by letter and stroke.
pub(crate) type Lines = Vec<Vec<Vec<Point>>>;

/// What an end of a stroke does.
#[derive(Debug, Clone, Default)]
pub(crate) enum Growth {
    #[default]
    Bare,
    /// It runs on into a blade with its tip here.
    Blade(Point),
    /// It drops its last `drop` points and goes on along `way`, under the word.
    Sweep { drop: usize, way: Vec<Point> },
    /// It bends to this point, where a root or a bough takes over.
    Knot(Point),
}

/// Where roots or boughs start: given for the right side of the middle.
#[derive(Debug, Clone)]
pub(crate) struct Knot {
    pub at: Point,
    pub up: bool,
    /// Grown on both sides of the middle, or only on this one (-1 left, 1 right).
    pub side: Option<f64>,
    /// Where no stroke bends to it on one side, it is tied to the ink of a letter from here.
    pub ties: Vec<Point>,
}

/// What grows from the start and the end of every stroke, by letter and stroke.
pub(crate) type Plan = Vec<Vec<[Growth; 2]>>;

#[derive(Debug, Clone, Copy)]
struct End {
    slot: usize,
    stroke: usize,
    end: usize,
    at: Point,
    up: bool,
}

/// Partners along an edge of the word: how far from the middle, how high, and their letters,
/// left and right.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Partners {
    pub far: f64,
    pub y: f64,
    pub up: bool,
    pub letters: [usize; 2],
}

pub(crate) struct Planned {
    pub plan: Plan,
    /// Long blades that are no stroke carried on but spring from beside a foot: the letter,
    /// the line, and whether it is a heel.
    pub beaks: Vec<(usize, Vec<Point>, bool)>,
    pub partners: Vec<Partners>,
    pub knots: Vec<Knot>,
    /// Whether a stem carries the spear.
    pub spear: bool,
}

/// What the slider makes of the length of a blade.
pub(crate) fn grown(x: f64) -> f64 {
    lerp(0.22, 1.0, smooth(x, 0.0, 0.5)) + 0.7 * smooth(x, 0.5, 1.0)
}

/// The ends that may grow.
fn ends(page: &Page, lines: &Lines) -> Vec<End> {
    let mut ends = Vec::new();
    for (s, slot) in page.slots.iter().enumerate() {
        for (k, stroke) in slot.glyph.strokes.iter().enumerate() {
            let line = &lines[s][k];
            let n = line.len();
            for (end, &tip) in stroke.ends.iter().enumerate() {
                let at = line[if end == 0 { 0 } else { n - 1 }];
                let up = match tip {
                    Tip::Up => true,
                    Tip::Down => false,
                    // A horn grows on the outside of the word only.
                    Tip::Horn => {
                        let right = at[0] > slot.middle();
                        if (right && !slot.last) || (!right && !slot.first) {
                            continue;
                        }
                        let points = &stroke.points;
                        end == 0 || points[1][1] < 0.2 && points[points.len() - 2][1] < 0.2
                    }
                    Tip::Short | Tip::Joined | Tip::Cut | Tip::Round => continue,
                };
                ends.push(End {
                    slot: s,
                    stroke: k,
                    end,
                    at,
                    up,
                });
            }
        }
    }
    ends
}

/// The long blades of the first and the last letter in under the word. Both or neither: one
/// alone would look broken.
fn sweeps(
    page: &Page,
    lines: &Lines,
    ends: &[End],
    (look, build): (&Look, &Build),
    x: f64,
    planned: &mut Planned,
) {
    let frame = smooth(x, 0.05, 0.4);
    let shape = smooth(x, 0.0, 0.45);
    let reach = look.under * build.under * (1.0 + look.surge * smooth(x, 0.6, 1.0));
    if reach <= 0.0 || frame <= 0.05 {
        return;
    }
    let row = page.rows.len() - 1;
    let edge = page.rows[row].bottom;
    type Way = (usize, usize, usize, Option<Sweep>);
    let outer: Vec<Way> = page
        .slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.row == row && (slot.first || slot.last))
        .filter_map(|(s, slot)| {
            // A letter that is turned over has its first and last sides exchanged.
            let first = slot.first != slot.flip;
            let own = slot
                .glyph
                .sweeps
                .iter()
                .find(|w| !w.over && w.first == first);
            match own {
                Some(w) => Some((s, w.stroke, w.end, Some(*w))),
                None => ends
                    .iter()
                    .filter(|e| e.slot == s && !e.up)
                    .max_by(|a, b| a.at[0].abs().total_cmp(&b.at[0].abs()))
                    .map(|e| (s, e.stroke, e.end, None)),
            }
        })
        .collect();
    if outer.len() != 2 {
        return;
    }
    for (s, stroke, end, own) in outer {
        let slot: &Slot = &page.slots[s];
        let side = if slot.first { -1.0 } else { 1.0 };
        let drop = own.map_or(0, |w| w.drop);
        // It keeps along the edge of the word and draws away from it towards its tip.
        let line = &lines[s][stroke];
        let last = line.len() - 1;
        let keep = if drop == 9 { 0 } else { drop };
        let (from, before) = if end == 0 {
            (line[keep], line[keep + 1])
        } else {
            (line[last - keep], line[last - keep - 1])
        };
        let to = page.half * (1.0 - (look.sweep_to + build.sweep_to) * lerp(0.55, 1.0, frame));
        let start = from[0] * side - 0.28 * H;
        let at = |d: f64, t: f64| {
            let u = (d / page.half).clamp(0.0, 1.15);
            let deep = lerp(0.13, reach * lerp(0.6, 1.0, frame), libm::pow(t, 1.3));
            [side * d, edge + H * ((look.bottom)(u) * shape + deep)]
        };
        let path: Vec<Point> = (0..=14)
            .map(|i| {
                let t = f64::from(i) / 14.0;
                at(lerp(start, to, t), t)
            })
            .collect();
        // From a leg it springs off beside the heel, which ends in a point of its own.
        let heel = own.is_none();
        let going = if drop == 9 || heel {
            [-0.25 * side, 1.0]
        } else {
            unit(sub(from, before))
        };
        let l = distance(from, path[0]);
        let ahead = unit(sub(path[1], path[0]));
        let mut way = bezier(
            [
                from,
                add(from, mul(going, 0.6 * l)),
                sub(path[0], mul(ahead, 0.5 * l)),
                path[0],
            ],
            STEP,
        );
        way.extend(path.into_iter().skip(1));
        if drop == 9 || heel {
            way.insert(0, from);
            planned.beaks.push((s, way, heel));
            if heel {
                let long = 0.24 * lerp(0.4, 1.0, frame) * H;
                let lean = (side * (from[0] - before[0]) / (from[1] - before[1]).abs().max(1.0))
                    .clamp(-0.1, 0.45);
                let tip = [from[0] + side * long * (lean + 0.12), from[1] + long];
                planned.plan[s][stroke][end] = Growth::Blade(tip);
            }
        } else {
            planned.plan[s][stroke][end] = Growth::Sweep { drop, way };
        }
    }
}

/// Ends of one edge that stand about as far from the middle, one of each side, from the rim
/// inwards.
fn pairs(mut sides: [Vec<End>; 2]) -> Vec<(End, Option<End>)> {
    for side in &mut sides {
        side.sort_by(|a, b| b.at[0].abs().total_cmp(&a.at[0].abs()));
    }
    let [left, right] = sides;
    let mut used = vec![false; right.len()];
    let mut pairs = Vec::new();
    for a in left {
        let off = |j: usize| (right[j].at[0] + a.at[0]).abs();
        let best = (0..right.len())
            .filter(|&j| !used[j] && off(j) < 0.4 * H)
            .min_by(|&i, &j| off(i).total_cmp(&off(j)));
        if let Some(j) = best {
            used[j] = true;
        }
        pairs.push((a, best.map(|j| right[j])));
    }
    let alone = right.iter().zip(used).filter(|(_, used)| !used);
    pairs.extend(alone.map(|(&b, _)| (b, None)));
    pairs.sort_by(|a, b| b.0.at[0].abs().total_cmp(&a.0.at[0].abs()));
    pairs
}

fn far(pair: &(End, Option<End>)) -> f64 {
    let a = pair.0.at[0].abs();
    pair.1.map_or(a, |b| (a + b.at[0].abs()) / 2.0)
}

/// Where a blade would go by itself: the way its stroke was going, outwards from the middle,
/// of its way up or down.
fn drift(lines: &Lines, e: End) -> f64 {
    let line = &lines[e.slot][e.stroke];
    let n = line.len();
    let (p, q) = if e.end == 0 {
        (line[1], line[0])
    } else {
        (line[n - 2], line[n - 1])
    };
    let side = if e.at[0] < 0.0 { -1.0 } else { 1.0 };
    (side * (q[0] - p[0]) / (q[1] - p[1]).abs().max(1.0)).clamp(-0.5, 0.5)
}

/// The plan of all blades.
pub(crate) fn plan(
    page: &Page,
    lines: &Lines,
    (look, build): (&Look, &Build),
    x: f64,
    random: &mut Random,
) -> Planned {
    let mut planned = Planned {
        plan: lines
            .iter()
            .map(|l| vec![<[Growth; 2]>::default(); l.len()])
            .collect(),
        beaks: Vec::new(),
        partners: Vec::new(),
        knots: Vec::new(),
        spear: false,
    };
    let ends = ends(page, lines);
    sweeps(page, lines, &ends, (look, build), x, &mut planned);
    let alone = page.slots.len() == 1;
    let wild = smooth(x, 0.5, 1.0);
    let end_row = page.rows.len() - 1;
    for up in [true, false] {
        let comb = if up { look.up } else { look.down };
        let shift = build.shift[usize::from(!up)];
        let scale = build.reach[usize::from(!up)];
        let sign = if up { -1.0 } else { 1.0 };
        for row in 0..page.rows.len() {
            if page.rows[row].small {
                continue;
            }
            let outer = if up { row == 0 } else { row == end_row };
            let mut sides: [Vec<End>; 2] = [Vec::new(), Vec::new()];
            for &e in &ends {
                let slot = &page.slots[e.slot];
                let free = matches!(planned.plan[e.slot][e.stroke][e.end], Growth::Bare);
                // A long tail under an O would make a Q of it, one under a U a y.
                let tail = !up && look.net == Net::None && "OU".contains(slot.letter.base);
                let bare = look.net.knots(up) && outer && !takes(page, e.slot, up);
                if e.up == up && slot.row == row && !slot.plain() && !tail && !bare && free {
                    sides[usize::from(e.at[0] > 0.0)].push(e);
                }
            }
            let pairs = pairs(sides);
            if outer && look.net.knots(up) {
                // Two roots of one letter that knit would close a ring under it, as a rune.
                if x > 0.0 && !(look.net == Net::Deep && page.slots.len() == 1) {
                    knot(page, lines, row, up, look.net, pairs, &mut planned);
                }
                continue;
            }
            if outer {
                planned.partners.extend(pairs.iter().filter_map(|&(a, b)| {
                    let b = b?;
                    let y = if up {
                        a.at[1].min(b.at[1])
                    } else {
                        a.at[1].max(b.at[1])
                    };
                    Some(Partners {
                        far: far(&(a, Some(b))),
                        y,
                        up,
                        letters: [a.slot, b.slot],
                    })
                }));
            }
            let inmost = pairs.iter().map(far).fold(f64::MAX, f64::min);
            let spear = !up && outer && look.pendant > 0.0 && !alone && x > 0.15;
            let mut beat = shift;
            for pair in pairs {
                let (a, b) = pair;
                let far = far(&pair);
                let u = (far / page.half).min(1.0);
                let pick = comb.beat[beat % comb.beat.len()];
                let mut long = (comb.reach)(u)
                    * scale
                    * lerp(pick, pick.max(0.5), wild)
                    * random.between(0.9, 1.1);
                if b.is_some() {
                    beat += 1;
                } else {
                    // Without a partner an end stays short, unless it stands in the middle.
                    long = long.min(0.12);
                }
                if !outer {
                    long = if beat.is_multiple_of(2) { 0.12 } else { 0.0 };
                }
                let both = [Some(a), b];
                let carries = both
                    .iter()
                    .flatten()
                    .all(|e| !NO_SPEAR.contains(page.slots[e.slot].letter.base));
                let middle = spear
                    && !planned.spear
                    && carries
                    && far <= inmost
                    && far < if b.is_some() { 0.5 } else { 0.16 } * H;
                if middle {
                    planned.spear = true;
                    long = look.pendant * lerp(1.1, 1.0, smooth(x, 0.15, 0.5));
                } else if spear && far - inmost < 0.45 * H && inmost < 0.5 * H {
                    // Next to the spear they stay short, or the three make a fork.
                    long = long.min(0.1);
                }
                let long = long * grown(x) * (1.0 + look.surge * smooth(x, 0.6, 1.0)) * H;
                if long < 0.03 * H {
                    continue;
                }
                let lean = b.map_or(drift(lines, a), |b| {
                    (drift(lines, a) + drift(lines, b)) / 2.0
                }) * 0.6
                    + (look.lean + build.lean) * u;
                for e in both.into_iter().flatten() {
                    let side = if e.at[0] < 0.0 { -1.0 } else { 1.0 };
                    let horn = page.slots[e.slot].glyph.strokes[e.stroke].ends[e.end] == Tip::Horn;
                    let level = b.map_or(e.at[1], |b| {
                        if up {
                            a.at[1].min(b.at[1])
                        } else {
                            a.at[1].max(b.at[1])
                        }
                    });
                    let tip = if horn {
                        [e.at[0] + side * long * 0.45, e.at[1] + sign * long * 0.55]
                    } else if middle {
                        // Two into one point; one alone goes straight down.
                        let x = if b.is_some() { 0.0 } else { e.at[0] };
                        [x, level + sign * long]
                    } else if b.is_none() {
                        [e.at[0] + side * long * lean, e.at[1] + sign * long]
                    } else {
                        [side * (far + long * lean), level + sign * long]
                    };
                    planned.plan[e.slot][e.stroke][e.end] = Growth::Blade(tip);
                }
            }
        }
    }
    planned
}

/// Whether roots, or boughs when `up`, may grow from the letter of a slot without making
/// something else of it.
///
/// Never from under the point of a V, W or Y or the middle of a T: with a root there they are
/// other letters or a cross. A root makes a J of an I, and under an O or a U a Q or a y. No
/// boughs on an I, T or Y, where a lone stem with arms is a rune, nor on an S, which with
/// jagged ends reads as a bolt.
fn takes(page: &Page, slot: usize, up: bool) -> bool {
    let base = page.slots[slot].letter.base;
    // A stem with a bow or a foot to its right: a root on the right of the middle makes a K,
    // a p or a b of it, so only one left of the middle carries roots.
    if !up && corner(base) {
        return page.slots[slot].middle() < 0.0;
    }
    !if up { "ITYS" } else { "IJVWYTOQUS0" }.contains(base)
}

/// Whether the foot of the stem is a corner, where a bow or a foot bar leaves. The stem stays
/// there, and the root springs from the corner: a stem that went on below it would make a p of
/// a D and an F of a C.
fn corner(base: char) -> bool {
    "BCDEL".contains(base)
}

/// The letters without an end at their foot that a root may still spring from.
const ROUND: &str = "SCJZ";

/// So far apart at least are two knots along an edge, in letter heights: boughs, which are
/// thin, stand closer than the roots of a tree.
fn apart(net: Net, up: bool) -> f64 {
    if net == Net::Deep {
        0.2
    } else if up {
        0.27
    } else {
        0.34
    }
}

/// The knots of one edge of a row: partners bend to one point left and right of the middle.
/// Where the whole edge has no partners, single ends do so on their own side; where it has no
/// end at all, the outer letters stand on something that grows from beside their lowest ink.
fn knot(
    page: &Page,
    lines: &Lines,
    row: usize,
    up: bool,
    net: Net,
    pairs: Vec<(End, Option<End>)>,
    planned: &mut Planned,
) {
    let sign = if up { -1.0 } else { 1.0 };
    let paired = pairs.iter().any(|p| p.1.is_some());
    // Two boughs close beside the middle would look like one arm with a hand.
    let least = if up { 0.25 } else { 0.05 };
    let mut taken: Vec<(f64, f64)> = Vec::new();
    // Where every partner and tie fails, single ends grow after all, or a whole edge is bare.
    for both in [paired, false] {
        if !taken.is_empty() {
            break;
        }
        for &pair in &pairs {
            let (a, b) = pair;
            let far = far(&pair);
            let side = b.is_none().then(|| if a.at[0] < 0.0 { -1.0 } else { 1.0 });
            if far < least * H
                || taken.iter().any(|&(f, s)| {
                    side.unwrap_or(s) == s && libm::fabs(f - far) < apart(net, up) * H
                })
            {
                continue;
            }
            taken.push((far, side.unwrap_or(1.0)));
            let level = b.map_or(a.at[1], |b| {
                if up {
                    a.at[1].min(b.at[1])
                } else {
                    a.at[1].max(b.at[1])
                }
            });
            let at = [far, level + sign * 0.14 * H];
            // Where the whole edge has partners somewhere, a single end gets a tie to the letter
            // that stands where its partner would be.
            let mut ties = Vec::new();
            if b.is_none() {
                let target = [if a.at[0] < 0.0 { far } else { -far }, level];
                let tie = tied(page, lines, row, up, target);
                if both && tie.is_none() {
                    taken.pop();
                    continue;
                }
                ties.extend(tie);
            }
            let side = side.filter(|_| !both && ties.is_empty());
            for e in [Some(a), b].into_iter().flatten() {
                let side = if e.at[0] < 0.0 { -1.0 } else { 1.0 };
                if !up && corner(page.slots[e.slot].letter.base) {
                    ties.push(e.at);
                } else {
                    planned.plan[e.slot][e.stroke][e.end] = Growth::Knot([side * far, at[1]]);
                }
            }
            planned.knots.push(Knot { at, up, side, ties });
        }
    }
    if taken.is_empty() {
        for (s, slot) in page.slots.iter().enumerate() {
            let may = if up {
                takes(page, s, up)
            } else {
                ROUND.contains(slot.letter.base)
            };
            if slot.row != row || !(slot.first || slot.last) || !may {
                continue;
            }
            let side = if slot.first { -1.0 } else { 1.0 };
            // Far out, and low or high.
            let score = |p: &Point| sign * p[1] + 0.5 * side * p[0];
            if let Some(&p) = lines[s]
                .iter()
                .flatten()
                .max_by(|a, b| score(a).total_cmp(&score(b)))
            {
                planned.knots.push(Knot {
                    at: [side * p[0], p[1]],
                    up,
                    side: Some(side),
                    ties: Vec::new(),
                });
            }
        }
    }
}

/// The point of a letter near `target` that may carry a root, or a bough when `up`.
fn tied(page: &Page, lines: &Lines, row: usize, up: bool, target: Point) -> Option<Point> {
    let off = |p: &Point| libm::fabs(p[0] - target[0]) + libm::fabs(p[1] - target[1]);
    page.slots
        .iter()
        .enumerate()
        .filter(|&(s, slot)| {
            // A tie leaves a stroke as it is, so that the foot of a round stroke may have
            // one. Never a corner right of the middle: a root out to the right of an L makes
            // a K of it, and of a D an R.
            let may = takes(page, s, up) || !up && ROUND.contains(slot.letter.base);
            // Only the letter that stands where the knot is: a root that reaches over from
            // its neighbour would seem to grow from the letter above it.
            let above =
                target[0] > slot.left - 0.1 * H && target[0] < slot.left + slot.width + 0.1 * H;
            slot.row == row && !slot.plain() && may && above
        })
        // Not from near the end of a stroke, where there is too little ink to leave from.
        .flat_map(|(s, _)| {
            lines[s].iter().flat_map(|line| {
                let skip = line.len() / 6;
                line[skip..line.len() - skip].iter()
            })
        })
        .filter(|p| {
            libm::fabs(p[0] - target[0]) < 0.3 * H
                && if up {
                    p[1] < target[1] + 0.15 * H
                } else {
                    p[1] > target[1] - 0.15 * H
                }
        })
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .copied()
}

/// The middle line of a stroke with what grows from it, and its width along it. `sign` marks
/// a sign, whose joined ends can be seen.
pub(crate) fn limb(
    look: &Look,
    stroke: &Stroke,
    points: &[Point],
    growth: &[Growth; 2],
    size: f64,
    sign: bool,
) -> Limb {
    let mut points = points.to_vec();
    for (end, growth) in growth.iter().enumerate() {
        if let Growth::Sweep { drop, .. } = growth {
            let keep = points.len().saturating_sub(*drop).max(2);
            if end == 0 {
                points.drain(..points.len() - keep);
            } else {
                points.truncate(keep);
            }
        }
    }
    let mut line = through(&points, STEP);
    let own = along(&line).last().copied().unwrap_or_default();
    // How long the new part is, at the start and at the end.
    let mut grown = [0.0, 0.0];
    for end in 0..2 {
        if end == 0 {
            line.reverse();
        }
        let from = line[line.len() - 1];
        let going = heading(&line, line.len() - 1);
        let more = match &growth[end] {
            Growth::Blade(tip) => {
                let tip = *tip;
                let l = distance(from, tip);
                // The tip points on where the blade came from, turned a little upright.
                let way = unit(sub(tip, from));
                let last = unit(add(mul(way, 1.6), sub(mul(way, 0.6), mul(going, 0.6))));
                bezier(
                    [
                        from,
                        add(from, mul(going, 0.35 * l)),
                        sub(tip, mul(last, 0.3 * l)),
                        tip,
                    ],
                    STEP,
                )
            }
            Growth::Sweep { way, .. } => way.clone(),
            Growth::Knot(tip) => {
                let tip = *tip;
                let l = distance(from, tip);
                let upright = [0.0, if tip[1] < from[1] { -1.0 } else { 1.0 }];
                bezier(
                    [
                        from,
                        add(from, mul(going, 0.4 * l)),
                        sub(tip, mul(upright, 0.4 * l)),
                        tip,
                    ],
                    STEP,
                )
            }
            Growth::Bare => Vec::new(),
        };
        let mut before = from;
        for &p in &more {
            grown[end] += distance(before, p);
            before = p;
        }
        line.extend(more);
        if end == 0 {
            line.reverse();
        }
    }
    let line = relaxed(&line, 6);
    let l = along(&line);
    let total = l[l.len() - 1];
    let weight = look.weight * H * size / 2.0;
    let knot = [0, 1].map(|end| matches!(growth[end], Growth::Knot(_)));
    let over = [0, 1].map(|end| {
        if knot[end] || stroke.ends[end] == Tip::Joined && grown[end] == 0.0 {
            return 0.0;
        }
        let short = if matches!(stroke.ends[end], Tip::Short | Tip::Horn) {
            0.9
        } else {
            1.0
        };
        let base =
            look.taper * H * size * short * lerp(1.0, 0.45, smooth(grown[end], 0.15 * H, 0.5 * H));
        (base + grown[end]).min(grown[end] + 0.6 * own)
    });
    let half = l
        .iter()
        .map(|&d| {
            let t = ((d - grown[0]) / own.max(1.0)).clamp(0.0, 1.0);
            let [mut a, m, mut b] = stroke.width;
            // What grows starts with some body.
            if grown[0] > 0.0 {
                a = a.max(0.95);
            }
            if grown[1] > 0.0 {
                b = b.max(0.95);
            }
            let s = 1.0 - t;
            // Through the three widths, smoothly.
            let c = 2.0 * m - 0.5 * (a + b);
            let mut w = (a * s * s + 2.0 * c * s * t + b * t * t).max(0.05) * weight;
            for (end, d) in [(0, d), (1, total - d)] {
                if over[end] > 0.0 {
                    let belly = look.belly + 0.35 * smooth(grown[end], 0.2 * H, 0.5 * H);
                    w *= taper(d, over[end], belly);
                } else if sign {
                    w *= lerp(0.45, 1.0, smooth(d, 0.0, 0.16 * H * size));
                }
                if let Growth::Knot(tip) = growth[end] {
                    // Down to the width of what goes on from here.
                    let other = if end == 0 {
                        points[points.len() - 1]
                    } else {
                        points[0]
                    };
                    let stem = look.net.stem(tip[1] < other[1]) * H / 2.0;
                    w = lerp(stem, w, smooth(d, 0.0, grown[end] + 0.2 * H));
                }
            }
            w
        })
        .collect();
    Limb { line, half }
}

/// A blade that springs from beside a foot: pointed at both ends, thickest near the foot.
pub(crate) fn beak(look: &Look, way: &[Point], heel: bool) -> Limb {
    let line = relaxed(way, 6);
    let l = along(&line);
    let total = l[l.len() - 1];
    let half = l
        .iter()
        .map(|&d| {
            let start = if heel { 0.95 } else { taper(d, 0.4 * H, 0.4) };
            0.5 * look.weight * H * start * taper(total - d, 0.8 * total, look.belly)
        })
        .collect();
    Limb { line, half }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::layout::place;
    use crate::metal::look::{BAT_WING, DEEP_ROOTS, SPEARHEAD, TREE};

    fn lines(page: &Page, look: (&Look, &Build), x: f64) -> Lines {
        page.slots
            .iter()
            .map(|slot| {
                let warp = |p: &Point| page.warp(slot, *p, look, x, false);
                let strokes = slot.glyph.strokes.iter();
                strokes
                    .map(|s| s.points.iter().map(warp).collect())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn no_root_grows_where_it_would_make_another_letter() {
        for (look, name) in [(&TREE, "MVIWYTOUJ Living"), (&DEEP_ROOTS, "Ivy Vivid")] {
            let build = look.builds[0];
            let page = place(name, look, 0.5).unwrap();
            let lines = lines(&page, (look, &build), 0.5);
            let planned = plan(&page, &lines, (look, &build), 0.5, &mut Random::new(1));
            for (s, strokes) in planned.plan.iter().enumerate() {
                let slot = &page.slots[s];
                let base = slot.letter.base;
                for (k, ends) in strokes.iter().enumerate() {
                    for (end, growth) in ends.iter().enumerate() {
                        let down = slot.glyph.strokes[k].ends[end] == Tip::Down;
                        if down && matches!(growth, Growth::Knot(_)) {
                            assert!(!"IJVWYTOQUS".contains(base), "{name}: {base}");
                        }
                    }
                }
            }
        }
        // The stem of a D or an L does not go on below its corner: a tie leaves from there.
        let build = TREE.builds[0];
        let page = place("DMM", &TREE, 0.5).unwrap();
        let lines = lines(&page, (&TREE, &build), 0.5);
        let planned = plan(&page, &lines, (&TREE, &build), 0.5, &mut Random::new(1));
        let bent_down = |g: &Growth| matches!(g, Growth::Knot(tip) if tip[1] > 0.5 * H);
        assert!(!planned.plan[0].iter().flatten().any(bent_down), "D");
        assert!(planned.knots.iter().any(|k| !k.up && !k.ties.is_empty()));
    }

    #[test]
    fn a_blade_is_a_stroke_carried_on() {
        for (look, name) in [
            (&BAT_WING, "Gesishel Morra"),
            (&SPEARHEAD, "No Rest for the Living"),
        ] {
            for (seed, x) in [(0, 0.0), (1, 0.5), (2, 1.0), (3, 0.5)] {
                let build = look.builds[seed];
                let page = place(name, look, x).unwrap();
                let lines = lines(&page, (look, &build), x);
                let planned = plan(&page, &lines, (look, &build), x, &mut Random::new(1));
                let mut blades = 0;
                for (s, strokes) in planned.plan.iter().enumerate() {
                    for (k, ends) in strokes.iter().enumerate() {
                        for (end, growth) in ends.iter().enumerate() {
                            let Growth::Blade(tip) = *growth else {
                                continue;
                            };
                            blades += 1;
                            let stroke = &page.slots[s].glyph.strokes[k];
                            let points = &lines[s][k];
                            let from = points[if end == 0 { 0 } else { points.len() - 1 }];
                            let way = match stroke.ends[end] {
                                Tip::Up => -1.0,
                                Tip::Down => 1.0,
                                Tip::Horn => (tip[1] - from[1]).signum(),
                                other => panic!("{name}: a blade from an end that is {other:?}"),
                            };
                            assert!((tip[1] - from[1]) * way > 0.0, "{name}: {from:?} {tip:?}");
                            let limb = limb(look, stroke, points, &strokes[k], 1.0, false);
                            let reached = if end == 0 {
                                limb.line[0]
                            } else {
                                limb.line[limb.line.len() - 1]
                            };
                            assert!(distance(reached, tip) < 1.0, "{name}");
                        }
                    }
                }
                assert!(blades > 2, "{name} at {x}");
            }
        }
    }
}
