-- ListenBrainz listener counts (SPEC §3.7, §8.1, ADR-18), kept apart from the MusicBrainz
-- results they are added to, so a ListenBrainz outage never freezes a result without counts.
-- Written only when ListenBrainz answered; fresh for the same 7 days as `source_results`.
CREATE TABLE listener_counts (
    -- The MusicBrainz artist ID, in lower case.
    mbid       TEXT    NOT NULL PRIMARY KEY,
    -- Unique listeners (`total_user_count`). NULL: ListenBrainz answered but has no data on
    -- the artist, which is an answer too.
    listeners  INTEGER,
    -- When ListenBrainz answered, in unix seconds.
    fetched_at INTEGER NOT NULL
) WITHOUT ROWID;
