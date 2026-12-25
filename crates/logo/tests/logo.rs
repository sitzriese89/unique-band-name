//! What a drawn logo has to be, through the public interface.

use ubn_logo::{LogoError, MAX_NAME_CHARS, Role, Style, draw};

mod outline;

/// The three settings of the slider the outlines are checked at.
const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];

/// Every character Groove has, one of each.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
    &+-_=.,:;!?'\"’‘“”–—…/\\()#*%$\
    ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ\
    ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŖŗŘřŚśŞşŠšȘșŢţŤťȚțŪūŮůŰűŲųŸŹźŻżŽžẞ";

fn svg(name: &str, seed: u64, slider: f64) -> String {
    draw(name, Style::Groove, seed, slider)
        .unwrap_or_else(|e| panic!("{name:?}: {e}"))
        .svg()
}

/// FNV-1a: a short print of a long SVG, to pin it.
fn print(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn the_same_input_gives_the_same_svg() {
    for slider in SLIDERS {
        assert_eq!(
            svg("Mörk Tånd", 7, slider),
            svg("Mörk Tånd", 7, slider),
            "slider {slider}"
        );
    }
    assert_ne!(svg("Morra", 1, 0.5), svg("Morra", 2, 0.5), "another seed");
    assert_ne!(svg("Morra", 1, 0.0), svg("Morra", 1, 1.0), "another slider");
}

/// The same on every platform and after an update of a dependency. A change of the drawing
/// changes these on purpose: write the new golden file and prints then.
#[test]
fn pinned_logos_are_drawn_as_before() {
    let golden = include_str!("golden/morra.svg");
    assert_eq!(svg("Morra", 1, 0.5), golden.trim_end());
    let pinned = [
        ("Mörk Tånd", 7, 0.0, 0xc178_b62f_cf09_e957),
        ("Café Größe", 2, 0.5, 0x57e5_316e_5a7d_110e),
        (
            "Fall & Rise of the 1000 Suns",
            3,
            1.0,
            0x39d8_012b_aa7e_9d1e,
        ),
    ];
    for (name, seed, slider, expected) in pinned {
        assert_eq!(print(&svg(name, seed, slider)), expected, "{name}");
    }
}

#[test]
fn every_letter_draws() {
    for c in LETTERS.chars() {
        for slider in SLIDERS {
            let name = c.to_string();
            let logo =
                draw(&name, Style::Groove, 1, slider).unwrap_or_else(|e| panic!("{name:?}: {e}"));
            outline::check(&logo, &name);
        }
    }
}

#[test]
fn a_letter_typed_in_two_parts_is_the_letter() {
    assert_eq!(svg("Mo\u{308}rk", 1, 0.5), svg("Mörk", 1, 0.5));
}

/// 1,000 names of the site's generator; one test for each setting, so that they run side by
/// side.
fn every_outline_of_a_thousand_names_is_sound(slider: f64) {
    for seed in 0..1000 {
        let name = ubn_core::generate_name(seed);
        let what = format!("{} (seed {seed}, slider {slider})", name.as_str());
        let logo = draw(name.as_str(), Style::Groove, seed, slider)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        outline::check(&logo, &what);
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
fn names_of_one_and_of_forty_characters() {
    let forty = "The Night We Set the Velvet Sea on Fires";
    assert_eq!(forty.chars().count(), 40);
    for name in ["X", "O", "7", forty, &"W".repeat(40)] {
        for slider in SLIDERS {
            let logo = draw(name, Style::Groove, 4, slider).unwrap();
            outline::check(&logo, name);
            assert!(logo.width > 0.0 && logo.height > 0.0, "{name}");
        }
    }
}

#[test]
fn a_letter_the_style_lacks_is_named() {
    for (name, missing) in [
        ("Жar", 'Ж'),
        ("Sigur Rós 東", '東'),
        ("A<B", '<'),
        ("x@y", '@'),
    ] {
        let error = draw(name, Style::Groove, 1, 0.5).unwrap_err();
        assert_eq!(error, LogoError::MissingLetter(missing), "{name}");
        assert!(error.to_string().contains(missing), "{error}");
    }
}

#[test]
fn an_empty_or_too_long_name_is_refused() {
    for name in ["", "   ", "\n\t"] {
        assert_eq!(
            draw(name, Style::Groove, 1, 0.5).unwrap_err(),
            LogoError::EmptyName
        );
    }
    assert_eq!(MAX_NAME_CHARS, ubn_core::MAX_NAME_CHARS, "as on the site");
    let long = "a".repeat(MAX_NAME_CHARS);
    assert!(draw(&long, Style::Groove, 1, 0.5).is_ok());
    assert_eq!(
        draw(&format!("{long}a"), Style::Groove, 1, 0.5).unwrap_err(),
        LogoError::NameTooLong
    );
}

#[test]
fn a_slider_outside_its_range_is_at_its_end() {
    assert_eq!(svg("Morra", 1, -3.0), svg("Morra", 1, 0.0));
    assert_eq!(svg("Morra", 1, 9.0), svg("Morra", 1, 1.0));
    assert_eq!(svg("Morra", 1, f64::NAN), svg("Morra", 1, 0.0));
}

#[test]
fn the_layers_are_outlines_and_inner_lines() {
    let count = |slider| {
        let logo = draw("Morra", Style::Groove, 1, slider).unwrap();
        let roles: Vec<Role> = logo.layers.iter().map(|l| l.role).collect();
        assert_eq!(roles[0], Role::Letter);
        assert!(roles[1..].iter().all(|&r| r == Role::Line));
        roles.len()
    };
    assert_eq!(SLIDERS.map(count), [2, 3, 4]);
}

#[test]
fn the_svg_has_only_shapes_and_nothing_of_the_name() {
    let svg = svg("Rock & \"Roll\"", 1, 0.5);
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 "));
    let tags: Vec<&str> = svg
        .split('<')
        .skip(1)
        .map(|tag| tag.split([' ', '>']).next().unwrap())
        .collect();
    assert!(
        tags.iter()
            .all(|t| ["svg", "path", "/svg>", "/svg"].contains(t)),
        "{tags:?}"
    );
    for part in ["Rock", "Roll", "&", "title"] {
        assert!(!svg.contains(part), "{part}");
    }
}
