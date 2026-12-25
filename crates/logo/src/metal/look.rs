//! The settings of the metal looks: everything that makes one look or one build of it differ
//! from another. A later look is one more block here, with a letter set of its own if its
//! letters differ.

use crate::lines::Fit;

use super::glyphs::Set;

/// How long the blades along one edge get, in letter heights. `reach` is the outline they fill
/// (0 the middle of the word, 1 its rim); `beat` is which of them are long, from the rim inwards.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comb {
    pub reach: fn(f64) -> f64,
    pub beat: &'static [f64],
}

/// What grows under, and over, the word of a root look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Net {
    None,
    /// Roots that run down from the feet and knit into one under the middle.
    Deep,
    /// The roots of a tree under every foot, and its boughs above.
    Tree,
    /// The roots of a tree under every foot, and short bare blades above.
    Roots,
}

impl Net {
    /// How wide a stroke is where it goes over into what grows from it, in letter heights.
    pub(crate) fn stem(self, up: bool) -> f64 {
        match (self, up) {
            (Net::Tree | Net::Roots, false) => 0.15,
            (Net::Deep, _) => 0.08,
            _ => 0.062,
        }
    }

    /// Whether the edge `up` ends in roots or boughs, and not in blades.
    pub(crate) fn knots(self, up: bool) -> bool {
        match self {
            Net::None => false,
            Net::Tree => true,
            Net::Deep | Net::Roots => !up,
        }
    }
}

/// One of the six builds of a look, what the seed changes: all have the full look, and differ
/// in which strokes grow, how far, and in the frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Build {
    /// Where the beat of the upper and the lower comb starts.
    pub shift: [usize; 2],
    /// Of the length of the upper and the lower blades.
    pub reach: [f64; 2],
    /// More lean outwards.
    pub lean: f64,
    /// More height of the first and last letter, over and under.
    pub rim: [f64; 2],
    /// Bends cap and base line: above 0 the rim goes out and the middle in, below 0 the other
    /// way, in letter heights.
    pub bow: [f64; 2],
    /// Of the long blades under the word, and how much further or less far in they go.
    pub under: f64,
    pub sweep_to: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Look {
    pub set: Set,
    /// How the name is broken into lines.
    pub fit: Fit,
    /// Width of a main stroke, in letter heights.
    pub weight: f64,
    /// Width of a letter against its height.
    pub aspect: f64,
    /// Space between letters from the middle of the slider on, in letter widths; below 0 they
    /// overlap.
    pub gap: f64,
    /// Length of the taper inside the letter, and its shape (`pen::taper`).
    pub taper: f64,
    pub belly: f64,
    /// How far cap and base line are pushed out, from 0 (middle) to 1 (rim).
    pub top: fn(f64) -> f64,
    pub bottom: fn(f64) -> f64,
    /// How much higher the first and last letter are, up and down, and how much wider.
    pub rim: [f64; 2],
    pub rim_wide: f64,
    /// The horn of a first or last letter that has no stroke to rise by itself.
    pub horn: f64,
    pub up: Comb,
    pub down: Comb,
    /// The long blades from the first and last letter under the word: how deep, and how far
    /// they go in (0 the rim, 1 the middle).
    pub under: f64,
    pub sweep_to: f64,
    /// Blades lean outwards by this much of their length.
    pub lean: f64,
    /// The length of the blade under the middle of the word.
    pub pendant: f64,
    /// Bars rise towards the middle of the word.
    pub slash: f64,
    /// How round ink makes the inner corners, in letter heights.
    pub soften: f64,
    /// Short thorns on the long blades.
    pub barbs: f64,
    /// So many pairs of blades cross behind the letters at the far end of the slider.
    pub weave: usize,
    /// Thin arcs hang between the lower blades; how high they rise against their width.
    pub web: f64,
    /// Splinters stand this far off the strokes.
    pub fray: f64,
    /// Every letter cuts a gap this wide into those behind it; 0: they melt together.
    pub parting: f64,
    /// Pointed ends are torn open over about this length.
    pub rip: f64,
    /// Drops run down from the feet; how long.
    pub drips: f64,
    /// Knives are cut crooked by this much.
    pub crooked: f64,
    /// At the far end of the slider the blades and the claw grow this much longer.
    pub surge: f64,
    pub net: Net,
    /// The edge of the letters is torn this deep, in patches with a clean edge between.
    pub ragged: f64,
    pub builds: [Build; 6],
}

