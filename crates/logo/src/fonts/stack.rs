//! Stack: a poster. Every line is set to one width, the block is bent as a whole, and a solid
//! shadow stands behind it.
//!
//! The slider goes from a nearly straight block with a short shadow to a strong bend with a deep
//! one. The seed picks one of six builds, which differ in the bend and the shadow, and the font.

use std::f64::consts::PI;

use crate::geom::Point;
use crate::letters::spell;
use crate::lines::{Fit, is_small};
use crate::random::Random;
use crate::shape::Shape;
use crate::{Logo, LogoError, Role};

use super::cast::{Shadow, Way, bent, mapped, shadow};
use super::face::{Font, Fonts, Letters, read};
use super::spacing::{Room, below, row};
use super::{H, STACK, broken, finish, frame, together};

const FIT: Fit = Fit {
    short: 8,
    letter: 0.72,
    line: 1.05,
    stacked: false,
    uneven: 1.3,
};

/// How far the letters of a line may be made lower or higher than their font has them.
const SQUEEZE: [f64; 2] = [0.78, 1.3];

/// How the block is bent.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bend {
    /// Letters fanned out over an arc, like a rainbow.
    Fan,
    /// High in the middle, up and down.
    Bulge,
    /// Rising to the right, and growing.
    Rise,
    /// A flat foot and a round top.
    Vault,
    /// High at both ends.
    Waist,
    /// A flag in the wind.
    Flag,
}

/// Where the shadow goes.
#[derive(Debug, Clone, Copy)]
enum Fall {
    /// Along a direction, for each unit of depth.
    Along(Point),
    /// To a point under the middle.
    Down,
}

#[derive(Debug, Clone, Copy)]
struct Build {
    bend: Bend,
    fall: Fall,
    /// A dark line around the whole word, joined with the shadow.
    rim: f64,
}

const BUILDS: [Build; 6] = [
    Build {
        bend: Bend::Fan,
        fall: Fall::Down,
        rim: 0.0,
    },
    Build {
        bend: Bend::Rise,
        fall: Fall::Along([-0.8, 0.75]),
        rim: 0.0,
    },
    Build {
        bend: Bend::Vault,
        fall: Fall::Along([0.75, 0.75]),
        rim: 0.07,
    },
    Build {
        bend: Bend::Waist,
        fall: Fall::Down,
        rim: 0.0,
    },
    Build {
        bend: Bend::Flag,
        fall: Fall::Along([-0.75, 0.8]),
        rim: 0.06,
    },
    Build {
        bend: Bend::Bulge,
        fall: Fall::Along([0.8, 0.7]),
        rim: 0.0,
    },
];

/// The font of a seed among those that suit the longest line: a narrow one would have to be
/// stretched for a short line, and a wide one makes a long line low.
fn font(seed: u64, longest: usize, count: usize) -> Font {
    let fits = |f: &Font| match f {
        // Three short lines of it would be a tower.
        Font::Anton => longest > if count > 2 { 7 } else { 4 },
        Font::DelaGothicOne => longest < 11,
        _ => true,
    };
    let fonts: Vec<Font> = STACK.into_iter().filter(fits).collect();
    fonts[(seed.wrapping_add(seed / 6) % fonts.len() as u64) as usize]
}

/// The font of a seed for the lines of a name.
fn font_of(name: &str, seed: u64) -> Font {
    let lines = broken(name, &FIT);
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1);
    font(seed, longest, lines.len())
}

/// The lines, each as wide as the block, centred on x = 0 with the top of the block at 0.
fn block(fonts: &Fonts, name: &str, font: Font) -> Result<Shape, LogoError> {
    let lines = broken(name, &FIT);
    let letters = Letters::of(fonts, font)?;
    let room = Room {
        air: 0.085 * H,
        least: 0.05 * H,
        space: 0.3 * H,
    };
    let mut rows = Vec::new();
    for line in &lines {
        let words: Vec<&str> = line.split(' ').collect();
        let some_large = words.iter().any(|w| !is_small(w));
        let mut shapes = Vec::new();
        for word in words {
            // "of" and "the" are set small, in the middle of the line.
            let size = if some_large && is_small(word) {
                0.68
            } else {
                1.0
            };
            let signs = read(word)?;
            let small = |p: Point| [p[0] * size, (p[1] + H / 2.0) * size - H / 2.0];
            let word = signs.iter().map(|s| letters.letter(&s.upper()));
            shapes.push(word.map(|s| mapped(&s, small)).collect());
        }
        rows.push(together(row(shapes, &room).iter().flatten()));
    }
    let wide: Vec<f64> = rows
        .iter()
        .map(|r| {
            let [left, _, right, _] = frame(r);
            right - left
        })
        .collect();
    // The block is as wide as its lines are on average, so that letters keep their size.
    let width = wide.iter().product::<f64>();
    let width = libm::pow(width, 1.0 / wide.len() as f64);
    let mut out = Shape::new();
    let mut floor = 0.0;
    for (shape, wide) in rows.iter().zip(&wide) {
        let k = width / wide;
        // A line that would get far higher or lower than the others is stretched a little, never
        // so far that a round letter becomes a box.
        let high = k.clamp(0.72, 1.5).clamp(k * SQUEEZE[0], k * SQUEEZE[1]);
        let [left, _, right, _] = frame(shape);
        let middle = (left + right) / 2.0;
        let line = mapped(shape, |p| [(p[0] - middle) * k, p[1] * high]);
        let far = if out.is_empty() {
            -frame(&line)[1]
        } else {
            // Not into the line above where that has a gap.
            below(&out, &line, 0.085 * H).max(floor + high * H + 0.05 * H)
        };
        floor = far;
        out.extend(mapped(&line, |p| [p[0], p[1] + far]));
    }
    Ok(out)
}

