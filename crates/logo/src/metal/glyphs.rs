//! The letter sets of the metal looks: letters as curved strokes with a width at their start,
//! middle and end, read from text files. The head of `sickle.txt` says how one is written.

use crate::geom::Point;

/// The letters of one build. Digits and signs are the same in every set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Set {
    Sickle,
    Spear,
    Hewn,
    /// The sickle letters with a few signs of their own for a wide pen.
    Heavy,
    /// The sickle letters with the S as a zigzag, which the test for forbidden signs has to find.
    #[cfg(test)]
    Bolt,
}

/// Which way an end of a stroke may grow into a blade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tip {
    Up,
    Down,
    /// A short point that sticks out.
    Short,
    /// A horn: it grows only on the outer side of the first or last letter.
    Horn,
    /// It stays where it is, in another stroke or as the end of a sign.
    Joined,
    /// Of a knife: a point that is cut, and does not grow.
    Cut,
    /// Of a knife that is bent round: it stays in another stroke.
    Round,
}

#[derive(Debug, Clone)]
pub(crate) struct Stroke {
    /// Only drawn in the first (`[`) or last (`]`) letter of a line.
    pub only: Option<char>,
    pub ends: [Tip; 2],
    /// The width at the start, in the middle and at the end, of the width of the look.
    pub width: [f64; 3],
    /// In the box of the letter: 0 to 1 from left to right and from cap line to base line.
    pub points: Vec<Point>,
}

/// Where the long stroke of a first or last letter starts, over or under the word.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sweep {
    pub over: bool,
    pub first: bool,
    pub stroke: usize,
    /// 0 is the start of the stroke, 1 its end.
    pub end: usize,
    /// So many points are left out before the sweep goes on; 9: it springs back from the tip
    /// like a beak.
    pub drop: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct Glyph {
    /// Of the width of a plain letter.
    pub width: f64,
    /// Turned over right of the middle of a word, so that it mirrors its partner.
    pub flips: bool,
    pub strokes: Vec<Stroke>,
    pub sweeps: Vec<Sweep>,
    /// From the file of signs: its joined ends can be seen and are pointed a little.
    pub sign: bool,
}

const SICKLE: &str = include_str!("sickle.txt");
const SPEAR: &str = include_str!("spear.txt");
const HEWN: &str = include_str!("hewn.txt");
const HEAVY: &str = include_str!("heavy.txt");
const SIGNS: &str = include_str!("signs.txt");
#[cfg(test)]
const BOLT: &str = "\
S 80
 ud 80 100 90 : 74,0 14,58
 jj 80 90 80 : 14,56 72,44
 jd 90 100 80 : 72,42 12,100
";

/// The letter `base` of `set`, or nothing where no file has it.
pub(crate) fn glyph(set: Set, base: char) -> Option<Glyph> {
    let own = match set {
        Set::Sickle => SICKLE,
        Set::Spear => SPEAR,
        Set::Hewn => HEWN,
        Set::Heavy => HEAVY,
        #[cfg(test)]
        Set::Bolt => BOLT,
    };
    let shared = match set {
        Set::Heavy => read(SICKLE, base),
        #[cfg(test)]
        Set::Bolt => read(SICKLE, base),
        _ => None,
    };
    read(own, base).or(shared).or_else(|| {
        let sign = read(SIGNS, base)?;
        Some(Glyph { sign: true, ..sign })
    })
}

fn read(text: &str, base: char) -> Option<Glyph> {
    let mut lines = text.lines().filter(|line| !line.starts_with("//"));
    let head = lines.find(|line| {
        let mut chars = line.chars();
        chars.next() == Some(base) && chars.next() == Some(' ')
    })?;
    let mut head = head.split(' ').skip(1);
    let width = head.next()?.parse::<f64>().ok()? / 100.0;
    let flips = head.next() == Some("~");
    let (mut strokes, mut sweeps) = (Vec::new(), Vec::new());
    for line in lines.take_while(|line| line.starts_with(' ')) {
        match line.trim().strip_prefix("> ") {
            Some(text) => sweeps.push(sweep(text)?),
            None => strokes.push(stroke(line)?),
        }
    }
    Some(Glyph {
        width,
        flips,
        strokes,
        sweeps,
        sign: false,
    })
}

/// `of 0a9`: over, on a first letter, stroke 0 from its start, as a beak.
fn sweep(text: &str) -> Option<Sweep> {
    let &[over, first, b' ', stroke, end, drop] = text.as_bytes() else {
        return None;
    };
    Some(Sweep {
        over: over == b'o',
        first: first == b'f',
        stroke: usize::from(stroke - b'0'),
        end: usize::from(end == b'b'),
        drop: usize::from(drop - b'0'),
    })
}

