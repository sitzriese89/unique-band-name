//! Paper: letters cut out of pieces of paper, as from old newspapers.
//!
//! In one colour a piece is solid and its letter a hole in it; between them stand letters on dark
//! paper, of which only the rim is drawn, and letters cut out along their edge. The slider goes
//! from a tidy row to crooked pieces that jump. The seed picks one of six builds, which differ in
//! the pieces and how they lie, and the fonts.

use crate::geom::{Point, add, area, distance, mul, normal, rotate, sub, unit};
use crate::lines::Fit;
use crate::random::Random;
use crate::shape::{Contour, Shape, common, contains, difference, parts, union};
use crate::{Logo, LogoError, Role};

use super::cast::{grown, mapped, moved, without_crumbs, without_slivers};
use super::face::{Fonts, Letters, Sign, read};
use super::spacing::{Room, below, row};
use super::{H, PAPER, broken, finish, frame, together};

const FIT: Fit = Fit {
    short: 8,
    letter: 0.85,
    line: 1.3,
    stacked: false,
    uneven: 1.3,
};

/// The clear line between two pieces.
const GAP: f64 = 0.05 * H;
/// The rim of a piece of dark paper.
const RIM: f64 = 0.05 * H;

/// How the letter of a piece is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// A hole in light paper.
    Light,
    /// Solid on dark paper with a rim.
    Dark,
    /// Solid without paper.
    Bare,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Lay {
    /// Side by side, with one cut between two pieces.
    Row,
    /// Each a little over the one before it.
    Pile,
    /// A word on one strip.
    Strip,
}

#[derive(Debug, Clone, Copy)]
struct Build {
    lay: Lay,
    /// The kinds of the pieces, one after the other.
    kinds: &'static [Kind],
    /// Torn by hand, and not cut with scissors.
    torn: bool,
    /// Letters from several fonts in one word.
    mixed: bool,
}

const BUILDS: [Build; 6] = [
    Build {
        lay: Lay::Row,
        kinds: &[Kind::Light, Kind::Light, Kind::Bare],
        torn: false,
        mixed: false,
    },
    Build {
        lay: Lay::Strip,
        kinds: &[Kind::Light],
        torn: true,
        mixed: false,
    },
    Build {
        lay: Lay::Row,
        kinds: &[Kind::Light, Kind::Dark],
        torn: false,
        mixed: true,
    },
    Build {
        lay: Lay::Pile,
        kinds: &[Kind::Light],
        torn: true,
        mixed: true,
    },
    Build {
        lay: Lay::Strip,
        kinds: &[Kind::Light, Kind::Dark],
        torn: false,
        mixed: true,
    },
    Build {
        lay: Lay::Pile,
        kinds: &[Kind::Light, Kind::Light, Kind::Dark],
        torn: false,
        mixed: false,
    },
];

/// A letter or a strip in its place.
struct Piece {
    /// The outline of the paper; a bare letter has none.
    paper: Shape,
    letter: Shape,
    kind: Kind,
}

impl Piece {
    /// All that the piece covers.
    fn cover(&self) -> &Shape {
        if self.kind == Kind::Bare {
            &self.letter
        } else {
            &self.paper
        }
    }

    fn mapped(&self, map: impl Fn(Point) -> Point) -> Piece {
        Piece {
            paper: mapped(&self.paper, &map),
            letter: mapped(&self.letter, &map),
            kind: self.kind,
        }
    }
}

/// A sign that hangs below the line or stands above the capitals, such as `_` or `(`, moved and if
/// need be made smaller, so that its piece of paper holds it.
fn fitted(sign: Shape) -> Shape {
    let [_, top, _, bottom] = frame(&sign);
    if top >= -1.12 * H && bottom <= 0.06 * H {
        return sign;
    }
    let k = (H / (bottom - top)).min(1.0);
    let far = (0.03 * H - bottom * k).min(0.0).max(-H - top * k);
    mapped(&sign, |p| [p[0] * k, p[1] * k + far])
}

/// The hand that cuts: what the seed and the slider settle for a whole logo.
struct Hand<'a> {
    random: Random,
    /// Its own, since the longer edges of another slider take more of them.
    tears: Random,
    build: Build,
    fonts: Vec<Letters<'a>>,
    /// How crooked it all is, from 0 to 1.
    crooked: f64,
}

