# nameshapes

Developer tools on a MusicBrainz data dump, like `crates/wordlist`: the server and core do not
depend on this crate, no test or CI run reads a dump, and the dump is never committed. It does two
things:

- **The shapes of real band names** (M8.5, ADR-43). The patterns it was written for were removed
  in M10.5 (ADR-47); what is left counts the shapes. Its output is
  [docs/band-name-shapes.md](../../docs/band-name-shapes.md).
- **Which generated names are taken** (M13.2), see [below](#taken-names).

```bash
# Download the dump once, outside the repository (one request, a descriptive User-Agent), and
# check it against the SHA-256 in src/dump.rs (the tool checks it again before it reads):
#   https://data.metabrainz.org/pub/musicbrainz/data/sample/20261201-000001/mbdump-sample.tar.xz
#   345 MiB, SHA-256 6d8d19356acb727a38e9f3e45d107d49f153c177f05b34d7e8e4893e11a730eb
cargo run --release -p nameshapes -- --dump /path/to/mbdump-sample.tar.xz
# --out <file>   write elsewhere than docs/band-name-shapes.md
```

The tool streams the archive (xz, then tar, then the lines of `mbdump/artist`) and reads the names
of groups only. It tags each word with the lists of `crates/core/words`, so it must be run again
(and the report committed) when the word lists change in a way that matters to the shares. A newer dump is a change of the pin in `src/dump.rs`.

Tests run on `tests/fixtures/artist-excerpt.tsv`, a few rows in the dump's format with names of the
shapes the report looks for, and on a small `.tar.xz` built in the test.

## Taken names

```bash
cargo run --release -q -p nameshapes --example taken_names -- --dump /path/to/mbdump-sample.tar.xz
```

It prints, by idea, which share of the names in the lists of `generator_stats`
(`ubn_core::visitor_lists`) is the exact name of an artist in the dump, over the names as often as
the lists have them and over each name once. Exact is what the site means by it: the same
normalized name (SPEC §4.1). It reads the names of all artists, persons too, not only of groups,
and no aliases. The dump is only a sample of MusicBrainz, so the shares are low; they are for
comparing before and after a change
([CONTRIBUTING.md](../../CONTRIBUTING.md#numbers-for-the-generator)).

## Licence of the data

The `artist` table of the MusicBrainz database is core data, released under CC0
(https://musicbrainz.org/doc/MusicBrainz_Database). The archive's `COPYING` is the licence of the
other tables it holds, which this tool does not read. The report holds counts and up to three example
names per template.
