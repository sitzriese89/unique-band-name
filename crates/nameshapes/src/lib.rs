//! Counts the word shapes of real band names in a MusicBrainz data dump (SPEC §6.5, ADR-43).
//!
//! A development tool, like `crates/wordlist`: it reads a pinned download and writes a short
//! report in `docs`. Core never depends on this crate or on the dump (ADR-2), no test reads a
//! dump, and the dump is never committed.

pub mod dump;
pub mod lexicon;
pub mod report;
pub mod shapes;
