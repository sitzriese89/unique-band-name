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
  sources/   # One client per external source (MusicBrainz, Discogs, …). HTTP only.
  server/    # Axum app: API, cache, rate limits, orchestration; serves the built frontend.
web/         # SvelteKit + TypeScript + Tailwind, built as a static SPA.
```

### 2.2 Boundaries

- `crates/core` is pure: it gets source results as plain data and returns classifications and
  verdicts. Everything in it is unit-testable with `cargo test` (ADR-2).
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
`cargo test`, frontend type check, lint, tests and build, and a Docker build. Tests never call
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

### 6.5 Name generator

For a band without a name yet (ADR-19). `/generate` has one button, "Generate a name". The
server makes a random name, checks it like any name, and tries again until one is green, at
most **3 tries**. The page shows each try as its check finishes: the name, its verdict badge
and a link to its result page. The first green name is shown large, with a link to its full
result (`/check/<slug>`) and "Another one". When no try is green, the page lists the tries
with their verdicts and offers "Try again". A rate-limited try says how long to wait.

The page has three controls above the button (ADR-26, ADR-27, ADR-32, ADR-45). **Pattern** is a picker
with "Any" and every pattern of `GET /api/patterns` (§7.4), each shown as its label and
example; the page has no copy of the table, and the labels are the server's. Any sends no
`pattern`. All patterns are offered whatever the word, even those that refuse most words.
**Length** is a row of buttons, "Any" and every level of `GET /api/levels` (§7.5: One word, Short,
Phrase, Sentence; again no copy on the page), and Any sends no `level`. **Include a word** is an
optional text field. All go with every request (§7.3), and the page leaves out `pattern` and
`level` for Any and `word` when the field is blank. Each try lists its words, and
a **Keep** button on every word the server marks `keepable` fills "Include a word" with that
word and generates again, with the pattern unchanged. A `400` is shown in the server's words by
its field: `empty_pattern` and `unknown_pattern` by the picker, `empty_level`, `unknown_level` and
`level_does_not_fit` by the Length buttons (the page never decides whether a level fits), `word_does_not_fit` and the word
errors by the word field (the message names both the word and the pattern); `bad_query` is a
general failure.

The setup is in the URL, `/generate?pattern=nouns-of-mass&word=fox&level=short`, so it can be shared: the
URL is updated when a generation starts, and opening one fills the controls without generating.
The page checks the `pattern` only against the list it loaded: an id the list doesn't have is
Any, and the URL it writes then has no `pattern`; the `level` is checked the same way against
`GET /api/levels` (held while it loads, an unknown id is Any, only "Any" if it fails to load). A
link without `level` opens with Any. While the list is loading, a `pattern` from the
URL is held and "Generate a name" waits for it (a URL without one doesn't wait). If the list
fails to load, the picker has only "Any", says so, and the page works as before. Anything else
in the URL is ignored, so an old link with a `mood` still works.

Generation (`crates/core`):

- **Word lists** are plain-text files in the repo, compiled into
  the crate (ADR-21, ADR-22, ADR-23) and, since M6.2, generated from Open English WordNet and
  SCOWL by `cargo run -p wordlist` (ADR-28): `crates/core/words/adjectives.txt` (about 850),
  `adverbs.txt` (about 440), `nouns.txt` (about 1,700) and `verbs.txt` (about 1,700). A hand-written blocklist
  (`crates/wordlist/blocklist.txt`), a short list of pinned nouns (`keep.txt`) and the hand-set
  adjective classes (`adjective-classes.txt`, a reason on every line), the hand-set themes
  (`themes.txt`, M8.4), the boost list (`boost.txt`, M8.2), the giving verbs and the
  nouns with no plural (both short lists in `crates/wordlist/src/rules.rs`, ADR-31) are the only
  hand-made word data; do not edit the generated files by hand.
  One entry per line, fields separated by `|`; lines starting with `#` and blank lines are
  ignored, and each file explains its format at the top:
  - adjectives: `word | classes | score [| themes]` (`hollow | size | 100`; `briny | texture | 60 | sea`). **Classes**, at least one, say what the
    adjective describes (ADR-30): `light` (colour and brightness: pale, golden, dim),
    `temperature` (cold, frozen), `texture` (surface and substance: rocky, foamy, brittle),
    `sound` (quiet, silent), `age` (time and decay: ancient, young), `size` (size and shape:
    tiny, vast, crooked), `mood` (feeling and atmosphere: lonely, mellow, restless),
    `character` (temperament and conduct: rebellious, nosy, graceless) and `sacred` (holy and
    profane: hallowed, blasphemous). An adjective with no class is not in the list;
  - adverbs: `word | score` (`gently | 100`): adverbs of manner ending in `ly`, with the filters of the
    adjectives (ADR-29);
  - verbs: `forms | uses | score` (`sleep sleeps slept sleeping | intransitive | 100`).
    The four forms are the plain form, the third person singular, the past and the -ing
    form, written out (no spelling rules). **Uses**, at least one of `transitive` (takes an
    object: "Wake the Wolves") and `intransitive` (takes none: "While They Sleep"), plus
    `giving` for a transitive verb that reads well with "me" and a place ("Send Me the
    Mountain"). Only 14 verbs have it, from a short list written by hand in the tool (bring,
    give, show, send, tell, sing, hand, lend, offer, teach, grant, fetch, read, write; ADR-31),
    because WordNet's frames alone gave "Beam Me the Coast" and "Relay Me the Hillside"; any other
    verb stays transitive or intransitive by its frames. A giving verb fills only the giving
    and intransitive slots, never a plain transitive one ("Sisters Sent the Maze"). Verbs never take a person as their object, and
    there is no `die`;
  - nouns: `forms | kinds | score [| themes]` (`wolf wolves | creature | 100 | forest`). The forms are the
    singular and the plural, so there are no spelling rules. A noun given **without a
    plural** is a mass noun (`rust`, `midnight`, `sorrow`): it never fills a plural slot, and
    only such nouns follow "of". The tool also leaves a noun without a plural when SCOWL rates
    the plural rarer than level 40 (`livestocks`, `furnitures`, `wartimes`) or when it is on a
    short hand list (`cosmoses`, `countrysides`; ADR-31), so those nouns are mass nouns too.
  - **Kinds** (nouns, at least one): `creature`, `person`, `object`, `place`, `nature`,
    `material`, `abstract`, `time`. Large nature (`moon`, `sea`, `river`) is also a `place`.
  - **Plain** (a marker in the kinds field, with `object`, `place` or `time`): an everyday
    thing, place or time (`suitcase`, `radio`, `jacket`, `street`, `motel`, `weekend`,
    `overtime`). A plain noun fills only the
    slots that allow it, after an adjective ("The Lonesome Envelopes") or in front of
    another noun ("Motel Ghosts"), and never heads a phrase: not before or after "of", not
    after a verb, not in "and the", not as the head of `<Noun> <Nouns>`. Evocative objects
    (`lantern`, `chalice`, `hourglass`, `astrolabe`) are not plain.
  - **Score** (every list, the last field; M8.2, ADR-37): a whole number from 1 to 100. Core draws a
    word with a weight made from it (its square), so a word of 100 comes up four times as often as
    one of 50 and a hundred times as often as one of 10, and a word of 1 still comes up. The tool
    computes it from the SCOWL level, the syllables, the length, a Latinate ending (`-ous`, `-ent`,
    `-ity`, `-ic`, …) and how concrete the word is (a noun by its kinds, an adjective by its
    classes; abstract words score lower), at most 90. The words of the hand-written boost list
    (`crates/wordlist/boost.txt`: wolf, ash, lantern, velvet, …) get 100 instead, whatever the
    formula says. A score of 0 or over 100, or a line without one, is an error.
  - **Themes** (adjectives and nouns, an optional last field; M8.4, ADR-41): one or more of `sea`,
    `night`, `forest`, `fire`, `winter`, `decay`, `sacred`, `machine`, `space`, `desert`, the
    worlds a name draws most of its words from. A word without the field has no theme and is
    used as before. A word has at most 2 from the dictionary and may have more by hand. The tool
    sets them from, strongest first: `crates/wordlist/themes.txt`, written by hand (`n:wolf |
    forest`, `none` to take a word out; it wins over the rest); the hypernyms and the fields
    (domain topics) of the first two senses of the word in WordNet (`oak` is a `tree`); and
    keywords in the definition of the first sense (`nocturnal`, `frozen`). Each word of the hand
    file must be in a list, or the tool stops. Verbs and adverbs have none (samples gave verbs
    "anger" for `fire`). An unknown theme, a theme twice, an empty field, or a field on a verb or
    adverb line is an error. Core reads the field with the rest of the line, when the lists are
    parsed.
  - Words are lowercase ASCII letters, every form once per list, and filtered by the tool and its blocklist: no slurs,
    profanity, drugs, real people, brands, Holocaust or lynching references, or hate-group code
    words and slogans (none of dawn, cross, front, order, camp, noose, …). A test keeps a list of
    excluded words out. Mental health, religion and the occult, weapons, `blood` and `soil` are
    allowed words; `blood` and `soil` never meet in one name ("Blood and Soil" is a Nazi slogan),
    also when one is the word to include. A skin colour (black, white,
    grey, gray, red, yellow, brown), as an adjective or as the word to include, never comes directly
    before a person noun ("White Brothers", "Yellow Sons"; "Black Cathedral" and "Red Ravens" are
    fine): the generator rejects such a pair and draws again.
