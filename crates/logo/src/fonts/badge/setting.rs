//! The type of Badge: lines of capitals in an open font, set apart, and letters around a ring.

use std::f64::consts::PI;

use crate::LogoError;
use crate::geom::{Point, add, rotate};
use crate::shape::Shape;

use super::super::cast::{grown, mapped, moved};
use super::super::face::{Font, Fonts, Letters, read};
use super::super::spacing::{Room, row};
use super::super::{H, frame, together};

/// A font at one weight and one spacing.
pub(super) struct Setter<'a> {
    letters: Letters<'a>,
    /// How far each letter is made heavier, of its height.
    weight: f64,
    /// The room between two letters, of their height.
    track: f64,
}

impl<'a> Setter<'a> {
    pub(super) fn new(
        fonts: &'a Fonts,
        font: Font,
        weight: f64,
        track: f64,
    ) -> Result<Setter<'a>, LogoError> {
        Ok(Setter {
            letters: Letters::of(fonts, font)?,
            weight,
            track,
        })
    }

    /// The capitals of each word, standing on y = 0.
    fn words(&self, text: &str) -> Result<Vec<Vec<Shape>>, LogoError> {
        text.split_whitespace()
            .map(|word| {
                let signs = read(word)?;
                Ok(signs
                    .iter()
                    .map(|sign| {
                        let letter = self.letters.letter(&sign.upper());
                        match self.weight {
                            w if w > 0.0 => grown(&letter, w * H),
                            _ => letter,
                        }
                    })
                    .collect())
            })
            .collect()
    }

    /// A line of text with its capitals `size` of [`H`] high, centred on x = 0, with the line
    /// below the letters at y = 0.
    pub(super) fn line(&self, text: &str, size: f64) -> Result<Shape, LogoError> {
        let room = Room {
            air: (self.track + 0.06) * H,
            least: (self.track.min(0.25) + 0.05) * H,
            space: (self.track + 0.3) * H,
        };
        let rows = row(self.words(text)?, &room);
        let line = together(rows.iter().flatten());
        let [left, _, right, _] = frame(&line);
        let middle = (left + right) / 2.0;
        Ok(mapped(&line, |[x, y]| [(x - middle) * size, y * size]))
    }

    /// The letters of `text`, each centred on x = 0 with the middle of a capital at y = 0, with
    /// the room it takes along a line. A space is a room without a letter.
    fn singly(&self, text: &str) -> Result<Vec<(Shape, f64)>, LogoError> {
        let mut out = Vec::new();
        for (i, word) in self.words(text)?.into_iter().enumerate() {
            if i > 0 {
                out.push((Shape::new(), (0.35 + self.track) * H));
            }
            for letter in word {
                let [left, _, right, _] = frame(&letter);
                let middle = (left + right) / 2.0;
                let letter = moved(&letter, [-middle, H / 2.0]);
                out.push((letter, right - left + (self.track + 0.08) * H));
            }
        }
        Ok(out)
    }

    /// How long `text` is around a ring.
    pub(super) fn length(&self, text: &str) -> Result<f64, LogoError> {
        Ok(self.singly(text)?.iter().map(|l| l.1).sum())
    }

    /// `text` around a circle of `radius` through the middle of its letters, over the middle of
    /// the upper half, or with `under` of the lower one. Both read from the left.
    pub(super) fn around(&self, text: &str, radius: f64, under: bool) -> Result<Shape, LogoError> {
        let letters = self.singly(text)?;
        let total: f64 = letters.iter().map(|l| l.1).sum();
        let way = if under { -1.0 } else { 1.0 };
        let middle = if under { PI / 2.0 } else { -PI / 2.0 };
        let mut angle = middle - way * total / 2.0 / radius;
        let mut out = Shape::new();
        for (letter, room) in letters {
            let at = angle + way * room / 2.0 / radius;
            angle += way * room / radius;
            let turn = at + way * PI / 2.0;
            let spot: Point = rotate([radius, 0.0], at);
            out.extend(mapped(&letter, |p| add(rotate(p, turn), spot)));
        }
        Ok(out)
    }
}
