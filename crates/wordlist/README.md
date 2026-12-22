# wordlist

Generates the word lists in `crates/core/words` from two dictionaries (ADR-28). It is a
developer tool: the server and core do not depend on it, and the generated lists are committed.

```bash
# Download both, check them against the SHA-256 in src/output.rs, and extract SCOWL:
#   english-wordnet-2026.xml.gz  (the tool verifies the checksum and gunzips it itself)
#   scowl-2020.12.07.tar.gz      (extract it into a directory of its own)
cargo run -p wordlist -- --wordnet english-wordnet-2026.xml.gz --scowl scowl-2020.12.07
# --out <dir>       write elsewhere than crates/core/words
# --explain <word>  why the tool keeps or drops a word, sense by sense
```

The rules are in `src/rules.rs`, the hand-written blocklist in `blocklist.txt`, the nouns
pinned by hand in `keep.txt`, the words the generator draws in `strong-nouns.txt` and
`strong-verbs.txt` (below) and the adjective classes set by hand, each with a reason, in
`adjective-classes.txt` (ADR-30; `none` leaves a word out). Every word gets a score from 1 to 100 (ADR-37): the formula is in `rules.rs` (one function per factor), and `boost.txt` lists the words that get 100 over it. The giving verbs (`GIVING_VERBS`) and the
nouns with no plural (`NO_PLURAL`, besides the SCOWL level of `PLURAL_MAX_LEVEL`) are short lists in
`src/rules.rs` (ADR-31). Nouns and adjectives also get themes (sea, night, forest, …; ADR-41): the rules
are in `src/themes.rs` (hypernyms, fields and definition keywords of the first senses) and
`themes.txt` is the hand-written file that wins over them (`n:wolf | forest`; `none` takes a
word out, with a reason). Tests run on an excerpt of WordNet
in `tests/fixtures`.

## Drawn words and what a verb takes (ADR-46)

Only the nouns of `strong-nouns.txt` and the verbs of `strong-verbs.txt` are drawn; every other
word is **held back**: still in its list, still known as a word to include, never drawn. To stop
a word from coming up, delete its line; to let one in, add it (the tool stops if it is not a
word of the list).

- `strong-nouns.txt`: one singular per line.
- `strong-verbs.txt`: `verb | draws`, where the draws are `alone` (no object), `giving` ("Send Me
  the …", giving verbs only) and the kinds of object it takes: `creature object place nature
  abstract time`. A verb is drawn only as written here, so a use WordNet gives wrongly is left out
  ("Fall the Peony"). `alone` needs an intransitive use of the dictionary and a kind a transitive
  one, or the tool stops.

In the generated files this is the marker `held` in the kinds field of a noun, and the optional
last field of a verb.

## Licenses of the data

- Open English WordNet 2026, https://github.com/globalwordnet/english-wordnet, is licensed
  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). The generated lists derive from it
  and say so in their headers. The fixture excerpt carries the same attribution.
- SCOWL 2020.12.07, http://wordlist.aspell.net, is used only to filter by frequency level and
  to check spellings. Its notice, which must be kept in copies:

  > Copyright 2000-2018 by Kevin Atkinson
  >
  > Permission to use, copy, modify, distribute and sell these word lists, the associated
  > scripts, the output created from the scripts, and its documentation for any purpose is
  > hereby granted without fee, provided that the above copyright notice appears in all copies
  > and that both that copyright notice and this permission notice appear in supporting
  > documentation. Kevin Atkinson makes no representations about the suitability of this array
  > for any purpose. It is provided "as is" without express or implied warranty.
