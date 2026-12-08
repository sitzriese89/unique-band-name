# Changelog

All notable changes to Unique Band Name are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). Releasing is described in
[CONTRIBUTING.md](CONTRIBUTING.md#releasing).

## [Unreleased]

## [0.3.0] - 2026-12-08

Popularity numbers in the verdict, and a random band name generator in place of the name
variants.

### Added

- Name generator at `/generate`, linked from the home page and the header: a random name
  from word lists and patterns, checked like any name, up to three tries until one is free.
  Each try shows its verdict as it finishes; the free name links to its full result (ADR-19).
- Generate API, `GET /api/generate`: a Server-Sent Events stream with an `attempt` event per
  try and a `done` event with the free name, or `null`. Each try counts toward the rate limit
  like a check.
- Popularity in the verdict: an exact match is also red when one source's own number reaches
  that source's threshold (ListenBrainz listeners, Spotify followers and popularity, Deezer
  fans, Last.fm listeners). The verdict says which number decided (`deciding_metric`), and a
  number never makes a verdict less red (ADR-18).
- Popularity on the result page: each source link shows that candidate's own numbers with
  their source, and the deciding number is marked.
- ListenBrainz listener counts for MusicBrainz artists, without a key, cached for 7 days.
- Spotify (with `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET`), Last.fm (with
  `LASTFM_API_KEY`) and Deezer (with `DEEZER_ENABLED=true`) as optional sources. One that isn't
  set up is listed under "Not used" and doesn't lower the confidence.
- Header navigation with links to Compare and the generator.

### Changed

- Deezer is off unless the server sets `DEEZER_ENABLED=true`: Deezer grants API access only to
  applications it approves (ADR-20). Off, a check sends Deezer nothing, results are not
  partial because of it, and the result page lists it under "Not used". On, it works as
  before.

### Removed

- Name variants: the result page no longer lists "Try a variant" for a taken name, and
  `GET /api/check` (and so each `/api/compare` result) no longer returns `variants`. A random
  name generator replaces them (ADR-19). Clients that read `variants` need updating.

## [0.2.0] - 2026-12-07

Suggest variants of a taken name, and compare up to five names side by side.

### Added

- Name variants: for a name that is taken or needs caution, the result page lists up to 8
  close alternatives under "Try a variant": with or without "The", singular or plural, and
  suffixes such as "Band", "Collective" and "Club". Nothing is checked until you click one;
  a click checks that variant in place and shows its own verdict, and each variant links to
  its full result (ADR-10, ADR-12).
- `GET /api/check` returns `variants`: the variants for an amber or red verdict, empty for a
  green one.
- Compare page at `/compare?names=a,b,c`: up to five names side by side, with a card per name
  that fills in as its check finishes (verdict, counts, top match, link to the full result),
  and a shareable URL. A name that couldn't be checked gets its own error card with a retry;
  a rate-limited one counts down first. The home page links to it.
- Compare API, `GET /api/compare?names=…`: one Server-Sent Events stream with a `result`
  event per name as it finishes, then `done`. Spellings of the same name are checked once,
  and each uncached name counts toward the rate limit like a single check (ADR-11).

## [0.1.0] - 2026-12-07

The first live site: check a band name against MusicBrainz and Discogs and get a
traffic-light verdict with the evidence behind it.

### Added

- Home page: type a band name and check it.
- Result page at `/check/<name>`: the verdict (likely free, caution or taken) with its reason
  and confidence, the matches per source with their country, years, release count and source
  links, when the name was checked, a trademark disclaimer with USPTO and EUIPO search links,
  and a copy-link button. When a source can't be checked, the page says which one and lowers
  the confidence; with no source available it never says "likely free".
- Check API, `GET /api/check?name=…`: name normalization, exact and near matches, and the
  verdict, all from the pure `core` crate.
- Near matches count typos: a missing or extra letter, two swapped letters, or a similar
  letter (a vowel for a vowel, c/k/q, s/z). One typo is allowed, two from 10 characters, none
  for names under 5 characters (ADR-9).
- MusicBrainz client, throttled to 1 request per second for the whole site, retrying a `503`
  or `429` up to twice.
- Discogs client, used when `DISCOGS_TOKEN` is set.
- SQLite cache of source results, so a name checked recently is answered without asking the
  sources again.
- Per-IP limit of 20 new checks a minute; checks answered from the cache don't count. Over the
  limit the API answers `429` with `Retry-After`, and the result page counts down.
- The server reads a local `.env` file for development.
- Docker image, Fly.io configuration and a release workflow that deploys on a version tag.
