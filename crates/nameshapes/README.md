# nameshapes

Counts the shapes of real band names (M8.5, ADR-43). The patterns it was written for were
removed in M10.5 (ADR-47); what is left counts the shapes. A developer tool, like
`crates/wordlist`: the server and core do not depend on it, no test or CI run reads a dump, and the
dump is never committed. Its output is [docs/band-name-shapes.md](../../docs/band-name-shapes.md).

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

## Licence of the data

The `artist` table of the MusicBrainz database is core data, released under CC0
(https://musicbrainz.org/doc/MusicBrainz_Database). The archive's `COPYING` is the licence of the
other tables it holds, which this tool does not read. The report holds counts and up to three example
names per template.
