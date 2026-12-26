//! Whether the lines of a logo hold on a print.
//!
//! The thinnest place of a logo says nothing: a blade runs out into a point, whose width is 0 on
//! every print. So this looks for what a pen of the least width can't draw. The shape is opened
//! with a disc of that width, which takes away all that is narrower, and each piece taken away is
//! one of three:
//!
//! - It joins what is left at two places or more: a line that breaks there.
//! - It joins nothing: a line that vanishes as a whole.
//! - It joins at one place, so it is an end. A point has most of its ink near where it joins, and
//!   it only gets shorter. A hair as wide at its end as at its root vanishes.

use crate::Logo;
use crate::fonts::cast::grown;
use crate::geom::{Point, add, area, bounds, cross, distance, mul, normal, sub, unit};
use crate::shape::{Contour, Shape, difference, parts};

/// The print a logo is judged for, and the thinnest line that holds on it, in millimetres.
const WIDTH: f64 = 300.0;
const THINNEST: f64 = 0.3;

/// A piece shorter than this many widths of the thinnest line (2.1 mm) is not seen: a neck where
/// two heavy strokes touch, or a corner.
const SHORT: f64 = 7.0;

/// Less ink than this part of a line of the least width is not seen on a screen either: where two
/// outlines meet in a point, a drawing can have a strand without any width.
const FAINT: f64 = 0.1;

/// A line joins what is left with its ends. A piece that joins it with more than this part of its
/// outline is a film on the flank of a stroke.
const FLANK: f64 = 0.4;

/// Where the middle of the ink of an end lies on the way from its root to its tip: at a third for
/// a wedge, in the middle for a line of one width.
const POINTED: f64 = 0.42;

pub(crate) fn has_thin_lines(logo: &Logo) -> bool {
    let least = logo.width * THINNEST / WIDTH;
    logo.layers.iter().any(|l| any_thinner(&l.shape, least))
}

/// Whether `shape` has a line narrower than `least`.
fn any_thinner(shape: &Shape, least: f64) -> bool {
    // Grown back a little more than it shrank, or a film would be left along every edge.
    let left = grown(&grown(shape, -0.5 * least), 0.525 * least);
    parts(&difference(shape.clone(), &left))
        .iter()
        .any(|piece| is_line(piece, &left, least))
}

/// Whether a piece that was taken away is a line and not a point.
fn is_line(piece: &Shape, left: &Shape, least: f64) -> bool {
    let Some([l, t, r, b]) = bounds(piece.iter().flatten()) else {
        return false;
    };
    let long = distance([l, t], [r, b]);
    if long < SHORT * least || ink(piece) < FAINT * long * least {
        return false;
    }
    let roots = roots(piece, left, least);
    let around: f64 = piece
        .iter()
        .map(|c| edges(c).map(|(a, b)| distance(a, b)).sum::<f64>())
        .sum();
    if roots.iter().map(|r| r.1).sum::<f64>() > FLANK * around {
        return false;
    }
    let [(root, _)] = roots[..] else {
        return true;
    };
    let way = |p: Point| distance(root, p);
    let tip = piece.iter().flatten().map(|&p| way(p)).fold(0.0, f64::max);
    way(middle(piece)) > POINTED * tip
}

fn edges(contour: &Contour) -> impl Iterator<Item = (Point, Point)> {
    let next = contour.iter().cycle().skip(1);
    contour.iter().copied().zip(next.copied())
}

/// The places where a piece joins what is left: the middle and the length of each.
fn roots(piece: &Shape, left: &[Contour], least: f64) -> Vec<(Point, f64)> {
    let Some([_, top, _, bottom]) = bounds(piece.iter().flatten()) else {
        return Vec::new();
    };
    // Only the edges level with the piece say whether a point beside it is inside.
    let (top, bottom) = (top - least, bottom + least);
    let near: Vec<(Point, Point)> = left
        .iter()
        .flat_map(edges)
        .filter(|(a, b)| a[1].max(b[1]) >= top && a[1].min(b[1]) <= bottom)
        .collect();
    let mut roots: Vec<(Point, f64)> = Vec::new();
    for contour in piece {
        let n = contour.len();
        // The way along the edges that join, one place after the other.
        let mut places: Vec<(Point, f64)> = Vec::new();
        let joins = |i: usize| {
            let (a, b) = (contour[i % n], contour[(i + 1) % n]);
            let out = mul(normal(unit(sub(b, a))), -0.05 * least);
            let at = mul(add(a, b), 0.5);
            is_inside(&near, add(at, out)).then_some((at, distance(a, b)))
        };
        // From an edge that does not join, or a place would be counted at both ends.
        let start = (0..n).find(|&i| joins(i).is_none()).unwrap_or(0);
        let mut open = false;
        for i in start..start + n {
            let Some((at, long)) = joins(i) else {
                open = false;
                continue;
            };
            if !open {
                places.push(([0.0, 0.0], 0.0));
                open = true;
            }
            if let Some((sum, length)) = places.last_mut() {
                *sum = add(*sum, mul(at, long));
                *length += long;
            }
        }
        for (sum, length) in places.into_iter().filter(|p| p.1 > 0.1 * least) {
            let at = mul(sum, 1.0 / length);
            // Two places next to each other are one, with a corner of the piece between them.
            match roots.iter_mut().find(|r| distance(r.0, at) < 2.0 * least) {
                Some((other, long)) => {
                    let all = *long + length;
                    *other = mul(add(mul(*other, *long), mul(at, length)), 1.0 / all);
                    *long = all;
                }
                None => roots.push((at, length)),
            }
        }
    }
    roots
}

