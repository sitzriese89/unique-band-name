//! The metal looks: letters as curved strokes that run out into blades, the outer letters
//! framing the word. Each look is a block of settings in [`look`].
//!
//! The slider goes from a readable, already pointed word to frame letters, joined strokes and
//! a tangle. The seed picks one of the six builds of the look and varies it.
//!
//! What is never drawn, because the letters must not come near the signs of banned groups or
//! read as something else (SPEC §6.7): crosses and pentagrams, an S as a jagged bolt,
//! rune-like letters, a Z with a bar, hooked verticals and a stem that ends in three even
//! prongs.

mod check;
mod extras;
mod glyphs;
mod growth;
mod layout;
mod look;
mod marks;
mod pen;

pub(crate) use look::{BAT_WING, Look, SPEARHEAD, SPLINTER};

use crate::geom::{Point, area, bounds};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, difference, parts, union, without_specks};
use crate::{LETTER_HEIGHT, Layer, Logo, LogoError, Role};

use check::Guard;
use extras::{Part, Scene};
use growth::Lines;
use pen::{Limb, smooth};

/// The height of a letter: the metal looks draw in the units of the logo.
const H: f64 = LETTER_HEIGHT;

pub(crate) fn draw(look: &Look, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let mut random = Random::new(seed ^ 0x6d65_7461_6c00);
    let mut look = *look;
    look.weight *= random.between(0.94, 1.06);
    look.aspect *= random.between(0.9, 1.1);
    let build = look.builds[(seed % 6) as usize];
    let turn = (seed / 6 % 16) as usize + (seed % 6) as usize;
    let page = layout::place(name, &look, slider)?;

    let lines: Lines = page
        .slots
        .iter()
        .map(|slot| {
            slot.glyph
                .strokes
                .iter()
                .map(|s| {
                    s.points
                        .iter()
                        .map(|&p| page.warp(slot, p, &build, slider))
                        .collect()
                })
                .collect()
        })
        .collect();
    let (mut plan, spear) = growth::plan(&page, &lines, &build, slider, turn, &mut random);

    let mut guard = Guard::default();
    let tips = plan.iter().flatten().flatten().flatten().copied();
    guard.tips = tips.collect();
    let scene = Scene {
        page: &page,
        look: &look,
        build: &build,
        lines: &lines,
        x: slider,
    };
    // Before the strokes are drawn: a horn may be the blade of one of their ends.
    let mut added: Vec<Part> = scene.horns(&mut plan, &mut guard);
    // The strokes of the letters with their blades.
    let size = |s: usize| {
        let slot = &page.slots[s];
        let row = &page.rows[slot.row];
        let height = (row.bottom - row.top) * if slot.small && !row.small { 0.38 } else { 1.0 };
        if slot.small {
            (height / H * 1.15).min(0.6)
        } else {
            libm::sqrt(height / H)
        }
    };
    let mut strokes: Vec<(usize, usize, Limb)> = Vec::new();
    let mut little: Vec<Limb> = Vec::new();
    for (s, slot) in page.slots.iter().enumerate() {
        for (k, stroke) in slot.glyph.strokes.iter().enumerate() {
            let limb = growth::limb(&look, stroke, &lines[s][k], plan[s][k], size(s));
            if slot.small {
                little.push(limb);
            } else {
                strokes.push((s, k, limb));
            }
        }
    }

    for (s, slot) in page.slots.iter().enumerate() {
        if slot.letter.base == 'S' {
            guard.ess(s, &lines[s]);
        }
        let own: Shape = strokes
            .iter()
            .filter(|l| l.0 == s)
            .map(|l| l.2.contour(0.0))
            .collect();
        for mut hole in union(&own)
            .into_iter()
            .filter(|c| area(c) < -0.0008 * H * H)
        {
            hole.reverse();
            guard.holes.push(hole);
        }
    }

    added.extend(scene.sweeps(&strokes, &mut guard));
    if !spear && build.spear > 0.0 && page.slots.len() > 1 && slider > 0.12 {
        added.extend(scene.yoke(&strokes, &mut guard));
    }
    added.extend(scene.splinters(&strokes, &mut guard, &mut random));
    added.extend(scene.thorns(&strokes, &plan, &mut guard));
    added.extend(scene.skin(&strokes, &plan, &mut guard));

    // A point of every letter: what holds none of them floats free.
    let spine: Vec<Point> = strokes
        .iter()
        .map(|(_, _, limb)| limb.line[limb.line.len() / 2])
        .collect();
    let front: Vec<Part> = strokes
        .into_iter()
        .map(|(s, _, limb)| (s, limb))
        .chain(added)
        .collect();
    let mut pieces: Shape = front.iter().map(|(_, limb)| limb.contour(0.0)).collect();
    pieces.extend(scene.tangle(&front, &plan, &mut guard, &mut random));
    // What is added never closes a counter.
    let body = difference(union(&pieces), &guard.holes);
    let mut body: Shape = parts(&body)
        .into_iter()
        .filter(|part| spine.iter().any(|&p| contains(part, p)))
        .flatten()
        .collect();

    // Small words and accents keep clear of the blades around them.
    let mut over: Vec<Limb> = little;
    for (s, slot) in page.slots.iter().enumerate() {
        let pen = look.weight * H * size(s);
        if let Some(ends) = slot.letter.bar {
            over.push(marks::bar(ends, |p| page.warp(slot, p, &build, slider)));
        }
        for mark in &slot.letter.marks {
            let y = if mark.below { 1.0 } else { 0.0 };
            let flat = page.warp(slot, [0.5, y], &build, slider)[1];
            let edge = marks::edge(slot, &lines[s], mark.below, flat);
            over.extend(marks::accent(mark, slot.middle(), edge, pen));
        }
    }
    if !over.is_empty() {
        let gap: Shape = over.iter().map(|l| l.contour(0.028 * H)).collect();
        body = difference(body, &union(&gap));
        body.extend(over.iter().map(|l| l.contour(0.0)));
        body = union(&body);
    }
    finish(body, smooth(slider, 0.5, 1.0))
}

/// The logo of the drawn shape: without specks and pinholes, in a box with a margin.
fn finish(body: Shape, wild: f64) -> Result<Logo, LogoError> {
    // Holes turn the other way than outer contours. The smallest would close in print.
    let pinhole = (0.0025 + 0.002 * wild) * H * H;
    let mut shape = without_specks(body, 0.0006 * H * H);
    shape.retain(|c: &Contour| area(c) > 0.0 || -area(c) >= pinhole);
    // Never nothing: every letter has a stroke.
    let [left, top, right, bottom] = bounds(shape.iter().flatten()).unwrap_or_default();
    let margin = 0.06 * H;
    Ok(Logo {
        width: right - left + 2.0 * margin,
        height: bottom - top + 2.0 * margin,
        layers: vec![Layer {
            role: Role::Letter,
            shape: shape
                .into_iter()
                .map(|c| {
                    c.into_iter()
                        .map(|p| [p[0] - left + margin, p[1] - top + margin])
                        .collect()
                })
                .collect(),
        }],
    })
}
