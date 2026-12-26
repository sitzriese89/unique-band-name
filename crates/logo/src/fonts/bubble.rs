//! Bubble: fat letters that lie over each other, with a clear line around each, a solid shadow
//! and a shine. The holes and slots of the letters stay open.
//!
//! The slider makes the letters turn, jump and overlap more and the shadow deeper. The seed picks
//! one of six builds, which differ in the case, the line and the shadow, and the font.

use crate::brush::{End, Node, stroke};
use crate::geom::{Point, add, area, distance, dot, normal, rotate, sub, unit};
use crate::lines::{Fit, is_small};
use crate::random::Random;
use crate::shape::{Shape, common, difference, union};
use crate::{Logo, LogoError, Role};

use super::cast::{
    Shadow, Way, bent, filled, grown, mapped, moved, shadow, without_crumbs, without_slivers,
};
use super::face::{Fonts, Letters, Sign, read};
use super::spacing::{Room, below, row};
use super::{BUBBLE, H, broken, finish, frame, together};

const FIT: Fit = Fit {
    short: 8,
    letter: 0.75,
    line: 1.0,
    stacked: false,
    uneven: 1.3,
};

/// The clear line around a letter.
const GAP: f64 = 0.042 * H;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Case {
    Upper,
    Lower,
    /// A capital first.
    Title,
}

#[derive(Debug, Clone, Copy)]
struct Build {
    case: Case,
    /// How far the line rises to the right, and how far it is bent up in the middle.
    rise: f64,
    arch: f64,
    /// Where the shadow falls, for each unit of depth.
    fall: Point,
    /// How wide the shadow stands out around the word.
    rim: f64,
    /// How much larger the first letter is.
    first: f64,
}

const BUILDS: [Build; 6] = [
    Build {
        case: Case::Upper,
        rise: 0.05,
        arch: 0.0,
        fall: [0.6, 0.8],
        rim: 0.0,
        first: 0.2,
    },
    Build {
        case: Case::Title,
        rise: 0.14,
        arch: 0.0,
        fall: [-0.7, 0.75],
        rim: 0.0,
        first: 0.15,
    },
    Build {
        case: Case::Upper,
        rise: 0.0,
        arch: 0.3,
        fall: [0.0, 1.0],
        rim: 0.09,
        first: 0.0,
    },
    Build {
        case: Case::Lower,
        rise: 0.0,
        arch: 0.0,
        fall: [0.7, 0.7],
        rim: 0.08,
        first: 0.0,
    },
    Build {
        case: Case::Upper,
        rise: 0.16,
        arch: 0.0,
        fall: [-0.8, 0.65],
        rim: 0.0,
        first: 0.0,
    },
    Build {
        case: Case::Title,
        rise: 0.0,
        arch: -0.25,
        fall: [0.0, 1.0],
        rim: 0.0,
        first: 0.3,
    },
];

/// A letter whose small holes are a little larger, so that they stay open in small print. The
/// bars around them, as in an e, keep a width.
fn opened(shape: &Shape) -> Shape {
    let whole = filled(shape);
    if whole.len() == shape.len() {
        return whole;
    }
    let core = grown(&whole, -0.1 * H);
    let thin = grown(&whole, -0.07 * H);
    let mut wide = Shape::new();
    for hole in shape.iter().filter(|c| area(c) < 0.0) {
        let mut hole = hole.clone();
        hole.reverse();
        let small = libm::sqrt(area(&hole)) < 0.2 * H;
        let hole = vec![hole];
        let mut larger = [0.05, 0.035, 0.02].iter().map(|by| grown(&hole, by * H));
        let fits = |wider: &Shape| small && difference(wider.clone(), &core).is_empty();
        // A bar thinner than the clear lines would be cut through: it takes room from the hole.
        let own = || common(&hole, &thin);
        wide.extend(larger.find(fits).unwrap_or_else(own));
    }
    difference(whole, &union(&wide))
}

/// The shine on a letter: a short round line inside its upper left edge.
/// Nothing where the letter is too thin for it or another one lies there.
fn shine(letter: &Shape, seen: &Shape) -> Shape {
    let light = unit([-0.55, -0.83]);
    let inner = grown(letter, -0.085 * H);
    let [_, top, _, bottom] = frame(letter);
    let upper = 0.55 * top + 0.45 * bottom;
    let mut best: Vec<Point> = Vec::new();
    for c in inner.iter().filter(|c| area(c) > 0.0) {
        let n = c.len();
        let lit = |i: usize| {
            let out = normal(unit(sub(c[(i + 1) % n], c[i % n])));
            c[i % n][1] < upper && -dot(out, light) > 0.72
        };
        let Some(start) = (0..n).find(|&i| !lit(i)) else {
            continue;
        };
        let mut run: Vec<Point> = Vec::new();
        for i in start..=start + n {
            if lit(i) {
                run.push(c[i % n]);
                continue;
            }
            if !run.is_empty() {
                run.push(c[i % n]);
            }
            let high = |r: &[Point]| r.first().map_or(f64::MAX, |p| p[1]);
            let long = |r: &[Point]| r.windows(2).map(|w| distance(w[0], w[1])).sum::<f64>();
            // The highest of those that are long enough to see.
            if long(&run) > 0.09 * H && (best.is_empty() || high(&run) < high(&best) - 0.1 * H) {
                best = std::mem::take(&mut run);
            }
            run.clear();
        }
    }
    if best.len() < 2 {
        return Shape::new();
    }
    let nodes: Vec<Node> = best.iter().map(|&at| Node { at, hard: false }).collect();
    let mut line = Shape::new();
    stroke(&mut line, &nodes, false, 0.055 * H, End::Round);
    // With ink all around it.
    let mut around = Shape::new();
    stroke(&mut around, &nodes, false, 0.115 * H, End::Round);
    let around = union(&around);
    let lost = difference(around.clone(), seen);
    let whole: f64 = around.iter().map(|c| area(c)).sum();
    let lost: f64 = lost.iter().map(|c| area(c)).sum();
    if lost > 0.01 * whole {
        Shape::new()
    } else {
        line
    }
}

