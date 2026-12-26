//! The metal looks: letters as curved strokes that run out into blades, the outer letters
//! framing the word. Each look is a block of settings in [`look`].
//!
//! In the black looks the slider goes from a readable, already pointed word to frame letters,
//! joined strokes and a tangle. The death looks have heavy letters pressed into each other,
//! with torn ends, drops or knife cuts; the slider takes those further. The seed picks one of
//! the six builds of the look and varies it.
//!
//! What is never drawn, because the letters must not come near the signs of banned groups or
//! read as something else (SPEC §6.7, ADR-61): crosses and pentagrams, an S as a jagged bolt,
//! rune-like letters, a Z with a bar, hooked verticals and a stem that ends in three even
//! prongs. `signs.rs` tests it. CONTRIBUTING.md has the rules for a new style.

mod check;
mod drips;
mod extras;
mod glyphs;
mod growth;
mod knives;
mod layout;
mod look;
mod marks;
mod pen;
mod press;
mod rips;
mod roots;

pub(crate) use look::{BAT_WING, CLAW, Look, ROT, SHARDS, SPEARHEAD, SPLINTER, TREE, TREE_ROOTS};

#[cfg(test)]
pub(crate) use glyphs::Set as LetterSet;

use crate::geom::{Point, area, bounds, distance};
use crate::random::Random;
use crate::shape::{Contour, Shape, contains, difference, parts, union, without_specks};
use crate::{LETTER_HEIGHT, Layer, Logo, LogoError, Role};

use check::Guard;
use extras::{Part, Scene, Stroked};
use glyphs::{Set, Tip};
use growth::{Growth, Lines};
use look::Net;
use pen::Limb;

/// The height of a letter: the metal looks draw in the units of the logo.
const H: f64 = LETTER_HEIGHT;

