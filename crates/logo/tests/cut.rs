//! What Cut has to be, through the public interface.

use ubn_logo::{MAX_NAME_CHARS, Style, draw};

mod outline;

const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];

/// The seeds that draw the six builds: spires, slash, long stroke, thin and wide, block, and the
/// spires that lean.
const BUILDS: std::ops::Range<u64> = 0..6;

/// One of every character that Groove draws (`tests/logo.rs`).
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
    &+-_=.,:;!?'\"’‘“”–—…/\\()#*%$\
    ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ\
    ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŖŗŘřŚśŞşŠšȘșŢţŤťȚțŪūŮůŰűŲųŸŹźŻżŽžẞ";

fn svg(name: &str, seed: u64, slider: f64) -> String {
    draw(name, Style::Cut, seed, slider)
        .unwrap_or_else(|e| panic!("{name:?}: {e}"))
        .svg()
}

/// FNV-1a: a short print of a long SVG, to pin it.
fn print(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn sound(name: &str, seed: u64, slider: f64) {
    let what = format!("{name:?} (seed {seed}, slider {slider})");
    let logo = draw(name, Style::Cut, seed, slider).unwrap_or_else(|e| panic!("{what}: {e}"));
    outline::check(&logo, &what);
}

#[test]
fn the_same_input_gives_the_same_svg() {
    for seed in BUILDS {
        for slider in SLIDERS {
            assert_eq!(
                svg("Mörk Tånd", seed, slider),
                svg("Mörk Tånd", seed, slider),
                "seed {seed}, slider {slider}"
            );
        }
        assert_ne!(
            svg("Morra", seed, 0.0),
            svg("Morra", seed, 1.0),
            "another slider, seed {seed}"
        );
        // The same build again: the wear and the pen are of the seed.
        assert_ne!(
            svg("Morra", seed, 0.5),
            svg("Morra", seed + 6, 0.5),
            "another seed than {seed}"
        );
    }
}

/// The same on every platform and after an update of a dependency. A change of the drawing
/// changes these on purpose: write the new prints then.
#[test]
fn pinned_logos_are_drawn_as_before() {
    let pinned: [(&str, u64, f64, u64); 6] = [
        ("Mörk Tånd", 0, 0.5, 0xca07_f505_5d4f_7321),
        ("Pale Hammer", 1, 0.5, 0x0f91_7bbf_f3de_2a23),
        ("Fracture of the Aeon", 2, 1.0, 0x35c8_119b_a2cd_56be),
        ("Morra", 3, 0.0, 0xc25f_3b4b_4d2c_801f),
        ("Children of the Long Night", 4, 0.5, 0x478e_e4c9_7dd9_c59f),
        ("1666 & Æsir", 5, 1.0, 0x8a85_cb7e_a54e_56e3),
    ];
    for (name, seed, slider, expected) in pinned {
        assert_eq!(print(&svg(name, seed, slider)), expected, "{name}");
    }
}

#[test]
fn every_character_draws_in_every_build() {
    for c in LETTERS.chars() {
        for seed in BUILDS {
            for slider in SLIDERS {
                sound(&c.to_string(), seed, slider);
            }
        }
    }
}

/// 1,000 names of the site's generator, the builds in turn; one test for each setting, so that
/// they run side by side.
fn every_outline_of_a_thousand_names_is_sound(slider: f64) {
    for seed in 0..1000 {
        sound(ubn_core::generate_name(seed).as_str(), seed, slider);
    }
}

#[test]
fn no_outline_is_broken_at_the_readable_end() {
    every_outline_of_a_thousand_names_is_sound(SLIDERS[0]);
}

#[test]
fn no_outline_is_broken_in_the_middle() {
    every_outline_of_a_thousand_names_is_sound(SLIDERS[1]);
}

#[test]
fn no_outline_is_broken_at_the_extreme_end() {
    every_outline_of_a_thousand_names_is_sound(SLIDERS[2]);
}

#[test]
fn long_and_odd_names_draw_in_every_build() {
    let forty = "The Night We Set the Velvet Sea on Fires";
    let longest = "a".repeat(MAX_NAME_CHARS);
    for name in [
        "X",
        "I",
        "1666",
        "!!!",
        "- & -",
        "Of the",
        "I of the Storm",
        "Sunburn in April",
        forty,
        &"W".repeat(40),
        &longest,
    ] {
        for seed in BUILDS {
            for slider in SLIDERS {
                sound(name, seed, slider);
            }
        }
    }
}

#[test]
fn no_line_is_too_thin_for_print_at_usual_lengths() {
    for name in [
        "Morra",
        "Pale Hammer",
        "Ivelune",
        "Fracture of the Aeon",
        "Sunburn in April",
        "The Night We Set the Velvet Sea on Fires",
    ] {
        for seed in BUILDS {
            for slider in SLIDERS {
                let logo = draw(name, Style::Cut, seed, slider).unwrap();
                assert!(
                    !logo.has_thin_lines(),
                    "{name} (seed {seed}, slider {slider})"
                );
            }
        }
    }
}
