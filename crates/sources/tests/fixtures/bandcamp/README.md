# Bandcamp fixtures

`probes.json` is **recorded** from the real site (12 December 2026) with `record_bandcamp`; no
key is needed:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_bandcamp
```

For each handle it saves what `GET https://<handle>.bandcamp.com/` answers without following
redirects: the status and the `Location` header. No body is kept, the check never reads one.

| kind | handle | answer |
|---|---|---|
| `free` | `qxzvplorpwhk` | `303` to `https://bandcamp.com/signup?new_domain=qxzvplorpwhk` |
| `taken` | `porcupinetree` | `200` |
| `taken-redirect` | `radiohead` | `303` to a page on `radiohead.bandcamp.com` |
| `held-back` | `nin` | `303` to `https://bandcamp.com` (an address that is neither free nor a page) |

The recorder stops without saving when a handle answers differently from its row (an address may
have changed hands: edit `PROBES` in the example). The error cases (429, 403, 5xx, a timeout,
an unknown redirect) are built in `crates/sources/tests/bandcamp.rs`.

There is no search fixture: `https://bandcamp.com/search` is disallowed by Bandcamp's
`robots.txt` for automated clients, so the project does not request or parse it (ADR-34).
