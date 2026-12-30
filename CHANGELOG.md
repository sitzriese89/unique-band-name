# Changelog

All notable changes to Unique Band Name are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). Releasing is described in
[CONTRIBUTING.md](CONTRIBUTING.md#releasing).

## [Unreleased]

### Added

- A logo style for metalcore: **Cut**, tall narrow letters cut like knife edges. Its six builds are
  long points, a slash through the name, a long stroke under it, hairlines with one tall letter,
  words locked into a block, and leaning points; some have a worn surface (ADR-64).
- Badge, a logo style in one colour: an emblem of a thing in your name ("Fox Season" gets a fox)
  over the type, between two heavy words or inside a ring of type; a name without such a thing gets
  its initials, woven or mirrored. The emblem alone is the small mark. There are 44 emblems, all
  drawn for this project (ADR-63).

### Changed

- The theme Jazz sets its small text in STIX Two Text in place of Source Serif 4, and Pop loads
  Righteous whole, as it was published. Both fonts have a reserved name, so they may not be shipped
  cut down as they were.
- No logo is drawn for "Lynch" right before a word that names a group of people, also with "the",
  "all those" and the like between them. "Lynch", "David Lynch" and "Lynch Mob" are drawn as before
  (ADR-61).
- Invented words are no longer real words or common names ("Legal", "Humus", "Nathan"), by the
  SCOWL word lists up to size 70; rarer words can still come up (ADR-62). A seed gives different
  names than in 0.10.0 where it gave such a word.

### Fixed

- An invented word is never a word that names a group of people or is refused ("Irish", "Amish",
  "Danish"), nor its plural (ADR-62). "Balochi" is a word for a group of people now, and "Heimat" is
  no invented word.

## [0.10.0] - 2026-12-26

A logo for your name: thirteen styles drawn in your browser, from black metal to bubble letters, to
take with you as SVG or PNG.

### Added

- A logo page, `/logo`: type a name, choose a style and one of six logos, move a slider from
  readable to extreme, ask for six more, and see your choice large on black and on white. "Make a
  logo" leads there from a result and from the generator. The logos are drawn by rules in your
  browser, without an image model and without sending anything (ADR-58).
- Thirteen styles, shown as pictures of your name, in one row to swipe on a phone and at most two
  rows on a wide screen:
  - Groove, round letters of parallel lines;
  - black metal: Bat wing, Splinter and Spearhead, from a pointed word to blades and tangle;
  - death metal: Rot with dripping letters, Shards with letters like knives, and Claw with torn
    ends and a claw under the word;
  - roots: Tree, whose letters stand on roots and carry boughs, and Tree roots with the roots alone;
  - from open fonts (ADR-59): Stack, a bent poster with a solid shadow; Script, a rising line with a
    drawn tail; Paper, letters cut from newspapers; and Bubble, fat letters that lie over each other.
- Take your logo with you: as SVG, or as PNG with a transparent background, in black, white or the
  colours of the style. With it comes a small mark, the first letter in the same style, for profile
  pictures. The page shows both at small sizes, says when a line is too thin for print, and says
  what a logo does not promise (ADR-60).
- Some names are not drawn as a logo: those with a word the generator refuses too, with a slogan of
  the Nazis or of a hate group, or with the number 1488. The page says which part it is. 88 and 18
  are drawn, but not in the sharp styles. The surname Lynch is drawn (ADR-61).
- Every letter in every style is tested against the Sig runes, the swastika and other signs of the
  far right, and those that came too near were redrawn (ADR-61).
- A page with every font of the site and its licence, `/licences`, linked in the footer.

## [0.9.0] - 2026-12-25

Your names, your look: check, change and save names right in the list, and choose the site's look.

### Added

- Check a name in its box of the list on the generator page: the verdict shows on the same line,
  with "More info" for the full result. A name can be changed and the variation checked in the
  same place (ADR-53).
- A shortlist: "Save" a name from the generator or a result page, and find it on `/shortlist`,
  linked in the header. Check the names there, remove them, or compare up to five. The list is
  kept in your browser only, with no account (ADR-55).
- Themes, chosen in the footer: Metal, Rock (a surf green camper van), Pop (a purple dance
  floor), Jazz (a lead sheet) and Hip-hop (a silver boombox). Today's look, "Classic", stays the
  default. The choice is kept in your browser (ADR-57).
- A generator idea for verbs, "Small story" ("The Summer I Swam"): a typed verb now gives bright
  names too, in one name and in a list. Everyday verbs such as "eat", "play" and "forget" count
  as verbs when typed (ADR-54).
- A crate that draws logos by rules, with a first style, Groove. The site has no page for it yet
  (ADR-56).

### Changed

- "Check" in the list no longer opens the result page at once (ADR-53).
- The weights of the generator's ideas, so a seed gives different names than in 0.8.0.
- Words for rape, sexual abuse and lynching can't be used as the word to include.

## [0.8.0] - 2026-12-24

Names worth keeping: the generator works from ideas and names approved by hand, dark and bright,
and shows many names at once.

### Added

- "Show many names" on the generator page: a list of names marked as not checked, each with
  "Check" and Keep, which Back brings back (ADR-51).
- `GET /api/names`: up to 20 generated names at once, with their words, not checked against any
  source (ADR-50).
- Invented words with the sound of old myth names ("Moitu"), the idea that comes up most
  (ADR-46).
- Found phrases ("Lemon Zest") and whole shifted sayings ("Time Waits for No King"): 208 names,
  each approved by hand and not taken when it was added (ADR-49, ADR-52).
- Two ideas for bright and neutral names, "Sunny side" ("Breakfast With Foxes") and "Colour and
  taste" ("Honey Static"). The darker ideas come up less often (ADR-52).

### Changed

- **Breaking:** the name generator makes names from nine ideas with their own hand-picked words
  and whole names instead of grammar patterns (ADR-47). A seed gives different names than in
  0.7.0.
- **Breaking:** `GET /api/generate` takes `idea` instead of `pattern` (`empty_idea`,
  `unknown_idea`); `pattern` is now ignored. `GET /api/ideas` replaces `GET /api/patterns`.
- The generator page's "Pattern" picker is "Idea", and its URL uses `idea`. A link with
  `pattern` opens with Any.
- A word to include that names a group of people (a religion, a people or nationality, a sexual
  orientation, a gender identity, a disability, or a slur for one) is now refused with
  `word_does_not_fit`, so it can't end up in a name like "Undoing of ..." (ADR-48).
- Names of leading Nazis and of camps, "nazi", "holocaust", "genocide" and a few more words are
  refused the same way (ADR-52).

### Removed

- The patterns and grammar, themes, word scores in the draw, best of six candidates and the
  compounds (ADR-47).

### Fixed

- The idea picker no longer cuts off long labels.

## [0.7.0] - 2026-12-18

Better generated names: words that suit a band, names that hang together, and a choice of
length.

### Added

- "Length" control on the generator page: Any, One word, Short, Phrase or Sentence. The level
  goes into the URL next to the pattern and the word (`/generate?level=short`), and a level
  that can't go with the chosen pattern or word is explained by the control (ADR-44, ADR-45).
- `GET /api/levels`: the levels' ids, labels, examples and word counts, shortest first.
- `GET /api/generate` takes an optional `level` (`one`, `short`, `phrase`, `sentence`). An
  empty or unknown level is a `400` (`empty_level`, `unknown_level`), and so is a level that no
  name of the chosen pattern, or with the chosen word, can reach (`level_does_not_fit`), all
  before the stream starts.
- Two grammar patterns, `phrase-grammar` and `sentence-grammar`, built from a small grammar in
  the pattern file: noun phrases ("Wolves of the Moon") and clauses ("While They Melt"). They
  are used for a level or when chosen; without either, names are made as before (ADR-44).
- Themes: a name often draws most of its words from one of ten worlds (sea, night, forest,
  fire, winter, decay, sacred, machine, space, desert), by weight and never as a filter
  (ADR-41, ADR-42).
- Eight patterns from the shapes of real band names, with closed lists for their idioms, and
  13 more well-known names the generator avoids (ADR-43).
- `nameshapes` dev tool: counts the shapes of group names in a pinned MusicBrainz dump and
  writes [docs/band-name-shapes.md](docs/band-name-shapes.md) (ADR-43).
- `compose.yaml`: `docker compose up --build` runs the release image on
  http://localhost:8080 with a volume for the cache (ADR-39).

### Changed

- Words are drawn by a score from 1 to 100 (frequency, syllables, length, concreteness, and a
  hand-written boost list for proven band-name words), so names use shorter, more concrete
  words: names with a word of 10 or more letters fell from 28% to 8%. Pattern slots can cap a
  word's syllables (ADR-37).
- Each name is picked from six candidates, by weight on a score for its words, its length and
  its sound (alliteration) (ADR-38).
- The patterns are a data file, `crates/core/patterns.txt`, weighted by how many names each can
  make, and the tries of one request no longer repeat a shape (ADR-36).
- A seed gives different names than in 0.6.0.

### Removed

- Fly.io: the configuration, the deploy on a version tag and `TRUST_FLY_CLIENT_IP`. The rate
  limit counts clients by their TCP peer address. Releases run locally with
  `docker compose up --build` until the site has a new host.

## [0.6.0] - 2026-12-12

Is the name still free online? A check now shows the domains, Bandcamp and social handles.

### Added

- "Online" section on the result page, and a compact row on each compare card: whether the
  name is free as a `.com`, `.band` and `.music` domain, as a Bandcamp address, and on
  Instagram, TikTok and YouTube, each with a link. It is never part of the verdict and uses
  none of its colours (ADR-33).
- Domains are looked up over RDAP at the registries. `DOMAIN_TLDS` chooses the TLDs (default
  `com,band,music`) (ADR-33).
- Bandcamp: whether `<name>.bandcamp.com` is taken, from the address's redirect alone.
  Bandcamp's search is closed to automated clients, so Bandcamp artists are not searched.
  `BANDCAMP_ENABLED=false` turns it off (ADR-34).
- YouTube handles are checked through the YouTube Data API when `YOUTUBE_API_KEY` is set.
  Instagram and TikTok are never checked automatically, as their terms forbid it: they show
  "Look it up" with a link, and so does YouTube without a key (ADR-35).
- `GET /api/check` and `GET /api/compare` return an `availability` list per name, with the
  status `free`, `taken` or `unknown` and, when unknown, a `reason` (`timeout`,
  `rate_limited`, `error` or `not_checked`). Known answers are cached for a day.

## [0.5.0] - 2026-12-12

Pick the shape of a generated name, and words that go together.

### Added

- Pattern picker on the generator page: "Any" or one of 28 shapes, each shown with an example
  ("Cold, Dark Wolves", "Send Me the Mountain"). The pattern goes into the URL next to the
  word (`/generate?pattern=nouns-of-mass&word=fox`), and a word that can't go into the chosen
  pattern is explained by the word field (ADR-32).
- `GET /api/patterns`: the patterns' ids, labels and examples, in table order.
- `GET /api/generate` takes an optional `pattern`. A chosen pattern is always used. An empty
  or unknown id is a `400` (`empty_pattern`, `unknown_pattern`), and so is a word that fits no
  slot of the pattern (`word_does_not_fit`), all before the stream starts (ADR-32).
- `generator_stats` example for developers: pattern shares, word lengths, repeats and word-list
  use over a range of seeds, so changes to the words or patterns can be compared.

### Changed

- Adjectives only go with nouns they suit: each adjective has classes (colour and light,
  temperature, texture, sound, age, size, mood, character, sacred) that decide which kinds of
  noun it describes, and bookish adjectives are left out. The list has about 850 adjectives
  instead of 2,150 (ADR-30).
- Only creatures and people own things in `<Noun>'s <Nouns>` ("Widow's Orchards"), only a short
  list of verbs fills "Send Me the …", and plurals nobody uses ("Countrysides") are gone
  (ADR-31). A given seed gives a different name than in 0.4.0.

## [0.4.0] - 2026-12-12

A generator with dictionary words, many more name shapes, and a word to include or keep.

### Added

- Include a word on the generator page: an optional field whose word goes into every try, in
  a slot that suits it and in any of its forms ("wolf" as Wolf or Wolves). Each word of a try
  has a **Keep** button that fills the field and generates again. The setup is in the URL
  (`/generate?word=fox`); opening such a link fills the field without generating (ADR-21,
  ADR-26).
- `GET /api/generate` takes an optional `word`, and each `attempt` event has `words`: the
  name's words, each with `text`, `keepable` and `included`. A bad word is a `400` before the
  stream starts, with the code `empty_word`, `word_too_long` or `word_not_letters`; an
  unreadable query is `bad_query` (ADR-25).
- More name shapes: sentences ("While She Sinks", "Send Me the Mountain"), compounds, verb
  phrases, numbers, possessives, comma pairs and adverbs (ADR-23, ADR-29).

### Changed

- The generator's words come from a filtered import of Open English WordNet 2026 (CC BY 4.0)
  with SCOWL for word frequency, instead of hand-written lists: about 2,150 adjectives, 1,700
  nouns, 1,700 verbs and 440 adverbs. The lists are written by the new `crates/wordlist` tool
  (ADR-27, ADR-28). A given seed gives a different name than in 0.3.0.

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
