//! One letter of Cut: its lines drawn with a flat pen that is wider for stems than for bars, the
//! free ends cut on the slant like a knife edge, and the accents.
//!
//! A free end is one that no other line passes through. Only free ends are cut: a cut where two
//! strokes join takes a piece out of the letter, and an H reads as an X.

use crate::brush::{self, End, Node};
use crate::geom::{Point, add, distance, mul, sub, unit};
use crate::letters::Letter;
use crate::shape::{Shape, common, difference, union};

use super::letters::{Corner, Glyph, Line, Spot, glyph};

/// The sizes a letter is drawn in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pen {
    /// The height of the letter.
    pub high: f64,
    /// The width of an A.
    pub wide: f64,
    /// The width of an upright stroke, and of a level one.
    pub stem: f64,
    pub bar: f64,
    /// How far down a cut corner is cut off.
    pub cut: f64,
    /// How deep the slant of a free end is, from 0 (square) up.
    pub knife: f64,
    /// Whether the tops of stems are cut on the slant too.
    pub tops: bool,
}

impl Pen {
    /// The same pen for a letter `by` times as large.
    pub(super) fn scaled(self, by: f64) -> Pen {
        Pen {
            high: self.high * by,
            wide: self.wide * by,
            stem: self.stem * by,
            bar: self.bar * by,
            cut: self.cut * by,
            ..self
        }
    }

    /// The width between the middles of the outer stems of a glyph.
    pub(super) fn inner(&self, glyph: &Glyph) -> f64 {
        if glyph.wide == 0.0 {
            0.0
        } else {
            (self.wide * glyph.wide - self.stem).max(0.0)
        }
    }

    /// The middle of the pen for a place on the grid.
    fn place(&self, glyph: &Glyph, x: f64, y: f64) -> Point {
        [
            self.stem / 2.0 + x * self.inner(glyph),
            self.bar / 2.0 + y * (self.high - self.bar),
        ]
    }
}

/// A drawn letter, its left edge at 0 and its top at 0.
#[derive(Debug, Clone)]
pub(super) struct Drawn {
    pub shape: Shape,
    pub wide: f64,
}

/// Where a line ends.
#[derive(Debug, Clone, Copy)]
struct Tip {
    at: Point,
    /// Out of the line.
    way: Point,
}

/// A part of a line of the table: its spots and whether it goes back to its start.
struct Part {
    spots: Vec<Spot>,
    closed: bool,
}

/// The lines of a glyph, a line parted where it has a corner of a slanting stroke on the top or
/// the base line: each side then runs on to the edge, so that the corner is flat there.
fn parts(glyph: &Glyph) -> Vec<Part> {
    let mut out = Vec::new();
    for line in glyph.lines {
        match *line {
            Line::Closed(spots) => out.push(Part {
                spots: spots.to_vec(),
                closed: true,
            }),
            Line::Open(spots) => {
                let mut from = 0;
                for i in 1..spots.len() - 1 {
                    let (before, at, after) = (spots[i - 1], spots[i], spots[i + 1]);
                    let slants = |a: Spot| a.0 != at.0 && a.1 != at.1;
                    if at.2 == Corner::Hard
                        && (at.1 == 0.0 || at.1 == 1.0)
                        && (slants(before) || slants(after))
                    {
                        out.push(Part {
                            spots: spots[from..=i].to_vec(),
                            closed: false,
                        });
                        from = i;
                    }
                }
                out.push(Part {
                    spots: spots[from..].to_vec(),
                    closed: false,
                });
            }
            Line::Dot(..) | Line::Tick(..) => {}
        }
    }
    out
}

/// How far `p` is from the line between `a` and `b`, on the grid.
fn off(p: Spot, a: Spot, b: Spot) -> f64 {
    let (p, a, b) = ([p.0, p.1], [a.0, a.1], [b.0, b.1]);
    let side = sub(b, a);
    let long = side[0] * side[0] + side[1] * side[1];
    let t = if long < 1e-12 {
        0.0
    } else {
        (crate::geom::dot(sub(p, a), side) / long).clamp(0.0, 1.0)
    };
    distance(p, add(a, mul(side, t)))
}

