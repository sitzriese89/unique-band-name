//! Badge through the crate's public face: its outlines, what the seed and the slider change, and
//! its small mark.

mod outline;

use std::collections::HashSet;

use ubn_logo::{Allowed, Fonts, Logo, Style, draw, draw_allowed_with, draw_mark_with};

/// Names with a thing and without, long, short, one word, with accents, digits, signs and words
/// that stand between.
const NAMES: [&str; 20] = [
    "Fox Season",
    "Cherry Telephone",
    "Weekend at the Lemon",
    "Moon for Two",
    "Song of the Fox",
    "Ruin",
    "Strike While the Night Is Young and the Radio Is On",
    "Supercalifragilisticexpialidocious Robots",
    "Pale Hammer",
    "Quiet Riders Union",
    "Morydi",
    "Mörk Tånd",
    "A",
    "Xi",
    "1984",
    "Route 66",
    "$ & Sense",
    "of the",
    "?!",
    "Ægir Þór",
];

fn badge(name: &str, seed: u64, slider: f64, monogram: bool) -> Logo {
    let allowed = Allowed { monogram };
    let fonts = Fonts::built_in();
    draw_allowed_with(&fonts, name, Style::Badge, seed, slider, allowed)
        .unwrap_or_else(|e| panic!("{name} {seed}: {e:?}"))
}

fn ink(logo: &Logo) -> f64 {
    let shapes = logo.layers.iter().flat_map(|layer| &layer.shape);
    shapes
        .map(|contour| {
            let next = contour.iter().cycle().skip(1);
            let area: f64 = contour
                .iter()
                .zip(next)
                .map(|([x, y], [u, v])| x * v - u * y)
                .sum();
            area / 2.0
        })
        .sum()
}

#[test]
fn every_logo_has_sound_outlines() {
    for name in NAMES {
        for seed in 0..6 {
            for slider in [0.0, 0.5, 1.0] {
                for monogram in [true, false] {
                    let logo = badge(name, seed, slider, monogram);
                    let what = format!("{name} {seed} {slider} {monogram}");
                    outline::check(&logo, &what);
                    assert!(ink(&logo) > 0.0, "{what}");
                }
            }
        }
    }
}

#[test]
fn six_seeds_in_a_row_are_six_logos() {
    for name in NAMES {
        let drawn: HashSet<String> = (0..6)
            .map(|seed| badge(name, seed, 0.5, true).svg())
            .collect();
        assert_eq!(drawn.len(), 6, "{name}");
    }
}

#[test]
fn the_slider_makes_a_logo_heavier() {
    let black = |logo: &Logo| ink(logo) / (logo.width * logo.height);
    for name in ["Fox Season", "Pale Hammer", "Route 66"] {
        for seed in 0..6 {
            let [fine, bold] = [0.0, 1.0].map(|slider| black(&badge(name, seed, slider, true)));
            assert!(bold > 1.08 * fine, "{name} {seed}: {fine} {bold}");
        }
    }
}

/// A long name takes lines, so that what stands over it stays large.
#[test]
fn a_long_name_is_not_one_long_line() {
    for name in [NAMES[6], "The Weekend at the Yellow Lemon Grove"] {
        for seed in 0..6 {
            let logo = badge(name, seed, 0.5, true);
            let across = logo.width / logo.height;
            assert!(across < 1.6, "{name} {seed}: {across}");
        }
    }
}

/// Without an answer about its initials, none are drawn.
#[test]
fn a_monogram_needs_the_callers_leave() {
    for seed in 0..6 {
        let drawn = draw("Pale Hammer", Style::Badge, seed, 0.5).unwrap();
        assert_eq!(drawn.svg(), badge("Pale Hammer", seed, 0.5, false).svg());
        assert_ne!(drawn.svg(), badge("Pale Hammer", seed, 0.5, true).svg());
    }
}

#[test]
fn the_mark_of_a_name_with_a_thing_is_its_emblem_alone() {
    let fonts = Fonts::built_in();
    let mark = |name: &str, seed: u64| draw_mark_with(&fonts, name, Style::Badge, seed).unwrap();
    for seed in 0..6 {
        assert_eq!(mark("Fox Season", seed).svg(), mark("Fox", seed).svg());
        outline::check(&mark("Fox Season", seed), "the mark");
    }
    // The emblem of the logo of that seed: the second of two things from the fourth on.
    assert_eq!(
        mark("Cherry Telephone", 0).svg(),
        mark("Telephone", 0).svg()
    );
    assert_eq!(mark("Cherry Telephone", 3).svg(), mark("Cherry", 3).svg());
}

/// And that of any other name its first letter, in a ring where no arms would cross it.
#[test]
fn the_mark_of_a_name_without_a_thing_is_its_first_letter() {
    let fonts = Fonts::built_in();
    let contours = |name: &str| {
        let mark = draw_mark_with(&fonts, name, Style::Badge, 0).unwrap();
        mark.layers.iter().map(|l| l.shape.len()).sum::<usize>()
    };
    // The letter and the two edges of the ring.
    assert_eq!(contours("Morydi"), 3);
    // An X in a ring is a sign: it stands alone.
    assert_eq!(contours("Xylo"), 1);
}
