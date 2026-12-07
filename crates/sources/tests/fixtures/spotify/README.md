# Spotify fixtures

**These files are hand-written, not recorded.** They were written without Spotify credentials,
following the response shapes in the [Spotify Web API reference](https://developer.spotify.com/documentation/web-api)
(`POST https://accounts.spotify.com/api/token` with the client-credentials flow,
`GET /v1/search?type=artist`). The artist IDs, follower counts and popularity scores are made up
for the tests.

Replace the search responses with real ones when you have the credentials of a Spotify app
(free, from the [developer dashboard](https://developer.spotify.com/dashboard)):

```bash
SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo run -p sources --example record_spotify
```

The recorder overwrites the `search-*.json` files (and leaves this README to be deleted by
hand). Then run `cargo test -p sources` and update the assertions in `tests/spotify.rs` to the
recorded data. See "Recording fixtures" in CONTRIBUTING.md.

An app in Spotify's development mode created since February 2026 gets artists without
`followers` and `popularity`; recorded with such an app, the fixtures lack them and the tests
that expect the numbers fail. Record with an app that still gets them (an older app, or one
with extended quota), or keep the hand-written files.

| File | Request |
|---|---|
| `token.json` | `POST /api/token` (`grant_type=client_credentials`). Always hand-written: the recorder never saves a token. |
| `search-<key>.json` | `/v1/search?q=<name>&type=artist&limit=10` |
