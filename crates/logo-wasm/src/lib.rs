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

use std::cell::{Cell, RefCell};

use ubn_logo::{Font, Fonts, Ink, Logo, LogoError, Style, draw_mark_with, draw_with};

/// The output is the SVG, or what [`ubn_take`] gives; [`ubn_width`] and [`ubn_height`] give its size.
pub const DRAWN: u32 = 0;
pub const EMPTY_NAME: u32 = 1;
pub const NAME_TOO_LONG: u32 = 2;
/// The output is the character the style has no letter for.
pub const MISSING_LETTER: u32 = 3;
pub const UNKNOWN_STYLE: u32 = 4;
/// The output is the id of the font that [`ubn_font`] has to be called with first.
pub const MISSING_FONT: u32 = 5;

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
    let order = Order {
        name,
        style,
        seed,
        slider,
    };
    let made = draw_with(fonts, name, style, u64::from(seed), slider)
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
            "groove\tGroove\nbat-wing\tBat wing\nsplinter\tSplinter\nspearhead\tSpearhead\nrot\tRot\nshards\tShards\nclaw\tClaw\ntree\tTree\ntree-roots\tTree roots\nstack\tStack\nscript\tScript\npaper\tPaper\nbubble\tBubble\n"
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