/// The bend of a block `half` wide to each side and `high` high.
fn curve(bend: Bend, amount: f64, half: f64, high: f64) -> impl Fn(Point) -> Point {
    move |[x, y]| {
        let u = x / half;
        let round = 1.0 - u * u;
        match bend {
            Bend::Fan => {
                // The foot of the block keeps its length; the letters stand on an arc.
                let turn = 1.15 * amount;
                let radius = half / turn;
                let at = u * turn;
                let far = radius + (high - y);
                [far * libm::sin(at), radius + high - far * libm::cos(at)]
            }
            Bend::Bulge => {
                let k = 0.72 + 0.28 * (1.0 - amount) + 0.62 * amount * round;
                [x, high / 2.0 + (y - high / 2.0) * k]
            }
            Bend::Waist => {
                let k = 0.8 + 0.2 * (1.0 - amount) + 0.6 * amount * u * u;
                [x, high / 2.0 + (y - high / 2.0) * k]
            }
            Bend::Vault => {
                let k = 0.8 + 0.2 * (1.0 - amount) + 0.6 * amount * round;
                [x, high - (high - y) * k]
            }
            Bend::Rise => {
                let k = 1.0 + 0.28 * amount * u;
                let lean = 0.16 * (high - y);
                [
                    x + lean,
                    high / 2.0 + (y - high / 2.0) * k - 0.34 * amount * x,
                ]
            }
            Bend::Flag => {
                let far = 0.5 * amount * H * (half / (2.0 * H)).min(1.0);
                [x, y + far * libm::sin(PI * u) - 0.1 * amount * x]
            }
        }
    }
}

pub(crate) fn draw(fonts: &Fonts, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    letter(fonts, name, name, seed, slider)
}

/// Draws `letter` in the font that a logo of `name` has.
pub(crate) fn letter(
    fonts: &Fonts,
    letter: &str,
    name: &str,
    seed: u64,
    slider: f64,
) -> Result<Logo, LogoError> {
    let mut random = Random::new(seed ^ 0x7374_6163_6b00);
    let build = BUILDS[(seed % 6) as usize];
    let block = block(fonts, letter, font_of(name, seed))?;
    let [left, top, right, bottom] = frame(&block);
    let high = bottom - top;
    let amount = (0.2 + 0.9 * slider) * random.between(0.9, 1.1);
    let mut half = ((right - left) / 2.0).max(0.6 * H);
    // A T or an I by itself under a round bend is an arrow (a Tyr rune, ADR-61): it is bent as it is
    // in the middle of a wide word.
    if lone_stem(letter) && matches!(build.bend, Bend::Fan | Bend::Vault | Bend::Bulge) {
        half = half.max(2.0 * H);
    }
    let face = bent(&block, curve(build.bend, amount, half, high));
    let depth = H * (0.12 + 0.44 * slider) * random.between(0.9, 1.15);
    let way = match build.fall {
        Fall::Along([x, y]) => Way::Along([x * depth, y * depth]),
        Fall::Down => {
            let [_, _, _, bottom] = frame(&face);
            let far = 4.0 * H;
            Way::Towards([0.0, bottom + far], depth / far)
        }
    };
    let how = Shadow {
        way,
        gap: 0.048 * H,
        rim: build.rim * H,
    };
    let shade = shadow(&face, &how);
    Ok(finish(vec![(Role::Letter, face), (Role::Shadow, shade)]))
}

/// Whether `text` is a T or an I by itself, with or without an accent.
fn lone_stem(text: &str) -> bool {
    matches!(spell(text).as_deref(), Ok([letter]) if "TI".contains(letter.base))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::contains;

    #[test]
    fn a_d_and_an_o_differ_at_their_left_however_narrow() {
        let fonts = Fonts::built_in();
        for font in STACK {
            let letters = Letters::of(&fonts, font).unwrap();
            // The part of the letter's box at its left that is ink near the corners.
            let corners = |c: &str| {
                let sign = &read(c).unwrap()[0];
                let shape = mapped(&letters.letter(sign), |p| [p[0], p[1] * SQUEEZE[1]]);
                let [left, top, _, bottom] = frame(&shape);
                let mut ink = 0;
                for i in 0..10 {
                    for j in 0..10 {
                        let step = |k: i32| (f64::from(k) + 0.5) * 0.015 * H;
                        ink += usize::from(contains(&shape, [left + step(i), top + step(j)]));
                        ink += usize::from(contains(&shape, [left + step(i), bottom - step(j)]));
                    }
                }
                ink
            };
            let (d, o) = (corners("D"), corners("O"));
            assert!(d >= o + 40, "{font:?}: {d} and {o} of 200");
        }
    }
}