const fn build(shift: [usize; 2], reach: [f64; 2], lean: f64, rim: [f64; 2]) -> Build {
    Build {
        shift,
        reach,
        lean,
        rim,
        bow: [0.0, 0.0],
        under: 1.0,
        sweep_to: 0.0,
    }
}

const BUILDS: [Build; 6] = [
    build([0, 0], [1.0, 1.0], 0.0, [0.0, 0.0]),
    Build {
        bow: [0.22, -0.08],
        under: 0.75,
        sweep_to: -0.25,
        ..build([1, 2], [1.25, 0.8], 0.12, [0.14, -0.04])
    },
    Build {
        bow: [-0.2, 0.14],
        under: 1.3,
        sweep_to: 0.2,
        ..build([2, 4], [0.75, 1.3], -0.18, [-0.14, 0.1])
    },
    Build {
        bow: [0.04, 0.2],
        sweep_to: -0.3,
        ..build([4, 1], [1.1, 1.2], 0.2, [0.02, 0.16])
    },
    Build {
        bow: [0.16, 0.12],
        under: 1.15,
        ..build([3, 3], [0.85, 0.7], -0.08, [0.24, 0.06])
    },
    Build {
        bow: [-0.1, -0.12],
        under: 0.9,
        sweep_to: 0.15,
        ..build([2, 5], [1.35, 1.15], 0.05, [-0.06, -0.06])
    },
];

/// The builds of the heavy looks: their letters fill the word, so the builds differ more in
/// their frame, and all of them have the long claw.
const HEAVY_BUILDS: [Build; 6] = [
    build([0, 0], [1.0, 1.0], 0.0, [0.0, 0.0]),
    Build {
        bow: [0.48, -0.2],
        sweep_to: -0.15,
        ..build([1, 2], [1.35, 0.8], 0.14, [0.24, -0.09])
    },
    Build {
        bow: [-0.41, 0.31],
        under: 1.3,
        sweep_to: 0.15,
        ..build([2, 4], [0.7, 1.4], -0.16, [-0.24, 0.18])
    },
    Build {
        bow: [0.07, 0.44],
        sweep_to: -0.2,
        ..build([4, 1], [1.1, 1.3], 0.22, [0.0, 0.3])
    },
    Build {
        bow: [-0.07, 0.37],
        under: 1.15,
        ..build([3, 3], [1.4, 0.7], -0.08, [0.42, 0.12])
    },
    Build {
        bow: [-0.24, -0.27],
        under: 0.9,
        sweep_to: 0.15,
        ..build([2, 5], [1.5, 1.2], 0.06, [-0.12, -0.12])
    },
];

/// The builds of the root looks. Under a base line that is nearly level the word stands on one
/// ground; the builds differ in the cap line and in what grows.
const ROOT_BUILDS: [Build; 6] = [
    build([0, 0], [1.0, 1.0], 0.0, [0.0, 0.0]),
    Build {
        bow: [0.26, -0.08],
        ..build([1, 1], [0.8, 1.2], 0.12, [0.14, -0.04])
    },
    Build {
        bow: [-0.26, 0.1],
        ..build([2, 0], [1.15, 0.85], -0.12, [-0.08, 0.06])
    },
    Build {
        bow: [0.06, 0.12],
        ..build([3, 1], [1.2, 1.1], 0.18, [0.0, 0.08])
    },
    Build {
        bow: [-0.14, -0.1],
        ..build([1, 0], [0.9, 1.3], -0.06, [0.3, 0.04])
    },
    Build {
        bow: [0.18, 0.0],
        ..build([2, 1], [1.3, 0.8], 0.06, [-0.08, -0.08])
    },
];

