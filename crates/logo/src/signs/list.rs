//! The signs that no letter may come near, described in numbers: straight strokes between points,
//! about one unit high, y down. They are written down here for the test alone and are drawn
//! nowhere on the site.

use std::f64::consts::{PI, TAU};

use crate::geom::Point;

use super::measure::{STRETCH, Sign};

fn sign(name: &'static str, strokes: &[&[Point]]) -> Sign {
    let strokes = strokes.iter().map(|s| s.to_vec()).collect();
    Sign {
        name,
        strokes,
        widest: 0.23,
        stretch: STRETCH,
    }
}

fn turned(sign: &Sign, angle: f64) -> Sign {
    let (sin, cos) = angle.sin_cos();
    sign.mapped(|[x, y]| [x * cos - y * sin, x * sin + y * cos])
}

fn flipped(sign: &Sign) -> Sign {
    sign.mapped(|[x, y]| [-x, y])
}

/// A bow of a ring around the middle, from one angle to another.
fn bow(radius: f64, from: f64, to: f64) -> Vec<Point> {
    let steps = ((to - from).abs() / 0.3).ceil() as usize;
    (0..=steps)
        .map(|i| from + (to - from) * i as f64 / steps as f64)
        .map(|a| [radius * a.cos(), radius * a.sin()])
        .collect()
}

/// A ring as four strokes, so that one missing quarter counts.
fn ring(radius: f64) -> impl Iterator<Item = Vec<Point>> {
    (0..4).map(move |k| bow(radius, f64::from(k) * PI / 2.0, f64::from(k + 1) * PI / 2.0))
}

/// Every sign, in each way it may be turned.
pub(super) fn signs() -> Vec<Sign> {
    let mut all = Vec::new();

    // Leaning as on the collar patches, and upright as the old letter.
    let sig: [Point; 4] = [[0.62, 0.0], [0.1, 0.56], [0.58, 0.44], [0.06, 1.0]];
    let old: [Point; 4] = [[0.1, 0.0], [0.1, 0.6], [0.52, 0.4], [0.52, 1.0]];
    for z in [sig, old] {
        // An S is wide in one look and narrow in another, and a bolt in all of them.
        all.push(Sign {
            stretch: &[0.7, 0.84, 1.0, 1.19, 1.42],
            ..sign("Sig rune", &[&z[..2], &z[1..3], &z[2..]])
        });
        let next = z.map(|[x, y]| [x + 0.62, y]);
        all.push(sign(
            "double Sig rune",
            &[
                &z[..2],
                &z[1..3],
                &z[2..],
                &next[..2],
                &next[1..3],
                &next[2..],
            ],
        ));
    }

    let hooked = sign(
        "swastika",
        &[
            &[[0.0, -0.5], [0.0, 0.5]],
            &[[-0.5, 0.0], [0.5, 0.0]],
            &[[0.0, -0.5], [0.5, -0.5]],
            &[[0.5, 0.0], [0.5, 0.5]],
            &[[0.0, 0.5], [-0.5, 0.5]],
            &[[-0.5, 0.0], [-0.5, -0.5]],
        ],
    );
    for hooked in [flipped(&hooked), hooked] {
        all.push(turned(&hooked, PI / 4.0));
        all.push(hooked);
    }

    // A stem with a hook back at each end; and the same with a bar, for which a Z or an N with a
    // bar through its long stroke stands too.
    let hook: [&[Point]; 3] = [
        &[[0.0, -0.5], [0.0, 0.5]],
        &[[0.0, -0.5], [-0.3, -0.2]],
        &[[0.0, 0.5], [0.3, 0.2]],
    ];
    let bar: &[Point] = &[[-0.26, 0.0], [0.26, 0.0]];
    // With a heavier pen the hooks melt into the stem.
    let slim = |strokes: &[&[Point]]| Sign {
        widest: 0.16,
        ..sign("Wolfsangel", strokes)
    };
    let bare = slim(&hook);
    let barred = slim(&[hook[0], hook[1], hook[2], bar]);
    for hook in [bare, barred] {
        for hook in [flipped(&hook), hook] {
            all.push(turned(&hook, PI / 2.0));
            all.push(hook);
        }
    }
    let zed = sign(
        "Wolfsangel",
        &[
            &[[-0.4, -0.5], [0.4, -0.5]],
            &[[0.4, -0.5], [-0.4, 0.5]],
            &[[-0.4, 0.5], [0.4, 0.5]],
            &[[-0.28, 0.0], [0.28, 0.0]],
        ],
    );
    all.push(turned(&zed, PI / 2.0));
    all.push(zed);

    // Twelve bent rays from a small ring to a large one.
    let mut sun: Vec<Vec<Point>> = ring(0.5).chain(ring(0.16)).collect();
    for k in 0..12 {
        let a = f64::from(k) * TAU / 12.0;
        let at = |r: f64, a: f64| [r * a.cos(), r * a.sin()];
        sun.push(vec![
            at(0.16, a),
            at(0.34, a),
            at(0.32, a + 0.4),
            at(0.5, a + 0.4),
        ]);
    }
    all.push(Sign {
        name: "black sun",
        strokes: sun,
        widest: 0.05,
        stretch: STRETCH,
    });

    // The ring crosses the arms, or goes round their ends.
    for radius in [0.33, 0.5] {
        let arms = [[[0.0, -0.5], [0.0, 0.5]], [[-0.5, 0.0], [0.5, 0.0]]];
        all.push(Sign {
            name: "Celtic cross",
            strokes: arms
                .map(|a| a.to_vec())
                .into_iter()
                .chain(ring(radius))
                .collect(),
            widest: 0.16,
            stretch: STRETCH,
        });
    }

    let odal: [&[Point]; 4] = [
        &[[0.5, 0.0], [0.14, 0.34]],
        &[[0.5, 0.0], [0.86, 0.34]],
        &[[0.14, 0.34], [0.5, 0.66], [0.86, 1.0]],
        &[[0.86, 0.34], [0.5, 0.66], [0.14, 1.0]],
    ];
    all.push(sign("Odal rune", &odal));
    all.push(sign(
        "Odal rune",
        &[
            odal[0],
            odal[1],
            odal[2],
            odal[3],
            &[[0.86, 1.0], [1.02, 0.86]],
            &[[0.14, 1.0], [-0.02, 0.86]],
        ],
    ));

    // An arrow is one however fat it is.
    all.push(Sign {
        widest: 1.0,
        ..sign(
            "Tyr rune",
            &[
                &[[0.5, 0.0], [0.5, 1.0]],
                &[[0.5, 0.0], [0.14, 0.3]],
                &[[0.5, 0.0], [0.86, 0.3]],
            ],
        )
    });
    let life = sign(
        "life rune",
        &[
            &[[0.0, 0.0], [0.0, 0.42]],
            &[[0.0, 0.42], [0.0, 1.0]],
            &[[0.0, 0.46], [-0.38, 0.04]],
            &[[0.0, 0.46], [0.38, 0.04]],
        ],
    );
    all.push(Sign {
        name: "death rune",
        ..life.mapped(|[x, y]| [x, -y])
    });
    all.push(life);
    all
}
