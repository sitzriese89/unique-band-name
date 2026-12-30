//! Developer tools on a MusicBrainz data dump: the word shapes of real band names (SPEC §6.5,
//! ADR-43) and which generated names are taken (M13.2).
//!
//! Like `crates/wordlist`, it reads a pinned download. Core never depends on this crate or on the
//! dump (ADR-2), no test reads a dump, and the dump is never committed.

pub mod dump;
pub mod lexicon;
pub mod report;
pub mod shapes;
pub mod taken;
