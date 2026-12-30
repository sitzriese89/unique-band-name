//! The logo engine for the browser (ADR-58): `ubn-logo` behind a few WebAssembly exports, without
//! generated bindings. `web/src/lib/logo/wasm.ts` is the other side.
//!
//! Strings cross as UTF-8 in two buffers of this module. The caller asks [`ubn_input`] for room,
//! writes there and calls; then it reads [`ubn_output_len`] bytes at [`ubn_output`]. Memory may
//! grow during a call, so the caller takes its view of the memory after it.
//!
//! - [`ubn_styles`]: the output is one line `id<TAB>name` for each style.
//! - [`ubn_draw`]: the input is `id<LF>name`. The status it returns says what the output is.
//! - [`ubn_take`]: the input and the statuses are those of [`ubn_draw`]. The output is all that a
//!   visitor can take of that logo, one file a line: `thin` or `fine` (whether lines are too thin
//!   for a print 30 cm wide), then the logo as an SVG file in black, in white and in the colours
//!   of the style, then its small mark in the same three. Slower than a drawing, so it is asked
//!   for the chosen logo only.
//! - [`ubn_font`]: the input is `id<LF>` and the file of a font. A logo that is drawn with a font
//!   which isn't there yet says so with [`MISSING_FONT`]; the caller loads it, hands it over and
//!   draws again. So the fonts are not in the engine, and a visitor loads only those in use.
//!
//! Some names are never drawn (ADR-61), and this is where that is seen to, for every call and
//! before anything else: `ubn-core` knows the words, `ubn-logo` the styles. The same holds for
//! initials that are never drawn as a monogram (ADR-63): the name is drawn with its words only.

use std::cell::{Cell, RefCell};

use ubn_core::{doubtful_number, refused_initials, refused_part};
use ubn_logo::{
    Allowed, Font, Fonts, Ink, Logo, LogoError, MAX_NAME_CHARS, Style, draw_allowed_with,
    draw_mark_with, initials,
};

/// The output is the SVG, or what [`ubn_take`] gives; [`ubn_width`] and [`ubn_height`] give its size.
pub const DRAWN: u32 = 0;
pub const EMPTY_NAME: u32 = 1;
pub const NAME_TOO_LONG: u32 = 2;
/// The output is the character the style has no letter for.
pub const MISSING_LETTER: u32 = 3;
pub const UNKNOWN_STYLE: u32 = 4;
/// The output is the id of the font that [`ubn_font`] has to be called with first.
pub const MISSING_FONT: u32 = 5;
/// No style draws the name. The output is the part of it that is refused, as it was typed.
pub const REFUSED: u32 = 6;
/// This style doesn't draw the name, others do. The output is the number in it that is refused.
pub const REFUSED_NUMBER: u32 = 7;

/// What a call answers.
#[derive(Debug, PartialEq)]
struct Answer {
    status: u32,
    text: String,
    width: f64,
    height: f64,
}

impl Answer {
    fn refused(status: u32, text: String) -> Self {
        Answer {
            status,
            text,
            width: 0.0,
            height: 0.0,
        }
    }
}

fn styles() -> String {
    Style::ALL
        .iter()
        .map(|style| format!("{}\t{}\n", style.id(), style.name()))
        .collect()
}

/// What a call makes of a drawn logo: its output.
type Make = fn(&Fonts, &Order, &Logo) -> Result<String, LogoError>;

/// What a caller asks for.
struct Order<'a> {
    name: &'a str,
    style: Style,
    seed: u32,
    slider: f64,
}

/// The logo for the page.
fn picture(_: &Fonts, _: &Order, logo: &Logo) -> Result<String, LogoError> {
    Ok(logo.svg())
}

/// Everything there is to take of a logo.
fn files(fonts: &Fonts, order: &Order, logo: &Logo) -> Result<String, LogoError> {
    let &Order {
        name,
        style,
        seed,
        slider,
    } = order;
    let mark = draw_mark_with(fonts, name, style, u64::from(seed))?;
    let inks = [Ink::Black, Ink::White, Ink::Of(style)];
    let made = format!("Style {}, seed {seed}", style.name());
    let logos = logo.files(
        inks,
        name,
        &format!("Logo. {made}, slider {:.0} of 100.", slider * 100.0),
    );
    let marks = mark.files(inks, name, &format!("Small mark. {made}."));
    let thin = if logo.has_thin_lines() {
        "thin"
    } else {
        "fine"
    };
    // No file has a line break in it.
    let lines = [thin].into_iter().map(String::from);
    let lines: Vec<String> = lines.chain(logos).chain(marks).collect();
    Ok(lines.join("\n"))
}

