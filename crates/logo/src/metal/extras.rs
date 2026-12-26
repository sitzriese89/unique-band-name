//! What a look adds to its letters: horns on the outer letters that have none, a spear where
//! no stem carries one, splinters, thorns, the skin between blades and the tangle.

use crate::geom::{Point, add, distance, mul, sub, unit};
use crate::random::Random;
use crate::shape::Shape;

use super::H;
use super::check::Guard;
use super::glyphs::Tip;
use super::growth::{Growth, Lines, Partners, Plan, STEP};
use super::layout::Page;
use super::look::Look;
use super::pen::{Limb, along, bezier, heading, lerp, normal_at, relaxed, smooth, taper, through};

/// A limb and the letter it grows from.
pub(crate) type Part = (usize, Limb);

/// A stroke of a letter as drawn: its letter, its place in it, and the limb.
pub(crate) type Stroked = (usize, usize, Limb);

/// What the parts are drawn from.
pub(crate) struct Scene<'a> {
    pub page: &'a Page,
    pub look: &'a Look,
    pub lines: &'a Lines,
    pub x: f64,
}

impl Scene<'_> {
    fn weight(&self) -> f64 {
        self.look.weight * H
    }

    /// The point of the letters of `slot` that is farthest in the direction `way`.
    fn outermost(&self, slot: usize, way: Point) -> Option<(usize, usize)> {
        let value = |k: usize, i: usize| {
            let p = self.lines[slot][k][i];
            p[0] * way[0] + p[1] * way[1]
        };
        self.lines[slot]
            .iter()
            .enumerate()
            .flat_map(|(k, line)| (0..line.len()).map(move |i| (k, i)))
            .max_by(|a, b| value(a.0, a.1).total_cmp(&value(b.0, b.1)))
    }

    /// The points of the drawn strokes of `slot` with enough ink to root something in; a
    /// stroke runs out to nothing at a tip.
    fn ink<'a>(parts: &'a [Stroked], slot: usize) -> impl Iterator<Item = Point> + 'a {
        parts
            .iter()
            .filter(move |p| p.0 == slot)
            .flat_map(|(_, _, limb)| limb.line.iter().zip(&limb.half))
            .filter(|&(_, &half)| half > 0.025 * H)
            .map(|(&p, _)| p)
    }

    /// The first and last letter of a row, with the side each is on.
    fn frame(&self, row: usize) -> impl Iterator<Item = (usize, f64)> {
        self.page
            .slots
            .iter()
            .enumerate()
            .filter(move |(_, s)| s.row == row)
            .flat_map(|(i, s)| {
                [(s.first, -1.0), (s.last, 1.0)]
                    .into_iter()
                    .filter(|f| f.0)
                    .map(move |f| (i, f.1))
            })
    }

    /// Horns for the first and last letter that no blade of their own rises from, as O, C, S
    /// and G: the stroke at the top carried on up and out. Where that is the end of a stroke,
    /// its blade becomes the horn; where it is the middle of one, as on the bowl of an O, the
    /// horn leaves along it. Not for a T, where a point over the bar would make a cross.
    pub(crate) fn horns(&self, plan: &mut Plan, guard: &mut Guard) -> Vec<Part> {
        let mut parts = Vec::new();
        let frame = smooth(self.x, 0.05, 0.4);
        if frame <= 0.0 || self.look.horn <= 0.0 {
            return parts;
        }
        for (s, side) in self.frame(0) {
            let slot = &self.page.slots[s];
            let risen = plan[s].iter().enumerate().any(|(k, ends)| {
                let line = &self.lines[s][k];
                ends.iter().enumerate().any(|(end, growth)| {
                    let from = line[if end == 0 { 0 } else { line.len() - 1 }];
                    matches!(growth, Growth::Blade(tip) if from[1] - tip[1] > 0.25 * H)
                })
            });
            if risen || slot.letter.base == 'T' {
                continue;
            }
            // From the top of a round bowl a horn would make a 6 or a d of it: from its side.
            let round = "OQ0".contains(slot.letter.base);
            let way = if round {
                [side, -0.5]
            } else {
                [side * 0.8, -1.0]
            };
            let Some((k, i)) = self.outermost(s, way) else {
                continue;
            };
            let lines = &self.lines[s];
            let from = lines[k][i];
            let long = self.look.horn * frame * H;
            let out = if round { [0.75, 0.66] } else { [0.5, 0.85] };
            let tip = add(from, [side * long * out[0], -long * out[1]]);
            // The end of a stroke at the root, if there is one.
            let end = lines
                .iter()
                .enumerate()
                .flat_map(|(k, line)| [(k, 0, line[0]), (k, 1, line[line.len() - 1])])
                .filter(|&(k, end, at)| {
                    distance(at, from) < 0.2 * H && slot.glyph.strokes[k].ends[end] != Tip::Down
                })
                .min_by(|a, b| distance(a.2, from).total_cmp(&distance(b.2, from)));
            if let Some((k, end, at)) = end.filter(|_| !round) {
                let tip = add(at, [side * long * 0.5, -long * 0.85]);
                plan[s][k][end] = Growth::Blade(tip);
                guard.tips.push(tip);
                continue;
            }
            let line = &lines[k];
            let n = line.len();
            // Along the stroke, the way that leads out and up.
            let along_it = unit(sub(line[(i + 1).min(n - 1)], line[i.saturating_sub(1)]));
            let going = if round {
                [side * 0.95, -0.3]
            } else if along_it[0] * side - along_it[1] < 0.0 {
                mul(along_it, -1.0)
            } else {
                along_it
            };
            // It starts inside the stroke, thin, so that no flat end shows.
            let back = if along_it[0] * going[0] + along_it[1] * going[1] < 0.0 {
                line[(i + 3).min(n - 1)]
            } else {
                line[i.saturating_sub(3)]
            };
            let mut path = through(&[back, from], STEP);
            path.extend(bezier(
                [
                    from,
                    add(from, mul(going, 0.4 * long)),
                    sub(tip, mul(unit([side * 0.25, -1.0]), 0.4 * long)),
                    tip,
                ],
                STEP,
            ));
            let mut limb = Limb::blade(path, self.weight() * 0.9, self.look.belly);
            let l = along(&limb.line);
            for (half, d) in limb.half.iter_mut().zip(l) {
                *half *= lerp(0.2, 1.0, smooth(d, 0.0, 0.22 * H));
            }
            if guard.accepts(&limb, Some(s), 0.2 * H, 0.0) {
                parts.push((s, limb));
            }
        }
        parts
    }

    /// The spear of a word without a stem near its middle: a stroke from the foot of a letter
    /// on each side runs down, and both meet in one point.
    pub(crate) fn yoke(&self, strokes: &[Stroked], guard: &mut Guard) -> Vec<Part> {
        let row = self.page.rows.len() - 1;
        let feet: Vec<(usize, Point)> = self
            .page
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.row == row && !slot.plain())
            .flat_map(|(s, _)| {
                let lowest = Self::ink(strokes, s).map(|p| p[1]).fold(f64::MIN, f64::max);
                Self::ink(strokes, s)
                    .filter(move |p| p[1] > lowest - 0.1 * H)
                    .map(move |p| (s, p))
            })
            .collect();
        // On each side the foot nearest to a little off the middle.
        let want = (0.5 * H).min(0.6 * self.page.half);
        let roots: Vec<(usize, Point)> = [-1.0, 1.0]
            .into_iter()
            .filter_map(|side| {
                feet.iter()
                    .filter(|(_, p)| p[0] * side > 0.12 * H)
                    .min_by(|a, b| {
                        let off = |p: Point| libm::fabs(p[0] * side - want);
                        off(a.1).total_cmp(&off(b.1))
                    })
                    .copied()
            })
            .collect();
        if roots.len() < 2 {
            return Vec::new();
        }
        let level = roots.iter().map(|r| r.1[1]).fold(f64::MIN, f64::max);
        let long = 0.8 * self.look.pendant * smooth(self.x, 0.15, 0.4) * H;
        let tip = [0.0, level + long];
        guard.tips.push(tip);
        roots
            .into_iter()
            .map(|(s, from)| {
                let side = if from[0] < 0.0 { -1.0 } else { 1.0 };
                let mut line = vec![from];
                line.extend(bezier(
                    [
                        from,
                        add(from, [-0.1 * from[0], 0.5 * long]),
                        [side * 0.05 * H, tip[1] - 0.5 * long],
                        tip,
                    ],
                    STEP,
                ));
                let l = along(&line);
                let total = l[l.len() - 1];
                let half = l
                    .iter()
                    .map(|&d| {
                        0.5 * self.weight()
                            * lerp(0.25, 1.0, smooth(d, 0.0, 0.3 * total))
                            * taper(total - d, 0.6 * total, 0.4)
                    })
                    .collect();
                (s, Limb { line, half })
            })
            .collect()
    }

    /// Splinters: thinner slivers beside a stroke that leave it at one of its ends.
    pub(crate) fn splinters(&self, strokes: &[Stroked], random: &mut Random) -> Vec<Part> {
        let mut out = Vec::new();
        if self.look.fray <= 0.0 || self.x <= 0.1 {
            return out;
        }
        let amount = lerp(0.5, 1.0, smooth(self.x, 0.1, 0.5));
        for &(s, k, ref limb) in strokes {
            let slot = &self.page.slots[s];
            // A splintered bar of a G looks like a bolt.
            if slot.plain() || (slot.letter.base == 'G' && k >= 2) {
                continue;
            }
            let amount = amount * if slot.letter.base == 'I' { 0.4 } else { 1.0 };
            let l = along(&limb.line);
            let total = l[l.len() - 1];
            if total < 0.45 * H {
                continue;
            }
            for side in [-1.0, 1.0] {
                let long = random.between(0.35, 0.8) * total;
                let start = random.between(0.0, total - long);
                // It leaves the stroke at one of its ends only.
                let away = random.pick(&[0, 1]);
                let peel = amount * self.look.fray * H * random.between(0.6, 1.3);
                let (mut line, mut half) = (Vec::new(), Vec::new());
                for i in 0..limb.line.len() {
                    if l[i] < start || l[i] > start + long {
                        continue;
                    }
                    let t = (l[i] - start) / long;
                    let k = if away == 0 { 1.0 - t } else { t };
                    let off = side * (limb.half[i] * 0.55 + peel * libm::pow(k, 3.0));
                    line.push(add(limb.line[i], mul(normal_at(&limb.line, i), off)));
                    half.push(
                        0.32 * self.weight()
                            * taper(t * long, 0.5 * long, 0.3)
                            * taper((1.0 - t) * long, 0.5 * long, 0.3),
                    );
                }
                // Barbs on the long stroke of these make an arrow, a third prong or the bar of a
                // Wolfsangel (ADR-61).
                let barbed = matches!((slot.letter.base, k), ('Z', 1) | ('T', 0) | ('Y' | '1', _));
                if line.len() > 4 && !barbed {
                    out.push((s, Limb { line, half }));
                }
            }
        }
        out
    }

    /// Short thorns that leave a long blade like those of a rose, first outside, then inside.
    pub(crate) fn thorns(&self, strokes: &[Stroked], plan: &Plan) -> Vec<Part> {
        let mut out = Vec::new();
        let amount = self.look.barbs * smooth(self.x, 0.3, 1.0);
        if amount <= 0.0 {
            return out;
        }
        for &(s, k, ref limb) in strokes {
            let slot = &self.page.slots[s];
            // A thorn on the stem of a T makes a cross of it.
            if slot.plain() || slot.letter.base == 'T' {
                continue;
            }
            let l = along(&limb.line);
            let total = l[l.len() - 1];
            let n = limb.line.len();
            for (end, growth) in plan[s][k].iter().enumerate() {
                let Growth::Blade(tip) = growth else {
                    continue;
                };
                for (i, back) in [0.34, 0.62, 0.9].into_iter().enumerate() {
                    let at = back * H * 0.75;
                    let Some(j) = (0..n).find(|&j| {
                        if end == 0 {
                            l[j] >= at
                        } else {
                            total - l[j] <= at
                        }
                    }) else {
                        continue;
                    };
                    let from = limb.line[j];
                    if libm::fabs(tip[1] - from[1]) < 0.12 * H || j == 0 || j == n - 1 {
                        continue;
                    }
                    let going = heading(&limb.line, j);
                    let on = if end == 0 { mul(going, -1.0) } else { going };
                    let outward = if tip[0] < 0.0 { -1.0 } else { 1.0 };
                    let side = if i % 2 == 0 { outward } else { -outward };
                    let long = amount * H * [0.2, 0.15, 0.24][i];
                    let across = [side, 0.0];
                    let end_at = add(from, add(mul(on, long * 0.8), mul(across, long * 0.75)));
                    let path = through(
                        &[
                            sub(from, mul(on, 0.10 * H)),
                            add(from, mul(across, limb.half[j] * 0.5)),
                            end_at,
                        ],
                        0.6 * STEP,
                    );
                    let m = path.len();
                    let half = (0..m)
                        .map(|p| {
                            (limb.half[j] * 0.8).min(0.03 * H)
                                * libm::pow(1.0 - p as f64 / (m - 1) as f64, 0.9)
                        })
                        .collect();
                    out.push((s, Limb { line: path, half }));
                }
            }
        }
        out
    }

    /// Thin skin between the lower blades: arcs hung from half way down one to the next.
    pub(crate) fn skin(&self, strokes: &[Stroked], plan: &Plan) -> Vec<Part> {
        let mut out = Vec::new();
        if self.look.web <= 0.0 || self.x <= 0.15 {
            return out;
        }
        let row = self.page.rows.len() - 1;
        let mut feet: Vec<(usize, Point)> = Vec::new();
        for &(s, k, ref limb) in strokes {
            if self.page.slots[s].row != row {
                continue;
            }
            for (end, growth) in plan[s][k].iter().enumerate() {
                let Growth::Blade(tip) = growth else {
                    continue;
                };
                let points = &self.lines[s][k];
                let from = points[if end == 0 { 0 } else { points.len() - 1 }];
                if tip[1] <= from[1] + 0.1 * H {
                    continue;
                }
                let want = lerp(from[1], tip[1], 0.45);
                let n = limb.line.len();
                let half = if end == 0 { 0..n * 3 / 5 } else { n * 2 / 5..n };
                let off = |i: &usize| libm::fabs(limb.line[*i][1] - want);
                if let Some(i) = half.min_by(|a, b| off(a).total_cmp(&off(b))) {
                    feet.push((s, limb.line[i]));
                }
            }
        }
        feet.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        for pair in feet.windows(2) {
            let ((s, a), (t, b)) = (pair[0], pair[1]);
            let wide = b[0] - a[0];
            // Not between the legs of one letter, or an X reads as an A and a V as a W. Not
            // across a letter that has no blade itself.
            if (s == t && "AKVXY".contains(self.page.slots[s].letter.base))
                || !(0.12 * H..=1.25 * H).contains(&wide)
                || (s + 1..t).any(|k| !"OU".contains(self.page.slots[k].letter.base))
            {
                continue;
            }
            let rise = (self.look.web * wide).min(0.3 * H);
            let top = a[1].min(b[1]) - rise;
            let line = through(
                &[
                    a,
                    [lerp(a[0], b[0], 0.22), lerp(a[1], top, 0.72)],
                    [lerp(a[0], b[0], 0.5), top],
                    [lerp(a[0], b[0], 0.78), lerp(b[1], top, 0.72)],
                    b,
                ],
                STEP,
            );
            let n = line.len();
            let half = (0..n)
                .map(|i| {
                    let t = libm::fabs(i as f64 / (n - 1) as f64 * 2.0 - 1.0);
                    self.weight() * lerp(0.17, 0.34, t * t)
                })
                .collect();
            out.push((s, Limb { line, half }));
        }
        out
    }

    /// The tangle: at the far end of the slider, blades spring from the letters, bow out and
    /// cross behind the others. Each is drawn with its mirror image or not at all, and none
    /// runs through an S or a bowl.
    pub(crate) fn tangle(
        &self,
        partners: &[Partners],
        guard: &mut Guard,
        random: &mut Random,
    ) -> Vec<Part> {
        let mut out = Vec::new();
        let wild = smooth(self.x, 0.5, 1.0);
        if wild <= 0.05 {
            return out;
        }
        let rows = &self.page.rows;
        let h = rows[rows.len() - 1].bottom - rows[0].top;
        let half = self.page.half;
        for k in 0..libm::ceil(wild * self.look.weave as f64) as usize {
            let up = k % 2 == 0;
            let own: Vec<&Partners> = partners.iter().filter(|p| p.up == up).collect();
            if own.is_empty() {
                continue;
            }
            let Partners {
                far, y, letters, ..
            } = *own[(k / 2) % own.len()];
            let sign = if up { -1.0 } else { 1.0 };
            let long = lerp(0.6, 1.0, wild) * random.between(0.85, 1.15);
            // From the rim inwards, from the middle outwards; the next way if one is barred.
            let ways = if far > 0.45 * half {
                [0.22, 0.45, 0.02].map(|part| part * far)
            } else {
                [1.9, 1.4, 1.1].map(|part| (far * part + 0.35 * H).min(0.95 * half))
            };
            for i in 0..ways.len() {
                let to = ways[(k / 2 + i) % ways.len()];
                let at = |t: f64, v: f64| [lerp(far, to, t), y - sign * v];
                let line = relaxed(
                    &through(
                        &[
                            at(0.0, 0.05 * H),
                            at(0.12, -0.01 * H * long),
                            at(0.50, 0.40 * h),
                            at(1.0, h + 0.3 * H * long),
                        ],
                        STEP,
                    ),
                    6,
                );
                let l = along(&line);
                let total = l[l.len() - 1];
                let widths: Vec<f64> = l
                    .iter()
                    .map(|&d| {
                        0.33 * self.weight()
                            * taper(d, 0.2 * H, 0.6)
                            * taper(total - d, 0.75 * total, 0.4)
                    })
                    .collect();
                let right = Limb { line, half: widths };
                let left = Limb {
                    line: right.line.iter().map(|p| [-p[0], p[1]]).collect(),
                    half: right.half.clone(),
                };
                let mut trial = Guard {
                    esses: guard.esses.clone(),
                    holes: Shape::new(),
                    tips: guard.tips.clone(),
                };
                if [&left, &right]
                    .iter()
                    .all(|limb| trial.accepts(limb, None, 0.1 * H, 0.0))
                {
                    guard.tips = trial.tips;
                    out.push((letters[0], left));
                    out.push((letters[1], right));
                    break;
                }
            }
        }
        out
    }
}
