//! The emblems of Badge (ADR-63): things drawn for this project with one pen, and the words of a
//! name that lead to each. The list is by hand and names every form of a word it knows.
//!
//! An emblem is drawn on a square of 200, y down, with a line 8.5 to 11 wide, so that it still reads
//! at 32 pixels. No emblem has a cross, a ring around crossing bars, rays that bend or a bolt (ADR-61):
//! a logo of a thunder shows a cloud, and there is no anchor, snowflake, gear or hammer.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::pen::Pen;
use crate::shape::Shape;

/// A thing that a word of a name can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emblem(usize);

struct Art {
    /// Never changes once published: the list of the maintainer's marks names it.
    id: &'static str,
    /// The words that lead to it, in lowercase and without accents, with their other forms.
    words: &'static str,
    draw: fn(&mut Pen),
}

/// Sorted as the generator's words are frequent: the things it names most come first.
const ART: [Art; 44] = [
    Art {
        id: "sun",
        words: "sun suns sunny sunnier sunshine sunrise sunburn summer summers morning mornings dawn",
        draw: sun,
    },
    Art {
        id: "waves",
        words: "sea seas ocean oceans river rivers water waters swim swims swam swimming drown drowns \
                drowned harbor harbour tide tides wave waves",
        draw: waves,
    },
    Art {
        id: "moon",
        words: "moon moons moonlight night nights midnight tonight",
        draw: moon,
    },
    Art {
        id: "steps",
        words: "dance dances danced dancing dancer dancers feet barefoot footprint footprints",
        draw: steps,
    },
    Art {
        id: "cloud",
        words: "cloud clouds rain rains rainy shower showers storm storms thunder weather sky skies",
        draw: cloud,
    },
    Art {
        id: "robot",
        words: "robot robots machine machines",
        draw: robot,
    },
    Art {
        id: "flame",
        words: "fire fires flame flames burn burns burned burnt burning ash ashes furnace",
        draw: flame,
    },
    Art {
        id: "lemon",
        words: "lemon lemons lemonade lime limes zest",
        draw: lemon,
    },
    Art {
        id: "radio",
        words: "radio radios static",
        draw: radio,
    },
    Art {
        id: "planet",
        words: "planet planets satellite satellites gravity",
        draw: planet,
    },
    Art {
        id: "flower",
        words: "flower flowers garden gardens bloom blooms blossom rose roses marigold",
        draw: flower,
    },
    Art {
        id: "heart",
        words: "heart hearts love loves loved lover lovers",
        draw: heart,
    },
    Art {
        id: "microphone",
        words: "sing sings sang sung singing singer singers song songs",
        draw: microphone,
    },
    Art {
        id: "crown",
        words: "crown crowns king kings queen queens",
        draw: crown,
    },
    Art {
        id: "ghost",
        words: "ghost ghosts haunt haunts haunted",
        draw: ghost,
    },
    Art {
        id: "sparkle",
        words: "star stars stardust starlight glitter glitters",
        draw: sparkle,
    },
    Art {
        id: "house",
        words: "house houses home homes",
        draw: house,
    },
    Art {
        id: "cup",
        words: "coffee cup cups tea",
        draw: cup,
    },
    Art {
        id: "mountain",
        words: "mountain mountains avalanche avalanches hill hills",
        draw: mountain,
    },
    Art {
        id: "column",
        words: "ruin ruins collapse collapsed",
        draw: column,
    },
    Art {
        id: "telephone",
        words: "telephone telephones phone phones call calls",
        draw: telephone,
    },
    Art {
        id: "egg",
        words: "breakfast egg eggs",
        draw: egg,
    },
    Art {
        id: "clock",
        words: "clock clocks time times hour hours past",
        draw: clock,
    },
    Art {
        id: "bed",
        words: "sleep sleeps slept sleeping sleepless bed beds",
        draw: bed,
    },
    Art {
        id: "fox",
        words: "fox foxes",
        draw: fox,
    },
    Art {
        id: "pot",
        words: "kitchen kitchens dinner",
        draw: pot,
    },
    Art {
        id: "bird",
        words: "bird birds sparrow sparrows",
        draw: bird,
    },
    Art {
        id: "scales",
        words: "justice scales",
        draw: scales,
    },
    Art {
        id: "balloons",
        words: "balloon balloons parade parades party parties birthday",
        draw: balloons,
    },
    Art {
        id: "parachute",
        words: "parachute parachutes",
        draw: parachute,
    },
    Art {
        id: "eye",
        words: "eye eyes watching",
        draw: eye,
    },
    Art {
        id: "cat",
        words: "cat cats",
        draw: cat,
    },
    Art {
        id: "diamond",
        words: "diamond diamonds",
        draw: diamond,
    },
    Art {
        id: "sunglasses",
        words: "sunglasses",
        draw: sunglasses,
    },
    Art {
        id: "key",
        words: "key keys hotel motel",
        draw: key,
    },
    Art {
        id: "umbrella",
        words: "umbrella umbrellas",
        draw: umbrella,
    },
    Art {
        id: "piano",
        words: "piano pianos",
        draw: piano,
    },
    Art {
        id: "cherries",
        words: "cherry cherries",
        draw: cherries,
    },
    Art {
        id: "mirror",
        words: "mirror mirrors",
        draw: mirror,
    },
    Art {
        id: "tree",
        words: "tree trees forest orchard",
        draw: tree,
    },
    Art {
        id: "bell",
        words: "bell bells",
        draw: bell,
    },
    Art {
        id: "envelope",
        words: "letter letters postcard postcards mail",
        draw: envelope,
    },
    Art {
        id: "door",
        words: "door doors",
        draw: door,
    },
    Art {
        id: "train",
        words: "train trains",
        draw: train,
    },
];