/// Sickle letters with high horns, blades that lean out, and skin between the lower ones.
pub(crate) const BAT_WING: Look = Look {
    set: Set::Sickle,
    // Metal letters are narrow, and a name of two words still fits one line.
    fit: Fit {
        short: 11,
        letter: 0.55,
        line: 1.25,
        stacked: false,
    },
    weight: 0.112,
    aspect: 0.50,
    gap: -0.06,
    taper: 0.5,
    belly: 0.35,
    top: |u| 0.26 * u * u * u,
    bottom: |u| 0.16 * (1.0 - u) - 0.05,
    rim: [0.24, 0.10],
    rim_wide: 1.25,
    horn: 0.5,
    up: Comb {
        reach: |u| 0.16 + 0.42 * u * u,
        beat: &[1.0, 0.25, 0.7, 0.0, 0.9],
    },
    down: Comb {
        reach: |u| 0.62 - 0.3 * u,
        beat: &[0.9, 0.0, 0.7, 0.2, 1.0, 0.15],
    },
    under: 0.0,
    sweep_to: 0.0,
    lean: 0.36,
    pendant: 0.0,
    slash: 0.0,
    soften: 0.06,
    barbs: 1.0,
    weave: 8,
    web: 0.6,
    fray: 0.0,
    parting: 0.0,
    rip: 0.0,
    drips: 0.0,
    crooked: 0.0,
    surge: 0.0,
    net: Net::None,
    ragged: 0.0,
    builds: BUILDS,
};

/// The same letters frayed, with a long blade from each outer letter in under the word.
pub(crate) const SPLINTER: Look = Look {
    weight: 0.105,
    aspect: 0.58,
    taper: 0.7,
    belly: 0.1,
    top: |u| 0.10 * (1.0 - u),
    bottom: |u| 0.05 * u,
    rim: [0.25, 0.2],
    rim_wide: 1.2,
    up: Comb {
        reach: |u| 0.3 + 0.2 * u,
        beat: &[0.9, 0.3, 0.0, 0.8, 0.2],
    },
    down: Comb {
        reach: |_| 0.22,
        beat: &[0.5, 1.0, 0.0, 0.8],
    },
    under: 0.42,
    sweep_to: 0.75,
    lean: 0.5,
    soften: 0.035,
    fray: 0.11,
    barbs: 0.7,
    weave: 9,
    web: 0.0,
    ..BAT_WING
};

/// Narrow letters of lances, tall blades, and a spear under the middle.
pub(crate) const SPEARHEAD: Look = Look {
    set: Set::Spear,
    weight: 0.125,
    aspect: 0.43,
    gap: -0.05,
    taper: 0.6,
    belly: 0.3,
    top: |u| 0.12 * (1.0 - u),
    bottom: |u| 0.10 * (1.0 - u),
    rim: [0.22, 0.12],
    rim_wide: 1.12,
    up: Comb {
        reach: |u| 0.55 - 0.2 * u,
        beat: &[1.1, 0.15, 0.55, 0.0, 1.0, 0.2],
    },
    down: Comb {
        reach: |u| 0.65 - 0.4 * u,
        beat: &[0.9, 0.2, 0.8, 0.0, 1.0, 0.25],
    },
    lean: 0.03,
    pendant: 0.9,
    slash: 0.16,
    soften: 0.05,
    barbs: 0.8,
    weave: 9,
    web: 0.0,
    ..BAT_WING
};

/// What the death metal looks share: heavy letters pressed into each other, without the thorns,
/// skin and tangle of the black ones.
const DEATH: Look = Look {
    set: Set::Heavy,
    // Heavy letters are wide: two words that are not both short get a line each.
    fit: Fit {
        short: 8,
        letter: 0.68,
        line: 1.25,
        stacked: false,
    },
    builds: HEAVY_BUILDS,
    horn: 0.0,
    rim_wide: 1.12,
    slash: 0.0,
    barbs: 0.0,
    weave: 0,
    web: 0.0,
    ..BAT_WING
};

/// Swollen letters that lean on each other and run down at the feet.
pub(crate) const ROT: Look = Look {
    weight: 0.245,
    aspect: 0.70,
    gap: -0.02,
    parting: 0.022,
    taper: 0.26,
    belly: 1.0,
    top: |u| 0.12 * (1.0 - u * u),
    bottom: |u| 0.05 * u,
    rim: [0.12, 0.10],
    up: Comb {
        reach: |_| 0.16,
        beat: &[1.0, 0.0, 0.7, 0.0, 0.5],
    },
    down: Comb {
        reach: |_| 0.0,
        beat: &[0.0],
    },
    lean: 0.1,
    soften: 0.13,
    drips: 1.0,
    surge: 0.6,
    ..DEATH
};

