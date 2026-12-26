//! The name as letters in their places: lines of words, letters of the same width left and
//! right of the middle, the outer letters larger, small words small and plain.

use crate::LogoError;
use crate::geom::Point;
use crate::letters::{Letter, spell};
use crate::lines::{is_small, lines};

use super::H;
use super::glyphs::{Glyph, glyph};
use super::look::{Build, Look, Net};
use super::pen::{lerp, smooth};

/// The space between two words, and the space and width of the letters of a small word.
const SPACE: f64 = 0.6;
const LITTLE: f64 = 0.36;

/// A letter in its place. The middle of the logo is at x = 0.
#[derive(Debug, Clone)]
pub(crate) struct Slot {
    pub letter: Letter,
    pub glyph: Glyph,
    pub left: f64,
    pub width: f64,
    pub row: usize,
    /// The first or last letter of a line of large letters, which frame the word.
    pub first: bool,
    pub last: bool,
    pub small: bool,
    /// Turned over, so that it mirrors its partner.
    pub flip: bool,
}

impl Slot {
    pub(crate) fn middle(&self) -> f64 {
        self.left + self.width / 2.0
    }

    /// Whether nothing grows from it: a letter of a small word, or a sign.
    pub(crate) fn plain(&self) -> bool {
        self.small || !self.letter.base.is_alphanumeric()
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    pub top: f64,
    pub bottom: f64,
    pub small: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Page {
    pub slots: Vec<Slot>,
    pub rows: Vec<Row>,
    /// Half the width of the lines.
    pub half: f64,
}

/// A word, and whether it is drawn small.
type Word<'a> = (&'a str, bool);

/// The lines of words. Small words stay small beside the large ones; two or more of them at the
/// start of a line get a line of their own.
fn rows(text: &[String]) -> Vec<Vec<Word<'_>>> {
    let any_big = text.iter().flat_map(|l| l.split(' ')).any(|w| !is_small(w));
    let mut out = Vec::new();
    for line in text {
        let mut words: Vec<Word> = line
            .split(' ')
            .map(|w| (w, any_big && is_small(w)))
            .collect();
        let before = words.iter().take_while(|w| w.1).count();
        if before >= 2 && words.len() > before {
            let rest = words.split_off(before);
            out.push(words);
            out.push(rest);
        } else {
            out.push(words);
        }
    }
    out
}

/// One letter or a space of a line, with its width in letter widths.
struct Item {
    letter: Option<(Letter, Glyph)>,
    width: f64,
    /// Of the width, what the letter itself takes; the rest is its space.
    own: f64,
    small: bool,
}

fn items(words: &[Word], look: &Look, gap: f64) -> Result<Vec<Item>, LogoError> {
    let all_small = words.iter().all(|w| w.1);
    let mut line: Vec<Item> = Vec::new();
    for (i, &(word, small)) in words.iter().enumerate() {
        if i > 0 {
            line.push(Item {
                letter: None,
                width: if all_small { 0.6 } else { SPACE },
                own: 0.0,
                small: all_small,
            });
        }
        for letter in spell(word).map_err(LogoError::MissingLetter)? {
            let glyph =
                glyph(look.set, letter.base).ok_or(LogoError::MissingLetter(letter.base))?;
            // Heavy digits that overlap read as other signs.
            let gap = if look.parting > 0.0 && letter.base.is_ascii_digit() {
                gap.max(0.1)
            } else {
                gap
            };
            line.push(Item {
                width: glyph.width + gap,
                own: glyph.width / (glyph.width + gap),
                letter: Some((letter, glyph)),
                small,
            });
        }
    }
    Ok(line)
}

