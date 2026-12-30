# wordlist

Generates the word lists in `crates/core/words` from two dictionaries (ADR-28). It is a
developer tool: the server and core do not depend on it, and the generated lists are committed.
Since M10.5 (ADR-47) the generator takes its names from the ideas in `crates/core/ideas.txt`: core
reads from these lists only the words, their forms and which nouns are persons, so scores, classes
and themes are not used. `blocklist.txt` still guards the invented words and the ideas.

```bash
# Download both, check them against the SHA-256 in src/output.rs, and extract SCOWL:
#   english-wordnet-2026.xml.gz  (the tool verifies the checksum and gunzips it itself)
#   scowl-2020.12.07.tar.gz      (extract it into a directory of its own)
cargo run -p wordlist -- --wordnet english-wordnet-2026.xml.gz --scowl scowl-2020.12.07
# --out <dir>       write elsewhere than crates/core/words
# --explain <word>  why the tool keeps or drops a word, sense by sense
```

The tool also writes `words/real.txt` (ADR-62): the English words, first names and place names
that no invented word may be. It takes the words, upper-case words and proper names of SCOWL up
to size 70 (`MAX_LEVEL` in `src/real.rs`) and keeps those that core's walk can give
(`ubn_core::possible_invented_words`), so that the list stays small. **Make it again, with the
command above, when the source names (`crates/core/invented/names.txt`), the sound rules or
`MAX_LEVEL` change.** A test of core fails when the names or the rules have changed.

The rules are in `src/rules.rs`, the hand-written blocklist in `blocklist.txt`, the nouns
pinned by hand in `keep.txt` and the adjective classes set by hand, each with a reason, in
`adjective-classes.txt` (ADR-30; `none` leaves a word out). Every word gets a score from 1 to 100 (ADR-37): the formula is in `rules.rs` (one function per factor), and `boost.txt` lists the words that get 100 over it. The giving verbs (`GIVING_VERBS`) and the
nouns with no plural (`NO_PLURAL`, besides the SCOWL level of `PLURAL_MAX_LEVEL`) are short lists in
`src/rules.rs` (ADR-31). Nouns and adjectives also get themes (sea, night, forest, …; ADR-41): the rules
are in `src/themes.rs` (hypernyms, fields and definition keywords of the first senses) and
`themes.txt` is the hand-written file that wins over them (`n:wolf | forest`; `none` takes a
word out, with a reason). Tests run on an excerpt of WordNet
in `tests/fixtures`.

## Licenses of the data

- Open English WordNet 2026, https://github.com/globalwordnet/english-wordnet, is licensed
  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). The generated lists derive from it
  and say so in their headers. The fixture excerpt carries the same attribution.
- SCOWL 2020.12.07, http://wordlist.aspell.net, is used to filter by frequency level and to
  check spellings, and `words/real.txt` holds words and names copied from it. Its sizes up to 70,
  the ones used there, don't include the UK Advanced Cryptics Dictionary, which asks for a notice
  of its own. SCOWL's notice, which must be kept in copies and is in the header of `real.txt`:

  > Copyright 2000-2018 by Kevin Atkinson
  >
  > Permission to use, copy, modify, distribute and sell these word lists, the associated
  > scripts, the output created from the scripts, and its documentation for any purpose is
  > hereby granted without fee, provided that the above copyright notice appears in all copies
  > and that both that copyright notice and this permission notice appear in supporting
  > documentation. Kevin Atkinson makes no representations about the suitability of this array
  > for any purpose. It is provided "as is" without express or implied warranty.
