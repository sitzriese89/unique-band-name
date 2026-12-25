//! What the metal looks have to be, through the public interface.

use ubn_logo::{Logo, MAX_NAME_CHARS, Style, draw};

mod outline;

const METAL: [Style; 9] = [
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

const ROOTS: [Style; 3] = [Style::DeepRoots, Style::Tree, Style::TreeRoots];

/// The looks of heavy letters pressed into each other, where a gap parts one letter from the
/// next, and may part a piece of a letter from the rest of it.
const PRESSED: [Style; 3] = [Style::Rot, Style::Shards, Style::Claw];

const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];

/// The slider positions of a test that draws very many logos: the root looks take longer, and
/// are drawn only with their most growth.
fn sliders(style: Style) -> &'static [f64] {
    if ROOTS.contains(&style) {
        &SLIDERS[2..]
    } else {
        &SLIDERS
    }
}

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

/// Outer contours turn one way and holes the other.
fn contours(logo: &Logo, outer: bool) -> impl Iterator<Item = &Vec<[f64; 2]>> {
    let largest = logo.layers[0]
        .shape
        .iter()
        .map(|c| area(c))
        .fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
    logo.layers[0]
        .shape
        .iter()
        .filter(move |c| (area(c) * largest > 0.0) == outer)
}

#[test]
fn the_same_input_gives_the_same_svg() {
    for style in METAL {
        let svg = |seed, slider| drawn("Mörk Tånd", style, seed, slider).svg();
        for slider in SLIDERS {
            assert_eq!(svg(7, slider), svg(7, slider), "{}", style.id());
        }
        assert_ne!(svg(1, 0.5), svg(2, 0.5), "another seed");
        assert_ne!(svg(1, 0.0), svg(1, 1.0), "another slider");
    }
}

/// FNV-1a, as `tests/logo.rs` pins long SVGs.
fn print(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn pinned_logos_are_drawn_as_before() {
    let pinned = [
        (Style::BatWing, "Morra", 1, 0.5, 0x4b8a_45ae_72fb_8f78),
        (Style::Splinter, "Café Größe", 2, 1.0, 0xadb5_9a77_ee9e_a96e),
        (
            Style::Spearhead,
            "Fall & Rise of the 1000 Suns",
            3,
            0.75,
            0x069f_07d4_0ba0_f126,
        ),
        (Style::Rot, "Morra", 1, 0.5, 0xf656_5e46_34f8_4510),
        (
            Style::Shards,
            "Ivelune 8 Bit",
            2,
            1.0,
            0x6d7b_e3cd_6f13_ea9c,
        ),
        (Style::Claw, "Mörk Tånd", 3, 0.75, 0x66f4_43dd_8499_fc62),
        (Style::DeepRoots, "Morra", 1, 0.5, 0x63f3_dbaf_9327_ef9f),
        (Style::Tree, "Dead Ground", 2, 0.75, 0xd2a1_d08f_edc2_7108),
        (
            Style::TreeRoots,
            "Glass Moss",
            3,
            1.0,
            0xaec7_53c9_b64b_c0fb,
        ),
    ];
    for (style, name, seed, slider, expected) in pinned {
        let svg = drawn(name, style, seed, slider).svg();
        assert_eq!(print(&svg), expected, "{}: {:#x}", style.id(), print(&svg));
    }
}

#[test]
fn every_character_draws() {
    for style in METAL {
        for c in LETTERS.chars() {
            for &slider in sliders(style) {
                let name = c.to_string();
                outline::check(&drawn(&name, style, 1, slider), &name);
            }
        }
    }
}

#[test]
fn every_letter_and_digit_is_one_piece() {
    for style in METAL.into_iter().filter(|s| !PRESSED.contains(s)) {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
            // One seed of the root looks: they take longer to draw in a test build.
            let seeds = if ROOTS.contains(&style) { 1 } else { 2 };
            let all = (0..seeds).flat_map(|seed| sliders(style).iter().map(move |&x| (seed, x)));
            for (seed, slider) in all {
                // Small beside large letters too, where the pen is finest.
                for (name, letters) in [(c.to_string(), 1), (format!("Mo the{c} Mo"), 8)] {
                    let logo = drawn(&name, style, seed, slider);
                    let parts = contours(&logo, true).count();
                    assert!(
                        parts <= letters,
                        "{} {name:?} seed {seed} slider {slider}: {parts} parts",
                        style.id()
                    );
                }
            }
        }
    }
}

