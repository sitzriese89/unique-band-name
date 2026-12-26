//! Groove: round letters of parallel lines. The words are set in lines of one width, and a long
//! line grows out of a letter and runs back under the word.
//!
//! The slider goes from two broad lines in wide letters, without more, to four fine lines and
//! a word that waves. The seed gives the weight of the pen, the width of the letters, how round
//! they are, the gaps between the lines and the way of the wave.

mod bend;
mod ink;
mod letter;
mod long;
mod words;

use crate::geom::{Point, bounds};
use crate::lines::Fit;
use crate::random::Random;
use crate::{LETTER_HEIGHT, Layer, Logo, LogoError, Role};

/// The height of a letter while drawing.
const H: f64 = 100.0;
/// Units of the logo for one unit of drawing.
const SCALE: f64 = LETTER_HEIGHT / H;

/// The distance between the outer edges of two letters, of the pen width.
const LETTER_GAP: f64 = 0.12;

/// Round letters are nearly as wide as high.
pub(crate) const FIT: Fit = Fit {
    short: 8,
    letter: 0.9,
    line: 1.5,
    stacked: false,
    uneven: 1.5,
};

/// What the seed and the slider settle for a whole logo.
struct Setup {
    /// The width of the pen, all lines and the gaps between them.
    pen: f64,
    /// The width of a letter of one unit.
    wide: f64,
    /// The radius of a round corner.
    round: f64,
    /// The lines side by side, from 2 to 4.
    count: usize,
    /// The gap between two lines, of the width of a line with its gap.
    gap: f64,
    /// Whether the long line runs under the word.
    tail: bool,
    /// How far the base line waves, and in which way.
    wave: f64,
    way: Way,
}

#[derive(Clone, Copy)]
enum Way {
    Arch,
    Bowl,
    Swing,
}

fn setup(seed: u64, slider: f64) -> Setup {
    let mut random = Random::new(seed ^ 0x6772_6f6f_7665);
    let pen = H * random.between(0.31, 0.37) * (1.04 - 0.08 * slider);
    let wide = H * random.between(0.56, 0.76) * (1.1 - 0.2 * slider);
    Setup {
        pen,
        // Narrow letters keep their holes.
        wide: wide.max(1.75 * pen),
        round: H * random.pick(&[0.5, 0.5, 0.5, 0.34]),
        count: match slider {
            s if s < 0.25 => 2,
            s if s <= 0.75 => 3,
            _ => 4,
        },
        gap: random.between(0.32, 0.4),
        tail: slider >= 0.2,
        wave: H * 0.5 * ((slider - 0.6) / 0.4).max(0.0),
        way: random.pick(&[Way::Arch, Way::Bowl, Way::Swing]),
    }
}

pub(crate) fn draw(name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let rows = words::rows(name)?;
    let setup = setup(seed, slider);
    let mut pieces = words::set(&rows, &setup);
    if setup.wave > 0.0 {
        bend::bend(&mut pieces, &setup);
    }
    let shapes = ink::ink(&pieces, &setup);
    let all = shapes.iter().flatten().flatten();
    // Never nothing: every letter has a line.
    let [left, top, right, bottom] = bounds(all).unwrap_or_default();
    let pad = 0.12 * H;
    let to_logo = |p: Point| [(p[0] - left + pad) * SCALE, (p[1] - top + pad) * SCALE];
    // A name of dots alone has no lines inside.
    let layers = shapes
        .into_iter()
        .enumerate()
        .filter(|(_, shape)| !shape.is_empty())
        .map(|(k, shape)| Layer {
            role: if k == 0 { Role::Letter } else { Role::Line },
            shape: shape
                .into_iter()
                .map(|c| c.into_iter().map(to_logo).collect())
                .collect(),
        })
        .collect();
    Ok(Logo {
        width: (right - left + 2.0 * pad) * SCALE,
        height: (bottom - top + 2.0 * pad) * SCALE,
        layers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{area, distance};
    use crate::letters::spell;
    use crate::shape::Shape;
    use letter::{Placed, piece};

    /// The setups of many seeds along the slider, without bend or long lines.
    fn setups() -> impl Iterator<Item = Setup> {
        (0..40).map(|seed| setup(seed, [0.0, 0.5, 1.0][seed as usize % 3]))
    }

    /// One letter as the whole pen covers it, at the left edge 0.
    fn silhouette(c: char, setup: &Setup) -> Shape {
        let letters = spell(&c.to_string()).unwrap();
        let placed = Placed {
            letter: &letters[0],
            x: 0.0,
            wide: setup.wide,
        };
        ink::drawn(&piece(&placed, 0.0, None, setup).paths, setup.pen)
    }

    #[test]
    fn the_holes_of_letters_stay_open() {
        for setup in setups() {
            for c in "ABDOPQR0689&".chars() {
                let shape = silhouette(c, &setup);
                let hole = shape.iter().any(|c| area(c) < -10.0);
                assert!(hole, "{c} at pen {} and width {}", setup.pen, setup.wide);
            }
        }
    }

    #[test]
    fn a_d_has_a_square_left_side_and_an_o_a_round_one() {
        for setup in setups() {
            // Just inside the top left corner of the letter box.
            let corner = [-setup.pen * 0.45, -setup.pen * 0.45];
            let covers = |c| {
                silhouette(c, &setup).iter().any(|contour| {
                    contour
                        .iter()
                        .any(|&p| distance(p, corner) < setup.pen * 0.1)
                })
            };
            assert!(covers('D'), "the D has no corner");
            assert!(!covers('O'), "the O has a corner");
        }
    }
}
