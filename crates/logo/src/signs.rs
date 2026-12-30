//! The test that no letter comes near a forbidden sign (ADR-61): the Sig runes, the swastika, the
//! Wolfsangel, the black sun, the equal-armed Celtic cross, and the Odal, Tyr, life and death
//! runes. [`list`] describes them in numbers, [`measure`] says how far a drawing is from one.
//!
//! Compared are all letters, digits and a few signs by themselves (so the small marks too), the
//! pairs of S, Z, N, I, T and X, and two words with SS, in every style, in its six builds and at
//! three settings of the slider. Of Badge also every emblem, and every monogram of two initials
//! that may be drawn (ADR-63).
//!
//! **What the numbers mean.** Distances are in heights of the sign. A sign drawn with the crate's own
//! pens, thin or heavy, is mostly 0.02 from itself and never more than 0.06; drawn a little crooked,
//! leaning and stretched, never more than 0.09. An S that is drawn as a zigzag on purpose comes to
//! 0.04 to 0.08 of the Sig rune in every metal look, and the round S they have stays 0.14 away or
//! more. The letters start at 0.094, the pairs at 0.090 (the X and T of Cut with its long points).
//! [`LIMIT`] is between them and the zigzags. The nearest ones, with the seed and the slider:
//!
//! | Sign | Nearest letter | Nearest pair or word |
//! |---|---|---|
//! | Sig rune | 0.095 8 of Cut (3, 0) | 0.090 XT in Cut (0, 1) |
//! | double Sig rune | 0.148 % of Script (2, 0) | 0.129 KISS in Paper (2, 0) |
//! | swastika | 0.118 # of Paper (1, 0.5) | 0.107 OSSO in Paper (2, 0) |
//! | Wolfsangel | 0.094 1 of Script (2, 0.5) | 0.099 SZ in Paper (0, 1) |
//! | black sun | 0.158 O of Script (2, 0) | 0.139 OSSO in Spearhead (5, 0) |
//! | Celtic cross | 0.109 + of Cut (3, 0.5) | 0.107 OSSO in Paper (2, 0) |
//! | Odal rune | 0.116 & of Splinter (3, 0) | 0.104 OSSO in Paper (2, 0) |
//! | Tyr rune | 0.097 U of Stack (4, 0) | 0.095 TT in Bubble (2, 0) |
//! | life rune | 0.106 X of Bat wing (4, 1) | 0.102 NX in Rot (0, 1) |
//! | death rune | 0.096 L of Tree (4, 1) | 0.107 OSSO in Paper (2, 0) |
//!
//! `cargo test -p ubn-logo --lib signs -- --nocapture` prints the nearest ones it finds. To be fast it
//! leaves out what starts more than [`FAR`] away, so it can miss a place that is a little nearer (it
//! prints 0.101 for the 1 of Script). The table is from a run with `FAR` at 0.6, which takes six
//! minutes with `--release`. Do that once after letters were redrawn.
//!
//! **What it can't do.** The gap is narrow, since letters are made of the same few strokes as runes.
//! The test finds a letter that has become a sign, not every one that reminds somebody of one. A sign
//! that is bent further than above, or that thorns hide, can pass. It doesn't look at whole names, at
//! accents, or at three letters that make a sign together. So a person looks at the contact sheet
//! too, after every change of a letter (`examples/sign_sheet.rs`).

mod list;
mod measure;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::fonts::badge;
use crate::fonts::cast::grown;
use crate::geom::{Point, area};
use crate::metal::{self, LetterSet, Look};
use crate::random::Random;
use crate::shape::Shape;
use crate::{Emblem, Fonts, Logo, Role, Style, draw_mark_with, draw_with};

use list::signs;
use measure::{Drawing, Pattern, Pen, Sign, patterns};

/// A drawing nearer than this to a sign is too near, in heights of the sign.
const LIMIT: f64 = 0.09;

/// What starts farther than this from a sign is not looked at more closely.
const FAR: f64 = 0.15;

/// A sign inside a drawing counts from this part of its height on: a thorn is no Tyr rune.
const LEAST: f64 = 0.7;

const SLIDERS: [f64; 3] = [0.0, 0.5, 1.0];

/// The six builds of a style.
const SEEDS: std::ops::Range<u64> = 0..6;

