-- The source results cache (SPEC §8.1, ADR-4): what each source answered for a normalized key.
-- Only available results are stored; the verdict is computed from them on every request.
CREATE TABLE source_results (
    -- `SourceId::as_str()`, e.g. `musicbrainz`.
    source     TEXT    NOT NULL,
    -- `NormalizedName::key()`, e.g. `blackbird` for `The Blackbird`.
    key        TEXT    NOT NULL,
    -- The source's candidates as a JSON array of `ubn_core::Candidate`.
    candidates TEXT    NOT NULL,
    -- When the source answered, in unix seconds.
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (source, key)
) WITHOUT ROWID;