impl Hand<'_> {
    /// Up to `far` to either side, more for a crooked hand.
    fn off(&mut self, far: f64) -> f64 {
        far * self.crooked * self.random.between(-1.0, 1.0)
    }

    /// A paper with these corners, its edges cut or torn.
    fn paper(&mut self, corners: &[Point]) -> Shape {
        if !self.build.torn {
            return vec![corners.to_vec()];
        }
        let mut out = Contour::new();
        for (i, &a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let out_way = mul(normal(unit(sub(b, a))), -1.0);
            let steps = (distance(a, b) / (0.085 * H)).ceil().max(2.0);
            out.push(a);
            for s in 1..steps as usize {
                let far = H * self.tears.between(-0.026, 0.026) * (0.7 + 0.5 * self.crooked);
                let at = add(a, mul(sub(b, a), s as f64 / steps));
                out.push(add(at, mul(out_way, far)));
            }
        }
        union(&vec![out])
    }

    /// The letter as large as a capital, in one of the fonts and sometimes as a small letter.
    fn letter(&mut self, sign: &Sign, before: &mut usize) -> Shape {
        let count = self.fonts.len();
        if self.build.mixed && count > 1 {
            let step = self.random.between(1.0, count as f64) as usize;
            *before = (*before + step) % count;
        }
        let small = self.random.between(0.0, 1.0) < 0.3;
        // Only those that are read as well without their neighbours.
        let small = small && "abdefghkmnqrty".contains(sign.lower().letter);
        let sign = if small { sign.lower() } else { sign.upper() };
        let shape = self.fonts[*before].letter(&sign);
        if !sign.letter.is_alphanumeric() {
            return shape;
        }
        let [_, top, _, bottom] = frame(&shape);
        let k = (H / (bottom - top)).clamp(0.6, 1.3);
        mapped(&shape, |p| {
            [p[0] * k, (p[1] - (top + bottom) / 2.0) * k - H / 2.0]
        })
    }

    /// The pieces of a line of words, from x = 0.
    fn row(&mut self, line: &str) -> Result<Vec<Piece>, LogoError> {
        let mut font = 0;
        let mut words = Vec::new();
        for word in line.split(' ') {
            let signs = read(word)?;
            let letters = signs.iter().map(|s| self.letter(s, &mut font));
            words.push(letters.collect::<Vec<Shape>>());
        }
        let mut place = self.random.between(0.0, self.build.kinds.len() as f64) as usize;
        let mut kind = |build: &Build| {
            place += 1;
            build.kinds[place % build.kinds.len()]
        };
        let build = self.build;
        let mut pieces = Vec::new();
        let mut x = 0.0;
        for word in words {
            if build.lay == Lay::Strip {
                let piece = self.strip(word, kind(&build));
                let [left, _, right, _] = frame(piece.cover());
                pieces.push(piece.mapped(|p| [p[0] - left + x, p[1]]));
                x += right - left + 1.6 * GAP;
                continue;
            }
            // The cut at the left of the next piece leans as far as the one before it.
            let mut lean = self.off(0.05 * H);
            let mut turned: Option<f64> = None;
            for letter in word {
                let letter = fitted(letter);
                let kind = kind(&build);
                let [left, _, right, _] = frame(&letter);
                let pile = build.lay == Lay::Pile;
                let pad = match kind {
                    Kind::Bare => 0.02,
                    Kind::Light if pile => 0.15,
                    Kind::Light => 0.125,
                    Kind::Dark => 0.17,
                } * H;
                let least = if kind == Kind::Bare { 0.0 } else { 0.42 * H };
                let wide = (right - left + 2.0 * pad).max(least);
                let (jump, turn) = (self.off(0.11 * H), self.off(0.095));
                if let Some(before) = turned.replace(turn).filter(|_| pile) {
                    // Two that lean against each other need more room, or one covers the
                    // letter of the other.
                    x += 0.65 * H * libm::fabs(turn - before);
                }
                let (top, bottom) = (-H - 0.125 * H, 0.125 * H);
                let next = self.off(0.05 * H);
                let (a, b) = (self.off(0.045 * H), self.off(0.045 * H));
                let corners = [
                    [x + lean, top + a],
                    [x + wide + next, top - a],
                    [x + wide - next, bottom + b],
                    [x - lean, bottom - b],
                ];
                let middle = [x + wide / 2.0, -H / 2.0];
                // A pile turns the whole piece, a row only the letter on it.
                let paper_turn = if pile { 1.35 * turn } else { 0.0 };
                let whole =
                    |p: Point| add(add(rotate(sub(p, middle), paper_turn), middle), [0.0, jump]);
                let paper = self.paper(&corners);
                let to = [middle[0] - (left + right) / 2.0, 0.0];
                let own = turn * if pile { 1.35 } else { 0.8 };
                let letter = mapped(&moved(&letter, to), |p| {
                    add(add(rotate(sub(p, middle), own), middle), [0.0, jump])
                });
                pieces.push(Piece {
                    paper: mapped(&paper, whole),
                    letter,
                    kind,
                });
                x += wide + if pile { -0.045 * H } else { GAP };
                lean = next;
            }
            x += 0.28 * H;
        }
        Ok(pieces)
    }

    /// A word on one strip.
    fn strip(&mut self, word: Vec<Shape>, kind: Kind) -> Piece {
        let room = Room {
            air: 0.11 * H,
            least: 0.055 * H,
            space: 0.0,
        };
        let jumping: Vec<Shape> = word
            .iter()
            .map(|letter| {
                let [left, _, right, _] = frame(letter);
                let middle = [(left + right) / 2.0, -H / 2.0];
                let (jump, turn) = (self.off(0.06 * H), self.off(0.1));
                mapped(letter, |p| {
                    add(add(rotate(sub(p, middle), turn), middle), [0.0, jump])
                })
            })
            .collect();
        let letter = together(row(vec![jumping], &room).iter().flatten());
        let [left, top, right, bottom] = frame(&letter);
        let (top, bottom) = (top.min(-H) - 0.12 * H, bottom.max(0.0) + 0.12 * H);
        let (left, right) = (left - 0.15 * H, right + 0.15 * H);
        let mut off = || self.off(0.07 * H);
        let corners = [
            [left + off(), top + 0.5 * off()],
            [right + off(), top + 0.5 * off()],
            [right + off(), bottom + 0.5 * off()],
            [left + off(), bottom + 0.5 * off()],
        ];
        let paper = self.paper(&corners);
        let turn = self.off(0.05) + 0.012;
        let middle = [(left + right) / 2.0, -H / 2.0];
        Piece {
            paper,
            letter,
            kind,
        }
        .mapped(|p| add(rotate(sub(p, middle), turn), middle))
    }
}