/// Whether `p` is inside the outlines with these edges, under the non-zero rule.
fn is_inside(edges: &[(Point, Point)], p: Point) -> bool {
    let turns: i32 = edges
        .iter()
        .filter(|(a, b)| (a[1] <= p[1]) != (b[1] <= p[1]))
        .map(|&(a, b)| {
            let side = cross(sub(b, a), sub(p, a));
            i32::from(b[1] > a[1] && side > 0.0) - i32::from(b[1] <= a[1] && side < 0.0)
        })
        .sum();
    turns != 0
}

fn ink(shape: &Shape) -> f64 {
    shape.iter().map(|c| area(c)).sum()
}

/// The centre of the ink of a shape.
fn middle(shape: &Shape) -> Point {
    let mut sum = [0.0, 0.0];
    for c in shape {
        for (i, &a) in c.iter().enumerate() {
            let b = c[(i + 1) % c.len()];
            sum = add(sum, mul(add(a, b), cross(a, b) / 6.0));
        }
    }
    mul(sum, 1.0 / ink(shape))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::union;
    use crate::{Layer, Role};

    /// A logo 3000 units wide, so that the thinnest line is 3 units: two heavy bars, and `more`.
    fn logo(more: &[Contour]) -> Logo {
        let mut shape = vec![bar(0.0, 0.0, 600.0, 500.0), bar(2400.0, 0.0, 600.0, 500.0)];
        shape.extend_from_slice(more);
        Logo {
            width: 3000.0,
            height: 500.0,
            layers: vec![Layer {
                role: Role::Letter,
                shape: union(&shape),
            }],
        }
    }

    fn bar(x: f64, y: f64, wide: f64, high: f64) -> Contour {
        vec![[x, y], [x + wide, y], [x + wide, y + high], [x, y + high]]
    }

    /// A blade from the left bar, `root` wide there, that runs out into a point.
    fn blade(root: f64, long: f64) -> Contour {
        vec![
            [590.0, 250.0],
            [600.0 + long, 250.0 + root / 2.0],
            [590.0, 250.0 + root],
        ]
    }

    #[test]
    fn a_line_that_joins_two_letters_counts_under_the_limit_only() {
        assert!(logo(&[bar(590.0, 200.0, 1820.0, 2.7)]).has_thin_lines());
        assert!(!logo(&[bar(590.0, 200.0, 1820.0, 3.3)]).has_thin_lines());
    }

    #[test]
    fn a_line_alone_counts_under_the_limit_only() {
        assert!(logo(&[bar(900.0, 200.0, 800.0, 2.7)]).has_thin_lines());
        assert!(!logo(&[bar(900.0, 200.0, 800.0, 3.3)]).has_thin_lines());
    }

    #[test]
    fn a_hair_with_a_free_end_counts_under_the_limit_only() {
        assert!(logo(&[bar(590.0, 200.0, 400.0, 2.7)]).has_thin_lines());
        assert!(!logo(&[bar(590.0, 200.0, 400.0, 3.3)]).has_thin_lines());
    }

    #[test]
    fn a_blade_that_runs_out_into_a_point_does_not_count() {
        for (root, long) in [(200.0, 300.0), (80.0, 800.0), (30.0, 1500.0), (6.0, 1500.0)] {
            assert!(
                !logo(&[blade(root, long)]).has_thin_lines(),
                "{root} {long}"
            );
        }
    }

    #[test]
    fn a_line_that_gets_thin_in_the_middle_counts() {
        // Two blades that meet in their points, with 2 units of ink there.
        let waist = |thin: f64| {
            vec![
                [590.0, 220.0],
                [1500.0, 250.0 - thin / 2.0],
                [2410.0, 220.0],
                [2410.0, 280.0],
                [1500.0, 250.0 + thin / 2.0],
                [590.0, 280.0],
            ]
        };
        assert!(logo(&[waist(2.0)]).has_thin_lines());
        assert!(!logo(&[waist(3.5)]).has_thin_lines());
    }

    #[test]
    fn a_strand_without_width_does_not_count() {
        // As where two lines of Groove touch: nobody sees it.
        assert!(!logo(&[bar(590.0, 200.0, 1820.0, 0.01)]).has_thin_lines());
    }

    #[test]
    fn plain_letters_have_none_and_a_layer_of_its_own_is_seen() {
        let mut logo = logo(&[]);
        assert!(!logo.has_thin_lines());
        logo.layers.push(Layer {
            role: Role::Shadow,
            shape: vec![bar(700.0, 100.0, 500.0, 2.0)],
        });
        assert!(logo.has_thin_lines());
    }

    #[test]
    fn the_hint_is_about_the_print_and_not_the_units() {
        for (thick, thin) in [(2.7, true), (3.3, false)] {
            for scale in [0.1, 1.0, 7.0] {
                let mut logo = logo(&[bar(590.0, 200.0, 1820.0, thick)]);
                logo.width *= scale;
                for p in logo.layers[0].shape.iter_mut().flatten() {
                    *p = mul(*p, scale);
                }
                assert_eq!(logo.has_thin_lines(), thin, "{thick} times {scale}");
            }
        }
    }
}
