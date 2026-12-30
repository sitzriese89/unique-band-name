//! The small mark: the first letter of a name in the style of its logo, in a square. A whole logo
//! is only texture at the size of a profile picture. In Badge it is the emblem of the logo, where
//! the name has one.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::fonts::{self, Fonts};
use crate::geom::bounds;
use crate::{Logo, LogoError, Style, draw_with};

/// The clear space on each side of the longer way of the letter, of the side of the square. Two
/// pixels at 32.
const MARGIN: f64 = 1.0 / 16.0;

/// The readable end of the slider.
const READABLE: f64 = 0.0;

/// The letter of the small mark: the first letter or digit of the name as a capital, with its
/// accents. A `$` counts as a letter, since a name has it for an S. A name without any gives its
/// first sign; nothing is for a name without characters.
pub fn mark_letter(name: &str) -> Option<String> {
    let name: Vec<char> = name.nfc().collect();
    let first = name
        .iter()
        .position(|&c| c.is_alphanumeric() || c == '$')
        .or_else(|| name.iter().position(|c| !c.is_whitespace()))?;
    let marks = name[first + 1..]
        .iter()
        .take_while(|&&c| is_combining_mark(c));
    Some(
        std::iter::once(fonts::capital(name[first]))
            .chain(marks.copied())
            .collect(),
    )
}

/// Draws the small mark of the logo that [`draw_with`] gives for the same name, style and seed.
pub fn draw_mark_with(
    fonts: &Fonts,
    name: &str,
    style: Style,
    seed: u64,
) -> Result<Logo, LogoError> {
    let letter = mark_letter(name).ok_or(LogoError::EmptyName)?;
    let logo = match style {
        // Its font depends on the length of the lines, and the mark has that of the logo.
        Style::Stack => fonts::stack_letter(fonts, &letter, name, seed, READABLE)?,
        Style::Badge => fonts::badge_mark(fonts, name, &letter, seed)?,
        _ => draw_with(fonts, &letter, style, seed, READABLE)?,
    };
    Ok(squared(logo))
}

/// The drawing in the middle of a square, in place of the logo's own margin.
fn squared(mut logo: Logo) -> Logo {
    let points = logo.layers.iter().flat_map(|l| l.shape.iter().flatten());
    let [left, top, right, bottom] = bounds(points).unwrap_or_default();
    let side = (right - left).max(bottom - top) / (1.0 - 2.0 * MARGIN);
    let (x, y) = ((side - left - right) / 2.0, (side - top - bottom) / 2.0);
    for layer in &mut logo.layers {
        for p in layer.shape.iter_mut().flatten() {
            *p = [p[0] + x, p[1] + y];
        }
    }
    logo.width = side;
    logo.height = side;
    logo
}