/// What is seen of the paper and of the letter of a piece, under the one that lies over it.
fn seen(piece: &Piece, over: Option<&Piece>) -> [Shape; 2] {
    let mut paper = match piece.kind {
        Kind::Light => difference(piece.paper.clone(), &piece.letter),
        Kind::Dark => difference(piece.paper.clone(), &grown(&piece.paper, -RIM)),
        Kind::Bare => Shape::new(),
    };
    let mut letter = match piece.kind {
        Kind::Light => Shape::new(),
        // It keeps clear of the rim.
        Kind::Dark => common(&piece.letter, &grown(&piece.paper, -RIM - 0.5 * GAP)),
        Kind::Bare => piece.letter.clone(),
    };
    if let Some(over) = over {
        // With a clear line around it.
        let over = grown(over.cover(), GAP);
        paper = without_slivers(&difference(paper, &over), 0.02 * H);
        letter = difference(letter, &over);
    }
    // The inside of a ring is an island of paper, and no crumb however small it is, unless most
    // of it is covered.
    let holes: Shape = piece
        .letter
        .iter()
        .filter(|c| area(c) < 0.0)
        .cloned()
        .collect();
    let inside = |part: &Shape| {
        let size: f64 = part.iter().map(|c| area(c)).sum();
        // Its corners lie on the edge of the hole.
        let [left, top, right, bottom] = frame(part);
        let middle = [(left + right) / 2.0, (top + bottom) / 2.0];
        holes
            .iter()
            .any(|hole| size > -0.5 * area(hole) && contains(std::slice::from_ref(hole), middle))
    };
    let paper = parts(&paper)
        .into_iter()
        .filter(|part| part.iter().map(|c| area(c)).sum::<f64>() >= 0.006 * H * H || inside(part))
        .flatten()
        .collect();
    [paper, without_crumbs(&letter, 0.002 * H * H, 0.0)]
}

