//! Pure logic for Unique Band Name: normalization, matching, verdict and variants.
//!
//! Nothing in this crate does IO, async or HTTP (ADR-2). It takes source results as plain data
//! and returns classifications and verdicts, so everything here is unit-testable.

mod matching;
mod name;
mod source;
mod variants;
mod verdict;

pub use matching::{
    LONG_NAME_CHARS, LONG_NEAR_MAX_TYPOS, Match, MatchClass, MatchCounts, MatchSummary,
    NEAR_MAX_TYPOS, SHORT_NAME_CHARS, SHORT_NEAR_MAX_TYPOS, SourceStatus, SourceSummary, classify,
    summarize, typo_distance,
};
pub use name::{BandName, MAX_NAME_CHARS, NameError, NormalizedName, normalize};
pub use source::{
    ArtistKind, Candidate, SourceId, SourceLink, SourceOutcome, UnavailableReason, UnknownSource,
};
pub use variants::{MAX_VARIANTS, SUFFIXES, variants};
pub use verdict::{Confidence, RED_MIN_RELEASES, Verdict, VerdictLevel, VerdictRule, verdict};

/// The version of the core crate, which is the version of the whole workspace.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_workspace_version() {
        // Read from the root manifest, so the test doesn't need changing at every release.
        let manifest = include_str!("../../../Cargo.toml");
        let workspace = manifest
            .split("[workspace.package]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .expect("a [workspace.package] table");
        let expected = format!("version = \"{}\"", version());
        assert!(
            workspace.lines().any(|line| line.trim() == expected),
            "{expected} not in [workspace.package]"
        );
    }
}