- **Patterns** (M8.1, ADR-36): the patterns are data, not code. They are listed in
  `crates/core/patterns.txt`, compiled into the crate like the word lists and parsed once; that
  file is the only list of them (id, label, example, weight, group and slots), and its header
  explains the notation. A bad line fails the tests. One is picked by weight (out of 100) or
  chosen by id (below). A slot asks for an adjective, a verb with a use and a form, a subject
  pronoun, an article, one of a few fixed words, or a noun of some kinds (or from a short
  list), in the singular, the plural, as a mass noun (no plural) or as a countable one (with a
  plural). The slots a pattern may use, in the file's notation:

  | Slot | Meaning |
  |---|---|
  | `The`, `of` | a fixed word, written as in the file |
  | `{beyond/across}`, `[autumn/year]` | one of a few fixed words; one noun of a short list |
  | `<Adjective>`, `<Adjective>,` | an adjective that suits its noun (ADR-30); with a comma after it |
  | `<Sensory>`, `<Adverb>` | an adjective of a sensory class; an adverb of manner |
  | `<Pronoun>`, `<Article>` | a subject pronoun; `A` or `An` |
  | `<Noun:kinds>`, `<Nouns:kinds>` | a noun of these kinds, singular or plural |
  | `<Mass:kinds>`, `<One:kinds>`, `<One:kinds>'s` | a noun with no plural; one with a plural, in the singular; written with `'s` |
  | `<Verb:form,use>` | a verb: `base`, `present`, `past` or `ing`; `transitive`, `intransitive` or `giving` |
  | `<Compound>` | two nouns as one word (below) |

  **Weights and pool size** (ADR-36). The weights in the file add up to 100 and say the share a
  pattern should have. A pattern that can make few names repeats sooner, so the weight it is
  drawn with is the file's weight times `min(1, √(pool / 10,000))`, where the **pool** is an
  estimate of how many names the pattern can make: the product, over its slots, of the number
  of words the slot can take (it ignores the rules between slots, so it is an upper bound).
  A pool of 10,000 or more counts in full; "As I Lay …" (about 930) and "Children of the …"
  (about 680) are drawn at about a quarter to a third of their weight. It is computed once, when
  the lists are parsed, and `generator_stats` prints each pattern's pool.

  **Difficulty limits** (M8.2, ADR-37). A slot of the file may end its arguments with `max<N>`
  (`<Adjective:max3>`, `<Noun:any,max3>`, `<Verb:base,transitive,max3>`): the word drawn there has at
  most N syllables (a noun as written, so the plural of a plural slot; a verb in its plain form).
  The file limits every adjective, adverb, verb and noun slot to 3 syllables except the mass noun
  after "of" of "Nouns of Mass", where a long abstract noun still reads well ("Oars of
  Eventide"). A limit is about the words the generator draws: the word to include ignores it, and
  the pool estimate above ignores it too.

  **Pattern ids** (M6.4, ADR-32): the patterns in the order of the file, `adjective-noun`,
  `the-adjective-nouns`, `adjective-nouns`, `nouns-of-mass`, … `adverb-verbing` (§7.4 lists all
  38 with their labels: the 36 fixed ones, then the 2 grammar patterns `phrase-grammar` and
  `sentence-grammar`). The visitor may choose one; the generator then uses it for every name,
  never another one, and never falls back to `<Word> <Nouns>`. With a word, the word must fit
  (see **Word to include**); one that cannot go into the pattern is refused before any try.

  **Adjectives go with the nouns they suit** (ADR-30). A class allows some kinds of noun, and
  an adjective fits a noun when one of its classes allows one of the noun's kinds (a plain noun
  counts by its kind):

  | Class | Fits nouns of kind |
  |---|---|
  | `light`, `temperature` | creature, object, place, nature, material, time |
  | `size` | creature, object, place, nature |
  | `texture` | object, place, nature, material |
  | `sound` | creature, person, object, place, nature, time |
  | `age` | every kind |
  | `mood` | person, creature, place, nature, time, abstract |
  | `character` | person, creature |
  | `sacred` | person, object, place, abstract |

  Every adjective slot applies the table: in the adjective and noun shapes (`Cold, Dark
  Wolves` too, where the two adjectives also have no class in common), and in `The <Noun> Is
  <Adjective>`. The adjective after `as` has a sensory class (`light`, `temperature`,
  `texture` or `sound`) and fits by those classes alone: "Cold as Iron" and "Pale as
  Midnight", not "Dramatic as Carbon". The generator draws the word that comes first and
  narrows the pool for the other, so nothing is thrown away and drawn again.

  Slots take plain nouns only where the file allows them (`plain`, or a set that includes it:
  `described`, `modifier`, `any`). The plain adjective and noun shapes (the first eight lines) carry 36 of the 100, and the two-word ones among them 15: they
  read most like band names, but a table of only those repeats too soon (ADR-27, ADR-29). The
  ten sentence patterns (M5.5, M6.3) carry 24, enough to show up a few times in every ten names
  without crowding the rest. The seven phrase shapes and two sentence shapes of M6.3 carry 24.
  The eight patterns of M8.5 (below) carry 15, taken from the others.
  Compounds and verb phrases are rarer (6 together): they stand out, so a repeated shape is
  noticed sooner, and they misfire more often. A verb never takes a person
  ("Bury the Widow"), and a noun modifier is never a creature ("Parrot Toads").
