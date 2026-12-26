//! The logo engine for the browser (ADR-58): `ubn-logo` behind a few WebAssembly exports, without
//! generated bindings. `web/src/lib/logo/wasm.ts` is the other side.
//!
//! Strings cross as UTF-8 in two buffers of this module. The caller asks [`ubn_input`] for room,
//! writes there and calls; then it reads [`ubn_output_len`] bytes at [`ubn_output`]. Memory may
//! grow during a call, so the caller takes its view of the memory after it.
//!
//! - [`ubn_styles`]: the output is one line `id<TAB>name` for each style.
//! - [`ubn_draw`]: the input is `id<LF>name`. The status it returns says what the output is.
//! - [`ubn_font`]: the input is `id<LF>` and the file of a font. A logo that is drawn with a font
//!   which isn't there yet says so with [`MISSING_FONT`]; the caller loads it, hands it over and
//!   draws again. So the fonts are not in the engine, and a visitor loads only those in use.

use std::cell::{Cell, RefCell};

use ubn_logo::{Font, Fonts, LogoError, Style, draw_with};

/// The output is the SVG; [`ubn_width`] and [`ubn_height`] give its size.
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

fn answer(fonts: &Fonts, input: &[u8], seed: u32, slider: f64) -> Answer {
    // The caller encodes with `TextEncoder`, which only writes UTF-8.
    let input = String::from_utf8_lossy(input);
    let (id, name) = input.split_once('\n').unwrap_or((&input, ""));
    let Some(&style) = Style::ALL.iter().find(|style| style.id() == id) else {
        return Answer::refused(UNKNOWN_STYLE, String::new());
    };
    match draw_with(fonts, name, style, u64::from(seed), slider) {
        Ok(logo) => Answer {
            status: DRAWN,
            text: logo.svg(),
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
    let answer =
        INPUT.with_borrow(|input| FONTS.with_borrow(|fonts| answer(fonts, input, seed, slider)));
    SIZE.set((answer.width, answer.height));
    put(answer.text);
    answer.status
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
        let drawn = answer(&Fonts::none(), "groove\nMorra".as_bytes(), 1, 0.5);
        let logo = draw("Morra", Style::Groove, 1, 0.5).unwrap();
        assert_eq!(drawn.status, DRAWN);
        assert_eq!(drawn.text, logo.svg());
        assert_eq!((drawn.width, drawn.height), (logo.width, logo.height));
    }

    #[test]
    fn errors_map_to_a_status() {
        let status = |input: &str| {
            let answer = answer(&Fonts::none(), input.as_bytes(), 1, 0.5);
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
        let ask = |fonts: &Fonts| answer(fonts, "script\nMorra".as_bytes(), 0, 0.5);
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
}
