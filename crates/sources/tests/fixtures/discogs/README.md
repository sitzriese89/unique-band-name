# Discogs fixtures

**These files are hand-written, not recorded.** They were written without a Discogs token,
following the response shapes in the [Discogs API documentation](https://www.discogs.com/developers)
(`GET /database/search`, `GET /artists/{id}/releases`). The names, IDs and counts are made up
for the tests, except that Motörhead's Discogs artist ID (233658) and two Blackbird IDs (295001,
6932687) are the ones the recorded MusicBrainz fixtures link to.

Replace them with real responses when you have a token:

```bash
DISCOGS_TOKEN=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_discogs
```

The recorder overwrites the JSON files (and leaves this README to be deleted by hand). Then
run `cargo test -p sources` and update the assertions in `tests/discogs.rs` to the recorded
data. See "Recording fixtures" in CONTRIBUTING.md.

| File | Request |
|---|---|
| `search-<key>.json` | `/database/search?q=<name>&type=artist&per_page=25` |
| `releases-<id>.json` | `/artists/<id>/releases?per_page=1`, for the first 5 exact matches |