impl Emblem {
    pub fn all() -> impl Iterator<Item = Emblem> {
        (0..ART.len()).map(Emblem)
    }

    pub fn id(self) -> &'static str {
        ART[self.0].id
    }

    /// The words that lead to it.
    pub fn words(self) -> impl Iterator<Item = &'static str> {
        ART[self.0].words.split_whitespace()
    }

    fn of_word(word: &str) -> Option<Emblem> {
        Emblem::all().find(|emblem| emblem.words().any(|listed| listed == word))
    }

    /// The drawing on its square of 200, with a line `line` wide.
    pub(super) fn shape(self, line: f64) -> Shape {
        let mut pen = Pen::new(line);
        (ART[self.0].draw)(&mut pen);
        pen.shape()
    }
}

/// A word as it is listed: lowercase, without accents and without a possessive `'s`.
fn listed(word: &str) -> String {
    let mut word: String = word
        .nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        .map(|c| {
            if matches!(c, '’' | '‘' | '´' | '`') {
                '\''
            } else {
                c
            }
        })
        .collect();
    word = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string();
    let bare = word.strip_suffix("'s").map(str::len);
    if let Some(length) = bare {
        word.truncate(length);
    }
    word
}

/// The emblems of a name, the one of its last word first: in "Cherry Telephone" the telephone is
/// the thing and the cherry says which. A name without such a word has none, and no emblem is
/// ever picked for it.
pub fn emblems_in(name: &str) -> Vec<Emblem> {
    let parted =
        |c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '/' | '&' | '+' | '_');
    let mut found: Vec<Emblem> = Vec::new();
    for word in name.split(parted).rev() {
        if let Some(emblem) = Emblem::of_word(&listed(word))
            && !found.contains(&emblem)
        {
            found.push(emblem);
        }
    }
    found
}

// The drawings. A point is (x, y) on a square of 200.

fn sun(p: &mut Pen) {
    p.arc(100.0, 128.0, 46.0, 180.0, 360.0);
    p.line(&[(18.0, 128.0), (182.0, 128.0)]);
    p.line(&[(46.0, 152.0), (154.0, 152.0)]);
    p.line(&[(72.0, 176.0), (128.0, 176.0)]);
    p.line(&[(100.0, 60.0), (100.0, 30.0)]);
    p.line(&[(58.0, 76.0), (40.0, 52.0)]);
    p.line(&[(142.0, 76.0), (160.0, 52.0)]);
    p.line(&[(38.0, 104.0), (14.0, 92.0)]);
    p.line(&[(162.0, 104.0), (186.0, 92.0)]);
}

fn waves(p: &mut Pen) {
    for y in [62.0, 104.0, 146.0] {
        p.curve(&[
            (16.0, y + 10.0),
            (44.0, y - 12.0),
            (72.0, y + 10.0),
            (100.0, y - 12.0),
            (128.0, y + 10.0),
            (156.0, y - 12.0),
            (184.0, y + 10.0),
        ]);
    }
}

fn moon(p: &mut Pen) {
    p.crescent((92.0, 106.0, 76.0), (126.0, 80.0, 66.0));
    p.sparkle(150.0, 62.0, 24.0);
    p.dot(172.0, 120.0, 7.0);
    p.dot(122.0, 28.0, 7.0);
}

fn steps(p: &mut Pen) {
    // Two bare footprints, one ahead of the other: a sole, a heel and three toes.
    for (x, y, way) in [(64.0, 116.0, -1.0), (136.0, 58.0, 1.0)] {
        let at = |dx: f64, dy: f64| (x + way * dx, y + dy);
        p.smooth_fill(&[
            at(2.0, -16.0),
            at(24.0, -6.0),
            at(22.0, 16.0),
            at(12.0, 34.0),
            at(14.0, 52.0),
            at(2.0, 66.0),
            at(-12.0, 56.0),
            at(-10.0, 36.0),
            at(-20.0, 14.0),
            at(-18.0, -8.0),
        ]);
        for (dx, dy, r) in [(16.0, -36.0, 10.0), (-4.0, -40.0, 8.0), (-21.0, -32.0, 6.5)] {
            let (tx, ty) = at(dx, dy);
            p.dot(tx, ty, r);
        }
    }
}