pub(crate) fn draw(look: &Look, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let mut random = Random::new(seed ^ 0x6d65_7461_6c00);
    let mut look = *look;
    look.weight *= random.between(0.94, 1.06);
    look.aspect *= random.between(0.9, 1.1);
    // Six seeds in a row are the six builds; the next six start their combs elsewhere.
    let mut build = look.builds[(seed % 6) as usize];
    build.shift = build.shift.map(|s| s + (seed / 6 % 16) as usize);
    let page = layout::place(name, &look, slider)?;
    let how = (&look, &build);

    let mut lines: Lines = page
        .slots
        .iter()
        .map(|slot| {
            // In a small word a bar through a stem would be a little cross: it ends in the
            // stem.
            let base = slot.letter.base;
            let low = if slot.small && "BDEFHPR".contains(base) {
                0.2
            } else {
                f64::MIN
            };
            let high = if slot.small && base == 'H' {
                0.8
            } else {
                f64::MAX
            };
            let strokes = slot.glyph.strokes.iter();
            strokes
                .map(|s| {
                    let (a, b) = (s.points[0], s.points[s.points.len() - 1]);
                    // A bar that joins another stroke stays level, or it comes off it.
                    let level = !s.ends.contains(&Tip::Joined)
                        && libm::fabs(a[0] - b[0]) > 1.2 * libm::fabs(a[1] - b[1]);
                    s.points
                        .iter()
                        .map(|&[px, py]| {
                            page.warp(slot, [px.clamp(low, high), py], how, slider, level)
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    if look.net != Net::None {
        roots::crook(&page, &mut lines, &mut random);
    }
    let mut planned = growth::plan(&page, &lines, how, slider, &mut random);

    let tips = planned
        .plan
        .iter()
        .flatten()
        .flatten()
        .filter_map(|growth| match growth {
            Growth::Blade(tip) => Some(*tip),
            _ => None,
        });
    let mut guard = Guard {
        tips: tips.collect(),
        ..Guard::default()
    };
    let scene = Scene {
        page: &page,
        look: &look,
        lines: &lines,
        x: slider,
    };
    // Before the strokes are drawn: a horn may be the blade of one of their ends.
    let mut added: Vec<Part> = scene.horns(&mut planned.plan, &mut guard);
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
    let mut strokes: Vec<Stroked> = Vec::new();
    let mut little: Vec<Limb> = Vec::new();
    for (s, slot) in page.slots.iter().enumerate() {
        for (k, stroke) in slot.glyph.strokes.iter().enumerate() {
            let growth = &planned.plan[s][k];
            let sign = slot.glyph.sign;
            let (points, size) = (&lines[s][k], size(s));
            let limb = if look.set == Set::Hewn && !sign {
                knives::limb(&look, stroke, points, growth, size, slot.small, &mut random)
            } else {
                growth::limb(&look, stroke, points, growth, size, sign)
            };
            if slot.small {
                little.push(limb);
            } else {
                strokes.push((s, k, limb));
            }
        }
    }

    for (s, slot) in page.slots.iter().enumerate() {
        if "SOQ0DU".contains(slot.letter.base) {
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

    for (s, way, heel) in &planned.beaks {
        added.push((*s, growth::beak(&look, way, *heel)));
    }
    if !planned.spear && look.pendant > 0.0 && page.slots.len() > 1 && slider > 0.15 {
        added.extend(scene.yoke(&strokes, &mut guard));
    }
    added.extend(scene.splinters(&strokes, &mut random));
    added.extend(scene.thorns(&strokes, &planned.plan));
    added.extend(scene.skin(&strokes, &planned.plan));
    let tangle = scene.tangle(&planned.partners, &mut guard, &mut random);
    // The tangle passes behind every letter but the one it springs from, with a gap.
    let gaps: Vec<(usize, [f64; 4], Contour)> = strokes
        .iter()
        .filter_map(|(s, _, limb)| {
            let contour = limb.contour(0.022 * H);
            Some((*s, bounds(&contour)?, contour))
        })
        .collect();
    let behind: Shape = tangle
        .iter()
        .flat_map(|(root, limb)| {
            let blade = limb.contour(0.0);
            let [left, top, right, bottom] = bounds(&blade).unwrap_or_default();
            // Only the outlines near the blade, or a long name takes seconds.
            let others: Shape = gaps
                .iter()
                .filter(|(s, [l, t, r, b], _)| {
                    s != root && *l <= right && left <= *r && *t <= bottom && top <= *b
                })
                .map(|g| g.2.clone())
                .collect();
            difference(vec![blade], &others)
        })
        .collect();

    let body = if look.parting > 0.0 {
        press::letters(&scene, &strokes, &added, &guard.holes, &mut random)
    } else {
        // A point of every letter: what holds none of them floats free.
        let spine: Vec<Point> = strokes
            .iter()
            .map(|(_, _, limb)| limb.line[limb.line.len() / 2])
            .collect();
        let pieces: Shape = strokes
            .iter()
            .map(|s| &s.2)
            .chain(added.iter().map(|a| &a.1))
            .map(|limb| limb.contour(0.0))
            .chain(behind)
            .collect();
        // What is added never closes a counter. Then ink rounds the inner corners, so that the
        // strokes flow into each other.
        let body = difference(union(&pieces), &guard.holes);
        let body = without_specks(body, 0.0006 * H * H);
        let body = pen::soften(&body, look.soften * H);
        if look.net == Net::None {
            held(&body, &spine)
        } else {
            let ground = roots::Ground {
                page: &page,
                look: &look,
                build: &build,
                knots: &planned.knots,
                ties: planned.ties,
                x: slider,
            };
            ground.grow(body, &spine, seed)
        }
    };
    let mut body = if look.drips > 0.0 {
        let amount = look.drips * (1.0 + look.surge * pen::smooth(slider, 0.6, 1.0));
        drips::hang(body, &page, amount, slider, &mut random)
    } else {
        body
    };

    // Small words and accents keep clear of the blades around them.
    let mut over: Vec<Limb> = little;
    for (s, slot) in page.slots.iter().enumerate() {
        let pen = look.weight * H * size(s);
        let warp = |p: Point| page.warp(slot, p, how, slider, false);
        if let Some(ends) = slot.letter.bar {
            over.push(marks::bar(ends, warp));
        }
        for mark in &slot.letter.marks {
            let y = if mark.below { 1.0 } else { 0.0 };
            let flat = warp([0.5, y])[1];
            let edge = marks::edge(slot, &lines[s], mark.below, flat);
            over.extend(marks::accent(mark, slot.middle(), edge, pen));
        }
    }
    if !over.is_empty() {
        let gap: Shape = over.iter().map(|l| l.contour(0.028 * H)).collect();
        body = difference(body, &union(&gap));
        body.extend(over.iter().map(|l| l.contour(0.0)));
        // `finish` joins them once more: roots have so many points that once has to do.
        if look.net == Net::None {
            body = union(&body);
        }
    }
    // Heavy letters leave wider pinholes, which would close in print.
    let pinhole = if look.parting > 0.0 { 0.007 } else { 0.0035 };
    finish(body, pinhole * H * H)
}

/// A stroke of the pen of these looks through `points`, corners and all, `width` wide in its middle
/// and pointed at both ends.
#[cfg(test)]
pub(crate) fn blade(points: &[Point], width: f64) -> Contour {
    let mut line = vec![points[0]];
    for w in points.windows(2) {
        line.extend(pen::through(w, growth::STEP).into_iter().skip(1));
    }
    let l = pen::along(&line);
    let total = l[l.len() - 1];
    let half = l
        .iter()
        .map(|&d| {
            let taper = |from: f64| pen::taper(from, 0.4 * total, 0.6);
            width / 2.0 * taper(d) * taper(total - d)
        })
        .collect();
    Limb { line, half }.contour(0.0)
}

/// The parts of `pieces` that hold one of the points of `spine`.
fn held(pieces: &Shape, spine: &[Point]) -> Shape {
    parts(pieces)
        .into_iter()
        .filter(|part| spine.iter().any(|&p| contains(part, p)))
        .flatten()
        .collect()
}

/// The logo of the drawn shape: without specks and pinholes, in a box with a margin.
fn finish(body: Shape, pinhole: f64) -> Result<Logo, LogoError> {
    // Holes turn the other way than outer contours. The smallest would close in print.
    let mut shape = without_specks(body, 0.0006 * H * H);
    shape.retain(|c: &Contour| area(c) > 0.0 || -area(c) >= pinhole);
    // Points that all but meet become one: a sharp notch between them would fold when the SVG
    // rounds it to whole units and draws curves through it.
    for c in &mut shape {
        c.dedup_by(|p, q| distance(*p, *q) < 0.01 * H);
    }
    let shape = without_specks(union(&shape), 0.0006 * H * H);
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
