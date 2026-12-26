//! Script: joined letters on a rising line, with a tail that is drawn out of one of them, and a
//! solid shadow.
//!
//! The slider makes the line steeper, the tail longer and heavier and the shadow deeper. The seed
//! picks one of six builds, which differ in the tail and the shadow, and the font.

use crate::geom::{Point, add};
use crate::lines::{Fit, is_small};
use crate::random::Random;
use crate::shape::{Shape, difference, union};
use crate::{Logo, LogoError, Role};

use super::cast::{
    Shadow, Way, bent, grown, mapped, moved, ribbon, shadow, without_crumbs, without_slivers,
};
use super::face::{Fonts, Letters, Sign, read};
use super::spacing::{Room, below, row};
use super::{H, SCRIPT, broken, finish, frame, together};

const FIT: Fit = Fit {
    short: 9,
    letter: 0.6,
    line: 1.0,
    stacked: false,
    uneven: 1.3,
};

/// The clear line between the letters and what is behind them.
const GAP: f64 = 0.042 * H;

/// The way of the tail.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tail {
    /// Back under the word and out into a point.
    Sweep,
    /// A band back under the word, with a notch in its end.
    Band,
    /// Back under the word, and forwards again below.
    Turn,
    /// Out of the first letter, under the word and up.
    Forward,
    /// Back under the word in a wave.
    Wave,
    /// Back under the word, split into two points.
    Fork,
}

#[derive(Debug, Clone, Copy)]
struct Build {
    tail: Tail,
    /// Where the shadow falls, for each unit of depth.
    fall: Point,
    rim: f64,
    /// How steep the line is.
    rise: f64,
}

const BUILDS: [Build; 6] = [
    Build {
        tail: Tail::Sweep,
        fall: [-0.7, 0.8],
        rim: 0.0,
        rise: 0.19,
    },
    Build {
        tail: Tail::Band,
        fall: [0.6, 0.8],
        rim: 0.0,
        rise: 0.13,
    },
    Build {
        tail: Tail::Turn,
        fall: [-0.6, 0.7],
        rim: 0.07,
        rise: 0.16,
    },
    Build {
        tail: Tail::Forward,
        fall: [-0.8, 0.6],
        rim: 0.0,
        rise: 0.22,
    },
    Build {
        tail: Tail::Fork,
        fall: [0.0, 1.0],
        rim: 0.0,
        rise: 0.17,
    },
    Build {
        tail: Tail::Wave,
        fall: [0.7, 0.7],
        rim: 0.06,
        rise: 0.1,
    },
];

/// The word as a script writes it: a capital first, unless it is a small word inside the name.
/// Capitals inside a word stay, but a word of capitals alone is not one to write joined.
fn written(word: &str, first: bool) -> Result<Vec<Sign>, LogoError> {
    let signs = read(word)?;
    let shouted = word.chars().count() > 1 && !word.chars().any(char::is_lowercase);
    let start = signs.iter().position(|s| s.letter.is_alphabetic());
    let small = is_small(word) && !first;
    Ok(signs
        .iter()
        .enumerate()
        .map(|(i, sign)| {
            if Some(i) == start && !small {
                sign.upper()
            } else if shouted || small {
                sign.lower()
            } else {
                sign.clone()
            }
        })
        .collect())
}

/// A letter in its place.
struct Placed {
    sign: char,
    shape: Shape,
}

