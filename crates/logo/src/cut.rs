//! Cut, the metalcore style (ADR-64): tall narrow letters drawn with a hard pen, their free ends
//! cut on the slant like knife edges.
//!
//! The seed picks one of six builds, so that six seeds in a row show all of them: the first and
//! the last letter run down into long points (spires); one flat cut goes through the name and the
//! halves slip; the foot of a letter runs under the name; hairline letters far apart with one tall
//! heavy one; the words locked into one block; and spires once more, wide, leaning and clean.
//!
//! The slider goes from readable to extreme: more wear, longer points, a larger slip, deeper
//! slants and narrower letters.
//!
//! [`letters`] has the letters, [`pen`] draws one, [`layout`] sets a line of them and [`wear`]
//! wears the surface.

mod layout;
mod letters;
mod pen;
mod wear;

use unicode_normalization::UnicodeNormalization;

use crate::geom::{Point, area, bounds, distance, unit};
use crate::lines::{Fit, is_small, lines};
use crate::random::Random;
use crate::shape::{Shape, common, union, without_specks};
use crate::{LETTER_HEIGHT, Layer, Logo, LogoError, Role};

use layout::{Room, Row, Slot, moved, set, signs, small, stacked};
use pen::Pen;

/// The height of a large letter.
const H: f64 = LETTER_HEIGHT;

/// The letters are narrow, so a long name stays on one line.
const FIT: Fit = Fit {
    short: 18,
    letter: 0.33,
    line: 1.2,
    stacked: false,
    uneven: 1.2,
};

/// Thin letters far apart make long lines early.
const THIN_FIT: Fit = Fit {
    short: 14,
    letter: 0.9,
    line: 2.0,
    stacked: false,
    uneven: 1.2,
};

/// The rows of a block: two words are always two rows.
const BLOCK_FIT: Fit = Fit {
    short: 3,
    letter: 0.4,
    line: 1.0,
    stacked: true,
    uneven: 1.0,
};

/// Where the slash runs, of the height of a letter from its top: low, where no letter has a bar.
const SLASH: f64 = 0.725;
/// The most the slash rises or falls over a line, of the height of a letter.
const SLASH_RISE: f64 = 0.06;
/// How far below the lowest ink the long stroke runs, of the height of a letter.
const DROP: f64 = 0.16;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Spires,
    Slash,
    Long,
    Thin,
    Block,
}

/// One of the six builds. The sizes are of the height of a letter; the thin build and the block
/// have pens of their own.
#[derive(Debug, Clone, Copy)]
struct Build {
    kind: Kind,
    wide: f64,
    stem: f64,
    bar: f64,
    /// How worn the surface is; 0 is clean.
    wear: f64,
    /// How far the letters lean: the way to the right for each unit up.
    slant: f64,
}

const fn build(kind: Kind, [wide, stem, bar]: [f64; 3], wear: f64, slant: f64) -> Build {
    Build {
        kind,
        wide,
        stem,
        bar,
        wear,
        slant,
    }
}

const BUILDS: [Build; 6] = [
    build(Kind::Spires, [0.29, 0.104, 0.08], 1.0, 0.0),
    build(Kind::Slash, [0.33, 0.104, 0.08], 0.5, 0.0),
    build(Kind::Long, [0.295, 0.094, 0.076], 0.0, 0.0),
    build(Kind::Thin, [0.5, 0.052, 0.036], 0.0, 0.0),
    build(Kind::Block, [0.36, 0.13, 0.1], 1.3, 0.0),
    build(Kind::Spires, [0.37, 0.09, 0.07], 0.0, 0.2),
];

