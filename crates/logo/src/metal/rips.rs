//! Rips: a pointed end of a stroke torn open along the stroke. Chance places them, and one that
//! would sit in a crowded place or break its letter is thrown out.

use crate::geom::{Point, add, distance, mul};
use crate::random::Random;
use crate::shape::{Shape, contains, difference, without_specks};

use super::H;
use super::pen::{Limb, along, lerp, normal_at, smooth};

/// A tear that runs from one side of a pointed end back into the stroke, `long` in all. One for
/// an end, so that the end never becomes a fork of three. Nothing for an end that is not
/// pointed, or a stroke too short to stay whole.
fn tear(limb: &Limb, end: usize, side: f64, long: f64) -> Option<Limb> {
    let l = along(&limb.line);
    let total = l[l.len() - 1];
    let widest = limb.half.iter().copied().fold(0.0, f64::max);
    let n = limb.line.len();
    let from_tip = |i: usize| if end == 0 { l[i] } else { total - l[i] };
    let tip = limb.half[if end == 0 { 0 } else { n - 1 }];
    if tip > 0.3 * widest || total < 2.2 * long {
        return None;
    }
    // It starts where the stroke is about half as wide as it gets.
    let start = (0..n)
        .filter(|&i| limb.half[i] < 0.5 * widest && from_tip(i) < 0.5 * total)
        .map(from_tip)
        .fold(0.0, f64::max);
    let mut points: Vec<(f64, Point)> = (0..n)
        .filter(|&i| (start..start + long).contains(&from_tip(i)))
        .map(|i| {
            let t = (from_tip(i) - start) / long;
            let off = side * limb.half[i] * lerp(1.5, 0.0, libm::pow(t, 0.6));
            (t, add(limb.line[i], mul(normal_at(&limb.line, i), off)))
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if points.len() < 4 {
        return None;
    }
    let half = points
        .iter()
        .map(|&(t, _)| 0.26 * widest * (1.0 - t))
        .collect();
    Some(Limb {
        line: points.into_iter().map(|p| p.1).collect(),
        half,
    })
}

/// The rips of one logo: where they are, so that no two crowd each other.
#[derive(Debug, Default)]
pub(crate) struct Rips {
    taken: Vec<Point>,
}

impl Rips {
    /// `letter` with `rip` cut out of it, if the rip sits well: it comes from outside, keeps
    /// off the other letters and the other rips, and leaves the letter in as many pieces with
    /// as many holes.
    fn cut(&mut self, letter: &Shape, rip: &Limb, others: &Shape) -> Option<Shape> {
        let middle = rip.line[rip.line.len() / 2];
        let crowded = self.taken.iter().any(|&p| distance(p, middle) < 0.18 * H);
        if crowded
            || contains(letter, rip.line[0])
            || [rip.line[0], middle].iter().any(|&p| contains(others, p))
        {
            return None;
        }
        let torn = without_specks(
            difference(letter.clone(), &vec![rip.contour(0.0)]),
            0.004 * H * H,
        );
        if torn.len() != letter.len() {
            return None;
        }
        self.taken.push(middle);
        Some(torn)
    }

    /// `letter`, drawn by the strokes `own`, with some of its ends torn: more and longer the
    /// further the slider is at `x`. Every end draws its numbers at every setting, so that a
    /// rip stays when the slider goes on.
    pub(crate) fn tear_letter(
        &mut self,
        mut letter: Shape,
        own: &[&Limb],
        others: &Shape,
        long: f64,
        x: f64,
        random: &mut Random,
    ) -> Shape {
        let often = lerp(0.3, 0.65, smooth(x, 0.0, 1.0));
        let long = long * H * lerp(0.7, 1.25, smooth(x, 0.0, 1.0));
        for limb in own {
            for end in 0..2 {
                let side = random.pick(&[-1.0, 1.0]);
                let chance = random.between(0.0, 1.0);
                let size = random.between(0.8, 1.15);
                if chance >= often {
                    continue;
                }
                if let Some(torn) = tear(limb, end, side, long * size)
                    .and_then(|rip| self.cut(&letter, &rip, others))
                {
                    letter = torn;
                }
            }
        }
        letter
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::pen::through;
    use crate::shape::union;

    fn blade() -> Limb {
        Limb::blade(through(&[[0.0, 0.0], [600.0, 0.0]], 10.0), 100.0, 0.3)
    }

    #[test]
    fn a_rip_opens_a_pointed_end_only() {
        assert!(tear(&blade(), 1, 1.0, 150.0).is_some());
        assert!(tear(&blade(), 0, 1.0, 150.0).is_none(), "the thick end");
        assert!(tear(&blade(), 1, 1.0, 400.0).is_none(), "too short for it");
    }

    #[test]
    fn a_rip_in_a_crowded_place_is_thrown_out() {
        let letter = union(&vec![blade().contour(0.0)]);
        let rip = tear(&blade(), 1, 1.0, 150.0).unwrap();
        let mut rips = Rips::default();
        let beside = union(&vec![
            Limb::blade(through(&[[300.0, 30.0], [600.0, 30.0]], 10.0), 80.0, 0.3).contour(0.0),
        ]);
        assert!(rips.cut(&letter, &rip, &beside).is_none(), "another letter");
        assert!(rips.cut(&letter, &rip, &Shape::new()).is_some());
        assert!(rips.cut(&letter, &rip, &Shape::new()).is_none(), "a rip");
    }
}
