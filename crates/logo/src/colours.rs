//! The colours of a downloaded logo: black, white, or those of its style.
//!
//! A file has no background, so nobody knows what a logo will stand on. The colours that a name is
//! read by (letters, lines and papers) are therefore of a middle brightness, which stands out from
//! black and from white. A shadow is dark, so that the letters stand out from it.

use crate::{Role, Style};

/// Red, green and blue.
pub type Colour = [u8; 3];

/// What a file is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Black,
    White,
    /// The colours of a style.
    Of(Style),
}

/// The colours of a style by the role of a layer. A style without such a layer has none for it.
struct Palette {
    letter: Colour,
    /// The first line inside the letters, the second and so on.
    lines: &'static [Colour],
    shadow: Option<Colour>,
    papers: &'static [Colour],
}

/// A style that is one shape has one colour.
const fn one(letter: Colour) -> Palette {
    Palette {
        letter,
        lines: &[],
        shadow: None,
        papers: &[],
    }
}

const fn shaded(letter: Colour, shadow: Colour) -> Palette {
    Palette {
        shadow: Some(shadow),
        ..one(letter)
    }
}

fn palette(style: Style) -> Palette {
    match style {
        // The stripes of a seventies record sleeve.
        Style::Groove => Palette {
            lines: &[[0xdc, 0x70, 0x18], [0x1f, 0x8c, 0x84], [0xb0, 0x86, 0x14]],
            ..one([0xc8, 0x2f, 0x2f])
        },
        // Night violet.
        Style::BatWing => one([0x84, 0x64, 0xc4]),
        // Split wood.
        Style::Splinter => one([0xb0, 0x6c, 0x2c]),
        // Cold steel.
        Style::Spearhead => one([0x5c, 0x7f, 0xa8]),
        // Slime.
        Style::Rot => one([0x6f, 0x8f, 0x1e]),
        // Ice.
        Style::Shards => one([0x1f, 0x8f, 0xb4]),
        // Blood.
        Style::Claw => one([0xcc, 0x1f, 0x24]),
        // Moss.
        Style::Tree => one([0x4a, 0x8a, 0x4e]),
        // Clay.
        Style::TreeRoots => one([0xb4, 0x5a, 0x3c]),
        // Ash.
        Style::Cut => one([0x7c, 0x84, 0x8c]),
        Style::Stack => shaded([0xe0, 0x4a, 0x1c], [0x3a, 0x12, 0x4e]),
        Style::Script => shaded([0xdc, 0x3a, 0x6c], [0x0e, 0x40, 0x54]),
        Style::Paper => Palette {
            papers: &[[0xd0, 0x3a, 0x2c], [0x2a, 0x78, 0xb8]],
            ..one([0xa8, 0x82, 0x10])
        },
        Style::Bubble => shaded([0xd8, 0x44, 0xb4], [0x32, 0x1c, 0x82]),
        // The red of a rubber stamp, faded.
        Style::Badge => one([0xb8, 0x4c, 0x5c]),
    }
}

impl Ink {
    /// The colour of each layer, from the roles of the layers in their order.
    pub(crate) fn fills(self, roles: impl Iterator<Item = Role>) -> Vec<Colour> {
        let style = match self {
            Ink::Black => return roles.map(|_| [0; 3]).collect(),
            Ink::White => return roles.map(|_| [255; 3]).collect(),
            Ink::Of(style) => palette(style),
        };
        let (mut lines, mut papers) = (style.lines.iter().cycle(), style.papers.iter().cycle());
        roles
            .map(|role| {
                let own = match role {
                    Role::Letter => None,
                    Role::Line => lines.next().copied(),
                    Role::Shadow => style.shadow,
                    Role::Paper => papers.next().copied(),
                };
                own.unwrap_or(style.letter)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw;

    /// The relative luminance of WCAG 2.
    fn light(colour: Colour) -> f64 {
        let [r, g, b] = colour.map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                libm::pow((v + 0.055) / 1.055, 2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(a: Colour, b: Colour) -> f64 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The roles of a logo of each style with their colours, over all builds.
    fn coloured() -> impl Iterator<Item = (String, Role, Colour)> {
        Style::ALL.iter().flat_map(|&style| {
            (0..6).flat_map(move |seed| {
                let logo = draw("Morra Two", style, seed, 1.0).unwrap();
                let roles: Vec<Role> = logo.layers.iter().map(|l| l.role).collect();
                let fills = Ink::Of(style).fills(roles.iter().copied());
                let what = move |(i, (role, fill))| (format!("{} {i}", style.id()), role, fill);
                roles.into_iter().zip(fills).enumerate().map(what)
            })
        })
    }

    #[test]
    fn what_a_name_is_read_by_stands_out_on_black_and_on_white() {
        for (what, role, colour) in coloured() {
            if role != Role::Shadow {
                assert!(contrast(colour, [0; 3]) >= 3.5, "{what} on black");
                assert!(contrast(colour, [255; 3]) >= 3.0, "{what} on white");
            }
        }
    }

    #[test]
    fn letters_stand_out_from_their_shadow() {
        let mut shadows = 0;
        for style in Style::ALL {
            let style = palette(*style);
            if let Some(shadow) = style.shadow {
                shadows += 1;
                assert!(contrast(style.letter, shadow) >= 2.5);
            }
        }
        assert_eq!(shadows, 3);
        for (what, role, _) in coloured().filter(|c| c.1 == Role::Shadow) {
            assert!(
                ["stack", "script", "bubble"]
                    .iter()
                    .any(|s| what.starts_with(s)),
                "{what}: a {role:?} without a colour of its own"
            );
        }
    }

    #[test]
    fn layers_side_by_side_differ() {
        for style in Style::ALL {
            let logo = draw("Morra Two", *style, 2, 1.0).unwrap();
            let fills = Ink::Of(*style).fills(logo.layers.iter().map(|l| l.role));
            for (i, fill) in fills.iter().enumerate() {
                assert!(!fills[..i].contains(fill), "{}: {fills:?}", style.id());
            }
        }
    }

    #[test]
    fn black_and_white_are_one_colour() {
        let roles = [Role::Letter, Role::Shadow, Role::Paper];
        assert_eq!(Ink::Black.fills(roles.into_iter()), [[0; 3]; 3]);
        assert_eq!(Ink::White.fills(roles.into_iter()), [[255; 3]; 3]);
    }
}