/// Partners left and right of the middle get the same width, so that the outline answers
/// itself. Narrow letters such as the I stay nearly as they are.
fn pair_widths(line: &mut [Item]) {
    let widths: Vec<f64> = line.iter().map(|item| item.width).collect();
    let n = line.len();
    for i in 0..n {
        let j = n - 1 - i;
        if line[i].letter.is_some() && line[j].letter.is_some() && line[i].small == line[j].small {
            let narrow = widths[i].min(widths[j]) < 0.6;
            let part = if narrow { 0.2 } else { 1.0 };
            line[i].width = lerp(widths[i], (widths[i] + widths[j]) / 2.0, part);
        }
    }
}

/// Places the letters of `name` at the setting `x` of the slider.
pub(crate) fn place(name: &str, look: &Look, x: f64) -> Result<Page, LogoError> {
    let text = lines(name, &look.fit);
    let rows = rows(&text);
    // A letter by itself is drawn plain, not as the frame of a word.
    let alone = name.chars().count() == 1;
    let frame = smooth(x, 0.05, 0.4);
    // Letters touch at every setting, and overlap from the middle on.
    let gap = lerp(0.0, look.gap, smooth(x, 0.0, 0.5));
    let mut lines = Vec::new();
    for words in &rows {
        let mut line = items(words, look, gap)?;
        let all_small = words.iter().all(|w| w.1);
        pair_widths(&mut line);
        if let (false, Some(end)) = (all_small, line.len().checked_sub(1)) {
            line[0].width *= lerp(1.0, look.rim_wide, frame);
            if end > 0 {
                line[end].width *= lerp(1.0, look.rim_wide, frame);
            }
        }
        if !all_small {
            line.iter_mut()
                .filter(|item| item.small)
                .for_each(|item| item.width *= LITTLE);
        }
        lines.push((line, all_small));
    }
    // All large lines get one width: half by their height, half by stretching.
    let large = lines.iter().filter(|l| !l.1).count();
    let stacked = [1.0, 1.0, 1.2, 1.25][large.min(3)];
    let natural: Vec<f64> = lines
        .iter()
        .map(|(line, _)| line.iter().map(|i| i.width).sum::<f64>() * look.aspect * stacked)
        .collect();
    let mean = lines
        .iter()
        .zip(&natural)
        .filter(|(line, _)| !line.1)
        .map(|(_, n)| n)
        .sum::<f64>()
        / large.max(1) as f64;
    let count = lines.len();
    let marked: Vec<bool> = lines
        .iter()
        .map(|(line, _)| {
            line.iter()
                .filter_map(|item| item.letter.as_ref())
                .any(|(letter, _)| letter.marks.iter().any(|m| !m.below))
        })
        .collect();
    let mut page = Page {
        slots: Vec::new(),
        rows: Vec::new(),
        half: mean * H / 2.0,
    };
    let mut y = 0.0;
    for (row, ((line, all_small), natural)) in lines.into_iter().zip(natural).enumerate() {
        let (height, wide) = if all_small {
            (0.30 * H, (natural * 0.30 * H * 1.15).min(mean * H))
        } else {
            let height = H * libm::pow(mean / natural, 0.55).clamp(0.72, 1.3);
            (height, mean * H)
        };
        let sum: f64 = line.iter().map(|i| i.width).sum();
        let mut left = -wide / 2.0;
        let n = line.len();
        for (i, item) in line.into_iter().enumerate() {
            let width = item.width / sum * wide;
            if let Some((letter, mut glyph)) = item.letter {
                let framing = !item.small && !alone && letter.base.is_alphanumeric();
                let first = i == 0 && framing;
                let last = i + 1 == n && framing;
                glyph.strokes.retain(|s| match s.only {
                    Some('[') => first,
                    Some(_) => last,
                    None => true,
                });
                let own = item.own;
                let middle = left + width / 2.0;
                page.slots.push(Slot {
                    flip: glyph.flips && middle > 0.02 * H,
                    letter,
                    glyph,
                    left: middle - width * own / 2.0,
                    width: width * own,
                    row,
                    first,
                    last,
                    small: item.small,
                });
            }
            left += width;
        }
        page.rows.push(Row {
            top: y,
            bottom: y + height,
            small: all_small,
        });
        if row + 1 < count {
            y += height + H * lerp(0.16, 0.09, smooth(x, 0.0, 0.5));
            // The marks over the next line need their room between roots and boughs.
            if look.net != Net::None && marked[row + 1] {
                y += 0.24 * H;
            }
        }
    }
    Ok(page)
}