fn cloud(p: &mut Pen) {
    p.curve(&[
        (52.0, 120.0),
        (24.0, 108.0),
        (30.0, 80.0),
        (60.0, 74.0),
        (70.0, 46.0),
        (102.0, 32.0),
        (134.0, 46.0),
        (144.0, 66.0),
        (172.0, 72.0),
        (178.0, 102.0),
        (152.0, 120.0),
    ]);
    p.line(&[(52.0, 120.0), (152.0, 120.0)]);
    for x in [62.0, 104.0, 146.0] {
        p.line(&[(x, 144.0), (x - 14.0, 174.0)]);
    }
}

fn robot(p: &mut Pen) {
    p.rounded(40.0, 56.0, 160.0, 158.0, 22.0);
    p.line(&[(100.0, 56.0), (100.0, 32.0)]);
    p.dot(100.0, 24.0, 11.0);
    p.circle(73.0, 96.0, 13.0);
    p.circle(127.0, 96.0, 13.0);
    p.line(&[(74.0, 132.0), (126.0, 132.0)]);
    p.line(&[(20.0, 92.0), (20.0, 122.0)]);
    p.line(&[(180.0, 92.0), (180.0, 122.0)]);
}

fn flame(p: &mut Pen) {
    p.blob(&[
        (100.0, 20.0),
        (112.0, 56.0),
        (146.0, 86.0),
        (158.0, 128.0),
        (138.0, 164.0),
        (100.0, 178.0),
        (62.0, 164.0),
        (42.0, 130.0),
        (50.0, 94.0),
        (66.0, 76.0),
        (74.0, 100.0),
        (88.0, 82.0),
        (86.0, 48.0),
    ]);
    p.curve(&[
        (100.0, 106.0),
        (120.0, 134.0),
        (116.0, 154.0),
        (100.0, 162.0),
        (84.0, 154.0),
        (80.0, 134.0),
        (100.0, 106.0),
    ]);
}

fn lemon(p: &mut Pen) {
    // A lemon on its side, turned up to the right, with its two ends.
    p.blob(&[
        (28.0, 148.0),
        (44.0, 130.0),
        (56.0, 98.0),
        (88.0, 74.0),
        (128.0, 68.0),
        (154.0, 72.0),
        (174.0, 66.0),
        (170.0, 88.0),
        (168.0, 118.0),
        (150.0, 150.0),
        (116.0, 172.0),
        (78.0, 172.0),
        (50.0, 164.0),
        (30.0, 170.0),
    ]);
    p.blob(&[(106.0, 52.0), (86.0, 28.0), (50.0, 26.0), (68.0, 52.0)]);
    p.line(&[(106.0, 52.0), (118.0, 66.0)]);
    p.dot(82.0, 128.0, 5.0);
    p.dot(100.0, 146.0, 5.0);
    p.dot(72.0, 148.0, 5.0);
}

fn radio(p: &mut Pen) {
    p.rounded(20.0, 70.0, 180.0, 168.0, 16.0);
    p.line(&[(52.0, 70.0), (148.0, 26.0)]);
    p.circle(70.0, 119.0, 27.0);
    p.dot(70.0, 119.0, 7.0);
    p.line(&[(122.0, 100.0), (158.0, 100.0)]);
    p.line(&[(122.0, 120.0), (158.0, 120.0)]);
    p.dot(132.0, 146.0, 8.0);
    p.dot(156.0, 146.0, 8.0);
}

fn planet(p: &mut Pen) {
    // The ring passes behind the upper half and before the lower one.
    p.ring_behind(100.0, 102.0, 90.0, 27.0, -18.0, 52.0);
    p.dot(160.0, 40.0, 7.0);
    p.sparkle(42.0, 46.0, 20.0);
}

fn flower(p: &mut Pen) {
    for k in 0..5 {
        let turn = f64::to_radians(-90.0 + 72.0 * f64::from(k));
        let (sin, cos) = (libm::sin(turn), libm::cos(turn));
        p.circle(100.0 + 34.0 * cos, 72.0 + 34.0 * sin, 23.0);
    }
    p.clear_disc(100.0, 72.0, 25.0);
    p.circle(100.0, 72.0, 18.0);
    p.curve(&[(100.0, 130.0), (104.0, 156.0), (100.0, 186.0)]);
    p.blob(&[
        (101.0, 172.0),
        (122.0, 150.0),
        (152.0, 148.0),
        (134.0, 170.0),
    ]);
}

fn heart(p: &mut Pen) {
    p.blob(&[
        (100.0, 62.0),
        (120.0, 38.0),
        (150.0, 32.0),
        (176.0, 52.0),
        (178.0, 86.0),
        (158.0, 116.0),
        (128.0, 144.0),
        (100.0, 174.0),
        (72.0, 144.0),
        (42.0, 116.0),
        (22.0, 86.0),
        (24.0, 52.0),
        (50.0, 32.0),
        (80.0, 38.0),
    ]);
    p.curve(&[(46.0, 76.0), (52.0, 60.0), (66.0, 52.0)]);
}