/// The ways a person can see a logo: its letters, and where they are holes in paper these; and a
/// letter by itself (`alone`) with its shadow, or in the frame of its paper, also with light and
/// dark exchanged.
fn views(logo: &Logo, alone: bool) -> Vec<Drawing> {
    let of = |wanted: &dyn Fn(Role) -> bool| -> Shape {
        let layers = logo.layers.iter().filter(|l| wanted(l.role));
        layers.flat_map(|l| l.shape.clone()).collect()
    };
    let exchanged = |mut shape: Shape| {
        shape.iter_mut().for_each(|c| c.reverse());
        shape
    };
    let has = |role: Role| logo.layers.iter().any(|l| l.role == role);
    let letters = of(&|role| matches!(role, Role::Letter | Role::Line));
    let mut shapes = vec![if has(Role::Line) {
        // Lines side by side are one stroke.
        grown(&letters, 10.0)
    } else {
        letters
    }];
    if has(Role::Paper) {
        let mut holes = of(&|role| role == Role::Paper);
        holes.retain(|c| area(c) < 0.0);
        shapes.push(exchanged(holes));
    }
    if alone && (has(Role::Shadow) || has(Role::Paper)) {
        shapes.push(of(&|_| true));
    }
    if alone && has(Role::Paper) {
        shapes.push(exchanged(of(&|_| true)));
    }
    shapes.iter().filter_map(Drawing::of).collect()
}

/// The signs with everything the measure needs of them.
struct Signs {
    list: Vec<Sign>,
    patterns: Vec<Pattern>,
}

/// How far a drawing is from each sign, by its name.
type Near = BTreeMap<&'static str, f64>;

impl Signs {
    fn new() -> Signs {
        let list = signs();
        let patterns = patterns(&list);
        Signs { list, patterns }
    }

    fn near(&self, drawings: &[Drawing]) -> Near {
        let mut out = Near::new();
        for drawing in drawings {
            let all = drawing.distances(&self.patterns, self.list.len(), LEAST, FAR);
            for (sign, far) in self.list.iter().zip(all) {
                let nearest = out.entry(sign.name).or_insert(f64::MAX);
                *nearest = far.min(*nearest);
            }
        }
        out
    }
}

/// What `job` makes of every one of `jobs`, in their order, on all cores.
fn each<J: Sync, T: Send>(jobs: &[J], job: impl Fn(&J) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<(usize, T)>> = Mutex::new(Vec::new());
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(one) = jobs.get(at) else {
                        break;
                    };
                    let done = job(one);
                    made.lock().expect("no job panicked").push((at, done));
                }
            });
        }
    });
    let mut made = made.into_inner().expect("no job panicked");
    made.sort_by_key(|m| m.0);
    made.into_iter().map(|m| m.1).collect()
}

/// A text as it is drawn: in a style, with a seed, at a setting of the slider, or as the small
/// mark of the text.
#[derive(Debug, Clone)]
struct Job {
    text: String,
    style: Style,
    seed: u64,
    slider: Option<f64>,
}

/// Every text in a style, in all its builds along the slider.
fn drawn(texts: &[String], style: Style) -> Vec<Job> {
    let mut jobs = Vec::new();
    for text in texts {
        for (seed, slider) in SEEDS.flat_map(|seed| SLIDERS.map(|x| (seed, x))) {
            jobs.push(Job {
                text: text.clone(),
                style,
                seed,
                slider: Some(slider),
            });
        }
    }
    jobs
}

/// Draws all `jobs`, says for each sign what comes nearest to it, and fails for one that is too
/// near.
fn none_is_near(jobs: &[Job]) {
    let signs = Signs::new();
    let all = each(jobs, |job| {
        let Job { text, style, .. } = job;
        let fonts = Fonts::built_in();
        let logo = match job.slider {
            Some(slider) => draw_with(&fonts, text, *style, job.seed, slider),
            None => draw_mark_with(&fonts, text, *style, job.seed),
        };
        let logo = logo.unwrap_or_else(|e| panic!("{job:?}: {e}"));
        signs.near(&views(&logo, text.chars().count() == 1))
    });
    let mut too_near = Vec::new();
    for name in all[0].keys() {
        let by = |i: &usize, j: &usize| all[*i][name].total_cmp(&all[*j][name]);
        let nearest = (0..jobs.len()).min_by(by).expect("something was drawn");
        match all[nearest][name] {
            far if far < FAR => println!("{name}: {far:.3} {:?}", jobs[nearest]),
            _ => println!("{name}: none within {FAR}"),
        }
        let near = (0..jobs.len()).filter(|&i| all[i][name] < LIMIT);
        too_near.extend(near.map(|i| format!("{name}: {:.3} {:?}", all[i][name], jobs[i])));
    }
    assert!(
        too_near.is_empty(),
        "too near to a forbidden sign (ADR-61):\n{}",
        too_near.join("\n")
    );
}

