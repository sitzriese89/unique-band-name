//! Draws a logo for a band name by rules: no font, no model, no IO (ADR-56).
//!
//! [`draw`] takes a name, a [`Style`], a seed and a slider from readable (0) to extreme (1) and
//! gives a [`Logo`]: outlines in layers, and an SVG of them. The same input gives the same logo,
//! byte for byte, natively and as WebAssembly: the random numbers are the crate's own, sines and
//! roots come from `libm`, and polygons are joined with integer arithmetic.

mod brush;
mod curve;
mod geom;
mod groove;
mod letters;
mod lines;
mod metal;
mod path;
mod random;
mod shape;
mod svg;

pub use geom::Point;
pub use shape::{Contour, Shape};

/// The longest name that is drawn, in characters. The site accepts as many.
pub const MAX_NAME_CHARS: usize = 100;

/// The height of a capital letter in the units of a logo. The SVG is rounded to whole units.
const LETTER_HEIGHT: f64 = 500.0;

/// A way of drawing a name.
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
    /// Root: the feet of the letters knit into one root under the word.
    DeepRoots,
    /// Root: every foot stands on the roots of a tree, with its boughs above.
    Tree,
    /// Root: the same roots, with only short bare points above.
    TreeRoots,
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
        Style::DeepRoots,
        Style::Tree,
        Style::TreeRoots,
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
            Style::DeepRoots => "deep-roots",
            Style::Tree => "tree",
            Style::TreeRoots => "tree-roots",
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
            Style::DeepRoots => "Deep roots",
            Style::Tree => "Tree",
            Style::TreeRoots => "Tree roots",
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
}

impl std::fmt::Display for LogoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogoError::EmptyName => f.write_str("there is no name to draw"),
            LogoError::NameTooLong => {
                write!(f, "the name is longer than {MAX_NAME_CHARS} characters")
            }
            LogoError::MissingLetter(c) => write!(f, "this style has no letter for '{c}'"),
        }
    }
}

impl std::error::Error for LogoError {}

/// Draws `name`. A slider outside 0 to 1 counts as its nearer end.
pub fn draw(name: &str, style: Style, seed: u64, slider: f64) -> Result<Logo, LogoError> {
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
        Style::DeepRoots => metal::draw(&metal::DEEP_ROOTS, name, seed, slider),
        Style::Tree => metal::draw(&metal::TREE, name, seed, slider),
        Style::TreeRoots => metal::draw(&metal::TREE_ROOTS, name, seed, slider),
    }
}
