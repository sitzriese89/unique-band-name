//! Which of the generated names are taken (M13.2): the share of them that is the exact name of
//! an artist in the dump, by idea. "Exact" is what the site means by it (SPEC §4.2): the same
//! normalized key, by the same function of core.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

use ubn_core::normalize;

use crate::dump::{DUMP_VERSION, Rows};

/// The names lists showed, and which of them an artist has.
pub struct Taken {
    /// The idea and the normalized key of every name, as often as it was shown.
    shown: Vec<(&'static str, String)>,
    /// The keys of `shown`, and those of them that an artist has.
    wanted: HashSet<String>,
    found: HashSet<String>,
}

impl Taken {
    /// Takes the names to look for, each with the id of its idea.
    pub fn new<'a>(names: impl IntoIterator<Item = (&'static str, &'a str)>) -> Taken {
        let shown: Vec<(&str, String)> = names
            .into_iter()
            .map(|(idea, name)| {
                let key = normalize(name).expect("a generated name has letters");
                (idea, key.key().to_owned())
            })
            .collect();
        Taken {
            wanted: shown.iter().map(|(_, key)| key.clone()).collect(),
            shown,
            found: HashSet::new(),
        }
    }

    /// Looks at the name of one artist.
    pub fn artist(&mut self, name: &str) {
        if let Some(key) = normalize(name)
            && self.wanted.contains(key.key())
        {
            self.found.insert(key.key().to_owned());
        }
    }

    /// The report, after every artist of the dump: what is counted, then a row for each idea.
    pub fn render(&self, rows: &Rows) -> String {
        let mut out = format!(
            "Taken names: {DUMP_VERSION}, {} artists.\n\
             A name is taken when an artist in it has the same normalized name (SPEC §4.1: case,\n\
             accents, punctuation and a leading \"the\" don't count). Artists of every type count,\n\
             persons too, by their name and not their aliases. It is a sample dump, so more of the\n\
             names are taken in all of MusicBrainz.\n\
             Shown: the names as often as the lists have them. Distinct: each name once.\n\n",
            rows.artists
        );
        let ideas = ubn_core::ideas();
        let width = ideas.iter().map(|info| info.id.len()).max().unwrap_or(0);
        let _ = writeln!(
            out,
            "{:<width$}   shown  taken   share  distinct  taken   share",
            "idea"
        );
        for info in &ideas {
            let keys = self.shown.iter().filter(|(idea, _)| *idea == info.id);
            self.row(&mut out, info.id, width, keys.map(|(_, key)| key.as_str()));
        }
        let keys = self.shown.iter().map(|(_, key)| key.as_str());
        self.row(&mut out, "all", width, keys);
        out
    }

    fn row<'a>(
        &self,
        out: &mut String,
        label: &str,
        width: usize,
        keys: impl Iterator<Item = &'a str>,
    ) {
        let keys: Vec<&str> = keys.collect();
        let distinct: BTreeSet<&str> = keys.iter().copied().collect();
        let taken = |key: &&&str| self.found.contains(**key);
        let shown_taken = keys.iter().filter(taken).count();
        let distinct_taken = distinct.iter().filter(taken).count();
        let _ = writeln!(
            out,
            "{label:<width$}  {:>6}  {shown_taken:>5}  {:>5.1}%  {:>8}  {distinct_taken:>5}  {:>5.1}%",
            keys.len(),
            percent(shown_taken, keys.len()),
            distinct.len(),
            percent(distinct_taken, distinct.len()),
        );
    }
}

fn percent(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        100.0 * part as f64 / whole as f64
    }
}