fn microphone(p: &mut Pen) {
    p.rounded(72.0, 22.0, 128.0, 118.0, 28.0);
    p.curve(&[
        (50.0, 84.0),
        (56.0, 118.0),
        (76.0, 138.0),
        (100.0, 144.0),
        (124.0, 138.0),
        (144.0, 118.0),
        (150.0, 84.0),
    ]);
    p.line(&[(100.0, 144.0), (100.0, 176.0)]);
    p.line(&[(70.0, 178.0), (130.0, 178.0)]);
    p.line(&[(88.0, 52.0), (112.0, 52.0)]);
    p.line(&[(88.0, 74.0), (112.0, 74.0)]);
}

fn crown(p: &mut Pen) {
    p.outline(&[
        (36.0, 150.0),
        (24.0, 62.0),
        (68.0, 100.0),
        (100.0, 44.0),
        (132.0, 100.0),
        (176.0, 62.0),
        (164.0, 150.0),
    ]);
    p.line(&[(38.0, 174.0), (162.0, 174.0)]);
    p.dot(24.0, 50.0, 11.0);
    p.dot(100.0, 32.0, 11.0);
    p.dot(176.0, 50.0, 11.0);
}

fn ghost(p: &mut Pen) {
    p.curve(&[
        (46.0, 176.0),
        (46.0, 130.0),
        (46.0, 84.0),
        (58.0, 46.0),
        (100.0, 26.0),
        (142.0, 46.0),
        (154.0, 84.0),
        (154.0, 130.0),
        (154.0, 176.0),
    ]);
    p.curve(&[
        (46.0, 176.0),
        (64.0, 158.0),
        (82.0, 176.0),
        (100.0, 158.0),
        (118.0, 176.0),
        (136.0, 158.0),
        (154.0, 176.0),
    ]);
    p.oval_filled(80.0, 90.0, 10.0, 15.0);
    p.oval_filled(120.0, 90.0, 10.0, 15.0);
}

fn sparkle(p: &mut Pen) {
    p.sparkle(86.0, 108.0, 78.0);
    p.sparkle(152.0, 48.0, 36.0);
    p.dot(160.0, 150.0, 8.0);
}

fn house(p: &mut Pen) {
    p.line(&[(18.0, 98.0), (100.0, 30.0), (182.0, 98.0)]);
    p.line(&[(44.0, 82.0), (44.0, 172.0), (156.0, 172.0), (156.0, 82.0)]);
    p.line(&[(84.0, 172.0), (84.0, 122.0), (116.0, 122.0), (116.0, 172.0)]);
    p.line(&[(142.0, 64.0), (142.0, 36.0)]);
}

fn cup(p: &mut Pen) {
    p.line(&[(36.0, 88.0), (152.0, 88.0)]);
    p.curve(&[
        (40.0, 88.0),
        (44.0, 124.0),
        (60.0, 150.0),
        (94.0, 158.0),
        (128.0, 150.0),
        (144.0, 124.0),
        (148.0, 88.0),
    ]);
    p.curve(&[
        (147.0, 98.0),
        (172.0, 96.0),
        (178.0, 118.0),
        (164.0, 132.0),
        (138.0, 136.0),
    ]);
    p.line(&[(32.0, 178.0), (156.0, 178.0)]);
    for x in [72.0, 112.0] {
        p.curve(&[
            (x, 66.0),
            (x + 10.0, 52.0),
            (x - 4.0, 36.0),
            (x + 6.0, 22.0),
        ]);
    }
}

fn mountain(p: &mut Pen) {
    p.line(&[(14.0, 164.0), (78.0, 50.0), (118.0, 120.0)]);
    p.line(&[(98.0, 92.0), (134.0, 68.0), (188.0, 164.0)]);
    p.line(&[(14.0, 164.0), (188.0, 164.0)]);
    p.line(&[
        (56.0, 89.0),
        (68.0, 102.0),
        (80.0, 90.0),
        (92.0, 103.0),
        (101.0, 91.0),
    ]);
}

fn column(p: &mut Pen) {
    // A fluted column that broke off, on its base.
    p.line(&[
        (58.0, 156.0),
        (58.0, 54.0),
        (74.0, 66.0),
        (90.0, 28.0),
        (108.0, 62.0),
        (122.0, 48.0),
        (122.0, 156.0),
    ]);
    p.line(&[(80.0, 88.0), (80.0, 134.0)]);
    p.line(&[(100.0, 84.0), (100.0, 134.0)]);
    p.line(&[(44.0, 156.0), (136.0, 156.0)]);
    p.line(&[(30.0, 180.0), (150.0, 180.0)]);
    p.outline(&[
        (146.0, 118.0),
        (176.0, 108.0),
        (188.0, 144.0),
        (158.0, 154.0),
    ]);
}

