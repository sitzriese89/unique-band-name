# ListenBrainz fixtures

The `popularity-*.json` files are **recorded** from the real API (`api.listenbrainz.org`, no key
needed): for each name, the popularity of every artist in the recorded MusicBrainz search
`../musicbrainz/search-<key>.json`, in one batch, as the server asks after a MusicBrainz search
(ADR-16). Re-record them after re-recording the MusicBrainz searches, so the MBIDs match:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_listenbrainz
```

Then run `cargo test -p sources` and update the counts asserted in `tests/listenbrainz.rs`.
See "Recording fixtures" in CONTRIBUTING.md.

`error-400.json` is copied by hand from a real answer to a batch with an invalid MBID; the
recorder leaves it alone.

| File | Request or answer |
|---|---|
| `popularity-<key>.json` | `POST /1/popularity/artist` with `{"artist_mbids": [<the 25 MBIDs of the MusicBrainz search>]}` |
| `error-400.json` | `400` for a batch with an invalid MBID |
