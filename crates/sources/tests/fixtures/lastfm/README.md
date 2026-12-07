# Last.fm fixtures

**These files are hand-written, not recorded.** They were written without a Last.fm API key,
following the response shapes in the [Last.fm API documentation](https://www.last.fm/api)
(`artist.search` and the [error codes](https://www.last.fm/api/errorcodes)). The listener counts
and most entries are made up for the tests, except that the MBIDs are ones from the recorded
MusicBrainz fixtures (Motörhead `57961a97-…`, a Blackbird `dd98a978-…`), so the cross-source
test can link them.

Replace the search files with real responses when you have a key
([get one here](https://www.last.fm/api/account/create), free with a Last.fm account):

```bash
LASTFM_API_KEY=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_lastfm
```

The recorder overwrites the `search-*.json` files and replaces any occurrence of the key in a
response with `<key>`; check the diff for it anyway. It leaves the `error-*.json` files and this
README (delete it by hand). Then run `cargo test -p sources` and update the assertions in
`tests/lastfm.rs` to the recorded data. See "Recording fixtures" in CONTRIBUTING.md.

| File | Request or answer |
|---|---|
| `search-<key>.json` | `?method=artist.search&artist=<name>&limit=30&api_key=…&format=json` |
| `search-no-results.json` | The same search for a name nobody uses: an empty `artist` list |
| `error-10.json` | Error body: invalid API key |
| `error-11.json` | Error body: service offline |
| `error-29.json` | Error body: rate limit exceeded |