fn cased(signs: &[Sign], case: Case, small: bool) -> Vec<Sign> {
    let mut first = true;
    let sign = |s: &Sign| {
        let start = std::mem::take(&mut first);
        match case {
            Case::Upper => s.upper(),
            Case::Title if start && !small => s.upper(),
            _ => s.lower(),
        }
    };
    signs.iter().map(sign).collect()
}

/// The letters in their places, line by line, and where each line starts and the last one ends.
struct Placed {
    letters: Vec<Shape>,
    starts: Vec<usize>,
}

fn place(
    fonts: &Fonts,
    name: &str,
    seed: u64,
    slider: f64,
    random: &mut Random,
) -> Result<Placed, LogoError> {
    let build = BUILDS[(seed % 6) as usize];
    let font = BUBBLE[(seed.wrapping_add(seed / 6) % BUBBLE.len() as u64) as usize];
    let letters = Letters::of(fonts, font)?;
    let room = Room {
        air: -0.025 * H - 0.07 * H * slider,
        least: -0.07 * H - 0.11 * H * slider,
        space: 0.38 * H,
    };
    let bounce = 0.2 + 1.3 * slider;
    let mut rows: Vec<Vec<Shape>> = Vec::new();
    let mut count = 0;
    for line in broken(name, &FIT) {
        let mut words = Vec::new();
        let phase = random.between(0.0, 6.0);
        for word in line.split(' ') {
            let signs = cased(&read(word)?, build.case, is_small(word) && count > 0);
            let mut word = Vec::new();
            for sign in &signs {
                let shape = opened(&letters.letter(sign));
                let i = f64::from(count);
                // One leans left, the next one right.
                let turn = 0.11 * bounce * libm::sin(2.4 * i + phase);
                let jump = 0.06 * H * bounce * libm::cos(2.0 * i + phase);
                let mut size = 1.0 + 0.06 * bounce * libm::cos(1.7 * i + phase);
                if count == 0 {
                    size += build.first * (0.6 + 0.8 * slider);
                }
                let [left, _, right, _] = frame(&shape);
                let middle = [(left + right) / 2.0, -0.4 * H];
                word.push(mapped(&shape, |p| {
                    let p = rotate(sub(p, middle), turn);
                    add([p[0] * size, p[1] * size], add(middle, [0.0, jump]))
                }));
                count += 1;
            }
            words.push(word);
        }
        rows.push(row(words, &room).into_iter().flatten().collect());
    }
    // The lines about as wide as each other, each a little over the one above it.
    let wide = |row: &[Shape]| {
        let [left, _, right, _] = frame(&together(row));
        (left, right - left)
    };
    let mean = rows.iter().map(|r| wide(r).1).product::<f64>();
    let mean = libm::pow(mean, 1.0 / rows.len() as f64);
    let mut all: Vec<Shape> = Vec::new();
    let mut above = Shape::new();
    let mut starts = vec![0];
    for row in &rows {
        let (left, own) = wide(row);
        let k = (mean / own).clamp(0.75, 1.35);
        let to = |p: Point| [(p[0] - left - own / 2.0) * k, p[1] * k];
        let row: Vec<Shape> = row.iter().map(|s| mapped(s, to)).collect();
        let level = together(&row);
        let far = if above.is_empty() {
            0.0
        } else {
            below(&above, &level, -0.05 * H - 0.05 * H * slider)
        };
        above.extend(moved(&level, [0.0, far]));
        all.extend(row.iter().map(|s| moved(s, [0.0, far])));
        starts.push(all.len());
    }
    let half = (mean / 2.0).max(H);
    let arch = build.arch * (0.5 + slider) * 0.8 * H * (half / (2.5 * H)).min(1.0);
    let rise = build.rise * (0.6 + 0.8 * slider);
    let line = |[x, y]: Point| {
        let u = x / half;
        [x, y - rise * x + arch * u * u]
    };
    for letter in &mut all {
        *letter = bent(letter, line);
    }
    Ok(Placed {
        letters: all,
        starts,
    })
}

