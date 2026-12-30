# Architecture Decision Records

The important decisions behind Unique Band Name, with the reasons and what they cost. Read this
before changing direction on any of them. If you change one, don't edit history: add a new
record that supersedes the old one and update the old one's status.

Format: **Context** (the situation), **Decision** (what we do), **Consequences** (what follows,
good and bad). Statuses: *Accepted*, *Superseded by ADR-n*, *Proposed*.

ADR-1 to ADR-8 come from the design interview behind [SPEC.md](SPEC.md) (decision IDs Q1–Q20).

| # | Decision | Status |
|---|---|---|
| 1 | [Rust/Axum backend serving a SvelteKit SPA, one deployable](#adr-1-rustaxum-backend-serving-a-sveltekit-spa-one-deployable) | Accepted |
| 2 | [Pure core, one crate per source, a thin server](#adr-2-pure-core-one-crate-per-source-a-thin-server) | Accepted |
| 3 | [Sources roll out in phases; MusicBrainz and Discogs first](#adr-3-sources-roll-out-in-phases-musicbrainz-and-discogs-first) | Accepted |
| 4 | [Cache raw source results, not verdicts](#adr-4-cache-raw-source-results-not-verdicts) | Accepted |
| 5 | [A traffic-light verdict from release counts until popularity data exists](#adr-5-a-traffic-light-verdict-from-release-counts-until-popularity-data-exists) | Superseded in part by ADR-18 |
| 6 | [Fly.io with SQLite on a volume](#adr-6-flyio-with-sqlite-on-a-volume) | Superseded in part by ADR-39 and ADR-40 |
| 7 | [Spare the upstream APIs: variants on click, compare capped, per-IP limits](#adr-7-spare-the-upstream-apis-variants-on-click-compare-capped-per-ip-limits) | Superseded in part by ADR-19 |
| 8 | [Tests never call real APIs](#adr-8-tests-never-call-real-apis) | Accepted |
| 9 | [Near matches are typos, not look-alikes](#adr-9-near-matches-are-typos-not-look-alikes) | Accepted |
| 10 | [Variants are fixed spelling rules, and "The" stays one of them](#adr-10-variants-are-fixed-spelling-rules-and-the-stays-one-of-them) | Superseded by ADR-19 |
| 11 | [Compare streams per-name results and never refuses the whole request](#adr-11-compare-streams-per-name-results-and-never-refuses-the-whole-request) | Accepted |
| 12 | [Variants come with every check result and are checked one click at a time](#adr-12-variants-come-with-every-check-result-and-are-checked-one-click-at-a-time) | Superseded by ADR-19 |
| 13 | [The compare page reads its stream with fetch, not EventSource](#adr-13-the-compare-page-reads-its-stream-with-fetch-not-eventsource) | Accepted |
| 14 | [Last.fm artists are identified by their page URL and linked by MBID](#adr-14-lastfm-artists-are-identified-by-their-page-url-and-linked-by-mbid) | Accepted |
| 15 | [Spotify popularity comes from the search alone, and a 429 holds back every request](#adr-15-spotify-popularity-comes-from-the-search-alone-and-a-429-holds-back-every-request) | Accepted |
| 16 | [ListenBrainz listener counts are a separate step after the MusicBrainz search](#adr-16-listenbrainz-listener-counts-are-a-separate-step-after-the-musicbrainz-search) | Accepted |
| 17 | [Deezer fans come from its keyless search, one request per 250 ms](#adr-17-deezer-fans-come-from-its-keyless-search-one-request-per-250-ms) | Superseded in part by ADR-20 |
| 18 | [Popularity makes an exact match red, by each source's own threshold](#adr-18-popularity-makes-an-exact-match-red-by-each-sources-own-threshold) | Superseded in part by ADR-20 |
| 19 | [A random name generator replaces the variants](#adr-19-a-random-name-generator-replaces-the-variants) | Accepted |
| 20 | [Deezer is off unless the operator turns it on](#adr-20-deezer-is-off-unless-the-operator-turns-it-on) | Accepted |
| 21 | [Generated names come from tagged words, with a mood and a word to include](#adr-21-generated-names-come-from-tagged-words-with-a-mood-and-a-word-to-include) | Superseded in part by ADR-27 |
| 22 | [Mass nouns follow "of", plain nouns never head a phrase, compounds come from short lists](#adr-22-mass-nouns-follow-of-plain-nouns-never-head-a-phrase-compounds-come-from-short-lists) | Accepted |
| 23 | [Sentence names come from verb forms, fixed pronouns and frames](#adr-23-sentence-names-come-from-verb-forms-fixed-pronouns-and-frames) | Accepted |
| 24 | [An included word may take any of its forms, is exempt from the mood, and never blocks a name](#adr-24-an-included-word-may-take-any-of-its-forms-is-exempt-from-the-mood-and-never-blocks-a-name) | Superseded in part by ADR-27 |
| 25 | [The generate endpoint validates mood and word through core, once, before the stream](#adr-25-the-generate-endpoint-validates-mood-and-word-through-core-once-before-the-stream) | Superseded in part by ADR-27 |
| 26 | [The generator page keeps the setup in the URL and leaves every decision to the server](#adr-26-the-generator-page-keeps-the-setup-in-the-url-and-leaves-every-decision-to-the-server) | Superseded in part by ADR-27 |
| 27 | [Words come from a filtered dictionary import, and a pattern choice replaces the moods](#adr-27-words-come-from-a-filtered-dictionary-import-and-a-pattern-choice-replaces-the-moods) | Accepted |
| 28 | [The word lists are generated from WordNet and SCOWL by a tool with a category table, rules and a blocklist](#adr-28-the-word-lists-are-generated-from-wordnet-and-scowl-by-a-tool-with-a-category-table-rules-and-a-blocklist) | Accepted |
| 29 | [New shapes spell fixed words and punctuation in the slot, and the word to include never takes a punctuated one](#adr-29-new-shapes-spell-fixed-words-and-punctuation-in-the-slot-and-the-word-to-include-never-takes-a-punctuated-one) | Accepted |
| 33 | [Availability is its own section, never a verdict input, and every platform plugs into one check trait](#adr-33-availability-is-its-own-section-never-a-verdict-input-and-every-platform-plugs-into-one-check-trait) | Accepted |
| 34 | [Bandcamp is checked by probing the address, not by scraping the search page](#adr-34-bandcamp-is-checked-by-probing-the-address-not-by-scraping-the-search-page) | Accepted |
| 35 | [Social handles: YouTube over its official API, Instagram and TikTok as links only](#adr-35-social-handles-youtube-over-its-official-api-instagram-and-tiktok-as-links-only) | Accepted |
| 36 | [Patterns are a data file, weighted by pool size, and the tries of a request avoid each other's patterns](#adr-36-patterns-are-a-data-file-weighted-by-pool-size-and-the-tries-of-a-request-avoid-each-others-patterns) | Accepted |
| 37 | [Words have a score that sets how often they are drawn, a boost list lifts proven band-name words, and slots limit syllables](#adr-37-words-have-a-score-that-sets-how-often-they-are-drawn-a-boost-list-lifts-proven-band-name-words-and-slots-limit-syllables) | Accepted |
| 38 | [A seed makes six candidate names and keeps one by the weight of its score](#adr-38-a-seed-makes-six-candidate-names-and-keeps-one-by-the-weight-of-its-score) | Superseded in part by ADR-41 |
| 39 | [Releases run locally in Docker until the site has a new host](#adr-39-releases-run-locally-in-docker-until-the-site-has-a-new-host) | Superseded by ADR-40 |
| 40 | [Fly.io is removed; the rate limit keys clients by the TCP peer](#adr-40-flyio-is-removed-the-rate-limit-keys-clients-by-the-tcp-peer) | Accepted |
| 41 | [Names draw most of their words from one theme, by weight and not by filter](#adr-41-names-draw-most-of-their-words-from-one-theme-by-weight-and-not-by-filter) | Superseded in part by ADR-42 |
| 42 | [Themes take a share of a slot, a word has a cap, and the lists hold things, not moods](#adr-42-themes-take-a-share-of-a-slot-a-word-has-a-cap-and-the-lists-hold-things-not-moods) | Accepted |
| 43 | [A dev tool counts the shapes of real band names, and closed lists in the patterns carry the idioms and shapes the word lists cannot](#adr-43-a-dev-tool-counts-the-shapes-of-real-band-names-and-closed-lists-in-the-patterns-carry-the-idioms-and-shapes-the-word-lists-cannot) | Accepted |
| 46 | [Invented words come from a two-letter model, hand-set sound rules and a fragment list of their own](#adr-46-invented-words-come-from-a-two-letter-model-hand-set-sound-rules-and-a-fragment-list-of-their-own) | Superseded in part by ADR-62 |
| 48 | [A word that names a group of people is never put into a name](#adr-48-a-word-that-names-a-group-of-people-is-never-put-into-a-name) | Superseded in part by ADR-62 |
| 62 | [An invented word is no word of the group and refused lists, and no real word or common name](#adr-62-an-invented-word-is-no-word-of-the-group-and-refused-lists-and-no-real-word-or-common-name) | Accepted |

---

## ADR-1: Rust/Axum backend serving a SvelteKit SPA, one deployable

**Context.** The backend must be Rust (Q4). The site needs a few interactive pages: a result
page, a compare view with streaming cards, and click-to-check variants. Secrets (Discogs token,
later Spotify) must stay server-side.

**Decision.** Axum on Tokio for the API. SvelteKit (Svelte 5, TypeScript, Tailwind) with
`adapter-static` in SPA mode for the UI (Q7). The Axum server serves the built files and falls
back to `index.html` for client routes. A multi-stage Dockerfile builds one image.

**Consequences.** One process, one image, one deploy. All external calls go through the server,
so keys never reach the browser and there are no CORS problems. A pure SPA has no per-result
server rendering, so link previews (Open Graph) for `/check/<slug>` show generic text. If
rich previews matter later, the server can inject meta tags into `index.html` for that route.

## ADR-2: Pure core, one crate per source, a thin server

**Context.** Matching and verdict rules are the heart of the product and will be retuned
(ADR-5). Sources are added in phases and some will break (ADR-3).

**Decision.** `crates/core` holds normalization, classification, verdict and variants with no
IO. `crates/sources` holds one module per source behind a common `Source` trait that returns
candidates or "unavailable". `crates/server` orchestrates, caches and rate-limits, with no
rules of its own. The frontend renders; it never matches.

**Consequences.** The rules are tested quickly and test-first with plain data. A new source is
a new module plus fixtures, with no changes to the core. The server can be tested with fake
sources. The cost is a few more crates and types to keep in step.

## ADR-3: Sources roll out in phases; MusicBrainz and Discogs first

**Context.** The user wants MusicBrainz, Discogs, Spotify/Last.fm, and Bandcamp/socials/domains
(Q2). They differ a lot in stability: MusicBrainz and Discogs have documented APIs; Bandcamp
and socials need scraping.

**Decision.** v1 ships with MusicBrainz and Discogs. Spotify and Last.fm come next (v3), then
Bandcamp, socials and domains (v4) (Q5). Trademark registers are links only for now (Q18).

**Consequences.** v1 answers "does a band with this name exist?" well. It can't judge
popularity directly, so the verdict uses release counts (ADR-5). The scrapers come last, so
they don't hold back the stable core.

## ADR-4: Cache raw source results, not verdicts

**Context.** MusicBrainz allows 1 request per second and Discogs 60 per minute. A check needs
several calls (search plus enrichment). The verdict rules will change.

**Decision.** SQLite stores each source's candidates per normalized key for 7 days (Q10). The
verdict is computed from cached results on every request. Unavailable results are never cached
(Q17).

**Consequences.** Repeat checks and shared links are instant and cost no upstream calls.
Retuned rules apply to old entries without a migration. Data can be up to 7 days stale, and
results show `checked_at`. Cache keys use the normalized key, so `The Blackbird` and
`blackbird` share an entry.

## ADR-5: A traffic-light verdict from release counts until popularity data exists

**Context.** The audience is new bands choosing a name (Q1). They want a verdict, not just
numbers (Q6). v1 has no popularity data.

**Decision.** Red if an exact match has 3 or more releases or a Wikipedia/Wikidata link. Amber
if any exact or near match exists. Green otherwise (Q9). Enrichment (release counts, URL
relations) is fetched only for exact matches, at most 5 per source per check. A missing source
lowers confidence and is named (Q17). Every result carries a "not legal advice" note and
trademark search links (Q18).

**Consequences.** Simple, explainable rules ("has 12 releases"). Prolific but obscure acts can
show as red, and famous acts with few releases are caught by the Wikipedia link. Capping
enrichment at 5 keeps a cold check at a few seconds even at MusicBrainz's 1/s. With more than
5 exact matches the verdict is red in practice anyway. Revisit the rules when Spotify and
Last.fm arrive (v3), in a new ADR.

## ADR-6: Fly.io with SQLite on a volume

**Context.** One Rust binary plus static files, with a small cache and no accounts (Q8).

**Decision.** Deploy the Docker image to Fly.io: one machine and a volume mounted at `/data`
for `cache.sqlite`. Secrets in Fly secrets. Deploy from CI when a version tag is pushed.

**Consequences.** Cheap and simple, with HTTPS included. A single machine means a single
writer for SQLite, which is fine at this scale. Scaling to several machines would need a
shared cache (Postgres or LiteFS), which would be a new ADR. The cache is disposable, so losing
the volume only costs upstream calls.

## ADR-7: Spare the upstream APIs: variants on click, compare capped, per-IP limits

**Context.** Each uncached check costs several rate-limited upstream calls. Variants and
compare multiply that, and the site is public.

**Decision.** Variants are listed only for amber or red results and checked only when clicked
(Q13). Compare takes at most 5 names and streams results by SSE (Q14). Per client IP, 20
uncached checks per minute; cached checks are free (Q15). One global throttle per upstream
source.

**Consequences.** One visitor can't drain the shared MusicBrainz budget, and normal use never
notices the limit. Compare with 5 cold names can take 10–20 seconds, so streaming keeps the
page alive while it runs. A burst of different visitors still queues behind the global
throttle. The UI shows a "checking…" state rather than failing.

## ADR-8: Tests never call real APIs

**Context.** Upstream APIs are rate-limited, need tokens, and change their data. CI has to be
deterministic (Q16).

**Decision.** Source clients are tested against recorded JSON responses served by `wiremock`.
A script, run by hand, records new fixtures. The core is developed test-first with unit and
property tests. The server is tested with fake sources.

**Consequences.** CI is fast and stable and needs no secrets. Fixtures can drift from the real
APIs, so re-recording them is part of touching a source client, and a manual smoke check
against the live API happens before each release.

## ADR-9: Near matches are typos, not look-alikes

**Context.** Near matches were compact keys at most 2 edits apart (Levenshtein). For
medium-length names that let in names that only look alike: in the live run for #8, Motörhead
got 16 near matches, among them `DoorHead` and `MOTORHELL`, and amber verdicts and match lists
filled with unrelated bands. The evaluation in
[#37](https://github.com/sitzriese89/unique-band-name/issues/37#issuecomment-7465503811)
compared five rules on the recorded MusicBrainz fixtures, 11 live searches (not committed),
133 hand-labelled pairs and 48 held-out pairs.

**Decision.** Rule G, a "typo distance" (SPEC §4.2): near when the compact keys are at most 1
typo apart, or 2 when the shorter key has 10 or more characters; short keys (under 5) still
need equal compact keys. A typo is a letter added or missing, two neighbouring letters
swapped, or a letter replaced by a similar one (vowel for vowel with `y`, `c`/`k`/`q`,
`s`/`z`); any other replacement counts as 2. It is a weighted optimal string alignment
distance, about 30 lines in `crates/core`, with no dependency. Voicing pairs (`d`/`t`, `b`/`p`,
`g`/`k`, `f`/`v`) are left out: they would add `Ratiohead` but also `Heart`/`Heard`.

**Consequences.** Near matches are what a band would actually confuse: plurals, doubled or
swapped letters, vowel slips. Rhymes and different words drop out: Motörhead 16 → 2 near
matches, Coldplay 15 → 1, Weezer 17 → 3. On the labelled pairs precision rose from 70% to 99%
at 96% recall; on the held-out pairs, written after the rule, 87% / 96% (Levenshtein: 70% /
100%). Still wrong: one added or removed letter can make another word (`Cream`/`Scream`,
`Train`/`Strain`), which no edit-distance rule can tell apart, and stylised spellings with
unrelated letters (`Plvcebo`, `Ratiohead`) and `Led Zeplin` (2 typos at 9 letters) are missed.

## ADR-10: Variants are fixed spelling rules, and "The" stays one of them

**Context.** M2.1 (#13) generates the alternatives shown for a taken name (SPEC §6.2): with or
without "The", plural or singular, and suffixes, at most 8, never the input and no duplicates
by normalized key. Normalization drops a leading "the" (SPEC §4.1), so `The Blackbird` has
the same key as `Blackbird`, yet the issue asks for exactly that variant. Plurals are one typo
from the name, so they are near matches of it (ADR-9).

**Decision.** `ubn_core::variants(&BandName) -> Vec<BandName>`: valid names the server can
check as they are. Fixed rules in a fixed order, no word lists or randomness: (1) toggle a
leading "The", (2) the last word in the other number by English spelling rules, only when it
ends in a lowercase ASCII letter, (3) drop a suffix the name already ends with, then add each
suffix from one table (`SUFFIXES`: Band, Collective, Club, Project, Society, Experience).
Added words follow the name's case (all lowercase, several all-caps words, else Title case).
Candidates too long to be valid names are dropped. "The input" means the same normalized key
*with* its leading "the" (`spelling_key`), so the "The" toggle survives; every other pair of
variants differs in its normalized key.

**Consequences.** The list is deterministic and cheap, and the first entries are the most
natural rewordings. The two most natural ones are the least useful to check: the "The"
variant gets the same verdict as the input (same key, served from the cache), and a plural
usually finds the input's own matches as near matches. The suffixes are what actually escapes
a taken name. M2.2 may want to mark or reorder these. English-only spelling rules give odd
forms now and then (`Chaos` → `Chao`); names that end in digits, punctuation, other scripts
or all-caps words get no number variant.
## ADR-11: Compare streams per-name results and never refuses the whole request

**Context.** `GET /api/compare` (SPEC §7.2) checks up to 5 names in one request (ADR-7). Some
are cached and answer at once, others take seconds behind the MusicBrainz throttle; any name
can be refused by the per-IP limit, and a check can fail. The compare page (M2.4) has to show
each name as it finishes and still make sense when some don't.

**Decision.** One Server-Sent Events response, built with `axum::response::sse` and no new
dependency. The request is validated as a whole first (names split at commas, deduplicated by
normalized key, at most 5 different names): anything invalid is a `400` before the stream
starts. Then each name runs the same `check::run` as `/api/check`, all at once in their own
tasks, and sends one `result` event when it finishes: `index`, `query`, `key`, and either the
`CheckResult` or an error in the API error shape (`rate_limited` with `retry_after`, or
`internal`). A `done` event with the count closes the stream. The rate limit applies per
uncached name, exactly as for single checks; the request is never refused up front with `429`,
even when the client has no budget left. A client that disconnects doesn't cancel running
checks.

**Consequences.** Compare costs what the same names checked one by one would, and needs no
rules of its own. With the budget spent, the cached names still show and the others say when
to retry, instead of a bare `429`; the cost is a short stream that may search nothing. Events
arrive in completion order, so the page matches them to names by `index`. Separate tasks keep
one failing check from breaking the stream, and checks that finish after a disconnect fill the
cache, so a reload is instant; their rate-limit slots were taken either way. Names can't
contain commas.

## ADR-12: Variants come with every check result and are checked one click at a time

**Context.** M2.2 (#14) shows the variants of a taken name on the result page (SPEC §6.2).
ADR-7 lists them only for amber or red results and checks them only when clicked. The list
comes from `ubn_core::variants` (ADR-10). Each uncached check takes one of the client's 20
uncached checks a minute (SPEC §8.2).

**Decision.** `CheckResult` (`/api/check`, and so each compare result) always has a
`variants` array of names: the variants of the query as typed for an amber or red verdict,
and empty for a green one, including one no source answered. Always present, so clients need
no "missing" case; the server only calls `ubn_core::variants` and decides nothing else. The
result page lists them as chips under the verdict. A click runs the same `GET /api/check` as
the page, once, and shows that variant's own verdict badge and reason inline; a variant with
a verdict isn't checked again, while a failed check, a `429` (inline, with the
`Retry-After` seconds) or a "no source answered" result is retried by the next click. Each
chip links to the variant's full result page. With `confidence: "none"` the list isn't shown,
since nothing about the name itself is known.

**Consequences.** Listing variants costs nothing upstream; a curious visitor spends at most
one rate-limit slot per click, and a `429` stays local to the chip instead of replacing the
page. The "The" variant has the input's key, so its inline verdict always equals the page's
(ADR-10); it is still listed, unmarked. Variants aren't cached in the result: they are cheap
to generate on every request, including cached ones.

## ADR-13: The compare page reads its stream with fetch, not EventSource

**Context.** The compare page (SPEC §6.3) reads the `GET /api/compare` event stream (ADR-11).
The browser's `EventSource` is the usual client, but it can't see a response's status or body:
a `400` (too many names, an invalid one) arrives as a bare `error` event without the server's
message. It also reconnects on its own when a stream ends or breaks, and a reconnect is a new
compare: every name is checked again, and uncached ones take rate-limit slots again.

**Decision.** `web/src/lib/compare.ts` reads the stream with `fetch` and a small parser of the
`text/event-stream` format (events, data lines, comments, any line ending; `id` and `retry` are
ignored). A `400` becomes an `ApiError` with the server's message, as for `/api/check`. The
stream is never reconnected: a stream that breaks before `done` is an error, the cards that
arrived stay, and the page offers to start again. Stopping aborts the request. The page takes
the stream as a function (`open(names, handlers) → close`), so component tests send events one
by one without a network. A card whose name failed retries with `GET /api/check`, for that name
only.

**Consequences.** The page can say why the server refused the names, and a broken connection
never costs a second round of checks behind the user's back. The cost is about 40 lines of
parser with their own tests, where `EventSource` would be built in.

## ADR-14: Last.fm artists are identified by their page URL and linked by MBID

**Context.** Last.fm's `artist.search` (SPEC §3.5) gives listener counts, the M3 popularity
signal for acts that aren't on Spotify. Last.fm has no numeric artist ID: an artist is its
name, with one page per name. Many results carry a MusicBrainz ID (`mbid`), many don't, and
the same MBID can sit on more than one page (a misspelling Last.fm kept). Results from
different sources must be counted once when they are the same artist (SPEC §4.3), and a
candidate's `source_id` must be unique within its source.

**Decision.** A Last.fm candidate's `source_id` is its page URL, as Last.fm returns it, for
every result, so the ID has one form and two pages never share it. A non-empty `mbid` becomes a
`SourceLink` to MusicBrainz, and `summarize` merges the Last.fm page with that MusicBrainz
artist. Last.fm gets its own throttle at 1 request per second, though it publishes no fixed
limit. The API key travels in the query string, so the client never reports a request URL.

**Consequences.** A Last.fm page with an MBID that MusicBrainz also returned is one match with
the MusicBrainz data and the listener count. A page without an MBID counts as an artist of its
own, so a misspelt duplicate page can add an exact match, and one page's listeners can belong
to several artists with the same name: the verdict rules (M3.3) should weigh Last.fm with
that in mind. Two Last.fm pages with the same MBID both link to one MusicBrainz artist and
merge through it. The URL as ID is long, but it is also the link the result page shows.

## ADR-15: Spotify popularity comes from the search alone, and a 429 holds back every request

**Context.** M3 adds Spotify followers and popularity to the matches (SPEC §3.6). Spotify's
Web API needs an access token from the client-credentials flow, valid for an hour. Its artist
search already carries each artist's `followers.total` and `popularity`, so no enrichment
requests are needed, unlike MusicBrainz and Discogs. Spotify publishes no fixed rate limit,
only a rolling 30-second window, and answers `429` with `Retry-After` (seconds) when it is
used up. In February 2026 Spotify restricted *development mode*: apps created since then get
artists without `followers` and `popularity`, and a search may return at most 10 results.
Spotify postponed the change for existing development-mode apps; apps with extended quota are
not affected.

**Decision.** One search request per check, `limit=10`, and every result is a candidate with
the followers and popularity the search gives; missing fields are `None`, not an error. The
token is cached in the client, shared by its clones (the lock is held while fetching, so
concurrent checks fetch it once), renewed 60 s before expiry and once after a `401`. Requests
are spaced 250 ms apart by the shared throttle (ADR-7's spirit: spare the upstream). A `429`
sets a shared "nothing before" time from its `Retry-After`: until then, a check waits if the
rest of the wait is at most 5 s and is `rate_limited` at once if it is longer, so a long
`Retry-After` costs neither Spotify requests nor a hanging result page. The check that got the
`429` retries once.

**Consequences.** A Spotify check is one request (two when the token is renewed), and
followers and popularity come for every candidate, not just the first exact matches. With a
development-mode app created since February 2026, Spotify still says whether artists by the
name exist but gives no numbers: the verdict rules (M3.3) must treat missing popularity as
unknown, and the operator needs an app with access to the fields (an older app or extended
quota) for popularity to show. A long `Retry-After` makes Spotify `rate_limited` for every
check until it passes; results are partial meanwhile, as for any unavailable source.

## ADR-16: ListenBrainz listener counts are a separate step after the MusicBrainz search

**Context.** Spotify gives new development-mode apps no followers or popularity (ADR-15), and
Last.fm needs a key. ListenBrainz (MetaBrainz) gives each artist's unique listeners and listen
count by MusicBrainz ID, in batches, with no key (SPEC §3.7). It can't search by name, so it
can only add numbers to the MusicBrainz candidates. It runs on another host with its own rate
limit (sent as `X-RateLimit-*` headers). Two places could attach the numbers: inside the
MusicBrainz client's enrichment of exact matches, or as a step of its own after the search.
MusicBrainz enrichment follows the `Source` contract that an incomplete result is
`Unavailable` (so the cache never keeps a half-enriched result for a week), but a ListenBrainz
failure must never make MusicBrainz unavailable.

**Decision.** A separate `ListenBrainz` client in `crates/sources`, not a `Source`, with one
batch method: `popularity(mbids)` returns the counts per MBID, leaving out artists it has no
data on, or a `ListenBrainzError` (logged by the client). `fill_listeners` and
`set_listeners` put `total_user_count` into `listeners` of the MusicBrainz candidates. The
server (M3.3) calls it after the MusicBrainz outcome, with the IDs of **every** MusicBrainz
candidate, not just the exact matches: a search has at most 25, so it is one request either
way, and choosing matches would be a matching rule in the server. The client has its own 1/s
throttle and honours ListenBrainz's rate-limit window; the MusicBrainz client is unchanged.

**Consequences.** The MusicBrainz client keeps its simple contract and its 1/s budget, and a
ListenBrainz failure only leaves `listeners` unknown. The server gets one more step to wire.
Its caching needs care: if the counts were merged into the MusicBrainz outcome before caching
it, a check during a ListenBrainz outage would cache the result without counts for a week
(SPEC §8.1). So M3.3 should keep them apart: cache the MusicBrainz outcome as it comes from the
search, and apply the counts after the cache lookup, either fetched fresh on each check (one
request, but then a cached check is no longer free of upstream calls) or from a cache entry of
their own, written only when ListenBrainz answered. The listen count is read but not part of
`Candidate`; it can be added if the verdict rules want it.

## ADR-17: Deezer fans come from its keyless search, one request per 250 ms

**Context.** M3 needs a popularity number for most checks, but Spotify gives new
development-mode apps no followers or popularity (ADR-15) and no Last.fm key is available.
Deezer's public API needs no key: `search/artist` returns each artist's ID, name, page link and
fan count (`nb_fan`). It reports errors as a JSON body (`{"error": {"type", "message", "code"}}`),
usually with HTTP 200; code 4 means the quota is used up. Its open documentation sits behind a
developer login and states no rate limit; the commonly reported limit is 50 requests per 5 s.
Deezer's search matches loosely, and Deezer keeps many near-empty artist pages that share a
name (a search for Blackbird gives six exact "Blackbird"s, most with fewer than 60 fans).

Deezer's API Terms of Use (developers.deezer.com/termsofuse, last updated 27 October 2026)
bear on a public site: access is granted to applications Deezer approves, for non-commercial
use only (no revenue from ads, subscriptions or similar), within the limits Deezer sets; the
developer must not "make any local copy of any Content" or "extract Content in order to make a
separate database", where Content includes metadata; and Content must not be used with AI
systems.

**Decision.** One search request per check, `limit=25`, and every result is a candidate: the
Deezer artist ID as `source_id`, the page link as `url`, the fan count in `followers` (whose
meaning widens to "followers or fans"). No enrichment and no links to other sources, since
Deezer gives no foreign IDs. Requests are spaced 250 ms apart by a shared throttle (20 per
5 s, under half the reported limit). Code 4 and HTTP 429 are `rate_limited`; every other error
body is `error` with Deezer's message. Nothing is retried. The client sends the project's
descriptive User-Agent.

**Consequences.** Deezer fills the popularity gap without secrets, and a check costs one request.
Same-named Deezer pages each count as an exact match of their own with tiny fan counts, so the
verdict rules (M3.3) should weigh Deezer by fans rather than by how many Deezer artists match.
Before Deezer is wired into the server (M3.3), the operator should register the site as a
Deezer application and accept the terms, and decide whether caching Deezer results for 7 days
(SPEC §8.1) is acceptable under the "no local copy" clause, or ask Deezer; the site must stay
free of revenue for as long as it uses Deezer.

## ADR-18: Popularity makes an exact match red, by each source's own threshold

Supersedes ADR-5's red rule (the rest of ADR-5 stands). Settles the open points of ADR-14,
ADR-15, ADR-16 and ADR-17 on how the server runs the M3 sources.

**Context.** M3 brings popularity numbers: Spotify followers and a 0–100 score, Deezer fans,
Last.fm listeners, and ListenBrainz listeners on the MusicBrainz artists (SPEC §3.5–3.8). In
practice the maintainer's Spotify app gets no numbers (ADR-15) and there is no Last.fm key, so
ListenBrainz and Deezer carry the numbers. The sources don't count alike. In the recorded
fixtures Motörhead has 185,037 ListenBrainz listeners, 1,124,498 Deezer fans and 1,873,420
Last.fm listeners; eighth blackbird (a Grammy-winning ensemble) has 689 on ListenBrainz and
30,562 on Last.fm; Blackbird Blackbird 57,814 and 51,344. The 17 MusicBrainz "Blackbird"s have
at most 194 ListenBrainz listeners; Deezer's six exact "Blackbird" pages have 5 to 1,181 fans;
Last.fm's one "Blackbird" page has 41,873, shared by every act of that name (ADR-14). Missing
numbers are common (ListenBrainz has no data on many artists, Spotify gives none). ADR-5's
rules (3 releases, a wiki page) make prolific obscure acts red and miss famous acts with few
releases and no wiki link; they also miss acts that only Deezer or Spotify know.

Deezer's terms forbid a local copy of its content (ADR-17), and the maintainer decided Deezer
is never cached. Only Spotify and Last.fm need credentials the operator may not have; until
now any unconfigured source (Discogs without a token) made every result `partial`.

**Decision.**

- **Red rule.** An exact match is a known band if it has 3 or more releases, a
  Wikipedia/Wikidata page, or a popularity number at or over its source's own threshold:

  | Number | Red from | Why there |
  |---|---|---|
  | ListenBrainz listeners (MusicBrainz candidate) | 1,000 | Small user base: Lady Blackbird 1,622, Blackbird Raum 4,455, Motörhead 185,037; small acts stay under 200. |
  | Spotify followers | 25,000 | Spotify's user base is several times Deezer's; a band with that many followers is known beyond its town. |
  | Deezer fans | 5,000 | Above the near-empty same-named pages (up to 1,181 for "Blackbird"), below Blackbird Blackbird (13,289) and Di-rect (17,628). |
  | Last.fm listeners | 20,000 | Many more users than ListenBrainz, and one page collects every act of a name, so a small act's page needs margin. |
  | Spotify popularity | 50 | The middle of Spotify's relative score: an act many people stream right now. |

  Each number is judged against its own source's threshold only (`PopularityMetric` in
  `crates/core`): Deezer fans are never compared with Spotify followers, and a number in a
  field the source doesn't fill is ignored. Within a match the order is releases, wiki, then
  ListenBrainz, Spotify followers, Deezer, Last.fm, Spotify popularity (counts tied to one
  artist before shared pages and relative scores), with the highest number of that kind among
  the match's candidates. The reason names it: "Motörhead (GB, 1975–2015) has 185,037
  listeners on ListenBrainz", "Motörhead has 1,124,498 fans on Deezer". The rule is
  `popularity`.
- **Monotone.** Numbers only add a way to red. Unknown is unknown, never zero, and a small
  number never undoes releases or a wiki page; amber and green never look at numbers, and
  near matches stay amber however popular (ADR-9). How many pages match never decides: six
  tiny Deezer "Blackbird"s are amber, one Deezer page with 5,000 fans is red.
- **Match numbers.** A match carries the highest `followers`, `listeners` and
  `popularity` of its candidates, like `release_count`, for the page (#20); each source's own
  number stays on its candidate, and that is what the verdict reads.
- **Optional sources.** Spotify and Last.fm are optional (`SourceId::is_optional`): when
  they are `not_configured` they are left out of `based_on` and `unavailable` and don't
  lower the confidence. They still appear in the per-source summary. When they are configured
  and fail, they count like any source: partial. Discogs stays a required source (it is one of
  the two existence sources), and Deezer, which needs no configuration, counts when it fails:
  its fans are the numbers most checks rely on, so a verdict without them is less certain.
- **Deezer is never cached.** It is searched on every check, also when every other source
  comes from the cache, and its results are never written. `cached` in the result only looks
  at the cached sources.
- **ListenBrainz counts are cached apart**, one row per MBID for 7 days, written only when
  ListenBrainz answered ("no data" is an answer and is stored too). The MusicBrainz result is
  stored as the search returned it, and the counts are applied after the cache lookup, before
  `summarize`. Only artists without a fresh count are asked for, in one request. A failure
  leaves `listeners` unknown and MusicBrainz available, and is asked again on the next check.
- **Rate limit.** A check still counts against the per-IP limit (SPEC §8.2) only when a cached
  source must be searched. Deezer's search and a ListenBrainz refill don't count: each is one
  request through a global throttle (Deezer 4/s, ListenBrainz 1/s), and counting them would
  make every check "uncached" and break "names already checked still work".

**Consequences.** Acts the old rules missed (few releases, no wiki link, or only on Deezer)
can now be red, with a reason that names the number. Results without Spotify and Last.fm
credentials are `full`, not `partial`. A cached check now makes one Deezer request (and a
ListenBrainz request when counts are missing or stale), so it is no longer free of upstream
calls and waits for Deezer: under a burst of cached checks Deezer's throttle queues them at 4/s,
and during a ListenBrainz outage every check of an uncached artist waits for ListenBrainz's
timeout. The thresholds come from a handful of recorded names and should be revisited with
more data; the ListenBrainz one rests on the smallest user base, so it will move as
ListenBrainz grows. Deezer's many same-named pages still raise the amber count ("6 artists use
this name"). Prolific obscure acts stay red by releases: numbers never lower a verdict.

## ADR-19: A random name generator replaces the variants

**Context.** The variants (ADR-10, ADR-12) reword a taken name, but the rewordings are weak:
the "The" variant checks the same as the name, a plural is usually a near match of it, and
only the suffixes ("Blackbird Band") escape, at the cost of a name nobody chose. A visitor
without a name yet gets nothing. The maintainer decided (December 2026) to drop the variants
and offer a random name that is already checked instead.

**Decision.**

- **Variants go.** `ubn_core::variants`, the `variants` field of the check result (and so of
  each compare result) and the "Try a variant" list are removed. ADR-10 and ADR-12 are
  superseded, and so is the "variants on click" part of ADR-7. Compare stays.
- **Names come from word lists and patterns, in `crates/core`.** Word lists are plain-text
  files in the repo, written for this project (adjectives, and nouns with their plural), and
  a fixed table of patterns combines them (`<Adjective> <Noun>`, `The <Adjective> <Nouns>`,
  `<Nouns> of <Noun>`, …). Generation is a pure function of a seed, so tests pin seeds; the
  server draws the seed from the OS. No LLM: no key, no cost per name, and testable.
- **A generated name is only offered when it checks green.** The server generates a name and
  runs the same check as `/api/check`, up to 3 tries, stopping at the first green verdict that
  some source answered. It streams each try as Server-Sent Events, like compare (ADR-11),
  so the page shows progress while the MusicBrainz throttle runs.
- **Each try is a check.** It counts against the per-IP limit exactly like a check of that
  name (SPEC §8.2); a refused try ends the stream with the `rate_limited` error. A fresh random
  name is almost never cached, so one generated name costs up to 3 uncached checks.

**Consequences.** The result page gets simpler, and the site gains a way in for bands with no
name at all. "Unique" means what green means: no exact or near match in any source that
answered, not a trademark search and not a guarantee. A generated name takes a few seconds
(one MusicBrainz request a second, shared by all visitors), and a visitor who generates
names in a row spends their per-IP budget three times faster than with checks. The names are
only as good as the word lists; the lists need review for offensive or awkward words, and
the combinations are random, so some will be odd. Links to old results still work, but API
clients that read `variants` break.

## ADR-20: Deezer is off unless the operator turns it on

Supersedes the parts of ADR-17 and ADR-18 that treat Deezer as always configured: in ADR-17,
that the keyless search makes Deezer always available to the server; in ADR-18, that Deezer
"counts when it fails" whether or not the operator may use it. The rest of both stands.

**Context.** ADR-17 noted that Deezer's API terms grant access to applications Deezer
approves, and asked the operator to register the site before Deezer was wired in. Deezer
currently accepts no new application registrations, so the site can't be approved, and
M3.3 wired Deezer in as a source that is always on. Until Deezer can be registered, the public
site must not call it. ADR-18 already has a shape for a source the operator may run without:
Spotify and Last.fm, when not configured, are left out of `based_on` and `unavailable` and
don't lower the confidence.

**Decision.**

- **`DEEZER_ENABLED`**, read into the server's config like the other settings: `true`, `1` or
  `yes` turns Deezer on; unset, empty, `false`, `0` or `no` leaves it off; anything else stops
  the server at startup. The default is off.
- **Off, Deezer is an optional source that is not configured.** `SourceId::is_optional` now
  includes Deezer, and the Deezer client reports `Source::is_configured` false and answers
  every search `not_configured` without sending a request. So a check makes no Deezer request,
  Deezer is in neither `based_on` nor `unavailable`, the confidence is not lowered, and the
  result page lists it on its quiet "Not used" line.
- **On, nothing changes from ADR-18:** Deezer is searched on every check and never cached, its
  search doesn't count against the per-IP limit, and a failure makes the result `partial`.
- The verdict rules and thresholds don't change. Off, popularity comes from ListenBrainz (and
  Spotify and Last.fm where configured).

**Consequences.** The live site runs without Deezer, so most checks lose their most common
popularity number: an act known only by Deezer fans stays amber, and the Deezer fan threshold
only applies where an operator has an approved app. A check of a cached name no longer
waits for Deezer. Turning Deezer on is a config change, with no code change, once Deezer
approves the site; the operator then still owes the caching question ADR-17 raised (Deezer
is never cached either way). The Deezer client, its tests and the fixture recorder stay.

## ADR-21: Generated names come from tagged words, with a mood and a word to include

**Context.** The first generator (ADR-19) draws any word for any slot. Sixty samples after the
v0.3.0 release showed three problems: `<Nouns> of <Noun>` mostly misfires ("Daisies of Bee",
"Stations of Toad"), the vocabulary reads uniformly cute (marshmallows, dumplings, cousins),
and a visitor has no say in the result. The maintainer asked for all four improvements: word
kinds and smarter patterns, a mood picker, a word to include, and keeping one word of a name
while rerolling the rest.

**Decision.**

- **Tagged words.** One word list format in `crates/core/words/`, one entry per line, with the
  word's forms (a noun's plural), its **kinds** (for nouns: creature, person, object, place,
  nature, material, abstract, time; adjectives and verbs untagged or tagged as the
  generator needs) and its **moods**. Compiled into the crate and checked by tests, as
  today.
- **Patterns ask for kinds.** A slot can require kinds: `<Nouns> of <place|material|abstract|
  time>` gives "Lanterns of Ash", "Dancers of Midnight". New shapes: one-word compounds
  ("Moonharbor"), `<Noun> and the <Nouns>`, and verb phrases ("Swallow the Moon"), which adds
  a verb list. Patterns still pick with fixed weights from one table.
- **Moods.** A fixed set: `dark`, `dreamy`, `raw`, `folk`, `cosmic`, plus `any` (the default).
  A word has zero or more moods; untagged words are neutral. A name for a mood uses only words
  of that mood or neutral ones, with at least one word of that mood. The vocabulary grows and
  is rebalanced so every mood has enough words of each kind.
- **A word to include.** `generate` takes options: a seed, a mood, and an optional word. A
  word from the lists keeps its part of speech and kinds; an unknown word is used as written
  (letters only, Title case) in a modifier position, where nouns and adjectives both read well
  ("Fox Lanterns", "The Velvet Comets"). **Keeping one word** of a generated name and
  rerolling the rest is the same call with that word, so the API needs only `word`, not a
  separate lock.
- **API.** `GET /api/generate?mood=<mood>&word=<word>`. Invalid values are a `400` before the
  stream starts (today the endpoint has no `400`). Each `attempt` event also lists the name's
  words, so the page can offer "Keep" on each one.
- **Review by samples.** `cargo run -p ubn-core --example generator_samples` prints names per
  mood (and with a word); each PR that changes words or patterns lists samples for the
  maintainer to judge.

**Consequences.** Seeds give different names than in v0.3.0 (seeds were never promised across
releases). Hand-tagging many hundreds of words is the bulk of the work and is subjective; the
sample review is the check. A narrow mood plus a word shrinks the pool, so the generator must
still always produce a name (it falls back to neutral words or simpler patterns rather than
fail), and green names may take more tries. An unknown word can't be judged: the generator
doesn't filter what a visitor types beyond the name rules (§7), and the check still runs on
the whole name.

## ADR-22: Mass nouns follow "of", plain nouns never head a phrase, compounds come from short lists

**Context.** ADR-21 gives nouns kinds so that `<Nouns> of <…>` fits, and adds compounds
("Moonharbor"). Writing the lists and reviewing samples (M5.1) showed three gaps. Kinds alone
don't fix "of": a countable noun reads wrong after it whatever its kind ("Lanterns of
Lifetime", "Wolves of Dream"), while a mass noun reads well ("Lanterns of Ash", "Dancers of
Midnight"). Everyday objects and places misfire as the head of a phrase ("Suitcases of the
Crypt", "Haunt the Jacket", "Cloaks of the Street", "The Glitter Radios"), though they read
fine after an adjective ("The Lonesome Envelopes"). And compounds built from any short nouns
by a length rule came out flat too often ("Jadebeach", "Waxmuseum").

**Decision.**

- **A noun without a plural is a mass noun**, and only mass nouns of material, abstract or
  time follow "of". The lists already give each noun its plural; leaving it out (`rust`,
  `midnight`, `sorrow`) is the mark, so no extra field is needed. A mass noun never fills a
  plural slot. Plurals of material, abstract and time nouns are never used otherwise, so
  dropping one costs nothing.
- **Large nature is also a place** (`moon`, `sea`, `river`, `galaxy`), so `<Nouns> of the
  <place>` gives "Daughters of the Moon" without "Wolves of the Clover".
- **`plain` marks everyday things and places**, in the kinds field next to `object` or
  `place` (`suitcase suitcases | object plain`, `street streets | place plain`). It is a
  marker, not a ninth kind: a slot takes a plain noun only if it allows plain nouns, which
  only the slots after an adjective and the modifier in `<Noun> <Nouns>` do ("Motel
  Ghosts"). So a plain noun never comes before or after "of", after a verb, in "and the", or
  as the head of `<Noun> <Nouns>`. Evocative objects (`lantern`, `chalice`, `relic`,
  `hourglass`, `astrolabe`, `fiddle`) stay unmarked. About 80 nouns are plain.
- **Compounds come from two short lists and a rule**: the first part is one of 24 elemental
  nouns (`ash`, `fire`, `frost`, `iron`, `moon`, `star`, `storm`, `tide`, …), the second a
  creature of at most six letters and two syllables that starts with a consonant, or one of
  seven strong built places (`bridge`, `crypt`, `grave`, `hall`, `harbor`, `mill`, `tower`).
  No doubled letter at the seam, minus a short blocklist of compounds that spell a brand, a
  title or a scandal (`Firefox`, `Watergate`). This leaves about 1,800 compounds, all scanned
  by hand for slurs and known words across the seam; a change to the lists needs the same
  scan. The two short lists live in the code next to the rule; a test checks that each names
  a listed noun of the right kind.
- **Weights** favour the two-word shapes (70 of 100); compounds (4) and verb phrases (11) are
  rarer, because they stand out and misfire more.

**Consequences.** The noun format stays three fields and readable by hand: a reviewer lets a
noun follow "of" by leaving out its plural, and keeps it out of head positions by adding
`plain`. Whether an object is plain or evocative is a judgment call, checked by the sample
review in each PR. Compounds are less varied than before but read better; the blocklist only
catches what someone noticed.

## ADR-23: Sentence names come from verb forms, fixed pronouns and frames

**Context.** Many band names are short sentences ("While She Sleeps", "Oceans Ate Alaska",
"We Came as Romans", "Bring Me the Horizon", "As I Lay Dying", "Sleeping with Sirens", "A
Day to Remember"). The generator of ADR-21 and ADR-22 only builds noun phrases and
`<Verb> the <Noun>`, from verbs in their plain form (M5.5, #82). A sentence needs the other
forms of a verb, knows whether a verb takes an object, and must get agreement right: "While
She Sleep" or "We Sleeps" reads as a mistake, not as style.

**Decision.**

- **Verbs give their four forms and their uses** in `verbs.txt`:
  `sleep sleeps slept sleeping | intransitive | dreamy`. Forms are written out, so irregular
  verbs (`wake woke`, `sink sank`) need no rules. A verb is `transitive`, `intransitive` or
  both; `giving` marks the transitive verbs that read well with "me" and a place ("Send Me
  the Mountain"). A giving verb fills no plain transitive slot: its object is something
  handed over, which reads wrong with "the" alone ("Sisters Sent the Maze"). The plain form
  keeps serving `<Verb> the <Noun>`.
- **Pronouns and frame words are fixed data in the code**, not a word list: six subject
  pronouns (`I`, `We`, `You`, `They`, `She`, `He`), the frames' connectors (`While`, `As`,
  `as`, `with`, `to`, `Me`), two prepositions (`beyond`, `across`) and 20 time words for
  "A … to …" (`eon`, `lifetime`, `winter`, …). They are closed classes; a list file would
  invite words that break agreement or read flat ("A Noon to Fall", "An Overtime to Fall").
- **Eight sentence patterns** join the weighted table, 25 of the 100 weight. Each is a frame
  modelled on a real name's shape, not its words. A slot names a verb use and a form (plain,
  present, past, -ing); a present verb agrees with the pronoun before it, and the frames
  otherwise use past or -ing forms, which need no agreement. Transitive slots are always
  followed by an object; intransitive slots end the name or precede "as", "with" or a
  preposition. A frame needs an image, not just a clause: a bare "As They Arrived" reads
  plain, so the "As" frame ends in a place ("As They Wandered beyond the Meadow"). Objects
  of past and giving verbs are countable places, which carry the image best ("Monks Buried
  the Planet"), and "with" takes company, creatures or people ("Dreaming with Wizards").
- **Articles** are drawn as a placeholder and written `A` or `An` by the next word.
- **Well-known names a frame could spell exactly** ("While She Sleeps", "A Day to Remember",
  …) are on a short list; drawing one repeats the draw.

**Consequences.** Every name stays a pure function of the seed, but the pinned seeds change.
Adding a verb means writing its four forms and deciding its uses, which makes the verb list
slower to grow but grammar mistakes impossible by construction. The two-word shapes give up
weight (70 to 52) so sentences show up a few times in every ten names. The avoided-name list
only knows the names someone listed; the check itself still marks other taken names red.

## ADR-24: An included word may take any of its forms, is exempt from the mood, and never blocks a name

**Context.** ADR-21 gives generation a mood and a word to include, and asks that it always
return a name. Building it (M5.2, #77) raised four questions ADR-21 leaves open. A listed
word has several forms (`wolf`, `wolves`; `sleep`, `slept`, `sleeps`): which may the name
use? A listed word has its own moods (`wolf` is dark and folk): may it go into a `cosmic`
name? Some words only fit frames with no other content word (`sleeps` only fits "While He
Sleeps"), so no word of the mood can join them. And a word can hide inside another ("Wolf
and the Werewolves").

**Decision.**

- **Any form of a listed word, the typed one preferred.** A listed word goes into a slot that
  could have drawn it, in whichever of its forms that slot takes: `wolf` as "Wolf" or
  "Wolves", `sleep` as "Sleeps", "Slept" or "Sleeping". When the pattern has a slot for the
  form typed, that form gets half the draws. The first review showed that holding to the
  typed form gives too little variety: 14 of 20 "wolf" names were `<Adjective> Wolf`. The
  name's words mark the included word in the form shown, and Keep sends that form back.
- **The included word is exempt from the mood.** The visitor asked for it; the other words
  still follow the mood rule.
- **Three stages, each bounded.** First every rule; then, for a word whose frames leave no
  room, without "at least one word of the mood" (still no word of another mood); then a
  fallback `<Word> <Nouns>` whose noun carries the mood. Every stage has a fixed number of
  draws, so generation always ends. Every stage still redraws well-known names ("While She
  Sleeps").
- **No word inside another.** No form of one content word of a name may be contained in
  another content word ("Wolf and the Werewolves", "Star and the Starlings", "Moon" beside
  "Moonharbor"), for drawn and included words alike. Such a draw is redrawn.
- **An unknown word is written as typed**, with only its first letter raised, and only if
  that round-trips (the micro sign `µ` would otherwise become a Greek `Μ`).

**Consequences.** A kept word can come back in another form ("Wolves" from a kept "Wolf"),
which reads as the same word. The containment check is by letters, so it also rejects some
harmless pairs ("Ink" beside "Drinking"); those draws are simply redrawn. In a narrow mood, a
word with few places can give a name with no word of that mood besides the word itself.

## ADR-25: The generate endpoint validates mood and word through core, once, before the stream

**Context.** ADR-21 gives `GET /api/generate` the parameters `mood` and `word` and says invalid
values are a `400` before the stream starts. Building it (M5.3, #78) left open who judges the
values, what a present-but-empty parameter means, and how the words reach the page.

**Decision.**

- **Core judges, the server maps.** `mood` is parsed with `ubn_core::Mood` and `word` with
  `ubn_core::IncludedWord`; the server only turns their errors into API error codes
  (`unknown_mood`, `empty_word`, `word_too_long`, `word_not_letters`), with core's message.
  The endpoint has no rules of its own (ADR-2).
- **Validated once, used by every try.** The request is checked before the stream starts, so a
  bad value is an ordinary `400` JSON response and never a half-open stream. All tries of a
  request share the mood and the word; only the seed differs.
- **Missing is a default, present is checked.** No `mood` is `any` and no `word` is no word.
  `mood=` and `word=` (or blank) are errors, not defaults: a client that sends an empty value
  has a bug worth surfacing, and the page can simply omit what the visitor left empty.
- **Words on every attempt.** Each `attempt` event, whether it has a result or an error, has
  `words`: core's `NameWord` list (`text`, `keepable`, `included`) as it is. The server adds no
  meaning to it. Unknown query parameters are still ignored, as before.

**Consequences.** Clients get a stable machine-readable code per failure. A new mood is one
change in core, and the endpoint accepts it with no server change. A `400` costs no seed and
no check, so it doesn't count against the rate limit.

## ADR-26: The generator page keeps the setup in the URL and leaves every decision to the server

**Context.** ADR-21 gives the generator page a mood picker, a word to include and "Keep" on
the words of a name (M5.4, #79). Left open: where the setup lives, when the URL changes, and
how much the page may know about words.

**Decision.**

- **The URL holds the setup, and is written when a generation starts.** `/generate?mood=&word=`
  fills the controls when the page opens (and when the visitor goes back or forward) but never
  starts a generation by itself: a shared link shouldn't cost three checks per visitor. Starting
  one replaces the history entry with the setup's URL (no new entry per click). The query uses
  the same rule as the API request: `mood` is left out for Any and `word` when blank, so the
  page never sends an empty value (ADR-25). An unknown `mood` in the URL is Any; a word in the
  URL is not checked by the page, the server judges it when the visitor generates.
- **Keep is the same request with another word.** It sets the field to the word's text, keeps
  the mood and generates again. It is offered exactly on the words with `keepable: true`; the
  page has no list of frame words and does no matching (ADR-2).
- **Errors by the field.** A `400` with `unknown_mood` is shown by the mood picker, any other
  400 code but `bad_query` by the word field, with the server's message (ADR-25). `bad_query`
  can't come from the page and is shown as a general failure.

**Consequences.** A bad word in a shared link shows its error only after "Generate", with the
server's wording, and the page has no copy of the word rules. A new mood needs an entry in the
page's mood list as well as in core; the page falls back to Any for one it doesn't know.

## ADR-27: Words come from a filtered dictionary import, and a pattern choice replaces the moods

**Context.** After M5 the generator draws from about 1,400 hand-written words (ADR-21, ADR-22,
ADR-23). The maintainer finds the vocabulary too basic and wants more patterns. Writing and
tagging words by hand doesn't scale to the size and range wanted, and the moods only work
because every word was tagged by hand. The maintainer chose to take the words from a real
dictionary, to drop the moods, and to let the visitor choose the pattern instead.

**Decision.**

- **The words come from Open English WordNet**, a maintained, openly licensed (CC BY 4.0)
  English dictionary that gives each word its part of speech and a semantic category. A
  pinned release is imported **once, at development time**, by a tool in its own workspace
  crate (`crates/wordlist`, a binary). The tool writes the word lists in the format of
  ADR-21, and the lists are committed. Core still compiles them in and never reads a
  dictionary or the network (ADR-2). Regenerating the lists is a deliberate change to the
  committed files, reviewed by samples like any word change.
- **The hand-written lists are replaced, not extended.** Every adjective, noun and verb comes
  from the import. What stays fixed data in the code is grammar, not vocabulary: the
  pronouns, connectors and prepositions the patterns spell (ADR-23), and short closed lists
  such as numbers.
- **The tool maps the dictionary onto the generator's tags.** Noun kinds come from WordNet's
  categories (animal to creature, person to person, artifact to object, location to place,
  substance to material, time to time, and so on). Verb uses come from WordNet's verb frames
  (takes an object, takes none, gives something to somebody). The forms (plurals, verb forms)
  come from WordNet's irregular forms plus spelling rules in the tool, so the committed lists
  still have every form written out and core still has no spelling rules. Where WordNet has no
  answer (mass or countable, the "plain" marker of ADR-22), the tool uses a rule chosen in
  M6.2 and checked by samples.
- **Filters decide quality.** A dictionary has tens of thousands of words, most of them wrong
  for a band name. The tool keeps one-word entries of plain letters within a length range and
  a word-frequency band (common enough to be read at a glance, not so common that they're
  dull), drops whole categories (body, medicine, law, commerce and similar), and drops every
  word on a committed, hand-written **blocklist** (slurs, profanity, drugs, violence against
  people and the exclusions of ADR-21). The frequency source is chosen in M6.2, with a license
  that allows committing the derived lists. The goal is several thousand words per part of
  speech, each list reviewed by samples.
- **The moods are removed** from the word lists, from `ubn_core`'s options, from the API
  (`mood` becomes an unknown parameter and is ignored, so old shared links still open) and from
  the page. A mood can't be derived from a dictionary entry well enough to be useful.
- **The visitor may choose the pattern.** Every pattern gets a stable id and a label with an
  example. `ubn_core` takes an optional pattern; `GET /api/generate?pattern=<id>&word=<word>`
  passes it, and `GET /api/patterns` lists the ids, labels and examples, so the page has no
  copy of the table (unlike the moods, ADR-26). Without a pattern, one is drawn by weight as
  today. A visitor chooses from the fixed table; free composition of slots is out of scope,
  since agreement (plurals, verb forms, articles) is only right for shapes the table defines.
- **More patterns and word kinds.** The import also makes adverbs available, and closed lists
  add numbers and possessives, for new shapes such as `<Adjective> as <Mass>`,
  `<Number> <Nouns>`, `<Noun>'s <Nouns>` and `The <Noun> Is <Adjective>`. The two-word shapes'
  share of the weights shrinks as the table grows.

**Consequences.** The vocabulary grows by an order of magnitude without hand tagging, at the
price of less control over each word: misfires are fought with filters, the blocklist and
sample review rather than by writing every word. Seeds give different names than in v0.4.0.
The repo carries derived dictionary data, so CC BY 4.0 attribution goes into the word list
headers and the README. A chosen pattern plus an included word can conflict (a pattern with no
slot the word fits); the rule is set in M6.4 and, since it can be judged before any try, it
can be a `400` rather than a silently ignored word. Supersedes in part ADR-21 (hand-written
lists, moods), ADR-24 (the mood exemption), ADR-25 (the `mood` parameter) and ADR-26 (the mood
picker); the rest of those stands.

## ADR-28: The word lists are generated from WordNet and SCOWL by a tool with a category table, rules and a blocklist

**Context.** ADR-27 moves the vocabulary from hand-written lists to a filtered Open English
WordNet import and leaves the details to this item (M6.2): the frequency source, the mapping
of WordNet's categories to kinds and uses, the rule for mass and plain nouns, and the filters.
Running the tool on the whole dictionary first showed what a filter must do. WordNet files
`ghost` under mental images, `fire` and `thunder` under events, `water` under chemistry, its
first sense of `bank` is a slope and of `moon` "any object resembling a moon"; every second
word is a job (`accountant`), a body part, a food, a chemical, a legal term or a slur; and the
verbs include dozens made from nouns (`submarine`, `peroxide`).

**Decision.**

- **Sources and pins.** `crates/wordlist` (a binary, no part of core) reads two downloads whose
  versions and checksums are in the tool. *Open English WordNet 2026*
  (`english-wordnet-2026.xml.gz`, SHA-256 `4be64823834af267cb311995bcd46fca7a64f1c7d5b5f21c3fd747f78b861c5c`,
  CC BY 4.0) gives words, categories, verb frames, forms and the taxonomy. *SCOWL 2020.12.07*
  (`scowl-2020.12.07.tar.gz` from SourceForge, SHA-256 `5587667caa20c4891390c2d42dbb4d5c4c3f41bee77af1457ece3ba23fb859cc`,
  an MIT-like license: copy, modify and distribute with the copyright notice kept) gives the
  frequency band. The tool refuses other releases. The dictionaries are not committed; the
  generated lists are, each with a header that says so, names the command and the sources and
  carries the CC BY 4.0 attribution; the README credits both. Tests use an excerpt of WordNet in
  `crates/wordlist/tests/fixtures` (CC BY 4.0, attribution in its header) and never the network.
- **Why SCOWL for frequency.** The licenses of the alternatives did not allow committing
  derived lists without conditions: the Leipzig corpora are CC BY-NC, wordfreq's data and the
  OpenSubtitles frequency lists are CC BY-SA (share-alike on a derived file is unclear), Peter
  Norvig's counts are Google data under no stated license, and COCA is commercial. SCOWL's
  copyright notice is the only condition. Its price is precision: SCOWL's *level* (10, 20, 35,
  40, 50, …) says in how many source dictionaries a word is and how common it is, not its rank,
  so the band is coarse. That is made up by the semantic filters below.
- **Frequency band.** SCOWL levels 20 to 35 (10 to 40 for nouns). Level 10 is the thousand most
  common words, dull in a name (`thing`, `look`), so adjectives, verbs and nouns start at 20.
  Exceptions, because a common word is not dull for these: nouns of main kind creature, nature,
  material or time (`wolf`, `moon`, `fire`, `winter`) and verbs of motion, the body and
  feeling (`sleep`, `fall`, `weep`) may be at level 10. Nouns may reach level 40, to make up
  for the filters. Every form of a word must be a word of SCOWL (up to level 80) too, which
  also drops British spellings.
- **Single word, letters, length.** Lemma of 3 to 12 lowercase ASCII letters, one word, no
  capital: proper nouns are out by this alone.
- **Senses.** The most common sense (the first, as OEWN orders them) must survive every filter
  or the word is dropped (a body-part noun with a rare artifact sense stays dropped). Nouns get
  their kinds from that sense alone: reading further senses added more noise than kinds
  (`barrel` a place, `squirrel` a material). Verbs take the uses of the frames of their first
  three senses that survive.
- **Excluded nouns, by class:** below foreigner or ethnic group (terms like `gringo`), and the
  places of poverty or oppression below ghetto, slum, sweatshop, prison, penal institution or
  brothel. Slang for people read off the person nouns by hand (`fag`, `untouchable`, `hobo`,
  `vagrant`, `geezer`, `geek`, `buster`; round 2 also `limper` and `striptease`) is on the blocklist. Adjectives defined as fat, thin,
  ugly or misshapen (`flabby`) are left out; adjectives for the mind (`paranoid`) and religious
  objects (`crucifix`) stay.
- **Excluded for every part of speech:** a definition that starts with a label for slang,
  vulgar, offensive, derogatory, informal, dated or regional use, a trademark or the military;
  and a sense in the domain of law, medicine, anatomy, physiology, psychiatry, economics,
  finance, business, computing, linguistics, mathematics, statistics, logic, chemistry,
  genetics, physics, electronics, sport, the military, pharmacology, surgery or religion
  (WordNet's `domain_topic`).
- **Noun kinds** come from the sense's lexicographer file, with the taxonomy (the hypernym
  chain) narrowing what the file is too broad for:

  | WordNet file | Kind | Narrowed by |
  |---|---|---|
  | `noun.animal` | creature | must be an animal |
  | `noun.person` | person | must be below one of 38 evocative families (traveler, wayfarer, religious person, entertainer, poet, artist, occultist, sailor, ruler, noble, outcast, orphan, widow, hunter, hero, saint, visionary, imaginary or supernatural being, spirit, juvenile, woman, man, hermit, lover, exile, rebel, musician, …) |
  | `noun.artifact` | object, and place below structure, building, way, room or area | evocative (instruments, jewelry, lamps, bells, mirrors, ships, towers, castles, temples, bridges, …) or an everyday thing (clothing, furniture, vehicles, tools, toys, buildings, ways, rooms, shops); other artifacts are left out |
  | `noun.location` | place | none |
  | `noun.object` | nature, and place below body of water, geological formation, land, celestial body or forest | none |
  | `noun.plant` | nature | not a food crop (vegetables, fruit, nuts, cereals) |
  | `noun.phenomenon` | nature | below natural phenomenon, weather, precipitation, wind, light, fire, vapor or cloud |
  | `noun.substance` | material | not chemistry, biology or an animal part (compounds, proteins, vitamins, fur, leather, …) |
  | `noun.time` | time | below time period, time of day, cosmic or geological time, time unit, time interval or point in time |
  | `noun.feeling` | abstract | none |

  Left out are `noun.Tops`, `body`, `food`, `group` (institutions, peoples), `possession`
  (money), `quantity`, `relation`, `process`, `shape`, and also `act`, `event`, `communication`,
  `cognition`, `state`, `attribute` and `motive`: their words read as reports (`acreage`,
  `arrears`, `carnage`), and only `feeling` stayed clean in the samples. Nouns below weapon,
  drug, disease, injury, bodily fluid, sexual activity, money, crime, lawyer, doctor and a few
  more families are left out too.
- **Mass and countable.** WordNet has no countability. A noun is a **mass noun** (written
  without a plural, ADR-22) when it is a material, a feeling, a weather or light phenomenon
  other than a storm, wave, flood or wind, or a time of day or a cosmic or geological time
  (`midnight`, `dusk`, `eon`, `equinox`); everything else is countable and gets a plural. A
  noun whose plural is its singular (`sheep`, `deer`, `swine`, `moose`, `salmon`, listed in the tool) drops
  out, though SCOWL knows `swines`; for `tuba`, `iris` and `stigma` the regular plural wins over the
  learned one WordNet lists. Every plural is checked to be a SCOWL word.
- **Plain.** An artifact is `plain` unless it sits below an evocative family (the list above,
  kept in `rules.rs`); so an unrecognized artifact is never the head of a phrase, and
  `Suitcases of the Crypt` cannot happen. Places from `noun.location` and natural objects are
  not plain; a time is plain below weekday, weekend, day of the week or holiday. Kept in the
  format: the samples read worse without it.
- **Verbs** need an object-taking frame to be `transitive` (`Somebody ----s something`,
  `Something ----s something`), a bare one to be `intransitive` (`Somebody ----s`,
  `Something ----s`), and the frames `Somebody ----s somebody something` or `Somebody ----s
  something to somebody` to be `giving`. Verbs of the body, eating, buying and selling, being
  and having, weather, contest, social life and thought (`verb.body`'s gross entries are on the
  blocklist) are left out, as are verbs ending in `-ize`, `-ise`, `-ify` or `-ate` and verbs
  whose first sense is defined as "apply …", "provide …", "cover …", "make into …" and the like
  (made from a noun).
- **Adjectives** are `adj.all` only (no pertainyms such as `agricultural`), without participle
  and report endings (`-ed`, `-ing`, `-able`, `-ible`, `-ive`, `-ical`, `-ular`, `-ary`, `-th`).
- **Forms.** WordNet lists the irregular forms (`wolves`, `stopped`, `stopping`, `gave given`);
  the tool adds the spelling rules (`-s`, `-es`, `-ies`, `-ed`, `-ied`, `-ing`, dropped `e`), a
  table of the strong verbs' simple pasts (WordNet lists `gave` and `given` alphabetically, not
  by tense), and keeps the first candidate that SCOWL knows. The lists write every form out, so
  core has no spelling rules.
- **Blocklist.** `crates/wordlist/blocklist.txt` is hand-written: one lowercase word per line,
  or `n:`, `v:` or `a:` before it for one part of speech. The word exclusions of ADR-21 (black,
  white, grey, proud, pure, holy, savage, tribal, dead, burning, red, yellow, brown) are lifted:
  they come through if the other filters let them. It holds slurs and insults, slang for ethnic,
  national or religious groups (`gringo`, `fag`), profanity and sex words, drugs and
  drinking, hate-group code words, Holocaust and lynching references, numbers (back in M6.3 as a closed list), and the words that samples showed as noise.
  A word matches as a lemma or as any form. Core's tests read the same file and fail if any
  entry is in a list.
  Core keeps one rule for the colours (black, white, grey, gray, red, yellow, brown): the generator
  never puts one directly before a person noun, as an adjective or as the word to include
  ("White Brothers" is out, "Red Ravens" is fine), and draws again; the colours are fixed data in
  `crates/core`. Today the filters leave the colours out of the lists anyway (frequency band,
  category), so the rule matters for a typed word and for later list changes.
  Round 2 lifted the blocklist for mental health and disability words (lunatic, crazy, insane,
  mad, lame, dumb, dying), religious and occult words (angel, devil, demon, satan, hell, god,
  prophet, martyr), weapons (sword, blade, axe, dagger, knife, hammer, gun, rifle, bullet, bomb),
  `heretic`, `blood` and `soil`; the tool's own category filters still decide whether they
  come through. Core never lets `blood` and `soil` meet in one name (a redraw like the colour
  rule, plus "blood and soil" in `AVOIDED_NAMES`).
- **Pins.** `crates/wordlist/keep.txt` holds about 45 nouns, tagged by hand in the list format,
  that WordNet files under categories the tool leaves out but that band names are made of
  (`ghost`, `fire`, `fog`, `thunder`, `water`, `dream`, `echo`, `silence`, `moon`, and the
  compound parts `gold`, `rust`, `salt`, `thorn`, `tide`, `bridge`, `hall`, `grave`). Each must
  still be a noun of WordNet, a word of SCOWL in every form, with the plural the rules make, and
  not blocked, or the tool stops. This is the one place where words are tagged by hand;
  the rest of the vocabulary comes from the dictionary.
- **Fixed data in the code that named listed words.** The compounds' first parts and the "A …
  to …" time words (ADR-22, ADR-23) must be listed nouns. `bone` is a body part (WordNet) and
  `dusk` and `night` are times, not nature or material, so the compound firsts `bone`, `dusk`
  and `night` became `ice`, `mist` and `sky`; `epoch` has no plural in SCOWL and `solstice` is
  outside the band, so they became `evening` and `morning`. Nothing else in the code changed.
- **Sizes.** 2,152 adjectives, 1,711 nouns (261 creature, 137 person, 390 object, 300 place,
  390 nature, 133 material, 209 abstract, 76 time, 246 plain, 428 mass) and 1,688 verbs (1,247
  transitive, 926 intransitive, 32 giving). Fewer than "several thousand" for nouns: the
  filters above cost more than the coarse frequency band can give back.

**Consequences.** The vocabulary is about three times that of the hand-written lists, with
every word traceable to a dictionary sense and no hand tagging except the pins. The quality
depends on the filters, and SCOWL's coarse levels cannot tell `chalice` from `bung`; the
blocklist (and a few hundred noun-specific entries in it) carries what categories cannot. A
regenerated list is a reviewed change like any word change: a new WordNet or SCOWL release
means new pinned versions and checksums in the tool, a new run and new samples. Seeds give
different names. Supersedes in part ADR-22 (the hand-chosen compound parts and the hand-tagged
plain nouns) and the list sizes of SPEC §6.5.

## ADR-29: New shapes spell fixed words and punctuation in the slot, and the word to include never takes a punctuated one

**Context.** M6.3 adds nine patterns (ADR-27): `<Adjective> as <Mass>`, `<Number> <Nouns>`,
`<Noun>'s <Nouns>`, `<Nouns> in <Mass>`, `Children of the <Noun>`, `No <Nouns>`,
`<Adjective>, <Adjective> <Nouns>`, `The <Noun> Is <Adjective>` and `<Adverb> <Verb>ing`. Two
of them put punctuation inside a name, which the name rules (§7) and the page's Keep button
have to cope with.

**Decision.**

- **Name rules unchanged.** `BandName::parse` accepts any text up to 100 characters with a
  letter or digit, and normalization drops punctuation (SPEC §4.1), so `Saturn's Orchards` is
  `saturns orchards` and `Cold, Dark Wolves` is `cold dark wolves`: one key word per written
  word. No shape was dropped for a name-rule reason; a test pins both keys.
- **Punctuation belongs to the slot, not the word.** A possessive slot and a comma-adjective
  slot write `'s` or `,` after their word. The word itself stays a plain list word, so the
  checks that read words (repeated words, a word inside another, the colour rule) are unchanged.
- **Such a word is never the included word and never `keepable`.** The word to include is
  letters only (SPEC §6.5, M5.1), so `Wolf's` cannot be sent back by Keep, and the included
  word is never put in a slot that writes punctuation (the pattern is then not drawn for it,
  or the word goes into the other adjective slot). An unknown word goes only in front of a noun,
  not after `Is` or `as`.
- **Adverbs** are manner adverbs ending in `ly` (WordNet's `adv.manner`), filtered like
  adjectives: the other adverbs are degree, time and place words, or clipped nouns and
  musical terms (`very`, `often`, `piano`, `flop`). `adverbs.txt` has about 440 words.
- **Closed lists in core:** twelve numbers, and the words `as`, `in`, `Is`, `No`, `Children`.
  "Children of the Corn" joins the avoided names.
- **Two comparison shapes are limited by kind.** The mass noun of `<Adjective> as <Mass>` and
  `<Nouns> in <Mass>` is a material or a kind of weather (and a time for `as`): feelings gave
  names like "Skimpy as Boredom". The subject of `The <Noun> Is <Adjective>` is never a person,
  so no colour is said of one.
- **Weights.** The plain two-word shapes fall from 30 to 18 of 100; the nine new shapes carry 30.

**Consequences.** Seeds give different names than before. The page needs no change: a word
with punctuation has `keepable: false`. A possessor or a comma word can't be kept from the
page; the visitor types it.

## ADR-30: Adjectives carry classes, and a slot pairs an adjective only with a noun it suits

**Context.** Adjectives were the only word list without tags, so any of the 2,151 adjectives
could go with any noun: "Runny Snipe", "Resistant Timer", "Gummy Goldfishes", "Skinny as Grit",
"Sovereign as Copper". Bookish words ("Axiomatic", "Inveterate", "Contingent") got through the
filters of ADR-28 for lack of any other test. M6.6 tags each adjective with what it describes
and lets a slot take only nouns the adjective suits.

**Decision.**

- **Format.** `adjectives.txt` is `word | classes`, one or more of nine classes, in a fixed order:
  `light` (colour and brightness: pale, golden, dim), `temperature` (cold, frozen), `texture`
  (surface and substance: rocky, foamy, brittle), `sound` (quiet, silent), `age` (time and
  decay: ancient, young), `size` (size and shape: tiny, vast, crooked), `mood` (feeling and
  atmosphere: lonely, mellow, restless), `character` (temperament and conduct: rebellious, nosy,
  graceless) and `sacred` (holy and profane: hallowed, blasphemous). Core rejects an unknown
  class and an adjective without one. An adjective that gets no class is not in the list.
- **Fit table, in core next to `fits`**, so the lists stay plain data. An adjective fits a noun
  when one of its classes allows one of the noun's kinds; a plain noun counts by its kind.

  | Class | Fits nouns of kind |
  |---|---|
  | light, temperature | creature, object, place, nature, material, time |
  | size | creature, object, place, nature |
  | texture | object, place, nature, material |
  | sound | creature, person, object, place, nature, time |
  | age | every kind |
  | mood | person, creature, place, nature, time, abstract |
  | character | person, creature |
  | sacred | person, object, place, abstract |

  `age` fits everything: time and decay can be said of anything. `character` fits only what has a
  will. `mood` leaves out objects and materials, `texture` and `size` leave out people. The table
  is the issue's starting point; samples did not call for a change.
- **Every adjective slot applies the table.** The adjective and noun shapes, both adjectives of
  `<Adjective>, <Adjective> <Nouns>` (which must also share no class: "Cold, Dark Wolves", not
  "Pale, Golden Wolves"), and `The <Noun> Is <Adjective>`. The adjective of `<Adjective> as <Mass>`
  is a new slot, `Sensory`: it has a class among light, temperature, texture and sound, and fits
  by those classes alone ("Cold as Iron", "Pale as Midnight"; not "Dramatic as Carbon").
- **The pool is narrowed, not rejected.** Slots are drawn left to right, with the word to include
  put in first. A word drawn for a slot is picked from the words that fit what is already
  known: the noun a drawn adjective describes, or the adjectives that describe a drawn noun
  (`described_slot` finds the noun of an adjective slot: the next noun slot, or the one before it
  in "The Harbor Is Quiet"). No draw is thrown away for a pair that does not fit.
- **Word to include.** A listed adjective keeps its classes and the other words fit it, a listed
  noun gets adjectives that fit it, and an unknown word has no class, so it fits any noun and
  leaves the other comma adjective free, as before. The fallback takes only nouns that fit a
  listed adjective (or the random adjective it drew). The colour rule (`SKIN_COLOURS`, ADR-28)
  is unchanged.
- **Tool: three sources, strongest first.** The adjective's classes come from its first sense,
  as the other lists do.
  1. `adjective-classes.txt`, written by hand, `word | classes | reason`, a reason on every line.
     It sets or overrides a word's classes, and `none` instead of classes leaves the word out.
     Like `keep.txt` it is checked against the dictionary: its word must be an adjective the
     tool keeps, or the tool stops, so a line never goes stale.
  2. The `attribute` relation of the sense's synset (`cold` is a value of `temperature`),
     through `similar` to its head for a satellite (`tiny` through `small` to `size`). A table of
     attribute nouns in `rules.rs` maps them to classes. Pride and emotionality (proud, vain,
     stolid) map to `character`, not `mood`: they say how someone is, not how a place feels.
  3. Keywords in the definition (a table in `rules.rs`): whole words, only the clause before the
     first `;`, without brackets, the two classes whose words come first. The table is short on
     purpose, because a wrong class lets an adjective stand beside a noun it does not suit,
     while a missing one only leaves the word out.

  An adjective with no class from any source is left out. `--explain` shows the classes and
  where each came from. Hand lines win over the other two because the point of the file is to
  correct them, which departs from the order of the issue (attribute first).
- **Sizes.** 844 adjectives, down from 2,151: 300 got their classes from the attribute, 177
  from keywords and 367 from the hand file, which also leaves out 129 words the other sources
  class (bookish, a noun, a musical direction, a word about bodies). By class: light 106,
  temperature 20, texture 125, sound 29, age 47, size 61, mood 180, character 272, sacred 42;
  38 have two classes. Body shapes (`stocky`, `lanky`, `rotund`) are left out by hand like the
  body words of ADR-28.

**Consequences.** Seeds give different names than before. Names hang together by construction:
the same pool for every pattern, no filtering after the draw. About 1,300 adjectives went: the
words WordNet gives no attribute or keyword to are mostly the bookish and technical ones the
issue named, but also a few good ones (`lonely`, `stormy`, `misty`), which the hand file
restores. The hand file is the part to review when WordNet changes. The temperature class is
the thinnest (20 words), because the plainest words (`cold`, `hot`, `warm`) are more common
than the frequency band allows. A word that fits no noun a slot allows cannot be drawn in that
slot; every class fits some kind a slot asks for, so no slot runs empty. New patterns (M6.4,
M8.1) say which slot describes which noun in the same way, and M8.2 (word scores) can weight
within the classes.

Supersedes in part ADR-28 (the adjective list has a class on every line, and the pinned nouns
are no longer the only hand-made word data) and the adjective count of ADR-28.

## ADR-31: Possessives take creatures and persons, `giving` comes from a hand list, and rare plurals are dropped

**Context.** Samples of the M6 generator showed three kinds of name that read wrong every time
(M6.7): possessives on places ("Hillside's Oilfields", "Tributary's Giraffes"), giving verbs that
cannot hand anything over ("Beam Me the Coast", "Relay Me the Hillside"; the list also had
airmail, cable, affix and append) and plurals nobody uses ("Twelve Cosmoses", "Two Countrysides",
"Livestocks of Disquiet").

**Decision.**

- **Possessive.** `<Noun>'s <Nouns>` takes a countable creature or person as the owner, nothing
  else. Large nature (`sea`, `river`, `valley`) was already also a place, and the nature nouns that
  are not places are plants, weather and scraps (`orchid`, `storm`, `stump`, `sliver`, `greenery`).
  In 957 possessive names of 20,000 seeds the plants and the weather read well about as often as
  not ("Orchid's Pendants", "Sycamore's Tabbies" against "Stump's Flashlights", "Sliver's
  Stopovers", "Greenery's Bassoons"), and a rule by word would need a new tag for little gain,
  so no nature noun stays. The owned noun (creature, person, object, place, nature) is unchanged.
- **`giving` from a list.** The tool's `GIVING_VERBS` (`crates/wordlist/src/rules.rs`) names the
  verbs that read well in `<Verb> Me the <Place>`: bring, give, show, send, tell, sing, hand,
  lend, offer, teach, grant, fetch, read, write. Only they get `giving` (and so `transitive`),
  whether or not WordNet has a giving frame for them (`bring` and `sing` have none in their first
  senses). A listed verb skips the frequency floor and the verb files left out in ADR-28, which
  would drop most of them (`give` and `lend` are possession, `tell` and `teach` common). Any other
  verb with a giving frame (`convey`, `leak`, `forgive`, `smile`) keeps `transitive` and its other
  uses and loses `giving`. 32 giving verbs became 14. A giving verb still fills only the giving
  and intransitive slots (ADR-27), so `give` and `show` appear nowhere else as plain transitive
  verbs. Core's test keeps a copy of the list.
- **Rare plurals.** A plural that SCOWL rates above level 40 is dropped and the noun is written
  without one, as a mass noun (`livestock`, `furniture`, `wartime`, `suburbia`). SCOWL's
  levels are 10, 20, 35, 40, 50, 55, 60, 70, 80: up to 40 hold the plurals people write
  (`painters`, `surfers`, `bagpipes`, `chimpanzees`); from 50 on are the rare ones (`aardvarks`,
  `seers`, `jackdaws`, `mongooses`, `pollens`). A cut at 35 would have dropped 207 more, the plurals of `painters` and `surfers`. A blocked plural still blocks the word. Pinned nouns (`keep.txt`) keep the plural they
  are written with (`wraiths`). The level is too coarse for `cosmoses` and `countrysides`, which
  SCOWL rates 35 like `lanterns`, so `NO_PLURAL` lists 7 such nouns by hand. Together 87 nouns lost their plural.
  A noun without a plural moves into the mass slots of `as`, `in` and `of`, which showed that many
  of these words are no good there: adjectives and clipped or technical words in noun form
  ("Ghosts in Everlasting", "Straw as Flamboyant", "Muddy as Sallow", "Homemakers of the Holy",
  "Fountains of Pubescence"). 30 of the 87 went to the blocklist as nouns (`everlasting`,
  `flamboyant`, `ornamental`, `sallow`, `madder`, `thrift`, `pubescence`, `midstream`,
  `bittersweet`, `inessential`, `holy`, `dying`, `strapless`, `modeling`, `fuzz`, `macrocosm`,
  `suburbia`, `leisure`, and a few more) and are in no list; 57 stay as mass nouns (`pollen`,
  `wartime`, `cosmos`, `bedrock`, `greenery`, `heather`, `daylight`, `prehistory`).

**Consequences.** Seeds give different names than before. 57 more nouns are mass nouns (484, from
427; 1,678 nouns in all, from 1,708), which gives them places the slots for plurals never had: "Wolves in Cosmos", "Cold as
Bedrock", "Lanterns of Wartime". A creature or person without a plural fills only the singular
slots ("Pale Wraith", never "Wraiths"). `GIVING_VERBS` and `NO_PLURAL` are hand-made word data
next to the blocklist and the adjective classes (ADR-30) and are what to review when the
dictionaries change.

## ADR-32: A chosen pattern is always used, and a word that cannot go into it is refused before the stream

**Context.** ADR-27 replaced the moods with a choice of pattern. Building it (M6.4, #92) left
open what a pattern id is, what happens when the visitor's word fits none of the pattern's slots,
and how a chosen pattern can be sure of giving a name: the generator tries a bounded number of
draws and, without a pattern, falls back to `<Word> <Nouns>` when they fail. A fallback would
silently turn a chosen shape into another one.

**Decision.**

- **Ids.** Every pattern has an id (short, kebab-case, lowercase: `adjective-noun`,
  `nouns-of-mass`, `verb-me-the-noun`), a short English label and an example name of its shape.
  The ids are part of the API and of page URLs (M6.5) and do not change; a test pins all 28 in
  table order. `GET /api/patterns` lists id, label and example in table order. The weight stays
  in core.
- **Missing is a default, present is checked** (as ADR-25). No `pattern` draws the pattern by
  weight, as before, and every name is unchanged for the same seed and word (pinned by tests).
  `pattern=` or a blank one is `400 empty_pattern`; an id that is not in the table, in any other
  case or spelling, is `400 unknown_pattern`. Core parses (`PatternId`), the server maps.
- **The word-fit rule.** With a pattern and a word, core decides before any try, for every
  seed, whether the word can go into the pattern:
  - a **listed** word, in any of its forms, fits when a slot of the pattern could have drawn it
    by the rules of ADR-24 and ADR-30: the slot's part of speech, kinds and countability, the
    verb's use and form, and, for an adjective, the noun the slot describes. A slot that writes
    punctuation after its word (`Wolf's`, `Cold,`) never takes it (ADR-29);
  - an **unknown** word (and a listed one that fits no slot of any pattern, as without a pattern)
    fits when the pattern has a modifier slot directly in front of a noun (the adjective of an
    adjective pattern, or the first noun of `<Noun> <Nouns>`), never after `Is` or `as`, as
    without a pattern (ADR-29);
  - otherwise the request is `400 word_does_not_fit`, with no stream and no check. The word is
    never dropped silently. `compound`, `no-nouns` and the sentence patterns with no noun slot
    refuse most words; the page (M6.5) can offer them all and show the server's message.
  The judgement is in core (`GenerateOptions::check`); the server only maps `GenerateError`
  to the code, as ADR-25 does for the word errors.
- **A chosen pattern gives a name, whatever the seed.** The stage that draws the pattern by
  weight is skipped, and so is the fallback. Instead core searches for a **witness** first: the
  first success of one draw each for the fixed seeds 0, 1, 2, … (at most 500), independent of the
  request's seed. No witness means `word_does_not_fit`, so the word fits for every seed or for
  none, and `check` and `generate_with` agree. The seed then gets 100 random draws, and the name
  is the witness only if all of them fail. Names stay a pure function of seed and options.
  Over every form of every word of the lists and all 28 patterns, 85,797 combinations have a
  slot; all of them have a witness in the first seeds (a test checks every one, with no random
  draw at all), and in a one-off run 20 seeds each never needed it. The witness is a guard for lists that change, not a
  path names usually take.

**Consequences.** `generate_with` returns a `Result`; only a chosen pattern with a word can be
an `Err`. The API has a new endpoint and three new error codes (`empty_pattern`,
`unknown_pattern`, `word_does_not_fit`). A pattern with a word costs the witness search (one
draw almost always) on every request, for the check, and again in each try. A pattern the word
cannot go into is found out by the request, not by a failed try. When patterns become data
(M8) the ids move into that data and stay as they are.

## ADR-33: Availability is its own section, never a verdict input, and every platform plugs into one check trait

**Context.** M7 adds whether the name is free online: a domain (M7.1), Bandcamp (M7.2) and
Instagram, TikTok and YouTube handles (M7.3), shown by M7.4. That is a different kind of fact
from an artist that already uses the name (ADR-3 put it in v4 for that reason). It has no
candidates and no matches, and a taken domain says nothing about whether a band by that name
exists. The checks also fail often (a registry that is slow or limits us), so they must not
make a check worse.

**Decision.**

- **Not a verdict input.** Whether a handle is free never changes the verdict, its confidence,
  `based_on` or `unavailable`. The verdict and the summary are computed from the sources alone,
  as before. A check whose domain lookups all failed is still complete: `availability` says
  `unknown` and nothing else changes.
- **The model, in `ubn_core`** (pure data, `availability.rs`), separate from `Candidate`:
  `Availability { platform, handle, url, status }`. `status` is `free`, `taken` or
  `unknown` with a `reason` (`timeout`, `rate_limited` or `error`), an enum, so an unknown
  without a reason cannot exist and a reason on a known one cannot. It serializes flat
  (`"status": "unknown", "reason": "timeout"`). `handle` is what was checked as shown to the
  user: the whole domain (`blackbird.com`) for a domain, the bare handle for an account.
  `(platform, handle)` is the cache key. `url` is where it lives, also for a free handle (where
  it would be); a page may choose not to link a free one.
- **`Platform` is an enum** (`domain`, `bandcamp`, `instagram`, `tiktok`, `youtube`), not a
  string id, with stable lowercase strings like `SourceId`. All five exist from the start, so
  the strings the API and M7.4's labels use are fixed now, and M7.2 and M7.3 add no variant;
  only M7.1 uses `domain`. A platform that comes later adds a variant (and a label in the
  page) by decision, which is what we want: a typo in a string id would be a silent bug.
- **The handle is a core decision** (`ubn_core::handle`): the compact key of the normalized
  name (SPEC §4.1) when it is only lowercase ASCII letters and digits and at most 63
  characters, a valid DNS label (no hyphen to misplace). Diacritics are already gone by
  normalization (`Motörhead` → `motorhead`). **No usable handle** means a name with any other
  letter left (`Мотор`, `東京`, `Straße`, `Мотор Band`), or one over 63 characters: then **no
  availability entries are produced** (an empty array), not `unknown` ones. Dropping the
  non-ASCII letters would check another name (`Мотор Band` → `band`), IDN and punycode are out
  of scope, and an `unknown` for a handle that doesn't exist would say "we tried" about
  something never tried. A platform with a shorter limit (Instagram: 30) applies it in its own
  check, which then lists no target.
- **A separate trait for the checks.** `AvailabilityCheck` in `crates/sources` is not a
  `Source` (it returns availability, not candidates): `targets(name)` says what to look up
  (pure, in display order, empty without a handle), `check(target)` returns a status and never
  fails. The server holds `Vec<Arc<dyn AvailabilityCheck>>` and is generic over it: M7.2 and
  M7.3 implement the trait and are added to the list, with no change to the server's
  orchestration, the cache or the API shape.
- **Domains over RDAP** (`Rdap`, `crates/sources/src/rdap.rs`): registered (`200` with a
  domain object) is `taken`, not found (`404`) is `free`, `429` is `unknown`/`rate_limited`, a
  timeout is `unknown`/`timeout`, and anything else (5xx, a network error, a `200` that is not
  a domain object) is `unknown`/`error`. The body of a `404` is never read: Verisign's is empty
  and its connection ends without a TLS `close_notify`, which reqwest reports as an error.
  The registry of each TLD comes from a table in the code copied from the IANA RDAP bootstrap
  file (`https://data.iana.org/rdap/dns.json`, publication of 2 December 2026), not fetched at
  run time: no extra request, no extra failure mode, and a fixed set of hosts the server
  talks to. The table has `audio`, `band`, `com`, `fm`, `live`, `music`, `net`, `org`, `rocks`
  and `studio`; the TLDs are chosen by `DOMAIN_TLDS`, default `com,band,music` (`.band` and
  `.music` say what the domain is for), and a TLD without a row stops the server at startup.
  `free` means not registered, not registrable: a registry may answer `404` for a reserved or
  premium name.
- **Upstream limits.** The same descriptive User-Agent with the contact URL as the other
  clients, one `Throttle` per registry host at 500 ms (2 requests per second; TLDs of one
  registry share it), a 5 s request timeout, and a 6 s timeout around every lookup in the
  server that covers the throttle wait and applies to any check. No registry publishes a limit
  for this use; one check sends one request per TLD to different hosts, so this is far below
  what any of them would notice, and under heavy load the cost is `unknown`, not a slow check.
  Lookups run at the same time as the sources, so availability adds nothing to the time of a
  check. They take no slot of the client's rate limit (SPEC §8.2): like Deezer's search they
  go through their own global throttle.
- **Cache.** Availability results are cached like sources, as the raw answer and not derived
  data, in a table of their own (`availability_results`, keyed by platform and handle), for
  **1 day**. A domain changes hands rarely, which a day respects, but the answer is shorter
  than the artists' 7 days because a visitor acts on "free" and a week-old answer could send
  them to register a name that is gone; a day also keeps the registries out of most checks.
  `unknown` is never stored, so a registry that was down is asked again on the next check.
  There is no single flight for availability: two checks of one new name at once send two
  requests per TLD, through the throttle, which costs little.
- **API.** `GET /api/check` has an `availability` array (SPEC §7.1), always present, empty
  when nothing is checked. **`/api/compare` has it too**: a compare result is a check result
  (ADR-11), M7.4 wants a compact row on each card, and 5 names are at most 15 lookups
  through the throttles. **`/api/generate` attempts do not** (the field is left out of their
  `result`, not empty, so "not asked" differs from "nothing to check"): a request tries up to
  3 names one at a time and wants each fast and cheap; availability of the chosen name is one
  `/api/check` away. `check::run` includes availability and `check::run_without_availability`
  leaves it out.
- **Operations.** `DOMAIN_TLDS` is documented with the other settings (CONTRIBUTING, SPEC
  §8.3). Fixtures are recorded with `record_rdap` (CONTRIBUTING).

**Consequences.** A check can say "the name is free as a domain" and "an artist with 12
releases uses it" at once: the page (M7.4) has to present them as separate things. A name with
non-ASCII letters has no availability at all, which is honest but leaves out a part of the
world's names until IDN is decided. `Platform` has variants nobody emits yet; the strings are
pinned by a test. The domain list is a table in the code: a new TLD is a row from the bootstrap
file and a release, and registries that move their RDAP service need a new row too (an
outdated one shows as `unknown`/`error`, never as `free`, except that a base URL that answers
`404` to everything would say `free`: the fixtures and a manual check are the guard). The
cache has one more table and a migration.

## ADR-34: Bandcamp is checked by probing the address, not by scraping the search page

**Context.** M7.2 asked for a Bandcamp check with two parts: artists found by parsing the
search page (`https://bandcamp.com/search?q=…&item_type=b`, Bandcamp has no API), and whether
`<handle>.bandcamp.com` is free. Bandcamp's `robots.txt` (12 December 2026) says, for every
agent not named separately (`User-agent: *`), `Disallow: /search`, besides `Disallow: /api/`
(with three discovery endpoints allowed). The address's own front page is not disallowed.

**Decision.**

- **The search page is not requested or parsed.** This project sends a descriptive User-Agent
  and respects what a site asks of automated clients (SPEC §3); a search behind a `Disallow`
  is not ours to scrape, however easy the HTML is to read. So no Bandcamp `Source`, no
  Bandcamp candidates, no matching of Bandcamp artists. A Bandcamp-only band is still caught
  by the names that exist elsewhere, and its address shows as `taken`. If Bandcamp opens
  the search to automated clients, or offers an API, add the `Source` then (a new ADR).
- **The address is probed.** `GET https://<handle>.bandcamp.com/` without following
  redirects: a `303` to `https://bandcamp.com/signup?new_domain=<handle>` is `free`; a `200`
  or a redirect that stays on the address is `taken`; `429` is `unknown`/`rate_limited`;
  everything else (including an unrecognized redirect, such as the front-page redirect of an
  address Bandcamp holds back) is `unknown`/`error`. Only the two exact shapes are believed,
  so a Bandcamp that changes the behaviour makes the answers `unknown`, never wrong. No page
  body is read, so there is no HTML to break and nothing to mistake for a block page.
- **It plugs into ADR-33 as it is.** One `AvailabilityCheck` (`Bandcamp`) with one target per
  name, cached for a day like a domain, never an input of the verdict. `Platform::Bandcamp`
  and the reasons existed already: no core change.
- **Polite.** One global throttle at 1 request per second, the shared User-Agent with the
  contact URL, a 5 s timeout, one request per uncached name. `BANDCAMP_ENABLED` (default on)
  turns it off.

**Consequences.** The probe depends on undocumented redirect behaviour (fixtures in
`crates/sources/tests/fixtures/bandcamp/` record it; `record_bandcamp` re-records them). A
handle Bandcamp's sign-up refuses (reserved, too short) can show `free`. An artist whose page
sits on a custom domain or under another subdomain is not found. "Bandcamp artists with a
similar name" is not part of the product until Bandcamp permits it.

## ADR-35: Social handles: YouTube over its official API, Instagram and TikTok as links only

**Context.** M7.3 asks whether the name's handle is free on Instagram, TikTok and YouTube
(ADR-33), "through whatever public signal is reliable (profile URL status)", respecting each
platform's terms. The obvious signal, fetching the profile page and reading the status, does not
fit: Instagram's and TikTok's terms forbid automated access, both show profiles only behind a
login wall or a bot check (so a `404` or a redirect does not tell a free handle from a blocked
request), and a probe that breaks terms is not something to run from a public site. YouTube has
an official, documented way to ask.

**Decision.**

- **YouTube is checked through the YouTube Data API v3**:
  `GET https://www.googleapis.com/youtube/v3/channels?part=id&forHandle=@<handle>&key=…`, 1
  quota unit of the project's 10,000 a day. A channel in `items` is `taken`, a `200` without
  `items` is `free`, a `403` with a quota or rate-limit reason (`quotaExceeded`,
  `dailyLimitExceeded`, `rateLimitExceeded`, `userRateLimitExceeded`) or a `429` is
  `unknown`/`rate_limited`, a timeout `unknown`/`timeout`, anything else (a rejected key, `5xx`,
  a network error, a `200` that is not a channel list) `unknown`/`error`. The key,
  `YOUTUBE_API_KEY`, comes from the environment only. It sits in the query string, so no URL is
  ever put in a log or message (transport errors are reported without it, only the status and
  Google's reason code are logged) and the `Debug` output of the config hides it.
- **Instagram and TikTok are never asked.** Their targets are listed with the profile address
  (`https://www.instagram.com/<handle>/`, `https://www.tiktok.com/@<handle>`) and the status
  `unknown` with a new reason, **`not_checked`**: "not checked automatically, look it up by
  hand". `check()` sends no request. YouTube without a key gets the same status and reason, so
  one reason says "we did not ask" for all three. Like every unknown answer it is never
  cached, which costs nothing because nothing was asked.
- **A platform has a target only if the handle can exist there**, the same rule as ADR-33 for a
  name without a handle: YouTube handles are 3 to 30 characters, Instagram's 1 to 30, TikTok's
  2 to 24 (our handle is lower case ASCII letters and digits, valid on all three). Outside its
  range a platform has no entry: a "free" or "look it up" for a handle nobody can own would
  mislead. `U2` therefore has Instagram and TikTok but no YouTube entry.
- **Limits.** One global `Throttle` for YouTube calls (500 ms), the project's User-Agent, a 5 s
  timeout, and the server's day-long cache of known answers (a name costs a quota unit at most
  once a day) and its 6 s lookup timeout.
- **Revisitable.** This is a decision about what is safe to automate today, not a statement that
  the other platforms cannot be checked. If Instagram or TikTok offer an official lookup that
  needs no login, or the terms change, a later ADR may replace `not_checked` with a real
  check for them; the model, the API shape and the cache need no change for that.

**Consequences.** Two of the three platforms never say free or taken, so M7.4 shows them as
links to look at, not as results; the page must not present `not_checked` as a failure. A
deployment without `YOUTUBE_API_KEY` shows all three that way. A Google Cloud project and key
become an optional piece of operations, with a quota (10,000 units a day is 10,000 uncached
names) that, when spent, shows as `unknown`/`rate_limited` until it resets. `UnknownReason` gains
a variant, which the API and the page must accept.

## ADR-36: Patterns are a data file, weighted by pool size, and the tries of a request avoid each other's patterns

**Context.** The 28 patterns were a Rust table of slot arrays (ADR-29, ADR-32): adding or
reweighting one meant editing code, and the weights were set by hand without regard to how many
names a pattern can make. The patterns with few names ("As I Lay …", "Children of the …",
"No …": about 700 to 1,000 names each) repeated the same names, and the server's three tries
could show the same shape twice. M8 grows the table (new shapes, a complexity setting), so it
has to be easy to edit and to reason about before that starts.

**Decision.**

- **A file, compiled in.** `crates/core/patterns.txt`, `include_str!`-ed like the word lists,
  one pattern per line: `id | label | example | weight | group | slots`. It is parsed once, with
  the lists; the parser is pure (text in, patterns out) and lives next to the generator
  (`generator/patterns.rs`). A bad line (unknown slot, kind, form or use, a bad id, a repeated
  id, a weight that is not a positive number) is an error that names the line; a test parses the
  compiled-in file, so one cannot ship, and the first use would panic, as a bad word-list line
  does. The ids, labels, examples, weights and slots of the 28 patterns are unchanged (tests pin
  ids and labels in order, and every weight and slot count).
- **Notation.** A slot is a fixed word (`The`, `of`), a choice `{beyond/across}`, a short noun
  list `[autumn/year]`, or `<Kind>` / `<Kind:args>`: `<Adjective>`, `<Sensory>`, `<Adverb>`,
  `<Pronoun>`, `<Article>`, `<Compound>`, the noun slots `<Noun:…>`, `<Nouns:…>`, `<Mass:…>`,
  `<One:…>` and `<Verb:form,use>`. Kinds are comma-separated, with the sets the code already
  had (`head`, `band`, `seen`, `described`, `modifier`, `any`) and a `-` in front of a kind to
  take it out (`any,-person,-material,-plain`). The punctuation a slot writes is spelled after
  it: `<Adjective>,` and `<One:creature,person>'s`, the only two there are (ADR-29). The numbers,
  the prepositions and the time words, which were constants, are choices and a list in the
  file. The `group` is `phrase` or `sentence`; phrases come first. It changes nothing yet: the
  complexity setting of M8.6 will choose by it.
- **Pool-size weighting.** The weight in the file is the share a pattern should have. The
  weight it is drawn with is `weight × min(1, √(pool / 10,000))`, in thousandths, never below 1,
  where the **pool** is an estimate of how many names the pattern can make: the product, over
  its slots, of the number of words each slot can take (a compound counts its joinable pairs, a
  choice its length, a pronoun 6, a fixed word 1). It ignores the rules between slots (an
  adjective that fits its noun, no word twice), so it is an upper bound; that is enough to
  rank patterns, and cheap, computed once at startup. The factor is 1 from 10,000 names up,
  0.5 at 2,500 and 0.3 at about 900, so a pattern of a thousand names is drawn at a third of its
  weight but stays reachable. Square root and not linear because a linear factor would cut the
  designed distribution (SPEC §6.5: 43 plain, 25 sentences) too far for pools of a few thousand,
  and 10,000 because a pattern with that many names rarely repeats within the 3 names a visitor
  sees in a sitting. `generator_stats` prints each pattern's pool next to its weight.
- **Patterns to avoid.** `GenerateOptions` has `avoid: Vec<PatternId>`. When the pattern is
  drawn, not chosen, the draw by weight skips them. If every pattern that can take the word is
  avoided, nothing is avoided (the request still gets a name). A chosen pattern ignores it, and
  so does the fallback `<Word> <Nouns>`, which is reached only when a word leaves too few
  choices. The server passes the patterns of the earlier tries of a request, so the up to 3
  tries differ in shape; with a chosen pattern every try has it, as before.

**Consequences.** Names for a seed change (the weights moved, so the draw does), and the pinned
names in the tests were repinned; the same seed and options still give the same name. Over 10,000
seeds the distinct names rose from 9,907 to 9,970 and the pools of the small patterns no longer
dominate the repeats (the stats of the PR show both). Adding or reweighting a pattern is a line in
the file and, if it adds a shape no slot covers, a new slot kind in the parser. The weights must
still add up to 100 (a test). The estimate is not the real number of names: if a pattern's real
pool matters, a later ADR can count it exactly. Patterns the file does not have (new idioms,
M8.5) are out of scope here.

## ADR-37: Words have a score that sets how often they are drawn, a boost list lifts proven band-name words, and slots limit syllables

**Context.** Every word was drawn evenly (ADR-21, ADR-28): `aardvark` came up as often as `wolf`,
and long bookish words ("Inveterate", "Superscript", "Deaconess") as often as short strong ones.
Of 10,000 names, 28% had a word of 10 or more letters and 13.6% one of 4 or more syllables
(`generator_stats`, M6.8). The lists have to keep their whole vocabulary (the long tail is what
makes names different), so the fix is to make good words likelier, not to cut the rest.

**Decision.**

- **A score per word.** Every line of the four lists ends with a field `score`, a whole number from
  1 to 100: `wolf wolves | creature | 100`, `rocky | texture | 80`, `softly | 100`. The tool
  writes it; core parses it, and a line without one, or with 0 or over 100, is an error (a test
  parses the compiled-in lists), so no word can have a weight of 0.
- **The formula** is in `crates/wordlist/src/rules.rs`, one function per factor, and is the sum of
  a base of 40 and the points of the factors, kept to 1 to 90:

  | Factor | Points |
  |---|---|
  | SCOWL level | 10: +5, 20: +10, 35: 0, above: −10 |
  | Syllables | 1: +15, 2: +10, 3: 0, 4: −15, 5 or more: −25 |
  | Length in letters | up to 5: +10, 6–7: +5, 8–9: 0, 10: −10, 11–12: −15 |
  | Latinate ending (`-ous -ent -ant -ity -ic -ion -ence -ance -ment -ism -ude -ial`) | −15 |
  | Concreteness, noun, by its kinds (the most concrete counts) | creature, object, place, nature, material: +10; person, time: 0; abstract: −20 |
  | Concreteness, adjective, by its classes (the most concrete counts) | light, temperature, texture, sound, size: +10; age: 0; mood, character, sacred: −10 |

  Verbs and adverbs have no concreteness term. The terms were chosen by reading samples of the
  names they make (PR of M8.2) and not fitted to anything: a word the formula gets wrong goes on
  the boost list, or its factor changes. The syllable count is core's rule (`syllables`),
  repeated in the tool because the tool does not depend on core; a test pins its answers.
- **The boost list.** `crates/wordlist/boost.txt` is hand-written, like `keep.txt`. One entry
  per line, `word` or `n:`, `v:`, `a:`, `r:` before it for one part of speech; a boosted word gets
  100 over the formula (the formula's top is 90). It lists about 70 words that name bands,
  creatures and things on a sleeve: wolf, raven, ash, ember, lantern, velvet, throne, harbor, … Each
  entry must be a word of a list or the tool stops, so a typo, or a word a later rule drops,
  shows at once. Keep it short.
- **Weighted picks.** Core draws an adjective, adverb, noun or verb with a weight of the square of
  its score (`draw_weight`): 100 is four times as likely as 50 and a hundred times as likely as 10,
  and a score of 1 has a weight of 1, so every word can still come up. The square is the middle of three tries on 10,000
  seeds: a linear weight left 12.2% of the names with a word of 10 or more letters and the top
  repeated word at 36 names, the cube 5.8% and 72, the square 8.4% and 51. It changes how often
  a word is drawn and not which words a slot can take, so the pool estimate of ADR-36 is
  unchanged. Fixed words, choices, pronouns and the short noun lists (`[autumn/year]`) are still
  drawn evenly; the nouns of a compound are weighted like any noun.
- **Difficulty limits per slot** are notation in `patterns.txt`: `max<N>` among the arguments of
  a slot (`<Adjective:max3>`, `<Noun:any,max3>`, `<Verb:base,transitive,max3>`) caps the word
  drawn there at N syllables, counted on the form written (the plural for a plural slot, the plain
  form for a verb). It is data and not code because it is a property of a shape ("Nouns of Mass"
  takes a long abstract noun, "Adjective Noun" does not), the same reason patterns became data
  in ADR-36. The file puts `max3` on every adjective, adverb, verb and noun slot but the mass
  noun after "of" in "Nouns of Mass" ("Oars of Eventide"), the one place a long abstract noun
  read well in the samples. The word to include is never limited (a typed "inveterate" goes
  in), and a limit that leaves a slot no word is a failed draw like any other.

**Consequences.** Every name for a seed changes (the draws read the weights): the pinned names in
the tests were repinned. In 10,000 seeds the words are shorter (average 1.83 syllables against
2.19, names with a word of 10 or more letters 8.4% against 27.9%, with one of 4 or more
syllables 0.4% against 13.6%) and the names stay different (9,957 distinct against 9,970). The
price is the repeats: the most repeated words are now boosted creatures (the top one, `phantom`,
51 times in 10,000 names against 25 for the top word before), and fewer words ever come up in 10,000
names (adjectives 77% against 98%). The estimate of a pattern's pool does not see the limits,
so it is further from the real number than before. Later items use the score: best of N
candidates (M8.3) and themes (M8.4) can rank by it. A regenerated list is a reviewed change as
before, and now also a changed score is.

## ADR-38: A seed makes six candidate names and keeps one by the weight of its score

**Context.** Generation only rejected bad draws (ADR-21, ADR-29): it never preferred a good one.
M8.2 made good words likelier, but a name is more than its words: two long words in a row, a
name of two syllables, or a name that sounds flat are not seen by a word score. Making a few
candidates per seed and keeping a better one improves names without new words or patterns, and
the word scores (ADR-37) are what the choice reads.

**Decision.**

- **Six candidates**, each made exactly as one name was before: a pattern drawn by weight (not
  one to `avoid`, ADR-36) or the chosen one, the word to include placed in it, and the fallback
  `<Word> <Nouns>` when a drawn pattern finds nothing. So the word, the chosen pattern and
  `avoid` hold for every candidate, and the fallback keeps ignoring `avoid`, as before. With a
  chosen pattern the witness (ADR-32) is found once and not once per candidate; it still decides
  the error, for every seed alike. The candidates are drawn one after the other from the seed's
  random stream, and the pick draws last, so the same options give the same name, and the first
  candidate is the name the seed gave before. With one candidate nothing is drawn for the pick,
  so `candidates: Some(1)` is exactly the old behaviour.
- **The score** (`generator/score.rs`, a pure function of the words of the name, so it is tested
  with literal numbers and tuned without running the generator): the mean score of the listed
  words (ADR-37; a compound the mean of its nouns; 50 when none, which no pattern gives); minus
  10 for each syllable the whole name has outside 3 to 7; plus 15 for two content words with the
  same first letter and 5 for the same first group of vowel letters; minus 20 for each pair of
  adjacent content words with 3 or more syllables each; at least 1. The syllables of a word are
  the precomputed fields (ADR-37), those of the other words are counted when the name is scored
  (the verb in the form written, the frame words). The constants are set by reading samples and
  not fitted: the penalties are about the size of a step of the word formula, and the alliteration
  about the gap between a word of 85 and one of 100.
- **Selection by the fourth power.** A candidate is kept with a weight of its score to the
  fourth power. The square of the words (ADR-37) is too gentle here, because the candidates of
  a seed score alike: over 10,000 seeds, six candidates raised the average score from 69.2 to
  about 72.6 with the square, 75.5 with the fourth power and 77.8 with the sixth, while the
  repeated names rose with the power (the top word 51 times, 63 and 78 in 10,000). The fourth is
  the middle: the best candidate is kept in about a third of the seeds (not always), another
  one in the rest.
- **Six** because the average rises 69.2, 73.0, 74.3, 74.9, 75.5, 76.0, 76.3 for 1, 2, 3, 4, 6, 8
  and 12 candidates (fourth power): the first doubling gives more than half of the gain and every step
  after gives less, while the work grows in a line (10,000 names take 0.4 s with one candidate
  and 1.9 s with six, in a release build). Distinct names fall from 9,957 to 9,923 in 10,000.
- **The count is an option, for measuring.** `GenerateOptions::candidates` (none: 6) lets the
  stats and the tests compare, and lets the tests of the draw rules, which every candidate
  follows, run one candidate each: six would multiply the time of the tests that draw 10,000
  names or more. The API and the server never set it.

**Consequences.** Most names change (the pinned names were
repinned; the word scores and the patterns are untouched). Over 10,000 seeds names with a word
of 10 or more letters fall from 8.4% to 5.2%, and the most repeated words are the strong ones
again (raven, eagle, hawk: 75 to 80 in 10,000), so a later item that adds words or themes should
look at the repeats first. The pool estimate of ADR-36 does not see the selection, as it does
not see the limits. The alliteration and assonance rules read spelling, not sound ("Knight
Kite" does not count). Themes (M8.4) can add a term to the score or a weight to the candidates.

## ADR-39: Releases run locally in Docker until the site has a new host

**Context.** ADR-6 deploys every release to Fly.io. The Fly.io free allowance has run out, and
going on needs a payment card. Development never needed Fly: it runs locally, and CI on GitHub
Actions builds and smoke-tests the Docker image on every PR. Where the site lives next, and
under which domain, is open (M9.1).

**Decision.** Supersedes ADR-6 in part: a release no longer deploys. Pushing a version tag still
runs the release check; the deploy job runs only when the repository variable `FLY_DEPLOY` is
`"true"`, so `fly.toml` and the job stay ready if Fly comes back. A release is checked by
running its image locally with `docker compose up --build` (`compose.yaml`: the same image, a
named volume at `/data`, keys from `.env`). The rest of ADR-6 stands: one container, SQLite on a
volume, a single writer.

**Consequences.** No public site until M9.1; the version tags and the changelog go on as before.
Nothing in the server changes: without `FLY_APP_NAME` the rate limit takes the TCP peer as the
client IP (SPEC §8.2), which is right for a local run. A host behind another proxy (Cloudflare
Tunnel, a load balancer) needs that proxy's client-IP header trusted first, or every client
shares one limit; M9.1 decides that with the host, in a new ADR.

## ADR-40: Fly.io is removed; the rate limit keys clients by the TCP peer

**Context.** ADR-39 kept `fly.toml` and a switched-off deploy job in case Fly.io came back.
It won't: the next host is chosen afresh (M9.1). Fly-specific pieces left in the repository
would only mislead, among them the server's trust of the `Fly-Client-IP` header
(`TRUST_FLY_CLIENT_IP`), which is safe only behind Fly's proxy.

**Decision.** Supersedes ADR-39, and ADR-6 in what it says about Fly.io. `fly.toml`, the deploy
job and the Fly setup are deleted; a version tag runs only the release check, and a release is
run locally with `docker compose up --build`. The rate limit keys clients by the TCP peer
address, always, and reads no client-IP header. The rest of ADR-6 stands: one container, SQLite
on a volume, a single writer.

**Consequences.** Nothing Fly-specific is left to maintain, and no header can fake a client's
address. Behind any reverse proxy every client would now share the proxy's budget, so M9.1
adds trust for its host's client-IP header, limited to that proxy, together with the host, in
a new ADR. `TRUST_FLY_CLIENT_IP` and `FLY_APP_NAME` are ignored if set.

## ADR-41: Names draw most of their words from one theme, by weight and not by filter

**Context.** The words of a name were drawn independently, so they rarely shared a world
("Tapeworms of Yearning", "Pomegranate Decorations"). ADR-38 saw it coming ("Themes (M8.4) can
add a term to the score or a weight to the candidates") and warned to look at the most repeated
words first. A hard filter (only words of the theme) would make small pools repeat their few
words, and a name entirely of one world has no surprise. Band names hang together, with one word
from outside now and then.

**Decision.**

- **Ten themes, a fixed list chosen by reading samples**: `sea`, `night`, `forest`, `fire`,
  `winter`, `decay`, `sacred`, `machine`, `space`, `desert`. The issue's eleventh, `city`, was
  tried and dropped: WordNet has no hypernym, field or keyword for it that gives anything but
  roads ("beltway", "carriageway", "cement"), so it would have been all hand work. A theme needs at least 25 nouns and adjectives
  (a test); the sizes of the first version were `space` 27, `desert` 31, `fire` 32, `winter` 33, `night` 35,
  `decay` 41, `machine` 47, `sacred` 72, `sea` and `forest` 77, and the smallest ones drew the same
  few words again and again. After the review: `space` 49, `fire` 59, `winter` 61, `desert` 65,
  `night` 70, `sacred` 72, `forest` 76, `sea` 77, `machine` 78, `decay` 87. The words added are
  hand-picked, each one that clearly belongs to its theme and reads well in a band name
  (`comet`, `photon`, `scorpion`, `adobe`, `sleigh`, `mammoth`, `firefly`, `fury`, `sleek`, `dismal`;
  never `city` words, or words that need a dictionary to be read).
- **Themes are tags on words**, in the generated lists (ADR-28): an optional last field of a noun
  or adjective line, `wolf wolves | creature | 100 | forest night`, and no field for most words
  (670 of the 2,522 nouns and adjectives have one; 467 of 1,678 nouns and 203 of 844
  adjectives). Core parses the field with the line, as scores and syllables, and an unknown
  theme, a theme twice or an empty field is an error. **Verbs and adverbs have none**: the verbs
  the keywords gave were mostly wrong ("anger", "faze" and "unnerve" for `fire`), and a verb does
  not make a world the way a noun does.
- **Four sources in the tool** (`crates/wordlist/src/themes.rs`, a rule table per theme), strongest
  first: (1) `crates/wordlist/themes.txt`, hand-written like `boost.txt` and `keep.txt`
  (`n:owl | night forest`; `none` with a reason takes a word out), which replaces what the
  others give for the word and must name a word of the lists; (2) the **hypernyms** of the first
  two senses (`oak` is first the wood, then the tree: it is a `tree`, so `forest`); (3) the
  **fields** (domain topics) of those senses (`religion`, `astronomy`); (4) **keywords** in the
  first clause of the definition of the first sense, whole words or stems (`nocturnal`,
  `frozen`, `arid`). A word gets at most 2 themes from the dictionary, the strongest source
  first. The dictionary gave the bulk and many wrong tags (a first pass tagged "chimp" and
  "fowl" for `forest`, "scooter" and "sponge" for `sea`, "crud" and "comet" for `winter`), so the
  keyword lists were tightened and the hand file has 318 lines: 236 give a word its themes
  (adding to what the rules miss: `fox`, `wolf` and `bear` are not below any hypernym of the
  rules, nor `dream`, `shadow` or `ghost`) and 82 take a wrong tag away.
- **Core draws a theme per candidate** (ADR-38), before anything else: with a chance of **50%**
  none, else one theme by the number of nouns and adjectives it has, so that every tagged word
  comes up about as often whatever its theme (a small theme drawn as often as a big one would
  repeat its few words). Three numbers from the random stream are used whether or not there is a
  theme, so the rest of the stream does not depend on it.
- **The preference is a weight**: in a themed name, an adjective, noun or compound slot draws a
  word of the theme with a weight of **55 times** its ADR-37 weight (the square of its score),
  so a theme still follows the score like every other draw. The words of one theme are 2 to 3%
  of the nouns and adjectives, so a factor near 1 would change nothing. A slot with no fitting word of the theme draws as before, so a small pool does not
  repeat. Verb, adverb, pronoun and fixed slots are not themed, and a pattern with no adjective
  or noun slot (`adverb-verbing`) has no theme.
- **One word off the theme**: in **25%** of themed names that have two or more themable slots,
  one slot, chosen by chance, draws with the words of the theme at weight 0 (unless nothing else
  fits, so a draw never fails). With one themable slot the off-theme word would be the whole name.
- **A theme that did not take costs 20 points of score**: a candidate that drew a theme and has
  no adjective or noun of it ("Meteorite Flashlights" for `night`) is a plain name among themed
  ones, and the pick among six (ADR-38) now prefers one that took. 20 is the penalty of a
  long pair (ADR-38); at the fourth power a missed candidate is kept about a third as often.
- **The word to include** is placed as before and counts neither for nor against the theme. The
  fallback (`<Word> <Nouns>`) has no theme. **The theme is not an option of the API** and not in
  the response; core exposes `GeneratedName::theme()` and `ContentWord::on_theme` for the stats
  and the examples (`generator_samples --theme sea` lists names of one theme; `generator_stats`
  prints the share of themed names and of on-theme words).

**The numbers** (10,000 seeds, six candidates, `generator_stats -- 10000`; "before" is ADR-38):

| | before | after |
|---|---|---|
| names with a theme | none | 44.1% (the draw has 50%; patterns with no adjective or noun slot cannot, and the pick of six prefers a theme that took) |
| adjectives and nouns of a themed name that are of its theme | not measured | 62.9% |
| themed names with every adjective and noun on the theme | not measured | 42.0% |
| themed names with no adjective or noun on the theme | not measured | 12.3% (29.1% with one candidate) |
| distinct names | 9,923 | 9,831 |
| score per name | 75.46 | 75.16 (one candidate: 69.2 before, 67.2 after) |
| names with a word of 10 or more letters | 5.2% | 5.7% |
| letters, syllables per content word | 5.94, 1.72 | 5.95, 1.72 |
| most repeated words | raven 80, eagle 79, hawk 75, midnight 75, fox 72 | fox 118, moth 117, moon 114, phantom 102, wolf 97, bear 94, ash 92, owl 91 |
| share of the adverb list used | 24.0% | 22.4% |

**The repeats are the open point.** The review asked for a most repeated word of about 90 or fewer
(10,000 names, six candidates), 60% or more of the words of a themed name on the theme, 9,700 or
more distinct names, a score per name of 75.0 or more and 6.0% or fewer names with a word of 10 or
more letters. The first three versions, in the order they were tried:

1. The weight of a word of the theme was the square of its score times 100, over small themes
   (27 to 77 words): on-theme 65.4%, distinct 9,754, score 75.4, but `wolf` 136.
2. A weight that falls as the score rises, `(120 - score) * 8,000`, over the same themes: `fox` 87
   and on-theme 61.7%, but a score of 73.1 and 8.1% names with a long word, because a theme then
   prefers its lower-scored words, against ADR-37. Withdrawn.
3. **The weight follows the score again** (the square of the score times a factor), and the small
   themes are widened (sizes above), so the draws spread over more words.

The factor and the cap, over the widened themes (all on the final lists; on-theme is the share of the
adjectives and nouns of a themed name that are of its theme):

| weight of a word of the theme | on-theme | distinct | most repeated | score | 10+ letters |
|---|---|---|---|---|---|
| score squared, times 40 | 59.2% | 9,845 | fox 103 | 74.84 | 5.7% |
| score squared, times 45 | 61.3% | 9,831 | fox 120 | 74.96 | 5.5% |
| **score squared, times 55 (chosen)** | **62.9%** | **9,831** | **fox 118** | **75.16** | **5.7%** |
| score squared, times 100 | 70.1% | 9,752 | moth 122 | 75.57 | 5.8% |
| score squared, times 200 | 76.4% | 9,668 | fox 131 | 76.04 | 6.1% |
| times 40, score counted up to 90 only | 59.6% | 9,853 | moth 105 | 74.88 | 5.5% |
| times 50, score counted up to 80 only | 60.2% | 9,859 | fox 100 | 74.59 | 5.7% |
| times 60, score counted up to 80 only | 63.9% | 9,871 | fox 110 | 74.63 | 5.7% |
| times 70, score counted up to 70 only | 64.8% | 9,860 | fox 102 | 74.42 | 5.8% |
| times 50, score counted up to 70 only | 60.1% | 9,875 | fox 97 | 74.25 | 5.7% |
| times 60, score counted up to 60 only | 59.7% | 9,879 | fox 95 | 74.15 | 6.3% |

"Score counted up to N" is the cap the review allowed: a word of the theme draws with
`min(score, N)` in the place of its score, so no word takes more of a themed slot than a word of
N. It lowers the top word by 10 to 20 draws and costs 0.3 to 1.0 points of score per name,
because it gives the words of a lower score a larger share, which is what the first rejected
version did. It is not in the code: the cap does not bring the top to 90 in any variant that
keeps the score per name at 75.0, and the plain weight is the simpler rule. Widening the small
themes did what it could: the score per name is up from 73.1 to 75.2, the long names are down to
5.7%, and the most repeated word is 118 against 136; a hand edit also helped (`moon` and `owl`
were in two themes each and are in `night` only now, `raven` and `crow` were not added).

Two numbers of the five are met only in part, and the review should know which:

- **Most repeated word: 118 against about 90.** `fox` is the top of a run of high-scoring words
  (`fox`, `moth`, `moon`, `phantom`, `wolf`, `bear`: 94 to 118, against 72 to 80 before themes). The count of one word in 10,000 names moves by 10 or more from one set of
  names to the next (`fox` was 103 to 120 in runs that differ only by 5 in the factor), so the rule
  that the top is at most 90 is not met by any variant tried that keeps the on-theme share.
  The rest of the top 8 is 91 to 117.
- **Everything else is met**: on-theme 62.9% (60% or more), distinct 9,831 (9,700 or more), score
  75.16 (75.0 or more), names with a long word 5.7% (6.0% or fewer).

The rate of 50% leaves half the names as free as before, and 44.1% of the names have a theme (the
patterns with no slot for a theme cannot, and the pick of six prefers a theme that took); the off
rate of 25% gives the one word from outside at the pace of one themed name in four. The
constants were set by reading the samples and the stats, and not fitted to anything; they are in
`crates/core/src/generator/theme.rs`. `coke` is tagged `none` in the hand file: the fuel sense
gave it `fire`, but as a band-name word it reads as the drug or the drink.

**Consequences.** Every name for a seed changes: the draws read the themes (three numbers from the
stream per candidate, and other weights). The pinned names in the tests were repinned.
ADR-38's remark that with one candidate nothing is drawn for the pick, so that `candidates:
Some(1)` is exactly the old behaviour, no longer holds: the theme draw is one more step of every
candidate. The names are no longer evenly spread over the words: the words of a theme come up
more often, the ones that score 100 most (the top 8 above), because a theme concentrates the draws
on 50 to 90 words. The way to bring them down further is more words in the themes the draws go
to most (`night`, `forest`, `machine`), not another weight. The tool now needs a hand file of 541
lines (83 of them `none`), a cost of every later change of the lists: a word on a line that
leaves the list stops the tool with the line number, on purpose. A theme the dictionary does not
know (a `city`, a `garden`) is hand work, or an ADR for a better source. The word to include is
not tied to a theme: "wolf" in a `sea` name is allowed, and happens.

---

## ADR-42: Themes take a share of a slot, a word has a cap, and the lists hold things, not moods

**Context.** The review of ADR-41 (M8.4) left three weak spots, measured over 10,000 seeds with
six candidates: the most repeated words were `fox` 118, `moth` 117, `moon` 114 (before themes the
top was `raven` 80); the widened themes held mood words, not worlds (`fire` had fierce, furious,
violent, rage, wrath and ruby; `space` colossal, gigantic, eternal and timeless; `winter` pale,
bare, blanket and quilt); and 12.3% of themed names had no word of their theme, 26% of the first
200 names of `space` and 20% of `machine`.

**Why the themes missed** (one candidate, 60,000 seeds, by pattern, and the weights by slot):

1. **A slot could not hold the theme at all.** `A Time to Verb` takes one of 20 times (midnight,
   year), and no machine or space word is one: every machine name of that pattern missed (94 of
   94). The same for the slots of creatures and people (`Nouns and the Nouns`, `We Verb as Nouns`,
   `Verbing with Nouns`: 65 to 93% missed for `machine` and `space`), because the words of those
   two themes are objects and nature, and a pattern was drawn a theme whether or not it had a slot
   for it.
2. **A theme with few words took little of a slot.** ADR-41's factor of 55 on the weight of a
   word gave a theme a share of the slot that grew with its size: 53% of a noun slot for `space`
   (29 nouns) against 77% for `forest` (69), and, once the mood words were out of `space`
   (4 adjectives left), 24% of an adjective slot. A name of two slots missed with the odds of
   the two (`space`: 48% in `adjective-noun`).
3. **The penalty was too small.** The pick among six (ADR-38) kept a missed candidate about a
   third as often as a hit (20 points, at the fourth power). With six candidates that still left
   one themed name in nine without a word of its theme.

**Decision.**

- **A theme is drawn for a pattern only if a slot can hold a word of it.** A slot holds a theme
  if a word of the theme is in its pool (kinds, plural, listed words, sensory class); a pattern
  with no such slot has no theme, as `Slowly Dying` already had none, and is not scored as a
  miss. The check is `Slot::can_hold`.
- **The words of the theme take a share of the weight of a slot, not a factor** (`THEME_SHARE`,
  **70%**): the words of the theme weigh together 70 parts and the other words of the slot 30,
  each word by the square of its score (ADR-37). Supersedes ADR-41's factor of 55. A small
  theme now takes as much of a slot as a big one; the factors are whole numbers (the sums of the
  other side), so nothing is rounded, and a slot with no word of the theme or with nothing else
  has no preference, as before.
- **A word has a cap** (`WORD_CAP`, **4%**): no word of the theme weighs more than 4% of the
  slot (before the cap). ADR-37's order of the scores is kept: a word of a higher score never
  weighs less than one of a lower, only two high scores can weigh the same. This is the cap on a
  slot's weight that ADR-41 and the review allowed in place of turning the scores around, and it
  stops a theme with few words that fit a slot (the forest creatures of a slot of creatures) from
  giving the slot to `fox`, `wolf` and `bear`. In a slot with few words of the theme the theme
  takes less than 70%, never more.
- **A candidate that drew a theme and missed it is as good as out of the pick** (`THEME_MISS`
  100, was 20): its score is 1, so it is kept only when all six missed. The measure of a miss
  stays "no adjective or noun of the theme".
- **The lists hold things of a world.** Mood words (fierce, furious, rage, wrath, eerie, spooky,
  sinful, dismal, sorrow, grief, ...), colours (crimson, scarlet, amber, ruby, beige, khaki), words
  that only mean big or old (colossal, eternal, endless, archaic, bygone), physics (neutron,
  voltage) and a few wrong ones (`spit`, `blanket`, `quilt`, `sunrise`) lose their theme through
  `none` lines in `themes.txt`, each with its reason. Concrete words of each world were added: 77
  nouns pinned in `keep.txt` (WordNet files `whale` and `ship` under other senses or as too
  common; `robot`, `android`, `cyborg`, `angel`, `phoenix`, `skeleton` and `zombie` are
  creatures, so that a theme can fill the slots of creatures), and words that were in the lists
  without a theme got one (`badger`, `hare`, `ivy`, `bell`, `copper`, `comet`, `ravine`). The
  six words that name bands and fit a theme (`angel`, `phoenix`, `skull`, `vampire`, `pirate`,
  `saint`) are on `boost.txt`, which lifts the score per name by about half a
  point (its words are drawn in themes only a few times each). New adjectives did not get in: the tool leaves out the ones that end in
  `-ing` or `-ed` or are of a left-out category (`blazing`, `lunar`, `mechanical`, `nautical`),
  and `machine` has 3 adjectives and `space` 4. `generator_stats` prints the share of
  names with no theme word per theme.

**The numbers** (10,000 seeds, six candidates, `generator_stats -- 10000`; "before" is ADR-41):

| | ADR-41 | now |
|---|---|---|
| most repeated words | fox 118, moth 117, moon 114, phantom 102, wolf 97 | fox 83, midnight 80, phantom 76, moth 73, twilight 72 |
| adjectives and nouns of a themed name on the theme | 62.9% | 69.5% |
| themed names with no word of the theme | 12.3% | 0.0% |
| first 200 names of a theme with none, worst | space 26.5%, machine 19.5%, sacred 17.5% | 0 of 200 in all ten |
| distinct names | 9,831 | 9,883 |
| score per name | 75.16 | 75.53 |
| names with a word of 10 or more letters | 5.7% | 5.0% |
| names with a theme | 44.1% | 38.4% |
| theme sizes (nouns and adjectives) | sea 77, forest 76, decay 87, machine 78, night 70, sacred 72, winter 61, desert 65, fire 59, space 49 | sea 102, forest 95, machine 86, decay 76, sacred 62, desert 62, night 49, fire 47, winter 46, space 29 |

The constants, over the final lists (the same 10,000 seeds):

| share, cap, miss penalty | on-theme | no word | distinct | score | most repeated | 10+ letters |
|---|---|---|---|---|---|---|
| **70%, 4%, 100 (chosen)** | **69.5%** | **0.0%** | **9,883** | **75.53** | **fox 83** | **5.0%** |
| 70%, 4%, 20 (the old penalty) | 61.1% | 12.5% | 9,906 | 74.79 | fox 87 | 4.9% |
| 70%, no cap | 74.1% | 0.0% | 9,766 | 76.10 | phoenix 102 | 5.1% |
| 70%, 3%, 100 | 67.6% | 0.0% | 9,911 | 75.22 | fox 80 | 5.2% |
| 70%, 5%, 100 | 70.2% | 0.0% | 9,877 | 75.63 | fox 100 | 5.1% |
| 80%, 4%, 100 | 73.1% | 0.0% | 9,848 | 75.62 | fox 88 | 5.3% |
| 60%, 4%, 100 | 66.7% | 0.1% | 9,913 | 75.31 | fox 87 | 4.7% |

The count of one word in 10,000 names moves by 10 or more with any small change (`fox` is 80 to
100 in the table); the chosen row has the top word at 83 with a margin of about 7, and the
rest of the top 20 at 80 or fewer. In one run 61 of the 97 `fox` were in names that had no
theme or another one: the base rate of a word of score 100 is 60 to 80 (`raven` 80 before
themes), so a theme can add about 10 to 25 before the top is past 90, and the cap is what
keeps it there.

**Consequences.** Every name for a seed changes again (the pinned names were repinned). Fewer
names have a theme (38.4% against 44.1%: the pattern check, and a miss is out of the pick), and
the names that do have it are better themed. A theme with few words still repeats them more than
a big one (`space`: 29 words, with `astronomer` and `astronaut` its only creatures; the word
`alien` is on the blocklist), which the cap bounds at 4% of a slot; more adjectives need a
change of the tool's filters, not of the themes. The score of a candidate that missed is 1, so
with one candidate (`candidates: Some(1)`) the mean score is 60.1 and not 67.2; the six-candidate
figure is the one the site has. `themes.txt` has 710 lines (235 `none`). `keep.txt` was meant to be short and gained 77
nouns, each for a word of a theme: a word that is only a good word still belongs in the rules.

---

## ADR-43: A dev tool counts the shapes of real band names, and closed lists in the patterns carry the idioms and shapes the word lists cannot

**Context.** The patterns (ADR-36) were chosen by reading samples, and their weights by taste. M8.5
asked for evidence: which words and which shapes real band names use, so that the generator
makes more of what they lean on ("The Last Lanterns", "Lost Harbor") and the shapes it could
not make at all ("The Hollows", "The Wanderers", "Year of the Wolf").

**Decision.**

- **A dev tool, `crates/nameshapes`, like `crates/wordlist`** (ADR-28): a binary that nothing depends
  on, never run by a test, CI or the server. `cargo run -p nameshapes -- --dump <file>` reads the
  dump, tags the words of every group name with the generator's own lists, counts the templates and
  writes [docs/band-name-shapes.md](docs/band-name-shapes.md). Its tests run on a tiny excerpt of
  rows in the dump's format (`tests/fixtures/artist-excerpt.tsv`) and on a `.tar.xz` built in the
  test; none reads or downloads a real dump.
- **The dump is the smallest official file with artist names**: `mbdump-sample.tar.xz`, 345 MiB
  (361,737,140 bytes), `https://data.metabrainz.org/pub/musicbrainz/data/sample/20261201-000001/`,
  SHA-256 `6d8d1935…a730eb` (the whole value is in `crates/nameshapes/src/dump.rs`, and the tool
  checks it before it reads anything). The other files with artist names are the JSON
  `artist.tar.xz` (2 GB) and the full `mbdump.tar.bz2` (7 GB). The `artist` table is core data
  (CC0); the sample's `COPYING` is the licence of the archive as a whole, which holds other
  tables the tool never reads. The dump is downloaded once, by hand, outside the repository (one
  request with a descriptive `User-Agent`; the API is never called) and never committed. It is
  **streamed**: xz decompressed, the tar walked entry by entry, `mbdump/artist` read line by
  line; only a name is held, the run takes seconds, and the tool stops reading after the table.
  The price of the sample is size: 261,769 artists, 51,453 groups, **37,985 different names** in
  plain letters (1 to 5 words), of which **2,559 (6.7%)** have every word in the lists. A word
  that real names lean on counts 3 to 16 times in it ("last" 3, "lost" 4, "silent" 4, "golden" 9,
  "wild" 16), so the lists below are chosen from the report **and** from samples, and the
  report says so. A bigger dump would only need a new pin.
- **What the tool tags**: a noun with its form and first kind (`Noun:creature`, `Nouns`), an
  adjective, adverb, the four forms of a verb, a pronoun, a number, an ordinal, a closed word (`the`,
  `of`, `than`, `nobody`), and the words the lists have no form for, made from a listed one: an
  agent noun (`wanderers`), a comparative, a superlative, an adjective as a plural (`hollows`).
  It keeps these forms to itself: **the word lists and `crates/wordlist` have no new form**,
  because no shape that needed one was kept. The report lists the top templates (all names and
  fully tagged ones), those no pattern covers, how many names have the shape of each pattern, the
  most common words by class, and the words in front of a noun (where the idioms are). The share the
  patterns cover is a shape match (same words, same order, same forms; kinds of noun are not
  checked): before M8.5 **0.9% of the names, 13.1% of the fully tagged ones**; after, **2.0% and
  27.6%**.
- **The idioms and shapes are closed lists in the pattern file**, `{Last/Lost/Little/…}`, the way the
  numbers are (ADR-29): a word of a list needs no class and no kind, and the list is the one place
  to read what is allowed. The list is shared by the patterns that use it. A slot of a closed list
  cannot hold a theme (`Slot::can_hold` is false for it, as for `Fixed`), so a pattern that is only
  a closed list (`The Hollows`, `The Wanderers`) has no theme and is not scored as a miss, and a
  pattern with a noun slot is themed through that slot (tested: no themed name of any new pattern
  misses its theme). **No new slot kind and no change to the parser.**
- **Eight patterns, kept after reading samples.** Their weights are out of 100 with the old ones, which
  were cut by 1 each (15 patterns) to make 15 for these:

  | Pattern | Example | Weight | Evidence in the report (37,985 names) |
  |---|---|---|---|
  | `the-idiom-nouns` | The Last Lanterns | 3 | before a noun: wild 16, dark 13, golden 9, silver 9, burning 8, dead 8, little 8, young 7, electric 6, lost 4, silent 4, last 3 |
  | `idiom-noun` | Lost Harbor | 2 | same list |
  | `the-ordinal-noun` | The Seventh Harbor | 2 | 77 names with an ordinal or a superlative ("Third World", "Tenth Planet") |
  | `the-adjective-plural` | The Hollows | 1 | 24 names ("The Mavericks", "The Mystics") |
  | `the-agents` | The Wanderers | 2 | 118 names with an agent noun ("The Coasters", "Pretenders") |
  | `the-noun-agents` | The Moon Walkers | 2 | 9 of "The Noun Agents" ("The Song Spinners", "The Moon Loungers") |
  | `year-of-the-creature` | Year of the Wolf | 1 | "Year of the Cobra"; the shape of "Hour of the Wolf" |
  | `single-noun` | Ember | 2 | 856 names are one listed word (2.3%): "Rainbow", "Cameo", "Oasis" |

  The weights follow the order of the evidence but not its size: a name of one word is the largest
  shape in the report and also the one a band is most likely to have already. A pattern of a closed
  list has a small pool and is drawn at `√(pool / 10,000)` of its weight (ADR-36), so
  `the-adjective-plural` (pool 24) and `the-agents` (44) are rare whatever their weight; the others
  have pools of 1,350 to 33,000.
- **Left out after samples**, each with a sample that does not read well:
  - *Comparatives* ("Colder than the Harbor"; the report has one name, "Ruder Than You"): the
    comparative of a list does not go with every noun: "Higher than the Venue", "Lower than the
    Strait", "Softer than the Tendril" against "Darker than the Bayou", "Older than the Flame";
    fewer than half read well.
  - *"Nobody Verbs"* (no name in the report; needs a third-person form of the verb without a
    pronoun): "Nobody Meshes", "Nobody Jigs", "Nobody Toots", "Nobody Scarfs" against "Nobody
    Comes", "Nobody Burns"; the verbs of the lists make a name of "While They Melt" but not of a
    two-word clause.
  - *"Who Verbs the Nouns"* (no name in the report): "Who Farces the Townships", "Who Caves the
    Reeds", "Who Welds the Foals", "Who Mucks the Crickets"; almost none reads.
  The tool still counts all three (`Cmp`, `Nobody Verb`, `Who Verb`), so a later dump shows whether
  they matter.
- **Avoided names** grow from 10 to 23: "Year of the Cat", "Year of the Dragon", "Year of the
  Locust", "Day of the Jackal", "Hour of the Wolf", "Night of the Iguana", "The Drifters", "The
  Seekers", "The Fallen Angels", "The Ninth Gate", "The Wild Horses", "Dark Horse", "Golden
  Earring": names of bands, films and books that a new pattern could spell word for word.
- **A name without a scored word counts 75, not 50** (`NO_WORDS`, ADR-38). `The Hollows` and
  `The Wanderers` have no word of the lists, and with 50 they were kept at the pick of six about a
  fifth as often as a name of listed words (`the-agents` made 6 names in 10,000 with 50 and 15 with 75).

**The numbers** (10,000 seeds, six candidates, `generator_stats -- 10000`; "before" is ADR-42):

| | before | after |
|---|---|---|
| distinct names | 9,883 | 9,857 |
| score per name | 75.53 | 75.77 |
| most repeated words | fox 83, midnight 80, phantom 76 | fox 86, twilight 82, wolf 74 |
| names with a content word of 10 or more letters | 5.0% | 5.1% |
| themed names with no word of their theme | 0.0% | 0.0% |
| names with a theme | 38.4% | 38.6% |
| content words per name | 1.97 | 1.84 |
| share of the adjective list used | 67.5% | 64.9% |
| names of the new patterns | | 12.0% |

**Consequences.** Every name for a seed changes again (the pinned names were repinned) and
the pattern count is 36 in the API. The old patterns lost 15% of their weight, the plain adjective
and noun shapes most. Names of a closed list are few by design: an adjective plural or an agent
alone is 2 names in 1,000. A name a real band already has can still come out and reaches the
check, which is the point of the check; the list of avoided names holds only those famous enough to
be unmistakable. Open points:
`The Nouns` ("The Bangles", "The Crickets") is the biggest shape the report finds that no pattern
makes (178 names, 7.0% of the fully tagged ones), and it was not in the issue; a bigger dump would
settle the weights and the comparatives. The test of `every_pattern_occurs` now looks at the
draw of patterns (200,000 seeds) and not at names, since a pattern of 24 names is drawn once in a
few thousand.

## ADR-44: A small grammar in the pattern file is expanded into shapes, and a level is the word count of a shape

**Context.** Fixed patterns cap variety at the number of lines in the file (ADR-36, ADR-43), and a
visitor could not ask for "short and punchy" or "a whole sentence". M8.6 asks for a recursive
grammar in the pattern file and a complexity setting built on its size limit, without moving any
name a seed gives today and with every rule that M8 added (themes, word scores, adjective fit,
best of six, avoided names, pool weighting) still applying.

**Decision.**

- **Rules are expanded when the file is parsed, so the generator never sees the grammar.** The file
  gets three more kinds of line: `@depth N` and `@words N`, and `$Name = alternative | alternative`,
  where an alternative is slots (in the notation of ADR-36) and other rules. A pattern whose slots
  hold a rule is a *grammar pattern*. The parser expands it once into every list of slots it can
  make, its **shapes**, dropping a shape of more than `@words` words and any rule used deeper than
  `@depth` (so a rule that uses itself ends), and keeping each list once. A shape is an ordinary
  list of slots with its syllable limits: `described_slot`, `Slot::can_hold`, the word to include,
  scoring and themes read it as they read a fixed pattern's slots, so a grammar name is themed
  only where a slot can hold the theme, never misses its theme, and has adjectives that fit their
  nouns without any new code. A fixed pattern has one shape. The cost is that the shapes are
  listed in advance: with `@depth 4` and `@words 8`, `phrase-grammar` has 22 shapes (3 of 2 words, 19 of 3 to 5) and
  `sentence-grammar` 20 (3 of 2 words, 17 of 3 or more; a test keeps both over 10), small enough to hold in memory and to read in a
  test.
- **Two grammar patterns, `phrase-grammar` and `sentence-grammar`,** a *noun phrase* and a *clause*
  (the group of the file's existing patterns). A noun phrase is one adjective or a noun
  modifier in front of a plural head, or the comma pair of `Cold, Dark Wolves`, never two adjectives without the comma (a test), optionally with
  `The` in front and a prepositional phrase (`of` a mass noun, `in` a mass noun, `of the` a place)
  or `and the` another band noun after it. A clause is a subject and a verb (a pronoun with a
  present verb, or a band noun or `We` with a past one), an object (`the` a place) for a transitive
  verb, a tail for an intransitive one (`as` nouns, `beyond`/`across` a place, `with` nouns, `in` a
  mass noun) and `While` or `As` in front. A present verb follows its pronoun in every shape, so
  no verb needs to agree with a noun. The ids are new, so no id changes.
- **A level is the word count of a shape, and a word is a part between spaces.** Every slot writes one
  word (a compound, `Wolf's`, `Cold,` and every small word count one), so a shape has as many words as
  slots, and the rule needs no counting of the written text. `one` is 1 word, `short` 2, `phrase`
  3 to 5 words of a phrase and `sentence` 3 words or more of a sentence (at most 8, `@words`). The
  group of the pattern settles the overlap, so every shape has exactly one level: a 2-word clause
  (`Gently Burning`, `She Vanishes`) is `short`, and a phrase of 6 or more words has no level (a
  fixed pattern with one is an error when the file is parsed, a grammar shape is dropped).
  `level_of(group, words)` is the one place for the rule.
- **Without a level nothing moves.** The draw by weight skips grammar patterns when no level is asked
  for (`drawable`), so the total of weights, the draw of the pattern and every random number after it
  are the same, and the pinned names of the tests did not change. Only the 36 fixed patterns are
  drawn, as before. The price is that grammar names are reached only by asking for a level (or a
  grammar pattern by id); making them a small share of the default draw would move every name
  for a seed again, which M8.6 did not ask for.
- **With a level, the pattern is drawn by weight among every pattern that has a shape of the level,**
  and a grammar pattern then draws one of its shapes of that level, by chance and evenly (the
  random number is drawn only when there is a choice, so a fixed pattern spends none). The weight
  of a grammar pattern is its share among those patterns: 10 each. In `short` the two grammar
  patterns make 40% of the names, in `phrase` 20%, in `sentence` 35%; `one` has none (below). The
  weights of the 36 still add up to 100 (a test); the grammar ones are outside it. Pool weighting
  (ADR-36) applies to the pool of a grammar pattern, which is the sum over its shapes.
- **A level with a chosen pattern is a `400`, not ignored.** ADR-32 says a chosen pattern is always
  used and that what cannot be honoured is refused before any try. A level that the pattern has no
  shape of (`adjective-noun` with `sentence`) is the same kind of conflict, and quietly dropping the
  level would show the visitor a name of the wrong length with no hint why; so core answers
  `GenerateError::LevelDoesNotFit` for every seed (judged first, by shapes, not by words), the server
  `400 level_does_not_fit`, and the page can show it by the level control. A grammar pattern has
  shapes of several levels, so with a level it draws only those (`phrase-grammar` with `short` makes
  2 words, with `one` or `sentence` is refused); without a level, every shape. A level and a word is
  the same: the word goes into a shape of the level, and when no pattern of the level has a slot for
  it (an unknown word goes only before a noun, so never in a name of one word; `dreaming` fits no
  sentence slot) the request is a `400 level_does_not_fit`. The fallback (`<Word> <Nouns>`) is
  only for a request with no level: with one, a stage that finds no name uses a name of the level
  found once for the request, like a chosen pattern's witness.
- **`GET /api/levels`, not a field of `/api/patterns`.** Levels are not patterns, a pattern has
  several of them, and `/api/patterns` is a list whose element shape (`id`, `label`, `example`) the
  picker and its tests depend on. A route of its own, `{"levels":[{id,label,example,words}]}`,
  changes nothing that exists, and the page reads the list from the server like the patterns
  (ADR-27). The types and `getLevels` are in `web/src/lib/api.ts`; the control is M8.7.
- **The tools take a level:** `generator_stats` and `generator_samples` have `--level`.

**The numbers** (10,000 seeds, six candidates; the first block is origin/main and the same run now,
the second the levels):

| | main | now, no level |
|---|---|---|
| distinct names | 9,857 | 9,857 |
| score per name | 75.77 | 75.77 |
| top word | fox 86 | fox 86 |
| themed names with no theme word | 0.0% | 0.0% |
| 10+ letter names | 5.1% | 5.1% |

| Level | distinct of 10,000 | score | themed names | 10+ letters | themed with no theme word |
|---|---|---|---|---|---|
| `one` | 3,551 | 79.62 | 36.4% | 24.2% | 0.0% |
| `short` | 9,516 | 73.45 | 36.1% | 4.3% | 0.0% |
| `phrase` | 9,852 | 76.99 | 41.9% | 4.8% | 0.0% |
| `sentence` | 9,674 | 73.49 | 26.9% | 4.7% | 0.0% |

**Consequences.** The table grows to 38 patterns in the API (a chosen grammar pattern is accepted
too), and a seed gives the same name with no level. A level makes `one` names from `compound`
(76%) and `single-noun` (24%) only: its 3,551 distinct names in 10,000 are the pool of those two
(about 5,000), so a one-word name repeats; its 24% names of 10 letters or more are the compounds
(`Thornsnail`), which count as one long word. The rule that a 2-word clause is `short` means a
`sentence` is always at least 3 words. Open: the share of a grammar pattern is one weight for
every level, which gives `short` more grammar than `phrase`; a weight per level, a `phrase`-only
pattern or a third grammar pattern are each a line or two in the file if the samples ask for it.
Silly shapes the grammar can make ("Pirates Crocked with Eels") come from the verb list, not the
grammar, and are as likely in the fixed sentence patterns. M8.7 adds the control.

## ADR-45: The level is a "Length" control of segmented buttons, filled from the API and judged by the server

**Context.** M8.6 (ADR-44) gave `GET /api/generate` a `level` and `GET /api/levels` the list. The
generator page needs a control for it (M8.7) that follows the rules of the pattern picker
(ADR-27, ADR-32): the page has no copy of the table, shows the server's refusals, and a URL fills
the controls without generating.

**Decision.**
- **Segmented buttons**, not a second select: there are only four levels plus Any, and one click
  shows all of them. They are radio inputs in a `fieldset` with the legend "Length" (a level is a
  word count, and "complexity" says less to a visitor), so the keyboard and screen readers get a
  radio group for free. The labels come from `GET /api/levels` (the `title` of each shows its
  word count and example); "Any" is the only one the page adds, and sends no `level`.
- **The page never decides whether a level fits.** It sends the request and shows a `400`
  (`unknown_level`, `empty_level`, `level_does_not_fit`) in the server's words by the buttons
  (`aria-describedby`); `word_does_not_fit` stays by the word field.
- **The URL** is `/generate?pattern=…&word=…&level=short`. Opening one fills the buttons without
  generating, and a link without `level` still opens with Any. As with the pattern, a `level` is
  held while the list loads ("Generate" waits), a level the list doesn't have is Any (and the URL
  the page writes drops it), and if the list fails to load only "Any" is offered, with a note.
- Changing the level does not change the pattern or the other way round: the page doesn't know
  which pairs fit, so a conflict shows as the server's `400` after Generate.

**Consequences.** A new level in core appears on the page with no frontend change. The cost is
that a level and a pattern that don't fit are found out on Generate and not before; offering
only fitting pairs would need the table of shapes in the API, which can come if visitors trip
on it.

## ADR-46: Invented words come from a two-letter model, hand-set sound rules and a fragment list of their own

**Context.** The names the maintainer liked best in the M10 trial were short words that sound like
old myths (`Moirai`, `Irkalla`, `Namtar`). Real ones are few and often taken. A prototype made
new ones with a letter model, and 12 of 14 were accepted; `Balduadb` and `Utnagnan` were too hard
to say. The words also need a safety check: the word lists are filtered by dictionary labels
before the blocklist sees them and patterns only draw listed words, so nothing stands in front of
an invented word. Core has no blocklist at run time. Blends, respellings and compounds of listed
words were planned earlier and are dropped.

**Decision.**

- **Model.** Core learns which letter follows the last two from the names of
  `crates/core/invented/names.txt` (the 185 of the prototype), by count. A word is walked from
  `SplitMix64(seed)` (the generator's stream), and at each step only the letters that keep the sound
  rules are offered. A dead end starts a new walk from the same stream. After 1,000 walks a seed
  takes one of four hand-written spare words, which a test holds to every rule. So the function
  always returns. In 10,000 seeds no word took more than 11 walks.
- **Sound rules** are constants in `invented/sound.rs`, each with its reason: 5 to 8 letters; no
  three consonants or vowels in a row; listed vowel pairs, listed consonants and pairs at the
  start, listed consonant pairs inside, listed endings, but none in `che` or `she` (the reader
  can't tell whether the `e` is spoken); no two or three letters twice in a row
  (the samples had `Neimimim` and `Heshesh`). A pair is listed when an English speaker can say it
  at sight, not when a source name has it (`tn` is in `Utnapishtim`). `y` is a vowel, except as
  the first letter, where a vowel must follow and it is a consonant (the samples had `Ymiat`).
- **New** means: no form of a word of the four lists; not a source name; not one letter from one
  (added, left out, replaced or swapped with its neighbour; `typo_distance` counts an unrelated
  replacement as two, so it is not used); not a piece of one (the samples had `Ersephon`); and
  no whole source name of 5 letters or more in it (`Khonsusa`, `Anzurvan`, `Yamasura`: a known
  name with letters added). Not from 4 letters: short names such as `hel`, `mot`, `yam` and `nabu`
  occur by chance in many harmless words. Of the 6,708 distinct words before this rule, 381 (5.7%)
  held a name of 5 letters or more, and 753 (11.2%) one of 4 or more.
- **Safety** is two checks. The word as a whole is no entry of `crates/wordlist/blocklist.txt`,
  which core compiles in with `include_str!`: the same file, no copy. Inside, the word has no
  string of `crates/core/invented/fragments.txt`, a hand-written list of slurs, profanity, sexual,
  hate-group and gross words, also read by ear (`ph` as `f`, hard `c` as `k`, `y` as `i`).

**The maintainer's reading.** The maintainer read the words of seeds 0 to 39 and found 3 hard to
pronounce (`Tialoche`, `Shareshe`, `Jollache`), 7.5%, within the target of 10%. They were the only
words of the 40 in `che` or `she`, hence that rule. `the` and `phe` stay: none was in the sample.
The maintainer also accepted the blocklist decision below.

**Entries of the blocklist are not all checked inside a word.** The issue asks for blocked words
inside it. Measured on the 6,651 distinct words of 10,000 seeds that pass the sound and newness
rules:

| Checked inside a word | words rejected |
|---|---|
| every entry of the blocklist (1,953) | 902 (13.6%) |
| entries of 4 letters and more | 299 (4.5%) |
| entries of 5 letters and more | 10 (0.2%) |
| the 155 fragments | 74 (1.1%) |
| (whole word on the blocklist) | 0 |

Most of the file is dull or technical words, harmless inside a new word: `Abalenos` and
`Allashum` would go. A length limit does not separate them: at 4 it still rejects 4.5%, at 5 it
misses the worst four-letter words. And the file lacks many slurs, which the import drops by
dictionary label (`nigger`, `kike`, `cunt` are not in it). The fragment list is a second list
with another rule, not a copy. So that the two don't drift, a test fails when a word of the
blocklist's slur or profanity sections is caught by no fragment and is not in the test's list of
mild ones (`ape`, `fool`, `tramp`, …). Rejected: checking the whole file inside (14% for no gain);
moving the fragments into the blocklist (the tool matches whole words only, and entries like
`nig` or `kok` are not words).

**Numbers** (10,000 seeds): 6,577 distinct words; 1.75 walks per word on average, 11 at most. Of
17,483 walks, 5,001 (29%) ran into a dead end, 2,351 (13%) were not new and 131 (1%) were
blocked.

**Consequences.** About 3 in 1,000 distinct words are real words or names that are in no list
(`legal`, `humus`, `marion`, `yamato` in `cracklib-small`): core has no larger dictionary. A word
can also sound like a name outside the source list (`Athene`), or hold a source name of 4 letters
(5.9% of the distinct words). Strictness by ear rejects some harmless words (`Alysis`, for the
`isis` in it). What a seed gives changes with the names, their order, the rules, the word lists and the two safety
files. The API does not use the words yet; M10.5 makes them one of its ideas. The pattern
generator is untouched.

## ADR-47: Names come from ideas with their own hand-picked words, not from patterns over word lists

**Context.** In two blind reviews the maintainer marked 63% to 87% of the generator's names bad,
and stronger words in the patterns changed that little ([name-reviews.md](docs/name-reviews.md)).
A pattern fills each slot almost independently, so "Owls of the Cape" is correct English with no
idea behind it. Of 45 unfiltered names of a prototype made from small ideas, each with its own
words, the maintainer rejected 5.

**Supersedes.**

- ADR-19: that names come from word lists and patterns. The server's tries stand.
- ADR-21 and ADR-23: the patterns, sentence frames and their word tags. ADR-22: all of it
  (mass nouns, plain nouns, compounds).
- ADR-24: how a word to include is placed. That any of its forms may be used and that it never
  blocks a name (without a chosen idea and level) stand.
- ADR-27: the pattern choice (not the dictionary import). ADR-29 and ADR-30: all of it.
  ADR-31: the slot rules; the lists stay as the tool makes them.
- ADR-32: pattern ids, the word-fit rule of slots and the witness. The principle stands: what
  cannot be honoured is refused before any try, for every seed alike.
- ADR-36: the data file of patterns and the pool weighting. That tries differ stands.
- ADR-37: that the generator reads word scores, and the syllable limits. The tool still scores.
- ADR-38, ADR-41, ADR-42: all of it (best of six, themes).
- ADR-43: the patterns it added. `nameshapes` still counts shapes, without the coverage part.
- ADR-44: the grammar, shapes and levels of patterns. A level is still the name's word count.
- ADR-45: only that the picker beside Length offers patterns.
- ADR-46: that invented words are not yet used.

**Decision.**

- **Six ideas**, in `crates/core/ideas.txt`, compiled in and parsed once: invented word
  (ADR-46), state falling apart, clash, world, unfinished scene, shifted
  saying. An idea has an id, a label, an example, a weight, its own word lists and its
  templates. A template is fixed words and slots, each naming a list of the idea, and is a
  phrase or a clause. A list has a kind (noun, plural, adjective, verb, past), which says what
  word to include fits its slots. A world is a scene with its own two lists, and no template
  takes from two scenes. A bad line fails the tests with its number. No slot grammar, syllable
  limits or classes: the words are few and picked to go together.
- **"Device and command" was dropped.** The prototype's seventh idea ("Tripwire Retreat") had 10 of
  13 names marked bad in the blind review and none good; the other six had 5 of 87.
- **Weights** are the prototype's shares, rescaled to 100: invented 35, state 15, clash 15,
  world 13, saying 12, scene 10. They are not scaled by pool size: the lists are short
  on purpose, and it would push nearly everything to invented words.
- **A draw** takes an idea by weight, then a template of it, then one of the names the template
  can make, all with the seed's stream. The templates are weighted by the **square root** of how
  many names they can make. An even draw of templates would repeat a template of three names
  ("Before the Calm") over and over; an even draw of names would give a two-slot template
  ("Dust Before Ash", 16 names) a third of all sayings. With the square root they have 9% and
  21% of them. An invented word takes its seed from the stream.
- **Every name is listed, then one is drawn.** The lists are so short that core builds all the
  names of a template, drops those a safety rule forbids, and picks one. There are no retries,
  fallback or witness, and whether options can give a name is whether that list is empty, which
  no seed changes: `check` and `generate_with` cannot disagree.
- **Level** stays the word count (ADR-44): `one` 1, `short` 2, `phrase` 3 to 5 words of a phrase,
  `sentence` 3 or more of a clause. Only invented words have one word. A chosen idea with no
  template of the level is `400 level_does_not_fit`.
- **The word to include** goes into a slot of the kind of one of its parts of speech (from the
  word lists), in that form. A word in a slot's own list always fits that slot, as written
  there, so a kept word can be used again. A word the word lists lack takes the kind of the idea
  list that has it, and a skin colour, which they leave out, is an adjective ("Black
  Cathedral"); any other word, adverbs included, is a singular noun. When the drawn idea has
  a slot for the typed form, half the draws take it. Fixed words are not keepable. The invented
  idea cannot hold a word (`word_does_not_fit`), and with level `one` no idea can
  (`level_does_not_fit`). An invented word drawn with the idea or the level chosen is not marked
  keepable, since keeping it would be refused.
- **Safety** holds for every name: the avoided names (now what these templates can spell, among
  them "Burning Cross" and "White Patient"), a list of hate slogans that a typed word would
  complete ("White Power", "Final Solution"), `blood` never with `soil`, and no skin colour
  directly before a person (marked `*` in the file, or a person noun of the lists). No word
  twice and none inside another (words of under three letters only count when equal), except a
  saying that names one list twice ("Dust Before Dust"). A test checks every word of the ideas
  against the blocklist of the word lists, with a short allow list that gives its reasons.
- **Tries** of a request leave out the ideas of the earlier tries, unless nothing is left.
- **API and page:** `idea` replaces `pattern`, `GET /api/ideas` replaces `GET /api/patterns`
  with the same element shape, and the picker is "Idea". An old `pattern=` is ignored like any
  unknown parameter.
- The word lists and `crates/wordlist` are unchanged. Core reads them for two things: an
  invented word is not a listed word, and the parts of speech and forms of the word to include.

**Consequences.** Names for a seed all change. Links with `pattern=` draw any idea, and clients
of `/api/patterns` break (the site is offline, M9). There are far fewer distinct names (about
3,500 in 10,000 seeds, most of them invented words): M10.11 and M10.12 lengthen the lists before
the release. Adding a word is adding it to a line; adding an idea is a few lines. A much longer
list would make listing every name per request with a word too slow, and then it needs a
different draw. In the blind review 15 of 100 new
names were bad and 38 of 50 old ones ([name-reviews.md](docs/name-reviews.md)).

## ADR-48: A word that names a group of people is never put into a name

**Context.** A word to include goes into any slot of its kind (ADR-47). Typing a group of people
therefore gave names such as "Undoing of Jews", "Burning Jews" or "Quarantine Muslims". No list
of avoided names can cover that: any group goes with any template and any word of a list, and
later ideas add more of them.

**Supersedes.** ADR-47: only that without a chosen idea and level a word to include never blocks
a name. The rest stands.

**Decision.**

- `crates/core/groups.txt` lists the words for religious, ethnic and national groups, sexual
  orientations, gender identities and disabilities, and the slurs for them. Its header says what
  stays out: words with another common meaning, historic peoples, general words, mental health
  and country names.
- Such a word is refused before any try, with or without an idea and a level, for every seed
  (ADR-32). Whatever its case, the whole word must match.
- The API answers `400 word_does_not_fit` with a message of its own, so the page needs no change.
- An invented word that happens to be on the list is not marked keepable.
- Refusing the word whatever the template was chosen over judging which names with it are
  harmless: "Collapse of Arabs" is no better than "Burning Arabs".

**Consequences.** Names without a typed word do not change. A harmless name with such a word, say
"Gentle Jews", cannot be had either. A list of words is never complete: a group it lacks, a
compound ("antisemite") or a look-alike spelling in another script still goes into a name. A new
idea word must not be on the list, which a test checks, since a kept word would then be refused.

## ADR-49: Whole names, judged one by one, sit next to the templates

**Context.** The blind reviews of M10.11 (#154, [name-reviews.md](docs/name-reviews.md)) showed
that words combined from long lists give weak names, however the words are picked. The short lists
of ADR-47 give better ones but repeat them: 3,550 distinct names in 10,000 seeds. Whole names that
a person has read, each one, do better: the maintainer marked 393 hand-written ones and found 278
good, 176 phrases and 102 shifted sayings. A check of those 278 on 2026-12-23 against MusicBrainz
and Discogs found many phrases taken: of the 176 phrases 124 were red, 35 amber and 17 green, of
the 102 sayings 1 red, 2 amber and 99 green. So the sayings carry this, and taken names are left
out. After the blind review two more sayings went: 52 phrases and 99 sayings are in.

**Supersedes.** ADR-47: the weights; that every template has a slot; that the words of the ideas
and of templates are letters only; and that no word is twice in a name or inside another, for
whole names. The rest stands.

**Decision.**

- A new idea, **found phrase** (`found-phrase`, "Lemon Zest"), of whole names only. The whole
  sayings join the shifted saying. Its templates stay, but for "Let Sleeping {} Lie": all four of
  its names in the blind review were bad.
- A whole name is a template without a slot, written `whole phrase <name>` or
  `whole clause <name>` in `ideas.txt`. The keyword keeps a forgotten `{}` in a `phrase` or
  `clause` line an error. Phrase or clause sets the level as for templates, so a name of six or
  more words is a clause. A name is in the file once.
- **The draw is unchanged.** A template is drawn by the square root of its number of names, so a
  whole name weighs as much as a template with one name. The 99 sayings weigh 99 and the eight
  saying templates 16.7 together: the templates keep about **14 %** of the shifted sayings, about
  4 names in 100 of all, and the whole sayings get the rest.
- **Nothing to keep, no word to include.** No word of a whole name is keepable or counts as a
  content word. A whole name takes no word to include: with `found-phrase` chosen, any word is
  `word_does_not_fit`, as for the invented word, and a shifted saying with a word is one of the
  templates.
- **Apostrophes.** A word of a whole name may have one inside ("Don't Stop the Sunrise"). The
  words of lists and templates may not, since they can be sent back as the word to include.
- **Safety.** A whole name may repeat a word or hold one inside another ("Here Today Here
  Tomorrow"), since a person read it. The avoided names, the hate slogans and the other rules of
  ADR-47 hold, and a test keeps the words of ADR-48 out. The blocklist test covers whole names,
  with a reason for each word it lets through: most are blocked there as a dull noun or a verb.
- **Weights.** Invented word 45 and shifted saying 28: invented words read best, and the whole
  sayings were approved and are mostly free. Found phrase 10, as phrases are more often taken and
  there are fewer of them. World 5 and unfinished scene 5, whose short lists repeat soon. State
  falling apart 4 and clash 3, the two ideas with the most bad names in the blind reviews. The
  lists of those four don't change. The build that was reviewed had 45, 25, 8, 5, 5, 7 and 5.
- The tone of a whole name (dark, neutral, bright) is a comment in the file, for M10.14. It is
  not part of the API.

**Consequences.** Names for a seed all change. 10,000 seeds give 4,192 distinct names instead of
3,550, most of them invented words. With 99 whole sayings and 52 phrases, a visitor who draws many
names sees them again. A state falling apart, a clash, a world or a scene comes up seldom; all are
still there on request, and they and the saying templates are where a word to include goes. A name
that was free on 2026-12-23 may be taken later: the site checks every name live. Adding a name is
adding a line, after a person has judged it and checked it is free. In the blind review 15 of 100
new names were bad and 32 of 100 old ones ([name-reviews.md](docs/name-reviews.md)).

## ADR-50: A list of names without checks, made in core and shared out by the weights

**Context.** The page shows one name after up to three full checks, and MusicBrainz allows one
request a second (SPEC §3). Finding a name means looking at many. Making a name is cheap; only
the check is slow (#147).

**Supersedes.** Nothing. It adds to ADR-19, whose generator offers only names that check green:
these names are not checked, and the response says so.

**Decision.**

- `GET /api/names` answers with up to 20 names and their words, `"checked": false`, and no
  verdict, source data or idea id. No source is asked.
- **The list is made in core** (`generate_list`), a pure function of the options, a count and a
  seed; the server draws one seed per request and has no rule about which names go together.
  What can be drawn is built once per list.
- **The weights share the list, not an even split.** An even split over the ideas would fill it
  with the ones the blind reviews marked worst. Each idea that fits gets its weight's share of
  the count, rounded down or up, by systematic sampling: one random start, then equal steps over
  the summed weights. Over many seeds the average is the weight, so an idea with a small weight
  is in some lists and not in others. The names are then shuffled. With a chosen idea every name
  is of it.
- **No template twice over.** Names of one template look alike without sharing a word ("Where
  Kings Fear", "Where Saints Fear"). Within an idea a name is drawn from the templates the list
  has used least that still have a free name, among those by weight as for a single name. So a
  template comes again only after every other one with a free name. A whole name is a template of
  its own. An idea with one template is not affected, and `generate_with` is not changed.
- **No repeats.** No two names of a list are the same or share a content word, the word to
  include excepted. A whole name has no content words (ADR-49), so its words of three letters or
  more are compared instead, with other whole names and with content words, but for the function
  words of three letters the whole names use (the, you, for, and, all, was, who, not, has, let,
  out, too, its, but). Two words are the same if they are forms of a listed word, or one is the
  other with a regular ending (`s`, `es`, `d`, `ed`, `ing`): the word lists lack many words of
  the ideas (`king`, `drown`).
- **When an idea runs out**, its places go to the others that are left, again by weight. When
  none is left, the list is shorter than asked for; that is not an error. Names are drawn from
  what is left, so nothing is drawn again until it fits. Only invented words, which are not
  listed in advance, get a bounded number of draws per place.
- **Refusals** are those of `GenerateOptions::check`, for every seed, before anything is made
  (ADR-32). Options it accepts give at least one name. The server shares the parsing of `word`,
  `idea` and `level` and their `400`s with `/api/generate`.
- **No rate limit.** A list sends nothing upstream, so it does not count against the limit for
  uncached checks, and it is cheap enough to need none of its own. Core made 20 names, in
  release on an 8-core desktop (2,000 seeds each), in:

  | Options | Median | Slowest |
  |---|---|---|
  | none | 2.4 ms | 4.7 ms |
  | `word=wolf` | 0.7 ms | 1.9 ms |
  | `word=zephyrine` | 0.6 ms | 1.5 ms |
  | `idea=shifted-saying` | 4.7 ms | 8.3 ms |
  | `idea=invented-word` | 1.0 ms | 2.3 ms |

  The first call of a process, which also reads the word lists and ideas, took 9 ms.
- `/api/generate` does not change: the same seed and options give the same name.

**Consequences.** A visitor sees many names at once, some of them taken: a name of the list is
never free until it is checked, which the page has to say (M10.10). Lists with a chosen idea of
few words are short (an unfinished scene: 8 names). A much longer list of words, or many more
whole names, would make each list slower, and then a limit or a different draw is due.

## ADR-51: The generator page shows a list of unchecked names in the place of the tries

**Context.** `GET /api/names` (ADR-50) gives up to 20 names that no source was asked about. The
generator page needs a place for them (M10.10) that never lets a name pass as free.

**Decision.**

- **A second, quieter button**, "Show many names", next to "Generate a name". It sends the same
  idea, length and word, no `count`, and puts the setup in the URL in the same way. Opening a
  URL still asks for nothing.
- **Not checked, and no verdict.** The heading and every entry say "not checked". An entry has
  no badge or verdict colour: the name, "Check" (its result page) and Keep on its `keepable`
  words.
- **One result area.** A list replaces the tries and the found name, and generating replaces the
  list. What is shown stays until a new list arrives, so a refused or failed request never
  loses names. A newer request for a list stops the older one. "Generate a name" waits for a
  list, and "Show many names" for a generation.
- **No wait for lists.** A list costs no checks, so the countdown after a refused try holds back
  only Generate and Keep on tries, and goes on when a list has replaced the try.
- **Back brings the list back.** The route keeps the list and the controls in SvelteKit's
  `snapshot` (`$app/navigation`), so checking one name doesn't lose the others and nothing is
  asked again. The tries are not kept, as before.
- **And the place in the list.** SvelteKit sets the scroll position before it restores a
  snapshot, while the page is still too short for it. So the snapshot also holds the position,
  set again once the list is rendered, and the loaded ideas and levels, so that the controls
  above the list have their height at once.
- **Keep leads to the new list.** When its list arrives, the focus and the view go to the list's
  heading, since the pressed button is gone. A word the server marks `included` has no Keep.
- **The idea picker** draws its chosen option in a box of its own, which can wrap it: a native
  `select` cuts a long label off. The `select` lies unseen on top of that box, so the keyboard,
  screen readers and the list of options are those of the browser.

**Consequences.** A list is lost with the tab, or by leaving the page other than by history.
The picker's box and its focus ring are the page's to style.

## ADR-52: Two ideas for bright and neutral names, and words that are never included

**Context.** The maintainer finds that the names all seem a little dark and fit metal bands: the
lists of the ideas are mostly ruin, grief and violence (#161). The reviews of #154 had shown
that brighter words in the same free combinations would not help. And a typed `hitler` or
`auschwitz` gave names such as "A House of Hitler", which friendly patterns would make worse.

**Supersedes.** ADR-49: the weights; that found phrase has only phrases; and its counts. The
rest stands. ADR-48: only that a word is refused for naming a group and for nothing else.
ADR-47: only the kinds a list can have.

**Decision.**

- **Sunny side** (`sunny-side`, "Breakfast With Foxes"): 14 friendly patterns around a small
  noun, with their own nouns, plurals and places. **Colour and taste** (`colour-and-taste`,
  "Honey Static"): a colour or taste before a thing. Each pattern has a thought of its own, and
  its words were judged in it.
- **57 whole names** join found phrase: moments, places, scenes and three train names, none
  taken on MusicBrainz and Discogs on 2026-12-24. "Last Train to Summer", "to Lemon" and "to
  Silence" are whole names on purpose: a pattern "Last Train to *x*" would take a typed place
  name, and that could be terrible.
- **A `place` list** takes no typed word but its own, so no "Weekend at the Justice".
- **How they were chosen.** The maintainer marked two lists. The first had 104 hand-written
  names: 90 good, 10 fine, 4 bad. The second had 116 names with harder words and random colour
  pairs: 92 good, 19 fine, 5 bad. The patterns "Kid X", "Planet X" and "Sunday X" were
  dropped. Of 59 good whole names, 5 were taken.
- **Weights:** invented word 36, shifted saying 20, found phrase 16, sunny side 14, colour and
  taste 6, and 2 each for world, unfinished scene, state falling apart and clash. The four dark
  ideas with short lists stay, seldom drawn. The new ideas stand after the invented word in the
  file, and so in the picker.
- **Refused words.** `crates/core/refused.txt`, next to `groups.txt` and read the same way:
  surnames of leading Nazis without another common meaning, "nazi" and its forms, the names of
  the well-known camps, holocaust, shoah, genocide, swastika, gestapo and kkk. The API answers
  `400 word_does_not_fit` with "\"<word>\" can't be used in a generated name", as the group
  message would not be true for them.
- "Wolf Parade", which the sunny side can spell, is a band's name and never made.

**Consequences.** Names for a seed all change. 10,000 seeds give 3,887 distinct names instead of
4,192: there are fewer invented words, and whole names and short patterns repeat. The sunny side
reuses about two dozen nouns, so a visitor who draws many names sees "Summer" and "Silence" often,
and a list of 20 holds each noun once. Both lists of refused words are never complete: a name
not on them, or a look-alike spelling, still goes into a name. A new idea word must not be on
either list, which a test checks.

## ADR-53: A name of the list is checked in its box

**Context.** "Check" on a name of the list led to its result page, so looking through 20 names
meant leaving the list for each one. The maintainer wants the answer where the link was, and to
try a variation of a name in the same box (#170).

**Supersedes.** ADR-51: only that "Check" leads to the result page, that every entry says "not
checked" and that an entry has no badge or verdict colour. A name that was not checked still has
none.

**Decision.**

- **In place.** "Check" is a button that asks `GET /api/check` once. The line that said "Not
  checked" shows "Checking…", then the verdict's badge in a small size and "More info", which
  leads to the result page. Reason, counts, matches and availability stay there.
- **Not a clear answer.** Lower confidence is marked with those two words. With confidence
  `none` the line says "Couldn't be checked" and offers a new try, whatever the level says. A
  failed request says "Couldn't check".
- **Changing a name.** "Edit" turns the name into a field; "Check" or Enter checks what it says,
  Escape or "Cancel" leaves it, and "Undo" brings the generated name back. A box keeps each
  answer with the exact name it is for and shows only that of the name it shows. A blank name
  and a name already answered are not asked for. A `400` is shown at the field and the box keeps
  its name. Keep is hidden while the name is changed: it is for the generated words.
- **Limits.** The limit is per visitor, so a refused check makes every "Check" and "Generate a
  name" wait, with one countdown. Lists and Keep go on working. Several checks may run at once.
- **Late answers** are dropped if the box shows another name, or is gone with its list or the
  page. The server finishes a started check anyway, so nothing is cancelled.
- **Back** brings back the changed names and, of each answer, the level and confidence, which is
  all a box shows. A running or failed check comes back as not checked.

**Consequences.** The page still computes no verdict, and the API did not change. An answer in a
box is as old as the list; the result page says when it was checked. With a long verdict, the
lower-confidence mark takes a second line, so that box grows by a line.

## ADR-54: Bright names for a typed verb, and more refused words

**Context.** M10.14 gave typed nouns and adjectives bright names (ADR-52). A word that is only a
verb ("dance", "sing") still gave nothing but the unfinished scene, one of the darker ideas
(#172). And words for rape, sexual abuse and lynching were accepted, which verb patterns would
make worse.

**Supersedes.** ADR-52: the weights, and that the refused words are only about Nazis, the camps
and genocide. ADR-49: that only the words of whole names may have an apostrophe. The rest of
both stands.

**Decision.**

- A new idea, **small story** (`small-story`, "The Summer I Swam"), with ten patterns: Robots
  Can't, Teach Me to, Too Shy to, Don't Forget to and Nobody Told Me to *verb*; *verb* Before
  Breakfast and in the Kitchen; The Night We, The Summer I and Everybody *past*. It has 13 verbs
  of its own, plain and past, the same verb at the same place in both lists. Build and cook did
  worst and are left out. It follows colour and taste, so the bright ideas stay together.
- **How they were chosen.** The maintainer marked 70 names, 14 patterns with 5 verbs each: 55
  good, 10 fine, 5 bad. The patterns "Let's *verb*", "We Came to *verb*", "*verb* Until Monday"
  and "We *past* Anyway" were dropped.
- **Weights:** invented word 33, shifted saying 18, found phrase 15, sunny side 12, small story 8,
  colour and taste 6, and 2 each for world, unfinished scene, state falling apart and clash.
- **Levels** need no new rule: "Everybody Danced" is `short`, "The Night We", "The Summer I" and
  "Too Shy to" are `phrase`, and the other six are clauses, so `sentence`.
- **A typed verb** goes into these slots by the rules there were: "dance" or "danced" gives
  "Teach Me to Dance" and "Everybody Danced".
- **Everyday verbs.** The word lists lack many: `crates/wordlist` leaves out the verbs of eating,
  thought, contest, social life, possession, being and weather, very common ones (look, see,
  begin) unless of motion, the body or feeling, and some on its blocklist (kill, climb). Adding
  them to `verbs.txt` would change which invented words come out, so `everyday_verbs.txt` lists
  151 of them by hand, with every form, and core reads it only for the word to include. A `*`
  marks a word that is practically only a verb: it is no longer a noun ("Hello Eat" is gone).
  The others keep their noun names, but for a past form ("Hello Fought" is gone). Be, have,
  can, must, get and put are not on it, nor verbs that would be ugly in the patterns (hang,
  shoot, stab, strip).
- **Apostrophes.** A fixed word of a template may have one inside ("Can't"). A word of a list
  may not, since it can be sent back as the word to include.
- **One verb per list.** No ending turns "think" into "thought". The list comparison takes the
  pasts of the everyday verbs that an idea has in its own list, and of no others, so that lists
  without a typed word don't change. A test checks every pair of the idea.
- **Titles.** "Don't Forget to Dance", "Everybody Hurt" and "The Night We Met" are songs and are
  never made. Other names that sound suggestive with a suggestive typed verb are accepted.
- **Refused words.** `refused.txt` also has the words for rape, sexual abuse of adults and
  children, and lynching, with their forms and spellings, sodomize among them. "lynch" is a
  surname and is refused all the same: "Teach Me to Lynch" is worse than losing it. Words whose
  common meaning is another one (abuse, assault, touch, groom, violate, force) are not on it.

**Consequences.** Names for a seed all change. 10,000 seeds give 3,795 distinct names instead of
3,887: there are fewer invented words. A list with a typed verb such as "sing" or "eat" has 14
names, of the small story and the unfinished scene ("dance" has 13, as its song is left out);
before, "sing" gave 4. A list of the small story alone has at most 13, one per verb. In a very
long list the unfinished scene gets fewer names than before, as the small story has some of its
verbs.

## ADR-55: The shortlist stays in the browser, holds names only, and checks none by itself

**Context.** A new list on the generator page replaces the old one, so a good name is lost
unless the visitor writes it down (#171). Accounts were turned down for v1 (Q11).

**Decision.**

- **Where.** In `localStorage`, under one key, `ubn.shortlist`, as
  `{"version": 1, "names": [...]}`. The server has no part in it and the API did not change.
- **What.** Only the names, exactly as the visitor saw them, newest last. No verdict, date or
  setup: a stored verdict would go out of date and pass for a current one. Names that differ
  only in case or in spaces around and between them are one, and the first spelling stays. This
  is not the matching of `crates/core`: "Black Bird" and "Blackbird" are two entries.
- **A limit of 100.** "Save" refuses the next one and says why. A stored list that is longer is
  kept whole.
- **A value that can't be read** (no JSON, another shape, a blank or non-text name, or any
  other version) is never written over. The shortlist starts empty and lives in memory, the
  site says so, and only "Discard the stored list", after a question, removes the old value. So
  a newer version of the site keeps its list when an older page is still open.
- **A browser that stores nothing** (blocked, private, full) gets the same list in memory, with
  a note. Every change reads the stored list first, so that tabs don't undo each other; a
  change that could not be written is kept and applied again to what is stored at the next
  change or event of another tab.
- **No check by itself.** Twenty names checked on opening the page would use up the visitor's
  20 new checks a minute (§8.2), for names they may not care about today. "Check" asks for one,
  as in the generator's list, whose box the page uses (ADR-53).
- **Back** brings back the answers and the chosen names with SvelteKit's `snapshot`, as on
  `/generate` (ADR-51). It lives in the history entry and `sessionStorage`, for this visit only.

**Consequences.** The list belongs to one browser: it does not follow the visitor to another
device, clearing the site's data removes it, and there is no link to share it (a compare link
does that for five names). A name with a comma can be saved but not compared (§7.2). A later
format needs a new version number and code that reads version 1.

## ADR-56: Logos are drawn by rules, in a pure crate

**Context.** A band that has a name wants to see it as a logo (M12). Image models cost money for
each picture, need a key, and their terms and the copyright of what they give are unsettled. The
exploration ([docs/logo-exploration.md](docs/logo-exploration.md)) drew ten styles by rules, and
the maintainer marked Groove good 12 times of 12 in a blind sheet.

**Decision.**

- **By rules.** Own letters as lines on a grid, drawn with a pen. Groove needs no font.
- **A crate of its own, `crates/logo`,** pure as `crates/core` is (ADR-2): no IO, no async, no
  server types. It builds for `wasm32-unknown-unknown`, which CI checks, so that the browser can
  draw. It does not depend on `ubn-core` (only its tests do, for names), and core not on it: a
  logo needs a name's words and letters as typed, not the keys that names are compared by.
- **The same everywhere.** The random numbers are SplitMix64, written out in the crate. Sines,
  cosines, angles and roots come from `libm` (pinned), never from the platform. The SVG has whole
  numbers only, 500 units to the height of a letter.
- **One polygon crate, `i_overlay`, pinned at 9.2.1,** and used for union and difference only.
  Strokes, corners and curves are the crate's own. Compared (December 2026):
  - `i_overlay` (MIT or Apache-2.0): pure Rust, builds for WebAssembly, works in integers, so the
    result does not depend on the platform. Released often (9.2.1 of 27 November, 9.5.0 of
    24 December), so the version is pinned. Chosen.
  - `clipper2` and `clipper2-sys` (MIT/Apache-2.0, MIT) and `geo-clipper` (ISC, last release
    February 2025) wrap the C++ library Clipper2 or Clipper: a C++ toolchain for WebAssembly.
  - `clipper2-rust` (BSL-1.0): a young port of Clipper2 in Rust, two major versions in December
    2026.
  - `linesweeper` (MIT/Apache-2.0): young (0.5), for curves, and larger.
- **Marks are cut, not laid on.** Accents, bars and dots are filled, with a clear space cut into
  the lines under them.

**Consequences.** Each new look is drawing work in code, and a person has to judge it with the
blind sheet. A new version of the crate or of `i_overlay` may draw a saved name, seed and slider
differently: the tests pin a few logos, so that this is never by accident. As WebAssembly, Groove
with its letters is about 440 KB, 160 KB compressed.

## ADR-57: Themes are looks only: one stylesheet each, loaded when chosen

**Context.** The maintainer wants a look for each kind of band (#173, #195), chosen from
sketches. Today's look was written as utility lists repeated through the pages, which nothing
could restyle, and a theme may be light, so colours that stood for two things had to be told
apart. Names keep having no genre (M10.8).

**Decision.**

- **Parts and roles.** Buttons, choices, fields, boxes, badges, links, headings, shown names,
  header and footer are `ui-*` classes, defined once in `app.css` from tokens that name a role
  (the main button's fill, the text on it, the box behind an entry) and not a colour. The
  tokens' own values are the default look, "Classic".
- **A theme** is one plain stylesheet, `web/static/themes/<id>.css`, that sets the tokens under
  `[data-theme="<id>"]` on `<html>` and adds its ornament, its fonts, and one entry in
  `lib/themes.ts`. Being unlayered, its rules win over Tailwind's layers.
- **Looks only.** A theme changes colours, type and small details. It changes no layout, no
  text, no name the generator makes and nothing about a verdict. Verdicts stay green, amber and
  red, apart from the accent, with their icon and words; every theme meets WCAG AA, which a
  test checks from the stylesheets. Ornament is hidden from screen readers, keeps clear of text
  and stands still with reduced motion.
- **Loading.** The stylesheets are static files with fixed addresses and the build's version
  behind them, so that a script in `app.html` can name one before the app's own files exist. It
  writes the chosen theme's `<link>` into the head, which holds the first paint back until the
  stylesheet is there. `hooks.server.ts` puts the ids into that script at build time, so the
  list has one place. Fonts from npm are copied from their packages at build time, only the
  files a theme names. Classic loads nothing of this.
- **Storage.** `localStorage`, one key, `ubn.theme`, the id only. An unknown id, a browser that
  stores nothing and a stylesheet that can't be loaded give the look there was (at the start:
  Classic), without a message; a failed load keeps the stored choice for the next visit. Tabs
  follow each other through the `storage` event.
- **The switcher** is a native select in the footer. The header already has three links, which
  fill a phone's width.

**Consequences.** A new theme touches its stylesheet, its fonts and the list. The stylesheets
are not minified or hashed, and a font file of a theme keeps its name, so a changed own font
needs a new name to get past a browser's cache. A visitor who chooses in the footer sees the
page change around the switcher, which stays where it was on screen. The policy of the site
would have to allow the inline script, if it ever gets one.

## ADR-58: Logos are drawn in the browser, by the crate as WebAssembly

**Context.** Visitors need a way to the logos of ADR-56 (M12.4). The server could draw them, or
the browser. Hosting is a free small server (ADR-40), a slider and "Six more" ask for many
logos, and a band's name need not go anywhere for them.

**Decision.**

- **In the browser.** `/logo` asks the server for nothing but its files. Drawing costs the
  server nothing and no name is sent for it. (The name is in the page's URL, so opening a link
  or a reload does name it to the server, as with any page.)
- **A crate at the edge, `crates/logo-wasm`,** with a few exports written by hand around
  `ubn-logo`, and `web/src/lib/logo/wasm.ts` as the other side. Compared (December 2026):
  - Hand-written exports: two calls, strings through two buffers. No dependency, no tool beyond
    Rust's `wasm32-unknown-unknown` target, no `unsafe` block; about 100 lines on each side,
    which have to be kept in step (a test runs them against the built file).
  - `wasm-bindgen` 0.2: generates both sides and their types. It adds about ten crates, and its
    command line tool has to be installed at the crate's exact version, locally, in CI and in
    the image. Worth it for a larger surface than this one.
- **In a worker,** off the main thread. The page asks for one logo at a time and chooses the next
  only when that one is there, so a dragged slider never queues up work.
- **Built by one command,** `pnpm --dir web engine` (`web/build-engine.mjs`), which `pnpm dev`,
  `build` and `test` run first. The file is not committed. The Dockerfile builds it in a Rust
  stage of its own. Profile `wasm`: optimised for speed, link-time optimised. (ADR-63 changes the
  first: small by default, and fast only in the geometry.)
- **As a picture.** The page shows the SVG as the source of an `<img>`, where it can run nothing
  and become no markup of the page.
- **The styles come from the engine,** each with a stable id and its name. The page has no list
  of its own.

**Consequences.** Contributors who build the frontend need the WebAssembly target (without it
`pnpm dev` and `pnpm test` warn and go on, without the logo page). The engine with Groove is
about 425 KB, 160 KB compressed, loaded on `/logo` only; the server sends it uncompressed, as it
does every file. A browser without WebAssembly gets no logos, and the page says so. The page's
seeds are its own choice from 0 to 999999999, a part of the crate's 64 bits, since a JavaScript
number holds no more than 53.

## ADR-59: Own letters first, open fonts second

**Context.** For rock, soul and posters a good font, set well and bent as one block, is the right
start, and the prototypes of Stack, Script, Paper and Bubble did well in the first blind sheet
(#193). ADR-56 draws without a font. A font has a licence, a size, and letters that everybody has.

**Decision.**

- **Own letters first.** A style gets letters of its own where the look is in the strokes (metal,
  Groove), because only a program that knows the strokes can make something grow out of them. A
  style may start from a font where the look is in the setting, the bend, the shadow or the paper.
  The crate draws those itself, and sets the letters by the room between them.
- **Only fonts under the SIL Open Font License,** each in `crates/logo/fonts/<font>/` with its
  `OFL.txt`. `tools/letters/logo_fonts.py` fetches them at a fixed commit, checked by hash, and
  cuts them down to the letters of SPEC §6.7. **A font with a reserved name is shipped as it was
  published, or not at all.** A test reads that from the licence and from the font's own records:
  Coiny reserves its name only there.
- **Seven fonts,** chosen by the maintainer from a sheet: Anton, Shrikhand, Bevan, Dela Gothic One,
  Bagel Fat One (cut down), Oleo Script Bold and Coiny (whole). Which style uses which is one table
  in `fonts.rs`.
- **The same characters in every style.** The crate's own letter set decides what is refused. What
  a font lacks is made of its base letter and the accents of the crate.
- **`ttf-parser`, pinned at 0.25.1,** reads the outlines. Pure Rust without dependencies or `unsafe`,
  MIT or Apache-2.0; used without its layout features. `skrifa` does more (hinting, variable fonts)
  and brings several crates. Outlines turned into a file of our own would be a changed font in
  another format, with the same duties and one more step. The outlines are plain additions and
  products, so they are the same everywhere; `libm` does the rest, as in ADR-56.
- **Loaded with their logo.** Natively the fonts are built in (`draw`). The engine of the browser
  has none (`draw_with`): it names the font it lacks, the worker loads that file and draws again.
  Built in, all seven would add 146 KB to the 366 KB of the compressed engine and 290 KB to what
  the server sends, which is not compressed, for visitors who only want Groove too.
- **Layers with a role.** `Shadow` and `Paper` join `Letter` and `Line`. No two layers touch: a gap
  is cut between them. So one colour works, and an export can colour them (M12.6).
- **The licences are on a page,** `/licences`, linked from the footer: every font of the pages, the
  themes and the logos, with its copyright line and its text. The list is made from what is built
  in, and a font without a licence stops the build.

**Supersedes.** ADR-56: that logos are drawn without a font, and that `i_overlay` is used for union
and difference only (now also for what two shapes share, and to clean outlines that were moved).

**Consequences.** A style from a font can look like everybody's font, so it has to earn its place in
the setting. A new font needs its licence read, also inside the file. A visitor who looks at all
styles loads up to seven more files, and one that doesn't load stops the page's engine, with "Try
again". Another choice of font draws a saved logo differently.

**Added (#220).** The rule for reserved names holds for the fonts of the pages and the themes too,
checked by a test of the frontend. Pop's Righteous is therefore the published file, whole, and
Jazz's small text is STIX Two Text in place of Source Serif 4. STIX Two Text reserves only the name
of another font ("TM Math"), so it may stay cut down.

## ADR-60: What a logo promises

**Context.** A logo is of use only outside the site, so visitors can take it with them (M12.6). Then
it is on a poster, and people ask what they may do with it, whether it is theirs, and whether it
prints. The project can't answer all of that, and it should not look as if it did.

**Decision.** What a downloaded logo promises:

- **It is the logo on the page.** The same outlines, as an SVG file or as a PNG made of that file.
  The style, the seed and the slider are in the file's description, so it can be drawn again, until a
  new version of the crate draws differently (ADR-56).
- **It is only shapes.** No font to install, no script, no link, no picture inside. Whoever opens it
  gets a title, a description and paths. Letters from open fonts are outlines too, which their
  licence allows without a credit (ADR-59).
- **It stays in the browser.** The engine makes the SVG and the browser's canvas the PNG. Nothing is
  sent or kept, and nothing is saved without a click.
- **It can be seen.** The colours of a style are chosen in the crate, next to the drawing, and
  tested to stand out from black and from white, since the background is transparent.
- **A hint about print, not a guarantee.** The crate looks for lines, not for points, that are thinner
  than 0.3 mm on a print 30 cm wide. The narrowest place of a logo would say nothing: every blade ends
  in a point of no width. So the shape is opened with a disc of 0.3 mm (made narrower by half and
  wider again), and what that takes away is judged by its form. Gaps are not judged.

What it does not promise, said in plain words by the buttons (SPEC §5.4):

- **No rights of the project.** We claim none, and ask for no credit.
- **Not checked against real logos.** There is no source to ask, and a likeness is a matter of taste
  and of courts.
- **Perhaps no copyright for the band either.** A work made by a click may not be protected.
- **No legal advice.**

Considered and left out: one ZIP with everything (a dependency, for files that are taken one at a
time), PDF and EPS (drawing programs make them from the SVG), a background colour (every program can
add one, none can take it away cleanly), and a choice of colours (that belongs to a drawing program,
or to a later item).

**Consequences.** A new style needs its colours in `colours.rs`; the tests say when a pair is too weak.
The files of a logo take about one and a half times as long as its drawing, so they are made only for
the chosen one, after the six. A logo in a file does not change with the site; the one behind a link
may. At 32 pixels a few marks are weak, because the letter itself is: the I of every metal look is a
bare stroke, the N of Groove an arch, and in Script the tail gives an I and an F a foot.

## ADR-61: Signs and names that are never drawn

**Context.** Spiky letters can turn into Nazi signs without anyone wanting it: "Glass Moss" has two
pairs of S. In Germany § 86a of the criminal code covers the signs of banned organisations and also
those that look confusingly like them; official brochures name the Sig rune, the swastika, the
equal-armed Celtic cross and slogans such as "Sieg Heil", and list others, such as the Wolfsangel and
the black sun, as signs that the scene uses
([docs/logo-exploration.md](docs/logo-exploration.md#risks), sources 13 and 14). And people will type
hateful names on purpose. This record says what the project does about it. It is no legal advice, and
passing our test says nothing about the law.

**Decision.**

- **Names are refused in core** (`ubn_core::refused_part`), by the words of `refused.txt` (ADR-52,
  ADR-54) and the hate slogans that the generator never makes. The lists are the same, not copies.
- **A short list of slogans for typed names only,** which no template can spell: of the NSDAP, the SA,
  the SS and the Hitler Youth, the words over the gates of the camps, and the names of two neo-Nazi
  groups banned in Germany. Each has its basis in a comment. What is mainly something else is left out
  ("Heil" or "Honour" alone). The list is ours, and the maintainer decides on additions. The
  generator does not read it, so its names stay the same.
- **"Lynch" is allowed in a logo** (the maintainer's decision), since it is a common surname. Its other
  forms (lynching, lynched, lynches, lyncher) are no names and stay refused. As a word to include,
  "lynch" is refused as before (ADR-54): there a verb pattern would use it. The exception is in core,
  not in `refused.txt`. So "Lynch Mob" is drawn too.
- **"Lynch" before a group of people is refused** (M12.20). The exception for the surname and the rule
  that a group's name is no reason (below) together let through a call for violence that neither meant
  to allow. So "lynch" right before a word of `groups.txt` is refused, also with articles and other
  words between them that only say which or how many ("all those"). The page names the whole part.
  "and", "&" and any other word between them break it: "Lynch and the …" is how a band is named. It is
  read like a slogan, so the words may be run together. Two limits keep names apart from the call, both
  found by putting "Lynch" before every word of the artist names of the MusicBrainz sample: "a" and
  "an" run into the next word count only if they are run into the word before them too (or "Asami" and
  "Agerman" would be refused), and a word of the list needs a letter ("1980" reads as "igbo", "140" as
  "lao"). The list is the one of ADR-48, read in core and not copied, so a new word in it also counts
  here.
- **Read as a person would write it on purpose:** any case, accents put on or left out, signs or
  spaces between letters, digits for letters, drawn-out letters. Only whole words count, or "Grape",
  "Ashkenazi" and "Therapists" would be refused.
- **Numbers.** 1488 is refused. 88 and 18 are drawn, since many bands have them, but not in a **sharp**
  style, where they read as what they are to neo-Nazis. Sharp are the eight metal and root looks, whose
  letters run out into blades, torn ends or roots. Shards is one of them, as its letters are knives.
  Each style says so itself, so a new one can't be forgotten.
- **A word that names a group of people is drawn,** unlike ADR-48: the visitor typed a whole name, and
  no template adds a verb to it. The one exception is "lynch" before it (above), which is a verb there.
- **The engine refuses,** before it draws, takes files or makes a small mark (`crates/logo-wasm`), so no
  page can go round it. That crate now depends on `ubn-core`. `ubn-logo` still depends on no crate of
  the workspace (ADR-56). The word lists of the generator are not linked in: the engine grew from 376
  to 388 KB compressed. The short `groups.txt` is linked in since M12.20, which with its rule took the
  engine from 388 to 394 KB.
- **Letters are tested against the signs** (`crates/logo/src/signs.rs`). The signs are described there
  in numbers and drawn nowhere else. Outlines are compared by place and direction, under the best shift,
  size, width and turn. Compared with thinning letters to their centre lines, that keeps short hooks
  visible with a heavy pen. Every stroke of a sign has to be there, so a Y is no life rune.
- **What came too near was redrawn:** a T or I alone in Stack bends no more than in a wide word (they
  were arrows); the bar of the T in Shards is heavy on one side; the bars of the Z in Spearhead are nearly
  level; Splinter has no slivers on the long strokes of Z, T, Y and 1; II has no roots between its stems.
- **A person looks at a contact sheet** after each change of a letter. The test can't replace that. The
  maintainer looked at the sheet of these letters on 2026-12-26 and found the signs good.
- **The striped `+` of Groove stays** (the maintainer's decision). It reminds of the beam cross of the
  Wehrmacht, which is not among the signs of #185, and the test doesn't look for it.
- **Rules for new styles and emblems** are in
  [CONTRIBUTING.md](CONTRIBUTING.md#signs-that-are-never-drawn).

**Supersedes.** ADR-52 and ADR-54: only that the refused words are looked at for nothing but the word to
include. What they say about that word stays, "lynch" among it.

**No list is ever complete.** Not seen through are other spellings ("Hittler"), a refused word inside a
longer one ("Hitlerland"), numbers in words, other codes (28, 8814), other languages, and new slogans.
Of the calls for violence only the one with "lynch" before a group is known, not one with another verb,
with an adjective between, or with the group first. The
test knows ten signs and letters by themselves, in pairs and in two words, not every name. Someone who
wants a hateful logo can still make one elsewhere. The aim is that ours are not made by accident, and not
with the obvious words.

**Consequences.** Some harmless names can't be drawn. Of 261,769 artists in the MusicBrainz sample of
December 2026, 22 are refused, counted again with the exception for "Lynch" (without it they were 89, and
the other 67 have that word): bands such as Toxic Holocaust and Golden Dawn, and people called Göring or
Bormann. All of them hold a word or slogan of the lists, none is refused by the reading of digits and
gaps. The rule for "Lynch" before a group of people refuses none of them in addition. It does refuse a
surname that is on the group list too ("Lynch French"), and one that reads as such a word without its
accents ("Lynch Germán"). None of the generator's names is refused. A new word in `refused.txt` now also
refuses logos, and one in `groups.txt` refuses them after "Lynch". A saved logo with one of the redrawn
letters looks different.

## ADR-62: An invented word is no word of the group and refused lists, and no real word or common name

**Context.** An invented word should be new. Core knows only the words of its own lists, so of the
3,252 invented words in 10,000 draws 4.6% are words or names of SCOWL: "Legal", "Prone", "Humus",
"Nathan". A few name a group of people ("Irish", "Amish", "Danish"). ADR-48 only keeps such a word
from being kept, and the word still comes out as a name.

**Supersedes.** ADR-46: only that a word is new and safe when it passes the checks named there, and
that core has no larger dictionary. ADR-48: only that an invented word on the list of groups is made,
and marked not keepable. The rest stands.

**Decision.** A walked word passes two more rules. A word that fails starts a new walk from the same
stream, as before, so a seed still always gives the same word.

- **Never a word of `groups.txt` or `refused.txt`,** nor its plural in `s` or `es`, with no
  exception, for a single name and for a list, whatever else the word means (the lists already
  leave out words whose common meaning is something else). Core reads the files it already has.
- **No English word and no common first name or place name.** `crates/core/words/real.txt` lists
  them. `crates/wordlist` makes it from the words, upper-case words and proper names of SCOWL
  (English and American, in lowercase without accents) up to size 70, and keeps only what core's
  walk can give and isn't near a source name. The tool asks core (`possible_invented_words`), so
  the rules exist once; for that it now depends on `ubn-core`. The list is 166 words, 1.1 KB.
- **The line for rare words is SCOWL size 70.** SCOWL's readme: sizes up to 70 hold words found in
  most dictionaries, 80 and 95 the strange and unusual ones. Share of the invented words that SCOWL
  lists up to a size, over 66,184 invented words (200,000 draws):

  | SCOWL size up to | 35 | 50 | 60 | 70 | 80 | 95 (all) |
  |---|---|---|---|---|---|---|
  | before | 0.21% | 0.76% | 0.81% | 1.10% | 2.10% | 4.24% |
  | after | 0% | 0% | 0% | 0% | 1.00% | 3.17% |

  Size 80 would take another 1% of the words out. It holds words such as "arion", "chara" and
  "perris", and it is where the UK Advanced Cryptics Dictionary comes in, whose notice must be
  shown verbatim. Sizes up to 70 ask only for SCOWL's own notice, which `real.txt` has.
- **Out of date.** `real.txt` holds only words a walk can give, so a change to the source names or
  the sound rules can leave words out of it. Its header names the number and a hash of all 81,029
  possible words. A test makes them again, in under a second, and fails when they differ.

**Consequences.** Invented words are not free of real words: 3% of them are rare words of SCOWL
(`abada`, `litus`), and a name or word that SCOWL lacks still comes up. A plural of a first name is
no entry either ("Marios"). A seed that gave a listed word gives another name (126 of the seeds 0 to
9,999), and the words walked per word went from 1.75 to 1.77. The logo engine does not link the list
and is the same file as before (ADR-61). Changing the names or the sound rules now needs a run of the
word list tool, with the WordNet and SCOWL downloads.

## ADR-63: Badge, emblems by a word list, and initials that are never drawn

**Context.** The styles so far set the whole name in letters. The maintainer picked, from sketches, a
style that draws a thing named in the name, or a monogram (M12.11): emblem above, emblem between, a
ring of type, woven initials and mirrored initials. An emblem in the place of an O and an arch cut
out of a solid shape were dropped. A monogram brings a new risk: "Sad Sunday" is harmless, its
initials large are not (ADR-61).

**Decision.**

- **Emblems are drawn in code**, for this project, as strokes of one pen on a square of 200
  (`crates/logo/src/fonts/badge/emblem.rs`). No icon set: each would bring its licence, its look and
  drawings nobody here checked against the signs. The crate grows by the code, not by files.
- **A hand list leads from words to emblems**, in the same file, beside the drawing it leads to. It
  names every form of a word it knows and matches whole words only. Stemming would turn "Sundays"
  into a sun. It stays in `ubn-logo` although it is about words: it says what to draw, refuses
  nothing, and the generator has no use for it.
- **No emblem without a reason.** A name without a word of the list gets none. Of 2,000 generated
  names 834 have one: 41.7%, or 63% of the 1,322 that are not invented words.
- **The refused initials are in core** (`ubn_core::refused_initials`), with the other refused things,
  each with its basis. A code counts anywhere in the initials. AB and AN are left out, as mainly
  something else.
- **`ubn-logo` draws a monogram only where the caller allows it** (`Allowed`, `draw_allowed_with`).
  The crate still knows no refused words (ADR-61). Permission is the exception, so a caller who
  forgets gets type, not a code. The engine asks core before it draws.
- **Signs that a monogram could make are kept out by rule and tested.** Initials with F, H, I, K, S,
  X, Y or Z are woven and never mirrored: beside their image they make a cross with two bars, a stem
  with three prongs, arrows, runes, a pair of S or a numeral. Nor is an L mirrored over another
  letter, save a J, M, T, V or W: its foot lies across the uprights below and makes a cross. The sign
  test does not know these crosses, so a person looks. No ring stands around crossing arms. M and W are splayed:
  with upright sides, a neighbour that covers one stem leaves an upright Sig rune. The sign test
  draws every pair of initials in every look. The ring of the small mark goes by the plain capital:
  an Ä or a Ť gets none, as an A or a T gets none, and neither does an Æ or a letter with a stroke
  through it.
- **The monogram has letters of its own**, single strokes, since weaving needs to cut them. The
  places of a weave are searched on the middle lines of the strokes, near the place the sketch had,
  until every crossing is clean: a clear part of each stroke beside the gap (no crumbs), no gap on a
  corner, no end or corner touching the other letter, and no stroke across the foot of a Z or an L,
  which would read as a 4. Where there is no such place, the letters stand side by side: clean
  letters are better than a broken weave. A woven letter is wider and drawn with a lighter pen than
  a mirrored one, or hardly any pair would have the room. Tests check every pair of letters for
  loose pieces and for the foot, and that many pairs still cross.
- **Type** is set from fonts (ADR-59): Outfit for the quiet type, and Anton and Bevan, which the
  engine had, for the heavy type. Outfit has no reserved name; it is set to weight 500 and cut down
  by `tools/letters/logo_fonts.py`.
- **The engine is built small, its geometry fast** (`[profile.wasm]` in `Cargo.toml`). Built for
  speed only (ADR-58), engine and fonts passed the 600 KB of SPEC §8.4 once Cut (ADR-64) and Badge
  were both in, though each fitted alone. The limit stays. The profile is now `opt-level = "s"`,
  with `opt-level = 3` for the packages of the geometry, where the drawing time goes: `i_overlay`,
  `i_float`, `i_shape`, `i_tree`, `i_key_sort` and `libm`. Measured in Node on a desktop over 15
  styles, 6 names and 4 seeds each, with engine and fonts gzipped:

| `opt-level` | Gzipped | A logo, median / mean / worst |
|---|---|---|
| 3 everywhere | 625,785 bytes | 13.9 / 15.6 / 55 ms |
| `"s"` everywhere | 569,215 bytes | 17.8 / 20.1 / 74 ms |
| `"s"`, the geometry 3 | 570,702 bytes | 14.8 / 16.3 / 60 ms |

The SVGs of all three are the same.

**Consequences.** With Cut and Badge, built as above, `engine.wasm` is 1,140 KB (410 KB compressed);
before the two it was 1,053 KB (394 KB), built for speed. Outfit is another 18 KB, loaded when the
first Badge logo is drawn. Engine and fonts have 29 KB left under their limit. A Badge logo takes
about 5 ms in the median and 30 ms at most on a desktop. A name can have an emblem that misses its
meaning ("Missed Call" gets a telephone, "Gravity" a planet): the list knows words and not sentences.
The test knows the signs of ADR-61 in pairs, not three letters that make one together, so a person
still looks at the contact sheet.

## ADR-64: Cut has letters of its own and six fixed builds

**Context.** Cut is the metalcore style (M12.10). The maintainer picked five builds from sketches:
long points under the outer letters, a slash through the name, a long stroke under it, hairline
letters with one tall heavy one, and words locked into a block, some of them worn. The sketches
have tall, narrow capitals on a grid, drawn with a hard pen, with free ends cut on the slant. The
shared letters are round and wide, their pen is one width, and their ends are not told apart from
their joints.

**Decision.**

- **A table of letters of its own** (`crates/logo/src/cut/letters.rs`). The shared table is not
  changed. Each line says where it has corners and how they are cut, so that the pen knows a free
  end, which is cut like a knife edge, from a joint, which never is: a cut at a joint makes an X of
  an H. No level stroke lies where the slash runs, or a cut would take a bar.
- **Six builds, one for each seed in a row:** the five picked ones, and the spires again, wider,
  leaning and clean. No more are made: a build is picked from sketches, not from numbers.
- **Cut is sharp** (ADR-61): its letters run out into points and knife edges, so 88 and 18 are
  refused as in the black metal, death metal and root looks.
- **The slash runs low** and barely rises, and its halves slip a little. Higher or further, E reads
  as F, R as K and P.
- **A block never splits a word.** A split can spell what the name does not say.
- **A worn surface is taken out of the finished shape once**, as polygons: specks in clusters,
  scratches, and bites at an edge. Specks keep a rim of ink, so that no stroke is cut through and
  no loose piece is left. It is made from the seed, and weighs a few kilobytes of SVG.
- **The short blades upward** of the traits (docs/logo-traits.md) are left out: the picked sketches
  do without.

**Consequences.** A new letter or sign of the shared set needs lines in Cut's table too; the accents
are the shared ones, drawn larger. The engine grows by about 26 KB compressed, and no font is loaded. The X
and T of the spires are the pair nearest to a sign (0.090 from the Sig rune, the limit), so the next
change of either letter has to look at that test.