/// The lines of the name, on a level ground, each a little to the right of the one above it. The
/// last one stands on y = 0.
fn set(name: &str, letters: &Letters, large: f64) -> Result<Vec<Vec<Placed>>, LogoError> {
    let room = Room {
        air: 0.005 * H,
        least: -0.022 * H,
        space: 0.35 * H,
    };
    let mut rows: Vec<Vec<Placed>> = Vec::new();
    let mut above = Shape::new();
    let (mut floor, mut last) = (0.0, 0.0);
    for (i, line) in broken(name, &FIT).iter().enumerate() {
        let mut signs = Vec::new();
        for (j, word) in line.split(' ').enumerate() {
            signs.push(written(word, i == 0 && j == 0)?);
        }
        let mut first = i == 0;
        let shapes = signs.iter().map(|word| {
            word.iter()
                .map(|sign| {
                    let k = if std::mem::take(&mut first) {
                        large
                    } else {
                        1.0
                    };
                    // A large first letter goes below the line too.
                    mapped(&letters.letter(sign), |[x, y]| {
                        [x * k, y * k + (k - 1.0) * 0.3 * H]
                    })
                })
                .collect()
        });
        let placed = row(shapes.collect(), &room);
        let ground = together(placed.iter().flatten());
        let mut best = (0.0, 0.0);
        if i > 0 {
            // To the side by about as much each time, but where the tail of a Q or a y above
            // finds room.
            let places = [0.45, 0.3, 0.6, 0.15, 0.75, 0.95, 1.15].map(|step| {
                let aside = last + step * H;
                let level = moved(&ground, [aside, 0.0]);
                (
                    aside,
                    below(&above, &level, 2.2 * GAP).max(floor + 0.95 * H),
                )
            });
            let cost = |p: &(f64, f64)| p.1 + 0.3 * libm::fabs(p.0 - last - 0.45 * H);
            best = places
                .into_iter()
                .min_by(|a, b| cost(a).total_cmp(&cost(b)))
                .unwrap_or(best);
        }
        let (aside, far) = best;
        last = aside;
        let level = moved(&ground, [aside, 0.0]);
        floor = far;
        above.extend(moved(&level, [0.0, far]));
        let signs = signs.iter().flatten();
        let shapes = placed.into_iter().flatten();
        rows.push(
            signs
                .zip(shapes)
                .map(|(sign, shape)| Placed {
                    sign: sign.letter,
                    shape: moved(&shape, [aside, far]),
                })
                .collect(),
        );
    }
    for letter in rows.iter_mut().flatten() {
        letter.shape = moved(&letter.shape, [0.0, -floor]);
    }
    Ok(rows)
}

/// Where a letter stands on the line, at its right or its left; nothing for one that hangs below
/// it or does not reach it.
fn foot(letter: &Placed, right: bool) -> Option<Point> {
    let [_, _, _, bottom] = frame(&letter.shape);
    if !letter.sign.is_alphanumeric() || !(-0.05 * H..0.16 * H).contains(&bottom) {
        return None;
    }
    let way = if right { 1.0 } else { -1.0 };
    let low = letter.shape.iter().flatten();
    let low = low.filter(|p| p[1] > -0.14 * H && p[1] < 0.05 * H);
    let end = low.max_by(|a, b| (way * a[0]).total_cmp(&(way * b[0])))?;
    // A little inside the letter, so that the tail grows out of it.
    Some([end[0] - way * 0.055 * H, end[1].min(-0.05 * H)])
}

