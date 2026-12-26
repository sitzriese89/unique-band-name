//! The SVG of a logo. Every number is a whole unit (no decimals), and the path data is relative
//! and short. The one for the page has nothing of the name in it; the one for a file has a title,
//! a description, a size and colours.

use std::fmt::Write;

use crate::colours::Ink;
use crate::curve::{Piece, fit};
use crate::geom::Point;
use crate::{LETTER_HEIGHT, Layer, Logo};

pub(crate) fn write(logo: &Logo) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" fill=\"currentColor\">",
        whole(logo.width),
        whole(logo.height)
    );
    for layer in &logo.layers {
        let _ = write!(svg, "<path d=\"{}\"/>", data(layer));
    }
    svg.push_str("</svg>");
    svg
}

/// Files of one logo that differ in their colours only: the outlines are fitted once.
pub(crate) fn files<const N: usize>(
    logo: &Logo,
    inks: [Ink; N],
    title: &str,
    description: &str,
) -> [String; N] {
    let paths: Vec<String> = logo.layers.iter().map(data).collect();
    let (width, height) = (whole(logo.width), whole(logo.height));
    let head = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\"><title>{}</title><desc>{}</desc>",
        escaped(title),
        escaped(description)
    );
    inks.map(|ink| {
        let mut svg = head.clone();
        let fills = ink.fills(logo.layers.iter().map(|l| l.role));
        for (path, [r, g, b]) in paths.iter().zip(fills) {
            let _ = write!(svg, "<path fill=\"#{r:02x}{g:02x}{b:02x}\" d=\"{path}\"/>");
        }
        svg.push_str("</svg>");
        svg
    })
}

/// Text for between two tags, on one line. What XML has no place for, not even escaped, is left
/// out.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
    {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

/// The outlines of a layer as path data.
fn data(layer: &Layer) -> String {
    let mut data = Data::default();
    for contour in &layer.shape {
        if let Some((start, pieces)) = fit(contour, LETTER_HEIGHT) {
            data.contour(start, &pieces);
        }
    }
    data.text
}

fn whole(v: f64) -> i64 {
    v.round() as i64
}

#[derive(Default)]
struct Data {
    text: String,
    at: [i64; 2],
    command: char,
}

impl Data {
    fn put(&mut self, command: char, numbers: &[i64]) {
        let mut first = command != self.command;
        if first {
            self.text.push(command);
            self.command = command;
        }
        for &v in numbers {
            if v >= 0 && !first {
                self.text.push(' ');
            }
            first = false;
            let _ = write!(self.text, "{v}");
        }
    }

    fn contour(&mut self, start: Point, pieces: &[Piece]) {
        let first = start.map(whole);
        self.command = ' ';
        self.put('M', &first);
        self.at = first;
        for piece in pieces {
            let from = self.at;
            let relative = |p: Point| [whole(p[0]) - from[0], whole(p[1]) - from[1]];
            match *piece {
                Piece::Line(end) => {
                    let [x, y] = relative(end);
                    match (x, y) {
                        (0, 0) => {}
                        (x, 0) => self.put('h', &[x]),
                        (0, y) => self.put('v', &[y]),
                        _ => self.put('l', &[x, y]),
                    }
                    self.at = end.map(whole);
                }
                Piece::Curve(a, b, end) => {
                    let (a, b, c) = (relative(a), relative(b), relative(end));
                    self.put('c', &[a[0], a[1], b[0], b[1], c[0], c[1]]);
                    self.at = end.map(whole);
                }
            }
        }
        self.text.push('z');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_whole_relative_and_without_needless_spaces() {
        let mut data = Data::default();
        data.contour(
            [1.4, 2.6],
            &[
                Piece::Line([11.4, 2.6]),
                Piece::Line([1.4, -7.4]),
                Piece::Line([1.4, 2.6]),
            ],
        );
        assert_eq!(data.text, "M1 3h10l-10-10v10z");
    }
}
