//! Growth: which ends of the strokes run on into blades and where their tips go, and the
//! strokes as limbs of the pen. A blade is always the letter's own stroke carried on.
//!
//! Ends left and right of the middle are paired and grow alike. All blades of an edge bend the
//! same way, outwards, so that no stroke ends in two opposite hooks, as a rune would.

use crate::geom::{Point, add, distance, mul, sub, unit};
use crate::random::Random;

use super::H;
use super::glyphs::{Stroke, Tip};
use super::layout::Page;
use super::look::{Build, Look};
use super::pen::{Limb, along, bezier, heading, lerp, relaxed, smooth, taper, through};

/// The space between points of a drawn line.
pub(crate) const STEP: f64 = 0.028 * H;

/// The middle lines of all strokes in the logo, by letter and stroke.
pub(crate) type Lines = Vec<Vec<Vec<Point>>>;

/// Where the start and the end of every stroke grows to, by letter and stroke.
pub(crate) type Plan = Vec<Vec<[Option<Point>; 2]>>;

#[derive(Debug, Clone, Copy)]
struct End {
    slot: usize,
    stroke: usize,
    end: usize,
    at: Point,
    /// Where the stroke was going when it got here, outwards from the middle of the word, of
    /// its way up or down.
    drift: f64,
}

/// What the slider makes of the length of a blade.
pub(crate) fn grown(x: f64) -> f64 {
    lerp(0.22, 1.0, smooth(x, 0.0, 0.5)) + 0.5 * smooth(x, 0.5, 1.0)
}

fn ends(page: &Page, lines: &Lines, up: bool, row: usize) -> [Vec<End>; 2] {
    let mut sides: [Vec<End>; 2] = [Vec::new(), Vec::new()];
    let tip = if up { Tip::Up } else { Tip::Down };
    for (s, slot) in page.slots.iter().enumerate() {
        // A long tail under an O would make a Q of it, one under a U a y.
        if slot.row != row || slot.plain() || (!up && "OU".contains(slot.letter.base)) {
            continue;
        }
        for (k, stroke) in slot.glyph.strokes.iter().enumerate() {
            let line = &lines[s][k];
            let n = line.len();
            for (end, &there) in stroke.ends.iter().enumerate() {
                if there != tip {
                    continue;
                }
                let (from, at) = if end == 0 {
                    (line[1], line[0])
                } else {
                    (line[n - 2], line[n - 1])
                };
                let side = if at[0] < 0.0 { -1.0 } else { 1.0 };
                sides[usize::from(at[0] > 0.0)].push(End {
                    slot: s,
                    stroke: k,
                    end,
                    at,
                    drift: (side * (at[0] - from[0]) / (at[1] - from[1]).abs().max(1.0))
                        .clamp(0.0, 0.5),
                });
            }
        }
    }
    for side in &mut sides {
        side.sort_by(|a, b| b.at[0].abs().total_cmp(&a.at[0].abs()));
    }
    sides
}

