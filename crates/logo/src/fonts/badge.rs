//! Badge: an emblem of a thing in the name, or a monogram of its initials, with quiet or heavy
//! type (SPEC §6.7, ADR-63). One line width, one colour.
//!
//! A name with an emblem has three builds: the emblem above the type, between two heavy lines, and
//! inside a ring of type. One without has two: its initials woven, or mirrored in a frame, over the
//! small name. Where no monogram may be made, the type stands alone, above and between. The seed
//! picks the build, so that six seeds in a row show each, and varies the type and the layout.
//! The slider makes everything heavier and wider, and the emblem larger against the type.
//!
//! **No emblem without a reason:** an emblem is drawn only for a word of the name.

mod emblem;
mod monogram;
mod pen;
mod setting;

use unicode_normalization::UnicodeNormalization;

pub use emblem::{Emblem, emblems_in};
pub use monogram::initials;

use crate::lines::{Fit, is_small};
use crate::random::Random;
use crate::shape::{Shape, union};
use crate::{Logo, LogoError, Role};

use super::cast::{mapped, moved};
use super::face::Fonts;
use super::{BADGE, H, broken, finish, frame};
use monogram::{Corners, Hand};
use setting::Setter;

/// A long name takes several lines, so that what stands over it stays large.
const FIT: Fit = Fit {
    short: 13,
    letter: 0.9,
    line: 1.3,
    stacked: false,
    uneven: 1.0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Build {
    Above,
    Between,
    Ring,
    Woven,
    Mirrored,
}

/// What a seed draws of a name.
#[derive(Debug, Clone, PartialEq)]
struct Plan {
    build: Build,
    /// Which of the two or three looks of the build.
    variant: u64,
    emblem: Option<Emblem>,
    /// The initials of a monogram.
    letters: Option<String>,
}

/// The emblem of a seed: of a name with two things or more, the first three seeds show the thing
/// of its last word and the next three the one before.
fn emblem_of(name: &str, seed: u64) -> Option<Emblem> {
    let emblems = emblems_in(name);
    let at = (seed / 3 % 2) as usize % emblems.len().max(1);
    emblems.get(at).copied()
}

fn plan(name: &str, seed: u64, monogram: bool) -> Plan {
    if let Some(emblem) = emblem_of(name, seed) {
        return Plan {
            build: [Build::Above, Build::Between, Build::Ring][(seed % 3) as usize],
            variant: seed / 3 % 2,
            emblem: Some(emblem),
            letters: None,
        };
    }
    let Some(letters) = initials(name).filter(|_| monogram) else {
        return Plan {
            build: [Build::Above, Build::Between][(seed % 2) as usize],
            variant: seed / 2 % 3,
            emblem: None,
            letters: None,
        };
    };
    // Initials that are not mirrored are woven in every seed, in its three looks.
    let (build, variant) = if !monogram::mirrorable(&letters) {
        (Build::Woven, seed % 3)
    } else {
        let build = [Build::Woven, Build::Mirrored][(seed % 2) as usize];
        (build, seed / 2 % 3)
    };
    Plan {
        build,
        variant,
        emblem: None,
        letters: Some(letters),
    }
}

/// How a logo is set: the slider and the little that the seed changes.
struct Setting<'a> {
    fonts: &'a Fonts,
    slider: f64,
    random: Random,
    seed: u64,
}

impl Setting<'_> {
    fn quiet(&self, weight: f64, track: f64) -> Result<Setter<'_>, LogoError> {
        let weight = weight + 0.03 * self.slider;
        let track = track + 0.08 * self.slider;
        Setter::new(self.fonts, BADGE[0], weight, track)
    }

    fn narrow(&self, weight: f64, track: f64) -> Result<Setter<'_>, LogoError> {
        let weight = weight + 0.024 * self.slider;
        let track = track + 0.08 * self.slider;
        Setter::new(self.fonts, BADGE[1], weight, track)
    }

    /// An emblem on a square of `side`, its middle at (0, 0).
    fn emblem(&self, emblem: Emblem, side: f64) -> Shape {
        let line = 8.5 + 2.5 * self.slider;
        let k = side / (200.0 * pen::UNIT);
        let half = 100.0 * pen::UNIT;
        mapped(&emblem.shape(line), |[x, y]| {
            [(x - half) * k, (y - half) * k]
        })
    }
}

