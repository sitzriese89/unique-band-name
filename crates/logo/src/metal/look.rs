//! One block of settings for each metal look: everything that makes one differ from another.
//!
//! A look has six builds, which the seed goes through in turn: six seeds in a row are six
//! silhouettes of one hand.

use super::glyphs::Set;

/// How far a blade goes, in letter heights, along one edge of the word.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comb {
    /// By the distance from the middle of the word (0) to its rim (1).
    pub reach: fn(f64) -> f64,
    /// Which blades are long, from the rim inwards, of the reach; the seed turns it.
    pub beat: &'static [f64],
}

/// The silhouette and the growth of one of the six ideas of a look.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Build {
    /// How far the cap line and the base line are pushed out, by the distance from the middle
    /// (0) to the rim (1), in letter heights.
    pub top: fn(f64) -> f64,
    pub bottom: fn(f64) -> f64,
    /// How much higher the first and last letter are, up and down.
    pub rim: [f64; 2],
    pub up: Comb,
    pub down: Comb,
    /// Blades bend outwards (inwards below 0) by this much of their length.
    pub lean: f64,
    /// The length of the horns of the first and last letter.
    pub horns: f64,
    /// Long blades from the outer letters in under and over the word: how far past its edge, or
    /// 0 for none.
    pub under: f64,
    pub over: f64,
    /// Thin skin hung between the blades below. None above: there it read as letters.
    pub skin: bool,
    /// The length of the point that the strokes near the middle run down into, or 0 for none.
    pub spear: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Look {
    pub set: Set,
    /// The width of a main stroke, in letter heights.
    pub weight: f64,
    /// The width of a plain letter against its height.
    pub aspect: f64,
    /// The space between letters where they are joined, in letter widths; below 0 they overlap.
    pub gap: f64,
    /// The length over which a stroke runs into its point, and how full the point is.
    pub taper: f64,
    pub belly: f64,
    /// How much wider the first and last letter are.
    pub rim_wide: f64,
    /// How far splinters stand off the ends of the strokes, or 0 for whole strokes.
    pub fray: f64,
    /// Small thorns on the long blades, from the middle of the slider on.
    pub barbs: f64,
    /// So many pairs of blades cross behind the letters at the far end of the slider.
    pub weave: usize,
    pub builds: [Build; 6],
}

const fn comb(reach: fn(f64) -> f64, beat: &'static [f64]) -> Comb {
    Comb { reach, beat }
}

const PLAIN: Build = Build {
    top: |_| 0.0,
    bottom: |_| 0.0,
    rim: [0.24, 0.12],
    up: comb(|_| 0.4, &[0.9, 0.2, 0.7, 0.0]),
    down: comb(|_| 0.35, &[0.8, 0.0, 0.7, 0.2]),
    lean: 0.3,
    horns: 0.45,
    under: 0.0,
    over: 0.0,
    skin: false,
    spear: 0.0,
};

