# Contributing

Thanks for helping! Bug reports, ideas for sources and code are all welcome. Before larger
changes, read [SPEC.md](SPEC.md) (what the site does) and [ADR.md](ADR.md) (why things are the
way they are). Opening an issue to discuss is a good first step.

## Development setup

Prerequisites:

1. [Rust](https://rustup.rs) stable.
2. [Node.js](https://nodejs.org) LTS (24) and [pnpm](https://pnpm.io). The version is pinned in
   `web/package.json`.
3. For the logo page, Rust's WebAssembly target: `rustup target add wasm32-unknown-unknown`
   (Rust from a Linux distribution: its package, e.g. `rust-wasm` on Arch).

From a fresh clone:

```bash
pnpm --dir web install        # frontend dependencies
cargo build --workspace       # Rust workspace
```

Run the app in two terminals:

```bash
cargo run -p server           # API on http://localhost:8080
pnpm --dir web dev            # UI on http://localhost:5173, proxies /api to the server
```

Open http://localhost:5173. To run the server alone, as in production, build the frontend
first: `pnpm --dir web build`, then `cargo run -p server` serves the page on
http://localhost:8080, with every non-`/api` path falling back to `index.html`.

The server reads its config from the environment (SPEC §8.3). For local runs, put the values
in a `.env` file at the repository root: copy `.env.example` to `.env` and fill it in. `.env`
is git-ignored; variables already set in the environment win over it.

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Port to listen on (all interfaces). |
| `STATIC_DIR` | `web/build` | The built frontend to serve. |
| `DATABASE_PATH` | `./data/cache.sqlite` | The SQLite cache file; it and its directory are created if missing. |
| `CONTACT_URL` | the repository URL | A URL where MusicBrainz and Discogs can reach the operator; goes into the User-Agent. The server warns at startup when it is unset. |
| `DISCOGS_TOKEN` | none | Discogs personal access token, a secret: never commit it. Without it Discogs reports itself unavailable ("not configured") and results are partial. |
| `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` | none | A Spotify app's credentials (developer.spotify.com/dashboard), secrets. Without both Spotify is not used; results are not partial (it is optional, ADR-18). |
| `LASTFM_API_KEY` | none | A Last.fm API key (last.fm/api/account/create), a secret. Without it Last.fm is not used; results are not partial. |
| `YOUTUBE_API_KEY` | none | A YouTube Data API v3 key (console.cloud.google.com, a secret) for the YouTube handle check in the `availability` section (SPEC §3.9, ADR-35); 1 quota unit per uncached check. Without it YouTube is listed as `not_checked`. Instagram and TikTok are never checked. |
| `DEEZER_ENABLED` | `false` | `true` (or `1`, `yes`) turns Deezer on. Deezer grants API access only to applications it approves (ADR-20): turn it on only with an approved app. Off, Deezer is not used; results are not partial. |
| `BANDCAMP_ENABLED` | `true` | `false` (or `0`, `no`) turns off the check of `<name>.bandcamp.com` in the `availability` section (SPEC §3.9, ADR-34). No key needed. |
| `DOMAIN_TLDS` | `com,band,music` | Comma-separated TLDs whose `<name>.<tld>` is checked over RDAP for the `availability` section (SPEC §3.9). Each needs a row in the RDAP table in `crates/sources/src/rdap.rs` (`audio`, `band`, `com`, `fm`, `live`, `music`, `net`, `org`, `rocks`, `studio`); any other stops the server at startup. No key needed. |
| `RATE_LIMIT_PER_MINUTE` | `20` | Uncached checks a client IP may make per minute, a positive integer; more get `429` (SPEC §8.2). Cached checks are free. |

On Windows, if linking fails with `LNK1104`, set `CARGO_TARGET_DIR` to a short path.

### Everyday commands

| What | Command |
|---|---|
| Format Rust | `cargo fmt --all` |
| Lint Rust | `cargo clippy --workspace --all-targets -- -D warnings` |
| Test Rust | `cargo test --workspace` |
| Build the logo engine (WebAssembly) | `pnpm --dir web engine` |
| Type check the frontend | `pnpm --dir web check` |
| Lint the frontend (ESLint + Prettier) | `pnpm --dir web lint` |
| Format the frontend | `pnpm --dir web format` |
| Test the frontend (vitest) | `pnpm --dir web test` |
| Build the frontend into `web/build` | `pnpm --dir web build` |

### Crate names

The core crate lives in `crates/core` but its package is `ubn-core` (library `ubn_core`), since
a crate called `core` would clash with Rust's built-in `core` crate. Run its tests with
`cargo test -p ubn-core`. The logo crate in `crates/logo` is `ubn-logo`, and `crates/logo-wasm`
is `ubn-logo-wasm`. The other packages are named after their folders: `sources` and `server`.

### The logo engine

The logo page runs `crates/logo` in the browser, through `crates/logo-wasm` (ADR-58).
`pnpm --dir web engine` builds it into `web/src/lib/logo/engine.wasm`, which is not committed.
`pnpm dev`, `build` and `test` run that first. Without the WebAssembly target `build` fails,
while `dev` and `test` say what is missing and go on: the logo page then can't draw, and the
test of the built engine is skipped (not in CI). `pnpm dev` builds the engine once, at its
start: after a change of the crates, run `pnpm --dir web engine` again.

A new style is made in `crates/logo` alone: a variant of `Style`, its id and name, its entry in
`Style::ALL`, its arms in `draw_with` and `is_sharp`, and its colours for downloads in `colours.rs`, which have to be
seen on black and on white (ADR-60; a test checks the contrast). The page takes the list from the
engine. The tests that name the styles (`crates/logo-wasm` and `web/src/lib/logo/wasm.test.ts`) get
the new one.

The styles **from open fonts** (`crates/logo/src/fonts/`, ADR-59) take their letters from
`crates/logo/fonts/`. Which style uses which font is one table in `fonts.rs`; `face.rs` reads the
outlines, `spacing.rs` sets the letters by the room between them and `cast.rs` makes rims and
shadows. Each style has its six builds at the top of its file. To add or swap a font, add it with
its hash to `tools/letters/logo_fonts.py`, run that
([tools/letters](tools/letters/README.md)), and add it to `Font` in `face.rs` and to the table. It
has to be under the OFL, with its `OFL.txt` beside it. The script cuts it down, unless its name is
reserved: then it is shipped as published, which a test checks. In the browser a font is loaded when
the first logo needs it, so it is not in `engine.wasm`. The page `/licences` lists it by itself.

**Cut** (`crates/logo/src/cut/`, ADR-64) has letters of its own: `letters.rs` is a table of
lines with their corners, `pen.rs` draws them and cuts their free ends, `layout.rs` sets words,
`wear.rs` wears the surface, and `cut.rs` has the six builds. A letter the shared set gets has to
be added to its table too.

**Badge** (`crates/logo/src/fonts/badge.rs` and the folder beside it, ADR-63) has its builds in
`badge.rs`, its monogram letters in `badge/monogram.rs` and its emblems in `badge/emblem.rs`. A new
emblem is one entry there: an id that never changes, the words that lead to it with all their forms,
and a drawing on a square of 200 with the pen of `badge/pen.rs`. A word leads to one emblem only.
Draw it for this project (no icon set, nothing traced), look at it at 32 pixels, and leave it out if
it isn't clear at once. The initials that are never drawn are in `crates/core/src/initials.rs`; the
`ubn-logo` crate draws a monogram only where its caller allows it.

A new **metal look** (`crates/logo/src/metal/`) is one more block of settings in `look.rs`: the
set of letters, the weight and width of the pen, how it tapers, what frays and grows, and six
builds, one for each seed in a row. A letter set is a text file of strokes (`sickle.txt`,
`spear.txt`, `hewn.txt`; `glyphs.rs` describes the format), with the digits and signs shared in
`signs.txt`; `heavy.txt` is the sickle letters with a few drawn anew for a heavy pen. Code is
needed only for a part that no look has yet (`extras.rs`, and for the death metal looks
`press.rs`, `rips.rs`, `drips.rs` and `knives.rs`, and for the root looks `roots.rs`). Look at
sheets of many names at every slider step before trusting a change: the tests find what floats
or closes, not what is ugly.

#### Signs that are never drawn

A logo must not look like a sign of the Nazis or the far right, whatever the name is (ADR-61). For a
new style, a new letter or an emblem that means:

- no S as a zigzag: its bowls are round, or cut from short pieces that go round;
- no Z or N with a bar through it, and none with ends that hook back;
- no letters like runes: no stem with three prongs at one end, no arrow, no ring or diamond on two
  crossed legs;
- no cross in a ring, no wheel cross, and no upright cross that a bar makes of a stem;
- no sun with bent rays, and nothing with twelve rays;
- no eagle, and no skull with crossed bones or turned to the side.

A style also says whether it is **sharp** (`Style::is_sharp`): then it doesn't draw 88 and 18.

`crates/logo/src/signs.rs` compares every letter in every style with these signs, and every emblem
and every monogram of two initials of Badge. A new style is in it by
itself, once it is in `Style::ALL`; a new letter set gets the zigzag S put into it as the others do.
When the test names a letter, change the letter, not the limit. It takes about 40 seconds, and a
slower and more thorough run is described at the top of that file. Both find only clear cases, so **after each change of a letter somebody looks at the contact sheet:** all pairs of
S, Z, N, I, T and X, and each alone and as a small mark, in every style, in all six builds at three
settings of the slider; for Badge also every emblem and the monogram of every pair of initials.

```bash
cargo run --release -p ubn-logo --example sign_sheet -- ../review/signs.html
cargo run --release -p ubn-logo --example sign_sheet -- ../review/signs-claw.html --style claw
```

The page needs no server and no internet; "Size" makes the pictures larger. A file that exists is never
overwritten. Say in the PR who looked at it, and which pictures made them hesitate.

The words and slogans that no style draws are in `crates/core` (`refused.txt`, `safety.rs` and, for
typed names only, `typed.rs`). Each entry says why it is there, and the maintainer decides on new ones.

### Frontend notes

The frontend uses SvelteKit 3: its config lives in `web/vite.config.ts` (there is no
`svelte.config.js`), and `src/lib` is imported as `#lib/…` (a `package.json` subpath import)
instead of `$lib`.

## Project layout

```
crates/core/      pure logic: normalization, matching, verdict (no IO)
crates/logo/      pure logic: draws logos by rules (no IO; also built for WebAssembly)
crates/logo-wasm/ the logo engine for the browser: WebAssembly exports around crates/logo
crates/sources/   one client per external source, behind the Source trait
crates/server/    Axum app: API, cache, rate limits; serves the built frontend
web/              SvelteKit + TypeScript + Tailwind (static SPA)
docs/             roadmap, ideas, design notes
tools/            the scripts that draw Metal's letters and fetch fonts
scripts/          release check (run by the release workflow), blind sheet for logos
Dockerfile        the one image: built frontend + server (ADR-1)
compose.yaml      runs the production image locally, volume at /data (ADR-40)
```

To run the production image locally (needs Docker, e.g. Docker Desktop):

```bash
docker compose up --build    # http://localhost:8080; keys from .env, cache in a volume
docker compose down          # add -v to drop the cache volume too
```

CI builds the image on every PR and smoke-tests `/api/health` and the SPA.

## Adding a theme

A theme changes how the site looks and nothing else (ADR-57): no layout, no text, no names. It
is three things:

1. **One stylesheet**, `web/static/themes/<id>.css`, plain CSS. First the tokens under
   `[data-theme='<id>']`: every `--color-*` of `web/src/app.css`, `--font-display`,
   `--font-sans` and `color-scheme`; the others where the look needs them
   ([docs/design-tokens.md](docs/design-tokens.md) explains each). Colours are set again only
   for boxes and notes (`[data-theme='<id>'] :is(.ui-box, .ui-note)`), a field or button on
   them, and the header and footer ([docs/design-tokens.md](docs/design-tokens.md#colours) lists
   the selectors); the test fails for any other place. A fill of the theme's own is
   `--theme-x`, its text `--theme-on-x`. Then what tokens can't say, on the `ui-*` classes. Every selector
   starts with `[data-theme='<id>']`.
2. **Its fonts.** From npm: add the `@fontsource` package
   (`pnpm --dir web add -D @fontsource/<name>`) and name the file in the stylesheet as
   `url('fontsource/<name>/<file>.woff2')` (`fontsource-variable/…` for a variable font). Only
   the files named are built, with the package's licence. A font of its own goes into
   `web/static/themes/fonts/` with its licence (`<file>-OFL.txt`); [tools/letters](tools/letters/README.md) draws
   Metal's and makes the changed ones. Give a
   narrow or small face more size with `size-adjust` in its `@font-face`. A changed open font
   must not keep a reserved name, and cutting one down changes it: a font with a reserved name is
   shipped as published (`tools/letters/theme_fonts.py` has its hash) or not at all (ADR-59). A
   test checks it. For a new npm package, read the published file first, since the package's
   files have lost part of their records, and add it to the list in
   `web/src/lib/fontNames.test.ts`.
3. **One entry** in `web/src/lib/themes.ts`: id, name, `light` or `dark`, and the browser's
   theme colour, which is the theme's `--color-ink`.

`pnpm --dir web test` then checks that the theme defines what it has to, that every pair of
colours in use has enough contrast, outside and inside boxes, and that the verdict colours stay
green, amber and red and apart from the accent. Add the theme and its ratios to
`docs/design-tokens.md`, and look at every page at 1280, 390 and 360 pixels.

Ornament is drawn with `::before`, `::after` or backgrounds, so screen readers don't hear it. It
never sits behind text that has to be read, and any motion stands still with
`prefers-reduced-motion`.

## Tests

- Core logic is written test-first, with unit tests and property tests.
- Source clients are tested against recorded fixtures with `wiremock`. Tests never call the
  real APIs (ADR-8).
- Server behaviour is tested with fake sources.
- The full check list is in [AGENTS.md](AGENTS.md#before-you-finish). CI runs it on every PR.

### Recording fixtures

The source client tests replay real API responses saved under
`crates/sources/tests/fixtures/<source>/`. Re-record them when you change what a client asks
for, or when the API's responses have changed. This is the only time anything calls the real
APIs, and you run it by hand:

```bash
# MusicBrainz: the names the tests use (Motörhead, Blackbird)
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_musicbrainz
# or other names
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_musicbrainz -- "Some Band"
```

`CONTACT_URL` goes into the User-Agent, as the
[MusicBrainz rate-limit policy](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting)
requires. The script sends the same requests as the client (the search with the client's
query, then the enrichment requests for the first exact matches), one every 2 seconds, and
writes `search-<name>.json`, `release-groups-<mbid>.json` and `artist-<mbid>.json`. Then run
`cargo test -p sources`: the data changes over time, so assertions on counts and IDs may need
updating to the new recording. Review the diff before committing.

#### Discogs

The Discogs search needs a [personal access token](https://www.discogs.com/settings/developers)
(free with a Discogs account):

```bash
# the names the tests use (Motörhead, Blackbird)
DISCOGS_TOKEN=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_discogs
# or other names
DISCOGS_TOKEN=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_discogs -- "Some Band"
```

The script sends the client's requests (the artist search, then the release count of the first
5 exact matches, ignoring Discogs' ` (2)` suffixes) with the token in the `Authorization`
header, one every 2 seconds, and writes `search-<name>.json` and `releases-<id>.json`. The token
never goes into a URL or a file: the script replaces any occurrence of it in a response before
saving. Check the diff for it anyway.

The Discogs fixtures in the repository are **hand-written** to the documented response shapes
(see `crates/sources/tests/fixtures/discogs/README.md`). The first recording replaces them:
delete that README and update the assertions in `crates/sources/tests/discogs.rs`.

#### Last.fm

The Last.fm search needs an [API key](https://www.last.fm/api/account/create) (free with a
Last.fm account):

```bash
# the names the tests use (Motörhead, Blackbird)
LASTFM_API_KEY=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_lastfm
# or other names
LASTFM_API_KEY=… CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_lastfm -- "Some Band"
```

The script sends the client's request (`artist.search`), one every 2 seconds, and writes
`search-<name>.json`. Last.fm wants the key in the query string, so the script never prints a
URL, and replaces any occurrence of the key in a response before saving. Check the diff for it
anyway. An answer with a Last.fm error body is reported and not saved.

The Last.fm fixtures in the repository are **hand-written** to the documented response shapes
(see `crates/sources/tests/fixtures/lastfm/README.md`). The first recording replaces the search
files: delete that README and update the assertions in `crates/sources/tests/lastfm.rs`. The
`error-*.json` files stay hand-written.

#### Spotify

The Spotify search needs the client ID and secret of a Spotify app (free, from the
[developer dashboard](https://developer.spotify.com/dashboard)):

```bash
# the names the tests use (Motörhead, Blackbird)
SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo run -p sources --example record_spotify
# or other names
SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo run -p sources --example record_spotify -- "Some Band"
```

The script fetches one access token with the client-credentials flow, then sends the client's
artist search for each name, one request every 2 seconds, and writes `search-<name>.json`. The
token response is never saved (`token.json` stays hand-written), and the script replaces any
occurrence of the token, client ID or secret in a response before saving. Check the diff for
them anyway.

The Spotify fixtures in the repository are **hand-written** to the documented response shapes
(see `crates/sources/tests/fixtures/spotify/README.md`). A development-mode app created since
February 2026 gets no `followers` or `popularity`: record with an app that does (ADR-15).

#### Deezer

The Deezer search needs no key (the recorder doesn't read `DEEZER_ENABLED`; use it only within
Deezer's terms, ADR-20):

```bash
# the names the tests use (Motörhead, Blackbird, and Qxzv Plorp for no results)
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_deezer
# or other names
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_deezer -- "Some Band"
```

The script sends the client's request (`search/artist`), one every 2 seconds, and writes
`search-<name>.json`. An answer with a Deezer error body is reported and not saved. The search
fixtures in the repository are recorded; the `error-*.json` files are hand-written (see
`crates/sources/tests/fixtures/deezer/README.md`). Fan counts change, so update the assertions
in `crates/sources/tests/deezer.rs` after re-recording.

#### ListenBrainz

ListenBrainz needs no key. It is asked about the artists of a MusicBrainz search, so record
the MusicBrainz searches first:

```bash
# the names the tests use (Motörhead, Blackbird)
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_listenbrainz
# or other names (their MusicBrainz search must be recorded)
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_listenbrainz -- "Some Band"
```

For each name the script reads `musicbrainz/search-<name>.json`, sends one
`POST /1/popularity/artist` with the MBIDs of all its artists, as the server does (ADR-16), one
request every 2 seconds, and writes `listenbrainz/popularity-<name>.json`. `error-400.json`
stays as it is (see `crates/sources/tests/fixtures/listenbrainz/README.md`).

#### RDAP (domains)

RDAP needs no key. The recorder asks the `.com`, `.band` and `.music` registries about one
registered and one free domain each:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_rdap
```

The script sends the client's request (`GET <base>domain/<domain>` with
`Accept: application/rdap+json`), one every 2 seconds, and writes `registered-<tld>.json` and
`free-<tld>.json`. It stops without saving when a registered domain isn't answered `200` or a
free one `404` (a name in its list may have changed hands: edit `DOMAINS` in the script). The
files are recorded; the status of each is in `crates/sources/tests/fixtures/rdap/README.md`.
The error cases (429, 5xx, a bad `200`, a timeout) are built in `crates/sources/tests/rdap.rs`.
To add a TLD, add its row to `RDAP_SERVERS` from <https://data.iana.org/rdap/dns.json> (with
the date in the comment), and record it if you want a fixture.

#### Bandcamp (address probe)

The recorder asks four `<handle>.bandcamp.com` front pages (a free address, a taken one that
answers `200`, one that redirects to its own page, one Bandcamp holds back) and saves the status
and `Location` of each, without following redirects, to `fixtures/bandcamp/probes.json`:

```bash
CONTACT_URL=https://github.com/<you> cargo run -p sources --example record_bandcamp
```

It sends the client's User-Agent, one request every 2 seconds, and stops without saving when a
handle answers differently from its row (edit `PROBES` in the script). The search page is not
recorded: Bandcamp's `robots.txt` disallows it (ADR-34). The error cases are built in
`crates/sources/tests/bandcamp.rs`.

## Numbers for the generator

A PR that changes ideas, their words, the word lists or the invented words shows these numbers
before and after, next to the [blind review](#blind-review-of-generated-names). Both commands use
fixed seeds, so the same code gives the same numbers on any machine, and two outputs can be
diffed. Run them from the repository root, on your branch and on a second worktree of `main`
(`git worktree add ../before origin/main`).

```bash
# Well under a minute.
cargo run --release -q -p ubn-core --example generator_stats -- 1000
# The sample dump of crates/nameshapes: see its README for the download.
cargo run --release -q -p nameshapes --example taken_names -- --dump /path/to/mbdump-sample.tar.xz
```

**`generator_stats`** first counts single names, of seeds 0 to the number given. Then it counts
the lists as a visitor sees them, whatever the number: 300 visitors who each load 15 lists of 20
names from `generate_list`, the function behind the site's list. Visitor `v` (from 0) has the
seeds `15v` to `15v+14`.

- **Seen before:** of the names in the 2nd, 5th, 10th and 15th list, over all visitors, the share
  that an earlier list of the same visitor had, written the same. It is given for all names and
  for those that are no invented word.
- **Ideas:** how many different ideas a list has on average, the share of the names that are of
  the idea their list has most of, and the share of each idea over all lists.
- **Invented words:** how long they are and how often each letter comes up, each word counted as
  often as a list has it.

**`taken_names`** takes the names of the same lists and says, by idea, which share is the exact
name of an artist in the dump: the same normalized name (SPEC §4.1), artists of every type, their
aliases not counted. It checks the dump's SHA-256 first; no test or CI run reads it.

## Blind review of generated names

The stats say how names repeat and how long they are, not whether they are good. For that, a
person marks a sheet of names that shows nothing about where they come from (SPEC §6.5). The
commands run from the repository root and take paths relative to it; keep the files outside the
repository (the examples use `../review/`; create it first). A file that exists is never
overwritten, so use new names for each review.

**Mark each name** by typing one letter at the start of its line:

- `g` **good**: I'd consider it for a band.
- `f` **fine**: a plausible name, but dull.
- `b` **bad**: nonsense, broken, or silly in a way nobody would pick.

Mark about **200 names** in one review. Lines without a letter are counted as unmarked. Don't
open the key or a run file before you have marked the sheet.

A **baseline** of one build, 120 names of the default draw and 20 of each level:

```bash
cargo run -q -p ubn-core --example generator_review -- sheet ../review/base-sheet.txt ../review/base-key.tsv --run baseline --count 120 --per-level 20
# mark ../review/base-sheet.txt, then:
cargo run -q -p ubn-core --example generator_review -- report ../review/base-sheet.txt ../review/base-key.tsv
```

**Before and after** a change: export half as many names from the build before it (here a
second worktree of `main`), then mix them with as many of your build on one sheet.

```bash
git worktree add ../before origin/main
(cd ../before && cargo run -q -p ubn-core --example generator_review -- export ../review/before.tsv --run before --count 60 --per-level 10)
cargo run -q -p ubn-core --example generator_review -- sheet ../review/sheet.txt ../review/key.tsv --run after --mix ../review/before.tsv --count 60 --per-level 10
# mark ../review/sheet.txt, then:
cargo run -q -p ubn-core --example generator_review -- report ../review/sheet.txt ../review/key.tsv
git worktree remove ../before
```

Use the same draw options for both runs, or their totals don't compare. A name both builds make
is on the sheet once and counts for both. To look at one part of the generator, `--level LEVEL`,
`--idea ID` (several share the count, e.g. the ideas with a saying or a scene) and `--word WORD`
narrow the draw; `--per-level` goes only with the default draw.

The report counts good, fine, bad and unmarked names for each run: in all, by idea, by
level and by draw (the default draw is what users of the site get without a level). Run files
and keys of a build before M10.5 have pattern ids in place of ideas; they are read and mixed in
the same way. An idea has only a part of the 200 names, so read its counts and not its percentages, and treat a
difference of a few names between two runs as noise.

## Blind review of logos

Whether a logo is good is judged the same way (M12): one page shows the logos one at a time,
shuffled, and nothing says which style, seed or file a logo comes from. The logos come from
folders of SVG files. Each folder has a `key.tsv` with one line for each file, tab-separated
(lines that start with `#` are skipped):

```text
# file	run	style	name	seed
root-500.svg	first	root	Dead Ground	500
```

The logo crate writes such a folder with its example, one logo for each name of a file (one name a
line), with seeds in a row from `--seed` (default 500), white and without a background:

```bash
cargo run --release -p ubn-logo --example logo_sheet -- ../review/logos names.txt \
  --run first --seed 500 --slider 0.5 --style groove
```

`--run` (default `first`) goes into the key. It refuses a folder that already has one of the
files.

Every SVG file in a folder has to be listed. A file is drawn in one colour, white on black, so it
needs a `viewBox` and no background. Only plain shapes are taken: a file with a script, an event
handler, a link, a foreign object, text or anything else is refused.

```bash
node scripts/logo-sheet.mjs sheet ../review/sheet.html ../review/key.tsv ../review/logos
```

`--shuffle N` (default 1) changes the order; several folders can be given. A file that exists is
never overwritten. Keep sheets outside the repository.

**Mark** by opening `sheet.html` in a browser; it needs no server and no internet. Keys or
buttons: `1` good, `2` fine, `3` bad, which go to the next logo. `R` adds "can't be read" (press it
before the mark, or go back). Arrows go back and forward, `U` goes to the next unmarked logo, `A`
shows all marks, `S` saves them. The browser keeps the marks when the page is closed. When done,
save them: `logo-marks-<sheet>.json` lands in the browser's download folder. Don't open the key
or the folders before you have marked the sheet.

**Report** the counts for each run, style and name, and which styles meet the bar:

```bash
node scripts/logo-sheet.mjs report ~/Downloads/logo-marks-<sheet>.json ../review/key.tsv
```

The results go to [docs/logo-reviews.md](docs/logo-reviews.md).

## Pull requests

- One topic per PR, with a short description of what and why.
- A design change? Add or supersede a record in [ADR.md](ADR.md) in the same PR.
- User-facing behaviour changed? Update README or SPEC.md.
- Finishes a roadmap item? Set its Status in [docs/roadmap.md](docs/roadmap.md) in the same PR.
- Changes the word lists, the ideas, their words or the invented words? Paste the [numbers for the generator](#numbers-for-the-generator) before and after, next to the samples from `generator_samples` (SPEC §6.5).
- A new word or whole name in `crates/core/ideas.txt` needs the maintainer's approval; the file's header explains the format.
- A whole name is one line (`whole phrase Lemon Zest` or `whole clause Time Waits for No King`), under the idea and the tone it belongs to. Check it on a local server first and leave it out if it is taken (red).
- Changes the invented words (names, sound rules or fragments)? Paste the output of `cargo run -q -p ubn-core --example invented_samples -- 40`, unfiltered, and of `-- 10000 --stats` (SPEC §6.5).
- Changes the word lists, the ideas or their words? Include a [blind review](#blind-review-of-generated-names): the report of a before/after sheet, marked by the maintainer.
- By contributing you agree that your contribution is dual-licensed under the project's
  MIT and Apache-2.0 licenses.

## Releasing

A release is a version tag. Pushing `vX.Y.Z` runs `.github/workflows/release.yml`: it checks
the tag against the repository (`scripts/check-release.mjs`) and deploys nothing: the site
has no public host for now (ADR-40, M9.1), so the release is run locally in Docker. A tag
whose version or changelog doesn't match fails the check.

1. On a branch, set the version in both places, without the `-dev` suffix:
   - `version` in `[workspace.package]` of the root `Cargo.toml` (then run `cargo check` so
     `Cargo.lock` follows),
   - `version` in `web/package.json`.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and start a new,
   empty `## [Unreleased]` above it.
3. Check locally: `node scripts/check-release.mjs vX.Y.Z`. Open a PR and merge it.
4. Tag the merge commit on `main` and push the tag:

   ```bash
   git switch main && git pull
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

5. Watch the Release workflow. Then run the tag locally: `git switch --detach vX.Y.Z`,
   `docker compose up --build`, and open http://localhost:8080 and `/api/health`, which reports
   the version. (Once the site has a host again: open the site instead.)
6. Afterwards, bump to the next `-dev` version (e.g. `0.2.0-dev`) in both files.

If a release fails the check, delete the tag (`git push --delete origin vX.Y.Z`,
`git tag -d vX.Y.Z`), fix the versions or changelog, and tag again.

## Working with AI coding agents

[AGENTS.md](AGENTS.md) has the ground rules agents follow (`CLAUDE.md` points to it). Roadmap
items are implemented by background workers, one issue per worktree and PR, coordinated with
the maintainer's `implement` skill (from a personal agent playbook, configured in
[.claude/workflow.yml](.claude/workflow.yml)), which also reviews every PR. The model and effort
the workers run on are each developer's choice: `IMPLEMENT_WORKER_MODEL` and
`IMPLEMENT_WORKER_EFFORT` in `.env` (see [.env.example](.env.example)). The server ignores both.