fn stroke(line: &str) -> Option<Stroke> {
    let line = line.trim();
    let only = line.chars().next().filter(|c| "[]".contains(*c));
    let (left, right) = line.trim_start_matches(['[', ']', ' ']).split_once(" : ")?;
    let mut left = left.split(' ');
    let mut ends = left.next()?.chars().map(|c| match c {
        'u' => Some(Tip::Up),
        'd' => Some(Tip::Down),
        't' => Some(Tip::Short),
        'j' => Some(Tip::Joined),
        'h' => Some(Tip::Horn),
        'c' => Some(Tip::Cut),
        'r' => Some(Tip::Round),
        _ => None,
    });
    let ends = [ends.next()??, ends.next()??];
    let width: Vec<f64> = left
        .map(|w| w.parse::<f64>().map(|w| w / 100.0))
        .collect::<Result<_, _>>()
        .ok()?;
    let points = right
        .split(' ')
        .map(|point| {
            let (x, y) = point.split_once(',')?;
            Some([
                x.parse::<f64>().ok()? / 100.0,
                y.parse::<f64>().ok()? / 100.0,
            ])
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Stroke {
        only,
        ends,
        width: width.try_into().ok()?,
        points: Some(points).filter(|p| p.len() > 1)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETS: [Set; 4] = [Set::Sickle, Set::Spear, Set::Hewn, Set::Heavy];
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const OTHERS: &str = "0123456789&+-_=.,:;…!?'\"/\\()#*%$ẞÞÆŒ";

    #[test]
    fn every_set_has_every_letter_and_sign() {
        for set in SETS {
            for c in LETTERS.chars().chain(OTHERS.chars()) {
                let glyph = glyph(set, c).unwrap_or_else(|| panic!("{set:?} lacks {c}"));
                assert!(!glyph.strokes.is_empty() && glyph.width > 0.0, "{c}");
            }
        }
    }

    /// A stem that goes on past a bar, with the bar going on to both sides of it, is a cross.
    #[test]
    fn no_bar_runs_through_a_stem() {
        for set in SETS {
            // A plus and a number sign are what they are; an X is two diagonals.
            for c in LETTERS.chars().chain("0123456789&ẞÞÆŒ".chars()) {
                let strokes = glyph(set, c).unwrap().strokes;
                let ends = |s: &Stroke| [s.points[0], s.points[s.points.len() - 1]];
                let stems = strokes.iter().filter(|s| {
                    let [a, b] = ends(s);
                    (a[1] - b[1]).abs() > 3.0 * (a[0] - b[0]).abs()
                });
                for stem in stems {
                    let [a, b] = ends(stem);
                    let (x, top, bottom) = ((a[0] + b[0]) / 2.0, a[1].min(b[1]), a[1].max(b[1]));
                    for bar in &strokes {
                        let [p, q] = ends(bar);
                        let level = (p[0] - q[0]).abs() > 2.0 * (p[1] - q[1]).abs();
                        // Where the bar passes the stem: a bow may end lower than that.
                        let y = bar
                            .points
                            .windows(2)
                            .find(|w| (w[0][0] - x) * (w[1][0] - x) <= 0.0)
                            .map_or(p[1], |w| (w[0][1] + w[1][1]) / 2.0);
                        let through = p[0].min(q[0]) < x - 0.2 && p[0].max(q[0]) > x + 0.2;
                        assert!(
                            !(level && through && y > top + 0.2 && y < bottom - 0.2),
                            "{set:?} {c}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_s_and_the_z_have_no_bar_or_straight_bolt() {
        for set in SETS {
            let s = glyph(set, 'S').unwrap();
            // Round bowls: the main stroke has many points, never a zigzag of four. A knife
            // is straight, so there the bowls are bent strokes.
            if set == Set::Hewn {
                let bent = s.strokes.iter().filter(|s| s.ends.contains(&Tip::Round));
                assert!(bent.map(|s| s.points.len()).sum::<usize>() >= 9);
            } else {
                assert!(s.strokes[0].points.len() >= 9);
            }
            let z = glyph(set, 'Z').unwrap();
            assert!(z.strokes.iter().all(|s| {
                let y: f64 = s.points.iter().map(|p| p[1]).sum::<f64>() / s.points.len() as f64;
                !(0.3..0.7).contains(&y) || s.points.first().unwrap()[1] < 0.2
            }));
        }
    }
}
