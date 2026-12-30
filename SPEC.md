# Unique Band Name — Specification

A website where a band checks a name it is considering against music databases and gets a
traffic-light verdict: is the name free, used by small acts, or taken by a known band? It
also shows the evidence: how many artists use the name or something close to it, and who
they are.

Derived from a design interview (2026-12-05). Decision IDs (Q1–Q20) refer to that interview
and are kept for traceability. Design decisions and their reasons are in [ADR.md](ADR.md); the
order of work is in [docs/roadmap.md](docs/roadmap.md).

---

## 1. Product

| Topic | Decision |
|---|---|
| Audience (Q1) | New bands picking a name. They need to know whether the name is safe to use. |
| Result (Q6) | A traffic-light verdict first, then the evidence that supports it. |
| Accounts | None. No login and no saved searches (Q11). |
| Language | English only. |
| Legal framing (Q18) | Not legal advice. Every result links to trademark searches the user runs themselves. |
| License | MIT / Apache-2.0 dual license, open source. |

---

## 2. Architecture

### 2.1 Repository layout (Q19)

Monorepo: a Cargo workspace plus a pnpm frontend.

```
crates/
  core/      # Pure logic: normalization, matching, verdict. No IO.
  logo/      # Pure logic: draws a logo for a name by rules (§6.7). No IO.
  logo-wasm/ # The logo crate for the browser: a few WebAssembly exports (ADR-58).
  sources/   # One client per external source (MusicBrainz, Discogs, …). HTTP only.
  server/    # Axum app: API, cache, rate limits, orchestration; serves the built frontend.
web/         # SvelteKit + TypeScript + Tailwind, built as a static SPA.
```

### 2.2 Boundaries

- `crates/core` is pure: it gets source results as plain data and returns classifications and
  verdicts. Everything in it is unit-testable with `cargo test` (ADR-2).
- `crates/logo` is pure in the same way and builds for WebAssembly. It depends on no other crate
  of the workspace (ADR-56). `crates/logo-wasm`, its edge, also asks core which names are never
  drawn (ADR-61).
- `crates/sources` turns one source's HTTP API into the core's data types. No matching or
  verdict logic in it.
- `crates/server` wires everything together: it calls the sources, caches, applies rate limits
  and runs the core. It holds no matching rules.
- The frontend never computes matches or verdicts. It renders what the API returns.

### 2.3 Stack (Q4, Q7, Q8)

- Backend: Rust, Axum on Tokio, `reqwest` for outgoing calls, SQLite through `sqlx`.
- Frontend: SvelteKit (Svelte 5, TypeScript) with `adapter-static` in SPA mode, Tailwind CSS.
- One deployable: a multi-stage Dockerfile builds the frontend and the server into one image.
  The server serves the SPA and falls back to `index.html` for client-side routes (ADR-1).
- Hosting: one container with a volume for the SQLite file (ADR-6). For now releases run
  locally with Docker Compose, and the site has no public host (ADR-40).

### 2.4 CI

GitHub Actions on every PR and on push to main: `cargo fmt --check`, `cargo clippy -D warnings`,
`cargo test`, the logo engine (also on Windows), frontend type check, lint, tests and build, and
a Docker build. Tests never call
real external APIs (§7).

---

## 3. Data sources

### 3.1 Phases (Q2, Q5)

| Phase | Sources | Gives |
|---|---|---|
| v1 | MusicBrainz, Discogs | Existence: which artists use the name, plus country, years, type and release counts. |
| v3 | Spotify, Last.fm, Deezer, ListenBrainz | Popularity: followers, fans and listeners. The verdict rules are tuned again then. |
| v4 | Bandcamp, social handles, domains | Availability: is the name free where a band needs it online (§3.9). Domains (RDAP) first; Bandcamp (the address only, its search is closed to bots, ADR-34) and the handles rely on probing, so they break first. |
| Later | Trademark registers (USPTO, EUIPO) | Possibly an automated source. Until then, links only (§5.4). |

### 3.2 MusicBrainz

- Artist search (`/ws/2/artist?query=…&fmt=json`), no key.
- At most **1 request per second for the whole server**, enforced by one shared throttle
  queue. A descriptive `User-Agent` with app name, version and contact URL, as the MusicBrainz
  rate-limit policy requires.
- Enrichment, for exact matches only (§4.3): release-group count and URL relations
  (Wikipedia/Wikidata), for up to **5 exact matches** per check (ADR-5).
- **Retries.** MusicBrainz answers `503` when its server-wide budget is used up, whatever our
  own pace; a moment later the same request works. Every request (search and enrichment)
  answered `503` or `429` is retried **up to 2 times**, after **1 s, then 2 s**, or after the
  `Retry-After` header (seconds or an HTTP date) when there is one, **capped at 5 s**. Each
  retry goes through the 1/s throttle like any request. One check waits at most **6 s** for
  retries in all: each retry counts its delay, but at least the 1 s throttle interval, so there
  are at most 6 retries per check, and a retry that would go past 6 s isn't made. After the
  last retry the source is `rate_limited`. Timeouts, other HTTP errors and unreadable responses
  are not retried.
- **Worst case.** One check is at most 11 requests (1 search + 2 × 5 enrichments), about 10 s
  at 1/s when MusicBrainz is idle. Retries add at most 6 s of waiting plus the at most 6 retried
  requests themselves, which come back fast in practice (each has the 10 s request timeout).
  Under load, every request, retries included, also queues behind other checks' requests.

### 3.3 Discogs

- Database search with `type=artist`. Needs a personal access token (server-side secret
  `DISCOGS_TOKEN`). Limit 60 requests per minute.
- Enrichment for exact matches only: the release count, for up to **5 exact matches** per check.

### 3.4 Source result model

Each source returns, for one query, a list of **candidates**: source, source ID, name, link,
and whatever it knows of type (group/person), country, active years, release count and
Wikipedia/Wikidata presence, and popularity: followers and a 0–100 popularity score (Spotify),
fans (Deezer, in the same field as followers), or listeners (Last.fm, ListenBrainz). Or it
returns an **unavailable** marker with a reason (error, timeout, rate-limited).

### 3.5 Last.fm

- Artist search (`?method=artist.search&artist=…&limit=30&api_key=…&format=json`). Needs an
  API key (server-side secret `LASTFM_API_KEY`); without it the source is `not_configured`
  and sends nothing. The key goes in the query string, as Last.fm requires: it never appears
  in a message or log (transport errors are reported without the URL).
- One request per check: the search already gives each artist's **listeners**, so there is
  no enrichment. Type, country, years, release count and wiki presence stay unknown.
- Each candidate's ID and link are its Last.fm page URL (Last.fm identifies an artist by its
  name). When Last.fm gives the artist's MusicBrainz ID, the candidate links to that
  MusicBrainz artist and the two count as one (§4.3, ADR-14). Last.fm has one page per name,
  so several artists with the same name share one page and one listener count, and a
  misspelt duplicate page without an MBID counts as an artist of its own.
- Last.fm publishes no fixed rate limit, only that clients must not make excessive calls: the
  server keeps to **1 request per second**, globally, through a shared throttle.
- Errors come as a JSON body (`{"error": 29, "message": …}`), sometimes with HTTP 200.
  Error 29 ("rate limit exceeded") and HTTP 429 are `rate_limited`; every other error body,
  HTTP error or unreadable answer is `error`, with Last.fm's message. Nothing is retried.

### 3.6 Spotify

- Artist search (`/v1/search?type=artist&limit=10`) with the name as typed. Every result is a
  candidate with its **followers** and **popularity** (0–100), straight from the search: no
  enrichment requests. No type, country, years or release count.
- Needs the client ID and secret of a Spotify app (server-side secrets `SPOTIFY_CLIENT_ID` and
  `SPOTIFY_CLIENT_SECRET`). Without both, Spotify is
  `not_configured` and nothing is sent. The client-credentials access token is fetched once
  and cached (an hour), renewed a minute before it expires and once after a `401`.
- Spotify publishes no fixed limit, only a rolling 30-second window: one request per 250 ms,
  globally. A `429` holds back every Spotify request until its `Retry-After` has passed; a
  check waits up to 5 s for that, and is `rate_limited` if the wait is longer. The request
  that got the `429` is retried once.
- Development-mode apps created since February 2026 get artists without followers and
  popularity (ADR-15): Spotify then still lists the candidates, with no numbers.

### 3.7 ListenBrainz

- Listener counts for MusicBrainz artists, by MBID, no key:
  `POST https://api.listenbrainz.org/1/popularity/artist` with `{"artist_mbids": [...]}`, up
  to 100 per request. Each artist's `total_user_count` (unique listeners) becomes the
  MusicBrainz candidate's **listeners**; the listen count (`total_listen_count`) is read too
  but not used yet. An artist ListenBrainz has no data on (both counts `null`) keeps
  `listeners` unknown; that is not an error.
- Not a source of its own: it can't search by name. The server asks it after the MusicBrainz
  search, for every MusicBrainz candidate, in one request (ADR-16). IDs that aren't MBIDs are
  not sent: ListenBrainz refuses the whole batch for one.
- **It never costs the MusicBrainz result.** When ListenBrainz fails (error, timeout, rate
  limit), the failure is logged and the MusicBrainz candidates stay as they are, without
  listener counts; MusicBrainz is still `available`. Nothing is retried, except once after a
  short `429`.
- At most **1 request per second**, globally, through its own throttle (it is another host
  than MusicBrainz, with its own limits), with the MusicBrainz `User-Agent`. Every answer
  carries `X-RateLimit-Remaining` and `X-RateLimit-Reset-In`: when none remain, or after a
  `429`, nothing is sent until the window resets (`Reset-In`, else `Retry-After`, else 10 s).
  A call waits up to 2 s for that and fails as `rate_limited` if the wait is longer. Requests
  time out after 5 s.

### 3.8 Deezer

- **Off unless `DEEZER_ENABLED`** (§8.3, ADR-20). Deezer's API terms grant access to
  applications Deezer approves, and it takes no new ones, so the public site doesn't call it.
  Off, Deezer is an optional source that is not configured (`not_configured`, §5.2): no
  request is sent, and the result is not partial.
- Artist search (`https://api.deezer.com/search/artist?q=…&limit=25`) with the name as typed.
  No key: turned on, the source is configured. Every result is a candidate with its **fans**
  (`nb_fan`, in `followers`), straight from the search: one request per check, no enrichment.
  No type, country, years, release count or links to other sources.
- Each candidate's ID is the Deezer artist ID, its link the artist's Deezer page. Deezer
  matches loosely (related acts come back too) and often has several artists with the same
  name, many of them near-empty pages with a handful of fans: each is a candidate of its own
  (ADR-17).
- Deezer's open documentation states no rate limit; the commonly reported one is 50 requests
  per 5 s. The server keeps to **one request per 250 ms** (20 per 5 s), globally, through a
  shared throttle.
- Errors come as a JSON body (`{"error": {"type": …, "message": …, "code": 4}}`), usually with
  HTTP 200. Code 4 (quota exceeded) and HTTP 429 are `rate_limited`; every other error body,
  HTTP error or unreadable answer is `error`, with Deezer's message. Nothing is retried.

### 3.9 Availability (M7)

Is the name free where a band needs it online? Domains first (M7.1); the Bandcamp address (M7.2,
ADR-34) and Instagram, TikTok and YouTube handles (M7.3, ADR-35) follow on the same model
(ADR-33).

- **Not a verdict input.** Whether a handle is free never changes the verdict, its confidence,
  `based_on` or `unavailable` (§5): a taken domain doesn't make a name worse, and a registry
  being down doesn't make a check partial. It is a separate `availability` section of the
  result (§7.1).
- **The model** (`ubn_core`): an `Availability` is a `platform` (`domain`, `bandcamp`,
  `instagram`, `tiktok`, `youtube`), the `handle` checked (a full domain such as
  `blackbird.com` for a domain, the bare handle for an account), its `url` and a `status`:
  `free`, `taken` or `unknown`. An unknown status has a `reason`: `timeout`, `rate_limited`,
  `error` or `not_checked` (no request was made: look it up by hand, see the social handles). It is not a
  candidate and there are no matches.