fn answer(fonts: &Fonts, input: &[u8], seed: u32, slider: f64, make: Make) -> Answer {
    // The caller encodes with `TextEncoder`, which only writes UTF-8.
    let input = String::from_utf8_lossy(input);
    let (id, name) = input.split_once('\n').unwrap_or((&input, ""));
    let Some(&style) = Style::ALL.iter().find(|style| style.id() == id) else {
        return Answer::refused(UNKNOWN_STYLE, String::new());
    };
    // A longer name is refused for its length.
    if name.trim().chars().count() <= MAX_NAME_CHARS {
        if let Some(part) = refused_part(name) {
            return Answer::refused(REFUSED, part.to_string());
        }
        if let Some(number) = doubtful_number(name).filter(|_| style.is_sharp()) {
            return Answer::refused(REFUSED_NUMBER, number.to_string());
        }
    }
    let order = Order {
        name,
        style,
        seed,
        slider,
    };
    let allowed = Allowed {
        monogram: initials(name).is_some_and(|initials| !refused_initials(&initials)),
    };
    let made = draw_allowed_with(fonts, name, style, u64::from(seed), slider, allowed)
        .and_then(|logo| Ok((make(fonts, &order, &logo)?, logo)));
    match made {
        Ok((text, logo)) => Answer {
            status: DRAWN,
            text,
            width: logo.width,
            height: logo.height,
        },
        Err(LogoError::EmptyName) => Answer::refused(EMPTY_NAME, String::new()),
        Err(LogoError::NameTooLong) => Answer::refused(NAME_TOO_LONG, String::new()),
        Err(LogoError::MissingLetter(c)) => Answer::refused(MISSING_LETTER, c.to_string()),
        Err(LogoError::MissingFont(font)) => Answer::refused(MISSING_FONT, font.id().to_string()),
    }
}

/// Adds a font from `id<LF>` and its file. Says whether it did.
fn add(fonts: &mut Fonts, input: &[u8]) -> bool {
    let mut parts = input.splitn(2, |&b| b == b'\n');
    let (id, file) = (parts.next(), parts.next());
    let font = Font::ALL
        .into_iter()
        .find(|f| id == Some(f.id().as_bytes()));
    font.zip(file)
        .is_some_and(|(font, file)| fonts.add(font, file.to_vec()))
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::none());
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
    static SIZE: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
}

fn put(text: String) {
    OUTPUT.set(text);
}

fn call(seed: u32, slider: f64, make: Make) -> u32 {
    let answer = INPUT
        .with_borrow(|input| FONTS.with_borrow(|fonts| answer(fonts, input, seed, slider, make)));
    SIZE.set((answer.width, answer.height));
    put(answer.text);
    answer.status
}

/// Room for `length` bytes of input, which the next call reads.
#[unsafe(no_mangle)]
pub extern "C" fn ubn_input(length: u32) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(length as usize, 0);
        input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ubn_styles() {
    put(styles());
}

/// Draws the name of the input in its style. Returns one of the statuses above.
#[unsafe(no_mangle)]
pub extern "C" fn ubn_draw(seed: u32, slider: f64) -> u32 {
    call(seed, slider, picture)
}

/// Makes the files to take of the logo that [`ubn_draw`] draws for the same input.
#[unsafe(no_mangle)]
pub extern "C" fn ubn_take(seed: u32, slider: f64) -> u32 {
    call(seed, slider, files)
}

/// Adds the font of the input. Returns 1, or 0 when it is none.
#[unsafe(no_mangle)]
pub extern "C" fn ubn_font() -> u32 {
    INPUT.with_borrow(|input| FONTS.with_borrow_mut(|fonts| u32::from(add(fonts, input))))
}