fn telephone(p: &mut Pen) {
    p.blob(&[
        (20.0, 78.0),
        (26.0, 46.0),
        (60.0, 30.0),
        (100.0, 27.0),
        (140.0, 30.0),
        (174.0, 46.0),
        (180.0, 78.0),
        (146.0, 80.0),
        (138.0, 56.0),
        (100.0, 52.0),
        (62.0, 56.0),
        (54.0, 80.0),
    ]);
    p.outline(&[(56.0, 96.0), (144.0, 96.0), (172.0, 176.0), (28.0, 176.0)]);
    p.circle(100.0, 136.0, 25.0);
    p.dot(100.0, 136.0, 8.0);
    p.line(&[(80.0, 74.0), (80.0, 94.0)]);
    p.line(&[(120.0, 74.0), (120.0, 94.0)]);
}

fn egg(p: &mut Pen) {
    p.blob(&[
        (52.0, 40.0),
        (96.0, 24.0),
        (130.0, 44.0),
        (170.0, 58.0),
        (182.0, 102.0),
        (158.0, 132.0),
        (150.0, 168.0),
        (106.0, 178.0),
        (72.0, 154.0),
        (30.0, 144.0),
        (18.0, 104.0),
        (36.0, 76.0),
    ]);
    p.circle(100.0, 100.0, 34.0);
    p.curve(&[(84.0, 94.0), (88.0, 86.0), (97.0, 82.0)]);
}

fn clock(p: &mut Pen) {
    // An alarm clock.
    p.circle(100.0, 108.0, 62.0);
    p.line(&[(100.0, 72.0), (100.0, 108.0), (128.0, 122.0)]);
    p.line(&[(56.0, 152.0), (38.0, 178.0)]);
    p.line(&[(144.0, 152.0), (162.0, 178.0)]);
    p.curve(&[(22.0, 68.0), (30.0, 34.0), (64.0, 26.0)]);
    p.curve(&[(178.0, 68.0), (170.0, 34.0), (136.0, 26.0)]);
}

fn bed(p: &mut Pen) {
    p.line(&[(20.0, 46.0), (20.0, 172.0)]);
    p.line(&[(20.0, 140.0), (180.0, 140.0), (180.0, 172.0)]);
    p.curve(&[(180.0, 140.0), (178.0, 104.0), (150.0, 92.0), (88.0, 92.0)]);
    p.line(&[(88.0, 92.0), (88.0, 140.0)]);
    p.rounded(36.0, 100.0, 76.0, 126.0, 12.0);
    p.sparkle(150.0, 46.0, 22.0);
    p.dot(116.0, 60.0, 7.0);
}

fn fox(p: &mut Pen) {
    let half: [(f64, f64); 6] = [
        (100.0, 62.0),
        (70.0, 58.0),
        (20.0, 18.0),
        (26.0, 112.0),
        (72.0, 150.0),
        (100.0, 184.0),
    ];
    p.mirrored_outline(&half);
    for way in [-1.0, 1.0] {
        let x = |d: f64| 100.0 + way * d;
        p.line(&[(x(74.0), 112.0), (x(38.0), 112.0), (x(14.0), 150.0)]);
        p.fill(&[(x(44.0), 92.0), (x(20.0), 102.0), (x(34.0), 106.0)]);
        p.line(&[(x(66.0), 40.0), (x(50.0), 62.0)]);
    }
    p.fill(&[(86.0, 166.0), (114.0, 166.0), (100.0, 184.0)]);
}

fn pot(p: &mut Pen) {
    p.line(&[(46.0, 92.0), (46.0, 150.0)]);
    p.curve(&[
        (46.0, 150.0),
        (52.0, 166.0),
        (70.0, 172.0),
        (100.0, 172.0),
        (130.0, 172.0),
        (148.0, 166.0),
        (154.0, 150.0),
    ]);
    p.line(&[(154.0, 150.0), (154.0, 92.0)]);
    p.line(&[(36.0, 90.0), (164.0, 90.0)]);
    p.curve(&[
        (48.0, 88.0),
        (68.0, 70.0),
        (100.0, 64.0),
        (132.0, 70.0),
        (152.0, 88.0),
    ]);
    p.dot(100.0, 54.0, 11.0);
    p.line(&[(18.0, 108.0), (44.0, 108.0)]);
    p.line(&[(156.0, 108.0), (182.0, 108.0)]);
    for x in [68.0, 132.0] {
        p.curve(&[(x, 46.0), (x - 9.0, 34.0), (x + 5.0, 20.0)]);
    }
}

