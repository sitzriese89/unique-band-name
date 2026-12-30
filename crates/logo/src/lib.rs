//! Draws a logo for a band name by rules: no model, no IO (ADR-56). Most styles have letters of
//! their own; a few start from open fonts (ADR-59).
//!
//! [`draw`] takes a name, a [`Style`], a seed and a slider from readable (0) to extreme (1) and
//! gives a [`Logo`]: outlines in layers, and an SVG of them. The same input gives the same logo,
//! byte for byte, natively and as WebAssembly: the random numbers are the crate's own, sines and
//! roots come from `libm`, and polygons are joined with integer arithmetic.

mod brush;
mod colours;
mod curve;
mod cut;
mod fonts;
mod geom;
mod groove;
mod letters;
mod lines;
mod mark;
mod metal;
mod path;
mod print;
mod random;
mod shape;
#[cfg(test)]
mod signs;
mod svg;

pub use colours::{Colour, Ink};
pub use fonts::{Emblem, Font, Fonts, emblems_in, initials};
pub use geom::Point;
pub use mark::{draw_mark_with, mark_letter};
pub use shape::{Contour, Shape};

/// The longest name that is drawn, in characters. The site accepts as many.
pub const MAX_NAME_CHARS: usize = 100;

/// The height of a capital letter in the units of a logo. The SVG is rounded to whole units.
const LETTER_HEIGHT: f64 = 500.0;

/// A way of drawing a name. What no style may draw is in CONTRIBUTING.md ("Signs that are never
/// drawn", ADR-61).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Round letters of parallel lines, with a long last line under the word.
    Groove,
    /// Black metal: outer letters that rise like horns, and thin skin between the blades.
    BatWing,
    /// Black metal: strokes split like broken wood, and long blades under the word.
    Splinter,
    /// Black metal: tall narrow letters that run down into one point.
    Spearhead,
    /// Death metal: swollen letters pressed together, with drops from their feet.
    Rot,
    /// Death metal: letters of straight knives.
    Shards,
    /// Death metal: heavy letters, torn ends and a claw under the word.
    Claw,
    /// Root: every foot stands on the roots of a tree, with its boughs above.
    Tree,
    /// Root: the same roots, with only short bare points above.
    TreeRoots,
    /// Metalcore: tall narrow letters cut like knife edges, with a break in the name.
    Cut,
    /// A poster: lines of one width, bent as one block, with a solid shadow.
    Stack,
    /// A rising line of joined letters with a drawn tail and a shadow.
    Script,
    /// Letters cut out of pieces of paper.
    Paper,
    /// Fat letters that lie over each other, with a shadow and a shine.
    Bubble,
    /// An emblem of a thing in the name, or a monogram of its initials, with type in one colour.
    Badge,
}

impl Style {
    /// Every style, in the order a chooser shows them.
    pub const ALL: &[Style] = &[
        Style::Groove,
        Style::BatWing,
        Style::Splinter,
        Style::Spearhead,
        Style::Rot,
        Style::Shards,
        Style::Claw,
        Style::Tree,
        Style::TreeRoots,
        Style::Cut,
        Style::Stack,
        Style::Script,
        Style::Paper,
        Style::Bubble,
        Style::Badge,
    ];

    /// The name of the style in URLs and calls. It never changes once published.
    pub fn id(self) -> &'static str {
        match self {
            Style::Groove => "groove",
            Style::BatWing => "bat-wing",
            Style::Splinter => "splinter",
            Style::Spearhead => "spearhead",
            Style::Rot => "rot",
            Style::Shards => "shards",
            Style::Claw => "claw",
            Style::Tree => "tree",
            Style::TreeRoots => "tree-roots",
            Style::Cut => "cut",
            Style::Stack => "stack",
            Style::Script => "script",
            Style::Paper => "paper",
            Style::Bubble => "bubble",
            Style::Badge => "badge",
        }
    }

    /// The English name a person reads.
    pub fn name(self) -> &'static str {
        match self {
            Style::Groove => "Groove",
            Style::BatWing => "Bat wing",
            Style::Splinter => "Splinter",
            Style::Spearhead => "Spearhead",
            Style::Rot => "Rot",
            Style::Shards => "Shards",
            Style::Claw => "Claw",
            Style::Tree => "Tree",
            Style::TreeRoots => "Tree roots",
            Style::Cut => "Cut",
            Style::Stack => "Stack",
            Style::Script => "Script",
            Style::Paper => "Paper",
            Style::Bubble => "Bubble",
            Style::Badge => "Badge",
        }
    }

    /// Whether its letters run out into blades, thorns, torn ends or roots, as in logos of black
    /// and death metal. Shards is one of them: its letters are knives. Cut is one too: its stems
    /// run down into long points and its free ends are cut like knife edges. A number that is
    /// harmless in a round letter and a code of neo-Nazis in this look (88, 18) is not drawn in
    /// such a style (ADR-61); the caller sees to that, since this crate knows no words. A new
    /// style has to say here what it is.
    pub fn is_sharp(self) -> bool {
        match self {
            Style::BatWing
            | Style::Splinter
            | Style::Spearhead
            | Style::Rot
            | Style::Shards
            | Style::Claw
            | Style::Tree
            | Style::TreeRoots
            | Style::Cut => true,
            Style::Groove
            | Style::Stack
            | Style::Script
            | Style::Paper
            | Style::Bubble
            | Style::Badge => false,
        }
    }
}