pub(crate) fn draw(fonts: &Fonts, name: &str, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    let build = BUILDS[(seed % 6) as usize];
    let shift = (seed.wrapping_add(seed / 6) % PAPER.len() as u64) as usize;
    let count = if build.mixed { PAPER.len() } else { 1 };
    let fonts = (0..count).map(|i| Letters::of(fonts, PAPER[(shift + i) % PAPER.len()]));
    let mut hand = Hand {
        random: Random::new(seed ^ 0x7061_7065_7200),
        tears: Random::new(seed ^ 0x7465_6172_7300),
        build,
        fonts: fonts.collect::<Result<_, _>>()?,
        crooked: 0.15 + 1.45 * slider,
    };
    let mut rows = Vec::new();
    for line in broken(name, &FIT) {
        rows.push(hand.row(&line)?);
    }
    // Every line about as wide as the others.
    let wide = |row: &[Piece]| {
        let [left, _, right, _] = frame(&together(row.iter().map(Piece::cover)));
        (left, right - left)
    };
    let mean = rows.iter().map(|r| wide(r).1).product::<f64>();
    let mean = libm::pow(mean, 1.0 / rows.len() as f64);
    let mut pieces: Vec<Piece> = Vec::new();
    let mut above = Shape::new();
    for row in &rows {
        let (left, own) = wide(row);
        let k = (mean / own).clamp(0.7, 1.45);
        let aside = (mean - own * k) / 2.0 + hand.off(0.08 * H);
        let row = row.iter();
        let mut row: Vec<Piece> = row
            .map(|piece| piece.mapped(|p| [(p[0] - left) * k + aside, p[1] * k]))
            .collect();
        let cover = together(row.iter().map(Piece::cover));
        let far = if above.is_empty() {
            0.0
        } else {
            below(&above, &cover, GAP)
        };
        for piece in &mut row {
            *piece = piece.mapped(|p| [p[0], p[1] + far]);
        }
        above.extend(moved(&cover, [0.0, far]));
        pieces.extend(row);
    }

    let mut papers = [Shape::new(), Shape::new()];
    let mut letters = Shape::new();
    for (i, piece) in pieces.iter().enumerate() {
        let over = pieces.get(i + 1).filter(|_| build.lay == Lay::Pile);
        let [paper, letter] = seen(piece, over);
        papers[i % 2].extend(paper);
        letters.extend(letter);
    }
    let [first, second] = papers;
    Ok(finish(vec![
        (Role::Paper, first),
        (Role::Paper, second),
        (Role::Letter, letters),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sign on a plain piece of paper, as `Hand::row` lays it, `k` as large.
    fn piece(letters: &Letters, sign: &Sign, kind: Kind, k: f64) -> Piece {
        let letter = fitted(letters.letter(sign));
        let [left, top, right, bottom] = frame(&letter);
        // A letter with an accent is made as high as a capital.
        let (high, middle) = (bottom - top, (top + bottom) / 2.0);
        let k = if sign.letter.is_alphanumeric() {
            k * (H / high).clamp(0.6, 1.3)
        } else {
            k
        };
        let letter = mapped(&letter, |p| [p[0] * k, (p[1] - middle) * k]);
        let (wide, high) = ((right - left) * k, high * k + 0.4 * H);
        let [x, y] = [left * k - 0.2 * H, high / 2.0];
        let end = x + wide + 0.4 * H;
        Piece {
            paper: vec![vec![[x, -y], [end, -y], [end, y], [x, y]]],
            letter,
            kind,
        }
    }

    #[test]
    fn the_holes_of_letters_stay_open() {
        let fonts = Fonts::built_in();
        for font in PAPER {
            let letters = Letters::of(&fonts, font).unwrap();
            for sign in read("ÅŮåůÄÖØøÆæŒœßÞþÐðABDOPQRabdegopq0689&%#").unwrap() {
                // A long line is made smaller, down to 0.7.
                for k in [0.7, 1.0, 1.45] {
                    for kind in [Kind::Light, Kind::Dark] {
                        let piece = piece(&letters, &sign, kind, k);
                        let holes = piece.letter.iter().filter(|c| area(c) < 0.0).count();
                        let [paper, letter] = seen(&piece, None);
                        let logo = finish(vec![(Role::Paper, paper), (Role::Letter, letter)]);
                        let left = if kind == Kind::Light {
                            // Every hole is an island in the sheet.
                            parts(&logo.layers[0].shape).len() - 1
                        } else {
                            let ink = &logo.layers[1].shape;
                            ink.iter().filter(|c| area(c) < 0.0).count()
                        };
                        let what = format!("{} in {font:?}, {kind:?}, {k}", sign.letter);
                        assert_eq!(left, holes, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_paper_holds_its_sign() {
        let fonts = Fonts::built_in();
        for seed in 0..36 {
            let build = BUILDS[seed % 6];
            let mut hand = Hand {
                random: Random::new(seed as u64),
                tears: Random::new(seed as u64),
                build,
                fonts: PAPER.map(|font| Letters::of(&fonts, font).unwrap()).into(),
                crooked: 0.15 + 0.0725 * (seed % 11) as f64,
            };
            // Another first font for each.
            hand.fonts.rotate_left(seed / 6 % 3);
            for name in ["___", "a_b", "(a)", "a,b;", "$/\\*"] {
                for piece in hand.row(name).unwrap() {
                    if piece.kind != Kind::Bare {
                        let out = difference(piece.letter.clone(), &piece.paper);
                        let out: f64 = out.iter().map(|c| area(c)).sum();
                        assert!(out < 1.0, "{name}, seed {seed}: {out} hangs over the edge");
                    }
                }
            }
        }
    }
}