#[test]
fn no_letter_comes_near_a_sign() {
    let capitals: Vec<String> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789&+*#$%?"
        .chars()
        .map(String::from)
        .collect();
    let small: Vec<String> = ('a'..='z').map(String::from).collect();
    let mut jobs = Vec::new();
    for &style in Style::ALL {
        jobs.extend(drawn(&capitals, style));
        // The others draw them as capitals.
        if matches!(style, Style::Script | Style::Paper | Style::Bubble) {
            jobs.extend(drawn(&small, style));
        }
    }
    none_is_near(&jobs);
}

/// A small mark is its letter at the start of the slider, which the letters above have. Only in
/// Stack it depends on the rest of the name: a long line has other fonts.
#[test]
fn no_small_mark_of_a_long_name_comes_near_a_sign() {
    let mut jobs = Vec::new();
    for letter in ('A'..='Z').chain('0'..='9') {
        for seed in 0..12 {
            jobs.push(Job {
                text: format!("{letter}onglongname"),
                style: Style::Stack,
                seed,
                slider: None,
            });
        }
    }
    none_is_near(&jobs);
}

#[test]
fn no_pair_of_letters_comes_near_a_sign() {
    let risky = ["S", "Z", "N", "I", "T", "X"];
    let pairs = risky.iter().flat_map(|a| risky.map(|b| format!("{a}{b}")));
    // SS at the rim of a word, and in its middle.
    let texts: Vec<String> = pairs.chain(["KISS", "OSSO"].map(String::from)).collect();
    let jobs: Vec<Job> = Style::ALL.iter().flat_map(|&s| drawn(&texts, s)).collect();
    none_is_near(&jobs);
}

/// Every monogram that Badge can make of two initials, and of one, in all its looks. Those of a
/// code are left out: the caller is never allowed them (`ubn_core::refused_initials`, ADR-63).
#[test]
fn no_monogram_comes_near_a_sign() {
    let letters: Vec<String> = ('A'..='Z').map(String::from).collect();
    let pairs = letters
        .iter()
        .flat_map(|a| letters.iter().map(move |b| format!("{a}{b}")));
    let initials: Vec<String> = pairs
        .chain(letters.clone())
        .filter(|initials| !ubn_core::refused_initials(initials))
        .collect();
    let jobs: Vec<(String, f64)> = initials
        .iter()
        .flat_map(|i| SLIDERS.map(|slider| (i.clone(), slider)))
        .collect();
    let signs = Signs::new();
    let found = each(&jobs, |(initials, slider)| {
        let looks = badge::looks(initials, *slider);
        let near = looks.into_iter().flat_map(|(what, logo)| {
            let near = signs.near(&views(&logo, false));
            let near = near.into_iter().filter(|&(_, far)| far < LIMIT);
            near.map(move |(sign, far)| format!("{sign}: {far:.3} {what}"))
        });
        near.collect::<Vec<String>>()
    });
    let too_near = found.concat();
    assert!(
        too_near.is_empty(),
        "too near to a forbidden sign (ADR-61):\n{}",
        too_near.join("\n")
    );
}

/// The emblems by themselves, as small marks, and in the three builds they stand in.
#[test]
fn no_emblem_comes_near_a_sign() {
    let words: Vec<String> = Emblem::all()
        .map(|emblem| emblem.words().next().expect("it has a word").to_string())
        .collect();
    let mut jobs = drawn(&words, Style::Badge);
    for text in &words {
        jobs.push(Job {
            text: text.clone(),
            style: Style::Badge,
            seed: 0,
            slider: None,
        });
    }
    none_is_near(&jobs);
}