/// Whether another line passes through the end of part `k` at its spot `end`.
fn joined(parts: &[Part], k: usize, end: usize) -> bool {
    let p = parts[k].spots[end];
    parts.iter().enumerate().any(|(j, part)| {
        let n = part.spots.len();
        let pieces = n - usize::from(!part.closed);
        (0..pieces).any(|i| {
            let next = (i + 1) % n;
            // Not the piece that ends here.
            if j == k && (i == end || next == end) {
                return false;
            }
            off(p, part.spots[i], part.spots[next]) < 0.02
        })
    })
}

/// The corners cut off: each becomes two points.
fn cut_corners(points: &[Point], corners: &[Corner], closed: bool, cut: f64) -> Vec<Point> {
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n {
        let by = match corners[i] {
            _ if !closed && (i == 0 || i == n - 1) => 0.0,
            Corner::Hard => 0.0,
            Corner::Cut => cut,
            Corner::Deep => 1.9 * cut,
        };
        if by == 0.0 {
            out.push(points[i]);
            continue;
        }
        for next in [points[(i + n - 1) % n], points[(i + 1) % n]] {
            let long = distance(points[i], next);
            let far = by.min(long * 0.48);
            out.push(add(points[i], mul(sub(next, points[i]), far / long)));
        }
    }
    out
}

fn rectangle(left: f64, top: f64, right: f64, bottom: f64) -> Shape {
    vec![vec![
        [left, top],
        [right, top],
        [right, bottom],
        [left, bottom],
    ]]
}

/// A line through `points`, `stem` wide where it stands and `bar` wide where it is level.
fn stroke(points: &[Point], closed: bool, pen: &Pen) -> Shape {
    let nodes: Vec<Node> = points
        .iter()
        .map(|&[x, y]| Node {
            at: [x / pen.stem, y / pen.bar],
            hard: true,
        })
        .collect();
    let mut pieces = Shape::new();
    brush::stroke(&mut pieces, &nodes, closed, 1.0, End::Flat);
    for p in pieces.iter_mut().flatten() {
        *p = [p[0] * pen.stem, p[1] * pen.bar];
    }
    union(&pieces)
}

/// Runs the end of an open line on to the edge of the letter, and says whether it slants out of
/// its box, so that it has to be cut off there.
fn reach(points: &mut [Point], spots: &[Spot], end: usize, wide: f64, pen: &Pen) -> bool {
    let next = if end == 0 { 1 } else { end - 1 };
    let (at, to) = (spots[end], spots[next]);
    let here = &mut points[end];
    if at.0 == to.0 {
        if at.1 == 0.0 {
            here[1] = 0.0;
        } else if at.1 == 1.0 {
            here[1] = pen.high;
        }
    } else if at.1 == to.1 {
        if at.0 == 1.0 {
            here[0] = wide;
        } else if at.0 == 0.0 {
            here[0] = 0.0;
        }
    } else if at.1 == 0.0 || at.1 == 1.0 {
        let way = unit(sub(points[end], points[next]));
        points[end] = add(points[end], mul(way, pen.stem));
        return true;
    }
    false
}

/// The piece that a slanted end loses: a corner of the line, the one on the side of the middle of
/// the letter.
fn knife(tip: Tip, wide: f64, pen: &Pen) -> Option<Shape> {
    let Tip { at, way } = tip;
    let (side, half, deep) = if way[0].abs() < 1e-6 {
        let top = way[1] < 0.0 && at[1] < pen.high * 0.02;
        if top && !pen.tops {
            return None;
        }
        let right = at[0] < wide / 2.0 + 1.0;
        let side = [if right { 1.0 } else { -1.0 }, 0.0];
        (side, pen.stem / 2.0, pen.stem * 0.6 * pen.knife)
    } else if way[1].abs() < 1e-6 {
        let below = at[1] < pen.high * 0.6;
        let side = [0.0, if below { 1.0 } else { -1.0 }];
        (side, pen.bar / 2.0, pen.bar * 0.9 * pen.knife)
    } else {
        return None;
    };
    if deep <= 0.0 {
        return None;
    }
    let out = add(at, mul(way, 2.0));
    let edge = mul(side, half + 1.0);
    Some(vec![vec![
        add(out, edge),
        sub(out, edge),
        add(sub(at, mul(way, deep)), edge),
    ]])
}