- **Sentences** (ADR-23): the subject pronouns are `I`, `We`, `You`, `They`, `She`, `He`,
  fixed in the code, like the connectors and prepositions the patterns spell (`While`, `As`,
  `We`, `Me`, `as`, `with`, `to`, `beyond`, `across`). A bare "As They Wandered" reads too
  plain, so the "As" frame always ends in a place ("… beyond the Meadow"); `beyond` and
  `across` read well before any place, unlike `under` ("under the Swamp"). The time words of
  "A … to …" are a short list in the code (`autumn`, `eon`, `hour`, `lifetime`, `night`,
  `winter`, …): mass words read wrong after "A" ("A Noon to Fall") and plain ones are flat
  ("An Overtime to Fall"). A present verb agrees with its pronoun: the third person
  singular only after `She` and `He` ("While She Melts", "While They Melt"); the other
  sentence verbs are past or -ing, which need no agreement. A transitive verb always has an
  object (`the …`, or `Me the …`) and an intransitive verb never does: it ends the name or is
  followed by `as`, `with`, `beyond` or `across`. The article is `An` before a vowel or a
  silent h (`An Eon`, `An Hour`), else `A`. A few well-known names the frames could spell
  word for word ("While She Sleeps", "Bring Me the Horizon", "A Day to Remember", …) are
  never produced: such a draw is repeated. Words of the frames other than the drawn ones
  stay as written; "Me" and "I" are capitalized, `as`, `with`, `to`, `beyond` and `across`
  inside the name stay lowercase.