/// Every letter is one piece with its blades, so more pieces than letters means that
/// something floats free. Some letters and signs are of parts; names with them are left out.
#[test]
fn nothing_floats_free() {
    for style in METAL.into_iter().filter(|s| !PRESSED.contains(s)) {
        // The root looks draw more and take longer in a test build.
        let last = if ROOTS.contains(&style) { 28 } else { 70 };
        for seed in 20..last {
            let name = ubn_core::generate_name(seed);
            let name = name.as_str();
            if !name.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
                continue;
            }
            let letters = name.chars().filter(|c| *c != ' ').count();
            for &slider in sliders(style) {
                let what = format!("{} {name:?} (seed {seed}, slider {slider})", style.id());
                let logo = drawn(name, style, seed, slider);
                outline::check(&logo, &what);
                let parts = contours(&logo, true).count();
                assert!(
                    parts <= letters,
                    "{what}: {parts} parts of {letters} letters"
                );
            }
        }
    }
}

/// How far the nearest point of another contour is from a point of `piece`.
fn near(piece: &[[f64; 2]], others: &[&Vec<[f64; 2]>]) -> f64 {
    let to_edge = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9);
        let t = t.clamp(0.0, 1.0);
        (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
    };
    let mut best = f64::MAX;
    for other in others {
        for i in 0..other.len() {
            let (a, b) = (other[i], other[(i + 1) % other.len()]);
            for &p in piece {
                best = best.min(to_edge(p, a, b));
            }
        }
    }
    best
}

/// Where letters are pressed together, a piece is a letter or what the gap of a letter in front
/// cuts off one: no crumb, and no farther from the rest than the gap is wide. A drop is one with
/// its letter.
#[test]
fn pressed_letters_leave_no_crumbs_and_nothing_free() {
    for style in PRESSED {
        for seed in 20..45 {
            let name = ubn_core::generate_name(seed);
            let name = name.as_str();
            // A line of its own for a small word stands apart from the others.
            if name.split(' ').count() > 1 || !name.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            for slider in SLIDERS {
                let what = format!("{} {name:?} (seed {seed}, slider {slider})", style.id());
                let logo = drawn(name, style, seed, slider);
                outline::check(&logo, &what);
                let pieces: Vec<_> = contours(&logo, true).collect();
                for (i, piece) in pieces.iter().enumerate() {
                    // Of the square of the height of a letter, 500 units. A piece as large
                    // as a letter may stand by itself.
                    let size = area(piece).abs() / (500.0 * 500.0);
                    assert!(size > 0.008, "{what}: a crumb");
                    if size > 0.15 {
                        continue;
                    }
                    let mut others = pieces.clone();
                    others.remove(i);
                    assert!(
                        near(piece, &others) < 0.09 * 500.0,
                        "{what}: a piece floats free"
                    );
                }
            }
        }
    }
}

/// One letter or digit is one piece, drops and all.
#[test]
fn a_pressed_letter_by_itself_is_one_piece() {
    for style in PRESSED {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
            for (seed, slider) in (0..2).flat_map(|seed| SLIDERS.map(|x| (seed, x))) {
                let logo = drawn(&c.to_string(), style, seed, slider);
                let parts = contours(&logo, true).count();
                assert_eq!(parts, 1, "{} {c} seed {seed} slider {slider}", style.id());
            }
        }
    }
}

/// The counters of D, O, P, 4, 6, 9 and & too, each on its own.
#[test]
fn heavy_counters_stay_open() {
    for style in PRESSED.into_iter().chain(ROOTS) {
        for (c, holes) in "ABDOPR4689&".chars().zip([1, 2, 1, 1, 1, 1, 1, 1, 2, 1, 1]) {
            for slider in SLIDERS {
                let logo = drawn(&format!("M{c}M"), style, 1, slider);
                let pixel = logo.width / 160.0;
                let open = contours(&logo, false)
                    .filter(|c| area(c).abs() > pixel * pixel)
                    .count();
                assert!(
                    open >= holes,
                    "{} {c} slider {slider}: {open} holes",
                    style.id()
                );
            }
        }
    }
}

