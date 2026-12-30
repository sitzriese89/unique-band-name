//! What the styles from open fonts have to be, through the public interface.

use ubn_logo::{Fonts, Logo, LogoError, MAX_NAME_CHARS, Role, Style, draw, draw_mark_with};
use unicode_normalization::UnicodeNormalization;

mod outline;

const FROM_FONTS: [Style; 5] = [
    Style::Stack,
    Style::Script,
    Style::Paper,
    Style::Bubble,
    Style::Badge,
];

const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];

/// The square of the height of a letter.
const LETTER: f64 = 500.0 * 500.0;

/// One of every character that Groove draws (`tests/logo.rs`).
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
    &+-_=.,:;!?'\"’‘“”–—…/\\()#*%$\
    ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ\
    ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŖŗŘřŚśŞşŠšȘșŢţŤťȚțŪūŮůŰűŲųŸŹźŻżŽžẞ";

fn drawn(name: &str, style: Style, seed: u64, slider: f64) -> Logo {
    draw(name, style, seed, slider).unwrap_or_else(|e| panic!("{} {name:?}: {e}", style.id()))
}

fn area(contour: &[[f64; 2]]) -> f64 {
    let n = contour.len();
    (0..n)
        .map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// FNV-1a, as `tests/logo.rs` pins long SVGs.
fn print(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn the_same_input_gives_the_same_svg() {
    for style in FROM_FONTS {
        let svg = |seed, slider| drawn("Mörk Tånd", style, seed, slider).svg();
        for slider in SLIDERS {
            assert_eq!(svg(7, slider), svg(7, slider), "{}", style.id());
        }
        assert_ne!(svg(1, 0.5), svg(2, 0.5), "another seed");
        assert_ne!(svg(1, 0.0), svg(1, 1.0), "another slider");
    }
}

/// Every font is in one of them. A change of the drawing changes these on purpose.
#[test]
fn pinned_logos_are_drawn_as_before() {
    let long = "Fall & Rise of the 1000 Suns";
    let pinned = [
        (Style::Stack, "Morra", 0, 0.5, 0x0da9_c3e6_d0a8_48db),
        (Style::Stack, long, 1, 1.0, 0x52d9_7aa8_21ca_926f),
        (Style::Stack, "Café Größe", 2, 0.75, 0x0625_6da6_15a6_5e2e),
        (Style::Stack, "Mörk Tånd", 3, 0.0, 0x5176_3aec_8c3a_02af),
        (Style::Script, "Café Größe", 0, 0.5, 0x905b_12c6_0b75_15c7),
        (Style::Script, long, 3, 1.0, 0x256f_2546_b246_ac8f),
        (Style::Paper, "Mörk Tånd", 2, 0.5, 0x88eb_db89_8df9_385a),
        (Style::Paper, long, 3, 1.0, 0xf240_3ca2_6ed9_aee5),
        (Style::Bubble, "Café Größe", 0, 0.5, 0x1658_3750_7a89_979e),
        (Style::Bubble, long, 1, 1.0, 0x9f01_48d4_8c39_7cde),
        // An emblem above the type, between it, in a ring, and the type alone.
        (Style::Badge, "Café Fox", 0, 0.5, 0xb47d_d1fa_0351_4b45),
        (Style::Badge, long, 1, 1.0, 0xfcce_ac81_677a_8abd),
        (Style::Badge, long, 2, 0.0, 0x967c_e23f_2f8c_145d),
        (Style::Badge, "Mörk Tånd", 3, 0.5, 0xb044_6bba_9f49_1162),
    ];
    let mut wrong = Vec::new();
    for (style, name, seed, slider, expected) in pinned {
        let is = print(&drawn(name, style, seed, slider).svg());
        if is != expected {
            wrong.push(format!("{} {name:?} {seed}: {is:#x}", style.id()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Twelve seeds have every build with every font of the style that it is drawn in.
#[test]
fn every_character_draws_in_every_font() {
    for style in FROM_FONTS {
        for c in LETTERS.chars() {
            for seed in 0..12 {
                let name = c.to_string();
                let what = format!("{c} in {}, seed {seed}", style.id());
                outline::check(&drawn(&name, style, seed, 0.5), &what);
            }
        }
    }
}

/// An accent is not lost where the font has no such letter.
#[test]
fn an_accented_letter_is_not_drawn_as_its_base() {
    for style in FROM_FONTS {
        for (accented, base) in "ĀĂĄĆČĎĐĒĘĚĞĶĽŁŃŅŇŐŔŘŚȘŤȚŪŮŰŲŹŻŽōőčłđ"
            .chars()
            .zip("AAACCDDEEEGKLLNNNORRSSTTUUUUZZZoocld".chars())
        {
            for seed in 0..12 {
                let svg = |c: char| drawn(&c.to_string(), style, seed, 0.5).svg();
                assert_ne!(svg(accented), svg(base), "{accented} in {}", style.id());
            }
        }
    }
}

#[test]
fn a_letter_typed_in_two_parts_is_the_letter() {
    for style in FROM_FONTS {
        let svg = |name| drawn(name, style, 1, 0.5).svg();
        assert_eq!(svg("Mo\u{308}rk"), svg("Mörk"), "{}", style.id());
    }
}

/// They refuse what the styles with letters of their own refuse, though a font may have it.
#[test]
fn a_letter_the_style_lacks_is_named() {
    for style in FROM_FONTS {
        for (name, missing) in [("Жar", 'Ж'), ("Rós 東", '東'), ("A<B", '<'), ("x@y", '@')] {
            let error = draw(name, style, 1, 0.5).unwrap_err();
            assert_eq!(error, LogoError::MissingLetter(missing), "{name}");
        }
    }
}

/// Outlines that are sound, in the layers of the style, and nothing small left by a cut.
fn check(logo: &Logo, style: Style, what: &str) {
    outline::check(logo, what);
    for layer in &logo.layers {
        let least = match (style, layer.role) {
            // Dots and other small signs are letters too.
            (_, Role::Letter) => 0.0015,
            (_, Role::Paper) => 0.004,
            (_, Role::Shadow) => 0.006,
            (_, Role::Line) => panic!("{what}: a layer of lines"),
        };
        for contour in &layer.shape {
            let size = area(contour) / LETTER;
            assert!(!(0.0..least).contains(&size), "{what}: a crumb of {size}");
        }
    }
}

/// 100 names of the site's generator at each setting.
#[test]
fn no_outline_is_broken_and_no_crumb_is_left() {
    for style in FROM_FONTS {
        for seed in 0..100 {
            let name = ubn_core::generate_name(seed);
            for slider in SLIDERS {
                let what = format!("{} {} {seed} {slider}", style.id(), name.as_str());
                check(&drawn(name.as_str(), style, seed, slider), style, &what);
            }
        }
    }
}

#[test]
fn very_short_and_very_long_names() {
    for style in FROM_FONTS {
        for name in [
            "X",
            "O",
            "7",
            "...",
            "&",
            "of the",
            &"W".repeat(40),
            &"ab ".repeat(33),
        ] {
            for slider in SLIDERS {
                for seed in 0..6 {
                    let what = format!("{name:?} in {} {seed} {slider}", style.id());
                    outline::check(&drawn(name, style, seed, slider), &what);
                }
            }
        }
        assert!(draw(&"a".repeat(MAX_NAME_CHARS), style, 1, 1.0).is_ok());
    }
}

#[test]
fn any_seed_draws() {
    for style in FROM_FONTS {
        for seed in [u64::MAX, u64::MAX - 5] {
            outline::check(&drawn("Morra", style, seed, 0.5), style.id());
        }
    }
}

/// Whether a point is dark or light, over the whole box of the logo.
fn picture(logo: &Logo) -> Vec<bool> {
    const SIDE: usize = 48;
    let inside = |x: f64, y: f64| {
        let mut turns = 0;
        for c in logo.layers.iter().flat_map(|l| &l.shape) {
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                if (a[1] <= y) != (b[1] <= y) {
                    let at = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    if at > x {
                        turns += if b[1] > a[1] { 1 } else { -1 };
                    }
                }
            }
        }
        turns != 0
    };
    let place = |i: usize, far: f64| (i as f64 + 0.5) / SIDE as f64 * far;
    (0..SIDE * SIDE)
        .map(|i| inside(place(i % SIDE, logo.width), place(i / SIDE, logo.height)))
        .collect()
}

#[test]
fn six_seeds_in_a_row_are_six_different_logos() {
    for style in FROM_FONTS {
        for name in ["Morra", "Blood Under Oceans"] {
            let pictures: Vec<Vec<bool>> = (0..6)
                .map(|seed| picture(&drawn(name, style, seed, 0.5)))
                .collect();
            for (i, a) in pictures.iter().enumerate() {
                for (j, b) in pictures.iter().enumerate().skip(i + 1) {
                    let other = a.iter().zip(b).filter(|(a, b)| a != b).count();
                    let share = other as f64 / a.len() as f64;
                    let what = format!("{name} in {}: seeds {i} and {j}", style.id());
                    assert!(share > 0.15, "{what} differ in {share:.2} of the picture");
                }
            }
        }
    }
}

#[test]
fn the_layers_have_the_roles_an_export_can_colour() {
    let roles = |style| {
        let logo = drawn("Blood Under Oceans", style, 2, 0.5);
        logo.layers.iter().map(|l| l.role).collect::<Vec<Role>>()
    };
    for style in [Style::Stack, Style::Script, Style::Bubble] {
        assert_eq!(roles(style), [Role::Letter, Role::Shadow], "{}", style.id());
    }
    assert_eq!(
        roles(Style::Paper),
        [Role::Paper, Role::Paper, Role::Letter]
    );
}

/// Whether a ring stands around the small mark of Badge: two circles around its middle, one close
/// inside the other.
fn ringed_mark(name: &str) -> bool {
    let logo = draw_mark_with(&Fonts::built_in(), name, Style::Badge, 0)
        .unwrap_or_else(|e| panic!("{name:?}: {e}"));
    let [x, y] = [logo.width / 2.0, logo.height / 2.0];
    let circles: Vec<f64> = logo
        .layers
        .iter()
        .flat_map(|layer| &layer.shape)
        .filter_map(|contour| {
            let (mut least, mut most) = (f64::MAX, 0.0_f64);
            for p in contour {
                let radius = (p[0] - x).hypot(p[1] - y);
                (least, most) = (least.min(radius), most.max(radius));
            }
            (most - least < 0.01 * most).then_some(most)
        })
        .collect();
    let within = |outer: f64| circles.iter().any(|&r| r < 0.99 * outer && r > 0.7 * outer);
    circles.iter().any(|&outer| within(outer))
}

/// A ring around an accented letter that the plain one must not have would make a cross in a ring
/// of a Ť. A letter that is no plain one with accents, as an Æ or an Ø, has no ring.
#[test]
fn an_accent_gives_no_letter_of_the_small_mark_a_ring() {
    assert!(ringed_mark("O") && ringed_mark("7") && !ringed_mark("T") && !ringed_mark("A"));
    let accented = LETTERS
        .chars()
        .filter(|c| !c.is_ascii() && c.is_alphabetic());
    let mut wrong = Vec::new();
    // A Q with two dots is one letter only as two characters.
    let typed = accented
        .flat_map(|c| [c.to_string(), c.to_string().nfd().collect()])
        .chain(["Q\u{308}".to_string(), "T\u{30C}".to_string()]);
    for name in typed {
        let base = name.nfd().next().unwrap_or_default();
        let expected = base.is_ascii() && ringed_mark(&base.to_ascii_uppercase().to_string());
        if ringed_mark(&name) != expected {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
