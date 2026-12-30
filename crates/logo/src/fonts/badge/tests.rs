//! Which build a seed draws, and the weave of every pair of initials.

use std::collections::HashSet;

use super::*;
use crate::geom::area;
use crate::shape::{common, difference, parts};

fn builds(name: &str, monogram: bool) -> Vec<Build> {
    (0..6)
        .map(|seed| plan(name, seed, monogram).build)
        .collect()
}

#[test]
fn six_seeds_of_a_name_with_an_emblem_show_its_three_builds_twice() {
    let each = [Build::Above, Build::Between, Build::Ring];
    for monogram in [true, false] {
        assert_eq!(builds("Fox Season", monogram), [each, each].concat());
    }
    let looks: HashSet<_> = (0..6)
        .map(|seed| {
            let plan = plan("Fox Season", seed, true);
            (plan.build as u8, plan.variant)
        })
        .collect();
    assert_eq!(looks.len(), 6);
}

#[test]
fn a_name_with_two_things_shows_one_and_then_the_other() {
    let shown: Vec<&str> = (0..6)
        .map(|seed| plan("Cherry Telephone", seed, true).emblem.unwrap().id())
        .collect();
    assert_eq!(
        shown,
        [
            "telephone",
            "telephone",
            "telephone",
            "cherries",
            "cherries",
            "cherries"
        ]
    );
}

#[test]
fn a_name_without_an_emblem_has_its_initials_woven_or_mirrored() {
    let each = [Build::Woven, Build::Mirrored];
    assert_eq!(builds("Pale Town", true), [each, each, each].concat());
    let plan = plan("Pale Town", 0, true);
    assert_eq!((plan.letters.as_deref(), plan.emblem), (Some("PT"), None));
}

#[test]
fn initials_that_are_not_mirrored_are_woven() {
    for name in ["Pale Hammer", "Dear Silence", "Kind Ruse", "Young Tune"] {
        assert_eq!(builds(name, true), [Build::Woven; 6], "{name}");
        let variants: Vec<u64> = (0..3).map(|seed| plan(name, seed, true).variant).collect();
        assert_eq!(variants, [0, 1, 2], "{name}");
    }
}

/// Without a monogram the type stands alone: the caller refused the initials, or there are none.
#[test]
fn without_a_monogram_the_type_stands_alone() {
    let each = [Build::Above, Build::Between];
    let alone = [each, each, each].concat();
    assert_eq!(builds("Pale Town", false), alone);
    for name in ["1984", "Route 66", "Þór"] {
        assert_eq!(builds(name, true), alone, "{name}");
        assert_eq!(plan(name, 0, true).letters, None, "{name}");
    }
}

#[test]
fn small_words_stand_between_the_two_parts() {
    for (name, parts) in [
        ("Weekend at the Lemon", ["Weekend", "at the", "Lemon"]),
        ("Moon for Two", ["Moon", "for", "Two"]),
        ("Fox Season", ["Fox", "", "Season"]),
        ("The Night Bus", ["The Night", "", "Bus"]),
        ("Ruin", ["Ruin", "", ""]),
        ("of the", ["of the", "", ""]),
    ] {
        assert_eq!(split(name), parts, "{name}");
    }
}

#[test]
fn the_ring_takes_the_name_in_two_arcs() {
    for (name, parts) in [
        ("Fox Season", ["Fox", "Season"]),
        ("Howl of the Wind", ["Howl", "of the Wind"]),
        ("Ruin", ["Ruin", ""]),
    ] {
        assert_eq!(arcs(name), parts, "{name}");
    }
}

/// Every pair of letters, in each of the three looks of a weave at three settings of the slider.
fn every_woven_pair(mut check: impl FnMut(&str, &Hand, &Shape)) {
    for a in 'A'..='Z' {
        for b in 'A'..='Z' {
            for variant in 0..3 {
                for slider in [0.0, 0.5, 1.0] {
                    let (hand, step) = woven_hand(2, variant, 7.0 * H, slider);
                    let sign = monogram::woven(&format!("{a}{b}"), &hand, step);
                    check(&format!("{a}{b} {variant} {slider}"), &hand, &sign);
                }
            }
        }
    }
}

fn ink(shape: &Shape) -> f64 {
    shape.iter().map(|c| area(c)).sum()
}

/// Nothing is left of a stroke that is smaller than a clear part of one.
#[test]
fn no_woven_pair_has_a_loose_piece() {
    let mut loose = Vec::new();
    every_woven_pair(|what, hand, sign| {
        let least = 2.3 * hand.pen * hand.pen;
        if parts(sign).iter().any(|part| ink(part) < least) {
            loose.push(what.to_string());
        }
    });
    assert!(loose.is_empty(), "{}: {loose:?}", loose.len());
}

/// A stem across the foot of a Z or an L makes a 4 of it: the foot stays whole, and no other letter
/// comes near it.
#[test]
fn nothing_crosses_the_foot_of_a_z_or_an_l() {
    let mut crossed = Vec::new();
    every_woven_pair(|what, hand, sign| {
        let wide = match what.chars().next() {
            Some('Z') => hand.wide,
            // An L is narrower.
            Some('L') => 0.82 * hand.wide,
            _ => return,
        };
        // The first letter stands at (0, 0): its foot is its lowest stroke.
        let (left, right) = (hand.pen / 2.0, wide - hand.pen / 2.0);
        let y = hand.high - hand.pen / 2.0;
        let around = |half: f64| bar(left, right, y, 2.0 * half);
        let whole = around(0.45 * hand.pen);
        let missing = ink(&difference(whole.clone(), sign));
        // A crossing stem would fill the room over or under the foot.
        let above = bar(left + hand.pen, right, y - 0.8 * hand.pen, 0.4 * hand.pen);
        let below = bar(left, right, y + 0.8 * hand.pen, 0.4 * hand.pen);
        let near = ink(&common(&above, sign)) + ink(&common(&below, sign));
        if missing + near > 0.05 * hand.pen * hand.pen {
            crossed.push(what.to_string());
        }
    });
    assert!(crossed.is_empty(), "{}: {crossed:?}", crossed.len());
}

/// Letters side by side are better than a broken weave, but a weave is still what most pairs of
/// round and straight letters get.
#[test]
fn many_pairs_still_cross() {
    let (mut crossing, mut all) = (0, 0);
    let pairs = ('A'..='Z').flat_map(|a| ('A'..='Z').map(move |b| [a, b]));
    for pair in pairs.filter(|pair| !pair.contains(&'I')) {
        all += 1;
        let woven = (0..3).any(|variant| {
            let (hand, step) = woven_hand(2, variant, 7.0 * H, 0.5);
            let wide = |letters: &[char]| {
                let letters: String = letters.iter().collect();
                width(&monogram::woven(&letters, &hand, step))
            };
            // Letters that cross take less room than the two of them.
            wide(&pair) < wide(&pair[..1]) + wide(&pair[1..])
        });
        crossing += usize::from(woven);
    }
    assert!(5 * crossing >= 2 * all, "{crossing} of {all} pairs");
}