fn bird(p: &mut Pen) {
    // A small bird that sits, seen from the side.
    p.curve(&[
        (18.0, 52.0),
        (52.0, 80.0),
        (68.0, 62.0),
        (100.0, 36.0),
        (132.0, 46.0),
        (142.0, 70.0),
    ]);
    p.curve(&[
        (142.0, 70.0),
        (146.0, 116.0),
        (122.0, 144.0),
        (86.0, 148.0),
        (52.0, 128.0),
        (30.0, 86.0),
        (18.0, 52.0),
    ]);
    p.line(&[(140.0, 62.0), (176.0, 72.0), (144.0, 84.0)]);
    p.curve(&[(56.0, 92.0), (80.0, 120.0), (116.0, 112.0)]);
    p.dot(116.0, 66.0, 8.0);
    p.line(&[(88.0, 148.0), (88.0, 178.0)]);
    p.line(&[(114.0, 144.0), (114.0, 178.0)]);
    p.line(&[(56.0, 178.0), (156.0, 178.0)]);
}

fn scales(p: &mut Pen) {
    // The beam lies on the top of the stand, not across it.
    p.line(&[(36.0, 40.0), (164.0, 40.0)]);
    p.line(&[(100.0, 40.0), (100.0, 172.0)]);
    p.line(&[(62.0, 176.0), (138.0, 176.0)]);
    for x in [42.0, 158.0] {
        p.line(&[(x - 26.0, 116.0), (x, 46.0), (x + 26.0, 116.0)]);
        p.curve(&[
            (x - 30.0, 116.0),
            (x - 18.0, 134.0),
            (x, 138.0),
            (x + 18.0, 134.0),
            (x + 30.0, 116.0),
        ]);
        p.line(&[(x - 30.0, 116.0), (x + 30.0, 116.0)]);
    }
}

fn balloons(p: &mut Pen) {
    p.oval(70.0, 66.0, 36.0, 44.0, -8.0);
    p.oval(138.0, 80.0, 32.0, 40.0, 10.0);
    p.fill(&[(74.0, 108.0), (66.0, 122.0), (84.0, 121.0)]);
    p.fill(&[(132.0, 118.0), (122.0, 130.0), (138.0, 132.0)]);
    p.curve(&[(75.0, 120.0), (84.0, 142.0), (80.0, 164.0), (98.0, 188.0)]);
    p.curve(&[
        (130.0, 130.0),
        (118.0, 150.0),
        (114.0, 170.0),
        (98.0, 188.0),
    ]);
}

fn parachute(p: &mut Pen) {
    p.arc(100.0, 88.0, 78.0, 180.0, 360.0);
    p.curve(&[(22.0, 88.0), (48.0, 74.0), (74.0, 88.0)]);
    p.curve(&[(74.0, 88.0), (100.0, 74.0), (126.0, 88.0)]);
    p.curve(&[(126.0, 88.0), (152.0, 74.0), (178.0, 88.0)]);
    for x in [22.0, 74.0] {
        p.line(&[(x, 88.0), (94.0, 156.0)]);
    }
    for x in [126.0, 178.0] {
        p.line(&[(x, 88.0), (106.0, 156.0)]);
    }
    p.rounded(86.0, 156.0, 114.0, 182.0, 5.0);
}

fn eye(p: &mut Pen) {
    p.curve(&[
        (14.0, 106.0),
        (52.0, 70.0),
        (100.0, 58.0),
        (148.0, 70.0),
        (186.0, 106.0),
    ]);
    p.curve(&[
        (14.0, 106.0),
        (52.0, 142.0),
        (100.0, 154.0),
        (148.0, 142.0),
        (186.0, 106.0),
    ]);
    p.circle(100.0, 106.0, 30.0);
    p.dot(100.0, 106.0, 12.0);
    for (x, y, to_x, to_y) in [
        (56.0, 62.0, 44.0, 40.0),
        (100.0, 46.0, 100.0, 22.0),
        (144.0, 62.0, 156.0, 40.0),
    ] {
        p.line(&[(x, y), (to_x, to_y)]);
    }
}

fn cat(p: &mut Pen) {
    let half: [(f64, f64); 8] = [
        (100.0, 60.0),
        (68.0, 64.0),
        (38.0, 30.0),
        (34.0, 90.0),
        (26.0, 122.0),
        (44.0, 156.0),
        (72.0, 170.0),
        (100.0, 174.0),
    ];
    p.mirrored_outline(&half);
    p.oval_filled(72.0, 112.0, 8.0, 12.0);
    p.oval_filled(128.0, 112.0, 8.0, 12.0);
    p.fill(&[(91.0, 132.0), (109.0, 132.0), (100.0, 143.0)]);
    p.curve(&[
        (84.0, 154.0),
        (92.0, 158.0),
        (100.0, 146.0),
        (108.0, 158.0),
        (116.0, 154.0),
    ]);
    for way in [-1.0, 1.0] {
        let x = |d: f64| 100.0 + way * d;
        p.line(&[(x(54.0), 138.0), (x(92.0), 130.0)]);
        p.line(&[(x(54.0), 150.0), (x(90.0), 156.0)]);
    }
}