/// All lines of a glyph.
fn lines(glyph: &Glyph, wide: f64, pen: &Pen) -> Shape {
    let parts = parts(glyph);
    let mut all = Shape::new();
    for (k, part) in parts.iter().enumerate() {
        let mut points: Vec<Point> = part
            .spots
            .iter()
            .map(|&(x, y, _)| pen.place(glyph, x, y))
            .collect();
        let corners: Vec<Corner> = part.spots.iter().map(|s| s.2).collect();
        let mut tips = Vec::new();
        let mut slants = false;
        if !part.closed {
            for end in [0, part.spots.len() - 1] {
                let free = !joined(&parts, k, end);
                slants |= reach(&mut points, &part.spots, end, wide, pen);
                let next = if end == 0 { 1 } else { end - 1 };
                if free && glyph.letter && pen.knife > 0.0 {
                    tips.push(Tip {
                        at: points[end],
                        way: unit(sub(points[end], points[next])),
                    });
                }
            }
        }
        let points = cut_corners(&points, &corners, part.closed, pen.cut);
        let mut line = stroke(&points, part.closed, pen);
        if slants {
            line = common(&line, &rectangle(0.0, 0.0, wide, pen.high));
        }
        for tip in tips {
            if let Some(cut) = knife(tip, wide, pen) {
                line = difference(line, &cut);
            }
        }
        all.extend(line);
    }
    for line in glyph.lines {
        match *line {
            Line::Dot(x, y) => {
                let side = pen.stem.max(pen.high * 0.07);
                let [cx, cy] = pen.place(glyph, x, y);
                let cx = if glyph.wide == 0.0 { wide / 2.0 } else { cx };
                let cy = cy.min(pen.high - side / 2.0).max(side / 2.0);
                let (l, r, t, b) = (
                    cx - side / 2.0,
                    cx + side / 2.0,
                    cy - side / 2.0,
                    cy + side / 2.0,
                );
                all.push(vec![[l, t], [r, t], [r, b - 0.3 * side], [l, b]]);
            }
            Line::Tick(from, to) => {
                let a = pen.place(glyph, from[0], from[1]);
                let b = pen.place(glyph, to[0], to[1]);
                let half = pen.stem * 0.45;
                all.push(vec![
                    [a[0] - half, a[1]],
                    [a[0] + half, a[1]],
                    [b[0] + half * 0.1, b[1]],
                    [b[0] - half * 0.5, b[1]],
                ]);
            }
            Line::Open(_) | Line::Closed(_) => {}
        }
    }
    all
}

/// The accents of a letter and the bar through it.
fn marks(letter: &Letter, glyph: &Glyph, wide: f64, pen: &Pen) -> Shape {
    let mut all = Shape::new();
    // Larger for its pen than in the other styles: beside tall letters a small accent is a
    // speck, and an acute does not differ from a grave.
    let unit_of = (pen.high * 0.2).max(pen.stem * 1.3);
    let thick = (pen.bar * 0.8).clamp(pen.high * 0.032, pen.high * 0.06);
    let line = |points: &[Point], all: &mut Shape| {
        // A ring ends where it starts: as an open line it would have a notch there.
        let closed = points.len() > 2 && points.first() == points.last();
        let points = &points[..points.len() - usize::from(closed)];
        let nodes: Vec<Node> = points.iter().map(|&at| Node { at, hard: true }).collect();
        brush::stroke(all, &nodes, closed, thick, End::Flat);
    };
    for mark in &letter.marks {
        let edge = if mark.below {
            pen.high
        } else {
            -pen.high * 0.02
        };
        for path in mark.lines {
            let points: Vec<Point> = path
                .iter()
                .map(|&(x, y)| [wide / 2.0 + x * unit_of, edge + y * unit_of])
                .collect();
            let (first, last) = (points[0], points[points.len() - 1]);
            if points.len() == 2 && distance(first, last) < 0.25 * unit_of {
                // A dot, square as the other dots.
                let side = thick * 1.15;
                let [x, y] = mul(add(first, last), 0.5);
                all.extend(rectangle(
                    x - side / 2.0,
                    y - side / 2.0,
                    x + side / 2.0,
                    y + side / 2.0,
                ));
            } else {
                line(&points, &mut all);
            }
        }
    }
    if letter.bar.is_some() {
        // Its own places: the bar of an Ł of the shared set would lie where the slash runs.
        let [from, to] = match letter.base {
            'O' => [(0.0, 1.1), (1.0, -0.1)],
            'L' => [(-0.3, 0.56), (0.6, 0.3)],
            _ => [(-0.3, 0.49), (0.5, 0.49)],
        };
        line(
            &[
                pen.place(glyph, from.0, from.1),
                pen.place(glyph, to.0, to.1),
            ],
            &mut all,
        );
    }
    all
}

