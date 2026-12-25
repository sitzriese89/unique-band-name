//! Letters pressed into each other: each letter cuts a clear gap into those behind it, so that
//! heavy letters that overlap stay apart.

use crate::geom::{area, bounds};
use crate::random::Random;
use crate::shape::{Shape, difference, parts, union, without_specks};

use super::H;
use super::extras::{Part, Scene, Stroked};
use super::pen::{self, Limb};
use super::rips::Rips;

/// What a letter in front cuts off another one stays, behind its gap, unless it is a crumb:
/// smaller than this, of the square of the height of a letter.
const CRUMB: f64 = 0.012;

/// Whether two boxes, left, top, right and bottom, have anything in common.
fn meet(a: Option<[f64; 4]>, b: Option<[f64; 4]>) -> bool {
    let (Some([al, at, ar, ab]), Some([bl, bt, br, bb])) = (a, b) else {
        return false;
    };
    al <= br && bl <= ar && at <= bb && bt <= ab
}

/// The letters of the large words from their strokes and what is added to them, pressed
/// together. The counters in `holes` stay open.
pub(crate) fn letters(
    scene: &Scene,
    strokes: &[Stroked],
    added: &[Part],
    holes: &Shape,
    random: &mut Random,
) -> Shape {
    let (page, look) = (scene.page, scene.look);
    let mut order: Vec<usize> = (0..page.slots.len())
        .filter(|&s| !page.slots[s].small)
        .collect();
    // The last is in front: the letters with a counter, whose bowls a neighbour would
    // otherwise cut open, and among them and among the others the ones further out.
    order.sort_by(|&a, &b| {
        let key = |s: usize| {
            let slot = &page.slots[s];
            (
                "ABDOPQR04689".contains(slot.letter.base),
                slot.middle().abs(),
            )
        };
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let own = |s: usize| -> Vec<&Limb> {
        strokes
            .iter()
            .filter(move |l| l.0 == s)
            .map(|l| &l.2)
            .chain(added.iter().filter(move |a| a.0 == s).map(|a| &a.1))
            .collect()
    };
    let drawn: Vec<Shape> = order
        .iter()
        .map(|&s| own(s).iter().map(|l| l.contour(0.0)).collect())
        .collect();
    let mut rips = Rips::default();
    let mut letters: Vec<(Shape, Option<[f64; 4]>)> = Vec::new();
    for (i, &s) in order.iter().enumerate() {
        let limbs = own(s);
        let shape = difference(union(&drawn[i]), holes);
        let shape = without_specks(shape, 0.0006 * H * H);
        let shape = union(&pen::soften(&shape, look.soften * H));
        let mut shape = difference(shape, holes);
        // No rips on the letters of a low line, where they would leave crumbs.
        let row = &page.rows[page.slots[s].row];
        let height = (row.bottom - row.top) / H;
        // Nor on a lone stem, which torn reads as something else.
        let thin = "I1".contains(page.slots[s].letter.base);
        if look.rip > 0.0 && !page.slots[s].plain() && !thin && height > 0.8 {
            // Only the letters near it, or a long name takes too long.
            let near = bounds(shape.iter().flatten());
            let others: Shape = drawn
                .iter()
                .enumerate()
                .filter(|&(j, c)| j != i && meet(near, bounds(c.iter().flatten())))
                .flat_map(|(_, c)| c.clone())
                .collect();
            let others = union(&others);
            shape = rips.tear_letter(
                shape,
                &limbs,
                &others,
                look.rip * height.min(1.0),
                scene.x,
                random,
            );
        }
        let gap: Shape = limbs.iter().map(|l| l.contour(look.parting * H)).collect();
        let gap = union(&gap);
        let reach = bounds(gap.iter().flatten());
        for (letter, around) in &mut letters {
            if !meet(reach, *around) {
                continue;
            }
            let cut = difference(std::mem::take(letter), &gap);
            *letter = parts(&cut)
                .into_iter()
                .filter(|part| part.iter().map(|c| area(c)).sum::<f64>().abs() > CRUMB * H * H)
                .flatten()
                .collect();
        }
        let around = bounds(shape.iter().flatten());
        letters.push((shape, around));
    }
    union(&letters.into_iter().flat_map(|l| l.0).collect())
}
