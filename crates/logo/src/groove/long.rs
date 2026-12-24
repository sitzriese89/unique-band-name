//! The long line under (or over) the word, and the letter it grows out of.

use crate::geom::Point;
use crate::letters::{Kind, Letter, Spot};

use super::letter::Placed;
use super::{H, Setup};

/// Where a long line can leave a letter: at the bottom or the top, on the left or the right.
struct Anchor {
    x: f64,
    /// Whether a flat line of the letter ends there, which the long line continues. Otherwise it
    /// continues a stem.
    flat: bool,
    from: From,
}

/// The place in the letter that a long line starts at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    /// The first or the last point of a stroke.
    Start(usize),
    End(usize),
    /// A round corner.
    Beside,
}

fn anchor(letter: &Letter, right: bool, base: f64) -> Option<Anchor> {
    let mut best: Option<Anchor> = None;
    for (index, stroke) in letter.glyph.strokes.iter().enumerate() {
        // A line out of a plain round bowl would make a Q of an O.
        let bowl = stroke.kind == Kind::Closed && stroke.points.iter().all(|p| !p.2);
        if bowl || !matches!(stroke.kind, Kind::Open | Kind::Closed) {
            continue;
        }
        let n = stroke.points.len();
        for (i, &(x, y, _)) in stroke.points.iter().enumerate() {
            if (y - base).abs() > 1e-9 {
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
            let farther = best
                .as_ref()
                .is_none_or(|b| if right { x > b.x } else { x < b.x });
            if farther {
                let from = match i {
                    _ if stroke.kind == Kind::Closed => From::Beside,
                    0 => From::Start(index),
                    i if i == n - 1 => From::End(index),
                    _ => From::Beside,
                };
                best = Some(Anchor { x, flat, from });
            }
        }
    }
    best
}

/// The long line: out of a letter of the first or last line of words, to the far side of the
/// block.
pub(super) struct Long {
    pub(super) from: From,
    /// The points after the letter's, or for [`From::Beside`] the whole line.
    pub(super) way: Vec<(Point, bool)>,
    /// The radius of the corners of a line on its own.
    pub(super) round: f64,
}

/// Where a long line runs: under or over the word, at the height `level`, across the block.
#[derive(Clone, Copy)]
pub(super) struct Course {
    pub(super) below: bool,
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
    let base = if course.below { 1.0 } else { 0.0 };
    let anchor = anchor(placed.letter, from_right, base)?;
    // Under the word, a line out of a flat foot, as of the E, has to loop back below the letter.
    // The maintainer marked these logos down (docs/logo-reviews.md). Up out of a stem, the line
    // would change the letter: an L would read as a C.
    if course.below == anchor.flat {
        return None;
    }
    let x = placed.at(anchor.x, base, top)[0];
    let y = top + base * H;
    let (left, right) = course.block;
    // To the farther side of the block.
    let end = if x - left > right - x { left } else { right };
    if (end - x).abs() < setup.wide * 1.6 {
        return None;
    }
    let away = (end - x).signum();
    let level = course.level;
    let turn = (level - y).abs() / 2.0;
    let mut way: Vec<(Point, bool)> = if anchor.flat {
        // On from the flat line, a half turn, and back.
        let outward = x - away * (turn + setup.pen * 0.6);
        vec![([outward, y], false), ([outward, level], false)]
    } else {
        // On along the stem, one round corner, and along.
        vec![([x, level], false)]
    };
    way.push(([end, level], false));
    if anchor.from == From::Beside {
        // From inside the letter: on the flat line past the round corner, or up a stem.
        let start = if anchor.flat {
            [x + away * setup.round.min(setup.wide * 0.5), y]
        } else {
            [x, top + H * 0.5]
        };
        way.insert(0, (start, true));
    }
    let round = if anchor.flat { turn } else { setup.round };
    Some(Long {
        from: anchor.from,
        way,
        round,
    })
}

/// The long line of a row and the letter it grows out of: for the line below the last letter or
/// digit and then the first, for the line above the other way round.
pub(super) fn grow(
    row: &[Placed],
    top: f64,
    course: Course,
    setup: &Setup,
) -> Option<(usize, Long)> {
    let end = row.len().checked_sub(1)?;
    let mut order = [(end, true), (0, false)];
    if !course.below {
        order.reverse();
    }
    order.into_iter().find_map(|(i, from_right)| {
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

    fn lines_of(name: &str, below: bool) -> Option<usize> {
        let setup = setup(1, 0.5);
        let rows = rows(name).unwrap();
        let placed = place(&rows[0], setup.wide, 0.0, &setup);
        let course = Course {
            below,
            level: if below { 2.0 * H } else { -H },
            block: (0.0, 10.0 * H),
        };
        grow(&placed, 0.0, course, &setup).map(|(letter, _)| letter)
    }

    #[test]
    fn the_long_line_leaves_the_last_letter_or_else_the_first() {
        assert_eq!(lines_of("MORRA", true), Some(4));
        // Out of an O it would be a Q, and after a sign there is no room.
        assert_eq!(lines_of("TIATO", true), Some(0));
        assert_eq!(lines_of("HALT?", true), Some(0));
        // A V has a point at the bottom, which would grow into a Y.
        assert_eq!(lines_of("REV", true), Some(0));
    }

    #[test]
    fn a_line_under_the_word_never_loops_back_out_of_a_flat_foot() {
        // The S is left alone, and the line leaves the stem of the first letter.
        assert_eq!(lines_of("KEYS", true), Some(0));
        for name in ["GESISHEL", "DROVE", "GROUND", "LOSES"] {
            assert_eq!(lines_of(name, true), None, "{name}");
        }
    }

    #[test]
    fn a_line_over_the_word_only_carries_on_a_flat_bar() {
        assert_eq!(lines_of("FOX", false), Some(0));
        // Up out of its stem, an L would read as a C.
        assert_eq!(lines_of("LIL", false), None);
    }
}
