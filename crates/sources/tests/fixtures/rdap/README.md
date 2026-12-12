# RDAP fixtures

All six files are **recorded** from the real registries (12 December 2026) with
`record_rdap`; RDAP needs no key:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_rdap
```

The recorder sends the client's request (`GET <base>domain/<domain>` with
`Accept: application/rdap+json` and the client's User-Agent), one every 2 seconds, and saves the
body as received. It stops without saving when a registered domain is not answered `200` or a
free one `404`: a name in its list (`DOMAINS` in the script) may have changed hands, so pick
another. Then run `cargo test -p sources`. See "Recording fixtures" in CONTRIBUTING.md.

| File | Request | HTTP status |
|---|---|---|
| `registered-com.json` | `https://rdap.verisign.com/com/v1/domain/google.com` | 200 |
| `free-com.json` | `…/com/v1/domain/qxzvplorpwhk.com` | 404, **empty body** |
| `registered-band.json` | `https://rdap.identitydigital.services/rdap/domain/band.band` | 200 |
| `free-band.json` | `…/rdap/domain/qxzvplorpwhk.band` | 404, an RDAP error object |
| `registered-music.json` | `https://rdap.registryservices.music/rdap/domain/www.music` | 200 |
| `free-music.json` | `…/rdap/domain/qxzvplorpwhk.music` | 404, an RDAP error object |

The status is not in the files: the tests mount each with the status in the table. The
registry's body of a `404` plays no part in the result, and Verisign's empty one ends without a
TLS `close_notify`, so the client never reads the body of a `404`.

The error cases (429, 5xx, an unreadable `200`, a timeout) are built in the tests: they have no
body worth recording.