/// Letters of straight knives.
pub(crate) const SHARDS: Look = Look {
    set: Set::Hewn,
    weight: 0.2,
    aspect: 0.74,
    gap: 0.0,
    parting: 0.022,
    taper: 0.22,
    belly: 0.5,
    top: |u| 0.10 * u,
    bottom: |u| 0.10 * u,
    rim: [0.14, 0.2],
    up: Comb {
        reach: |u| 0.1 + 0.16 * u,
        beat: &[1.0, 0.0, 0.8],
    },
    down: Comb {
        reach: |u| 0.2 + 0.2 * u,
        beat: &[1.0, 0.3, 0.8, 0.0],
    },
    lean: 0.15,
    soften: 0.0,
    crooked: 0.05,
    surge: 1.2,
    ..DEATH
};

/// Heavy letters with a clean edge, some ends torn open, and a claw under the word from each
/// side.
pub(crate) const CLAW: Look = Look {
    weight: 0.22,
    aspect: 0.68,
    gap: -0.02,
    taper: 0.42,
    belly: 0.6,
    top: |u| 0.22 * (1.0 - u * u),
    bottom: |u| -0.06 * (1.0 - u * u),
    rim: [0.22, 0.2],
    rim_wide: 1.2,
    up: Comb {
        reach: |_| 0.26,
        beat: &[1.0, 0.3, 0.8, 0.0],
    },
    down: Comb {
        reach: |_| 0.2,
        beat: &[0.6, 1.0, 0.2, 0.8],
    },
    under: 0.44,
    sweep_to: 0.7,
    lean: 0.15,
    soften: 0.06,
    parting: 0.028,
    rip: 0.27,
    surge: 0.9,
    ..DEATH
};

/// What the root looks share: heavy sickle letters, and nothing of the black looks' own.
const ROOTED: Look = Look {
    // With the 4 and the 9 of a wide pen, whose counters would close.
    set: Set::Heavy,
    // Two words stand on each other and fill a block; a long word gets a line of its own.
    fit: Fit {
        short: 9,
        letter: 0.75,
        line: 1.25,
        stacked: true,
    },
    horn: 0.0,
    rim_wide: 1.12,
    builds: ROOT_BUILDS,
    barbs: 0.0,
    weave: 0,
    web: 0.0,
    lean: 0.15,
    ..BAT_WING
};

/// The feet grow down and knit into one root under the word.
pub(crate) const DEEP_ROOTS: Look = Look {
    weight: 0.17,
    aspect: 0.60,
    gap: -0.05,
    belly: 0.6,
    top: |u| 0.15 * (1.0 - u * u),
    bottom: |_| 0.0,
    rim: [0.2, 0.2],
    up: Comb {
        reach: |u| 0.3 - 0.1 * u,
        beat: &[1.0, 0.0, 0.6],
    },
    down: Comb {
        reach: |_| 0.0,
        beat: &[0.0],
    },
    surge: 0.3,
    net: Net::Deep,
    ..ROOTED
};

/// Every foot stands on the roots of a tree, with free boughs above.
pub(crate) const TREE: Look = Look {
    weight: 0.185,
    aspect: 0.62,
    gap: -0.03,
    belly: 0.9,
    taper: 0.3,
    soften: 0.08,
    ragged: 0.008,
    top: |_| 0.0,
    bottom: |_| 0.0,
    rim: [0.08, 0.08],
    up: Comb {
        reach: |_| 0.0,
        beat: &[0.0],
    },
    down: Comb {
        reach: |_| 0.0,
        beat: &[0.0],
    },
    net: Net::Tree,
    ..ROOTED
};

/// The same roots, with only short bare points above.
pub(crate) const TREE_ROOTS: Look = Look {
    up: Comb {
        reach: |u| 0.22 + 0.1 * u,
        beat: &[1.0, 0.0, 0.7, 0.3],
    },
    surge: 0.8,
    net: Net::Roots,
    ..TREE
};