- **More shapes** (M6.3, ADR-29): the numbers of `<Number> <Nouns>` (`Two`, `Three`, `Four`,
  `Five`, `Six`, `Seven`, `Eight`, `Nine`, `Ten`, `Twelve`, `Thirteen`, `Forty`) and the words
  `as`, `in`, `Is`, `No` and `Children` are fixed in the code. An `<Adjective> as <Mass>` reads
  as a comparison, so its mass noun is a material, a kind of weather or a time, never a feeling
  ("Cold as Iron", not "Skimpy as Boredom"). The name rules (§7) accept every new shape: the
  apostrophe of `Widow's Orchards` and the comma of `Cold, Dark Wolves` are punctuation, which
  the key drops (`widows orchards`, `cold dark wolves`), so each written word is one word of the
  key. The subject of `The <Noun> Is <Adjective>` is never a person, so no colour describes one
  ("The Sailor Is Black"); the colour rule and the `blood` and `soil` rule apply to every
  shape. The word to include never takes a slot that writes punctuation after its word
  (`Wolf's`, `Cold,`), and such a word is not `keepable`: the word is letters only. An unknown
  word to include goes only in front of a noun ("Zephyrine Wolves", "Cold, Zephyrine Wolves"),
  never after `Is` or `as`.
- **Idioms and shapes from real band names** (M8.5, ADR-43). `cargo run -p nameshapes` counts the
  shapes of the names of groups in a pinned MusicBrainz dump and writes the report
  [docs/band-name-shapes.md](docs/band-name-shapes.md): the top templates (`the Adj Nouns`) with
  counts and examples, the share the patterns cover, and the words that come before a noun. It is a
  development tool: no test, CI run or server reads a dump. Eight patterns follow from it, with
  words in closed lists in the file (`{a/b}`, like the numbers) because the word lists have no
  form for them, and no slot of a closed list can hold a theme (its pattern has one only through
  a noun slot):

  | Pattern | Example | Slots |
  |---|---|---|
  | `the-idiom-nouns` | The Last Lanterns | `The`, one of 21 idioms (`Last`, `Lost`, `Little`, `Electric`, `Silent`, `Golden`, `Wild`, …), a plural noun that can be seen |
  | `idiom-noun` | Lost Harbor | an idiom, a countable noun that can be seen |
  | `the-ordinal-noun` | The Seventh Harbor | `The`, an ordinal (`First` to `Tenth`, `Twelfth`) or a superlative (`Deepest`, `Darkest`, …), a place or a piece of nature (never a creature or a person: "The Seventh Seal") |
  | `the-adjective-plural` | The Hollows | `The`, one of 24 adjectives used as a plural noun (`Hollows`, `Shallows`, `Nameless`, `Restless`, …) |
  | `the-agents` | The Wanderers | `The`, one of 44 person nouns made from a verb (`Wanderers`, `Dreamers`, `Hunters`, …) |
  | `the-noun-agents` | The Moon Walkers | `The`, a noun that modifies (never plain), an agent of the same list |
  | `year-of-the-creature` | Year of the Wolf | `year`, `night`, `hour`, `day` or `season`, then `of the` and a creature |
  | `single-noun` | Ember | one noun of two syllables or fewer, never plain |

  The closed lists are short and chosen by hand from the report and from samples: a word is in
  one only if it reads well in front of every noun its slot takes. A pattern of a closed list has
  a small pool, so it is drawn less than its weight says (ADR-36): the two patterns that are a closed
  list and nothing else (`The Hollows`, `The Wanderers`) make about two names in a thousand. Famous names these shapes could spell word
  for word ("Year of the Cat", "The Drifters", "Golden Earring", "Dark Horse", …) are in the
  avoided names. Comparatives ("Colder than the Harbor"), "Nobody Verbs" and "Who Verbs the
  Nouns" were tried and left out (ADR-43).
