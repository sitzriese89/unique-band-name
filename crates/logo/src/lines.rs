//! Which words of a name share a line. Small words stay with the word after them, so "of" and
//! "the" never stand alone or at the end of a line; a small word that ends the name stays with
//! the word before it.

const SMALL: [&str; 14] = [
    "a", "an", "and", "at", "by", "for", "from", "in", "of", "on", "the", "to", "with", "&",
];

/// The width of a block of lines to its height that the lines are chosen for.
const SHAPE: f64 = 2.4;

/// How much room a style's letters take, for choosing the lines.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fit {
    /// A name of up to this many characters is one line.
    pub short: usize,
    /// The width of a letter with its gap, of the height of a letter.
    pub letter: f64,
    /// The height of a line, of the height of a letter.
    pub line: f64,
    /// Whether two words get a line each, however short they are.
    pub stacked: bool,
    /// How much lines of uneven length are avoided. A style that sets every line to one width
    /// can take more of it.
    pub uneven: f64,
}

pub(crate) fn is_small(word: &str) -> bool {
    SMALL.contains(&word.to_lowercase().as_str())
}

/// The words that can't be parted, each joined with spaces.
fn units(name: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    let mut waiting = String::new();
    for word in name.split_whitespace() {
        if !waiting.is_empty() {
            waiting.push(' ');
        }
        waiting.push_str(word);
        if !is_small(word) {
            units.push(std::mem::take(&mut waiting));
        }
    }
    if !waiting.is_empty() {
        match units.last_mut() {
            Some(last) => {
                last.push(' ');
                last.push_str(&waiting);
            }
            None => units.push(waiting),
        }
    }
    units
}

/// The units in `count` lines whose lengths are as alike as can be.
fn split(units: &[String], count: usize) -> Vec<String> {
    let n = units.len();
    let lengths: Vec<usize> = units.iter().map(|u| u.chars().count()).collect();
    let total: usize = lengths.iter().sum::<usize>() + n;
    let target = total as f64 / count as f64 - 1.0;
    // `best[k][i]`: the cost of the first `i` units in `k` lines, and where the last line starts.
    let mut best = vec![vec![(f64::INFINITY, 0); n + 1]; count + 1];
    best[0][0].0 = 0.0;
    for k in 1..=count {
        for end in k..=n {
            let mut length = 0;
            for start in (k - 1..end).rev() {
                length += lengths[start] + usize::from(start + 1 < end);
                let off = length as f64 - target;
                let cost = best[k - 1][start].0 + off * off;
                if cost < best[k][end].0 {
                    best[k][end] = (cost, start);
                }
            }
        }
    }
    let mut lines = Vec::new();
    let mut end = n;
    for k in (1..=count).rev() {
        let start = best[k][end].1;
        lines.push(units[start..end].join(" "));
        end = start;
    }
    lines.reverse();
    lines
}

/// The lines a name is drawn in: one for a short name, and otherwise the count that gives the
/// block its shape.
pub(crate) fn lines(name: &str, fit: &Fit) -> Vec<String> {
    let units = units(name);
    if fit.stacked && units.len() == 2 {
        return units;
    }
    if name.chars().count() <= fit.short {
        return vec![units.join(" ")];
    }
    let cost = |lines: &Vec<String>| {
        let lengths = lines.iter().map(|l| l.chars().count() as f64);
        let long = lengths.clone().fold(1.0, f64::max);
        let short = lengths.fold(f64::MAX, f64::min);
        let shape = long * fit.letter / (lines.len() as f64 * fit.line);
        libm::fabs(libm::log(shape / SHAPE)) + fit.uneven * (1.0 - short / long)
    };
    (1..=units.len())
        .map(|count| split(&units, count))
        .min_by(|a, b| cost(a).total_cmp(&cost(b)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(name: &str) -> Vec<String> {
        super::lines(name, &crate::groove::FIT)
    }

    #[test]
    fn a_short_name_is_one_line() {
        assert_eq!(lines("Morra"), ["Morra"]);
        assert_eq!(lines("The Sun"), ["The Sun"]);
    }

    #[test]
    fn a_long_name_is_broken_into_alike_lines() {
        assert_eq!(lines("Lime Gravity"), ["Lime", "Gravity"]);
        assert_eq!(lines("Sunburn in April"), ["Sunburn", "in April"]);
    }

    #[test]
    fn short_words_share_a_line() {
        assert_eq!(
            lines("Strike While the Night Is Young"),
            ["Strike While", "the Night", "Is Young"]
        );
    }

    #[test]
    fn a_style_that_takes_uneven_lines_breaks_a_long_name() {
        let fit = Fit {
            uneven: 1.3,
            ..crate::groove::FIT
        };
        let lines = |name| super::lines(name, &fit);
        assert_eq!(
            lines("Ashes for the Ferryman"),
            ["Ashes", "for the Ferryman"]
        );
        assert_eq!(
            lines("No Rest for the Living"),
            ["No Rest", "for the Living"]
        );
    }

    #[test]
    fn stacked_words_get_a_line_each() {
        let fit = Fit {
            stacked: true,
            ..crate::groove::FIT
        };
        assert_eq!(super::lines("Ash Vow", &fit), ["Ash", "Vow"]);
        assert_eq!(super::lines("Ash of Vow", &fit), ["Ash", "of Vow"]);
        assert_eq!(super::lines("The Sun", &fit), ["The Sun"]);
    }

    #[test]
    fn of_and_the_are_never_alone_or_last_on_a_line() {
        for name in [
            "Fracture of Conscience",
            "Erosion of the Will",
            "No Rest for the Living",
            "Children of the Night of the Long Forgotten Winter",
            "Everything Falls Apart and Burns at the",
        ] {
            let lines = lines(name);
            assert_eq!(lines.join(" "), name);
            for (i, line) in lines.iter().enumerate() {
                let words: Vec<&str> = line.split(' ').collect();
                assert!(!words.iter().all(|w| is_small(w)), "{lines:?}");
                if i + 1 < lines.len() {
                    assert!(!is_small(words[words.len() - 1]), "{lines:?}");
                }
            }
        }
    }

    #[test]
    fn a_name_of_small_words_is_still_drawn() {
        assert_eq!(lines("Of the"), ["Of the"]);
        assert_eq!(lines("Of the Of the Of").join(" "), "Of the Of the Of");
    }
}
