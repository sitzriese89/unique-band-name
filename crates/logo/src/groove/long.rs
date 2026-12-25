//! The long line under the word, and the letter it grows out of.

use crate::geom::Point;
use crate::letters::{Kind, Letter, Spot};

use super::letter::Placed;
use super::{H, Setup};

/// The place in the letter that a long line starts at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    /// The first or the last point of a stroke.
    Start(usize),
    End(usize),
    /// A round corner.
    Beside,
}

/// The stem at the foot of a letter that a long line can carry on, on the left or the right: where
/// it stands and where the line starts. None where the letter ends in a flat foot, as the E: the
/// line would have to loop back below it. The maintainer marked such logos down
/// (docs/logo-reviews.md).
fn stem(letter: &Letter, right: bool) -> Option<(f64, From)> {
    let mut best: Option<(f64, Option<From>)> = None;
    for (index, stroke) in letter.glyph.strokes.iter().enumerate() {
        // A line out of a plain round bowl would make a Q of an O.
        let bowl = stroke.kind == Kind::Closed && stroke.points.iter().all(|p| !p.2);
        if bowl || !matches!(stroke.kind, Kind::Open | Kind::Closed) {
            continue;
        }
        let n = stroke.points.len();
        for (i, &(x, y, _)) in stroke.points.iter().enumerate() {
            if (y - 1.0).abs() > 1e-9 {
                continue;
            }
            let mut beside: Vec<Spot> = Vec::new();
            if i > 0 || stroke.kind == Kind::Closed {
                beside.push(stroke.points[(i + n - 1) % n]);
            }
            if i + 1 < n || stroke.kind == Kind::Closed {
                beside.push(stroke.points[(i + 1) % n]);
            }
            let flat = beside.iter().any(|b| (b.1 - y).abs() < 1e-9);
            // A slanted point, as of the V, would grow into a Y.
            if !flat && !beside.iter().any(|b| (b.0 - x).abs() < 1e-9) {
                continue;
            }
            if best.is_none_or(|b| if right { x > b.0 } else { x < b.0 }) {
                let from = match i {
                    _ if stroke.kind == Kind::Closed => From::Beside,
                    0 => From::Start(index),
                    i if i == n - 1 => From::End(index),
                    _ => From::Beside,
                };
                best = Some((x, (!flat).then_some(from)));
            }
        }
    }
    best.and_then(|(x, from)| Some((x, from?)))
}

/// The long line: out of a letter of the last line of words, to the far side of the block.
pub(super) struct Long {
    pub(super) from: From,
    /// The points after the letter's, or for [`From::Beside`] the whole line.
    pub(super) way: Vec<(Point, bool)>,
}

/// Where the long line runs: at the height `level`, across the block.
#[derive(Clone, Copy)]
pub(super) struct Course {
    pub(super) level: f64,
    pub(super) block: (f64, f64),
}

fn long_line(
    placed: &Placed,
    top: f64,
    course: Course,
    from_right: bool,
    setup: &Setup,
) -> Option<Long> {
    let (x, from) = stem(placed.letter, from_right)?;
    let x = placed.at(x, 1.0, top)[0];
    let (left, right) = course.block;
    // To the farther side of the block.
    let end = if x - left > right - x { left } else { right };
    if (end - x).abs() < setup.wide * 1.6 {
        return None;
    }
    // On along the stem, one round corner, and along.
    let mut way = vec![([x, course.level], false), ([end, course.level], false)];
    if from == From::Beside {
        // From inside the letter, up the stem.
        way.insert(0, ([x, top + H * 0.5], true));
    }
    Some(Long { from, way })
}

/// The long line under a row and the letter it grows out of: the last letter or digit, or else
/// the first.
pub(super) fn grow(
    row: &[Placed],
    top: f64,
    course: Course,
    setup: &Setup,
) -> Option<(usize, Long)> {
    let end = row.len().checked_sub(1)?;
    [(end, true), (0, false)]
        .into_iter()
        .find_map(|(i, from_right)| {
            // A sign after the letter would be in the way of the turn.
            let long = row[i].letter.carries;
            let long = long.then(|| long_line(&row[i], top, course, from_right, setup));
            Some((i, long.flatten()?))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groove::setup;
    use crate::groove::words::{place, rows};

    fn line_of(name: &str) -> Option<usize> {
        let setup = setup(1, 0.5);
        let rows = rows(name).unwrap();
        let placed = place(&rows[0], setup.wide, 0.0, &setup);
        let course = Course {
            level: 2.0 * H,
            block: (0.0, 10.0 * H),
        };
        grow(&placed, 0.0, course, &setup).map(|(letter, _)| letter)
    }

    #[test]
    fn the_long_line_leaves_the_last_letter_or_else_the_first() {
        assert_eq!(line_of("MORRA"), Some(4));
        // Out of an O it would be a Q, and after a sign there is no room.
        assert_eq!(line_of("TIATO"), Some(0));
        assert_eq!(line_of("HALT?"), Some(0));
        // A V has a point at the bottom, which would grow into a Y.
        assert_eq!(line_of("REV"), Some(0));
    }

    #[test]
    fn a_line_under_the_word_never_loops_back_out_of_a_flat_foot() {
        // The S is left alone, and the line leaves the stem of the first letter.
        assert_eq!(line_of("KEYS"), Some(0));
        for name in ["GESISHEL", "DROVE", "GROUND", "LOSES"] {
            assert_eq!(line_of(name), None, "{name}");
        }
    }
}
