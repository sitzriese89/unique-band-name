//! The parallel lines of the letters, as shapes.

use crate::brush::stroke;
use crate::geom::bounds;
use crate::shape::{Shape, difference, union, without_specks};

use super::Setup;
use super::letter::{Path, Piece};

/// The clear space around what lies on top, of the pen width.
const CLEARANCE: f64 = 0.09;

/// What the paths cover when drawn `width` wide.
pub(super) fn drawn(paths: &[Path], width: f64) -> Shape {
    if width <= 0.0 {
        return Shape::new();
    }
    let mut pieces = Shape::new();
    for path in paths {
        stroke(&mut pieces, &path.nodes, path.closed, width, path.end);
    }
    union(&pieces)
}

/// The filled lines of a letter, with `around` of clear space.
fn filled_shape(piece: &Piece, around: f64) -> Shape {
    let mut pieces = Shape::new();
    for path in &piece.solid {
        let width = path.width + 2.0 * around;
        stroke(&mut pieces, &path.nodes, path.closed, width, path.end);
    }
    union(&pieces)
}

/// The parallel lines of the letters, outside first. Later letters lie on earlier ones, with a
/// clear space around them.
pub(super) fn ink(pieces: &[Piece], setup: &Setup) -> Vec<Shape> {
    let count = setup.count;
    let step = 1.0 / (count as f64 - 0.5 + 0.5 * setup.gap);
    let mut layers = vec![Shape::new(); count];
    let speck = (setup.pen * 0.07) * (setup.pen * 0.07);
    let clear = CLEARANCE * setup.pen;
    let cover = |piece: &Piece| {
        let mut shape = drawn(&piece.paths, setup.pen + 2.0 * clear);
        shape.extend(filled_shape(piece, clear));
        union(&shape)
    };
    let covers: Vec<Shape> = pieces.iter().map(cover).collect();
    let boxes: Vec<[f64; 4]> = covers
        .iter()
        .map(|c| bounds(c.iter().flatten()).unwrap_or_default())
        .collect();
    let touch = |a: usize, b: usize| {
        let (a, b) = (boxes[a], boxes[b]);
        a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
    };
    for (i, piece) in pieces.iter().enumerate() {
        let above: Shape = (i + 1..pieces.len())
            .filter(|&j| touch(i, j))
            .flat_map(|j| covers[j].clone())
            .collect();
        let above = union(&above);
        let cut = filled_shape(piece, clear);
        for (k, layer) in layers.iter_mut().enumerate() {
            let outer = 1.0 - k as f64 * step;
            let inner = if k + 1 == count {
                0.0
            } else {
                outer - step * (1.0 - setup.gap)
            };
            let line = difference(
                drawn(&piece.paths, setup.pen * outer),
                &drawn(&piece.paths, setup.pen * inner),
            );
            let mut line = difference(difference(line, &cut), &above);
            if k == 0 {
                line.extend(difference(filled_shape(piece, 0.0), &above));
            }
            layer.extend(without_specks(line, speck));
        }
    }
    layers
}