fn width(shape: &Shape) -> f64 {
    let [left, _, right, _] = frame(shape);
    right - left
}

/// A bar of `high` from `left` to `right`, around the line `y`.
fn bar(left: f64, right: f64, y: f64, high: f64) -> Shape {
    let (top, bottom) = (y - high / 2.0, y + high / 2.0);
    vec![vec![
        [left, top],
        [right, top],
        [right, bottom],
        [left, bottom],
    ]]
}

fn disc(x: f64, y: f64, radius: f64) -> Shape {
    let round = (0..36).map(|i| {
        let a = f64::from(i) / 36.0 * std::f64::consts::TAU;
        [x + radius * libm::cos(a), y + radius * libm::sin(a)]
    });
    vec![round.collect()]
}

/// Rows under each other, each centred, with its gap to the one above.
fn stacked(rows: Vec<(Shape, f64)>) -> Shape {
    let mut out = Shape::new();
    let mut floor = 0.0;
    for (row, gap) in rows {
        let [left, top, right, bottom] = frame(&row);
        let gap = if out.is_empty() { 0.0 } else { gap };
        let at = [-(left + right) / 2.0, floor + gap - top];
        floor += gap + bottom - top;
        out.extend(moved(&row, at));
    }
    out
}

/// The lines of the name in quiet type, under each other.
fn name_rows(setter: &Setter, name: &str, size: f64) -> Result<Shape, LogoError> {
    let mut rows = Vec::new();
    for line in broken(name, &FIT) {
        rows.push((setter.line(&line, size)?, 0.5 * H * size));
    }
    Ok(stacked(rows))
}

/// The emblem over quiet type, or the type alone between two rules.
fn above(set: &mut Setting, name: &str, plan: &Plan) -> Result<Shape, LogoError> {
    let variant = plan.variant;
    let setter = match variant {
        0 => set.quiet(0.004, 0.3)?,
        1 => set.narrow(0.0, 0.42)?,
        _ => set.quiet(0.04, 0.16)?,
    };
    let text = name_rows(&setter, name, 1.0)?;
    let wide = width(&text);
    let rule = (0.08 + 0.07 * set.slider) * H;
    let mut rows = Vec::new();
    match plan.emblem {
        Some(emblem) => {
            let side = ((4.3 + 1.2 * set.slider) * H).max(0.42 * wide);
            let side = side * set.random.between(0.95, 1.05);
            rows.push((set.emblem(emblem, side), 0.0));
            if variant == 1 {
                rows.push((bar(0.0, 0.34 * side, 0.0, rule), 0.55 * H));
                rows.push((text, 0.6 * H));
            } else {
                rows.push((text, 0.8 * H));
            }
        }
        None => {
            // Rules over and under the name, short ones with a dot between, or one heavy bar.
            let reach = wide.max(3.0 * H);
            match variant {
                0 => {
                    rows.push((bar(0.0, reach, 0.0, rule), 0.0));
                    rows.push((text, 0.7 * H));
                    rows.push((bar(0.0, reach, 0.0, rule), 0.7 * H));
                }
                1 => {
                    let mut dots = bar(-1.9 * H, -0.5 * H, 0.0, rule);
                    dots.extend(bar(0.5 * H, 1.9 * H, 0.0, rule));
                    dots.extend(disc(0.0, 0.0, 0.17 * H));
                    rows.push((dots.clone(), 0.0));
                    rows.push((text, 0.7 * H));
                    rows.push((dots, 0.7 * H));
                }
                _ => {
                    rows.push((text, 0.0));
                    rows.push((bar(0.0, 0.6 * reach, 0.0, 3.0 * rule), 0.6 * H));
                }
            }
        }
    }
    Ok(stacked(rows))
}

/// The words over the emblem, the small ones beside it and the words under it. The cut is where
/// the two parts are about as long, best at small words.
fn split(name: &str) -> [String; 3] {
    let words: Vec<&str> = name.split_whitespace().collect();
    let large: Vec<usize> = (0..words.len()).filter(|&i| !is_small(words[i])).collect();
    let length = |from: usize, to: usize| words[from..to].join(" ").chars().count() as f64;
    let cut = large.windows(2).min_by(|a, b| {
        let cost = |pair: &[usize]| {
            let off = length(0, pair[0] + 1) - length(pair[1], words.len());
            // Small words have a place of their own between the two.
            let small = if pair[1] > pair[0] + 1 { 4.0 } else { 0.0 };
            off.abs() - small
        };
        cost(a).total_cmp(&cost(b))
    });
    match cut {
        Some(&[over, under]) => [
            words[..=over].join(" "),
            words[over + 1..under].join(" "),
            words[under..].join(" "),
        ],
        _ => [words.join(" "), String::new(), String::new()],
    }
}