/// The pen of a build, a little different for each seed.
fn pen(build: &Build, random: &mut Random, slider: f64) -> Pen {
    let mut about = |v: f64, by: f64| H * v * random.between(1.0 - by, 1.0 + by);
    let wide = about(build.wide, 0.05) * (1.05 - 0.1 * slider);
    let stem = about(build.stem, 0.07);
    let bar = about(build.bar, 0.07);
    let thin = build.kind == Kind::Thin;
    Pen {
        high: H,
        wide,
        stem,
        bar,
        // A deep cut makes a thin letter pointed; a square one looks like a screen font.
        cut: if thin { 0.3 * wide } else { 0.75 * stem },
        knife: match build.kind {
            Kind::Thin => 2.0 + slider,
            // Below the cut little is left of a letter, and that has to stay whole.
            Kind::Slash => 0.4 + 0.3 * slider,
            _ => 0.7 + 0.6 * slider,
        },
        tops: thin,
    }
}

/// The lines of a name, set with one pen.
fn rows(name: &str, fit: &Fit, pen: &Pen, room: Room) -> Result<Vec<Row>, LogoError> {
    lines(name, fit)
        .iter()
        .map(|line| set(line, pen, room, |_| None))
        .collect()
}

/// The rows under each other as one shape.
fn together(rows: Vec<Row>, places: &[Point]) -> Shape {
    let placed = rows.into_iter().zip(places);
    placed.flat_map(|(row, &at)| moved(row.shape, at)).collect()
}

/// The large letters of a row.
fn large(row: &Row) -> impl DoubleEndedIterator<Item = &Slot> {
    row.slots.iter().filter(|s| !s.small)
}

/// Where the long points of a row grow: under a stem of the first letter that has one on the
/// left, and of the last that has one on the right.
fn feet(row: &Row) -> [Option<(f64, f64, f64)>; 2] {
    // The stem of an I or a T stands in the middle, and its point runs straight down: one that
    // leans makes a J of it.
    let lean = |s: &Slot, at: f64, side: f64| {
        if at == 0.5 || s.glyph.wide == 0.0 {
            0.0
        } else {
            side
        }
    };
    let left = large(row).find_map(|s| {
        let at = s.glyph.feet.iter().find(|&&at| at <= 0.5)?;
        Some((s.stem(*at), s.pen.stem, lean(s, *at, -1.0)))
    });
    let right = large(row).rev().find_map(|s| {
        let at = s.glyph.feet.last()?;
        (*at >= 0.5 || s.glyph.feet.len() == 1)
            .then(|| (s.stem(*at), s.pen.stem, lean(s, *at, 1.0)))
    });
    let apart = match (left, right) {
        (Some(l), Some(r)) => r.0 - l.0 > l.1,
        _ => true,
    };
    [left, right.filter(|_| apart)]
}

/// The contour turned the way of an outer one, so that it adds to the letters it lies over and
/// takes nothing from them.
fn solid(mut contour: Vec<Point>) -> Vec<Point> {
    if area(&contour) < 0.0 {
        contour.reverse();
    }
    contour
}

/// A long point that grows down out of the stem at `x`, its tip on the side `out`.
fn point(x: f64, stem: f64, long: f64, out: f64) -> Vec<Point> {
    let half = stem / 2.0;
    let knee = H + 0.25 * long;
    vec![
        [x - half, H - stem],
        [x + half, H - stem],
        [x + half, knee],
        [x + out * stem, H + long],
        [x - half, knee],
    ]
}

fn spires(name: &str, pen: &Pen, room: Room, long: f64) -> Result<Shape, LogoError> {
    let rows = rows(name, &FIT, pen, room)?;
    let places = stacked(&rows, 0.12 * H);
    let mut points = Shape::new();
    if let (Some(row), Some(&at)) = (rows.last(), places.last()) {
        for (x, stem, out) in feet(row).into_iter().flatten() {
            points.push(solid(point(x, stem, long, out)));
        }
        points = moved(points, at);
    }
    let mut all = together(rows, &places);
    all.extend(points);
    Ok(all)
}