- **The handle** is the name's compact key (§4.1) when that is only lowercase ASCII letters and
  digits and at most 63 characters, a valid DNS label: `The Black Bird!` → `blackbird`,
  `Motörhead` → `motorhead`. Otherwise there is no usable handle: a name with a letter that is
  not ASCII (`Мотор`, `東京`, `Straße`; no IDN or punycode), or one over 63 characters. Then
  nothing is looked up and `availability` is an empty array: dropping letters would check a
  different name, and an `unknown` entry for a handle that doesn't exist would say nothing.
- **Domains over RDAP.** For each configured TLD (§8.3; default `com`, `band`, `music`) the
  server asks the registry's RDAP service, `GET <base>domain/<handle>.<tld>`, no key. `200`
  with a domain object: `taken`. `404`: `free`. A `429`: `unknown`, `rate_limited`. A timeout:
  `unknown`, `timeout`. Anything else (another HTTP status, a network error, a `200` that is not
  a domain object): `unknown`, `error`. `free` means *not registered*: a registry can also hold
  reserved or premium names back, so the registrar has the last word. The registry of each TLD
  comes from a table in the code, copied from the IANA RDAP bootstrap file
  (<https://data.iana.org/rdap/dns.json>, 2 December 2026); it is not fetched at run time. A TLD
  without a row there is refused at startup.
- **Social handles (M7.3, ADR-35).** For Instagram, TikTok and YouTube the handle is the same
  one, and an entry has the profile address (`https://www.instagram.com/<handle>/`,
  `https://www.tiktok.com/@<handle>`, `https://www.youtube.com/@<handle>`). A platform has an
  entry only if it could have such an account: YouTube 3 to 30 characters, Instagram 1 to 30,
  TikTok 2 to 24 (so `U2` has no YouTube entry and a 25-character name no TikTok entry); a name
  no platform can have gets none. In that order, after the domains and Bandcamp.
  - **YouTube** is asked through the official YouTube Data API v3,
    `GET https://www.googleapis.com/youtube/v3/channels?part=id&forHandle=@<handle>&key=…`
    (1 quota unit). A channel in `items`: `taken`. A `200` without `items`: `free`. Quota or
    rate limit (`403` with the reason `quotaExceeded`, `dailyLimitExceeded`, `rateLimitExceeded`
    or `userRateLimitExceeded`, or `429`): `unknown`, `rate_limited`. A timeout: `unknown`,
    `timeout`. Anything else (a rejected key, `5xx`, a network error, a `200` that is not a
    channel list): `unknown`, `error`. The key (`YOUTUBE_API_KEY`, §8.3) is a secret and never
    appears in a log, a message or a response. **Without a key** YouTube is not asked and its
    entry is `unknown`, `not_checked`.
  - **Instagram and TikTok are not checked.** Their terms forbid automated access and both
    show profiles only behind a login, so no request is ever sent to them. Their entries are
    always `unknown`, `not_checked`, with the address, so a page can offer a link to look
    up by hand.
  - YouTube calls share one throttle (1 request per 500 ms, globally) and the same User-Agent;
    known answers are cached for a day like the others, so a name costs one quota unit at most
    once a day. A `not_checked` entry makes no request and is never cached.
- **Limits.** One request per registry host per 500 ms, globally (TLDs of one registry share
  it: Identity Digital serves `.band`, `.rocks`, `.studio` and `.live`), with the same
  descriptive User-Agent as the other clients, and a 5 s request timeout. A lookup gives up
  after 6 s in all, throttle wait included, and is then `unknown`. Lookups run at the same
  time as the sources, and a check of one name sends one request per TLD, each to its own
  registry. Availability takes no slot of the client's rate limit (§8.2).
- **Bandcamp** (M7.2, ADR-34). Only the address `<handle>.bandcamp.com` is checked, as the
  `bandcamp` platform; **Bandcamp artists are not searched**: `robots.txt` disallows `/search`
  for automated clients (`User-agent: *`, 12 December 2026), so there is no Bandcamp source, no
  candidate and no scraping of the search page. The probe is `GET https://<handle>.bandcamp.com/`
  without following redirects, read from the status and the `Location` header alone: a `303`
  to `https://bandcamp.com/signup?new_domain=<handle>` is `free`; `200`, or a redirect that
  stays on `<handle>.bandcamp.com`, is `taken`; `429` is `unknown`, `rate_limited`; a timeout
  is `unknown`, `timeout`; anything else (another status, a block or captcha answer, another
  redirect such as to `https://bandcamp.com`, a network error) is `unknown`, `error`. `free`
  means nobody has the address: Bandcamp can still refuse it at sign-up. **This is fragile**: it
  relies on an undocumented redirect. If Bandcamp changes it, answers turn `unknown`, never a
  wrong `free` or `taken` (only the two exact shapes count). One request per name through a
  global throttle of 1 per second, the same User-Agent, a 5 s timeout, no slot of the client's
  rate limit; `BANDCAMP_ENABLED` (§8.3) turns it off. The handle is the compact key as for
  domains, so a name without a usable handle isn't looked up.
- **Unknown is a result, not a failure.** The check stays `200` and complete, and an unknown
  entry is never cached (§8.1).
- Every other platform plugs in the same way: a check that lists its targets for a name and
  answers `free`, `taken` or `unknown` for each (`AvailabilityCheck` in `crates/sources`, not a
  `Source`).

---

## 4. Matching (Q3, Q12)

### 4.1 Normalization

Two names are compared by their **normalized key**:

1. Unicode NFKC, then lowercase.
2. Diacritics removed (`Motörhead` → `motorhead`).
3. `&` and `+` → `and`.
4. A leading `the ` removed.
5. Punctuation removed; whitespace collapsed to single spaces and trimmed.

The **compact key** is the normalized key without spaces (`black bird` → `blackbird`).

How the rules apply in detail (`crates/core`, `normalize`):

- **Diacritics** are all combining marks: the name is decomposed (NFD), the marks are dropped
  and the rest is recomposed. Letters without a decomposition stay (`ø`, `ß`, `æ`).
- **`&` and `+`** become the word `and`, also without spaces around them
  (`Simon&Garfunkel` → `simon and garfunkel`).
- **Punctuation** means everything that is not a letter, a digit or whitespace, symbols
  included. It is removed without leaving a space: `AC/DC` → `acdc`, `Guns N' Roses` →
  `guns n roses`, `Ke$ha` → `keha`. Letters of every script stay.
- **The leading `the`** is removed after punctuation and whitespace (rule 5), so
  `The. Beatles` → `beatles`. It is not removed when nothing follows it or the next word is
  `the` too: `The` → `the`, `The The` → `the the`. Those are real bands, and removing it
  would leave nothing to check or make `The The` match `The`.
- The result is recomposed (NFC) once more, so normalizing a key again changes nothing.
- A name with no letters or digits (`!!!`) has an empty key and can't be checked (§7).

### 4.2 Classes

Each candidate is classified against the query:

- **Exact**: same normalized key.
- **Near**: not exact, and the compact keys are at most **1 typo** apart, or **2 typos** when
  the shorter compact key has 10 or more characters. A typo is a letter added or missing, two
  neighbouring letters swapped, or a letter replaced by a similar one: vowel for vowel (`y`
  counts as a vowel), `c`/`k`/`q`, or `s`/`z`. Replacing a letter by any other counts as 2
  typos. So `Motörheads`, `Motorheadz`, `Metalica` and `Coldpaly` are near their names, while
  `DoorHead`, `MOTORHELL`, `Weezer`/`Geezer` and `Oasis`/`Basis` are not (ADR-9). For short
  names (compact key under 5 characters) only equal compact keys are near, so that `Muse`
  doesn't match `Mute`, `Mule` and `Fuse` while `AB BA` still matches `ABBA`.
- **Other**: everything else the source search returned. Ignored in counts, not shown.

How the rules apply in detail (`crates/core`, `classify`):

- Lengths and distances count characters, not bytes (`møøt` has 4).
- Typos are counted as the optimal string alignment distance (restricted Damerau-Levenshtein)
  with those weights, so the count is the same whichever name is the query.
- A pair is **short** when the shorter of the two compact keys is under 5 characters, and
  **long** when it has 10 or more, so the class is the same whichever name is the query:
  `Muse` and `Muses` are not near either way.
- A candidate whose name has nothing to compare (empty key) is Other.

### 4.3 Counts

Per source, and deduplicated across sources where the same artist is linked (a MusicBrainz
URL relation to the Discogs artist), the result reports:

- the number of exact matches and of near matches;
- each match with name, class, source(s), country, active years, type, release count and links.

How the counts are made (`crates/core`, `summarize`):

- Other candidates are dropped first, so they never count or join a match.
- Within one source, candidates with the same source ID are one artist; the first is kept.
- Across sources, a candidate whose links name another candidate in the result (by source and
  source ID) is the same artist, whichever side carries the link, and transitively.
- A match of several candidates keeps all of them (with their own URLs) and merges their
  facts: the best class (exact if any is), the highest release count, a Wikipedia/Wikidata
  page if any has one, and for name, type, country and years the first known value (the name
  of an exact candidate first).
- Per-source counts count that source's candidates by their own class; overall counts count
  each match once by its merged class. Unavailable sources are listed with their reason.

---

## 5. Verdict (Q6, Q9)

### 5.1 Traffic light

| Verdict | Rule |
|---|---|
| **Red**: taken by a known band | At least one exact match with **3 or more releases** in MusicBrainz or Discogs, a Wikipedia/Wikidata link, or a **popularity number at its source's threshold** (below). |
| **Amber**: used by small acts | Not red, and at least one exact or near match. |
| **Green**: likely free | No exact or near matches. |

The rules live in `crates/core` as data plus one function (ADR-5, ADR-18).

Popularity thresholds (ADR-18; `PopularityMetric`, `RED_MIN_*`), each number judged only
against its own source's threshold:

| Number | Red from |
|---|---|
| ListenBrainz listeners (on a MusicBrainz candidate) | 1,000 |
| Spotify followers | 25,000 |
| Deezer fans | 5,000 |
| Last.fm listeners | 20,000 |
| Spotify popularity (0–100) | 50 |

How the rules apply in detail (`crates/core`, `verdict`; threshold `RED_MIN_RELEASES`):

- Only **exact** matches can make it red. A near match stays amber however many releases,
  wiki pages, listeners or fans it has.
- The release count and wiki flag are the merged ones of the match (§4.3): the highest count
  of any source, a wiki page if any source has one. An unknown count is not a count.
- A popularity number counts only from the source that fills it: `listeners` of a
  MusicBrainz candidate (ListenBrainz) or a Last.fm one, `followers` of a Spotify candidate
  (followers) or a Deezer one (fans), `popularity` of a Spotify one. An unknown number is
  unknown, never zero; numbers only ever make a verdict redder, never greener. How many
  artists match doesn't make it red.
- The **deciding match** is the first red match in result order (exact first, then by release
  count). Within it, releases go first, then the wiki page, then popularity in the order of
  the table above, with the highest number of that kind among the match's candidates.
- The verdict carries a machine-readable `rule`, so the UI never parses the reason:
  `releases`, `wiki` or `popularity` (red), `exact` or `near` (amber), `none` (green), `no_sources` (see
  §5.2). With `popularity` it also names the number that decided, `deciding_metric`:
  `listenbrainz_listeners`, `spotify_followers`, `deezer_fans`, `lastfm_listeners` or
  `spotify_popularity` (`null` for every other rule). The number itself is the highest of that
  kind among the deciding match's candidates.
- **Reasons**, one line of English:

  | Rule | Reason |
  |---|---|
  | `releases` | `Blackbird (GB, 1998–) has 12 releases` |
  | `wiki` | `Blackbird (US, 1990–2001) has a Wikipedia page` |
  | `popularity` | `Motörhead (GB, 1975–2015) has 185,037 listeners on ListenBrainz`, `Motörhead has 1,124,498 fans on Deezer`, `… has 30,000 followers on Spotify`, `… has 41,873 listeners on Last.fm`, `… has a Spotify popularity of 62` |
  | `exact` | `1 artist uses this name`, `2 artists use this name and 1 uses a similar one` |
  | `near` | `2 artists use a similar name` |
  | `none` | `No artist with this name or a close one` |
  | `none`, a source missing | `No match on MusicBrainz; Discogs could not be checked` |
  | `no_sources` | `MusicBrainz and Discogs could not be checked` |

  The parentheses hold the country and the active years as far as known: `(GB, 1998–)`,
  `(GB)`, `(1998–)`, `(–2001)`; with neither, they are left out.

### 5.2 Confidence

If a source is unavailable, the verdict is still given, marked **lower confidence**, and names
the sources it is based on ("Based on MusicBrainz only"). A green verdict with a missing source
says so prominently (Q17).

How it applies in detail:

- `confidence` is `full` when every source answered, `partial` when at least one didn't. The
  verdict lists `based_on` (answered) and `unavailable` (didn't); the reasons are in the
  per-source summary (§4.3).
- **Optional sources** (Spotify, Last.fm, Deezer) that are not configured are in neither list
  and don't lower the confidence: the operator chose to run without them (ADR-18, ADR-20;
  Deezer is not configured unless `DEEZER_ENABLED`). Configured and failing, they count like
  any source: a failing Deezer that is on makes the result partial. Discogs without a token
  does too.
- Only a green reason names the missing sources; a red or amber verdict stands on what was
  found, and the page shows the lower confidence next to it.
- **No source answered**: there is nothing to judge. The level stays `green` (there is no
  fourth level), but `confidence` is `none` and `rule` is `no_sources`. The result page must
  not show "Likely free" then; it says the name couldn't be checked and offers to retry.

### 5.3 Result page content

1. The verdict, with a one-line reason ("*Blackbird* (GB, 1998–) has 12 releases",
   "Motörhead has 1,124,499 fans on Deezer") and its confidence.
2. Counts: exact and near matches, per source, and overall with the sources that found them
   ("3 artists with the same name, 1 with a similar name, found on MusicBrainz, Discogs and
   Deezer"). A MusicBrainz result with listener counts credits ListenBrainz. An optional source
   that is not configured (in neither `based_on` nor `unavailable`, §5.2) is no failure: it
   gets no card, only a quiet line ("Not used: Last.fm (not set up on this server)"). Every
   other unavailable source, an optional one that is configured and failed too, shows "Could
   not be checked" with its reason.
3. The list of matches, exact first, then by release count. Each source link carries that
   candidate's own popularity numbers, in words with their source: "185,037 listeners on
   ListenBrainz" (a MusicBrainz candidate), "41,873 listeners on Last.fm", "1,124,498 fans on
   Deezer", "30,000 followers on Spotify", "Spotify popularity 62 of 100". Numbers are never
   added up or compared across sources. The deciding match is marked; with rule `popularity`
   so is the number that decided (`deciding_metric`, §5.1). The page never reads the reason.
4. Availability (§3.9), a section "Online" after the matches and apart from the verdict: it has
   none of the verdict's colours and never changes it (ADR-33). One entry per platform and
   handle, in the order of the API: the platform, the handle as a link to its address
   (`blackbird.com`, `blackbird.bandcamp.com`, `@blackbird`) and the status in words. `free`
   shows "Free", `taken` "Taken". An unknown entry with reason `not_checked` (Instagram and
   TikTok always, YouTube without a server key, ADR-35) is no failure: it shows "Look it up"
   with the link, and a quiet note says that some platforms are not checked automatically. Any
   other unknown entry shows "Could not be checked" with its reason, worded as for a source. A
   line under the entries says that free only means not registered or not in use: a domain can
   still cost money, and a platform may refuse a name it holds back. With no usable handle (an
   empty array) the section says "No online handle to check for this name." A result without the
   field shows no section. The page renders what the API says and checks nothing itself.
5. Disclaimer and trademark links (§5.4).

While the check runs, the page says "Checking the music databases…" without naming them: which
sources run is the server's choice.

### 5.4 Disclaimer

Every result shows: "This is not legal advice. A free name here can still be a registered
trademark." It links to the USPTO and EUIPO trademark searches.

By the downloads of a logo (§6.7) the page says: "This is not legal advice. We claim no rights in
this logo. It was not compared with real logos, so another band's may look like it. A logo made by
a click may not be protected by copyright." What a logo promises and what not is in ADR-60.

---

## 6. Features

### 6.1 Shareable result URL (Q11)

`/check/<slug>`, where the slug is the name URL-encoded as typed (`/check/Black%20Bird`).
Opening it runs the check (usually from the cache). Bandmates can open the link.

### 6.2 Name variants (removed)

Removed in v0.3.0, see ADR-19.

### 6.3 Compare (Q11, Q14)

`/compare` takes **up to 5 names**. Each name gets a card that fills in as its check finishes.
Results stream through one Server-Sent Events request (`/api/compare`, §7.2). Cached names
appear at once. Names that differ only in spelling (same normalized key) are one name, and
each uncached name counts toward the rate limit like a single check (§8.2, ADR-11).

The page has five name fields; submitting them goes to the shareable URL
`/compare?names=a,b,c` (a name can't contain a comma). Each card shows the verdict, the counts,
the top match (the one that decided the verdict, else the first; with rule `popularity`, with
the number that decided it), a compact row of the name's availability (§5.3: a linked chip per
handle with its status, none when the array is empty) and a link to the full result.
A name whose check didn't finish gets an error card: a rate-limited one counts down until it
can be retried, and "Try again" checks that name alone with `/api/check`. A `400` shows the
server's message; a stream that breaks keeps the cards that arrived and is never reconnected on
its own (ADR-13).

### 6.4 Pages

- `/`: name input, short explanation, links to compare and the generator.
- `/check/<slug>`: result page (§5.3).
- `/compare?names=a,b,c`: compare view.
- `/generate`: name generator (§6.5).
- `/shortlist`: the names the visitor saved (§6.6).
- `/licences`: every font the site ships, for its pages, themes and logos, with its copyright
  line and its whole licence, linked from the footer (ADR-59).
- `/logo?name=…`: logos for a name (§6.7). The header has no link to it: "Make a logo" leads
  there from a result page, from the generator's found name and from a checked name in a box of
  a list.

The header of every page links to compare, the generator and the shortlist, the last with the
number of saved names. The footer of every page has the theme switcher (§9) and
a link to the licences.

### 6.5 Name generator

For a band without a name yet (ADR-19). On `/generate`, the button "Generate a name" has the
server make a random name, check it like any name, and try again until one is green, at most
**3 tries**. The page shows each try as its check finishes: the name, its verdict badge
and a link to its result page. The first green name is shown large, with a link to its full
result (`/check/<slug>`) and "Another one". When no try is green, the page lists the tries
with their verdicts and offers "Try again". A rate-limited try says how long to wait.

The page has three controls above the button (ADR-26, ADR-45, ADR-47). **Idea** is a picker
with "Any" and every idea of `GET /api/ideas` (§7.4), each shown as its label and example; the
page has no copy of the list, and the labels are the server's. Any sends no `idea`. All ideas
are offered whatever the word. **Length** is a row of buttons, "Any" and every level of
`GET /api/levels` (§7.5: One word, Short, Phrase, Sentence; again no copy on the page), and Any
sends no `level`. **Include a word** is an optional text field. All go with every request (§7.3),
and the page leaves out `idea` and `level` for Any and `word` when the field is blank. Each try
lists its words, and a **Keep** button on every word the server marks `keepable` fills "Include
a word" with that word and generates again, with the idea unchanged. A `400` is shown in the
server's words by its field: `empty_idea` and `unknown_idea` by the picker, `empty_level`,
`unknown_level` and `level_does_not_fit` by the Length buttons (the page never decides whether
anything fits), `word_does_not_fit` and the word errors by the word field (the message names the
word, and the idea when it is the idea that cannot take it); `bad_query` is a general failure.

The setup is in the URL, `/generate?idea=world&word=fox&level=short`, so it can be shared: the
URL is updated when a generation starts, and opening one fills the controls without generating.
The page checks the `idea` only against the list it loaded: an id the list doesn't have is Any,
and the URL it writes then has no `idea`; the `level` is checked the same way against
`GET /api/levels` (held while it loads, an unknown id is Any, only "Any" if it fails to load). A
link without `level` opens with Any. While the list is loading, an `idea` from the URL is held
and "Generate a name" waits for it (a URL without one doesn't wait). If the list fails to load,
the picker has only "Any", says so, and the page works as before. Anything else in the URL is
ignored, so an old link with a `mood` or a `pattern` still works.

**Show many names**, a second button, asks `GET /api/names` (§7.6) for a list with the same
idea, length and word, without `count`, and puts them in the URL like "Generate a name"
(ADR-51). The list is headed with how many names it has and that they are not checked (fewer
than 20 is normal), and says that some may be taken and, if a name has a Keep button, what Keep
does. Each name is marked "Not checked", with a "Check" button and a Keep button on every
`keepable` word that is not `included`; no name has a verdict before it is checked. Keep fills
"Include a word" and asks for a new list, and the
focus moves to the new list's heading when it arrives. The list replaces the tries and the found
name, and generating replaces the list; what is shown stays until a new list arrives, also when
the request fails. A `400` is shown by its field as above. A rate-limit wait does not hold back
lists, and goes on while one is shown. Going back to the page from a result page brings the
list and the controls back without a request for names, at the same scroll position.

**Checking in the list** (ADR-53). "Check" asks `GET /api/check` (§7.1) for that name and
answers on the same line: "Checking…", then the verdict's icon and short words and a link "More
info" to the result page. Lower confidence is marked "lower confidence". With confidence `none`
the line says "Couldn't be checked" and offers a new try; a failed request says "Couldn't check"
and does the same. The heading counts the checked names ("20 names, 3 checked", "all checked").

"Edit" turns the name into a text field. "Check" or Enter checks what it says, Escape or
"Cancel" leaves the name as it was, and "Undo" brings the generated name back. An answer is only
shown next to the exact name it is for. A blank name is not checked, nor is one the box already
has an answer for. The server's message for a `400` is shown at the field. A changed name has no
Keep buttons.

A rate-limited check says in its box how long to wait and counts down, and every "Check" and
"Generate a name" waits that long; lists and Keep do not. Several checks may run at once. An
answer for a name the box no longer shows, or for a list that is gone, is dropped. Back also
brings the changed names and verdicts; a check that was running comes back as not checked. Each
answer is announced with its name, and the focus stays in the box.

Generation (`crates/core`, ADR-47, ADR-49):

- **Ideas.** An idea is a way to make a name that means something. The ideas and their words are
  data, `crates/core/ideas.txt`, compiled into the crate and parsed once; its header explains the
  format, and a bad line fails the tests with its number. An idea has an id (kebab-case, part of
  the API and of page URLs), a label, an example, a weight, its own word lists and its
  templates:

  | Idea (`id`) | Weight | Example | Names |
  |---|---|---|---|
  | Invented word (`invented-word`) | 33 | Moitu | one invented word |
  | Sunny side (`sunny-side`) | 12 | Breakfast With Foxes | a friendly pattern with a noun: Hello *x*, *x* for Two, Weekend at the *place* |
  | Colour and taste (`colour-and-taste`) | 6 | Honey Static | *colour or taste* *thing* |
  | Small story (`small-story`) | 8 | The Summer I Swam | a friendly pattern with a verb: Teach Me to *verb*, The Night We *past* |
  | State falling apart (`state-falling-apart`) | 2 | Collapse of Mercy | *state* of *inner thing* |
  | Clash (`clash`) | 2 | Pale Rust | *soft word* *hard word* |
  | World (`world`) | 2 | Drowned Bells | a scene's *adjective* *noun*: a flooded town, a closed factory, a hospital at night |
  | Unfinished scene (`unfinished-scene`) | 2 | Before We Burn | Before We/They *verb*, After We/They *past* |
  | Shifted saying (`shifted-saying`) | 18 | Like Saints to the Slaughter | a known saying with a slot, or a whole shifted saying ("Time Waits for No King") |
  | Found phrase (`found-phrase`) | 15 | Lemon Zest | a whole phrase or scene ("We Took the Long Way") |

  A template is fixed words and slots, and each slot takes a word of one list of the idea. It is
  a phrase or a clause. A scene of the world idea has two lists of its own, never mixed with
  another scene's.
- **Bright ideas** (M10.14, ADR-52). The sunny side has 14 patterns: Hello, Good Morning, Dear,
  Half Past and Postcards From the *noun*; Breakfast With and A Pocket Full of *plural*; The
  *noun* Next Door; *noun* for Two, Parade, Season and on the Radio; Weekend at the *place*; and
  Club *noun*. Its nouns, plurals and places are its own lists.
  The small story (M11.3, ADR-54) has 10 patterns for a verb: Robots Can't, Teach Me to, Too Shy
  to, Don't Forget to and Nobody Told Me to *verb*; *verb* Before Breakfast and in the Kitchen;
  The Night We, The Summer I and Everybody *past*. Its verbs, plain and past, are its own lists.
  A fixed word of a template may have an apostrophe inside.
- **Whole names** (ADR-49) are templates without a slot: each was read and approved by the
  maintainer, and was not found taken when added. A word of one may have an apostrophe inside
  ("Don't Stop the Sunrise"). None of its words can be kept, none counts as a content word, and
  it takes no word to include.
- **Drawing.** An idea by weight, then one of its templates, then one of the names the template
  can make. The templates are weighted by the square root of their number of names, so a
  template with three names is not repeated as often as its share of the templates would make
  it, and one with two slots does not take over its idea. A whole name weighs as much as a
  template with one name, so the templates of the shifted saying get about 14 % of its draws.
- **Safety**, for every name: a few names are never made (well-known names and titles the
  templates can spell, "Burning Cross" and "White Patient", and slogans and names of hate groups
  that a typed word would complete, such as "White Power" and "Final Solution"); `blood` and `soil` never meet
  ("Blood and Soil" is a Nazi slogan); a skin colour (black, white, grey, gray, red, yellow,
  brown) never comes directly before a person (marked in the idea data, or a person noun of the
  word lists); no word twice and none inside another (a word of under three letters only counts
  when equal), except a saying that repeats a word on purpose ("Dust Before Dust") and a whole
  name ("Here Today Here Tomorrow"). Every word of
  the ideas is checked by a test against the blocklist of the word lists
  (`crates/wordlist/blocklist.txt`), with a short allow list that gives a reason per word.
- **Levels** (ADR-44). A visitor may ask how long the name is. The level is the word count, a
  word being a part between spaces:

  | Level | Words | Example |
  |---|---|---|
  | `one` | 1 (only an invented word) | Moitu |
  | `short` | 2 | Pale Rust |
  | `phrase` | 3 to 5, a noun phrase | Collapse of Mercy |
  | `sentence` | 3 or more, a clause | Before We Burn |

- **Options.** `ubn_core::generate_with` takes a seed, an optional **word to include**, an
  optional **idea**, an optional **level** and a list of ideas to avoid.
  - **Word to include:** one word of 1–20 letters (any script; no spaces, digits or
    punctuation), trimmed, validated in core. It is always in the name, once marked `included`.
    - A slot takes a **noun**, a **plural noun**, an **adjective**, a **verb** (plain form), a
      **past** form or a **place**, as its list says. A place takes only the words of its list,
      so no other typed word follows "Weekend at the". A word of the word lists goes into a slot
      of one of its parts of speech, in that form (`wolf` as "Wolf" or "Wolves", `slept` as
      "Sleep" or "Slept"). The typed form is preferred: when the drawn idea has a slot for it,
      half the draws take it.
    - The word lists lack many everyday verbs (`eat`, `forget`, `play`). They are listed in
      `crates/core/everyday_verbs.txt` with their forms, only for the word to include (ADR-54):
      "eaten" takes a verb slot as "Eat" and a past slot as "Ate". One marked as only a verb is
      never taken as a noun. One that is a noun too keeps its noun names, but for a past form
      ("fought").
    - A word in a slot's own list always fits that slot, as the list writes it, so every
      `keepable` word can be used again.
    - A word the word lists lack takes the kind of the idea list that has it, and a skin colour
      is an adjective ("Black Cathedral"); any other word, an adverb too, is a singular noun, written with its first letter raised (`Zephyrine`,
      `McKay`). So a kept invented word works ("Collapse of Anaros").
    - A whole name has no slot, so a shifted saying with a word is one of the templates.
    - The fixed words of a template (`of`, `We`, `Before`) are not keepable. A typed word is
      never set in a template that has it, or its plural, as a fixed word ("Radio on the
      Radio", "Breakfast With Breakfasts").
  - **A word that names a group of people is refused** (ADR-48): a religious, ethnic or national
    group, a sexual orientation, a gender identity or a disability, in the singular or plural,
    whatever the case, and the slurs for them. The list is `crates/core/groups.txt`; its header
    says what belongs in it. It is refused with every idea and level and without either.
  - **Some other words are refused the same way** (ADR-52, ADR-54): surnames of leading Nazis,
    "nazi" and its forms, the names of the well-known concentration and extermination camps,
    holocaust, shoah, genocide, swastika, gestapo, kkk, and the words for rape, sexual abuse of
    adults and children, and lynching, in their usual forms and spellings. The list is
    `crates/core/refused.txt`, handled like the groups; the message only says that the word
    can't be used.
  - **Any other word never fails** without a chosen idea and level.
  - **A chosen idea** is used for every name, never another one. A level it has no template of
    is `level_does_not_fit`; a word that no slot of it can take is `word_does_not_fit` (the
    invented word and the found phrase take none). With a level and no idea, a level no name can have with the word
    is `level_does_not_fit` (`one` with any word). Core judges this from the names that can be
    made, never from a seed, so a request fits for every seed or for none (ADR-32).
  - **Ideas to avoid** apply only when the idea is drawn. If they would leave nothing, they are
    ignored. The server passes the ideas of the earlier tries of a request (§7.3).
  - The result is the name, its idea and its **words** in order, each with its text, whether the
    page may offer to keep it, and whether it is the included word. An invented word is not
    keepable when the idea or the level was chosen, since keeping it would be refused.
- **A list of names** (M10.9, ADR-50): `ubn_core::generate_list` takes the same options and a
  count and makes up to that many names, a pure function of them. No source is asked, so the
  names are unchecked (§7.6).
  - The ideas that fit the options share the list by their weights: each gets its weight's
    share, rounded down or up, and over many seeds exactly its weight. The order is shuffled.
  - Within an idea, a name comes from the templates the list has used least that still have a
    free name, so no template comes twice while another of its idea has one. A whole name is a
    template of its own.
  - No two names are the same or share a content word, the word to include excepted. A whole
    name has no content words, so its words of three or more letters are compared instead,
    without the function words the, you, for, and, all, was, who, not, has, let, out, too, its
    and but. Words are compared by their forms: those of the word lists, and regular endings
    (`king`, `kings`).
  - When an idea runs out of such names, its places go to the others by weight. When all have,
    the list is shorter.
  - It is refused exactly when a single name would be, and otherwise has at least one name.
- **Word lists** are generated from Open English WordNet and SCOWL by `cargo run -p wordlist`
  (ADR-28) into `crates/core/words`; do not edit them by hand. The generator takes no names from
  them: core reads the words, their forms and which nouns name a person, for the word to include
  and to keep invented words from being listed words.
- **Measuring.** `cargo run -q -p ubn-core --example generator_samples -- 60` prints the names of
  seeds 0–59 with their ideas, and takes `--word`, `--idea` and `--level`; each PR that changes
  the ideas lists such samples. `generator_stats -- 10000` prints the distinct names, per idea
  the share next to the weight and its distinct names, the average words per name and letters and
  syllables per content word, the share of long words and the most repeated words. A **content
  word** is a word of an idea's list, the word to include or an invented word. It then counts the
  lists as a visitor sees them (M13.2: 300 visitors with fixed seeds, 15 lists of 20 each): the
  names seen before, the ideas of a list and the lengths and letters of the invented words. The
  counting is in `crates/core/src/stats.rs` and `stats/lists.rs`. Which of the listed names are
  the exact name of an artist in the MusicBrainz sample dump is counted by `taken_names` of
  `crates/nameshapes`. A PR that changes the ideas shows these numbers before and after
  ([CONTRIBUTING.md](CONTRIBUTING.md#numbers-for-the-generator)).
  `generator_review` (M10.2) is the **blind review**: the stats cannot say whether a name is
  good, so a person marks names as good, fine or bad. It writes a sheet of numbered names in a
  shuffled order, which can mix the names of two builds (the other one exported to a file, also
  one of a build before M10.5) and shows no run, idea, level or seed; those are kept in a
  separate key, and a key of another sheet is refused. From the marked sheet and the key it
  prints the good, fine, bad and unmarked names per run, idea, level and draw. The commands are in
  [CONTRIBUTING.md](CONTRIBUTING.md#blind-review-of-generated-names). A PR that changes the ideas
  or their words includes a blind review.
- Generation is a pure function of the seed and options: `ubn_core::generate_name(seed)` is the
  case with no options. A small PRNG in the crate (SplitMix64) turns the seed into picks, so the
  same seed and options give the same name on every platform, until the ideas or lists change.
  The server draws a new seed from the OS for every try.
- **Invented words** (M10.7, ADR-46): `ubn_core::invented_word(seed)` makes a word with the
  sound of an old myth (`Moitu`, `Orpazu`). The invented-word idea makes a name of one.
  - A letter model (which letter follows the last two) is learned from about 185 names of
    mythology in `crates/core/invented/names.txt`. A word is walked letter by letter and only
    takes letters that keep the sound rules.
  - **Sound** (`crates/core/src/generator/invented/sound.rs`): 5 to 8 letters; no three
    consonants or three vowels in a row; only listed pairs of vowels, of consonants at the start
    and of consonants inside a word (so no `db`, `tn` or `gn`); only listed endings, and none in
    `che` or `she`; no two or three letters said twice in a row (`Nanara`). `y` is a vowel, except as the first letter,
    where a vowel must follow and it is a consonant.
  - **New:** not a form of a word of the word lists, not a source name, not within one letter of
    one (one letter added, left out or replaced, or two neighbours swapped), not a piece of one
    (`Ersephon`) and without a whole source name of 5 letters or more in it (`Khonsusa`).
  - **Safe:** not an entry of `crates/wordlist/blocklist.txt` as a whole, and none of the strings
    of `crates/core/invented/fragments.txt` (slurs, profanity, sexual and hate words) inside,
    as written or by ear (`kunt`).
  - **Never a group or refused word** (ADR-62): no word of `groups.txt` or `refused.txt`, nor its
    plural in `s` or `es` (`Irish`, `Amishes`), whatever else the word means.
  - **No real word or common name** (ADR-62): no English word, first name or place name of
    `crates/core/words/real.txt`. The list holds the words, upper-case words and proper names of
    SCOWL up to size 70 that a word could spell (`Legal`, `Humus`, `Nathan`). Rarer words
    (`abada`, `litus`) and names that SCOWL lacks can still come up. `cargo run -p wordlist`
    makes the list ([crates/wordlist/README.md](crates/wordlist/README.md)). It has to be made
    again when the source names or the sound rules change; a test fails until then.
  - The same seed gives the same word until the names, the rules or the lists change.
    `cargo run -q -p ubn-core --example invented_samples -- 40` prints the words of seeds 0 to
    39, and `-- 10000 --stats` the number of distinct words and of walks per word.

A try counts as **green** only with a green verdict and a confidence other than `none` (§5.2):
a name no source could answer is not offered. Each try counts against the per-IP limit like
a check of that name (§8.2).

### 6.6 Shortlist

Names the visitor wants to keep (M11.2, ADR-55). There are no accounts: the list lives in the
visitor's browser.

- **Save.** A name of the list on the generator page, a try, the found name and the name of a
  result page each have a "Save" button, which reads "Saved" once the name is on the shortlist
  and removes it when pressed again. In a box of the list it saves the name the box shows, a
  changed one too. A new list leaves the shortlist alone.
- **The same name.** Names that differ only in case or in spaces around and between them are
  one; the first spelling stays. The list holds up to **100** names; past that, "Save" says the
  list is full and saves nothing.
- **Storage.** Only the names, as the visitor saw them, newest last, in `localStorage` under
  `ubn.shortlist` as `{"version": 1, "names": [...]}`. No verdict is stored. The names go to the
  server only to be checked. Open tabs follow each other.
- **A browser that stores nothing** (blocked, private, full): the list works until the page is
  closed or reloaded, and the site says so under the pressed button and on `/shortlist`.
- **A stored value that can't be read** (broken, foreign or of a newer version) is left as it
  is. The list starts empty and is not stored, and `/shortlist` says so and offers to discard
  the stored value.
- **The page `/shortlist`** shows each name in the box of the generator's list, without "Edit"
  and "Keep": "Check" answers in place, then "More info". No name is checked by itself, and one
  rate-limit wait holds back every box. "Remove" leaves "Undo" in the name's place, for the
  latest removal only. "Remove all" asks first. Without names the page links to the generator.
  Back from a result page brings the answers and the chosen names back.
- **Compare.** Each name has a checkbox; "Compare" opens `/compare?names=…` (§6.3) with up to
  five chosen names. With up to five saved, all are chosen at the start, otherwise none. A sixth
  is refused with an explanation. A name with a comma can't be chosen.

### 6.7 Logos

A logo is drawn for a name by rules, without a model (ADR-56), by the crate `crates/logo`. Most
styles have letters of their own; five start from open fonts (ADR-59). The page `/logo` runs the
crate in the browser (ADR-58).

- **In:** a name, a style, a seed and a slider from 0 (readable) to 1 (extreme); a value outside
  counts as the nearer end. **Out:** outlines in layers, each with a role (the outer lines and
  marks of the letters, lines inside them, a solid shadow, or pieces of paper), and an SVG in one
  colour (`currentColor`) without a background, with nothing of the name in it.
- **Styles:** each has an id that never changes (`groove`, `bat-wing`, `splinter`,
  `spearhead`, `rot`, `shards`, `claw`, `tree`, `tree-roots`, `cut`, `stack`, `script`, `paper`,
  `bubble`, `badge`) and an English name.
- **The same input gives the same logo,** to the byte, natively and as WebAssembly. A new version
  of the crate may draw it differently.
- **Errors:** an empty name; more than 100 characters (§4); a character the style has no letter
  for, which the error names; and a name that is never drawn (below).
- **Letters (grid set):** A to Z, digits, `& + - _ = . , : ; … ! ? ' " / \ ( ) # * % $`, the other
  forms of apostrophe, quote and dash, ß as its own letter, and the accented letters of Western
  and Central European names (é, ö, å, ø, ł, č, ő and the like, with Æ, Œ, Þ, Đ). Every
  style draws all of them and refuses the same others, whatever a font has. Lower case is drawn as
  capitals, except in Script, Paper and Bubble.
- **Lines:** in Groove, a name of up to 8 characters is one line (in the black metal looks up to
  11, in the death metal up to 8, in the root looks up to 9, but two words always get a line
  each there). A longer one is broken between words so that the block is about 2.4 times as wide
  as high and its lines are about alike. "of", "the" and other small words stay with the word
  after them, or at the end of a name with the word before, so they never stand alone or at the
  end of a line that another follows.
- **Groove**, the default: round letters of parallel lines, every line of words
  stretched to about one width, and a long line that grows out of a stem of the last letter (or
  else the first) and runs under the word. A plain round bowl (O, 0, Q) is left alone, so that an O
  does not read as a Q, and so is a letter that ends flat at the bottom (E, S, L), where the line
  would have to loop back. Where no letter can take the line, there is none.

| Slider | Lines side by side | Long line under | Base line |
|---|---|---|---|
| 0 to under 0.2 | 2 | no | straight |
| 0.2 to under 0.25 | 2 | yes | straight |
| 0.25 to 0.75 | 3 | yes | straight up to 0.6, then waving |
| over 0.75 | 4 | yes | waves more, up to 1 |

  Along the way the pen gets a little finer and the letters a little narrower. The seed sets the
  weight of the pen, the width of the letters, how round they are, the gap between the lines and
  the way of the wave (arch, bowl or swing).
- **Metal looks:** letters of single strokes that swell and run out into points, drawn for
  black metal. The letters touch and overlap, ink rounds the corners between their strokes,
  partners left and right of the middle have the same width, and the letters at the rim are
  wider and rise into horns. Small words ("of", "the") are small and plain, like signs, from
  which nothing grows. A blade is the letter's own stroke carried on, and everything added is one
  piece with a letter; horns, the spear of two letters and the tangle are thrown out where they
  would kink, clot or cross an S or a round bowl. Never drawn: crosses, pentagrams, and what
  looks like a forbidden sign (below).

| Style | Look |
|---|---|
| Bat wing | slim sickle letters, high horns, blades that lean outwards, thin skin hung between the lower blades |
| Splinter | the same letters, frayed: slivers peel off the strokes, thorns grow on the blades, and a long blade runs in under the word from each outer letter |
| Spearhead | narrow spear letters with tall blades; a stem near the middle runs down into a point, or two letters meet in one |

  In these three, 0 is a pointed word to read; up to about 0.5 the blades grow to their full
  length; from 0.5 to 1 a tangle of thin blades crosses behind the letters, in mirrored pairs,
  with a gap round each letter. The seed picks one of six builds (six seeds in a row are all
  six: which strokes grow, how far, and the frame) and sets the weight and width of the pen.
- **Death metal looks:** heavy letters pressed into each other. Each letter cuts a clear gap
  into those behind it, and the letters with a hole (A, B, D, O, P, Q, R, 0, 4, 6, 8, 9) are in
  front, so the holes stay open. The gap may cut a small piece off the letter behind, which stays
  where it is; crumbs are left out. No horns, thorns, skin or tangle. Small words and signs stay
  plain. What is never drawn holds here too.

| Style | Look |
|---|---|
| Rot | swollen soft letters with drops of uneven length that hang from their feet, never two close together; a drop has a heavy end, and none hangs from the middle of a T, I, O, U or Q |
| Shards | letters of their own, cut straight like knives, a little crooked, with long sharp edges |
| Claw | heavy letters with a clean edge, some ends ripped open, and a thick claw that reaches in under the word from each outer letter |

  In all three the full look is there at 0, and the word reads. Up to 1 the horns and points get
  longer and more ends are ripped, and in the last part the drops, knives and claws grow further.
  The seed picks one of six builds, as in the black looks, with a stronger arch of the lines.
- **Root looks:** heavy sickle letters that touch, and two words always stand on two lines. A root
  is the stroke of its letter carried on, as wide as the stroke ends and in the way it runs, and
  it runs out into a point. Feet about as far left as right of the middle are stretched to the
  same place on both sides, and what grows from them mirrors each other. Where no foot of a letter
  is near, a stroke leaves the lowest part of that letter for it. The outer letters come first;
  under a narrow letter between two others there may be no root of its own. The roots and boughs of
  a name on several lines grow only under its lowest line of large words and over its highest. A
  round letter stands on both flanks, a V or a W has flat roots right at its point, and a letter
  that stands alone on one stem spreads into two roots of uneven length. Everything that grows is
  one piece with a letter. A line whose letters have marks above gets more room above it.

| Style | Look |
|---|---|
| Tree | every root forks into a long one outwards and a short one down, with thin side roots, all on level ground; free forked boughs above, the outermost longest |
| Tree roots | the same roots, with only short bare blades above |

  At 0 both are a heavy word to read, and nothing grows yet. Up to 1 the roots and boughs get
  longer and take more side roots and twigs. Main roots run their full length; a side root or twig
  stops short of what is in its way, and is left out where it would start or end close beside
  another.
- **Cut,** the metalcore look: tall, narrow capitals on a grid, of letters of its own (ADR-64).
  A free end of a stroke is cut on the slant like a knife edge, never where strokes join. Small
  words are lower and hang at the top of their line (in the block they stand between its rows).
  The seed picks one of six builds (six seeds in a row are all six), and sets the weight and width
  of the pen:

| Build | Look |
|---|---|
| Spires | a stem of the first and of the last letter of the lowest line runs down into a long point; worn |
| Slash | one flat cut through the name, at about three quarters of the height (two for several lines: the first and the last); the halves slip a little; worn |
| Long stroke | a stroke turns out of the first or the last letter and runs under the name into a point, or lies under it by itself; clean |
| Thin and wide | hairlines far apart, with one tall heavy letter, never one of a small word; clean |
| Block | each line as wide as the others, small words between bars; a single line lies between two bars; no word is split; worn |
| Leaning spires | wider, leaning, clean spires |

  A letter without a stem for a long point leaves it to the next one (an O, and a B, which would
  read as a Greek beta). The point of an I or a T runs straight down, or it would read as a J. The
  letters are narrow, so a name stays on one line longer than in Groove. At 0 the name is a plain
  word to read; up to 1 the points and the stroke grow longer, the halves of the slash slip
  further, the tall letter gets taller and the surface more worn. Wear never cuts a stroke through,
  closes a hole or leaves a loose piece, and is the same for the same seed.
- **Styles from open fonts:** the letters come from a font, and everything else is drawn: they are
  set by the room between them and not by the font's table, small words are smaller or in lower
  case, and an accent that a font lacks is the crate's own. A shadow or a piece of paper is a layer
  of its own, with a clear gap to the letters, so that the logo works in one colour. A shadow never
  shows through the hole of a letter, and what is too small to print is left out.

| Style | Look | Fonts |
|---|---|---|
| Stack | capitals in lines of one width, bent as one block, with a solid shadow | Anton, Shrikhand, Bevan, Dela Gothic One |
| Script | a rising line of joined letters with a tail drawn out of the last or the first letter, and a shadow | Oleo Script, Shrikhand |
| Paper | letters cut out of paper, one piece for each letter or a strip for each word, with scissors or torn; on dark paper only the rim is drawn | Anton, Bevan, Dela Gothic One |
| Bubble | fat letters that lie over each other, with a shadow and a shine | Bagel Fat One, Coiny |

  At 0 all four are a plain word to read. Up to 1 Stack bends more and its shadow gets deeper,
  Script gets steeper with a heavier tail, Paper gets crooked and jumps, and Bubble turns, jumps
  and overlaps more. The seed picks one of six builds (six seeds in a row are all six): in Stack
  the bend (fan, rise, vault, waist, flag, bulge) and the shadow, in Script the tail (sweep, band,
  turn, forwards, fork, wave) and the shadow, in Paper the pieces and how they lie, in Bubble the
  case, the line and the shadow. It also picks the font; Stack takes no narrow font for a short
  line and no wide one for a long line. In Stack no line is stretched so far that an O looks like a
  D. In Bubble the holes of the letters and the slots of an E stay open: no letter covers them.
- **Badge** (ADR-63): an emblem of a thing in the name, or a monogram of its initials, with type
  from three fonts (Outfit, Anton, Bevan), one line width and one colour, no shadow.
  - **Emblems** are drawn for this project. A list by hand says which words lead to each, with their
    other forms ("suns", "sunny", "the Sun's"), as whole words. **No emblem without a reason:** a
    name without such a word has none, and none is ever picked at random. A name with two things
    shows the one of its last word in three seeds and the other in the next three.

| Build | For a name | Look |
|---|---|---|
| Above | with an emblem | the emblem over quiet, widely spaced type; a long name takes several lines, so the emblem stays large |
| Between | with an emblem | two heavy parts of the name set to one width, the emblem between them with a line on each side; small words ("for", "at the") stand in the place of one line |
| Ring | with an emblem | the name around the emblem, inside a thin ring |
| Woven | without | the initials, at most three, each set lower than the one before and passing over and under it in turn where the two cross cleanly, else side by side, over the small name; one initial stands in a ring or a frame |
| Mirrored | without | the first two initials, each beside its mirror image, in a frame over the small name |

    A weave is clean if every gap leaves a clear part of each stroke beside it and lies on no corner,
    and nothing crosses the foot of a Z or an L, which with a stem across it reads as a 4. An I
    stands beside its neighbours.

    Seeds in a row go through the builds (three with an emblem, two without) and change the type,
    the weight and the layout. Slider: heavier type and lines, wider spacing and a larger emblem.
  - **Initials** are those of the words that are not small. They are **never drawn as a monogram**
    if they hold a code of the far right: SS, SA, NS, HH, AH, HJ, SH, KZ, KKK, BH, WP, WAR, ZOG or
    NPD (`crates/core/src/initials.rs`). Initials with F, H, I, K, S, X, Y or Z are not mirrored,
    since the two halves would make a sign, nor those with an L first, unless a J, M, T, V or W
    stands under it: the foot of the L across the middle of another pair makes a cross. No ring
    stands around a letter with crossing arms, or around an A, C, P or R. Where
    there may be no monogram, and for a name without letters A to Z ("1984"), the type stands alone,
    above or between lines.
- **Colours:** a file is black, white, or in the colours of its style. The crate has a small set for
  each style, by the role of a layer: Groove has a red, an orange, a teal and a mustard line, Paper
  two papers and a colour for the letters on dark paper, Stack, Script and Bubble a letter and a
  shadow, and every metal look, Cut and Badge one colour. Nobody knows the ground a logo will stand
  on, so letters, lines and papers have a contrast of at least 3.5 : 1 to black and 3 : 1 to white.
  A shadow is dark, at least 2.5 : 1 from its letters, and may fade into a black ground.
- **SVG files** have the shapes of the logo on the page and besides them only a width and height, a
  `<title>` (the name) and a `<desc>` (logo or small mark, style, seed and slider), both escaped.
  No script, font, style sheet, link or outside address.
- **The small mark** is one letter in the style and seed of the logo at slider 0, in the middle of a
  square, with a sixteenth of the side free around its longer way. The letter is the first letter or
  digit of the name, as a capital and with its accent: T for `„Thé Moor“`, A for `...And Oceans`, 1
  for `1349`. (Paper and one build of Bubble may draw it as a small letter, as they do in a logo.)
  A `$` counts as a letter, since a name has it for an S. A name without any gives its first sign:
  `!` for `!!!`. In Stack the mark has the font of the logo. In Badge the mark is the emblem of
  the logo alone, and for a name without one its first letter, in a ring unless that would make
  another sign of them (as around an X, a T or an A). The plain letter decides, so an accent changes
  nothing; a letter that is no plain one with accents (Æ, Ø, Ł, Þ, ẞ) has no ring.
- **Thin lines:** the crate says whether a logo has a line thinner than 0.3 mm on a print 30 cm wide.
  Points don't count, since every blade runs out into one and only gets shorter in print. What
  counts is a piece longer than 2 mm that a pen of 0.3 mm can't draw, and that either joins two
  parts, or stands alone, or ends as wide as it starts.

**Never drawn** (ADR-61).

- **Names.** A typed name is refused if one of its words is a refused word of the generator (§6.5),
  or if it has a hate slogan of the generator in it or one of a short list for typed names: Sieg
  Heil, Deutschland erwache, Ein Volk ein Reich ein Führer, Alles für Deutschland, Meine (or
  Unsere) Ehre heißt Treue, Blut und Ehre, Blood and Honour, Blut und Boden, Blood and Soil, Arbeit
  macht frei, Combat 18. All lists are in core and are not complete. One refused word is allowed
  here, since it is a common surname: "Lynch" ("David Lynch", "Lynch Mob"). Its other forms
  ("Lynching") are refused, and it is still no word to include (§6.5).
- **"Lynch" before a group of people** is refused, since the two together call for violence: "lynch"
  right before a word of the group list (§6.5, `crates/core/groups.txt`). Between them may stand
  signs, spaces and words that only say which or how many of them are meant ("Lynch all those …"):
  a, an, the, this, that, these, those, them, my, your, his, her, our, their, all, any, both, each,
  every, more, of, other, some. The page names the whole part, as for a slogan. It is read as below,
  and the words may be run together, with two limits that keep names apart from the call: "a" or
  "an" run into the next word counts only if it is run into the word before it too (so "Lynch
  Asami" is drawn), and a word of the list needs at least one letter (1980 is a year, though its
  digits spell "igbo"). "Lynch", "David Lynch", "Lynch Mob", a group's name without "lynch" and
  "Lynch and the …" are drawn. A surname that is on the list too ("Lynch French") is refused after
  "Lynch".
- **How a name is read:** in any case, with or without accents, whole words only, with any sign or
  none between the words of a slogan, and `&`, "and" and "und" alike. Seen through are letters with
  signs or spaces between them (`N.a.z.i`, `n a z i`), a word in two halves that is the whole name,
  digits, `$` and `!` for letters (`h1tler`), and a letter three times or more in a row. Not seen
  through are other spellings (`Hittler`), a refused word inside a longer one (`Hitlerland`), and
  a number in words.
- **Numbers.** 1488 is refused, also as 14 and 88 with only signs or spaces between, and digit by
  digit. 88 and 18 are drawn, but not in the sharp styles: the black metal, death metal and root
  looks, and Cut. It counts as a number of its own when no other digit touches it: 1988, 188 and
  1349 are drawn everywhere, and so is an ordinal ("18th").
- **A word that names a group of people is drawn,** unlike one to include in a generated name
  (ADR-48): here nobody puts a verb before it, except where "Lynch" stands there (above).
- The engine refuses before anything else, for logos, the pictures of the styles, the files and
  the small mark alike. The name check, comparing and the shortlist take every name as before.
- **Signs.** No letter, small mark or pair of letters comes near a Sig rune, a swastika, a
  Wolfsangel, the black sun, an equal-armed Celtic cross, or the Odal, Tyr, life or death rune. The S
  is always round, and the Z has no bar. A test compares them in every style, and in Badge also
  every emblem and every monogram of two initials; a person looks at a contact sheet after each
  change of a letter. Runes and swastikas typed as text are letters that no
  style has.

**The page `/logo`.**

- A field for the name with "Draw", a slider from "Readable" to "Extreme" (a native range input,
  0 to 100 in steps of 5) and six logos of the name, with "Six more" for the next six. One is
  chosen and shown large, white on black and black on white, whatever the theme. No verdict.
- With more than one style, the styles are offered as pictures of the name, as one group of radio
  buttons. With one there is no chooser. Up to 1023 px wide they are one row that is swiped
  sideways, with the next picture cut off at the edge. From 1024 px they are at most two rows of
  seven; more than 14 styles make the two rows longer, and these scroll sideways, never the page.
  The chosen style has a check mark and is brought into view: when it is chosen, by a link and by
  Back. A picture out of view is drawn when it comes near.
- **The URL** is `/logo?name=Morra&style=groove&seed=8&slider=50`. `seed` is that of the chosen
  logo, a whole number from 0 to 999999999; the six shown are the six seeds in a row around it
  (`seed` 8 is the third of 6 to 11). `slider` is in per cent. A missing or unfit `seed` is 0, a
  missing or unfit `slider` 50, a missing or unknown `style` the first. So a link shows the same
  logos, until a new version of the crate draws differently. A new name and "Six more" add a
  history entry; choosing, the style and the slider replace it.
- **Drawing** runs in a worker, one logo at a time, the chosen one first and the pictures of the
  styles after the six. The page says "Drawing…" until the six are there, stays usable, and shows
  only what answers its newest question. While only the slider has moved on, the older logos stay,
  dimmed.
- **Take it with you:** under the chosen logo are its files and those of the small mark, in black,
  white or the colours of the style (one group of radio buttons, black at the start):

| | SVG | PNG, transparent |
|---|---|---|
| Logo | yes | 3000 px on the longer side: the width, or the height of a logo that is higher than wide |
| Small mark | yes | 512 and 32 px |

  Both are shown at 240, 64 and 32 px (the longer side) on a ground they are seen on, the colours of
  the style on black and on white. The longer side is the limit so that no picture has more than 9
  million pixels (36 MB while it is made), which a phone can do. The engine makes the files for the
  chosen logo only, after the six logos. Until those of a newly chosen logo are there, the buttons
  wait. A file is saved only by a click on its button. If the browser can't make a PNG, the page says
  so and points to the SVG. A hint appears when the logo has thin lines, and the text of §5.4 always
  stands there.
- **File names** are the name, the style and the variant: `Mörk Tånd - Bat wing - black.svg`,
  `Mörk Tånd - Bat wing - mark colour 32px.png`. In the name, `/ \ : |` become a dash, and
  `* ? " < >`, control characters and invisible ones are left out, as are dots, dashes and spaces at
  its ends. It is cut after 50 characters. A name that Windows keeps for a device (`CON`) gets a `_`
  in front, and a name with nothing left is `logo`.
- **Errors** are shown in words: no name; a name that is too long; a letter the style lacks,
  which is named; what is refused in a name, which is named too (`“Nazi” can't be used in a logo.`);
  88 or 18 in a sharp style, with the advice to choose another, which the picture of that style says
  as well; an engine that didn't load, stopped, or can't run for want of WebAssembly,
  with "Try again".
- Each logo is a picture with the name and style as its text, and every control works by
  keyboard. Drawing and the files send nothing to the server, and nothing is kept. The name is in
  the URL, so opening a link or a reload names it to the server.

---

## 7. API

| Endpoint | Returns |
|---|---|
| `GET /api/health` | `ok`, the version. |
| `GET /api/check?name=<name>` | Full result: query, normalized key, verdict, confidence, sources used/unavailable, counts, matches, `checked_at`, `cached`, and the `availability` of the name online (§3.9). |
| `GET /api/compare?names=<n1>,<n2>,…` | SSE stream: one `result` event per name (with the `/api/check` result, availability included, or an error), then `done`. Max 5 names (§7.2). |
| `GET /api/ideas` | The ideas the generator can be told to use: `id`, `label` and `example` of each (§7.3). |
| `GET /api/levels` | The levels of a generated name: `id`, `label`, `example` and `words` of each, shortest first (§7.5). |
| `GET /api/names?count=&word=&idea=&level=` | Up to 20 generated names with their words, not checked (all four parameters are optional, `400` as for `generate` or for a bad count). No source is asked (§7.6). |
| `GET /api/generate?word=&idea=&level=` | SSE stream (all three parameters are optional, `400` if invalid or if the word or the level does not fit the idea): one `attempt` event per try (the generated name with its `/api/check` result, or an error, and its words), then `done` with the green name or `null`. At most 3 tries, one at a time (§6.5, §7.3). |

Input rules: names are trimmed, 1–100 characters, and must normalize to a non-empty key.
Anything else returns `400`.

### 7.1 `GET /api/check`

How a check runs (`crates/server`, `check`):

- First every source's cache entry is looked up. A fresh one (§8.1) is used as it is; the
  other sources are searched concurrently and an available answer is stored. **Deezer is never
  cached**: when it is on (§3.8) it is searched on every check. The MusicBrainz candidates then get their
  ListenBrainz listener counts (§3.7), from their own cache entries or from ListenBrainz, after
  the MusicBrainz answer is stored. Then `summarize` and `verdict` (`crates/core`) make the
  result.
- A check that needs a search of a configured, cached source is **uncached** and counts
  against the client's rate limit (§8.2) before anything is sent upstream; with the limit
  spent it is refused with `429`. Deezer's search and ListenBrainz's counts don't count.
- A source that can't answer makes the result **partial**, never an error: still `200`, with
  the source listed as unavailable and the verdict's `confidence` lowered (§5.2). With no
  source available it is `200` with `confidence: "none"`.
- A cache that can't be read or written is logged and treated as a miss: the check never
  fails because of the cache.
- Two checks of the same name at the same time search each source once: the second waits for
  the first and takes its answer from the cache (single flight, per source and key).
- Availability (§3.9) is looked up at the same time as the sources and has a section of its
  own: each target comes from the cache (1 day, §8.1) or from its check under a timeout. It
  never changes the verdict or its confidence, a failed lookup is `unknown` and never makes
  the check partial or fail, and it takes no rate limit slot.

Response `200`, a `CheckResult` (TypeScript types in `web/src/lib/api.ts`):

```json
{
  "query": "The Blackbird",
  "key": "blackbird",
  "verdict": {
    "level": "red",
    "rule": "releases",
    "reason": "Blackbird (GB, 1998–) has 12 releases",
    "confidence": "partial",
    "based_on": ["musicbrainz"],
    "unavailable": ["discogs"],
    "deciding_match": 0,
    "deciding_metric": null
  },
  "summary": {
    "sources": [
      { "source": "musicbrainz", "status": "available", "exact": 1, "near": 1 },
      { "source": "discogs", "status": "unavailable", "reason": "not_configured",
        "message": "DISCOGS_TOKEN is not set" }
    ],
    "counts": { "exact": 1, "near": 1 },
    "matches": [
      {
        "class": "exact", "name": "Blackbird", "sources": ["musicbrainz"],
        "kind": "group", "country": "GB", "begin_year": 1998, "end_year": null,
        "release_count": 12, "has_wiki": false,
        "followers": null, "listeners": 183, "popularity": null,
        "candidates": [
          { "source": "musicbrainz", "source_id": "…", "name": "Blackbird",
            "url": "https://musicbrainz.org/artist/…", "kind": "group", "country": "GB",
            "begin_year": 1998, "end_year": null, "release_count": 12, "has_wiki": false,
            "followers": null, "popularity": null, "listeners": 183, "links": [] }
        ]
      },
      { "class": "near", "name": "Blackbirds", "…": "…" }
    ]
  },
  "checked_at": "2026-01-01T12:00:00Z",
  "cached": false,
  "availability": [
    { "platform": "domain", "handle": "blackbird.com", "url": "https://blackbird.com",
      "status": "taken" },
    { "platform": "domain", "handle": "blackbird.band", "url": "https://blackbird.band",
      "status": "free" },
    { "platform": "domain", "handle": "blackbird.music", "url": "https://blackbird.music",
      "status": "unknown", "reason": "timeout" }
  ]
}
```

- `query` is the name as typed, trimmed; `key` its normalized key (§4.1), the cache key.
- `verdict` is §5; `summary` is §4.3: per-source status and counts, overall counts (each
  artist once), and the matches, exact first. Unknown facts are `null`.
- `verdict.deciding_match` is the index in `summary.matches` of the match that made it red
  (`null` unless red); `verdict.deciding_metric` (§5.1) says which of its numbers did, for rule
  `popularity` only. The verdict is computed per request, never cached, so every answer has
  both.
- A match's `followers`, `listeners` and `popularity` are the highest of its candidates
  (`null` when none knows), as `release_count`; each candidate keeps its own source's number
  (`listeners` of a MusicBrainz candidate are ListenBrainz's).
- `summary.sources` lists every source the server runs, Spotify and Last.fm too when they
  aren't configured (`not_configured`).
- `checked_at` (RFC 3339, UTC, whole seconds) is when the **oldest** source answer used was
  fetched, so a result built from a 6-day-old cache entry says so. With no source available it
  is the time of the check.
- `availability` (§3.9) has one entry per platform and handle checked, in the order of the
  checks and, for domains, of the configured TLDs (§8.3): `platform` (`domain`,
  `bandcamp`, `instagram`, `tiktok`, `youtube`), `handle` (the domain, e.g. `blackbird.com`, or
  the bare handle), `url` (where it lives; for a free one, where it would be) and `status`
  (`free`, `taken` or `unknown`), plus `reason` (`timeout`, `rate_limited`, `error` or
  `not_checked`) when unknown. It is an empty array when the name has no usable handle (§3.9)
  or no check is configured. It is not part of `checked_at` or `cached`, and never of the verdict.
- `cached` is `true` when at least one cached source is available and every available cached
  source's answer came from the cache; Deezer, never cached, is left out. Unavailable sources are never cached, so they are asked again
  each time; for a source that isn't configured (Discogs without a token) that costs no
  upstream call.
Errors are JSON `{ "error": "<code>", "message": "<English>" }`:

| Status | `error` | When |
|---|---|---|
| `400` | `missing_name` | No `name` parameter. |
| `400` | `empty_name` | Nothing left after trimming. |
| `400` | `name_too_long` | More than 100 characters. |
| `400` | `nothing_to_compare` | No letters or digits (`!!!`). |
| `400` | `bad_query` | A query string that can't be read (e.g. `name` twice). |
| `404` | `not_found` | Any unknown `/api` path. |
| `429` | `rate_limited` | The client's uncached checks for the minute are spent (§8.2). `Retry-After` gives the seconds until the next one is allowed. |

### 7.2 `GET /api/compare`

`GET /api/compare?names=Blackbird,Weezer,Some%20New%20Name` checks up to 5 names, each exactly
as `GET /api/check` would (§7.1), and streams the results as Server-Sent Events (ADR-11).

The request is validated as a whole before the stream starts:

- `names` is split at commas, each entry trimmed; blank entries are skipped. A name can't
  contain a comma.
- Entries with the same normalized key (`Blackbird`, `the BLACKBIRD!`) are one name, checked
  once under the spelling that came first.
- More than 5 different names, no names, or any invalid name is a `400` with the JSON error
  below. Nothing is checked then.

Then the response is `200` with `Content-Type: text/event-stream`. All names are checked at
once, and each sends one `result` event as soon as its check finishes, so cached names come
first and the order is not the order of the request. After the last one comes a `done`
event. While checks run, a comment line (`:`) is sent every 15 seconds to keep the
connection open.

```text
event: result
data: {"index":1,"query":"Weezer","key":"weezer","result":{"query":"Weezer","key":"weezer","verdict":{…},"summary":{…},"checked_at":"2026-01-01T12:00:00Z","cached":true}}

event: result
data: {"index":2,"query":"Some New Name","key":"some new name","error":"rate_limited","message":"Too many new checks from your address. …","retry_after":42}

event: result
data: {"index":0,"query":"Blackbird","key":"blackbird","result":{…}}

event: done
data: {"count":3}
```

- Every `result` event has `index` (the name's position in the request, from 0, after blank
  entries and duplicates are removed), `query` (the name as typed, trimmed) and `key` (its
  normalized key). Then either `result`, a `CheckResult` exactly as `GET /api/check` returns
  it, or an error in the API error shape: `error` and `message`, plus `retry_after` (whole
  seconds) for `rate_limited`.
- Per-name errors: `rate_limited` when the name is uncached and the client's limit is spent
  (§8.2); `internal` when its check failed unexpectedly. The other names still stream. A
  source that can't answer is a partial result, as in §7.1, not an error.
- A `result` carries the `availability` section as `/api/check` does (§7.1), so a compare
  card can show where each name is free. Up to 5 names with 3 TLDs are 15 RDAP requests, to
  the registries' own throttles (§3.9).
- `done` carries `count`, the number of `result` events, one per name. It is always the last
  event; the server then closes the stream.
- Rate limit: each uncached name takes one slot, as one `/api/check` would; cached names are
  free. The request itself is never refused with `429`: with the limit spent, cached names
  still stream their results and the others are `rate_limited`.
- If the client disconnects, checks already running finish and fill the cache.

Errors before the stream (JSON, `400`):

| `error` | When |
|---|---|
| `missing_names` | No `names` parameter. |
| `empty_names` | Only blank entries. |
| `too_many_names` | More than 5 different names. |
| `name_too_long`, `nothing_to_compare` | An entry is invalid (§7.1); the message quotes it. |
| `bad_query` | A query string that can't be read (e.g. `names` twice). |

### 7.3 `GET /api/generate`

`GET /api/generate` makes random names (§6.5) and checks each exactly as `GET /api/check`
would (§7.1), until one is green, and streams the tries as Server-Sent Events like compare
(§7.2, ADR-11, ADR-19).

| Parameter | Meaning |
|---|---|
| `word` | Optional: one word of 1 to 20 letters to put in every name, trimmed (§6.5). |
| `idea` | Optional: the id of the idea every name is of (§6.5, `GET /api/ideas`), trimmed. Without it the idea is drawn by weight. |
| `level` | Optional: `one`, `short`, `phrase` or `sentence`, the length of every name (§6.5, `GET /api/levels`), trimmed. |

The word, the idea and the level go to every try unchanged: `GET /api/generate?word=wolf`,
`GET /api/generate?idea=state-falling-apart&word=winter` ("Collapse of Winter"),
`GET /api/generate?level=short` ("Pale Rust"), `GET /api/generate?level=sentence&word=wolf`
("Where Wolves Fear"). Other parameters are ignored, so a `mood` or a `pattern` from an older
link does nothing (ADR-27, ADR-47). All three are validated before the stream starts; an invalid
one is a `400` with the API error shape (`error` and `message`, as §7.1), and no try runs
(ADR-32):

| `error` | When |
|---|---|
| `empty_word` | `word` is present but blank. |
| `word_too_long` | More than 20 letters. |
| `word_not_letters` | A space, digit, punctuation or anything else but letters. |
| `empty_idea` | `idea` is present but blank. |
| `unknown_idea` | Not the id of an idea in `GET /api/ideas`. |
| `empty_level` | `level` is present but blank. |
| `unknown_level` | Not one of `one`, `short`, `phrase`, `sentence` (case matters). |
| `word_does_not_fit` | With `idea` and `word`: no slot of the idea can take the word, so no name could have it (`invented-word` and `found-phrase` take none). With any `word` that names a group of people or is refused (§6.5, ADR-48, ADR-52, ADR-54), with or without `idea` and `level`. |
| `level_does_not_fit` | With `level`: the chosen `idea` has no template of that level (`clash` is 2 words, so `short` only), or, without an idea, no name of the level can hold the `word`. |
| `bad_query` | A query string that can't be read (e.g. `word` or `idea` twice). |

The page omits `word` and `idea` when they are empty. A chosen idea is always used, so a word is
refused rather than dropped. Whether a word fits is judged by core, not for a seed (§6.5), so a
request either fits for every try or is a `400`. Without an `idea`, each try also leaves out the
ideas of the tries before it in the same request, so the up to three tries differ (ADR-47); with
one, every try is of it. Example:

```text
GET /api/generate?idea=invented-word&word=wolf
400 {"error":"word_does_not_fit","message":"\"wolf\" does not fit the idea \"Invented word\""}

GET /api/generate?idea=clash&level=sentence
400 {"error":"level_does_not_fit","message":"the idea \"Clash\" makes no name of the level \"sentence\""}
```

The response is `200` with `Content-Type: text/event-stream`. The tries run **one at a time**,
at most 3 (`MAX_TRIES` in `crates/server`, `generate`). Each draws a new seed from the OS,
makes a name with `ubn_core::generate_with` (with the request's word), checks it, and sends one `attempt` event. The
first try that is **green with a confidence other than `none`** (§5.2) ends the tries. Then
comes a `done` event, always last; the server then closes the stream. While a try runs, a
comment line (`:`) is sent every 15 seconds to keep the connection open.

```text
event: attempt
data: {"index":0,"query":"The Quiet Wolves","key":"quiet wolves","result":{"query":"The Quiet Wolves","key":"quiet wolves","verdict":{"level":"red",…},"summary":{…},"checked_at":"2026-01-01T12:00:00Z","cached":false},"words":[{"text":"The","keepable":false,"included":false},{"text":"Quiet","keepable":true,"included":false},{"text":"Wolves","keepable":true,"included":true}]}

event: attempt
data: {"index":1,"query":"Ember Wolf","key":"ember wolf","result":{"query":"Ember Wolf","key":"ember wolf","verdict":{"level":"green","rule":"none","confidence":"partial",…},"summary":{…},"checked_at":"2026-01-01T12:00:02Z","cached":false},"words":[{"text":"Ember","keepable":true,"included":false},{"text":"Wolf","keepable":true,"included":true}]}

event: done
data: {"name":"Ember Wolf"}
```

- The `result` of an attempt has **no `availability` field**: a try is checked as `/api/check`
  would (§7.1) but without looking up domains, to keep trying names cheap and fast (ADR-33).
  `GET /api/check` on the chosen name gives it.
- Every `attempt` event has the shape of a compare `result` event (§7.2): `index` (the try,
  from 0), `query` (the generated name), `key` (its normalized key), then either `result`, a
  `CheckResult` exactly as `GET /api/check` returns it, or an error in the API error shape:
  `error` and `message`, plus `retry_after` (whole seconds) for `rate_limited`.
- Every `attempt` event, with a result or an error, also has `words`: the name's words in
  order, as core returns them (`ubn_core::NameWord`), each `{ "text", "keepable", "included" }`.
  Joined by spaces, the texts are `query`. `keepable` says whether the page may offer to keep
  the word (not `The`, `of`, `We`); `included` marks the word asked for in `word`,
  in the form shown (`wolf` may be `Wolves`). The example is for `?word=wolf`; without parameters no word is `included`.
- `done` carries `name`: the green try's `query`, or `null` when no try was green.
- A try with a green verdict but `confidence: "none"` (no source answered) is not green: its
  name isn't offered, and the next try follows.
- Rate limit: each try counts like a check of its name (§8.2); a random name is almost never
  cached, so a request costs up to 3 slots. A refused try is an `attempt` with
  `rate_limited` and ends the stream: `done` with `null` follows at once, since the next try
  would be refused too. The request itself is never refused with `429`.
- A try whose check fails unexpectedly is an `attempt` with the error `internal`, and the
  next try follows (the failure belongs to that name, not to the generator); if it was the
  last try, `done` is `null`.
- If the client disconnects, the running check finishes and fills the cache; no further try
  starts.

### 7.4 `GET /api/ideas`

The ideas of §6.5, for the generator page. No parameters, always `200`:

```json
{"ideas":[
  {"id":"invented-word","label":"Invented word","example":"Moitu"},
  {"id":"state-falling-apart","label":"State falling apart","example":"Collapse of Mercy"},
  …
]}
```

The `id` is the value of `idea` in §7.3; ids are short, lowercase and kebab-case. The `label` is
short English UI text and the `example` a name of the idea. The weights are not part of the API.
The ids, in order: `invented-word`, `sunny-side`, `colour-and-taste`,
`small-story`, `state-falling-apart`, `clash`, `world`, `unfinished-scene`, `shifted-saying`,
`found-phrase`.

### 7.5 `GET /api/levels`

The levels of §6.5 (ADR-44), shortest first, for the complexity setting of the generator page. No
parameters, always `200`; a list of its own:

```json
{"levels":[
  {"id":"one","label":"One word","example":"Moitu","words":"1"},
  {"id":"short","label":"Short","example":"Pale Rust","words":"2"},
  {"id":"phrase","label":"Phrase","example":"Collapse of Mercy","words":"3 to 5"},
  {"id":"sentence","label":"Sentence","example":"Before We Burn","words":"3 or more"}
]}
```

The `id` is the value of `level` in §7.3 and never changes. The `label` is short English UI text,
the `example` a name of the level and `words` its word count as text.

### 7.6 `GET /api/names`

A list of generated names (§6.5) that no source was asked about (ADR-50).

| Parameter | Meaning |
|---|---|
| `count` | Optional: how many names, 1 to 20, default 20. Anything else, a blank one too, is `400 invalid_count`. |
| `word`, `idea`, `level` | Optional, as in §7.3, with the same `400`s. |

The answer is `200` with `Cache-Control: no-store`:

```text
GET /api/names?count=2&word=wolf&idea=clash
200 {"checked":false,"names":[
  {"name":"Quiet Wolf","words":[{"text":"Quiet","keepable":true,"included":false},{"text":"Wolf","keepable":true,"included":true}]},
  {"name":"Graceful Wolf","words":[{"text":"Graceful","keepable":true,"included":false},{"text":"Wolf","keepable":true,"included":true}]}
]}
```

- `checked` is always `false`: it says no source was asked. There is no verdict, no source data
  and no idea id. A name is only known to be free after `GET /api/check`.
- `words` is as in the `attempt` events of §7.3.
- The list may be shorter than `count` when the options leave too few different names (§6.5).
  It is never empty.
- One seed is drawn for the whole list. The request never counts against the limit of §8.2 and
  is never `429`.

---

## 8. Operations

### 8.1 Cache (Q10)

- SQLite, keyed by **source + normalized key**, storing the source's candidates as JSON with a
  timestamp. **TTL 7 days**: an entry is fresh while younger than 7 days, so exactly 7 days
  after fetching it is a miss. A row that can't be decoded is a miss too.
- Unavailable results are **not cached** (Q17).
- **Deezer's results are never cached** (its API terms allow no local copy, ADR-17, ADR-18).
- **Availability results** (§3.9) have a table of their own, keyed by platform and handle
  (`domain`, `blackbird.com`), with a **TTL of 1 day**: a domain changes hands rarely, but a
  visitor acts on "free" and shouldn't get a week-old answer. Only `free` and `taken` are
  stored; an `unknown` one is never cached (ADR-33).
- **ListenBrainz listener counts** have a table of their own, keyed by MBID, with the same
  7-day TTL, written only when ListenBrainz answered (an artist it has no data on is stored as
  such). The MusicBrainz entry never holds counts, so a ListenBrainz outage is never cached.
- The verdict is computed from the cached source results on every request, so retuned rules
  apply to old cache entries without a migration (ADR-4).
- The file (`DATABASE_PATH`) is opened in WAL mode by the one server process (ADR-6); schema
  migrations are embedded and run at startup. Expired rows stay until a new result for the
  same source and key replaces them. The cache is disposable: deleting the file only costs
  upstream calls.

### 8.2 Rate limits (Q15)

- Per client IP: **20 uncached checks per minute** (`RATE_LIMIT_PER_MINUTE`); cached checks
  are free. Exceeding it returns `429` with `Retry-After` (whole seconds) and the JSON error
  `rate_limited` (§7.1). In a compare, each name counts as one check and a refused name is a
  `rate_limited` result in the stream (§7.2). In a generate request, each try counts as one
  check, and a refused try ends the stream (§7.3).
- **Uncached** means the check would send a request upstream: after the cache lookup, at
  least one configured source has no fresh entry (a cache read error counts as a miss). A
  check answered entirely from the cache is free, and so is re-asking a source that isn't
  configured (Discogs without a token), because that sends nothing, and so are Deezer's search
  and ListenBrainz's counts on a cached check: each is one request through its own global
  throttle (ADR-18); each source says so
  itself (`Source::is_configured`). A source that is configured but was unavailable last time
  is asked again, so that check counts. The slot is taken before any search; a refused check
  searches nothing.
- `GET /api/names` sends nothing upstream, so it takes no slot and has no limit of its own: a
  list takes a few milliseconds to make (ADR-50).
- The window slides: a client may make at most 20 uncached checks in any 60 seconds, and
  `Retry-After` is the time until its oldest one leaves the window. The counts are kept in
  memory in the one server process (ADR-6) and lost on restart; clients idle for a minute are
  dropped. `/api/health` and static files are never limited.
- The client IP is the TCP peer address. No client-IP header is read (`X-Forwarded-For` and
  the like): without a proxy that sets it, a client could send any value (ADR-40). IPv6
  addresses count per `/64`.
- Outgoing: the MusicBrainz throttle (1/s, global), Discogs (60/min, global), Last.fm
  (1/s, global) and Spotify (4/s, global, and its `Retry-After` after a `429`; §3.6).
  Deezer: 4/s, global (§3.8).
  ListenBrainz: 1/s, global, holding back while its rate-limit window is used up (§3.7).
  Domain lookups (RDAP, §3.9): 2/s per registry host, global; they take no slot of a client's
  limit, like Deezer's search.

### 8.3 Configuration

Environment variables: `DISCOGS_TOKEN`, `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET`,
`LASTFM_API_KEY`, `YOUTUBE_API_KEY` (the YouTube handle check, §3.9), `DEEZER_ENABLED` (`true` or
`false`, default `false`: search Deezer; §3.8),
`BANDCAMP_ENABLED` (`true` or `false`, default `true`: probe `<name>.bandcamp.com`; §3.9),
`DOMAIN_TLDS` (comma-separated TLDs whose domain is checked over RDAP, default
`com,band,music`; each needs a row in the RDAP table, §3.9),
`DATABASE_PATH` (default `./data/cache.sqlite`),
`PORT` (default 8080), `STATIC_DIR` (the built frontend, default `web/build`), `CONTACT_URL` (for the MusicBrainz and Discogs User-Agent), `RATE_LIMIT_PER_MINUTE` (uncached checks per client IP per minute, default 20; §8.2). For local runs the server also reads a `.env`
file from the working directory or a parent, if there is one: variables already set in the
environment win, and an unreadable `.env` stops the server at startup. Secrets are never
committed (`.env` is git-ignored); `compose.yaml` passes `.env` to the container.

`CONTACT_URL` defaults to the project's repository URL, with a warning at startup: set it to a
URL where MusicBrainz and Discogs can reach the operator. Without `DISCOGS_TOKEN` Discogs
reports itself unavailable (`not_configured`) and results are partial. Without both Spotify
variables, or without `LASTFM_API_KEY`, that source is `not_configured` too, but results are
not partial (optional sources, §5.2). Without `DEEZER_ENABLED` (`true`, `1` or `yes`) Deezer
is off: `not_configured`, no request, and not partial either (ADR-20). MusicBrainz,
ListenBrainz, Deezer and the RDAP registries need no key. Without `YOUTUBE_API_KEY` YouTube
handles are listed but `not_checked`, and results are not partial. A TLD in `DOMAIN_TLDS` that the RDAP table
doesn't know, or a list with no TLD, stops the server at startup. The
tokens, secrets and keys are never logged (the config's `Debug` output redacts them) and never
sent to the browser.

### 8.4 The logo engine

The logo page (§6.7) costs the server only static files: a worker script and the engine as
WebAssembly, served as `application/wasm` and requested by `/logo` alone. The fonts of the logo
styles are files of their own, each requested when the first logo needs it. Engine and fonts
together are at most 600 KB compressed. It is built with the frontend (`pnpm --dir web engine`, and
a stage of the Dockerfile; ADR-58) and needs no configuration.

---

## 9. Design (Q20)

**Themes** (ADR-57). The footer has a select, "Theme", with "Classic", the default described
below; "Metal": washed black and bone with the verdicts as the only colour, own display letters
and lists like tour dates; "Rock": the side of a surf green camper van; "Pop": a purple dance
floor with a mirror ball; "Jazz": a lead sheet on cream paper; and "Hip-hop": a silver boombox.
A theme changes only the look: no layout, no text, no names.
The choice is kept in the browser and is there before the first paint; an unknown one, or a
browser that stores nothing, gives Classic. A theme's stylesheet and fonts load only when it is
chosen. Each theme meets the same contrast rules. Ornament is hidden from screen readers, takes
no clicks and stands still with reduced motion. A font with a reserved name is shipped as it was
published or not at all, in a theme as in a logo (ADR-59).

**Classic.** Bold, music-poster feel: dark theme, big display type, and a strong traffic-light colour for
the verdict. Tailwind with design tokens (colours, type scale) defined once. Accessible: the
verdict is never shown by colour alone (icon plus words), and contrast meets WCAG AA.

---

## 10. Testing (Q16)

- `crates/core`: written test-first. Unit tests for normalization, classification and verdict,
  plus property tests where an invariant exists (normalization is idempotent;
  a name is always exact against itself).
- `crates/sources`: tests against **recorded JSON fixtures** served by `wiremock`. CI never
  calls a real API. Fixtures are recorded with a documented script.
- `crates/server`: integration tests with fake sources (trait objects): caching, partial
  failure, rate limits, SSE.
- `crates/logo-wasm`: the style ids and the statuses, the names it refuses by every call, and a
  vitest test that loads the built file and gets the crate's pinned SVGs.
- `crates/logo`: written test-first. The same input gives the same SVG (pinned), every letter
  draws, and no outline is empty, broken or crosses itself over 1,000 names of the generator at
  three settings of the slider. No letter comes near a forbidden sign (§6.7).
- `web/`: vitest component tests for the result and compare views.