/// Ends that stand about as far from the middle, one of each side, from the rim inwards.
fn pairs(sides: [Vec<End>; 2]) -> Vec<(End, Option<End>)> {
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

/// The stems near the middle that run down into one point, one from each side at most. Not
/// every letter can carry it: a T with a long blade below would look like a sword or a cross,
/// a V like a Y, and a round letter like a p or a q.
fn spear_ends(page: &Page, pairs: &[(End, Option<End>)]) -> Vec<End> {
    // Only a stem from cap line to base line: the half stem of a G run out would make a p.
    let near = |e: &End| {
        let slot = &page.slots[e.slot];
        let points = &slot.glyph.strokes[e.stroke].points;
        let tall = points[points.len() - 1][1] - points[0][1];
        let can = !"TVCGOQSJ03689".contains(slot.letter.base);
        e.at[0].abs() < 0.55 * H && can && libm::fabs(tall) > 0.7
    };
    let mut best: [Option<End>; 2] = [None, None];
    for e in pairs.iter().flat_map(|p| [Some(p.0), p.1]).flatten() {
        let side = &mut best[usize::from(e.at[0] > 0.0)];
        if near(&e) && side.is_none_or(|b| e.at[0].abs() < b.at[0].abs()) {
            *side = Some(e);
        }
    }
    let nearest = best
        .iter()
        .flatten()
        .map(|e| e.at[0].abs())
        .fold(f64::MAX, f64::min);
    best.into_iter()
        .flatten()
        // Two only where both stand about as near: one far off would cross the word.
        .filter(|e| e.at[0].abs() < nearest + 0.3 * H)
        .collect()
}

/// The plan of all blades, and whether a stem carries the spear.
pub(crate) fn plan(
    page: &Page,
    lines: &Lines,
    build: &Build,
    x: f64,
    turn: usize,
    random: &mut Random,
) -> (Plan, bool) {
    let mut plan: Plan = lines.iter().map(|l| vec![[None; 2]; l.len()]).collect();
    let alone = page.slots.len() == 1;
    let wild = smooth(x, 0.5, 1.0);
    let last = page.rows.len() - 1;
    let mut spear = false;
    // Tips that are taken, so that no two blades end in one clot.
    let mut tips: Vec<Point> = Vec::new();
    for up in [true, false] {
        let comb = if up { build.up } else { build.down };
        let sign = if up { -1.0 } else { 1.0 };
        for row in 0..page.rows.len() {
            if page.rows[row].small {
                continue;
            }
            let outer = if up { row == 0 } else { row == last };
            let pairs = pairs(ends(page, lines, up, row));
            let points = if !up && outer && build.spear > 0.0 && !alone && x > 0.12 {
                spear_ends(page, &pairs)
            } else {
                Vec::new()
            };
            if !points.is_empty() {
                spear = true;
                let level = points.iter().map(|e| e.at[1]).fold(f64::MIN, f64::max);
                let long = build.spear * spear_length(x) * H;
                for e in &points {
                    plan[e.slot][e.stroke][e.end] = Some([0.0, level + long]);
                }
                tips.push([0.0, level + long]);
            }
            let mut beat = turn;
            for pair in pairs {
                let (a, b) = pair;
                let u = (far(&pair) / page.half).min(1.0);
                let pick = comb.beat[beat % comb.beat.len()];
                let mut long =
                    (comb.reach)(u) * lerp(pick, pick.max(0.5), wild) * random.between(0.9, 1.1);
                if b.is_some() {
                    beat += 1;
                } else {
                    // Without a partner an end stays short.
                    long = long.min(0.14);
                }
                if !outer {
                    long = if beat.is_multiple_of(2) { 0.12 } else { 0.0 };
                }
                if !points.is_empty() && points.iter().any(|p| (p.at[0] - a.at[0]).abs() < 0.55 * H)
                {
                    // Short beside the spear, or the three make a fork.
                    long = long.min(0.1);
                }
                let long = long * grown(x) * H;
                if long < 0.03 * H {
                    continue;
                }
                let level = b.map_or(a.at[1], |b| {
                    if up {
                        a.at[1].min(b.at[1])
                    } else {
                        a.at[1].max(b.at[1])
                    }
                });
                let drift = b.map_or(a.drift, |b| (a.drift + b.drift) / 2.0) * 0.6;
                let out = drift + build.lean * u;
                for e in [Some(a), b].into_iter().flatten() {
                    if plan[e.slot][e.stroke][e.end].is_some() {
                        continue;
                    }
                    let side = if e.at[0] < 0.0 { -1.0 } else { 1.0 };
                    let tip = |long: f64| [e.at[0] + side * long * out, level + sign * long];
                    let crowded = |p: Point| tips.iter().any(|&q| distance(p, q) < 0.1 * H);
                    let to = [1.0, 0.65, 0.4]
                        .into_iter()
                        .map(|k| tip(long * k))
                        .find(|&p| !crowded(p));
                    if let Some(to) = to {
                        tips.push(to);
                        plan[e.slot][e.stroke][e.end] = Some(to);
                    }
                }
            }
        }
    }
    (plan, spear)
}

/// The spear is longest where it first shows, and then keeps to the word.
pub(crate) fn spear_length(x: f64) -> f64 {
    lerp(0.45, 1.0, smooth(x, 0.12, 0.4)) * lerp(1.0, 1.15, smooth(x, 0.5, 1.0))
}

/// The middle line of a stroke with its blades, and its width along it.
pub(crate) fn limb(
    look: &Look,
    stroke: &Stroke,
    points: &[Point],
    growth: [Option<Point>; 2],
    size: f64,
) -> Limb {
    let mut line = through(points, STEP);
    let own = along(&line).last().copied().unwrap_or_default();
    // How long the new part is, at the start and at the end.
    let mut grown = [0.0, 0.0];
    for end in 0..2 {
        if end == 0 {
            line.reverse();
        }
        if let Some(tip) = growth[end] {
            let from = line[line.len() - 1];
            let going = heading(&line, line.len() - 1);
            let l = distance(from, tip);
            // The tip points on where the blade came from, turned a little upright.
            let way = unit(sub(tip, from));
            let last = unit(add(mul(way, 1.6), sub(mul(way, 0.6), mul(going, 0.6))));
            let more = bezier(
                [
                    from,
                    add(from, mul(going, 0.3 * l)),
                    sub(tip, mul(last, 0.3 * l)),
                    tip,
                ],
                STEP,
            );
            let mut before = from;
            for &p in &more {
                grown[end] += distance(before, p);
                before = p;
            }
            line.extend(more);
        }
        if end == 0 {
            line.reverse();
        }
    }
    let line = relaxed(&line, 6);
    let l = along(&line);
    let total = l[l.len() - 1];
    let weight = look.weight * H * size / 2.0;
    let over = [0, 1].map(|end| {
        if stroke.ends[end] == Tip::Joined && grown[end] == 0.0 {
            return 0.0;
        }
        let short = if stroke.ends[end] == Tip::Short {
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
                // An end that joins another stroke thins a little, so that where it stands
                // free it is no square block.
                if over[end] == 0.0 {
                    w *= lerp(0.3, 1.0, smooth(d, 0.0, 0.16 * H * size));
                }
                if over[end] > 0.0 {
                    let belly = look.belly + 0.35 * smooth(grown[end], 0.2 * H, 0.5 * H);
                    w *= taper(d, over[end], belly);
                }
            }
            w
        })
        .collect();
    Limb { line, half }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::layout::place;
    use crate::metal::look::{BAT_WING, SPEARHEAD};

    fn lines(page: &Page, build: &Build, x: f64) -> Lines {
        page.slots
            .iter()
            .map(|slot| {
                let warp = |p: &Point| page.warp(slot, *p, build, x);
                let strokes = slot.glyph.strokes.iter();
                strokes
                    .map(|s| s.points.iter().map(warp).collect())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_blade_is_a_stroke_carried_on_outwards_from_the_middle() {
        for (look, name) in [
            (&BAT_WING, "Gesishel Morra"),
            (&SPEARHEAD, "No Rest for the Living"),
        ] {
            for (seed, x) in [(0, 0.0), (1, 0.5), (2, 1.0), (3, 0.5)] {
                let build = look.builds[seed];
                let page = place(name, look, x).unwrap();
                let lines = lines(&page, &build, x);
                let (plan, _) = plan(&page, &lines, &build, x, seed, &mut Random::new(1));
                let mut blades = 0;
                for (s, strokes) in plan.iter().enumerate() {
                    for (k, ends) in strokes.iter().enumerate() {
                        for (end, tip) in ends.iter().enumerate() {
                            let Some(tip) = *tip else { continue };
                            blades += 1;
                            let stroke = &page.slots[s].glyph.strokes[k];
                            let points = &lines[s][k];
                            let from = points[if end == 0 { 0 } else { points.len() - 1 }];
                            let way = match stroke.ends[end] {
                                Tip::Up => -1.0,
                                Tip::Down => 1.0,
                                other => panic!("{name}: a blade from an end that is {other:?}"),
                            };
                            assert!((tip[1] - from[1]) * way > 0.0, "{name}: {from:?} {tip:?}");
                            // Outwards, or down into the one point under the middle.
                            assert!(
                                (tip[0] - from[0]) * from[0].signum() >= 0.0 || tip[0] == 0.0,
                                "{name}: {from:?} {tip:?}"
                            );
                            let limb = limb(look, stroke, points, strokes[k], 1.0);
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