/// Lines of heavy type, all set to the width `wide`.
fn blocked(lines: &[Shape], wide: f64, tall: f64) -> Vec<(Shape, f64)> {
    lines
        .iter()
        .map(|line| {
            // A very short word stays narrower than the rest.
            let across = (wide / width(line).max(1.0)).min(1.8);
            // A short word gets higher and wider, but no letter far out of its shape.
            let up = across.clamp(0.7, 1.45).clamp(across * 0.7, across * 1.4);
            let line = mapped(line, |[x, y]| [x * across, y * up * tall]);
            (line, 0.3 * H)
        })
        .collect()
}

/// Two heavy words of one width with the emblem between them.
fn between(set: &mut Setting, name: &str, plan: &Plan) -> Result<Shape, LogoError> {
    let variant = plan.variant;
    let [over, small, under] = split(name);
    let heavy = match variant {
        0 => set.narrow(0.004, 0.02)?,
        1 => Setter::new(set.fonts, BADGE[2], 0.022 * set.slider, 0.02)?,
        _ => set.quiet(0.03, 0.02)?,
    };
    let mut parts = Vec::new();
    for text in [&over, &under] {
        let mut lines = Vec::new();
        if !text.is_empty() {
            for line in broken(text, &FIT) {
                lines.push(heavy.line(&line, 1.0)?);
            }
        }
        parts.push(lines);
    }
    let all: Vec<f64> = parts.iter().flatten().map(width).collect();
    let mean = all.iter().sum::<f64>() / all.len().max(1) as f64;
    let wide = mean.clamp(4.6 * H, 9.0 * H);
    let tall = (1.0 + 0.25 * set.slider) * set.random.between(0.96, 1.04);
    let under_lines = parts.pop().unwrap_or_default();
    let over_lines = parts.pop().unwrap_or_default();

    let rule = (0.1 + 0.09 * set.slider) * H;
    let words = set.quiet(0.02, 0.18)?;
    // Small words stand over each other, so that they can be read beside the emblem.
    let mut said_rows = Vec::new();
    for word in small.split_whitespace() {
        said_rows.push((words.line(word, 0.55)?, 0.22 * H));
    }
    let mut said = stacked(said_rows);
    let half = wide / 2.0;
    let middle = match plan.emblem {
        Some(emblem) => {
            let side = 0.46 * wide;
            let art = set.emblem(emblem, side);
            let [left, top, right, bottom] = frame(&art);
            let art = moved(&art, [-(left + right) / 2.0, -(top + bottom) / 2.0]);
            let edge = width(&art) / 2.0 + 0.4 * H;
            let mut row = art;
            let mut sides = vec![(edge, half)];
            if said.is_empty() {
                sides.push((-half, -edge));
            } else {
                // The small words stand in place of the line on the left.
                let room = (half - edge).max(0.9 * H);
                let k = (room / width(&said)).min(1.0);
                let [_, top, _, bottom] = frame(&said);
                let place = [-edge - room / 2.0, -k * (top + bottom) / 2.0];
                said = mapped(&said, |[x, y]| [x * k + place[0], y * k + place[1]]);
                row.extend(said);
            }
            for (from, to) in sides {
                if to - from > 0.3 * H {
                    if variant == 1 {
                        row.extend(bar(from, to, -0.14 * H, 0.6 * rule));
                        row.extend(bar(from, to, 0.14 * H, 0.6 * rule));
                    } else {
                        row.extend(bar(from, to, 0.0, rule));
                    }
                }
            }
            row
        }
        None if said.is_empty() => {
            let mut row = bar(-half, half, 0.0, rule);
            if variant == 1 {
                row.extend(bar(-half, half, 0.4 * H, 0.6 * rule));
            }
            row
        }
        None => {
            // One line of them, in the middle of the rule.
            said = words.line(&small, 0.55)?;
            let edge = width(&said) / 2.0 + 0.35 * H;
            let [_, top, _, bottom] = frame(&said);
            let mut row = moved(&said, [0.0, -(top + bottom) / 2.0]);
            if half - edge > 0.3 * H {
                row.extend(bar(-half, -edge, 0.0, rule));
                row.extend(bar(edge, half, 0.0, rule));
            }
            row
        }
    };

    let mut rows = blocked(&over_lines, wide, tall);
    rows.push((middle, 0.4 * H));
    for (i, (line, gap)) in blocked(&under_lines, wide, tall).into_iter().enumerate() {
        rows.push((line, if i == 0 { 0.4 * H } else { gap }));
    }
    Ok(stacked(rows))
}