/// A line of the name, cut along a line that falls `slope` for each unit to the right: the part
/// above slips one way along it, the part below the other, `gap` apart and `slip` each.
fn slash(shape: &Shape, wide: f64, slope: f64, gap: f64, slip: f64) -> Shape {
    let at = |x: f64| SLASH * H + slope * (x - wide / 2.0);
    let (left, right) = (-4.0 * H, wide + 4.0 * H);
    let above = vec![vec![
        [left, -4.0 * H],
        [right, -4.0 * H],
        [right, at(right) - gap],
        [left, at(left) - gap],
    ]];
    let below = vec![vec![
        [left, at(left) + gap],
        [right, at(right) + gap],
        [right, 5.0 * H],
        [left, 5.0 * H],
    ]];
    let [x, y] = unit([1.0, slope]);
    let mut out = moved(common(shape, &above), [slip * x, slip * y]);
    out.extend(moved(common(shape, &below), [-slip * x, -slip * y]));
    out
}

fn slashed(
    name: &str,
    pen: &Pen,
    room: Room,
    random: &mut Random,
    slider: f64,
) -> Result<Shape, LogoError> {
    let mut rows = rows(name, &FIT, pen, room)?;
    let way = random.pick(&[-1.0, 1.0]);
    // Half the slit, and how far each half slips. A letter whose halves slip as far as the next
    // letter is away reads as two other letters.
    let gap = H * (0.008 + 0.006 * slider);
    let slip = H * (0.007 + 0.012 * slider);
    let last = rows.len() - 1;
    for (i, row) in rows.iter_mut().enumerate() {
        // One cut, or two for several lines.
        if i == 0 || i == last {
            let slope = way * (SLASH_RISE * H / row.wide.max(H));
            row.shape = slash(&row.shape, row.wide, slope, gap, slip);
        }
    }
    let places = stacked(&rows, 0.13 * H);
    Ok(together(rows, &places))
}

/// The middle of the stem of `slot` that a stroke under the name can turn out of, on one side.
/// Only a stem at the edge of a letter will do: the I would read as an L with such a foot, and
/// the T as a J.
fn root(slot: &Slot, right: bool) -> Option<f64> {
    let edge = f64::from(u8::from(right));
    let stands = slot.glyph.wide > 0.0 && slot.glyph.feet.contains(&edge);
    stands.then(|| slot.stem(edge))
}

/// The stroke under a row: it turns out of the first or the last letter and runs past the other
/// end into a point, or it lies there by itself with a point at each end. It runs well below the
/// base line, or an F would read as an E.
fn under(row: &Row, stem: f64, reach: f64, right_first: bool) -> Vec<Point> {
    let (_, bottom) = row.reach();
    let top = bottom + DROP * H;
    let thick = 0.8 * stem;
    let (middle, low) = (top + 0.42 * thick, top + thick);
    let first = large(row).next().and_then(|s| Some((s, root(s, false)?)));
    let last = large(row)
        .next_back()
        .and_then(|s| Some((s, root(s, true)?)));
    let mut ways = [first.map(|f| (f, false)), last.map(|l| (l, true))];
    if right_first {
        ways.reverse();
    }
    let wide = row.wide;
    let Some(((slot, x), right)) = ways.into_iter().flatten().next() else {
        return vec![
            [-reach, middle],
            [0.14 * wide, top],
            [0.86 * wide, top],
            [wide + reach, middle],
            [0.86 * wide, low],
            [0.14 * wide, low],
        ];
    };
    let half = slot.pen.stem / 2.0;
    let start = slot.pen.high - slot.pen.stem;
    // As if it grew to the right, and then turned over for one that grows to the left.
    let flip = |x: f64| if right { wide - x } else { x };
    let x = flip(x);
    let taper = (x + half + 0.86 * (wide - x - half)).max(x + half);
    [
        [x - half, start],
        [x + half, start],
        [x + half, top],
        [taper, top],
        [wide + reach, middle],
        [taper, low],
        [x - half + 0.6 * slot.pen.stem, low],
        [x - half, top + 0.45 * thick],
    ]
    .into_iter()
    .map(|[x, y]| [flip(x), y])
    .collect()
}

