//! The strokes of a look of knives: straight from point to point, pointed at both ends, widest
//! near their heavy end.

use crate::geom::{Point, add, distance, mul, sub, unit};
use crate::random::Random;

use super::H;
use super::glyphs::{Stroke, Tip};
use super::growth::{Growth, STEP};
use super::look::Look;
use super::pen::{Limb, along, through};

/// Straight from point to point.
fn straight(points: &[Point]) -> Vec<Point> {
    let mut out = vec![points[0]];
    for w in points.windows(2) {
        out.extend(through(w, STEP).into_iter().skip(1));
    }
    out
}

/// The knife of a stroke through `points`, with what grows from it. A `plain` one, of a small
/// word, is straight and ends in its joints.
pub(crate) fn limb(
    look: &Look,
    stroke: &Stroke,
    points: &[Point],
    growth: &[Growth; 2],
    size: f64,
    plain: bool,
    random: &mut Random,
) -> Limb {
    let mut points = points.to_vec();
    // Cut by hand: no point sits quite where it should.
    let crooked = if plain { 0.0 } else { look.crooked * H };
    for p in &mut points {
        p[0] += random.between(-0.5, 0.5) * crooked;
        p[1] += random.between(-0.5, 0.5) * crooked;
    }
    // The points of the knives stand out of the joints.
    let n = points.len();
    for (end, next, i) in [(0, 1, 0), (1, n - 2, n - 1)] {
        let over = random.between(0.08, 0.2) * H * size;
        if !plain && !matches!(stroke.ends[end], Tip::Joined | Tip::Round) {
            let way = unit(sub(points[i], points[next]));
            points[i] = add(points[i], mul(way, over));
        }
    }
    let round = stroke.ends.contains(&Tip::Round);
    let mut line = if round {
        through(&points, STEP)
    } else {
        straight(&points)
    };
    // A blade is a stake: the stroke goes straight on to its tip.
    for (end, growth) in growth.iter().enumerate() {
        if let Growth::Blade(tip) = growth {
            if end == 0 {
                line.reverse();
            }
            let from = line[line.len() - 1];
            if distance(from, *tip) > STEP {
                line.extend(through(&[from, *tip], STEP).into_iter().skip(1));
            }
            if end == 0 {
                line.reverse();
            }
        }
    }
    let l = along(&line);
    let total = l[l.len() - 1];
    let [a, m, b] = stroke.width;
    let heavy = if (a - b).abs() < 0.02 {
        0.5
    } else if a > b {
        0.24
    } else {
        0.76
    };
    // An end inside another stroke keeps some width.
    let rise = |tip: Tip, t: f64| match tip {
        Tip::Round => 0.85 + 0.15 * t,
        Tip::Joined => 0.6 + 0.4 * t,
        _ => t,
    };
    let weight = 1.35 * m.max(a).max(b) * look.weight * H * size / 2.0;
    let half = l
        .iter()
        .map(|&d| {
            let u = d / total.max(1.0);
            let start = rise(stroke.ends[0], u / heavy);
            let end = rise(stroke.ends[1], (1.0 - u) / (1.0 - heavy));
            weight * start.min(end).min(1.0)
        })
        .collect();
    Limb { line, half }
}