- **Levels and a grammar** (M8.6, ADR-44). A visitor may ask how long the name is: the **level**.
  A level is the name's word count, and a **word** is a part of the name between spaces: a
  compound (`Sunbear`), `Wolf's` and `Cold,` are one word each, and so is every small word (`of`,
  `the`). Each slot of a pattern writes exactly one word, so a shape has as many words as slots.

  | Level | Words | Shapes | Example |
  |---|---|---|---|
  | `one` | 1 | a compound or a single noun | Sunbear, Ember |
  | `short` | 2 | any shape of 2 words, phrase or clause | Scarlet Town, Gently Burning, She Vanishes |
  | `phrase` | 3 to 5 | a noun phrase or idiom | Wolves of the Moon, The Last Lanterns, Slim, Rose Stopwatches |
  | `sentence` | 3 or more (8 at most) | a clause | While They Melt, The Harbor Is Quiet, Monks Buried the Planet |

  A name has the level of its shape, so every shape has exactly one level, and a 2-word clause
  (`Gently Burning`) is `short`, not `sentence`. A phrase of 6 words or more has no level and is
  not made.

  The pattern file has a small **grammar** for shapes that are too many to write one by one. A
  rule, `$NP = $Core | The $Core | $Head $PP | …`, is a list of alternatives, each made of slots
  and other rules; `@depth` (4) is how deep rules may nest and `@words` (8) the most words a shape
  has. A pattern whose slots hold a rule (`phrase-grammar`: `$NP`; `sentence-grammar`:
  `$Sentence`) is a **grammar pattern**: when the file is parsed, its rules are expanded into
  every list of slots they can make, its *shapes* (a shape deeper or longer than the limits is
  dropped; the same shape from two alternatives is one). A shape is an ordinary list of slots, so
  everything of this section applies to it unchanged: adjectives fit their nouns (ADR-30), a
  slot takes themes, words have scores and the syllable limits (`max3`) of the file, the word
  to include goes into a slot of the shape, the best of six candidates is kept (ADR-38), and the
  avoided names are never produced. The two grammar patterns make, for example:

  | Level | Examples |
  |---|---|
  | `short` | Mighty Arc, Caramel Wigs, She Vanishes, We Cursed |
  | `phrase` | The Jaunty Crows in Concrete, Vaults of the Bayou, Sunlit, Frilly Oceans, The Ink Seekers |
  | `sentence` | While Rattlers Vanished, He Crowds beyond the Marsh, Pirates Crocked with Eels |

  `one` has no grammar shape: its names are the two fixed patterns, `compound` and `single-noun`.

  **Without a level nothing changes**: only the 36 fixed patterns are drawn, by weight as before,
  and the grammar patterns are never drawn, so a seed gives the name it gave before the
  grammar. **With a level**, the pattern is drawn by weight among every pattern, fixed or
  grammar, that has a shape of the level (a grammar pattern draws one of its shapes of that level
  by chance); the weight of a grammar pattern (10 each) is its share among them, and the usual pool
  weighting applies. A level and a **word to include**: the word goes into a shape of the level;
  if no name of the level can hold it (an unknown word with `one`, which has no noun after the
  word's slot), the request is refused. A level and a **chosen pattern** (ADR-32): the pattern is
  used as always, and the level must be one of its shapes (a fixed pattern has one; a grammar
  pattern has several, and the level picks among them); a level the pattern has no shape of is
  refused, not ignored, so the visitor sees the conflict and not a name of another length. That
  is judged by core for the pattern and not for a seed, like a word that does not fit (§7.3).
- **Word to include and classes** (M6.6, ADR-30). A listed adjective keeps its classes and the
  nouns of the name fit it; a listed noun gets adjectives that fit it. An unknown word has no
  class, so it fits any noun and puts no limit on the other adjective of a comma pair. The
  fallback (`<Word> <Nouns>`, or `<Adjective> <Nouns>` with no word) takes only nouns that fit
  a listed adjective.
- **Compounds** join two nouns into one word, `Moonharbor`. The first is one of 24 elemental
  nouns listed in the code (`ash`, `bone`, `dusk`, `ember`, `fire`, `frost`, `gold`, `iron`,
  `moon`, `night`, `rain`, `rust`, `salt`, `sea`, `smoke`, `snow`, `star`, `steel`, `stone`,
  `storm`, `sun`, `thorn`, `tide`, `wind`). The second is a creature of 3–6 letters and at
  most two syllables that starts with a consonant (`wolf`, `raven`), or one of seven strong
  built places (`bridge`, `crypt`, `grave`, `hall`, `harbor`, `mill`, `tower`). Two
  different nouns, no doubled letter at the seam (`Moonnest`), and not one of a few blocked
  words that spell a brand, a title or a scandal (`Firefox`, `Watergate`). That gives about
  1,800 compounds; syllables are counted roughly, by vowel groups.
- Words are in Title case; the fixed words are written as in the pattern (`The` at the start,
  `of`, `the`, `and`, `as`, `with`, `to`, `beyond` and `across` inside stay lowercase); a
  compound is one word (`Moonharbor`). A name
  never uses the same word twice: a noun is not repeated (also not inside a compound), and an
  adjective or verb that is also a noun (`static`) is not combined with it. No form of one
  content word is contained in another ("Wolf and the Werewolves", "Star and the
  Starlings", "Moon" beside "Moonharbor"), whether drawn or included: such a draw is redrawn.
  Every name is a valid name (§7) whose normalized key is not empty.
- **Options** (M5.2, ADR-21, ADR-24, ADR-27): `ubn_core::generate_with` takes a seed, an
  optional **word to include** and an optional **pattern** (M6.4). There are no moods (ADR-27).
  - **Word to include:** one word of 1–20 letters (any script; no spaces, digits or
    punctuation), trimmed, validated in core. It always appears in the name; the other words
    follow it.
    - A **listed** word (matched ignoring case against every form: `wolf`, `wolves`,
      `slept`, `sleeps`) keeps its part of speech and kinds and may take **any of its
      forms**: it goes into a slot that could have drawn it, in the form that slot takes
      (`wolf` as "Wolf" or "Wolves", `sleep` as "Sleeps" after `She` or `He`, "Slept",
      "Sleeping"). The **form typed is preferred**: when the pattern has a slot for it, it
      gets half the draws. A word in several lists (`static`, an adjective and a noun) may
      take any of its places. The words of the name mark the included word in the form
      shown, so Keep sends that form back.
    - An **unknown** word, or a listed word that fits no slot in any form, goes as written
      with its first letter raised (`Zephyrine`, `McKay`) into a
      modifier slot: the adjective of an adjective pattern, or the first noun of `<Noun>
      <Nouns>` ("Zephyrine Wolves", "The Zephyrine Comets").
  - **Never fails:** retries are bounded: up to 20 patterns with 10 draws each. If none
    fits, a fallback, `<Word> <Nouns>` (or `<Adjective> <Nouns>` without a word), takes over.
    Every stage redraws well-known names.
  - **A chosen pattern** (M6.4, ADR-32) skips the draw by weight and the fallback. Core decides
    for the pattern and word, before any seed, whether the word fits: a listed word fits when a
    slot of the pattern could have drawn it in some form (by the rules above, a punctuated
    slot never); an unknown word fits when the pattern has a modifier slot in front of a noun.
    If it does not fit, generation is an error (`word_does_not_fit`, §7.3) and no name is made.
    If it fits, every seed gives a name of that pattern containing the word: 100 random draws,
    then a fixed **witness** name found first from the seeds 0, 1, 2, … (up to 500) that also
    decides the fit. Without a word, every pattern always gives a name. Compound, `No <Nouns>`
    and the sentence shapes with no noun slot take few words, so most words are refused there.
  - **Patterns to avoid** (M8.1, ADR-36): `GenerateOptions` takes a list of patterns not to
    draw. It applies only when the pattern is drawn, not chosen, and the draw by weight skips
    them. If that would leave no pattern that can take the word, nothing is avoided. The
    fallback `<Word> <Nouns>`, when a word leaves too few choices, ignores it. The server passes
    the patterns of the earlier tries of a request (§7.3).
  - **Best of N candidates** (M8.3, ADR-38): for each seed core builds **6 candidate names**, each
    the way a single name is made (a drawn pattern or the chosen one, the word to include, the
    fallback), and keeps one. The word to include, the chosen pattern and the patterns to avoid
    hold for every candidate, and the fallback is one of the ways a candidate is made, so it
    ignores the avoided patterns as above. The candidates share the seed's random stream, so the
    same options give the same name. Each is scored (a whole number, at least 1):
    - the mean of the scores of its listed words (§6.5, word scores; a compound counts the mean of
      its two nouns; a name with none counts 75, which is the name of a closed list alone, `The Hollows`);
    - minus 10 for each syllable the whole name, frame words included, is outside 3 to 7;
    - plus 15 if two content words start with the same letter ("Wolves of the Wild"), and 5 if
      two have the same first group of vowel letters ("Cold Stone");
    - minus 20 for each pair of content words next to each other that both have 3 or more
      syllables ("Inveterate Chandeliers"; a frame word between them breaks the pair).
    - minus 100 (so a score of 1) if the name drew a theme and none of its adjectives and nouns is
      of it (below).

    One candidate is kept by the weight of its score to the fourth power: a candidate of 100 is
    sixteen times as likely as one of 50, and one of 50 still has a chance, so names do not
    converge on the top. The function is pure, in `crates/core/src/generator/score.rs`, with its
    constants explained there. `GenerateOptions::candidates` sets the number, for measuring only
    (1 gives the single draw of before); nothing in the API sets it. `generator_stats` prints the
    average score of the names, and both examples take `--candidates N`.
  - **Themes** (M8.4, ADR-41, ADR-42): a candidate draws a theme first, with a chance of **50%**
    (else none), among the themes by the number of adjectives and nouns each has, so every
    tagged word comes up about as often. A theme is kept for a pattern only if one of its slots
    has a word of the theme that fits it (`A Time to Verb` has only times, so a machine is not
    drawn for it); otherwise the name has no theme and is not scored as a miss. The adjective,
    noun and compound slots then **prefer** words of the theme: the words of the theme together
    take **70%** of the draw weight of the slot (the others share the rest, each word by the
    square of its score, ADR-37), and no one word of the theme takes more than **4%** of the
    slot, so a theme with few words that fit a slot does not give it to its best-scored words.
    This is not a filter: a slot with no word of the theme fitting still draws any word, so the
    pool of a small theme does not start repeating names. In **25%** of themed names, when the
    name has two or more such slots, one slot chosen at random draws a word that is off the
    theme, for the surprise good names have. Verb, adverb and frame slots are not themed. A word
    to include is placed as always and does not count for or against the theme. A candidate that
    drew a theme and has no word of it loses all its score (100 points, to 1), so the pick among
    the six keeps one that took, and keeps a miss only when all six missed. Over 10,000 seeds 38%
    of the names have a theme, 69.5% of their adjectives and nouns are of it, none has none of it
    and the most repeated word comes up 83 times (ADR-42). The lists of the themes hold things,
    creatures, places and adjectives that describe the world (`icy`, `molten`, `briny`), not
    moods or colours. The theme is not an option of the API, and
    the names do not show it; `GeneratedName::theme()` and `ContentWord::on_theme` expose it for
    the stats and the examples, which print it (`generator_samples --theme sea` lists names of
    one theme, and `generator_stats` the share of the names of each theme that have none of its
    words). The constants are in `crates/core/src/generator/theme.rs`.
  - The result is the name and its **words** in order, each with its text, whether the page
    may offer to keep it (words of the lists and the included word; not frame words or
    pronouns such as `The`, `of`, `While`, `She`), and whether it is the included word.
    Keeping a word and rerolling the rest is the same call with that word.
- Generation first builds the pattern and the words chosen for it, each with its kinds, and
  then writes the name. `cargo run -q -p ubn-core --example generator_samples --
  50` prints the names of seeds 0–49 for review, and takes `--word <word>`; each PR that
  changes the lists or patterns lists such samples.
  `cargo run -q -p ubn-core --example generator_stats -- 1000` (M6.8) prints numbers over the
  names of seeds 0–999 instead of single names, and takes `--word <word>`: the number of
  distinct names; for each pattern, by id, its share of the names next to its weight and its pool of names (M8.1); the
  average words per name, and the average letters and syllables per content word; the share
  of names with a content word of 10 or more letters or 4 or more syllables; the 20 most
  repeated content words (ties alphabetically); and the share of each word list used at least
  once. A **content word** is a word drawn from the word lists, or the word to include; not a
  fixed word of a pattern (`The`, `of`, `As`), a pronoun or a number. Punctuation after a word
  (`'s`, a comma) is not part of it, and a compound (`Sunbear`) is one word, counted once for
  letters and syllables and as both of its nouns for repeats and list use. The output is the
  same for the same lists and patterns, so two runs can be diffed. A PR that changes the lists
  or the patterns pastes the stats before and after, next to its samples. The counting is in
  `crates/core/src/stats.rs` and unit-tested on a small fixed set of names.
  `cargo run -q -p ubn-core --example generator_review -- …` (M10.2) is the **blind review**: the
  stats cannot say whether a name is good, so a person marks names as good, fine or bad. It
  writes a sheet of numbered names in a shuffled order, which can mix the names of two builds
  (the other one exported to a file) and shows no run, pattern, level, theme or seed; those are
  kept in a separate key, and a key of another sheet is refused. From the marked sheet and the
  key it prints the good, fine, bad and unmarked names per run, pattern, level and draw, always
  with the counts. The same names and shuffle seed give the same sheet. The logic is in
  `crates/core/src/review.rs`; the commands and the meaning of the marks are in
  [CONTRIBUTING.md](CONTRIBUTING.md#blind-review-of-generated-names). A PR that changes the
  lists, the patterns or the score includes a blind review.
- Generation is a pure function of the seed and options: `ubn_core::generate_name(seed)` is
  the case with no word. A small PRNG in the crate (SplitMix64) turns the seed into
  picks, so the same seed and options give the same name on every platform and release, until
  the lists or patterns change. The server draws a new seed from the OS for every try.
- **Invented words** (M10.7, ADR-46): `ubn_core::invented_word(seed)` makes a word with the
  sound of an old myth (`Moitu`, `Orpazu`). They are **not reachable through the API** yet; no
  generated name has one. M10.5 makes them one of its ideas.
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
    (`Ersephon`) and without a whole source name of 5 letters or more in it (`Khonsusa`). Other real words and names can still come up.
  - **Safe:** not an entry of `crates/wordlist/blocklist.txt` as a whole, and none of the strings
    of `crates/core/invented/fragments.txt` (slurs, profanity, sexual and hate words) inside,
    as written or by ear (`kunt`).
  - The same seed gives the same word until the names, the rules or the lists change.
    `cargo run -q -p ubn-core --example invented_samples -- 40` prints the words of seeds 0 to
    39, and `-- 10000 --stats` the number of distinct words and of walks per word.

A try counts as **green** only with a green verdict and a confidence other than `none` (§5.2):
a name no source could answer is not offered. Each try counts against the per-IP limit like
a check of that name (§8.2).

---

## 7. API

| Endpoint | Returns |
|---|---|
| `GET /api/health` | `ok`, the version. |
| `GET /api/check?name=<name>` | Full result: query, normalized key, verdict, confidence, sources used/unavailable, counts, matches, `checked_at`, `cached`, and the `availability` of the name online (§3.9). |
| `GET /api/compare?names=<n1>,<n2>,…` | SSE stream: one `result` event per name (with the `/api/check` result, availability included, or an error), then `done`. Max 5 names (§7.2). |
| `GET /api/patterns` | The patterns the generator can be told to use: `id`, `label` and `example` of each, in table order (§7.3). |
| `GET /api/levels` | The levels of a generated name: `id`, `label`, `example` and `words` of each, shortest first (§7.5). |
| `GET /api/generate?word=&pattern=&level=` | SSE stream (all three parameters are optional, `400` if invalid or if the word or the level does not fit the pattern): one `attempt` event per try (the generated name with its `/api/check` result, or an error, and its words), then `done` with the green name or `null`. At most 3 tries, one at a time (§6.5, §7.3). |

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
| `pattern` | Optional: the id of the pattern every name has (§6.5, `GET /api/patterns`), trimmed. Without it the pattern is drawn by weight. |
| `level` | Optional: `one`, `short`, `phrase` or `sentence`, the length of every name (§6.5, `GET /api/levels`), trimmed. Without it the names are those of the fixed patterns, as before the levels. |

The word, the pattern and the level go to every try unchanged: `GET /api/generate?word=wolf`,
`GET /api/generate?pattern=nouns-of-mass&word=wolf` ("Wolves of Eventide"),
`GET /api/generate?level=short` ("Mighty Arc"), `GET /api/generate?level=sentence&word=wolf`
("Wolves Drifted beyond the Marsh"). Other parameters are
ignored, so a `mood` from an older link does nothing (ADR-27). Both are validated before
the stream starts; an invalid one is a `400` with the API error shape (`error` and `message`,
as §7.1), and no try runs (ADR-32):

| `error` | When |
|---|---|

| `empty_word` | `word` is present but blank. |
| `word_too_long` | More than 20 letters. |
| `word_not_letters` | A space, digit, punctuation or anything else but letters. |
| `empty_pattern` | `pattern` is present but blank. |
| `unknown_pattern` | Not the id of a pattern in `GET /api/patterns`. |
| `empty_level` | `level` is present but blank. |
| `unknown_level` | Not one of `one`, `short`, `phrase`, `sentence` (case matters). |
| `word_does_not_fit` | With `pattern` and `word`: no slot of the pattern can take the word, so no name could have it. |
| `level_does_not_fit` | With `level`: the chosen `pattern` has no shape of that level (`adjective-noun` is 2 words, so `short` only), or, without a pattern, no name of the level can hold the `word`. |
| `bad_query` | A query string that can't be read (e.g. `word` or `pattern` twice). |

The page omits `word` and `pattern` when they are empty. A chosen pattern is always used: there
is no fallback to another shape, so a word is refused rather than dropped. Whether a word fits
is judged by core for the pattern, not for a seed (§6.5), so a request either fits for every try
or is a `400`. Without a `pattern`, each try also leaves out the
patterns of the tries before it in the same request, so the up to three tries differ in shape
(ADR-36); with one, every try has it. Example:

```text
GET /api/generate?pattern=compound&word=wolf
400 {"error":"word_does_not_fit","message":"\"wolf\" does not fit the pattern \"Compound\""}

GET /api/generate?pattern=adjective-noun&level=sentence
400 {"error":"level_does_not_fit","message":"the pattern \"Adjective Noun\" makes no name of the level \"sentence\""}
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
  the word (not `The`, `of`, `While`, `She`); `included` marks the word asked for in `word`,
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

### 7.4 `GET /api/patterns`

The patterns of §6.5, in table order, for the generator page (M6.5). No parameters, always `200`:

```json
{"patterns":[
  {"id":"adjective-noun","label":"Adjective Noun","example":"Scarlet Town"},
  {"id":"the-adjective-nouns","label":"The Adjective Nouns","example":"The Brisk Outlaws"},
  {"id":"nouns-of-mass","label":"Nouns of Mass","example":"Oars of Eventide"},
  …
]}
```

The `id` is the value of `pattern` in §7.3; ids are short, lowercase and kebab-case, and never
change (ADR-32). The `label` is short English UI text and the `example` a name of that shape.
The weights are not part of the API. The ids, in order: `adjective-noun`, `the-adjective-nouns`,
`adjective-nouns`, `nouns-of-mass`, `nouns-of-the-noun`, `noun-nouns`, `the-noun-nouns`,
`noun-and-the-nouns`, `compound`, `verb-the-noun`, `verb-the-nouns`, `adjective-as-mass`,
`number-nouns`, `possessive-nouns`, `nouns-in-mass`, `children-of-the-noun`, `no-nouns`,
`two-adjectives-nouns`, `while-pronoun-verb`, `nouns-verb-the-noun`, `we-verb-as-nouns`,
`verb-me-the-noun`, `as-pronoun-verb-beyond-the-noun`, `as-i-lay-verbing`, `verbing-with-nouns`,
`a-time-to-verb`, `the-noun-is-adjective`, `adverb-verbing`.

### 7.5 `GET /api/levels`

The levels of §6.5 (ADR-44), shortest first, for the complexity setting of the generator page. No
parameters, always `200`; a list of its own so that `GET /api/patterns` keeps its shape:

```json
{"levels":[
  {"id":"one","label":"One word","example":"Sunbear","words":"1"},
  {"id":"short","label":"Short","example":"Scarlet Town","words":"2"},
  {"id":"phrase","label":"Phrase","example":"Wolves of the Moon","words":"3 to 5"},
  {"id":"sentence","label":"Sentence","example":"While They Melt","words":"3 or more"}
]}
```

The `id` is the value of `level` in §7.3 and never changes. The `label` is short English UI text,
the `example` a name of the level and `words` its word count as text.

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

---

## 9. Design (Q20)

Bold, music-poster feel: dark theme, big display type, and a strong traffic-light colour for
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
- `web/`: vitest component tests for the result and compare views.
