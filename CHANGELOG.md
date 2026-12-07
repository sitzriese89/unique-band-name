# Changelog

All notable changes to Unique Band Name are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). Releasing is described in
[CONTRIBUTING.md](CONTRIBUTING.md#releasing).

## [Unreleased]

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