impl Page {
    /// Where the point `p` of the box of a letter is in the logo: the cap line and the base
    /// line are bent, and the outer letters rise to the outside. A `level` stroke, such as a
    /// bar, can rise towards the middle of the word.
    pub(crate) fn warp(
        &self,
        slot: &Slot,
        p: Point,
        (look, build): (&Look, &Build),
        x: f64,
        level: bool,
    ) -> Point {
        let frame = smooth(x, 0.05, 0.4);
        let shape = smooth(x, 0.0, 0.45);
        let px = if slot.flip { 1.0 - p[0] } else { p[0] };
        let at = slot.left + slot.width * px;
        let row = &self.rows[slot.row];
        let (mut top, mut bottom) = (row.top, row.bottom);
        let h = bottom - top;
        if slot.small && !row.small {
            // A small word beside a large one stands in the middle of the line.
            (top, bottom) = (top + 0.31 * h, bottom - 0.31 * h);
        } else if !row.small {
            let u = (at / self.half.max(H)).abs().min(1.15);
            let bow = |v: f64| v * (u * u - 0.4);
            if slot.row == 0 {
                top -= ((look.top)(u) + bow(build.bow[0])) * shape * H;
            }
            if slot.row + 1 == self.rows.len() {
                bottom += ((look.bottom)(u) + bow(build.bow[1])) * shape * H;
            }
            if slot.first || slot.last {
                // Higher to the outside, so that the letter opens like a horn.
                let out = if slot.first { 1.0 - px } else { px };
                let k = (0.35 + 0.65 * out) * frame * H;
                if slot.row == 0 {
                    top -= (look.rim[0] + build.rim[0]).max(0.0) * k;
                }
                if slot.row + 1 == self.rows.len() {
                    bottom += (look.rim[1] + build.rim[1]).max(0.0) * k;
                }
            }
        }
        let mut y = lerp(top, bottom, p[1]);
        if level && !slot.small {
            let side = if at < 0.0 { -1.0 } else { 1.0 };
            let near = (at / self.half.max(H)).abs().min(0.35) / 0.35;
            y += look.slash * h * (px - 0.5) * side * near;
        }
        [at, y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metal::look::BAT_WING;

    #[test]
    fn partners_left_and_right_get_the_same_width() {
        for name in ["MORRA", "GESISHEL", "DEADGROUND", "OMEN"] {
            for x in [0.0, 0.5, 1.0] {
                let page = place(name, &BAT_WING, x).unwrap();
                // The width a letter takes with the space after it.
                let gap = lerp(0.0, BAT_WING.gap, smooth(x, 0.0, 0.5));
                let taken: Vec<f64> = page
                    .slots
                    .iter()
                    .map(|s| s.width * (s.glyph.width + gap) / s.glyph.width)
                    .collect();
                let n = taken.len();
                for i in 0..n {
                    let (a, b) = (&page.slots[i], &page.slots[n - 1 - i]);
                    let narrow = a.glyph.width.min(b.glyph.width) + gap < 0.6;
                    if !narrow {
                        assert!((taken[i] - taken[n - 1 - i]).abs() < 1e-6, "{name} {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn small_words_are_small_and_two_of_them_get_a_line() {
        let page = place("No Rest for the Living", &BAT_WING, 0.5).unwrap();
        let small: Vec<bool> = page.rows.iter().map(|r| r.small).collect();
        assert_eq!(small, [false, true, false]);
        assert!(
            page.slots
                .iter()
                .filter(|s| s.small)
                .all(|s| !s.first && !s.last)
        );
    }
}
