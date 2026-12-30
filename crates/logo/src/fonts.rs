//! Styles that start from open fonts (ADR-59): the letters come from a font, and the setting,
//! the bend, the shadow, the paper and the tail are drawn here.
//!
//! [`face`] reads the outlines, [`spacing`] sets them by the room between the letters, and
//! [`cast`] has the shadows. The fonts are in `crates/logo/fonts`, each with its licence.

pub(crate) mod badge;
mod bubble;
pub(crate) mod cast;
mod face;
mod paper;
mod script;
mod spacing;
mod stack;

pub(crate) use badge::draw as badge;
pub(crate) use badge::mark as badge_mark;
pub use badge::{Emblem, emblems_in, initials};
pub(crate) use bubble::draw as bubble;
pub(crate) use paper::draw as paper;
pub(crate) use script::draw as script;
pub(crate) use stack::draw as stack;
pub(crate) use stack::letter as stack_letter;

use unicode_normalization::UnicodeNormalization;

use crate::geom::{Point, area, bounds, distance};
use crate::lines::{Fit, lines};
use crate::shape::{Shape, union, without_specks};
use crate::{LETTER_HEIGHT, Layer, Logo, Role};

pub(crate) use face::capital;
pub use face::{Font, Fonts};

/// The height of a capital: these styles draw in the units of the logo.
const H: f64 = LETTER_HEIGHT;

/// The fonts of each style. Another choice is made here and in `tools/letters/logo_fonts.py`,
/// which fetches the files.
const STACK: [Font; 4] = [
    Font::Anton,
    Font::Shrikhand,
    Font::Bevan,
    Font::DelaGothicOne,
];
const SCRIPT: [Font; 2] = [Font::OleoScript, Font::Shrikhand];
const PAPER: [Font; 3] = [Font::Anton, Font::Bevan, Font::DelaGothicOne];
const BUBBLE: [Font; 2] = [Font::BagelFatOne, Font::Coiny];
/// Quiet, narrow and slab.
const BADGE: [Font; 3] = [Font::Outfit, Font::Anton, Font::Bevan];

/// The lines of a name. An accent typed after its letter is one character with it.
fn broken(name: &str, fit: &Fit) -> Vec<String> {
    lines(&name.nfc().collect::<String>(), fit)
}

/// All letters as one shape.
fn together<'a>(letters: impl IntoIterator<Item = &'a Shape>) -> Shape {
    letters.into_iter().flatten().cloned().collect()
}

/// Left, top, right and bottom of what is drawn; nothing is at 0.
fn frame(shape: &Shape) -> [f64; 4] {
    bounds(shape.iter().flatten()).unwrap_or_default()
}

/// The logo of the drawn layers, in a box with a margin.
fn finish(layers: Vec<(Role, Shape)>) -> Logo {
    let layers: Vec<(Role, Shape)> = layers
        .into_iter()
        .map(|(role, mut shape)| {
            // Points that all but meet become one, or a notch between them would fold when the
            // SVG rounds it.
            for c in &mut shape {
                c.dedup_by(|p, q| distance(*p, *q) < 0.006 * H);
            }
            let mut shape = without_specks(union(&shape), 0.0006 * H * H);
            shape.retain(|c| area(c) > 0.0 || -area(c) > 0.0012 * H * H);
            (role, shape)
        })
        .filter(|(_, shape)| !shape.is_empty())
        .collect();
    let all = layers.iter().flat_map(|l| l.1.iter().flatten());
    let [left, top, right, bottom] = bounds(all).unwrap_or_default();
    let margin = 0.06 * H;
    let place = |p: Point| [p[0] - left + margin, p[1] - top + margin];
    Logo {
        width: right - left + 2.0 * margin,
        height: bottom - top + 2.0 * margin,
        layers: layers
            .into_iter()
            .map(|(role, shape)| Layer {
                role,
                shape: cast::mapped(&shape, place),
            })
            .collect(),
    }
}