/// What is seen of each letter, with a clear line around those that lie over it.
fn seen(Placed { letters, starts }: &Placed) -> Vec<Shape> {
    let clear: Vec<Shape> = letters.iter().map(|s| filled(&grown(s, GAP))).collect();
    let boxes: Vec<[f64; 4]> = clear.iter().map(frame).collect();
    let touch =
        |a: [f64; 4], b: [f64; 4]| a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3];
    let mut out = Vec::with_capacity(letters.len());
    for (i, letter) in letters.iter().enumerate() {
        // A letter lies over the one to its right: most are open at the right, where a letter
        // over them would close the slots of an E or an S. A line lies over the one above it.
        let line = starts.iter().filter(|&&s| s <= i).count();
        let start = starts[line - 1];
        let end = starts[line];
        let next = starts.get(line + 1).copied().unwrap_or(end);
        let over = (start..i).rev().take(2).chain(end..next);
        let over = together(
            over.filter(|&j| touch(boxes[i], boxes[j]))
                .map(|j| &clear[j]),
        );
        if over.is_empty() {
            out.push(letter.clone());
            continue;
        }
        let seen = without_slivers(&difference(letter.clone(), &over), 0.035 * H);
        out.push(without_crumbs(&seen, 0.006 * H * H, 0.0012 * H * H));
    }
    out
}

pub(crate) fn draw(fonts: &Fonts, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let mut random = Random::new(seed ^ 0x6275_6262_6c65);
    let build = BUILDS[(seed % 6) as usize];
    let placed = place(fonts, name, seed, slider, &mut random)?;
    let seen = seen(&placed);
    let mut shines = Shape::new();
    for (letter, seen) in placed.letters.iter().zip(&seen) {
        shines.extend(shine(letter, seen));
    }
    let face = together(&seen);
    let depth = H * (0.13 + 0.27 * slider) * random.between(0.9, 1.1);
    let how = Shadow {
        way: Way::Along([build.fall[0] * depth, build.fall[1] * depth]),
        gap: GAP,
        rim: build.rim * H,
    };
    let shade = shadow(&union(&together(&placed.letters)), &how);
    Ok(finish(vec![
        (Role::Letter, difference(face, &union(&shines))),
        (Role::Shadow, shade),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(shape: &Shape) -> f64 {
        shape.iter().map(|c| area(c)).sum()
    }

    /// The letters of names with every hole and slot next to every kind of neighbour, as placed
    /// and as seen.
    fn drawn() -> impl Iterator<Item = (String, char, Shape, Shape, Shape)> {
        let names = [
            "OBOE",
            "DEEPEST",
            "GOODBEAR",
            "PEEPED",
            "RODEO",
            "SEE THE SEA",
            "BADE DOE",
        ];
        let settings = (0..12).flat_map(|seed| [0.0, 0.5, 1.0].map(|slider| (seed, slider)));
        settings.flat_map(move |(seed, slider)| {
            names.into_iter().flat_map(move |name| {
                let mut random = Random::new(seed);
                let fonts = Fonts::built_in();
                let placed = place(&fonts, name, seed, slider, &mut random).unwrap();
                let seen = seen(&placed);
                let face = together(&seen);
                let letters: Vec<char> = broken(name, &FIT)
                    .concat()
                    .replace(' ', "")
                    .chars()
                    .collect();
                assert_eq!(letters.len(), seen.len());
                let what = format!("{name}, seed {seed}, slider {slider}");
                let all = letters.into_iter().zip(placed.letters).zip(seen);
                all.map(|((c, letter), seen)| (what.clone(), c, letter, seen, face.clone()))
                    .collect::<Vec<_>>()
            })
        })
    }

    #[test]
    fn the_holes_of_letters_stay_open() {
        for (what, c, letter, seen, face) in drawn() {
            let holes = |shape: &Shape| shape.iter().filter(|c| area(c) < 0.0).count();
            assert_eq!(holes(&seen), holes(&letter), "{c} of {what}");
            for hole in letter.iter().filter(|c| area(c) < 0.0) {
                let mut hole = hole.clone();
                hole.reverse();
                let size = area(&hole);
                assert!(size > 0.002 * H * H, "a hole of {size} in {c} of {what}");
                // Nothing of another letter lies in it either.
                assert!(
                    total(&common(&face, &vec![hole])) < 0.02 * size,
                    "{c} of {what}"
                );
            }
        }
    }

    #[test]
    fn the_slots_of_an_e_stay_open() {
        for (what, c, letter, _, face) in drawn().filter(|d| d.1 == 'E') {
            // What a letter with its slots filled has more than the letter.
            let closed = grown(&grown(&letter, 0.1 * H), -0.1 * H);
            let slots = without_slivers(&difference(filled(&closed), &filled(&letter)), 0.02 * H);
            let ink = total(&common(&face, &slots));
            let share = ink / total(&slots).max(1.0);
            assert!(
                share < 0.3,
                "{share:.2} of the slots of {c} of {what} is covered"
            );
        }
    }
}
