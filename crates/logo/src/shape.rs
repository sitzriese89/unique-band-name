//! Joining and cutting of shapes, the one place that uses the polygon crate.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::geom::{Point, area, bounds, cross, sub};

/// A closed line; the last point joins the first.
pub type Contour = Vec<Point>;

/// Contours under the non-zero rule: outer ones and holes turn in opposite directions.
pub type Shape = Vec<Contour>;

fn overlay(a: &Shape, b: &Shape, rule: OverlayRule) -> Shape {
    a.overlay(b, rule, FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect()
}

/// What [`union`] covers, part by part: each an outer contour and then its holes.
pub(crate) fn parts(pieces: &Shape) -> Vec<Shape> {
    if pieces.is_empty() {
        return Vec::new();
    }
    pieces.overlay(&Shape::new(), OverlayRule::Union, FillRule::NonZero)
}

/// Whether `p` is inside `shape`, under the non-zero rule.
pub(crate) fn contains(shape: &[Contour], p: Point) -> bool {
    let mut turns = 0;
    for c in shape {
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            if (a[1] <= p[1]) != (b[1] <= p[1]) {
                let side = cross(sub(b, a), sub(p, a));
                if b[1] > a[1] && side > 0.0 {
                    turns += 1;
                } else if b[1] <= a[1] && side < 0.0 {
                    turns -= 1;
                }
            }
        }
    }
    turns != 0
}

/// Everything that any contour of `pieces` covers, as one shape.
pub(crate) fn union(pieces: &Shape) -> Shape {
    if pieces.is_empty() {
        return Shape::new();
    }
    overlay(pieces, &Shape::new(), OverlayRule::Union)
}

/// What the outlines of `pieces` go round more often forwards than backwards: the loops that an
/// outline moved outwards or inwards makes at its bends fall away.
pub(crate) fn unlooped(pieces: &Shape) -> Shape {
    if pieces.is_empty() {
        return Shape::new();
    }
    pieces
        .overlay(&Shape::new(), OverlayRule::Union, FillRule::Positive)
        .into_iter()
        .flatten()
        .collect()
}

/// `shape` without what `cut` covers.
pub(crate) fn difference(shape: Shape, cut: &Shape) -> Shape {
    if shape.is_empty() || cut.is_empty() || !touch(&shape, cut) {
        return shape;
    }
    overlay(&shape, cut, OverlayRule::Difference)
}

/// What both shapes cover.
pub(crate) fn common(a: &Shape, b: &Shape) -> Shape {
    if a.is_empty() || b.is_empty() || !touch(a, b) {
        return Shape::new();
    }
    overlay(a, b, OverlayRule::Intersect)
}

/// Whether the boxes around two shapes overlap.
fn touch(a: &Shape, b: &Shape) -> bool {
    match (bounds(a.iter().flatten()), bounds(b.iter().flatten())) {
        (Some(a), Some(b)) => a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3],
        _ => false,
    }
}

/// Leaves out contours with less than `smallest` area: specks and pinholes.
pub(crate) fn without_specks(mut shape: Shape, smallest: f64) -> Shape {
    shape.retain(|c| area(c).abs() >= smallest);
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, side: f64) -> Contour {
        vec![[x, 0.0], [x + side, 0.0], [x + side, side], [x, side]]
    }

    fn total(shape: &Shape) -> f64 {
        shape.iter().map(|c| area(c)).sum::<f64>().abs()
    }

    #[test]
    fn overlapping_shapes_join_and_cut() {
        let joined = union(&vec![square(0.0, 10.0), square(5.0, 10.0)]);
        assert_eq!(joined.len(), 1);
        assert!((total(&joined) - 150.0).abs() < 1e-3);
        let cut = difference(joined, &vec![square(5.0, 10.0)]);
        assert!((total(&cut) - 50.0).abs() < 1e-3);
    }

    #[test]
    fn a_cut_elsewhere_changes_nothing() {
        let shape = vec![square(0.0, 10.0)];
        assert_eq!(difference(shape.clone(), &vec![square(20.0, 5.0)]), shape);
    }

    #[test]
    fn specks_are_left_out() {
        let shape = vec![square(0.0, 10.0), square(20.0, 0.1)];
        assert_eq!(without_specks(shape, 1.0).len(), 1);
    }
}
