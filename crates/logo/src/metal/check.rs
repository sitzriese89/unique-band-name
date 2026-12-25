//! Blades that are no stroke of a letter carried on, horns, the spear of two letters and the
//! tangle, are looked at first, and thrown out where they would sit badly.

use crate::geom::{Point, angle, bounds, distance, sub};
use crate::shape::{Shape, contains};

use super::H;
use super::pen::{Limb, along};

/// What an addition has to keep off.
#[derive(Debug, Default)]
pub(crate) struct Guard {
    /// The inner boxes of the letters S and of round bowls, by letter: a line through one reads
    /// as a dollar sign or another sign.
    pub esses: Vec<(usize, [f64; 4])>,
    /// The counters of all letters, which stay open.
    pub holes: Shape,
    /// Where points already are.
    pub tips: Vec<Point>,
}

impl Guard {
    /// The inner box of the letter drawn by `lines`: its box without a rim of a sixth.
    pub(crate) fn ess(&mut self, slot: usize, lines: &[Vec<Point>]) {
        if let Some([l, t, r, b]) = bounds(lines.iter().flatten()) {
            let (x, y) = ((r - l) / 6.0, (b - t) / 6.0);
            self.esses.push((slot, [l + x, t + y, r - x, b - y]));
        }
    }

    /// Whether `limb` sits well: without a kink, clear of the counters and of every S and
    /// bowl but its own `owner`, and with its points clear of other points. The first `from` and last `to`
    /// of its length are where it is rooted in a letter and are not asked. Points of an
    /// accepted limb are taken from then on.
    pub(crate) fn accepts(
        &mut self,
        limb: &Limb,
        owner: Option<usize>,
        from: f64,
        to: f64,
    ) -> bool {
        let (line, half) = (&limb.line, &limb.half);
        let l = along(line);
        let total = l[l.len() - 1];
        let n = line.len();
        let kinked = (3..n.saturating_sub(3)).any(|i| {
            let turn = angle(sub(line[i], line[i - 3]), sub(line[i + 3], line[i]));
            half[i] > 0.012 * H && libm::fabs(turn) > 1.9
        });
        if kinked {
            return false;
        }
        let free = line
            .iter()
            .zip(&l)
            .filter(|&(_, &d)| d >= from && d <= total - to);
        for (&p, _) in free {
            let in_ess = self
                .esses
                .iter()
                .any(|&(slot, [left, top, right, bottom])| {
                    Some(slot) != owner
                        && p[0] > left
                        && p[0] < right
                        && p[1] > top
                        && p[1] < bottom
                });
            if in_ess || contains(&self.holes, p) {
                return false;
            }
        }
        let points: Vec<Point> = [(0, from), (n - 1, to)]
            .into_iter()
            .filter(|&(i, root)| half[i] < 0.004 * H && root == 0.0)
            .map(|(i, _)| line[i])
            .collect();
        if points
            .iter()
            .any(|&p| self.tips.iter().any(|&q| distance(p, q) < 0.09 * H))
        {
            return false;
        }
        self.tips.extend(points);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::pen::through;

    fn blade(points: &[Point]) -> Limb {
        Limb::blade(through(points, 10.0), 40.0, 0.3)
    }

    #[test]
    fn a_line_through_an_s_or_a_counter_is_thrown_out() {
        let across = blade(&[[0.0, 250.0], [500.0, 250.0]]);
        let mut guard = Guard::default();
        assert!(guard.accepts(&across, None, 10.0, 0.0));
        guard.tips.clear();
        guard.ess(0, &[vec![[100.0, 0.0], [400.0, 500.0]]]);
        assert!(!guard.accepts(&across, None, 10.0, 0.0));
        assert!(guard.accepts(&across, Some(0), 10.0, 0.0), "its own stroke");
        let mut guard = Guard {
            holes: vec![vec![
                [200.0, 200.0],
                [300.0, 200.0],
                [300.0, 300.0],
                [200.0, 300.0],
            ]],
            ..Guard::default()
        };
        assert!(!guard.accepts(&across, None, 10.0, 0.0));
    }

    #[test]
    fn a_kink_and_a_point_on_a_point_are_thrown_out() {
        let kinked = Limb {
            line: (0..20)
                .map(|i| {
                    let x = f64::from(if i < 10 { i } else { 19 - i }) * 30.0;
                    [x, f64::from(i)]
                })
                .collect(),
            half: vec![20.0; 20],
        };
        assert!(!Guard::default().accepts(&kinked, None, 0.0, 0.0));
        let mut guard = Guard::default();
        assert!(guard.accepts(&blade(&[[0.0, 0.0], [300.0, 0.0]]), None, 10.0, 0.0));
        assert!(!guard.accepts(&blade(&[[0.0, 90.0], [310.0, 10.0]]), None, 10.0, 0.0));
        assert!(guard.accepts(&blade(&[[0.0, 90.0], [300.0, 200.0]]), None, 10.0, 0.0));
    }
}