/// Curved letters, the outer ones high like horns, and skin hung between the blades.
pub(crate) const BAT_WING: Look = Look {
    set: Set::Sickle,
    weight: 0.112,
    aspect: 0.50,
    gap: -0.03,
    taper: 0.5,
    belly: 0.35,
    rim_wide: 1.25,
    fray: 0.0,
    barbs: 1.0,
    weave: 7,
    builds: [
        // Spread wings.
        Build {
            top: |u| 0.26 * u * u * u,
            bottom: |u| 0.16 * (1.0 - u) - 0.05,
            up: comb(|u| 0.16 + 0.40 * u * u, &[1.0, 0.25, 0.7, 0.0, 0.9]),
            down: comb(|u| 0.62 - 0.3 * u, &[0.9, 0.0, 0.7, 0.2, 1.0, 0.15]),
            horns: 0.55,
            lean: 0.36,
            skin: true,
            ..PLAIN
        },
        // A high middle, the outer letters reaching down.
        Build {
            top: |u| 0.34 * (1.0 - u * u),
            bottom: |u| 0.20 * u * u,
            rim: [0.06, 0.40],
            up: comb(|u| 0.50 - 0.3 * u, &[0.3, 1.0, 0.0, 0.7]),
            down: comb(|u| 0.20 + 0.4 * u, &[1.0, 0.1, 0.6]),
            horns: 0.3,
            lean: 0.45,
            skin: false,
            ..PLAIN
        },
        // Horns alone over a calm word, the wing hung low.
        Build {
            top: |u| 0.06 * u,
            bottom: |u| 0.34 * (1.0 - u * u),
            rim: [0.42, 0.04],
            up: comb(|u| 0.1 + 0.2 * u * u, &[0.6, 0.0, 0.4]),
            down: comb(|u| 0.55 - 0.15 * u, &[1.0, 0.2, 0.8, 0.0]),
            horns: 0.85,
            lean: 0.55,
            skin: true,
            ..PLAIN
        },
        // A crown: tall blades all along, skin between them.
        Build {
            top: |u| 0.14 * u * u,
            bottom: |u| -0.04 * u,
            rim: [0.30, 0.10],
            up: comb(|u| 0.42 + 0.22 * u, &[1.0, 0.45, 0.85, 0.3]),
            down: comb(|_| 0.22, &[0.8, 0.0, 0.5]),
            horns: 0.5,
            lean: 0.18,
            skin: false,
            ..PLAIN
        },
        // A crescent: the rim high and low, the middle narrow.
        Build {
            top: |u| 0.38 * u * u,
            bottom: |u| 0.30 * u * u - 0.08,
            rim: [0.20, 0.20],
            up: comb(|u| 0.12 + 0.45 * u, &[1.0, 0.0, 0.6, 0.3]),
            down: comb(|u| 0.12 + 0.45 * u, &[1.0, 0.0, 0.6, 0.3]),
            horns: 0.5,
            lean: 0.6,
            skin: false,
            under: 0.36,
            ..PLAIN
        },
        // Hanging: a flat brow and everything falls.
        Build {
            top: |_| 0.0,
            bottom: |u| 0.44 * (1.0 - u),
            rim: [0.14, 0.28],
            up: comb(|u| 0.14 * u, &[1.0, 0.0, 0.5]),
            down: comb(|u| 0.85 - 0.5 * u, &[1.0, 0.15, 0.6, 0.0, 0.8]),
            horns: 0.4,
            lean: 0.1,
            skin: true,
            ..PLAIN
        },
    ],
};

/// The curved letters with every stroke split along its length, and long blades under the word.
pub(crate) const SPLINTER: Look = Look {
    set: Set::Sickle,
    weight: 0.105,
    aspect: 0.58,
    gap: -0.03,
    taper: 0.7,
    belly: 0.1,
    rim_wide: 1.2,
    fray: 0.15,
    barbs: 0.7,
    weave: 7,
    builds: [
        // Two blades in under the word.
        Build {
            top: |u| 0.10 * (1.0 - u),
            bottom: |u| 0.05 * u,
            rim: [0.25, 0.20],
            up: comb(|u| 0.3 + 0.2 * u, &[0.9, 0.3, 0.0, 0.8, 0.2]),
            down: comb(|_| 0.22, &[0.5, 1.0, 0.0, 0.8]),
            lean: 0.5,
            horns: 0.5,
            under: 0.42,
            ..PLAIN
        },
        // Two blades over it instead.
        Build {
            top: |u| 0.08 * u,
            bottom: |u| 0.12 * (1.0 - u),
            rim: [0.14, 0.28],
            up: comb(|_| 0.2, &[0.5, 0.0, 0.8]),
            down: comb(|u| 0.5 - 0.2 * u, &[1.0, 0.2, 0.7, 0.0]),
            lean: 0.35,
            horns: 0.3,
            over: 0.40,
            ..PLAIN
        },
        // Caught between four: over and under.
        Build {
            top: |_| 0.0,
            bottom: |_| 0.0,
            rim: [0.20, 0.20],
            up: comb(|_| 0.2, &[0.4, 0.0, 0.7]),
            down: comb(|_| 0.2, &[0.4, 0.0, 0.7]),
            lean: 0.55,
            horns: 0.35,
            under: 0.36,
            over: 0.34,
            ..PLAIN
        },
        // No blades beside the word, long splinters up and down.
        Build {
            top: |u| 0.24 * (1.0 - u * u),
            bottom: |u| 0.22 * (1.0 - u * u),
            rim: [0.10, 0.10],
            up: comb(|u| 0.62 - 0.3 * u, &[0.3, 1.0, 0.0, 0.7]),
            down: comb(|u| 0.55 - 0.25 * u, &[0.7, 0.0, 1.0, 0.3]),
            lean: 0.25,
            horns: 0.3,
            ..PLAIN
        },
        // Flung outwards: high rim, horns and a blade below.
        Build {
            top: |u| 0.30 * u * u,
            bottom: |u| -0.06 * (1.0 - u),
            rim: [0.36, 0.06],
            up: comb(|u| 0.12 + 0.5 * u * u, &[1.0, 0.0, 0.6]),
            down: comb(|_| 0.18, &[0.6, 0.0, 0.9]),
            lean: 0.75,
            horns: 0.75,
            under: 0.30,
            ..PLAIN
        },
        // Rooted: heavy below, a flat head.
        Build {
            top: |_| 0.0,
            bottom: |u| 0.20 * u * u,
            rim: [0.12, 0.36],
            up: comb(|_| 0.16, &[0.8, 0.0, 0.4]),
            down: comb(|u| 0.3 + 0.35 * u, &[1.0, 0.4, 0.8, 0.0]),
            lean: 0.6,
            horns: 0.3,
            under: 0.55,
            ..PLAIN
        },
    ],
};