/// The words over the emblem in a ring, and those under it.
fn arcs(name: &str) -> [String; 2] {
    let words: Vec<&str> = name.split_whitespace().collect();
    let length = |part: &[&str]| part.join(" ").chars().count() as f64;
    let cut = (1..words.len()).min_by(|&a, &b| {
        let cost = |k: usize| {
            let off = (length(&words[..k]) - length(&words[k..])).abs();
            // "the" and "of" don't end the upper part.
            off + if is_small(words[k - 1]) { 20.0 } else { 0.0 }
        };
        cost(a).total_cmp(&cost(b))
    });
    match cut {
        Some(k) => [words[..k].join(" "), words[k..].join(" ")],
        None => [words.join(" "), String::new()],
    }
}

/// The name around the emblem, inside a thin ring.
fn ringed(set: &mut Setting, name: &str, plan: &Plan) -> Result<Shape, LogoError> {
    let variant = plan.variant;
    let setter = match variant {
        0 => set.quiet(0.03, 0.18)?,
        _ => set.narrow(0.006, 0.24)?,
    };
    let [over, under] = arcs(name);
    let (up, low) = (setter.length(&over)?, setter.length(&under)?);
    let pi = std::f64::consts::PI;
    let radius = (3.7 * H)
        .max(up.max(low) / (0.8 * pi))
        .max((up + low) / (1.7 * pi));
    let mut out = setter.around(&over, radius, false)?;
    let dot = 0.14 * H;
    if under.is_empty() {
        for angle in [-0.3, 0.0, 0.3] {
            out.extend(disc(
                radius * libm::sin(angle),
                radius * libm::cos(angle),
                dot,
            ));
        }
    } else {
        out.extend(setter.around(&under, radius, true)?);
        // A dot in the middle of each gap, where there is one.
        if up.max(low) < 0.78 * pi * radius {
            out.extend(disc(-radius, 0.0, dot));
            out.extend(disc(radius, 0.0, dot));
        }
    }
    let line = (0.11 + 0.08 * set.slider) * H;
    out.extend(monogram::ring(radius + 1.05 * H, line));
    let mut inner = radius - 0.5 * H;
    if variant == 1 {
        out.extend(monogram::ring(radius - 0.95 * H, 0.6 * line));
        inner = radius - 0.95 * H;
    }
    if let Some(emblem) = plan.emblem {
        let side = 1.5 * inner * set.random.between(0.96, 1.03);
        let art = set.emblem(emblem, side);
        let [left, top, right, bottom] = frame(&art);
        out.extend(moved(&art, [-(left + right) / 2.0, -(top + bottom) / 2.0]));
    }
    Ok(out)
}

/// The initials over the small name.
fn initialed(set: &mut Setting, name: &str, plan: &Plan) -> Result<Shape, LogoError> {
    let variant = plan.variant;
    // Where all six seeds are woven, the name's type changes with the second three.
    let other = variant == 2 || (plan.build == Build::Woven && set.seed % 6 >= 3);
    let setter = if other {
        set.narrow(0.0, 0.4)?
    } else {
        set.quiet(0.012, 0.32)?
    };
    let text = name_rows(&setter, name, 1.0)?;
    let letters = plan.letters.as_deref().unwrap_or_default();
    let tall = (0.55 * width(&text)).clamp(5.6 * H, 8.5 * H);
    let tall = tall * set.random.between(0.96, 1.04);
    let sign = sign(letters, plan.build, variant, tall, set.slider);
    let mut rows = vec![(sign, 0.0)];
    // Where all six seeds are woven, the second three have a rule over the name.
    if plan.build == Build::Woven && set.seed % 6 >= 3 {
        let rule = (0.1 + 0.08 * set.slider) * H;
        rows.push((bar(0.0, 0.3 * tall, 0.0, rule), 0.8 * H));
        rows.push((text, 0.8 * H));
    } else {
        rows.push((text, 0.9 * H));
    }
    Ok(stacked(rows))
}