fn long_stroke(
    name: &str,
    pen: &Pen,
    room: Room,
    random: &mut Random,
    slider: f64,
) -> Result<Shape, LogoError> {
    let rows = rows(name, &FIT, pen, room)?;
    let places = stacked(&rows, 0.12 * H);
    let right_first = random.pick(&[false, true]);
    let reach = H * (0.2 + 0.35 * slider);
    let line = rows.last().zip(places.last()).map(|(row, &at)| {
        let line = under(row, pen.stem, reach, right_first);
        moved(vec![solid(line)], at)
    });
    let mut all = together(rows, &places);
    all.extend(line.into_iter().flatten());
    Ok(all)
}

/// How well a letter does as the tall one: a clear shape that reads when it is large.
fn standing(base: char) -> f64 {
    match base {
        'A' | 'H' | 'T' => 3.0,
        'M' | 'N' | 'K' | 'R' | 'V' | 'Y' => 2.5,
        'B' | 'D' | 'E' | 'F' | 'I' | 'L' | 'P' => 2.0,
        _ => 1.0,
    }
}

/// The number of the letter of a line that is the tall one, about `near` along it (0 to 1). It is
/// never one of a small word, and never a sign: a line without a letter or digit has none.
fn tall_letter(line: &str, near: f64) -> Result<Option<usize>, LogoError> {
    let signs = signs(line)?;
    let last = signs.len().saturating_sub(1).max(1) as f64;
    let score = |i: usize| standing(signs[i].base) - 2.5 * libm::fabs(i as f64 / last - near);
    Ok((0..signs.len())
        .filter(|&i| !signs[i].small && signs[i].base.is_alphanumeric())
        .max_by(|&i, &j| score(i).total_cmp(&score(j))))
}