/// Draws `letter`, or nothing for a character without lines.
pub(super) fn draw(letter: &Letter, pen: &Pen) -> Option<Drawn> {
    let glyph = glyph(letter.base)?;
    let wide = pen.inner(&glyph) + pen.stem;
    let mut all = lines(&glyph, wide, pen);
    all.extend(marks(letter, &glyph, wide, pen));
    Some(Drawn {
        shape: union(&all),
        wide,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::area;
    use crate::letters::spell;
    use crate::shape::contains;

    pub(super) const PEN: Pen = Pen {
        high: 500.0,
        wide: 145.0,
        stem: 52.0,
        bar: 40.0,
        cut: 39.0,
        knife: 1.0,
        tops: false,
    };

    fn letter(c: char, pen: &Pen) -> Drawn {
        draw(&spell(&c.to_string()).unwrap()[0], pen).unwrap()
    }

    #[test]
    fn an_end_in_another_line_is_not_cut() {
        // The crossbar of an H meets its stems, and the bowl of a P ends in its stem: all the
        // stem beside them is whole.
        for (c, y) in [('H', 0.49), ('P', 0.56), ('E', 0.49), ('R', 0.54)] {
            let drawn = letter(c, &PEN);
            for dy in [-18.0, 0.0, 18.0] {
                let at = [3.0, PEN.bar / 2.0 + y * (PEN.high - PEN.bar) + dy];
                assert!(contains(&drawn.shape, at), "{c} at {at:?}");
            }
        }
    }

    #[test]
    fn a_free_foot_is_a_knife_edge_with_its_point_outside() {
        // The I stands alone, the H on two feet.
        for c in ['H', 'A', 'K', 'F', 'P'] {
            let drawn = letter(c, &PEN);
            let y = PEN.high - 4.0;
            assert!(contains(&drawn.shape, [3.0, y]), "{c}: the point");
            assert!(!contains(&drawn.shape, [PEN.stem - 3.0, y]), "{c}: the cut");
        }
        let square = letter('H', &Pen { knife: 0.0, ..PEN });
        assert!(contains(&square.shape, [PEN.stem - 3.0, PEN.high - 4.0]));
    }

    #[test]
    fn a_stem_is_cut_at_its_top_only_where_the_pen_says_so() {
        let top = [PEN.stem - 3.0, 4.0];
        assert!(contains(&letter('H', &PEN).shape, top));
        let pen = Pen { tops: true, ..PEN };
        assert!(!contains(&letter('H', &pen).shape, top));
    }

    #[test]
    fn corners_of_slanting_strokes_are_flat_on_the_top_and_base_line() {
        for (c, at) in [
            ('V', [0.5, 0.997]),
            ('N', [0.04, 0.003]),
            ('M', [0.96, 0.003]),
            ('Z', [0.96, 0.003]),
        ] {
            let drawn = letter(c, &PEN);
            let p = [at[0] * drawn.wide, at[1] * PEN.high];
            assert!(contains(&drawn.shape, p), "{c} at {p:?}");
        }
    }

    #[test]
    fn a_letter_stays_in_its_box_but_for_tails() {
        for c in "ABCDEFGHIJKLMNOPRSTUVWXYZ0123456789".chars() {
            let drawn = letter(c, &PEN);
            for &[x, y] in drawn.shape.iter().flatten() {
                assert!((-0.5..=drawn.wide + 0.5).contains(&x), "{c}: x {x}");
                assert!((-0.5..=PEN.high + 0.5).contains(&y), "{c}: y {y}");
            }
        }
    }

    #[test]
    fn every_letter_has_as_many_holes_as_it_should() {
        // The tail of the Q must not part its counter, or it reads as an O with a bar.
        for (characters, expected) in [("ADOPQR069", 1), ("B8", 2), ("CEFGHIJKLMNSTUVWXYZ12357", 0)]
        {
            for c in characters.chars() {
                let drawn = letter(c, &PEN);
                let holes = drawn.shape.iter().filter(|h| area(h) < 0.0).count();
                assert_eq!(holes, expected, "{c}");
            }
        }
    }
}
