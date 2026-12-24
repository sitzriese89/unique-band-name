//! Bends the base line of a whole logo.

use crate::brush::Node;
use crate::geom::{add, bounds, distance, mul, sub};

use super::letter::Piece;
use super::{H, Setup, Way};

/// Bends the base line: the points move up and down with their place across the block.
pub(super) fn bend(pieces: &mut [Piece], setup: &Setup) {
    let all = pieces.iter().flat_map(|p| p.paths.iter().chain(&p.solid));
    let Some([left, _, right, _]) = bounds(all.flat_map(|p| p.nodes.iter().map(|n| &n.at))) else {
        return;
    };
    let width = (right - left).max(1.0);
    // A short word bends less, so that its letters keep their shape.
    let far = setup.wave * (width / (6.0 * H)).min(1.0);
    let lift = |x: f64| {
        let t = (x - left) / width;
        match setup.way {
            Way::Arch => -far * libm::sin(std::f64::consts::PI * t),
            Way::Bowl => far * libm::sin(std::f64::consts::PI * t),
            Way::Swing => far * 0.6 * libm::sin(std::f64::consts::TAU * t),
        }
    };
    for path in pieces
        .iter_mut()
        .flat_map(|p| p.paths.iter_mut().chain(&mut p.solid))
    {
        let n = path.nodes.len();
        let mut bent = Vec::new();
        let segments = if path.closed { n } else { n - 1 };
        for i in 0..n {
            bent.push(path.nodes[i]);
            if i >= segments {
                continue;
            }
            // Long lines need points in between to bend.
            let (a, b) = (path.nodes[i].at, path.nodes[(i + 1) % n].at);
            let steps = (distance(a, b) / 10.0).ceil() as usize;
            for s in 1..steps {
                let at = add(a, mul(sub(b, a), s as f64 / steps as f64));
                bent.push(Node { at, hard: false });
            }
        }
        for node in &mut bent {
            node.at[1] += lift(node.at[0]);
        }
        path.nodes = bent;
    }
}