fn diamond(p: &mut Pen) {
    p.outline(&[
        (56.0, 40.0),
        (144.0, 40.0),
        (184.0, 88.0),
        (100.0, 178.0),
        (16.0, 88.0),
    ]);
    p.line(&[(16.0, 88.0), (184.0, 88.0)]);
    p.line(&[(56.0, 40.0), (74.0, 88.0), (100.0, 178.0)]);
    p.line(&[(144.0, 40.0), (126.0, 88.0), (100.0, 178.0)]);
    p.line(&[(74.0, 88.0), (100.0, 40.0), (126.0, 88.0)]);
}

fn sunglasses(p: &mut Pen) {
    for way in [-1.0, 1.0] {
        let x = |d: f64| 100.0 + way * d;
        p.fill(&[
            (x(12.0), 82.0),
            (x(80.0), 82.0),
            (x(78.0), 108.0),
            (x(64.0), 130.0),
            (x(40.0), 132.0),
            (x(20.0), 116.0),
        ]);
        p.outline(&[
            (x(12.0), 82.0),
            (x(80.0), 82.0),
            (x(78.0), 108.0),
            (x(64.0), 130.0),
            (x(40.0), 132.0),
            (x(20.0), 116.0),
        ]);
        p.line(&[(x(80.0), 84.0), (x(94.0), 60.0)]);
        p.clear_line(&[(x(34.0), 96.0), (x(52.0), 92.0)], 7.0);
    }
    p.curve(&[(88.0, 90.0), (100.0, 78.0), (112.0, 90.0)]);
}

fn key(p: &mut Pen) {
    p.circle(100.0, 52.0, 34.0);
    p.circle(100.0, 52.0, 12.0);
    p.line(&[(100.0, 86.0), (100.0, 182.0)]);
    p.line(&[(100.0, 150.0), (134.0, 150.0)]);
    p.line(&[(100.0, 176.0), (126.0, 176.0)]);
}

fn umbrella(p: &mut Pen) {
    p.arc(100.0, 100.0, 80.0, 180.0, 360.0);
    for x in [20.0, 60.0, 100.0, 140.0] {
        p.curve(&[(x, 100.0), (x + 20.0, 88.0), (x + 40.0, 100.0)]);
    }
    p.line(&[(100.0, 100.0), (100.0, 164.0)]);
    p.curve(&[(100.0, 164.0), (96.0, 182.0), (80.0, 184.0), (72.0, 170.0)]);
    p.line(&[(100.0, 20.0), (100.0, 8.0)]);
}

fn piano(p: &mut Pen) {
    p.rounded(18.0, 48.0, 182.0, 152.0, 8.0);
    for x in [59.0, 100.0, 141.0] {
        p.line(&[(x, 48.0), (x, 152.0)]);
    }
    for x in [59.0, 100.0, 141.0] {
        p.fill(&[
            (x - 13.0, 48.0),
            (x + 13.0, 48.0),
            (x + 13.0, 108.0),
            (x - 13.0, 108.0),
        ]);
    }
}

fn cherries(p: &mut Pen) {
    p.circle(56.0, 146.0, 33.0);
    p.circle(138.0, 154.0, 30.0);
    p.curve(&[(58.0, 112.0), (74.0, 66.0), (114.0, 22.0)]);
    p.curve(&[(136.0, 122.0), (132.0, 70.0), (114.0, 22.0)]);
    p.blob(&[(116.0, 24.0), (146.0, 16.0), (186.0, 36.0), (152.0, 56.0)]);
    p.curve(&[(38.0, 142.0), (44.0, 130.0), (56.0, 124.0)]);
    p.curve(&[(122.0, 150.0), (127.0, 140.0), (137.0, 135.0)]);
}

fn mirror(p: &mut Pen) {
    p.oval(100.0, 74.0, 52.0, 60.0, 0.0);
    p.oval(100.0, 74.0, 36.0, 44.0, 0.0);
    p.rounded(87.0, 136.0, 113.0, 188.0, 12.0);
    p.curve(&[(80.0, 66.0), (86.0, 50.0), (100.0, 42.0)]);
}

fn tree(p: &mut Pen) {
    p.blob(&[
        (100.0, 18.0),
        (132.0, 30.0),
        (142.0, 58.0),
        (170.0, 82.0),
        (160.0, 116.0),
        (128.0, 130.0),
        (100.0, 124.0),
        (72.0, 130.0),
        (40.0, 116.0),
        (30.0, 82.0),
        (58.0, 58.0),
        (68.0, 30.0),
    ]);
    // One branch on one side only: a branch on each would end the trunk in three prongs.
    p.line(&[(100.0, 54.0), (100.0, 184.0)]);
    p.line(&[(100.0, 104.0), (126.0, 82.0)]);
    p.line(&[(62.0, 184.0), (138.0, 184.0)]);
}

