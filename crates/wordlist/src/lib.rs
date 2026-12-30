//! Builds the generator's word lists (`crates/core/words/*.txt`) from Open English WordNet
//! and SCOWL (SPEC §6.5, ADR-27, ADR-28), and `words/real.txt` from SCOWL (ADR-62).
//!
//! A development tool: it reads dictionary downloads and writes the committed lists. Core
//! compiles those lists in and never depends on this crate or on the dictionaries (ADR-2).

pub mod blocklist;
pub mod boost;
pub mod classes;
pub mod forms;
pub mod keep;
pub mod lists;
pub mod output;
pub mod real;
pub mod rules;
pub mod scowl;
pub mod themes;
pub mod wordnet;
