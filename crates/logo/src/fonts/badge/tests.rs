//! Which build a seed draws.

use std::collections::HashSet;

use super::*;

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
    for name in ["Pale Hammer", "Dear Silence", "Kind Ruse", "Young Tide"] {
        let name = name.replace("Tide", "Tune");
        assert_eq!(builds(&name, true), [Build::Woven; 6], "{name}");
        let variants: Vec<u64> = (0..3).map(|seed| plan(&name, seed, true).variant).collect();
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
