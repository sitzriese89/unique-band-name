//! What a look adds to its letters: horns on the outer letters, long blades under and over the
//! word, a spear where no stem carries one, splinters, thorns, skin and the tangle. Each is a
//! limb rooted in a letter, and each is asked of the [`Guard`].

use crate::geom::{Point, add, bounds, distance, mul, normal, rotate, sub, unit};
use crate::random::Random;
use crate::shape::{Contour, Shape, difference};

use super::H;
use super::check::Guard;
use super::glyphs::Tip;
use super::growth::{Lines, Plan, STEP, spear_length};
use super::layout::Page;
use super::look::{Build, Look};
use super::pen::{Limb, along, bezier, heading, lerp, relaxed, smooth, taper, through};

/// A limb and the letter it grows from.
pub(crate) type Part = (usize, Limb);

/// What the parts are drawn from.
pub(crate) struct Scene<'a> {
    pub page: &'a Page,
    pub look: &'a Look,
    pub build: &'a Build,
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
    fn ink<'a>(parts: &'a [(usize, usize, Limb)], slot: usize) -> impl Iterator<Item = Point> + 'a {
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

    /// Where the edge of the word is at `at` from the middle: of the first row up (-1) or of
    /// the last one down (1).
    fn edge(&self, at: f64, sign: f64) -> f64 {
        let u = (at.abs() / self.page.half.max(H)).min(1.15);
        let shape = smooth(self.x, 0.0, 0.45) * H;
        if sign < 0.0 {
            self.page.rows[0].top - (self.build.top)(u) * shape
        } else {
            let row = self.page.rows[self.page.rows.len() - 1];
            row.bottom + (self.build.bottom)(u) * shape
        }
    }

    /// Horns for the first and last letter that have no stem to rise by themselves, as O, C,
    /// S and G: the stroke at the top carried on up and out. Where that is the end of a stroke,
    /// its blade becomes the horn; where it is the middle of one, as on the bowl of an O, the
    /// horn leaves along it. Not for a T, where a point over the bar would make a cross.
    pub(crate) fn horns(&self, plan: &mut Plan, guard: &mut Guard) -> Vec<Part> {
        let mut parts = Vec::new();
        let frame = smooth(self.x, 0.05, 0.4);
        if self.build.horns <= 0.0 || frame <= 0.0 {
            return parts;
        }
        for (s, side) in self.frame(0) {
            let slot = &self.page.slots[s];
            let rises = slot
                .glyph
                .strokes
                .iter()
                .any(|stroke| stroke.ends.contains(&Tip::Up));
            if rises || slot.letter.base == 'T' {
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
            let long = self.build.horns * frame * H;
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
                plan[s][k][end] = Some(tip);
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
            let mut path = vec![from];
            path.extend(bezier(
                [
                    from,
                    add(from, mul(going, 0.4 * long)),
                    sub(tip, mul(unit([side * 0.25, -1.0]), 0.4 * long)),
                    tip,
                ],
                STEP,
            ));
            let limb = Limb::blade(path, self.weight() * 0.9, self.look.belly);
            if guard.accepts(&limb, Some(s), 0.2 * H, 0.0) {
                parts.push((s, limb));
            }
        }
        parts
    }

    /// Long blades from the outer letters in under the word, or over it.
    pub(crate) fn sweeps(&self, strokes: &[(usize, usize, Limb)], guard: &mut Guard) -> Vec<Part> {
        let mut parts = Vec::new();
        let come = smooth(self.x, 0.1, 0.45);
        for (reach, sign) in [(self.build.under, 1.0), (self.build.over, -1.0)] {
            if reach <= 0.0 || come <= 0.0 {
                continue;
            }
            let row = if sign > 0.0 {
                self.page.rows.len() - 1
            } else {
                0
            };
            for (s, side) in self.frame(row) {
                let value = |p: &Point| p[0] * side * 0.8 + p[1] * sign;
                let ink = Self::ink(strokes, s);
                let Some(from) = ink.max_by(|a, b| value(a).total_cmp(&value(b))) else {
                    continue;
                };
                let half = self.page.half;
                // It runs towards the middle and stops short of its partner.
                let to = half * lerp(0.7, 0.12, come);
                let start = from[0] * side - 0.3 * H;
                if start <= to + 0.2 * H {
                    continue;
                }
                // Under the word it climbs towards the middle like a tusk, over it it comes down
                // from the outer letter like a brow: never a level bar, which would read as a
                // part of a letter.
                let deep = reach * lerp(0.6, 1.0, come);
                let at = |d: f64, t: f64| {
                    let off = if sign > 0.0 {
                        deep - 0.2 * libm::pow(t, 1.6)
                    } else {
                        deep - (deep - 0.2) * libm::pow(t, 0.8)
                    };
                    [side * d, self.edge(d, sign) + sign * off * H]
                };
                let path: Vec<Point> = (0..=12)
                    .map(|i| {
                        let t = f64::from(i) / 12.0;
                        at(lerp(start, to, t), t)
                    })
                    .collect();
                let l = distance(from, path[0]);
                let ahead = unit(sub(path[1], path[0]));
                let mut line = vec![from];
                line.extend(bezier(
                    [
                        from,
                        add(from, mul([-0.25 * side, sign], 0.6 * l)),
                        sub(path[0], mul(ahead, 0.5 * l)),
                        path[0],
                    ],
                    STEP,
                ));
                line.extend(path.into_iter().skip(1));
                let line = relaxed(&line, 6);
                let l = along(&line);
                let total = l[l.len() - 1];
                let widths = l
                    .iter()
                    .map(|&d| 0.5 * self.weight() * taper(total - d, 0.8 * total, self.look.belly))
                    .collect();
                let limb = Limb { line, half: widths };
                if !guard.accepts(&limb, Some(s), 0.3 * H, 0.0) {
                    continue;
                }
                // The heel: it springs off beside the foot, which ends in a point of its own.
                let long = 0.22 * lerp(0.4, 1.0, come) * H;
                let heel = add(from, [side * long * 0.3, sign * long]);
                let path = through(
                    &[from, add(from, [side * 0.04 * H, sign * long * 0.5]), heel],
                    STEP,
                );
                parts.push((s, Limb::blade(path, self.weight() * 0.9, self.look.belly)));
                parts.push((s, limb));
            }
        }
        parts
    }

    /// The spear of a word without a stem near its middle: a stroke from the foot of a letter
    /// on each side runs down, and both meet in one point.
    pub(crate) fn yoke(&self, strokes: &[(usize, usize, Limb)], guard: &mut Guard) -> Vec<Part> {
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
        let long = self.build.spear.min(1.3) * 0.7 * spear_length(self.x) * H;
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
                            * lerp(0.6, 1.0, smooth(d, 0.0, 0.4 * total))
                            * taper(total - d, 0.6 * total, 0.4)
                    })
                    .collect();
                (s, Limb { line, half })
            })
            .collect()
    }

    /// Splinters: thinner slivers beside a stroke that peel off it towards one of its ends. At
    /// most one for each end, or an end would split into three prongs.
    pub(crate) fn splinters(
        &self,
        parts: &[(usize, usize, Limb)],
        guard: &mut Guard,
        random: &mut Random,
    ) -> Vec<Part> {
        let mut out = Vec::new();
        let amount = smooth(self.x, 0.08, 0.5);
        if self.look.fray <= 0.0 || amount <= 0.0 {
            return out;
        }
        for &(s, k, ref limb) in parts {
            let slot = &self.page.slots[s];
            // A splintered bar of a G looks like a bolt, a sliver over the bar of a T makes a
            // cross of it, and an S keeps nearly whole.
            let part = match slot.letter.base {
                _ if slot.plain() => 0.0,
                'T' => 0.0,
                'G' if k + 1 == slot.glyph.strokes.len() => 0.0,
                'S' => 0.55,
                'I' | 'Z' => 0.5,
                _ => 1.0,
            };
            let l = along(&limb.line);
            let total = l[l.len() - 1];
            if total < 0.45 * H || part == 0.0 {
                continue;
            }
            let first_side = random.pick(&[-1.0, 1.0]);
            for (end, side) in [(0, first_side), (1, random.pick(&[-1.0, 1.0]))] {
                let long = random.between(0.35, 0.55) * total;
                // Less on a narrow letter, or its neighbours fill with slivers.
                let narrow = (slot.width / (0.45 * H)).clamp(0.45, 1.0);
                let peel = part * narrow * amount * self.look.fray * H * random.between(0.5, 1.3);
                let lead = random.between(0.0, 0.18) * total;
                if random.between(0.0, 1.0) > 0.9 {
                    continue;
                }
                let from_end = |d: f64| if end == 0 { d } else { total - d };
                let (mut line, mut half) = (Vec::new(), Vec::new());
                for i in 0..limb.line.len() {
                    let t = (from_end(l[i]) - lead) / long;
                    if !(0.0..=1.0).contains(&t) {
                        continue;
                    }
                    // Far from the middle of the stroke towards its end, inside it further in.
                    let off = side * (limb.half[i] * 0.5 + peel * libm::pow(1.0 - t, 2.5));
                    line.push(add(limb.line[i], mul(normal(heading(&limb.line, i)), off)));
                    half.push(
                        0.34 * self.weight()
                            * taper(t * long, 0.55 * long, 0.2)
                            * taper((1.0 - t) * long, 0.4 * long, 0.2),
                    );
                }
                if end == 1 {
                    line.reverse();
                    half.reverse();
                }
                if line.len() <= 4 {
                    continue;
                }
                // Rooted in its stroke at the far end, free at the near one.
                line.reverse();
                half.reverse();
                let splinter = Limb { line, half };
                let rooted = 0.45 * long;
                if guard.accepts(&splinter, Some(s), rooted, 0.0) {
                    out.push((s, splinter));
                }
            }
        }
        out
    }

    /// Short thorns that leave a long blade like those of a rose, first outside, then inside.
    pub(crate) fn thorns(
        &self,
        parts: &[(usize, usize, Limb)],
        plan: &Plan,
        guard: &mut Guard,
    ) -> Vec<Part> {
        let mut out = Vec::new();
        let amount = self.look.barbs * smooth(self.x, 0.3, 1.0);
        if amount <= 0.0 {
            return out;
        }
        for &(s, k, ref limb) in parts {
            // A thorn on the stem of a T makes a cross of it.
            if self.page.slots[s].letter.base == 'T' {
                continue;
            }
            let l = along(&limb.line);
            let total = l[l.len() - 1];
            let n = limb.line.len();
            for (end, tip) in plan[s][k].iter().enumerate() {
                let Some(tip) = tip else { continue };
                for (i, back) in [0.3, 0.55].into_iter().enumerate() {
                    let at = back * H;
                    let Some(j) = (1..n - 1).find(|&j| {
                        if end == 0 {
                            l[j] >= at
                        } else {
                            total - l[j] <= at
                        }
                    }) else {
                        continue;
                    };
                    let from = limb.line[j];
                    if libm::fabs(tip[1] - from[1]) < 0.12 * H {
                        continue;
                    }
                    let going = heading(&limb.line, j);
                    let on = if end == 0 { mul(going, -1.0) } else { going };
                    let outward = if tip[0] < 0.0 { -1.0 } else { 1.0 };
                    let side = if i % 2 == 0 { outward } else { -outward };
                    // Away from the blade, at an angle to it, on the side asked for.
                    let turned = rotate(on, 0.75);
                    let way = if turned[0] * side >= 0.0 {
                        turned
                    } else {
                        rotate(on, -0.75)
                    };
                    let long = amount * H * [0.2, 0.15][i];
                    let end_at = add(from, mul(way, long));
                    let path = through(
                        &[
                            sub(from, mul(on, 0.09 * H)),
                            add(from, mul(way, 0.3 * long)),
                            end_at,
                        ],
                        0.6 * STEP,
                    );
                    let width = (limb.half[j] * 1.6).min(0.06 * H);
                    let thorn = Limb::blade(path, width, 0.0);
                    if guard.accepts(&thorn, Some(s), 0.12 * H, 0.0) {
                        out.push((s, thorn));
                    }
                }
            }
        }
        out
    }

    /// Thin skin between the blades below: arcs hung from one to the next.
    pub(crate) fn skin(
        &self,
        parts: &[(usize, usize, Limb)],
        plan: &Plan,
        guard: &mut Guard,
    ) -> Vec<Part> {
        let mut out = Vec::new();
        let come = smooth(self.x, 0.12, 0.35);
        if self.build.skin && come > 0.0 {
            let row = self.page.rows.len() - 1;
            // Half way down every blade of this edge.
            let mut feet: Vec<(usize, Point)> = Vec::new();
            for &(s, k, ref limb) in parts {
                if self.page.slots[s].row != row {
                    continue;
                }
                for (end, tip) in plan[s][k].iter().enumerate() {
                    let Some(tip) = tip else { continue };
                    let points = &self.lines[s][k];
                    let from = points[if end == 0 { 0 } else { points.len() - 1 }];
                    if tip[1] - from[1] < 0.1 * H {
                        continue;
                    }
                    let want = lerp(from[1], tip[1], 0.42);
                    let n = limb.line.len();
                    let half = if end == 0 { 0..n * 2 / 3 } else { n / 3..n };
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
                // Skin joins letters: across one, it turns a V into a W.
                if s == t
                    || !(0.14 * H..=1.1 * H).contains(&wide)
                    || libm::fabs(a[1] - b[1]) > 0.7 * wide
                {
                    continue;
                }
                let rise = (0.55 * wide).min(0.28 * H) * come;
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
                        self.weight() * lerp(0.15, 0.3, t * t) * lerp(0.5, 1.0, come)
                    })
                    .collect();
                let limb = Limb { line, half };
                if guard.accepts(&limb, None, 0.06 * H, 0.06 * H) {
                    out.push((s, limb));
                }
            }
        }
        out
    }

    /// The tangle: at the far end of the slider, blades spring from the ends of letters, bow
    /// out and come back behind the other letters, with a gap round each of those. Each is
    /// drawn with its mirror image, or not at all.
    pub(crate) fn tangle(
        &self,
        parts: &[Part],
        plan: &Plan,
        guard: &mut Guard,
        random: &mut Random,
    ) -> Shape {
        let wild = smooth(self.x, 0.5, 1.0);
        let mut shape = Shape::new();
        if wild <= 0.0 {
            return shape;
        }
        // The blades of the first and last row, from the rim inwards, up and down in turn.
        let tips = |sign: f64| {
            let row = if sign < 0.0 {
                0
            } else {
                self.page.rows.len() - 1
            };
            let mut tips: Vec<(Point, usize)> = Vec::new();
            for (s, slot) in self.page.slots.iter().enumerate() {
                if slot.row != row || slot.plain() {
                    continue;
                }
                for (k, ends) in plan[s].iter().enumerate() {
                    let line = &self.lines[s][k];
                    for (end, tip) in ends.iter().enumerate() {
                        let from = line[if end == 0 { 0 } else { line.len() - 1 }];
                        if tip.is_some_and(|t| (t[1] - from[1]) * sign > 0.0) && from[0] > 0.0 {
                            tips.push((from, s));
                        }
                    }
                }
            }
            tips.sort_by(|a, b| b.0[0].total_cmp(&a.0[0]));
            tips
        };
        let (above, below) = (tips(-1.0), tips(1.0));
        // The outlines the blades keep a gap to, drawn once, each with its box.
        let gaps: Vec<(usize, [f64; 4], Contour)> = parts
            .iter()
            .filter_map(|(s, limb)| {
                let contour = limb.contour(0.026 * H);
                Some((*s, bounds(&contour)?, contour))
            })
            .collect();
        let rows = &self.page.rows;
        let h = rows[rows.len() - 1].bottom - rows[0].top;
        let half = self.page.half;
        let count = wild * self.look.weave as f64;
        for k in 0..count.ceil() as usize {
            let up = k % 2 == 0;
            let own = if up { &above } else { &below };
            if own.is_empty() {
                continue;
            }
            let (root, owner) = own[(k / 2) % own.len()];
            let [far, y] = root;
            let sign = if up { -1.0 } else { 1.0 };
            // From the rim inwards, from the middle outwards.
            let to = if far > 0.45 * half {
                [0.22, 0.45, 0.02][k / 2 % 3] * far
            } else {
                (far * 1.9 + 0.35 * H).min(0.95 * half)
            };
            // The last one comes in with the slider.
            let come = (count - k as f64).min(1.0);
            let long = lerp(0.6, 1.0, wild) * random.between(0.85, 1.15) * come;
            let at = |t: f64, v: f64| [lerp(far, to, t), y - sign * v];
            let line = relaxed(
                &through(
                    &[
                        at(0.0, 0.05 * H),
                        at(0.10, -0.26 * H * long),
                        at(0.36, -0.10 * H),
                        at(0.68, 0.5 * h),
                        at(0.93, h * long.min(1.0)),
                        at(1.0, (h + 0.42 * H) * long),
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
                    0.31 * self.weight()
                        * come.max(0.5)
                        * taper(d, 0.2 * H, 0.6)
                        * taper(total - d, 0.75 * total, 0.4)
                })
                .collect();
            let right = Limb { line, half: widths };
            let left = Limb {
                line: right.line.iter().map(|p| [-p[0], p[1]]).collect(),
                half: right.half.clone(),
            };
            let both = [&left, &right];
            let mut trial = Guard {
                esses: guard.esses.clone(),
                holes: Shape::new(),
                tips: guard.tips.clone(),
            };
            if !both
                .iter()
                .all(|limb| trial.accepts(limb, None, 0.1 * H, 0.0))
            {
                continue;
            }
            guard.tips = trial.tips;
            let mirrored = -far;
            let partner = gaps
                .iter()
                .map(|g| g.0)
                .find(|&s| {
                    let slot = &self.page.slots[s];
                    slot.left <= mirrored && mirrored <= slot.left + slot.width
                })
                .unwrap_or(owner);
            for (limb, root) in [(&left, partner), (&right, owner)] {
                let blade = limb.contour(0.0);
                let [left, top, right, bottom] = bounds(&blade).unwrap_or_default();
                // Only the outlines near the blade, or a long name takes seconds.
                let others: Shape = gaps
                    .iter()
                    .filter(|(s, [l, t, r, b], _)| {
                        *s != root && *l <= right && left <= *r && *t <= bottom && top <= *b
                    })
                    .map(|g| g.2.clone())
                    .collect();
                shape.extend(difference(vec![blade], &others));
            }
        }
        shape
    }
}