fn bell(p: &mut Pen) {
    p.curve(&[
        (34.0, 146.0),
        (52.0, 126.0),
        (56.0, 84.0),
        (70.0, 50.0),
        (100.0, 38.0),
        (130.0, 50.0),
        (144.0, 84.0),
        (148.0, 126.0),
        (166.0, 146.0),
    ]);
    p.line(&[(34.0, 148.0), (166.0, 148.0)]);
    p.circle(100.0, 26.0, 11.0);
    p.arc(100.0, 158.0, 18.0, 0.0, 180.0);
}

fn envelope(p: &mut Pen) {
    p.rounded(18.0, 50.0, 182.0, 156.0, 10.0);
    p.line(&[(24.0, 58.0), (100.0, 112.0), (176.0, 58.0)]);
    p.line(&[(24.0, 150.0), (72.0, 100.0)]);
    p.line(&[(176.0, 150.0), (128.0, 100.0)]);
}

fn door(p: &mut Pen) {
    p.curve(&[
        (48.0, 76.0),
        (62.0, 40.0),
        (100.0, 22.0),
        (138.0, 40.0),
        (152.0, 76.0),
    ]);
    p.line(&[(48.0, 76.0), (48.0, 178.0)]);
    p.line(&[(152.0, 76.0), (152.0, 178.0)]);
    p.line(&[(24.0, 180.0), (176.0, 180.0)]);
    p.rounded(72.0, 70.0, 128.0, 108.0, 14.0);
    p.dot(128.0, 134.0, 9.0);
}

fn train(p: &mut Pen) {
    p.rounded(46.0, 22.0, 154.0, 146.0, 28.0);
    p.rounded(66.0, 48.0, 134.0, 90.0, 6.0);
    p.dot(72.0, 118.0, 9.0);
    p.dot(128.0, 118.0, 9.0);
    p.line(&[(66.0, 150.0), (42.0, 184.0)]);
    p.line(&[(134.0, 150.0), (158.0, 184.0)]);
    p.line(&[(56.0, 168.0), (144.0, 168.0)]);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::geom::bounds;

    fn ids(name: &str) -> Vec<&'static str> {
        emblems_in(name).into_iter().map(Emblem::id).collect()
    }

    #[test]
    fn a_word_leads_to_its_emblem_in_every_form() {
        for (name, id) in [
            ("Sun", "sun"),
            ("Two Suns", "sun"),
            ("SUNNY SIDE", "sun"),
            ("The Sun's Out", "sun"),
            ("Sun’s Out", "sun"),
            ("Foxes", "fox"),
            ("Foxes at Bay", "fox"),
            ("Cherries, Please!", "cherries"),
            ("Haunted", "ghost"),
            ("Phóne", "telephone"),
            ("Moon-Flight", "moon"),
            ("Weekend/Ruins", "column"),
        ] {
            assert_eq!(ids(name), [id], "{name}");
        }
    }

    /// The thing of the last word first: it is what the name is about.
    #[test]
    fn a_name_with_two_things_has_two_emblems() {
        assert_eq!(ids("Cherry Telephone"), ["telephone", "cherries"]);
        assert_eq!(ids("Fox & Robot"), ["robot", "fox"]);
        assert_eq!(ids("Night Sun Moon"), ["moon", "sun"]);
    }

    /// No emblem without a reason: not for a part of a word, and not for what only sounds alike.
    #[test]
    fn a_name_without_such_a_word_has_no_emblem() {
        for name in [
            "Morydi",
            "Sundays",
            "Catalogue",
            "Housemate",
            "Sonne",
            "Pale Hammer",
            "88",
            "?!",
            "",
        ] {
            assert_eq!(ids(name), [""; 0], "{name}");
        }
    }

    #[test]
    fn each_word_leads_to_one_emblem_and_is_written_as_it_is_read() {
        let mut words = HashSet::new();
        for emblem in Emblem::all() {
            for word in emblem.words() {
                assert_eq!(listed(word), word, "{word}");
                assert!(words.insert(word), "{word} is listed twice");
                assert_eq!(Emblem::of_word(word), Some(emblem));
            }
        }
        let ids: HashSet<&str> = Emblem::all().map(Emblem::id).collect();
        assert_eq!(ids.len(), Emblem::all().count());
    }

    /// Each fills a good part of its square and stays on it, so that all read at the same size.
    #[test]
    fn each_emblem_fills_its_square() {
        let side = 200.0 * super::super::pen::UNIT;
        for emblem in Emblem::all() {
            for line in [8.5, 11.0] {
                let shape = emblem.shape(line);
                let [left, top, right, bottom] = bounds(shape.iter().flatten()).unwrap();
                assert!(
                    left >= 0.0 && top >= 0.0 && right <= side && bottom <= side,
                    "{} {line}: {left} {top} {right} {bottom}",
                    emblem.id()
                );
                let large = (right - left).max(bottom - top);
                assert!(large > 0.7 * side, "{}: {large}", emblem.id());
            }
        }
    }
}
