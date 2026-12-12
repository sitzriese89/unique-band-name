-- Availability results (SPEC §3.9, §8.1, ADR-33): whether one handle or domain is free or
-- taken, as the platform's check answered. Kept apart from `source_results`: it holds no
-- candidates, is keyed by platform and handle rather than by source and name, and is fresh
-- for 1 day instead of 7. Only known answers (free, taken) are stored.
CREATE TABLE availability_results (
    -- `Platform::as_str()`, e.g. `domain`.
    platform   TEXT    NOT NULL,
    -- `AvailabilityTarget::handle`, e.g. `blackbird.com`.
    handle     TEXT    NOT NULL,
    -- The `ubn_core::Availability` as JSON.
    result     TEXT    NOT NULL,
    -- When the platform answered, in unix seconds.
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (platform, handle)
) WITHOUT ROWID;
