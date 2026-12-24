//! Lines through points, with rounded or hard corners, for the brush.

use crate::brush::Node;
use crate::geom::{Point, add, distance, mul, sub, unit};

/// The line with every free corner rounded and every free end run on by half the pen.
pub(crate) fn rounded(spots: &[(Point, bool)], closed: bool, round: f64, run: f64) -> Vec<Node> {
    let n = spots.len();
    let mut nodes = Vec::new();
    for i in 0..n {
        let (p, pinned) = spots[i];
        if !closed && (i == 0 || i == n - 1) {
            let next = spots[if i == 0 { 1 } else { n - 2 }].0;
            let at = if pinned {
                p
            } else {
                add(p, mul(unit(sub(p, next)), run))
            };
            nodes.push(Node { at, hard: pinned });
            continue;
        }
        if pinned {
            nodes.push(Node { at: p, hard: true });
            continue;
        }
        let (before, after) = ((i + n - 1) % n, (i + 1) % n);
        let is_end = |j: usize| !closed && (j == 0 || j == n - 1);
        // A line between two corners is shared by them.
        let room = |j: usize| distance(p, spots[j].0) * if is_end(j) { 1.0 } else { 0.5 };
        let k = round.min(room(before)).min(room(after));
        let from = add(p, mul(unit(sub(spots[before].0, p)), k));
        let to = add(p, mul(unit(sub(spots[after].0, p)), k));
        // Close to a quarter circle.
        let (c1, c2) = (
            add(from, mul(sub(p, from), 0.5523)),
            add(to, mul(sub(p, to), 0.5523)),
        );
        for step in 0..=12 {
            let t = f64::from(step) / 12.0;
            let s = 1.0 - t;
            let at = add(
                add(mul(from, s * s * s), mul(c1, 3.0 * s * s * t)),
                add(mul(c2, 3.0 * s * t * t), mul(to, t * t * t)),
            );
            nodes.push(Node { at, hard: false });
        }
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORNER: [(Point, bool); 3] = [
        ([0.0, 0.0], false),
        ([10.0, 0.0], false),
        ([10.0, 10.0], false),
    ];

    #[test]
    fn a_free_corner_is_round_and_free_ends_run_on() {
        let nodes = rounded(&CORNER, false, 4.0, 1.0);
        assert_eq!(nodes[0].at, [-1.0, 0.0]);
        assert_eq!(nodes[nodes.len() - 1].at, [10.0, 11.0]);
        assert!(
            nodes
                .iter()
                .all(|n| !n.hard && distance(n.at, [10.0, 0.0]) > 1.0)
        );
    }

    #[test]
    fn a_pinned_corner_and_end_stay_where_they_are() {
        let pinned = CORNER.map(|(at, _)| (at, true));
        let nodes = rounded(&pinned, false, 4.0, 1.0);
        let at: Vec<Point> = nodes.iter().map(|n| n.at).collect();
        assert_eq!(at, CORNER.map(|c| c.0));
        assert!(nodes.iter().all(|n| n.hard));
    }
}
