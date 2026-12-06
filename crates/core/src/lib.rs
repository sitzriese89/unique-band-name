//! Pure logic for Unique Band Name: normalization, matching, verdict and variants.
//!
//! Nothing in this crate does IO, async or HTTP (ADR-2). It takes source results as plain data
//! and returns classifications and verdicts, so everything here is unit-testable.

/// The version of the core crate, which is the version of the whole workspace.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_workspace_version() {
        assert_eq!(version(), "0.1.0-dev");
    }
}