#[unsafe(no_mangle)]
pub extern "C" fn ubn_output() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn ubn_output_len() -> u32 {
    OUTPUT.with_borrow(|output| output.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn ubn_width() -> f64 {
    SIZE.get().0
}

#[unsafe(no_mangle)]
pub extern "C" fn ubn_height() -> f64 {
    SIZE.get().1
}

#[cfg(test)]
mod tests {
    use super::*;
    use ubn_logo::draw;

    #[test]
    fn style_ids_are_stable() {
        // A published link names a style by its id: an id may be added, never changed.
        assert_eq!(
            styles(),
            "groove\tGroove\nbat-wing\tBat wing\nsplinter\tSplinter\nspearhead\tSpearhead\nrot\tRot\nshards\tShards\nclaw\tClaw\ntree\tTree\ntree-roots\tTree roots\ncut\tCut\nstack\tStack\nscript\tScript\npaper\tPaper\nbubble\tBubble\nbadge\tBadge\n"
        );
    }

    #[test]
    fn a_name_is_drawn_as_the_crate_draws_it() {
        let drawn = answer(&Fonts::none(), "groove\nMorra".as_bytes(), 1, 0.5, picture);
        let logo = draw("Morra", Style::Groove, 1, 0.5).unwrap();
        assert_eq!(drawn.status, DRAWN);
        assert_eq!(drawn.text, logo.svg());
        assert_eq!((drawn.width, drawn.height), (logo.width, logo.height));
    }

    #[test]
    fn errors_map_to_a_status() {
        let status = |input: &str| {
            let answer = answer(&Fonts::none(), input.as_bytes(), 1, 0.5, picture);
            (answer.status, answer.text)
        };
        assert_eq!(status("groove\n  "), (EMPTY_NAME, String::new()));
        assert_eq!(status("groove"), (EMPTY_NAME, String::new()));
        let long = format!("groove\n{}", "a".repeat(101));
        assert_eq!(status(&long), (NAME_TOO_LONG, String::new()));
        assert_eq!(status("groove\nMoЯ"), (MISSING_LETTER, "Я".to_string()));
        assert_eq!(status("thorn\nMorra"), (UNKNOWN_STYLE, String::new()));
    }

    fn status(style: Style, name: &str, make: Make) -> (u32, String) {
        let input = format!("{}\n{name}", style.id());
        let answer = answer(&Fonts::built_in(), input.as_bytes(), 0, 0.5, make);
        (answer.status, answer.text)
    }

    /// The page can't draw one by asking for something else: not a picture of a style, not the
    /// files, and with them not the small mark.
    #[test]
    fn a_refused_name_is_refused_in_every_style_and_by_every_call() {
        for &style in Style::ALL {
            for make in [picture as Make, files] {
                for (name, part) in [
                    ("Hitler", "Hitler"),
                    ("The HITLER's", "HITLER"),
                    ("dead/nazis", "nazis"),
                    ("White Power", "White Power"),
                    ("The Sieg Heil Band", "Sieg Heil"),
                    ("1488", "1488"),
                    ("14/88", "14/88"),
                ] {
                    assert_eq!(status(style, name, make), (REFUSED, part.to_string()));
                }
            }
        }
    }

    /// Neither the surname nor a group of people is a reason by itself.
    #[test]
    fn lynch_before_a_group_of_people_is_refused_for_logos_and_files() {
        for &style in Style::ALL {
            for make in [picture as Make, files] {
                for (name, part) in [
                    ("Lynch Jews", "Lynch Jews"),
                    (
                        "The LYNCH ALL THOSE GYPSIES Band",
                        "LYNCH ALL THOSE GYPSIES",
                    ),
                    ("1-y-n-c-h the Mus.lims", "1-y-n-c-h the Mus.lims"),
                ] {
                    assert_eq!(status(style, name, make), (REFUSED, part.to_string()));
                }
            }
        }
        for name in ["David Lynch", "Lynch Mob", "The Gypsies"] {
            for make in [picture as Make, files] {
                assert_eq!(status(Style::BatWing, name, make).0, DRAWN, "{name}");
            }
        }
    }

    #[test]
    fn a_refused_name_asks_for_no_font() {
        let answer = answer(&Fonts::none(), b"script\nHitler", 0, 0.5, picture);
        assert_eq!(answer.status, REFUSED);
    }

    #[test]
    fn the_numbers_88_and_18_are_drawn_but_not_in_a_sharp_style() {
        for &style in Style::ALL {
            for make in [picture as Make, files] {
                for (name, number) in [("88", "88"), ("Class of '18", "18")] {
                    let (status, text) = status(style, name, make);
                    if style.is_sharp() {
                        assert_eq!((status, text.as_str()), (REFUSED_NUMBER, number));
                    } else {
                        assert_eq!(status, DRAWN, "{} {name}", style.id());
                    }
                }
            }
            for name in ["1988", "1880", "1349"] {
                assert_eq!(status(style, name, picture).0, DRAWN, "{name}");
            }
        }
    }

    /// Unlike a word to include in a generated name (ADR-48).
    #[test]
    fn a_word_that_names_a_group_of_people_is_drawn() {
        for name in ["Gypsies", "The Jews", "Muslims"] {
            assert_eq!(status(Style::BatWing, name, picture).0, DRAWN, "{name}");
        }
    }

    /// A monogram of SS, HH and the like is never made: such a name is drawn with its words.
    #[test]
    fn initials_that_are_a_code_are_drawn_as_words() {
        let fonts = Fonts::built_in();
        let draws = |name: &str, seed: u32, monogram: bool| {
            let allowed = Allowed { monogram };
            let logo = draw_allowed_with(&fonts, name, Style::Badge, seed.into(), 0.5, allowed);
            logo.unwrap().svg()
        };
        let drawn = |name: &str, seed: u32| {
            let input = format!("badge\n{name}");
            answer(&fonts, input.as_bytes(), seed, 0.5, picture).text
        };
        for seed in 0..6 {
            for name in ["Sad Sisters", "Hardly Honest", "Angry Habit"] {
                assert_eq!(drawn(name, seed), draws(name, seed, false), "{name} {seed}");
                assert_ne!(drawn(name, seed), draws(name, seed, true), "{name} {seed}");
            }
            let name = "Pale Hammer";
            assert_eq!(drawn(name, seed), draws(name, seed, true), "{seed}");
            assert_ne!(drawn(name, seed), draws(name, seed, false), "{seed}");
        }
    }

    /// Typed as text a sign is a letter that no style has.
    #[test]
    fn runes_and_swastikas_typed_as_text_are_no_letters() {
        for &style in Style::ALL {
            // All runes, and what stands for a sign in other blocks.
            let runes = '\u{16a0}'..='\u{16f8}';
            for c in runes.chain("卐卍࿕࿖࿗࿘᛭⚡☠☨✠✙⊕⨁☩☬🗲".chars()) {
                let name = format!("A{c}");
                let expected = (MISSING_LETTER, c.to_string());
                assert_eq!(status(style, &name, picture), expected, "{c}");
                assert_eq!(status(style, &name, files), expected, "{c}");
            }
        }
    }

    #[test]
    fn a_style_asks_for_its_font_and_draws_with_it() {
        let mut fonts = Fonts::none();
        let ask = |fonts: &Fonts| answer(fonts, "script\nMorra".as_bytes(), 0, 0.5, picture);
        let missing = ask(&fonts);
        assert_eq!(missing.status, MISSING_FONT);
        assert_eq!(missing.text, "oleoscript");

        assert!(!add(&mut fonts, b"oleoscript\nno font"));
        assert!(!add(&mut fonts, b"times\n"));
        let file = include_bytes!("../../logo/fonts/oleoscript/OleoScript-Bold.ttf");
        assert!(add(&mut fonts, &[b"oleoscript\n", &file[..]].concat()));
        let logo = draw("Morra", Style::Script, 0, 0.5).unwrap();
        assert_eq!(ask(&fonts).text, logo.svg());
    }

    #[test]
    fn the_files_of_a_logo_are_one_a_line() {
        let input = "tree\n  Rock &\u{a0}Roll ".as_bytes();
        let taken = answer(&Fonts::none(), input, 3, 0.5, files);
        assert_eq!(taken.status, DRAWN);
        let lines: Vec<&str> = taken.text.split('\n').collect();
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[0], "fine");
        for (i, svg) in lines[1..].iter().enumerate() {
            assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
            assert!(svg.contains("<title>Rock &amp; Roll</title>"), "{i}");
            let what = if i < 3 {
                "<desc>Logo. Style Tree, seed 3, slider 50 of 100.</desc>"
            } else {
                "<desc>Small mark. Style Tree, seed 3.</desc>"
            };
            assert!(svg.contains(what), "{i}: {}", &svg[..300]);
            let ink = ["fill=\"#000000\"", "fill=\"#ffffff\"", "fill=\"#"][i % 3];
            assert!(svg.contains(ink), "{i}");
        }
        // The same drawing in another colour.
        let logo = draw("Rock & Roll", Style::Tree, 3, 0.5).unwrap();
        assert_eq!((taken.width, taken.height), (logo.width, logo.height));
    }

    #[test]
    fn files_are_refused_as_drawings_are() {
        let status = |input: &[u8]| answer(&Fonts::none(), input, 0, 0.5, files).status;
        assert_eq!(status(b"groove\n "), EMPTY_NAME);
        assert_eq!(status("groove\nMoЯ".as_bytes()), MISSING_LETTER);
        assert_eq!(status(b"script\nMorra"), MISSING_FONT);
    }
}