fn thin(name: &str, pen: &Pen, random: &mut Random, slider: f64) -> Result<Shape, LogoError> {
    let room = Room {
        gap: H * (0.3 + 0.08 * slider),
        space: H * (0.6 + 0.1 * slider),
    };
    let lines = lines(name, &THIN_FIT);
    let near = random.pick(&[0.0, 0.5, 0.5, 1.0]);
    let tall = tall_letter(lines.first().map_or("", String::as_str), near)?;
    // How many times as high as the others.
    let times = 2.2 + 0.6 * slider;
    let heavy = Pen {
        high: H * times,
        wide: 0.56 * H,
        stem: 0.115 * H,
        bar: 0.09 * H,
        cut: 0.16 * H,
        knife: 1.2,
        tops: true,
    };
    // In the middle of its line, or rising out of the first of several.
    let rise = H * (times - 1.0) * if lines.len() == 1 { 0.5 } else { 1.0 };
    let rows = lines
        .iter()
        .enumerate()
        .map(|(k, line)| {
            set(line, pen, room, |i| {
                (k == 0 && Some(i) == tall).then_some((heavy, -rise))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let places = stacked(&rows, 0.45 * H);
    Ok(together(rows, &places))
}

/// A line of a block, or a small word between two of them.
#[derive(Debug, PartialEq)]
enum Part {
    Row(String),
    Band(String),
}

/// The rows of a name in a block, with the small words that stand before and after them set
/// apart.
fn parts(name: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    for line in lines(name, &BLOCK_FIT) {
        let words: Vec<&str> = line.split(' ').collect();
        let large = |w: &&str| !is_small(w);
        let Some(from) = words.iter().position(large) else {
            parts.push(Part::Row(line.clone()));
            continue;
        };
        let to = words.iter().rposition(large).map_or(words.len(), |i| i + 1);
        if from > 0 {
            parts.push(Part::Band(words[..from].join(" ")));
        }
        parts.push(Part::Row(words[from..to].join(" ")));
        if to < words.len() {
            parts.push(Part::Band(words[to..].join(" ")));
        }
    }
    parts
}

/// What a line takes of a width: its letters in units of the width of an A, and what stays as it
/// is.
fn measure(line: &str, stem: f64, room: Room) -> Result<(f64, f64), LogoError> {
    let signs = signs(line)?;
    let words = line.split(' ').count();
    let mut units = 0.0;
    let mut fixed = (signs.len().saturating_sub(words)) as f64 * room.gap
        + words.saturating_sub(1) as f64 * room.space;
    for sign in signs {
        let size = if sign.small { 0.62 } else { 1.0 };
        if sign.glyph.wide == 0.0 {
            fixed += size * stem;
        } else {
            units += size * sign.glyph.wide;
        }
    }
    Ok((units, fixed))
}

/// A bar at each side of a word that does not fill the block: from the edge of the block to
/// short of the word, which starts `left` from the edge; `down` is the middle of the bars.
fn sides(width: f64, left: f64, down: f64, thick: f64) -> Shape {
    let end = left - 0.09 * H;
    if end < 0.1 * H {
        return Shape::new();
    }
    let half = thick / 2.0;
    [(0.0, end), (width - end, width)]
        .into_iter()
        .map(|(from, to)| {
            vec![
                [from, down - half],
                [to, down - half],
                [to, down + half],
                [from, down + half],
            ]
        })
        .collect()
}

/// The widest an A of a block is, of the height of a large letter.
const WIDEST: f64 = 0.7;

/// The words locked into one block, every row as wide as the others. Gives the shape and the
/// width of the thinnest bars of its large letters.
fn block(name: &str, knife: f64) -> Result<(Shape, f64), LogoError> {
    let room = Room {
        gap: 0.035 * H,
        space: 0.14 * H,
    };
    // The width of an A that rows are measured with.
    let usual = 0.36 * H;
    let band_pen = Pen {
        high: 0.2 * H,
        wide: 0.17 * H,
        stem: 0.048 * H,
        bar: 0.038 * H,
        cut: 0.035 * H,
        knife: 0.0,
        tops: false,
    };
    let band_room = Room {
        gap: 0.03 * H,
        space: 0.09 * H,
    };
    let parts = parts(name);
    let mut natural = Vec::new();
    let (mut least, mut bands) = (1.2 * H, Vec::new());
    for part in &parts {
        match part {
            Part::Row(line) => {
                let (units, fixed) = measure(line, 0.13 * H, room)?;
                natural.push(units * usual + fixed);
                least = f64::max(least, units * 0.17 * H + fixed);
            }
            Part::Band(line) => {
                let band = set(line, &band_pen, band_room, |_| None)?;
                least = f64::max(least, band.wide + 0.5 * H);
                bands.push(band);
            }
        }
    }
    let product: f64 = natural.iter().map(|w| libm::log(w.max(1.0))).sum();
    let width = libm::exp(product / natural.len().max(1) as f64).max(least);

    let mut bands = bands.into_iter();
    let mut all = Shape::new();
    let mut thinnest = 0.1 * H;
    let mut floor = 0.0;
    let mut rows = 0;
    let mut letters = 0;
    let gap = 0.075 * H;
    // Each row and band under the one before, `gap` below its ink.
    let place = |row: &Row, shape: Shape, all: &mut Shape, floor: &mut f64| {
        let (top, bottom) = row.reach();
        let down = *floor - top;
        all.extend(moved(shape, [0.0, down]));
        *floor = down + bottom + gap;
    };
    for part in &parts {
        match part {
            Part::Row(line) => {
                let (units, fixed) = measure(line, 0.13 * H, room)?;
                let needed = if units > 0.0 {
                    (width - fixed) / units
                } else {
                    usual
                };
                // A short word beside a long one is not pulled wide: it stands in the middle.
                let wide = needed.min(WIDEST * H);
                // Wide letters are made higher and narrow ones lower, within limits.
                let high = 0.9 * H * libm::sqrt(wide / usual).clamp(0.82, 1.3);
                let stem = (0.4 * wide).min(0.13 * H);
                let bar = (0.8 * stem).min(0.1 * H);
                let pen = Pen {
                    high,
                    wide,
                    stem,
                    bar,
                    cut: 0.75 * stem,
                    knife,
                    tops: false,
                };
                let row = set(line, &pen, room, |_| None)?;
                thinnest = f64::min(thinnest, bar);
                rows += 1;
                letters += row.slots.len();
                let shape = if units > 0.0 && needed <= WIDEST * H {
                    let k = width / row.wide.max(1.0);
                    let mut shape = row.shape.clone();
                    for p in shape.iter_mut().flatten() {
                        p[0] *= k;
                    }
                    shape
                } else {
                    let left = (width - row.wide) / 2.0;
                    let mut shape = moved(row.shape.clone(), [left, 0.0]);
                    // Never beside one letter, nor in a block of one row: a bar at each side
                    // of a stem makes a cross of it.
                    if parts.len() > 1 && row.slots.len() > 1 {
                        shape.extend(sides(width, left, high / 2.0, bar));
                    }
                    shape
                };
                place(&row, shape, &mut all, &mut floor);
            }
            Part::Band(_) => {
                let Some(band) = bands.next() else {
                    continue;
                };
                let left = (width - band.wide) / 2.0;
                let (top, _) = band.reach();
                let middle = floor - top + band_pen.high / 2.0;
                let mut shape = moved(band.shape.clone(), [left, 0.0]);
                shape.extend(sides(width, left, middle - (floor - top), 0.05 * H));
                place(&band, shape, &mut all, &mut floor);
            }
        }
    }
    // One row by itself is no block yet: a heavy bar over and under it makes it one.
    if rows == 1 && parts.len() == 1 && letters > 1 {
        let [_, top, _, bottom] = bounds(all.iter().flatten()).unwrap_or_default();
        let thick = 0.09 * H;
        for y in [top - gap - thick, bottom + gap] {
            all.push(vec![
                [0.0, y],
                [width, y],
                [width, y + thick],
                [0.0, y + thick],
            ]);
        }
    }
    Ok((all, thinnest))
}

/// The logo of the drawn shape, in a box with a margin.
fn finish(mut shape: Shape) -> Logo {
    // Points that all but meet become one, or a notch between them would fold when the SVG
    // rounds it.
    for c in &mut shape {
        c.dedup_by(|p, q| distance(*p, *q) < 1.5);
    }
    let mut shape = without_specks(shape, 12.0);
    shape.retain(|c| c.len() >= 3 && libm::fabs(area(c)) > 0.0);
    let [left, top, right, bottom] = bounds(shape.iter().flatten()).unwrap_or_default();
    let margin = 0.06 * H;
    Logo {
        width: right - left + 2.0 * margin,
        height: bottom - top + 2.0 * margin,
        layers: vec![Layer {
            role: Role::Letter,
            shape: moved(shape, [margin - left, margin - top]),
        }],
    }
}

pub(crate) fn draw(name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    // An accent typed after its letter is one character with it.
    let name: String = name.nfc().collect();
    let build = &BUILDS[(seed % 6) as usize];
    let mut random = Random::new(seed ^ 0x6375_7400_0000);
    let pen = pen(build, &mut random, slider);
    // The halves of a slashed letter need room to slip in.
    let wider = if build.kind == Kind::Slash {
        0.018
    } else {
        0.0
    };
    let room = Room {
        gap: H * (random.between(0.035, 0.048) + wider),
        space: H * random.between(0.15, 0.19),
    };
    let mut bar = small(&pen).bar.max(pen.bar);
    let shape = match build.kind {
        Kind::Spires => {
            let long = H * (0.36 + 0.36 * slider) * random.between(0.9, 1.1);
            spires(&name, &pen, room, long)?
        }
        Kind::Slash => slashed(&name, &pen, room, &mut random, slider)?,
        Kind::Long => long_stroke(&name, &pen, room, &mut random, slider)?,
        Kind::Thin => thin(&name, &pen, &mut random, slider)?,
        Kind::Block => {
            let (shape, thinnest) = block(&name, pen.knife)?;
            bar = thinnest;
            shape
        }
    };
    let mut shape = union(&shape);
    for p in shape.iter_mut().flatten() {
        p[0] += (H - p[1]) * build.slant;
    }
    let amount = build.wear * (0.45 + 0.9 * slider);
    let shape = wear::worn(shape, amount, bar, H, seed);
    Ok(finish(shape))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::contains;

    const PEN: Pen = Pen {
        high: H,
        wide: 145.0,
        stem: 52.0,
        bar: 40.0,
        cut: 39.0,
        knife: 1.0,
        tops: false,
    };
    const ROOM: Room = Room {
        gap: 20.0,
        space: 80.0,
    };

    fn line(text: &str) -> Row {
        set(text, &PEN, ROOM, |_| None).unwrap()
    }

    /// The contours that turn against the largest: the holes.
    fn holes(shape: &Shape) -> Vec<&Vec<Point>> {
        let outer: f64 = shape.iter().map(|c| area(c)).sum();
        shape.iter().filter(|c| area(c) * outer < 0.0).collect()
    }

    /// Every letter keeps its holes after a slash: a hole above the cut stays closed, and one that
    /// the cut runs through keeps a large part on each side of it, with no ink moved into it.
    #[test]
    fn every_letter_keeps_its_holes_after_a_slash() {
        let characters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ẞÞÆŒ&#";
        for c in characters.chars() {
            let row = line(&c.to_string());
            let whole = union(&row.shape);
            for way in [-1.0, 1.0] {
                for (gap, slip) in [(6.0, 11.0), (11.0, 29.0)] {
                    let slope = way * SLASH_RISE * H / row.wide.max(H);
                    let cut = slash(&row.shape, row.wide, slope, gap, slip);
                    let at = |x: f64| SLASH * H + slope * (x - row.wide / 2.0);
                    for hole in holes(&whole) {
                        let [left, top, right, bottom] = bounds(hole.iter()).unwrap();
                        let what = format!("{c} {way} {gap}: {top} to {bottom}");
                        // Where the cut is, over the width of the hole.
                        let (high, low) = (at(left).min(at(right)), at(left).max(at(right)));
                        if bottom < high - gap {
                            let moved = [slip, slip * slope];
                            assert!(
                                holes(&cut).iter().any(|other| {
                                    let [l, t, ..] = bounds(other.iter()).unwrap();
                                    libm::fabs(l - left - moved[0]) < 3.0
                                        && libm::fabs(t - top - moved[1]) < 3.0
                                }),
                                "{what}: no hole"
                            );
                        } else {
                            // The hole is open now: what is left of it above and below is
                            // large, and no bar was cut away at its foot or its head.
                            assert!(high - top > 0.25 * (bottom - top), "{what}: above");
                            assert!(bottom - low > 2.0 * gap, "{what}: below");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_cut_takes_no_bar() {
        // All bars of these lie above the cut, or on the base line: their rows of ink are whole.
        for c in "ABEFHPR48".chars() {
            let row = line(&c.to_string());
            let slope = SLASH_RISE * H / H;
            let cut = slash(&row.shape, row.wide, slope, 11.0, 29.0);
            for y in [0.47, 0.49, 0.56, 0.6] {
                let y = PEN.bar / 2.0 + y * (H - PEN.bar);
                let x = 0.5 * row.wide;
                let whole = union(&row.shape);
                let slip = 29.0 * unit([1.0, slope])[0];
                assert_eq!(
                    contains(&whole, [x, y]),
                    contains(&cut, [x + slip, y + 29.0 * unit([1.0, slope])[1]]),
                    "{c} at {y}"
                );
            }
        }
    }

    #[test]
    fn the_slash_stays_low_on_a_long_line() {
        for wide in [200.0_f64, 2000.0, 9000.0] {
            let slope = SLASH_RISE * H / wide.max(H);
            assert!(libm::fabs(slope * wide) <= SLASH_RISE * H + 1e-9, "{wide}");
        }
    }

    #[test]
    fn points_grow_under_the_first_and_the_last_stem() {
        let row = line("HAMMER");
        let [left, right] = feet(&row);
        assert_eq!(left.unwrap().0, row.slots[0].stem(0.0));
        assert_eq!(right.unwrap().0, row.slots[5].stem(1.0));
        // An O has no stem to stand on: the next letter has.
        let row = line("OATHS");
        let [left, right] = feet(&row);
        assert_eq!(left.unwrap().0, row.slots[1].stem(0.0));
        assert_eq!(right.unwrap().0, row.slots[3].stem(1.0));
        // The point of an I or a T does not lean.
        let [left, right] = feet(&line("IRAT"));
        assert_eq!((left.unwrap().2, right.unwrap().2), (0.0, 0.0));
        // One stem gets one point, and no stem none.
        assert!(feet(&line("I"))[1].is_none());
        assert_eq!(feet(&line("SOS")), [None, None]);
    }

    #[test]
    fn small_words_get_no_point() {
        let row = line("the Hollow");
        let [left, _] = feet(&row);
        assert!(left.unwrap().0 >= row.slots[3].x, "{left:?}");
    }

    #[test]
    fn the_tall_letter_is_never_one_of_a_small_word() {
        for (name, near) in [("of Shame", 0.0), ("Fracture of the Aeon", 0.5)] {
            let signs = signs(name).unwrap();
            let tall = tall_letter(name, near).unwrap().unwrap();
            assert!(!signs[tall].small, "{name}: {tall}");
        }
        assert_eq!(
            tall_letter("Pale Hammer", 0.5),
            Ok(Some(5)),
            "the A of Hammer"
        );
        assert_eq!(tall_letter("Morydi", 0.0), Ok(Some(0)));
        assert_eq!(tall_letter("!\\!", 0.5), Ok(None), "no sign is made tall");
    }

    #[test]
    fn small_words_of_a_block_stand_between_its_rows() {
        use Part::{Band, Row};
        let part = |name: &str| parts(name);
        let row = |t: &str| Row(t.to_string());
        let band = |t: &str| Band(t.to_string());
        assert_eq!(
            part("Fracture of Shame"),
            [row("Fracture"), band("of"), row("Shame")]
        );
        assert_eq!(part("Pale Hammer"), [row("Pale"), row("Hammer")]);
        assert_eq!(part("The Hollow"), [band("The"), row("Hollow")]);
        assert_eq!(part("Morydi"), [row("Morydi")], "a word is never parted");
        assert_eq!(part("Of the"), [row("Of the")]);
    }

    #[test]
    fn every_row_of_a_block_is_as_wide_as_the_block() {
        let (shape, _) = block("It Everlasting of Night", 1.0).unwrap();
        let shape = union(&shape);
        let [left, top, right, bottom] = bounds(shape.iter().flatten()).unwrap();
        // Ink reaches both sides of the block at many heights of every row.
        let mut spans = Vec::new();
        for contour in &shape {
            let [l, t, r, b] = bounds(contour.iter()).unwrap();
            if area(contour) * shape.iter().map(|c| area(c)).sum::<f64>() > 0.0 {
                spans.push([l, t, r, b]);
            }
        }
        let rows = [[top, top + 200.0], [bottom - 200.0, bottom]];
        for [from, to] in rows {
            let inside = spans.iter().filter(|s| s[1] < to && s[3] > from);
            let (l, r) = inside.fold((f64::MAX, f64::MIN), |(l, r), s| (l.min(s[0]), r.max(s[2])));
            assert!(
                l - left < 12.0 && right - r < 12.0,
                "{l} {r} of {left} {right}"
            );
        }
    }

    #[test]
    fn a_letter_the_set_lacks_is_named_whatever_the_build() {
        for seed in 0..6 {
            let error = draw("Morra of Жar", seed, 0.5).unwrap_err();
            assert_eq!(error, LogoError::MissingLetter('Ж'), "{seed}");
        }
    }
}