/// The pen of a weave of `count` letters of about `tall`, and how far each letter is placed from
/// the one before: to the right in widths of that one, and down in heights.
fn woven_hand(count: usize, variant: u64, tall: f64, slider: f64) -> (Hand, [f64; 2]) {
    let step = [[0.7, 0.42], [0.86, 0.08], [0.66, 0.52]][variant as usize % 3];
    let high = tall / (1.0 + step[1] * (count - 1) as f64);
    // Wide, light letters with short corners: the gaps of a weave need straight stretches.
    let hand = Hand {
        high,
        wide: 0.64 * high,
        pen: (0.05 + 0.022 * slider) * high,
        corners: if variant == 1 {
            Corners::Round
        } else {
            Corners::Cut
        },
        reach: 0.18,
    };
    (hand, step)
}

/// The initials as one sign of about `tall`: woven, mirrored or, for one letter, in a ring.
fn sign(letters: &str, build: Build, variant: u64, tall: f64, slider: f64) -> Shape {
    let weight = 0.072 + 0.04 * slider;
    match build {
        Build::Mirrored => {
            let rows = letters.chars().take(2).count();
            let high = if rows == 1 { 0.82 * tall } else { 0.5 * tall };
            let hand = Hand {
                high,
                wide: if rows == 1 { 0.42 } else { 0.62 } * high,
                pen: weight * high,
                corners: if variant == 1 {
                    Corners::Round
                } else {
                    Corners::Cut
                },
                reach: 0.27,
            };
            let gap = 0.9 * hand.pen;
            let mut sign = monogram::mirrored(letters, &hand, gap);
            let [left, top, right, bottom] = frame(&sign);
            sign = moved(&sign, [-(left + right) / 2.0, -(top + bottom) / 2.0]);
            let pad = 3.0 * hand.pen;
            let half = [
                ((right - left) / 2.0 + pad).max(0.3 * tall),
                (bottom - top) / 2.0 + pad,
            ];
            let line = 0.32 * hand.pen;
            match variant {
                0 => sign.extend(monogram::frame(half, 1.2 * pad, line, Corners::Round)),
                1 => sign.extend(monogram::frame(half, 1.1 * pad, line, Corners::Cut)),
                _ => {
                    let inner = [half[0] - 3.0 * line, half[1] - 3.0 * line];
                    sign.extend(monogram::frame(half, 0.9 * pad, line, Corners::Round));
                    sign.extend(monogram::frame(inner, 0.7 * pad, line, Corners::Round));
                }
            }
            sign
        }
        _ => {
            let count = letters.chars().take(3).count();
            if count > 1 {
                let (hand, step) = woven_hand(count, variant, tall, slider);
                let mut sign = monogram::woven(letters, &hand, step);
                if variant == 2 {
                    // The frame is measured by a pen as heavy as that of a single letter.
                    sign = framed(sign, tall, 1.44 * hand.pen);
                }
                sign
            } else {
                single(letters, tall, weight, variant)
            }
        }
    }
}

/// A sign inside a square frame with round corners, which no crossing arms make into a wheel
/// cross as a ring would.
fn framed(sign: Shape, tall: f64, pen: f64) -> Shape {
    let [left, top, right, bottom] = frame(&sign);
    let mut out = moved(&sign, [-(left + right) / 2.0, -(top + bottom) / 2.0]);
    let pad = 2.6 * pen;
    let half = [
        ((right - left) / 2.0 + pad).max(0.42 * tall),
        (bottom - top) / 2.0 + pad,
    ];
    out.extend(monogram::frame(half, 1.1 * pad, 0.35 * pen, Corners::Round));
    out
}