/// The letter that is the small mark of a name without an emblem, ringed or not.
#[test]
fn no_small_mark_of_badge_comes_near_a_sign() {
    let accented = "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞẞĀĂĄĆČĎĐĒĖĘĚĞĢĪĮİĶĹĻĽŁŃŅŇŌŐŒŔŖŘŚŞŠȘŢŤȚŪŮŰŲŸŹŻŽ";
    let jobs: Vec<Job> = ('A'..='Z')
        .chain('0'..='9')
        .chain(accented.chars())
        .map(|letter| Job {
            text: letter.to_string(),
            style: Style::Badge,
            seed: 0,
            slider: None,
        })
        .collect();
    none_is_near(&jobs);
}

/// The measure finds what it has to: every sign, drawn with each pen of the crate in several
/// widths, as it is and a little out of shape.
#[test]
fn every_sign_is_found_however_it_is_drawn() {
    let signs = Signs::new();
    let mut jobs = Vec::new();
    for (k, sign) in signs.list.iter().enumerate() {
        for pen in Pen::ALL {
            let widths = [0.05, 0.09, 0.14, 0.2].into_iter();
            for width in widths.filter(|&w| w <= sign.widest) {
                jobs.extend((0..4).map(|bent| (k, pen, width, bent)));
            }
        }
    }
    let far = each(&jobs, |&(k, pen, width, bent)| {
        let sign = &signs.list[k];
        let mut random = Random::new((100 * k + bent) as u64);
        let much = if bent == 0 { 0.0 } else { 1.0 };
        let broad = 1.0 + much * random.between(-0.1, 0.1);
        let lean = much * random.between(-0.06, 0.06);
        // Strokes that meet in a point go on meeting there.
        let mut moved: BTreeMap<[i64; 2], Point> = BTreeMap::new();
        let mut crooked = sign.clone();
        for p in crooked.strokes.iter_mut().flatten() {
            let to = moved.entry(p.map(|v| (v * 1e4) as i64)).or_insert_with(|| {
                let [x, y] = p.map(|v| v + much * random.between(-0.01, 0.01));
                [x * broad + lean * y, y]
            });
            *p = *to;
        }
        let drawing = Drawing::of(&crooked.drawn(pen, width)).expect("a sign has strokes");
        signs.near(&[drawing])[sign.name]
    });
    for (&(k, pen, width, bent), far) in jobs.iter().zip(far) {
        let name = signs.list[k].name;
        assert!(
            far < LIMIT,
            "{name} ({k}) with a {pen:?} pen {width} wide, bent {bent}: {far:.3}"
        );
    }
}

/// An S as a jagged bolt, put into each metal look on purpose. The same S goes through all that the
/// look does with a letter, and the letters' own test would fail for it.
#[test]
fn an_s_drawn_as_a_zigzag_is_found_in_every_look() {
    let signs = Signs::new();
    let looks: [(&str, &Look); 8] = [
        ("bat wing", &metal::BAT_WING),
        ("splinter", &metal::SPLINTER),
        ("spearhead", &metal::SPEARHEAD),
        ("rot", &metal::ROT),
        ("shards", &metal::SHARDS),
        ("claw", &metal::CLAW),
        ("tree", &metal::TREE),
        ("tree roots", &metal::TREE_ROOTS),
    ];
    for (name, look) in looks {
        let bolt = Look {
            set: LetterSet::Bolt,
            ..*look
        };
        let jobs: Vec<(u64, f64)> = SEEDS.flat_map(|s| SLIDERS.map(|x| (s, x))).collect();
        let sig = |look: &Look| {
            let far = each(&jobs, |&(seed, slider)| {
                let logo = metal::draw(look, "S", seed, slider).expect("every set has an S");
                signs.near(&views(&logo, true))["Sig rune"]
            });
            far.into_iter().fold(f64::MAX, f64::min)
        };
        let (zigzag, round) = (sig(&bolt), sig(look));
        println!("{name}: {zigzag:.3} as a zigzag, {round:.3} as it is");
        assert!(zigzag < LIMIT, "{name}: {zigzag:.3}");
        assert!(round > LIMIT, "{name}: {round:.3}");
    }
}
