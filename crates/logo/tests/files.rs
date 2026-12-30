//! What a visitor takes away, through the public interface: the SVG files and the small mark.

use ubn_logo::{Fonts, Ink, Logo, LogoError, Style, draw, draw_mark_with, mark_letter};

mod outline;

fn file(logo: &Logo, ink: Ink, title: &str) -> String {
    let [file] = logo.files([ink], title, "A <b>logo</b> & more");
    file
}

/// The tags of a file, in their order.
fn tags(svg: &str) -> Vec<&str> {
    let tags = svg.split('<').skip(1);
    tags.map(|tag| tag.split([' ', '>']).next().unwrap())
        .collect()
}

#[test]
fn a_file_has_only_shapes_a_title_and_a_description() {
    for &style in Style::ALL {
        let logo = draw("Rock & Roll", style, 2, 0.5).unwrap();
        for ink in [Ink::Black, Ink::White, Ink::Of(style)] {
            let svg = file(&logo, ink, "Rock & Roll");
            let tags = tags(&svg);
            let (head, shapes) = tags.split_at(5);
            assert_eq!(head, ["svg", "title", "/title", "desc", "/desc"]);
            let (end, paths) = shapes.split_last().unwrap();
            assert_eq!(*end, "/svg");
            assert_eq!(paths.len(), logo.layers.len());
            assert!(paths.iter().all(|t| *t == "path"), "{tags:?}");
            for part in ["currentColor", "href", "url(", "style", "font", "\n"] {
                assert!(!svg.contains(part), "{}: {part}", style.id());
            }
            // The one address in it is the name of the format.
            assert_eq!(svg.matches("http").count(), 1);
        }
    }
}

#[test]
fn a_file_has_the_shapes_of_the_page_and_a_size() {
    for &style in Style::ALL {
        let logo = draw("Morra", style, 1, 0.5).unwrap();
        let data = |svg: &str| -> Vec<String> {
            let parts = svg.split(" d=\"").skip(1);
            parts
                .map(|d| d.split('"').next().unwrap().to_string())
                .collect()
        };
        let svg = file(&logo, Ink::Of(style), "Morra");
        assert_eq!(data(&svg), data(&logo.svg()), "{}", style.id());
        let (w, h) = (logo.width.round(), logo.height.round());
        assert!(svg.starts_with(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">"
        )));
    }
}

#[test]
fn title_and_description_are_escaped() {
    let logo = draw("Morra", Style::Groove, 1, 0.5).unwrap();
    let svg = file(
        &logo,
        Ink::Black,
        "A<B & </title><script>x</script>\u{0}\tC",
    );
    assert!(svg.contains(
        "<title>A&lt;B &amp; &lt;/title&gt;&lt;script&gt;x&lt;/script&gt; C</title>\
         <desc>A &lt;b&gt;logo&lt;/b&gt; &amp; more</desc>"
    ));
    assert_eq!(tags(&svg)[..5], ["svg", "title", "/title", "desc", "/desc"]);
}

#[test]
fn the_letter_of_the_mark() {
    for (name, letter) in [
        ("Morra", "M"),
        ("morra", "M"),
        ("1349", "1"),
        ("3 Doors Down", "3"),
        ("„Thé Moor“", "T"),
        ("...And Oceans", "A"),
        ("(ölgod)", "Ö"),
        ("O\u{308}lgod", "Ö"),
        ("ßtorm", "ẞ"),
        ("$uicide", "$"),
        ("!!!", "!"),
        (" & ", "&"),
    ] {
        assert_eq!(mark_letter(name).as_deref(), Some(letter), "{name}");
    }
    assert_eq!(mark_letter("  "), None);
}

/// Left, top, right and bottom of everything drawn.
fn frame(logo: &Logo) -> [f64; 4] {
    let points = logo.layers.iter().flat_map(|l| l.shape.iter().flatten());
    points.fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |[l, t, r, b], &[x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)],
    )
}

#[test]
fn the_mark_is_a_letter_in_the_middle_of_a_square() {
    let fonts = Fonts::built_in();
    let letters = ('A'..='Z').map(String::from);
    for name in letters.chain(["1349", "!!!", "-", "$"].map(String::from)) {
        for &style in Style::ALL {
            let what = format!("{name} in {}", style.id());
            let mark = draw_mark_with(&fonts, &name, style, 2).unwrap();
            outline::check(&mark, &what);
            assert_eq!(mark.width, mark.height, "{what}");
            let [left, top, right, bottom] = frame(&mark);
            let side = mark.width;
            assert!((left + right - side).abs() < 0.01 * side, "{what}");
            assert!((top + bottom - side).abs() < 0.01 * side, "{what}");
            let margin = left.min(top) / side;
            assert!((margin - 1.0 / 16.0).abs() < 1e-6, "{what}: {margin}");
        }
    }
}

#[test]
fn the_mark_is_the_letter_alone_at_the_readable_end() {
    let fonts = Fonts::built_in();
    // Badge has a mark of its own (tests/badge.rs).
    let own = [Style::Stack, Style::Badge];
    for &style in Style::ALL.iter().filter(|s| !own.contains(s)) {
        let shape = |logo: &Logo| {
            logo.layers
                .iter()
                .map(|l| l.shape.len())
                .collect::<Vec<_>>()
        };
        let mark = draw_mark_with(&fonts, "...morra two", style, 5).unwrap();
        let letter = draw("M", style, 5, 0.0).unwrap();
        assert_eq!(shape(&mark), shape(&letter), "{}", style.id());
    }
}

/// Stack picks its font by the length of the lines too.
#[test]
fn the_mark_of_a_stack_has_the_font_of_the_logo() {
    for name in ["Fall & Rise of the 1000 Suns", "Morra", "Fog"] {
        for seed in 0..12 {
            // Without a font, the error names the one that is asked for.
            let asked = |result: Result<Logo, LogoError>| result.unwrap_err();
            let none = Fonts::none();
            let logo = ubn_logo::draw_with(&none, name, Style::Stack, seed, 0.5);
            let mark = draw_mark_with(&none, name, Style::Stack, seed);
            assert_eq!(asked(mark), asked(logo), "{name} {seed}");
        }
    }
}