/// One initial in a ring or a frame of `tall`.
fn single(letter: &str, tall: f64, weight: f64, variant: u64) -> Shape {
    let high = 0.56 * tall;
    let hand = Hand {
        high,
        wide: 0.66 * high,
        pen: weight * high,
        corners: if variant == 1 {
            Corners::Cut
        } else {
            Corners::Round
        },
        reach: 0.27,
    };
    let first = letter.chars().next();
    let mut sign = first.map(|c| hand.alone(c)).unwrap_or_default();
    let [left, top, right, bottom] = frame(&sign);
    sign = moved(&sign, [-(left + right) / 2.0, -(top + bottom) / 2.0]);
    let line = 0.55 * hand.pen;
    let ringed = first.is_some_and(monogram::ringable);
    let radius = tall / 2.0;
    match (variant, ringed) {
        (0, true) => sign.extend(monogram::ring(radius, line)),
        (1, true) => {
            sign.extend(monogram::ring(radius, 0.7 * line));
            sign.extend(monogram::ring(radius - 1.8 * line, 0.5 * line));
        }
        _ => {
            let half = [0.82 * radius, 0.92 * radius];
            let corners = if variant == 1 {
                Corners::Cut
            } else {
                Corners::Round
            };
            let corner = if variant == 0 { 0.2 } else { 0.4 };
            sign.extend(monogram::frame(half, corner * radius, line, corners));
            if variant == 2 {
                let inner = [half[0] - 2.2 * line, half[1] - 2.2 * line];
                sign.extend(monogram::frame(inner, 0.3 * radius, 0.55 * line, corners));
            }
        }
    }
    sign
}

/// Every look of the monogram of `letters`, without the name: what the test for signs compares.
#[cfg(test)]
pub(crate) fn looks(letters: &str, slider: f64) -> Vec<(String, Logo)> {
    let mut builds = vec![Build::Woven];
    if monogram::mirrorable(letters) {
        builds.push(Build::Mirrored);
    }
    let mut out = Vec::new();
    for build in builds {
        for variant in 0..3 {
            let shape = sign(letters, build, variant, 7.0 * H, slider);
            let logo = finish(vec![(Role::Letter, shape)]);
            out.push((format!("{letters} {build:?} {variant} at {slider}"), logo));
        }
    }
    out
}

pub(crate) fn draw(
    fonts: &Fonts,
    name: &str,
    seed: u64,
    slider: f64,
    monogram: bool,
) -> Result<Logo, LogoError> {
    let plan = plan(name, seed, monogram);
    let mut set = Setting {
        fonts,
        slider,
        random: Random::new(seed ^ 0x6261_6467_6500),
        seed,
    };
    let shape = match plan.build {
        Build::Above => above(&mut set, name, &plan)?,
        Build::Between => between(&mut set, name, &plan)?,
        Build::Ring => ringed(&mut set, name, &plan)?,
        Build::Woven | Build::Mirrored => initialed(&mut set, name, &plan)?,
    };
    Ok(finish(vec![(Role::Letter, shape)]))
}

/// Whether a ring may stand around the letter of the small mark. Its plain capital decides, so
/// that an accent changes nothing: an Ä has no ring, as an A has none. A letter that is no plain
/// capital with accents has none either: an Æ is read as an A, an Ø, Ł or Đ has a stroke through
/// it, and nothing is lost without a ring around a Þ, an Œ, an ẞ or a sign.
fn ring_around(letter: &str) -> bool {
    letter.nfd().next().is_some_and(|base| {
        (base.is_ascii_uppercase() || base.is_ascii_digit()) && monogram::ringable(base)
    })
}

/// The small mark: the emblem of the logo alone, or the first letter of the name, heavy, in a
/// ring where a ring suits it.
pub(crate) fn mark(fonts: &Fonts, name: &str, letter: &str, seed: u64) -> Result<Logo, LogoError> {
    let shape = match emblem_of(name, seed) {
        Some(emblem) => {
            // A heavier line than in the logo, for 32 pixels.
            let shape = emblem.shape(11.0);
            mapped(&shape, |[x, y]| {
                [x * H / (40.0 * pen::UNIT), y * H / (40.0 * pen::UNIT)]
            })
        }
        None => {
            let setter = Setter::new(fonts, BADGE[0], 0.05, 0.0)?;
            let mut shape = setter.line(letter, 1.0)?;
            if ring_around(letter) {
                let [left, top, right, bottom] = frame(&shape);
                shape = moved(&shape, [-(left + right) / 2.0, -(top + bottom) / 2.0]);
                let radius = 0.5 * libm::hypot(right - left, bottom - top) + 0.28 * H;
                shape.extend(monogram::ring(radius.max(0.85 * H), 0.13 * H));
            }
            union(&shape)
        }
    };
    Ok(finish(vec![(Role::Letter, shape)]))
}

#[cfg(test)]
mod tests;