/// The tail of the last line and the letter it grows out of.
fn tail(kind: Tail, line: &[Placed], size: f64) -> Option<(usize, Shape)> {
    let whole = together(line.iter().map(|l| &l.shape));
    let [left, _, right, _] = frame(&whole);
    let wide = right - left;
    let last = line.iter().rposition(|l| l.sign.is_alphanumeric())?;
    let backwards = foot(&line[last], true).filter(|_| kind != Tail::Forward);
    let at = |u: f64, y: f64| [left + u * wide, y * H];
    let w = |k: f64| k * H * size;
    // Lower for a heavier tail.
    let y = 0.12 + 0.13 * size;
    let Some(from) = backwards else {
        // Out of the first letter instead.
        let first = line.iter().position(|l| l.sign.is_alphanumeric())?;
        let from = foot(&line[first], false)?;
        let points = [
            (from, w(0.07)),
            (add(from, [-0.13 * H, 0.17 * H]), w(0.09)),
            (at(0.16, y + 0.05), w(0.16)),
            (at(0.6, y), w(0.21)),
            (at(1.0, y - 0.13), w(0.12)),
            (add(at(1.0, y - 0.3), [0.3 * H * size, 0.0]), 0.0),
        ];
        return Some((first, ribbon(&points)));
    };
    let start = [
        (from, w(0.07)),
        (add([right, 0.0], [0.1 * H, 0.1 * H]), w(0.09)),
    ];
    let rest = match kind {
        Tail::Band => vec![
            (at(0.86, y), w(0.17)),
            (at(0.5, y + 0.02), w(0.2)),
            (at(0.02, y + 0.08), w(0.22)),
        ],
        Tail::Turn => vec![
            (at(0.8, y - 0.03), w(0.13)),
            (at(0.36, y - 0.02), w(0.12)),
            (at(0.1, y + 0.08), w(0.09)),
            (at(0.2, y + 0.2), w(0.1)),
            (at(0.6, y + 0.17), w(0.13)),
            (at(1.04, y + 0.02), 0.0),
        ],
        Tail::Wave => vec![
            (at(0.84, y - 0.02), w(0.13)),
            (at(0.58, y + 0.12), w(0.17)),
            (at(0.3, y + 0.0), w(0.14)),
            (at(-0.04, y + 0.16), 0.0),
        ],
        Tail::Fork | Tail::Sweep | Tail::Forward => vec![
            (at(0.86, y), w(0.17)),
            (at(0.5, y + 0.03), w(0.18)),
            (
                at(-0.03, y + 0.14),
                if kind == Tail::Fork { w(0.1) } else { 0.0 },
            ),
        ],
    };
    let points: Vec<(Point, f64)> = start.into_iter().chain(rest).collect();
    let mut shape = ribbon(&points);
    let end = points[points.len() - 1].0;
    let cut = match kind {
        Tail::Band => {
            let notch = 0.24 * H * size;
            vec![vec![
                add(end, [-0.02 * H, -0.45 * notch]),
                add(end, [notch, -0.02 * H]),
                add(end, [-0.02 * H, 0.45 * notch]),
            ]]
        }
        Tail::Fork => ribbon(&[
            (at(0.68, y + 0.02), 0.0),
            (at(0.42, y + 0.045), w(0.05)),
            (add(end, [-0.05 * H, 0.0]), w(0.09)),
        ]),
        _ => Shape::new(),
    };
    shape = difference(shape, &union(&cut));
    Some((last, shape))
}

pub(crate) fn draw(fonts: &Fonts, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let mut random = Random::new(seed ^ 0x7363_7269_7074);
    let build = BUILDS[(seed % 6) as usize];
    let font = SCRIPT[(seed.wrapping_add(seed / 6) % SCRIPT.len() as u64) as usize];
    let large = 1.08 + 0.3 * slider * random.between(0.7, 1.1);
    let rows = set(name, &Letters::of(fonts, font)?, large)?;
    let size = 0.72 + 0.65 * slider;
    let letters = union(&together(rows.iter().flatten().map(|l| &l.shape)));
    let mut face = letters;
    if let Some(line) = rows.last()
        && let Some((from, tail)) = tail(build.tail, line, size)
    {
        // The tail passes behind every other letter.
        let others = line.iter().enumerate().filter(|(i, _)| *i != from);
        let others = union(&together(others.map(|(_, l)| &l.shape)));
        let clear = difference(grown(&others, GAP), &line[from].shape);
        let tail = without_slivers(&difference(tail, &clear), 0.03 * H);
        face.extend(without_crumbs(&tail, 0.012 * H * H, 0.0));
        face = union(&face);
    }
    let rise = build.rise * (0.7 + 0.8 * slider) * random.between(0.9, 1.1);
    let face = bent(&face, |[x, y]| [x, y - rise * x]);
    let depth = H * (0.11 + 0.2 * slider) * random.between(0.9, 1.1);
    let how = Shadow {
        way: Way::Along([build.fall[0] * depth, build.fall[1] * depth]),
        gap: GAP,
        rim: build.rim * H,
    };
    let shade = shadow(&face, &how);
    Ok(finish(vec![(Role::Letter, face), (Role::Shadow, shade)]))
}