/// What the lines of a layer are, so that colours can be given to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The outer lines and the marks of the letters.
    Letter,
    /// Lines inside the letters; several layers of them, outside first.
    Line,
    /// The solid shadow behind the letters.
    Shadow,
    /// Pieces of paper with a letter cut out of each; several layers of them, for papers of
    /// several colours.
    Paper,
}

/// Filled contours of one role, under the non-zero rule, in the units of the logo.
#[derive(Debug, Clone)]
pub struct Layer {
    pub role: Role,
    pub shape: Shape,
}

/// A drawn name: `width` by `height` units, y down.
#[derive(Debug, Clone)]
pub struct Logo {
    pub width: f64,
    pub height: f64,
    pub layers: Vec<Layer>,
}

impl Logo {
    /// The logo as an SVG in one colour, `currentColor`, without a background: one path for
    /// each layer, with the points rounded to whole units (no decimals).
    pub fn svg(&self) -> String {
        svg::write(self)
    }

    /// The logo as SVG files to keep, one for each of `inks`: with a size, a title and a
    /// description, both escaped, and otherwise only the shapes of [`svg`](Self::svg).
    pub fn files<const N: usize>(
        &self,
        inks: [Ink; N],
        title: &str,
        description: &str,
    ) -> [String; N] {
        svg::files(self, inks, title, description)
    }

    /// Whether a line of the logo is thinner than 0.3 mm on a print 30 cm wide, where it may
    /// break or vanish. A line that runs out into a point does not count: a point only gets a
    /// little shorter.
    pub fn has_thin_lines(&self) -> bool {
        print::has_thin_lines(self)
    }
}

/// Why a name can't be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoError {
    /// The name has no characters, or only spaces.
    EmptyName,
    /// The name has more than [`MAX_NAME_CHARS`] characters.
    NameTooLong,
    /// The style has no letter for this character of the name.
    MissingLetter(char),
    /// [`Fonts`] lacks the font this logo is drawn with.
    MissingFont(Font),
}

impl std::fmt::Display for LogoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogoError::EmptyName => f.write_str("there is no name to draw"),
            LogoError::NameTooLong => {
                write!(f, "the name is longer than {MAX_NAME_CHARS} characters")
            }
            LogoError::MissingLetter(c) => write!(f, "this style has no letter for '{c}'"),
            LogoError::MissingFont(font) => write!(f, "the font {} is not loaded", font.id()),
        }
    }
}

impl std::error::Error for LogoError {}

/// Draws `name`. A slider outside 0 to 1 counts as its nearer end.
pub fn draw(name: &str, style: Style, seed: u64, slider: f64) -> Result<Logo, LogoError> {
    draw_with(&Fonts::built_in(), name, style, seed, slider)
}

/// As [`draw`], with only the fonts of `fonts`: the error names the one that is missing. A
/// program that calls only this does not contain the fonts.
pub fn draw_with(
    fonts: &Fonts,
    name: &str,
    style: Style,
    seed: u64,
    slider: f64,
) -> Result<Logo, LogoError> {
    draw_allowed_with(fonts, name, style, seed, slider, Allowed::default())
}

/// What a style may draw besides the name, when the caller allows it. This crate knows no words,
/// so whoever draws has to ask `ubn-core`; without an answer nothing of it is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Allowed {
    /// A monogram of the [`initials`] of the name, in Badge: allowed when
    /// `ubn_core::refused_initials` finds no code of the far right in them (ADR-63).
    pub monogram: bool,
}

/// As [`draw_with`], with what the caller allows.
pub fn draw_allowed_with(
    fonts: &Fonts,
    name: &str,
    style: Style,
    seed: u64,
    slider: f64,
    allowed: Allowed,
) -> Result<Logo, LogoError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LogoError::EmptyName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(LogoError::NameTooLong);
    }
    // `max` and `min` give 0 for NaN, where `clamp` keeps it.
    #[allow(clippy::manual_clamp)]
    let slider = slider.max(0.0).min(1.0);
    match style {
        Style::Groove => groove::draw(name, seed, slider),
        Style::BatWing => metal::draw(&metal::BAT_WING, name, seed, slider),
        Style::Splinter => metal::draw(&metal::SPLINTER, name, seed, slider),
        Style::Spearhead => metal::draw(&metal::SPEARHEAD, name, seed, slider),
        Style::Rot => metal::draw(&metal::ROT, name, seed, slider),
        Style::Shards => metal::draw(&metal::SHARDS, name, seed, slider),
        Style::Claw => metal::draw(&metal::CLAW, name, seed, slider),
        Style::Tree => metal::draw(&metal::TREE, name, seed, slider),
        Style::TreeRoots => metal::draw(&metal::TREE_ROOTS, name, seed, slider),
        Style::Cut => cut::draw(name, seed, slider),
        Style::Stack => fonts::stack(fonts, name, seed, slider),
        Style::Script => fonts::script(fonts, name, seed, slider),
        Style::Paper => fonts::paper(fonts, name, seed, slider),
        Style::Bubble => fonts::bubble(fonts, name, seed, slider),
        Style::Badge => fonts::badge(fonts, name, seed, slider, allowed.monogram),
    }
}
