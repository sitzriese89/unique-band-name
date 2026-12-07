# Deezer fixtures

The `search-*.json` files are **recorded** from the real API (7 December 2026) with
`record_deezer`; Deezer's public API needs no key:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_deezer
```

The recorder overwrites the `search-*.json` files and leaves the `error-*.json` files and this
README. Fan counts change over time: after re-recording, run `cargo test -p sources` and update
the assertions in `tests/deezer.rs`. See "Recording fixtures" in CONTRIBUTING.md.

The error bodies are **hand-written** in the shape Deezer uses (`{"error": {"type", "message",
"code"}}`, with HTTP 200). `error-500.json` is the answer the real API gave to an empty `q`;
`error-4.json` (quota) and `error-700.json` (service busy) follow Deezer's documented error
codes, since they can't be provoked politely.

| File | Request or answer |
|---|---|
| `search-<key>.json` | `/search/artist?q=<name>&limit=25` |
| `search-qxzv-plorp.json` | The same search for a name nobody uses: an empty `data` list |
| `error-4.json` | Error body: quota exceeded (`QUOTA`) |
| `error-500.json` | Error body: invalid parameter (`PARAMETER`) |
| `error-700.json` | Error body: service busy (`SERVICE_BUSY`) |