/// Tall narrow letters, and strokes from the middle that run down into one point.
pub(crate) const SPEARHEAD: Look = Look {
    set: Set::Spear,
    weight: 0.11,
    aspect: 0.43,
    gap: -0.01,
    taper: 0.6,
    belly: 0.3,
    rim_wide: 1.12,
    fray: 0.0,
    barbs: 0.8,
    weave: 7,
    builds: [
        // The spear.
        Build {
            top: |u| 0.12 * (1.0 - u),
            bottom: |u| 0.10 * (1.0 - u),
            rim: [0.22, 0.12],
            up: comb(|u| 0.55 - 0.2 * u, &[1.0, 0.15, 0.55, 0.0, 0.9, 0.2]),
            down: comb(|u| 0.6 - 0.4 * u, &[0.9, 0.2, 0.8, 0.0, 1.0, 0.25]),
            lean: 0.03,
            horns: 0.4,
            spear: 1.2,
            ..PLAIN
        },
        // A long spear under a calm word with high ends.
        Build {
            top: |u| 0.04 * u,
            bottom: |_| 0.0,
            rim: [0.44, 0.02],
            up: comb(|u| 0.12 + 0.1 * u, &[0.8, 0.0, 0.5]),
            down: comb(|_| 0.14, &[0.6, 0.0]),
            lean: 0.08,
            horns: 0.75,
            spear: 1.7,
            ..PLAIN
        },
        // A crown of lances and a short point.
        Build {
            top: |u| 0.30 * (1.0 - u * u),
            bottom: |u| 0.04 * (1.0 - u),
            rim: [0.10, 0.12],
            up: comb(|u| 0.75 - 0.4 * u, &[0.5, 1.0, 0.25, 0.8]),
            down: comb(|_| 0.22, &[0.8, 0.0, 0.6]),
            lean: 0.02,
            horns: 0.3,
            spear: 0.7,
            ..PLAIN
        },
        // The word as one wedge: the middle reaching deep.
        Build {
            top: |u| 0.22 * u * u,
            bottom: |u| 0.42 * (1.0 - u),
            rim: [0.26, 0.0],
            up: comb(|u| 0.2 + 0.35 * u, &[1.0, 0.0, 0.7, 0.3]),
            down: comb(|u| 0.55 - 0.45 * u, &[1.0, 0.5, 0.8]),
            lean: 0.0,
            horns: 0.45,
            spear: 0.8,
            ..PLAIN
        },
        // Lances flying outwards over the spear.
        Build {
            top: |u| 0.20 * u * u,
            bottom: |u| 0.14 * u - 0.04,
            rim: [0.26, 0.28],
            up: comb(|u| 0.18 + 0.4 * u, &[1.0, 0.1, 0.7, 0.0]),
            down: comb(|u| 0.18 + 0.4 * u, &[0.9, 0.0, 0.7]),
            lean: 0.28,
            horns: 0.55,
            spear: 1.1,
            ..PLAIN
        },
        // A blade under the word as well as the spear.
        Build {
            top: |u| 0.16 * (1.0 - u),
            bottom: |_| 0.0,
            rim: [0.30, 0.22],
            up: comb(|_| 0.36, &[0.0, 1.0, 0.0, 0.6, 0.3]),
            down: comb(|_| 0.16, &[0.7, 0.0]),
            lean: 0.14,
            horns: 0.5,
            under: 0.34,
            spear: 1.4,
            ..PLAIN
        },
    ],
};
