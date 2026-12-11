# Ideas

Not planned yet. An idea becomes a roadmap row and an issue before work starts.

- **The original idea:** a website that checks a band name against databases and websites and
  returns stats about it, such as how many bands with this name already exist.
- **Trademark registers as a source:** automated USPTO/EUIPO lookups instead of links only
  (SPEC §5.4).
- **Rich link previews:** per-result Open Graph tags for `/check/<slug>`, injected by the
  server into `index.html` (ADR-1).
- **Phonetic near matches:** sounds-alike names (`Phish`/`Fish`) via Double Metaphone. Turned
  down for v1 as too noisy.
- **Saved shortlists / accounts:** turned down for v1 (Q11).

## Name generator

Following on from adjective classes (M6.6). Samples showed bookish words, word pairs that don't
belong together, and frames that wear out quickly.

- **Word scores and weighted picks:** the wordlist tool scores each word from its SCOWL
  level, syllables, Latinate endings and how concrete it is, and core picks by that weight
  instead of evenly, so `wolf` comes up more often than `aardvark`.
- **Boost list:** a hand-written list of proven band-name words with extra weight, next to
  `keep.txt`; the dictionary stays the long tail.
- **Difficulty limit per slot:** for example, at most 3 syllables for an adjective in front
  of a noun; long abstract nouns only after "of".
- **Small rule fixes:** possessives for creatures and persons only (no "Hillside's
  Oilfields"), a curated `giving` verb list (no "Beam Me the Coast"), and no rare plurals
  ("Cosmoses").
- **Best of N:** make several candidates per seed and keep the best by a score (word
  strength, fit, syllable range, alliteration), or pick by weight. Pure and deterministic.
- **Themes:** tag words with fields (sea, night, forest, fire, decay, church, machine, space)
  and draw most of a name from one field, now and then with one word from outside on purpose.
- **Patterns as data:** a small text format for patterns (weight, group, slots), parsed and
  tested like the word lists, instead of the Rust table.
- **Grammar with a complexity setting:** recursive rules (`NP → Mod* Head PP?`) with a depth
  or word-count limit; the limit becomes a 1 word / 2 words / phrase / sentence setting.
- **Patterns learned from real names:** tag the parts of speech in a sample of MusicBrainz
  artist names (core data is CC0), count the templates, and use them to set weights and find
  missing shapes.
- **Idiom lists:** short closed lists for band-name modifiers (Last, Lost, Little, Electric,
  Silent, Golden, Seventh, Wild), like `NUMBERS`.
- **New shapes:** "The Hollows" (adjective as a plural noun), "The Wanderers" (verb as a person
  noun), "Colder than the Harbor", "The Last Lanterns", "The Seventh Harbor", "Year of the
  Wolf", "Nobody Sleeps", "Who Wakes the Wolves", single strong words.
- **Weights by pool size and fewer repeats:** weight a pattern by how many names it can make
  (small pools like "As I Lay …" repeat), and let the server's tries avoid a pattern already
  shown.
- **Measurements:** an example that reports, over 1,000 names, the share of each pattern,
  average syllables and SCOWL level, and how often words repeat, for each PR that changes
  words or patterns.