/// The slider still does something in its last quarter.
#[test]
fn the_end_of_the_slider_changes_the_drawing() {
    for style in PRESSED.into_iter().chain(ROOTS) {
        for name in ["Morra", "Gesishel", "Fox"] {
            let (a, b) = (
                cells(&drawn(name, style, 1, 0.75)),
                cells(&drawn(name, style, 1, 1.0)),
            );
            let either = a.iter().zip(&b).filter(|(a, b)| **a || **b).count();
            let one = a.iter().zip(&b).filter(|(a, b)| a != b).count();
            let part = one as f64 / either as f64;
            assert!(part > 0.2, "{} {name}: {part:.2}", style.id());
        }
    }
}

/// The counters of A, B, R and 8, wide enough to be seen when the logo is 200 pixels wide.
#[test]
fn holes_stay_open() {
    let name = "BARBA 88";
    for style in METAL {
        for seed in 0..6 {
            for slider in SLIDERS {
                let logo = drawn(name, style, seed, slider);
                let pixel = logo.width / 200.0;
                let open = contours(&logo, false)
                    .filter(|c| area(c).abs() > 2.0 * pixel * pixel)
                    .count();
                // Two for each B and 8, one for each A and the R.
                assert!(
                    open >= 11,
                    "{} seed {seed} slider {slider}: {open} holes",
                    style.id()
                );
            }
        }
    }
}

#[test]
fn names_of_one_and_of_a_hundred_characters() {
    let long = "The Hollow Kings Asleep Under Cold Rain ".repeat(3);
    for style in METAL {
        for name in [
            "X",
            "I",
            "7",
            "'",
            &long[..MAX_NAME_CHARS],
            &"W".repeat(if ROOTS.contains(&style) { 30 } else { 100 }),
        ] {
            for &slider in sliders(style) {
                let logo = drawn(name, style, 4, slider);
                outline::check(&logo, name);
                assert!(logo.width > 0.0 && logo.height > 0.0, "{name}");
            }
        }
    }
}

/// Roots only add ink. A letter once fell away with what grew around it.
#[test]
fn roots_cost_no_letter() {
    let ink = |logo: &Logo| logo.layers[0].shape.iter().map(|c| area(c)).sum::<f64>();
    for style in ROOTS {
        for (name, seed) in [
            ("Nine Lanterns", 314),
            ("Winter Mill", 5),
            ("Morra", 2),
            ("Pale Furrow", 9),
            ("Old Field", 16),
        ] {
            let (bare, grown) = (drawn(name, style, seed, 0.0), drawn(name, style, seed, 0.5));
            let share = ink(&grown).abs() / ink(&bare).abs();
            assert!(share > 1.0, "{} {name}: {share:.2}", style.id());
        }
    }
}

/// Which of the cells of a grid over the logo have ink at their middle.
fn cells(logo: &Logo) -> Vec<bool> {
    const WIDE: usize = 48;
    const HIGH: usize = 24;
    let inside = |x: f64, y: f64| {
        let mut turns = false;
        for c in &logo.layers[0].shape {
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                if (a[1] <= y) != (b[1] <= y)
                    && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
                {
                    turns = !turns;
                }
            }
        }
        turns
    };
    (0..WIDE * HIGH)
        .map(|i| {
            let x = ((i % WIDE) as f64 + 0.5) / WIDE as f64;
            let y = ((i / WIDE) as f64 + 0.5) / HIGH as f64;
            inside(x * logo.width, y * logo.height)
        })
        .collect()
}

/// Seen as coarse grids, any two of six seeds in a row differ in much of their ink.
#[test]
fn six_seeds_in_a_row_differ_at_a_glance() {
    for style in METAL {
        for name in ["Morra", "Gesishel", "Lime Gravity"] {
            let six: Vec<Vec<bool>> = (6..12)
                .map(|seed| cells(&drawn(name, style, seed, 0.5)))
                .collect();
            for (i, a) in six.iter().enumerate() {
                for (j, b) in six.iter().enumerate().skip(i + 1) {
                    let either = a.iter().zip(b).filter(|(a, b)| **a || **b).count();
                    let one = a.iter().zip(b).filter(|(a, b)| a != b).count();
                    let part = one as f64 / either as f64;
                    assert!(
                        part > 0.25,
                        "{} {name}: seeds {} and {} differ in only {part:.2}",
                        style.id(),
                        i + 6,
                        j + 6
                    );
                }
            }
        }
    }
}
