//! Pure logic for Unique Band Name: normalization, matching, verdict and the
//! name generator.
//!
//! Nothing in this crate does IO, async or HTTP (ADR-2). It takes source results as plain data
//! and returns classifications and verdicts, so everything here is unit-testable.

mod availability;
mod generator;
mod initials;
mod matching;
mod name;
mod review;
mod source;
mod stats;
mod typed;
mod verdict;

pub use availability::{
    Availability, AvailabilityStatus, AvailabilityTarget, MAX_HANDLE_CHARS, Platform,
    UnknownReason, handle,
};
pub use generator::{
    GenerateError, GenerateOptions, GeneratedName, IdeaError, IdeaId, IdeaInfo, IncludedWord,
    InventedWord, Level, LevelError, LevelInfo, MAX_WORD_CHARS, NameWord, WordError, generate_list,
    generate_name, generate_with, ideas, invented_stamp, invented_word, levels,
    possible_invented_words,
};
pub use initials::refused_initials;
pub use matching::{
    LONG_NAME_CHARS, LONG_NEAR_MAX_TYPOS, Match, MatchClass, MatchCounts, MatchSummary,
    NEAR_MAX_TYPOS, SHORT_NAME_CHARS, SHORT_NEAR_MAX_TYPOS, SourceStatus, SourceSummary, classify,
    summarize, typo_distance,
};
pub use name::{BandName, MAX_NAME_CHARS, NameError, NormalizedName, normalize};
pub use review::{
    DrawPlan, ReviewError, ReviewName, ReviewReport, ReviewRun, Sheet, Tally, draw_run, make_sheet,
};
pub use source::{
    ArtistKind, Candidate, SourceId, SourceLink, SourceOutcome, UnavailableReason, UnknownSource,
};
pub use stats::{
    CONTENT_WORD_DEFINITION, GeneratorStats, LIST_VISITORS, ListStats, Sample, visitor_lists,
};
pub use typed::{doubtful_number, refused_part};
pub use verdict::{
    Confidence, PopularityMetric, RED_MIN_DEEZER_FANS, RED_MIN_LASTFM_LISTENERS,
    RED_MIN_LISTENBRAINZ_LISTENERS, RED_MIN_RELEASES, RED_MIN_SPOTIFY_FOLLOWERS,
    RED_MIN_SPOTIFY_POPULARITY, Verdict, VerdictLevel, VerdictRule, verdict,
};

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
