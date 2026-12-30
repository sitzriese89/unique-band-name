# Roadmap

Where Unique Band Name is going, in order. Each item is a GitHub issue, and milestones group
them. What the site does is in [SPEC.md](../SPEC.md), design decisions are in
[ADR.md](../ADR.md), and ideas not yet planned are in [ideas.md](ideas.md).

**Audience:** a public, open-source website for bands choosing a name. Each milestone from M1
on ends in a release: a version tag. Up to v0.6.0 a release deployed to Fly.io; for now it is
run locally in Docker, until M9 puts the site on a new host (ADR-40).

## Status

The **Status** column of every table below says what is on `main`: **Done (#PR)**, **Partly
done (#PR: what)**, **Open** or **Dropped (why)**. Work in review isn't listed here: `gh pr list`
shows it, and each PR names its issue with `Fixes #n`.

- The PR that finishes an item sets its row to Done in the same PR, so the status is right the
  moment it merges. A PR that finishes part of an item says which part.
- A PR opened without that update: set the row when merging it.
- **Now** in "Order of work" marks the current step. Move it when a step is complete.
- New scope gets a row (and an issue) before work starts.

## Order of work

1. **M0** (alone: every other item builds on the scaffold).
2. **M1**, then release **v0.1.0**: the first live site. Released.
3. **M2**, then release **v0.2.0**. Released.
4. **M3** and **M4**, then release **v0.3.0**. Released.
5. **M5** and M6.1 to M6.3, then release **v0.4.0**. Released.
6. The rest of **M6**, then release **v0.5.0**. Released.
7. **M7**, then release **v0.6.0**. Released.
8. **M8**, then release **v0.7.0** (run locally in Docker, ADR-40). Released.
9. **M10**, then release **v0.8.0**. Released.
10. **M11**, then release **v0.9.0**. Released. M11.5 waited for its data and is now M13.1.
11. **M12** up to M12.8, with M12.15, M12.16 and M12.18, then release **v0.10.0**. Released.
12. The rest of **M12**, then release **v0.11.0**. **Now**
13. **M13**, then release **v0.12.0**. It changes the name generator and M12 the logos, so the two
    can run side by side.
14. Next scope: not planned yet ([ideas.md](ideas.md)). New items get a row and an issue
    before work starts.
15. **M9**, last: the site back online, on a host and a domain to be chosen. New milestones come
    before it.

Items whose dependencies are done can run in parallel. The coordinator groups them into waves
of issues that don't touch the same files (`implement` skill). Suggested waves, based on the
dependencies alone, are listed under each milestone.

## M0 · Foundation

A workspace that builds, tests and runs locally, with CI on every PR.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M0.1 Workspace scaffold and CI | [#1][1] | | Done (#26) |

## M1 · Name check (v0.1.0)

Check a name against MusicBrainz and Discogs and get a traffic-light verdict, live on Fly.io.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M1.1 Core domain types and name normalization | [#2][2] | M0.1 | Done (#29) |
| M1.2 Match classification and counts | [#3][3] | M1.1 | Done (#30) |
| M1.3 Verdict rules and confidence | [#4][4] | M1.1 | Done (#33) |
| M1.4 MusicBrainz client with global throttle | [#5][5] | M1.1 | Done (#32) |
| M1.5 Discogs client | [#6][6] | M1.1 | Done (#34) |
| M1.6 SQLite cache for source results | [#7][7] | M1.1 | Done (#31) |
| M1.7 Check API | [#8][8] | M1.2, M1.3, M1.4, M1.5, M1.6 | Done (#35) |
| M1.8 Per-IP rate limit for uncached checks | [#9][9] | M1.7 | Done (#40) |
| M1.9 Design tokens and home page | [#10][10] | M0.1 | Done (#27) |
| M1.10 Result page | [#11][11] | M1.7, M1.9 | Done (#41) |
| M1.11 Docker image and Fly.io deploy | [#12][12] | M0.1 | Done (#28) |
| M1.12 Retry MusicBrainz 503s with a backoff | [#36][36] | M1.4, M1.7 | Done (#39) |
| M1.13 Tune the near-match rule | [#37][37] | M1.2 | Done (#42) |

Suggested waves: (1) M1.1, M1.9, M1.11 → (2) M1.2, M1.3, M1.4, M1.5, M1.6 → (3) M1.7 →
(4) M1.8, M1.10, M1.12, M1.13 (M1.13 needs the maintainer's choice of rule first).

## M2 · Variants and compare (v0.2.0)

Suggest variants of a taken name, and compare up to 5 names side by side.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M2.1 Name variant generator | [#13][13] | M1.1 | Done (#47) |
| M2.2 Variants on the result page | [#14][14] | M2.1, M1.10 | Done (#49) |
| M2.3 Compare endpoint (SSE) | [#15][15] | M1.7 | Done (#48) |
| M2.4 Compare page | [#16][16] | M2.3, M1.10 | Done (#50) |

Suggested waves: (1) M2.1, M2.3 → (2) M2.2, M2.4.

## M3 · Popularity (v0.3.0)

Spotify and Last.fm popularity in the matches and in the verdict.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M3.1 Spotify client | [#17][17] | M1.4 | Done (#55) |
| M3.2 Last.fm client | [#18][18] | M1.4 | Done (#54) |
| M3.3 Popularity in the verdict | [#19][19] | M3.1, M3.2, M3.5, M3.6, M1.7 | Done (#61) |
| M3.4 Popularity on the result page | [#20][20] | M3.3, M1.10 | Done (#62) |
| M3.5 ListenBrainz listener counts | [#56][56] | M1.4 | Done (#60) |
| M3.6 Deezer client | [#57][57] | M1.4 | Done (#59) |
| M3.7 Deezer off by default | [#72][72] | M3.6, M3.3 | Done (#73) |

Suggested waves: (1) M3.1, M3.2 → (1b) M3.5, M3.6 → (2) M3.3 → (3) M3.4.

M3.5 and M3.6 were added after M3.1 found that Spotify no longer gives new development-mode
apps followers or popularity (February 2026, ADR-15), and Last.fm keys were unavailable: both
new sources need no key. M3.3 builds the verdict on whichever numbers a check has.

## M4 · Name generator (v0.3.0)

Drop the name variants and generate random names that already check green (ADR-19).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M4.1 Remove the name variants | [#63][63] | none | Done (#68) |
| M4.2 Random name generator | [#64][64] | M1.1 | Done (#69) |
| M4.3 Generate endpoint (SSE) | [#65][65] | M4.2, M1.7 | Done (#70) |
| M4.4 Generator page | [#66][66] | M4.3, M4.1, M1.10 | Done (#71) |

Suggested waves: (1) M4.1, M4.2 → (2) M4.3 → (3) M4.4.

## M5 · Better generated names (v0.4.0)

Tagged word lists, smarter patterns, sentence-shaped names, a mood picker and a word to
include or keep (ADR-21, ADR-23).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M5.1 Tagged word lists and smarter patterns | [#76][76] | M4.2 | Done (#81) |
| M5.2 Generator options: mood and a word to include | [#77][77] | M5.1, M5.5 | Done (#84) |
| M5.3 Generate API: mood and word parameters | [#78][78] | M5.2, M4.3 | Done (#87) |
| M5.4 Generator page: mood picker, word field and Keep | [#79][79] | M5.3, M4.4 | Done (#88) |
| M5.5 Sentence-shaped names | [#82][82] | M5.1 | Done (#83) |

Suggested waves: one at a time, M5.1 → M5.5 → M5.2 → M5.3 → M5.4. Each PR that changes words or
patterns lists samples for the maintainer's review.

## M6 · Dictionary words and pattern choice (v0.5.0)

Words from a filtered Open English WordNet import instead of hand-written lists, more
patterns, and a pattern picker in place of the moods (ADR-27).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M6.1 Remove the moods | [#89][89] | M5.4 | Done (#95) |
| M6.2 Dictionary import: word lists from Open English WordNet | [#90][90] | M6.1 | Done (#96) |
| M6.3 More patterns and word kinds | [#91][91] | M6.2 | Done (#97) |
| M6.4 Pattern choice in core and the generate API | [#92][92] | M6.3 | Done (#113) |
| M6.5 Generator page: pattern picker | [#93][93] | M6.4, M5.4 | Done (#114) |
| M6.6 Adjective classes and noun fit | [#99][99] | M6.3 | Done (#111) |
| M6.7 Generator rule fixes: possessives, giving verbs, rare plurals | [#100][100] | M6.6 | Done (#112) |
| M6.8 Generator measurements | [#101][101] | M6.4 | Done (#115) |

Suggested waves: one at a time, M6.1 → M6.2 → M6.3 → M6.6 → M6.7 → M6.4 (these all change
`generator.rs`) → M6.5, M6.8 (in parallel: the page and a core example). Each PR that changes
words or patterns lists samples for the maintainer's review.

## M7 · Online availability (v0.6.0)

Is the name still free for a domain, on Bandcamp and on social platforms?

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M7.1 Availability model and domain checks | [#21][21] | M1.7 | Done (#118) |
| M7.2 Bandcamp check | [#22][22] | M7.1 | Done (#120: address only; search disallowed by robots.txt, ADR-34) |
| M7.3 Social handle checks | [#23][23] | M7.1 | Done (#119) |
| M7.4 Availability panel | [#24][24] | M7.1, M7.2, M7.3, M1.10 | Done (#121) |

Suggested waves: (1) M7.1 → (2) M7.2, M7.3 → (3) M7.4.

## M8 · Name quality (v0.7.0)

Stronger words, names that hang together, patterns as data and a complexity setting. Follows
from samples of the M6 generator: bookish words, word pairs that don't belong together, and
frames that wear out quickly.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M8.1 Patterns as data | [#102][102] | M6.4, M6.8 | Done (#124) |
| M8.2 Word scores and weighted picks | [#103][103] | M6.6, M6.8 | Done (#125) |
| M8.3 Best of N candidates | [#104][104] | M8.2 | Done (#126) |
| M8.4 Themes | [#105][105] | M6.6, M8.2 | Done (#130) |
| M8.5 Idiom lists and new shapes from real band names | [#106][106] | M8.1 | Done (#134) |
| M8.6 Grammar and a complexity setting | [#107][107] | M8.1 | Done (#135) |
| M8.7 Generator page: complexity control | [#108][108] | M8.6, M6.5 | Done (#136) |
| M8.8 Theme tuning | [#131][131] | M8.4 | Done (#133) |

Suggested waves: one at a time, M8.1 → M8.2 → M8.3 → M8.4 → M8.8 → M8.5 → M8.6 → M8.7 (M8.8 follows from the review of M8.4): all but the
last change the word lists or the generator. M8.5's dump tool can start earlier, on its own.
Each PR shows the M6.8 stats before and after, next to its samples.

## M9 · Hosting

The site back online after the Fly.io free allowance ran out and Fly.io was removed (ADR-40).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M9.1 Hosting and a domain | [#127][127] | | Open |

## M10 · Creative names

Names from ideas instead of grammar patterns: invented words, hand-picked words for each idea, and
found phrases. Follows from the review of the generator after M8 and two blind reviews
([name-reviews.md](name-reviews.md)): stronger words in the old patterns did not make better names.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M10.1 Split `generator.rs` into modules | [#139][139] | M8.6 | Done (#151) |
| M10.2 Blind review of generated names | [#140][140] | M8.6 | Done (#150; results in [name-reviews.md](name-reviews.md)) |
| M10.3 Verbs and nouns that make names | [#141][141] | M10.1, M10.2 | Dropped (#153 missed its target) |
| M10.4 Strong adjectives and participles | [#142][142] | M10.3 | Dropped (for M10.5) |
| M10.5 Ideas instead of patterns | [#143][143] | M10.7 | Done (#158; review in [name-reviews.md](name-reviews.md)) |
| M10.6 Word pairs in the score | [#144][144] | M10.2, M10.5 | Dropped (for M10.5) |
| M10.7 Invented words | [#145][145] | M10.1 | Done (#157) |
| M10.8 Style and theme options | [#146][146] | M10.6, M10.7 | Dropped (no styles, themes or genres) |
| M10.9 A list of names without checks | [#147][147] | M10.5 | Done (#165) |
| M10.10 Generator page: a list of names | [#148][148] | M10.9 | Done (#166) |
| M10.11 Longer word lists for the ideas | [#154][154] | M10.5 | Dropped (#159 missed two blind reviews) |
| M10.12 Found phrases and more sayings | [#155][155] | M10.5 | Done (#164) |
| M10.13 Refuse a word that names a group of people | [#160][160] | M10.5 | Done (#163) |
| M10.14 Ideas for bright and neutral names | [#161][161] | M10.12 | Done (#167; review in [name-reviews.md](name-reviews.md)) |

Suggested waves: (1) M10.7 → (2) M10.5 → (3) M10.13, M10.9 → (4) M10.12, M10.10 → (5) M10.14. The
short lists of M10.5 repeat names, and longer ones made worse names (M10.11), so M10.12 adds whole
names, judged one by one by the maintainer. M10.12 and M10.13 come before the release. M10.12 and
M10.14 show samples and the result of a blind review (M10.2).

## M11 · Your names, your look

Find a name without leaving the list, keep the good ones, and give the site a look of its own for
each kind of band. Names get no genres: a theme changes only how the site looks (M10.8).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M11.1 Check a name, or a variation of it, in the list | [#170][170] | M10.10 | Done (#176) |
| M11.2 Shortlist: keep names in the browser | [#171][171] | M11.1 | Done (#194) |
| M11.3 Bright names for a typed verb | [#172][172] | M10.14 | Done (#177) |
| M11.4 Theme switcher, with the first theme: metal | [#173][173] | M11.2 | Done (#199) |
| M11.5 More variety for the generator, learned from names the maintainer likes | [#175][175] | M10.14 | Open (now M13.1) |
| M11.6 Four more themes: rock, pop, jazz and hip-hop | [#195][195] | M11.4 | Done (#201) |

Suggested waves: (1) M11.1, M11.3 → (2) M11.2 → (3) M11.4 → (4) M11.6. M11.3 starts with a list and M11.4 with
sketches for the maintainer, and both can be prepared during the waves before.

## M12 · A logo for your name

Turn a name into a logo with a click, in styles from black metal to funk, and take it away as SVG
and PNG. The logos are drawn by rules in the visitor's browser, without an image model, and only
styles that the maintainer marked good in a blind sheet get in. How this was found out:
[logo-exploration.md](logo-exploration.md).

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M12.1 Blind sheet for logos, and a first judgement | [#178][178] | | Done (#193) |
| M12.2 Look at real band logos and learn from them | [#179][179] | | Done (#197) |
| M12.3 The logo crate, with the Groove style | [#180][180] | M12.1 | Done (#198) |
| M12.4 Logo page, drawn in the browser | [#181][181] | M12.3, M11.2, M11.4 | Done (#206) |
| M12.5 Metal letters, with the black metal looks | [#182][182] | M12.2, M12.3 | Done (#208) |
| M12.6 Take it with you: SVG, PNG and the small mark | [#183][183] | M12.4 | Done (#215) |
| M12.7 Styles from open fonts: Stack, Script, Paper and Bubble | [#184][184] | M12.3 | Done (#214) |
| M12.8 Signs and names that are never drawn | [#185][185] | M12.5, M12.7, M12.15, M12.16 | Done (#216) |
| M12.9 Keep this, change that | [#186][186] | M12.5, M12.6 | Open |
| M12.10 Cut: a metalcore style | [#187][187] | M12.2, M12.5 | Done (#241) |
| M12.11 Emblems and the Badge style | [#188][188] | M12.7, M12.8 | Done (#242) |
| M12.12 Logos on the shortlist | [#189][189] | M12.9 | Open |
| M12.13 Jazz and hip-hop styles of their own | [#190][190] | M12.2, M12.7, M12.8 | Open |
| M12.14 Crest: a symbol that grows with the metal letters | [#191][191] | M12.5, M12.11 | Open |
| M12.15 Death metal looks: Rot, Shards and Claw | [#203][203] | M12.5 | Done (#209) |
| M12.16 Root looks: Tree and Tree roots | [#204][204] | M12.5 | Done (#211) |
| M12.17 More variety in Groove | [#207][207] | M12.4 | Open |
| M12.18 A compact style chooser on the logo page | [#210][210] | M12.16 | Done (#213) |
| M12.19 Deep roots: roots that join without a knot | [#212][212] | M12.16 | Open |
| M12.20 Refuse "Lynch" before the name of a group of people in a logo | [#219][219] | M12.8 | Done (#234) |
| M12.21 Theme fonts with a reserved name | [#220][220] | M12.7 | Done (#236) |
| M12.22 Hand: a hand-lettered style | [#238][238] | M12.7, M12.8 | Open |

Suggested waves: (1) M12.1, M12.2 → (2) M12.3 → (3) M12.4, M12.5 → (4) M12.6, M12.7, M12.15,
M12.16 → M12.18 → (5) M12.8 → release **v0.10.0** → (6) M12.20, M12.21 → (7) M12.9, M12.10,
M12.11 → (8) M12.12, M12.17, M12.19, M12.22 → (9) M12.13 → (10) M12.14. M12.8 has to be done before the
release. After it, the logo page is complete and M12 could stop there; the rest goes into v0.11.0.
M12.20 closes a gap in M12.8 and comes first. M12.5, M12.15 and M12.16 follow sketches that the
maintainer picked; the metal looks are styles of their own, without a switch. M12.10, M12.11, M12.17
and M12.22 start with sketches too, in the order that the second round of marks gave
([logo-traits.md](logo-traits.md#second-round-what-the-favourites-share)).

## M13 · More kinds of names

More variety in the generator, from kinds of names it doesn't make yet. Nearly six of ten names
today are an invented word or a known phrase. Among names the maintainer likes these are rare, and
nine kinds that occur there never come up. More words in today's ideas would not help: most names of
two freely drawn words were weak in the reviews (M10.3, M10.11). So a new idea has one open slot, is
a word made by rule, or is a list of whole names that the maintainer read.

| Item | Issue | Depends on | Status |
|---|---|---|---|
| M13.1 More variety for the generator, learned from names the maintainer likes | [#175][175] | M10.14 | Open |
| M13.2 Numbers for variety: repeats, kinds and taken names | [#222][222] |  | Done (#235) |
| M13.3 Invented words that are no real words | [#223][223] |  | Done (#237) |
| M13.4 More sounds for invented words | [#224][224] | M13.2, M13.3 | Open |
| M13.5 Blends: two words that share letters | [#225][225] | M13.2 | Open |
| M13.6 A thing and an invented name | [#226][226] | M13.4 | Open |
| M13.7 Two nouns, and two words in one, read one by one | [#227][227] | M13.2 | Open |
| M13.8 Commands and cut-off lines | [#228][228] | M13.2 | Open |
| M13.9 Odd little stories, and "The" with two words | [#229][229] | M13.2 | Open |
| M13.10 The new mix | [#230][230] | M13.4 to M13.9 | Open |

Suggested waves: (1) M13.1, M13.2, M13.3 → (2) M13.4, M13.5 → (3) M13.6, M13.7, M13.8, M13.9 → (4) M13.10 →
release **v0.12.0**. Every idea starts with a sheet for the maintainer, and only what does well there is
built, so any of M13.4 to M13.9 may be dropped. The sheets of a later wave can be written during the
one before. All of them add to `ideas.txt`: merge one at a time.

[1]: https://github.com/sitzriese89/unique-band-name/issues/1
[2]: https://github.com/sitzriese89/unique-band-name/issues/2
[3]: https://github.com/sitzriese89/unique-band-name/issues/3
[4]: https://github.com/sitzriese89/unique-band-name/issues/4
[5]: https://github.com/sitzriese89/unique-band-name/issues/5
[6]: https://github.com/sitzriese89/unique-band-name/issues/6
[7]: https://github.com/sitzriese89/unique-band-name/issues/7
[8]: https://github.com/sitzriese89/unique-band-name/issues/8
[9]: https://github.com/sitzriese89/unique-band-name/issues/9
[10]: https://github.com/sitzriese89/unique-band-name/issues/10
[11]: https://github.com/sitzriese89/unique-band-name/issues/11
[12]: https://github.com/sitzriese89/unique-band-name/issues/12
[13]: https://github.com/sitzriese89/unique-band-name/issues/13
[14]: https://github.com/sitzriese89/unique-band-name/issues/14
[15]: https://github.com/sitzriese89/unique-band-name/issues/15
[16]: https://github.com/sitzriese89/unique-band-name/issues/16
[17]: https://github.com/sitzriese89/unique-band-name/issues/17
[18]: https://github.com/sitzriese89/unique-band-name/issues/18
[19]: https://github.com/sitzriese89/unique-band-name/issues/19
[20]: https://github.com/sitzriese89/unique-band-name/issues/20
[21]: https://github.com/sitzriese89/unique-band-name/issues/21
[22]: https://github.com/sitzriese89/unique-band-name/issues/22
[23]: https://github.com/sitzriese89/unique-band-name/issues/23
[24]: https://github.com/sitzriese89/unique-band-name/issues/24
[36]: https://github.com/sitzriese89/unique-band-name/issues/36
[37]: https://github.com/sitzriese89/unique-band-name/issues/37
[56]: https://github.com/sitzriese89/unique-band-name/issues/56
[57]: https://github.com/sitzriese89/unique-band-name/issues/57
[63]: https://github.com/sitzriese89/unique-band-name/issues/63
[64]: https://github.com/sitzriese89/unique-band-name/issues/64
[65]: https://github.com/sitzriese89/unique-band-name/issues/65
[66]: https://github.com/sitzriese89/unique-band-name/issues/66
[72]: https://github.com/sitzriese89/unique-band-name/issues/72
[76]: https://github.com/sitzriese89/unique-band-name/issues/76
[77]: https://github.com/sitzriese89/unique-band-name/issues/77
[78]: https://github.com/sitzriese89/unique-band-name/issues/78
[79]: https://github.com/sitzriese89/unique-band-name/issues/79
[82]: https://github.com/sitzriese89/unique-band-name/issues/82
[89]: https://github.com/sitzriese89/unique-band-name/issues/89
[90]: https://github.com/sitzriese89/unique-band-name/issues/90
[91]: https://github.com/sitzriese89/unique-band-name/issues/91
[92]: https://github.com/sitzriese89/unique-band-name/issues/92
[93]: https://github.com/sitzriese89/unique-band-name/issues/93
[99]: https://github.com/sitzriese89/unique-band-name/issues/99
[100]: https://github.com/sitzriese89/unique-band-name/issues/100
[101]: https://github.com/sitzriese89/unique-band-name/issues/101
[102]: https://github.com/sitzriese89/unique-band-name/issues/102
[103]: https://github.com/sitzriese89/unique-band-name/issues/103
[104]: https://github.com/sitzriese89/unique-band-name/issues/104
[105]: https://github.com/sitzriese89/unique-band-name/issues/105
[106]: https://github.com/sitzriese89/unique-band-name/issues/106
[107]: https://github.com/sitzriese89/unique-band-name/issues/107
[108]: https://github.com/sitzriese89/unique-band-name/issues/108
[127]: https://github.com/sitzriese89/unique-band-name/issues/127
[131]: https://github.com/sitzriese89/unique-band-name/issues/131
[139]: https://github.com/sitzriese89/unique-band-name/issues/139
[140]: https://github.com/sitzriese89/unique-band-name/issues/140
[141]: https://github.com/sitzriese89/unique-band-name/issues/141
[142]: https://github.com/sitzriese89/unique-band-name/issues/142
[143]: https://github.com/sitzriese89/unique-band-name/issues/143
[144]: https://github.com/sitzriese89/unique-band-name/issues/144
[145]: https://github.com/sitzriese89/unique-band-name/issues/145
[146]: https://github.com/sitzriese89/unique-band-name/issues/146
[147]: https://github.com/sitzriese89/unique-band-name/issues/147
[148]: https://github.com/sitzriese89/unique-band-name/issues/148
[154]: https://github.com/sitzriese89/unique-band-name/issues/154
[155]: https://github.com/sitzriese89/unique-band-name/issues/155
[160]: https://github.com/sitzriese89/unique-band-name/issues/160
[161]: https://github.com/sitzriese89/unique-band-name/issues/161
[170]: https://github.com/sitzriese89/unique-band-name/issues/170
[171]: https://github.com/sitzriese89/unique-band-name/issues/171
[172]: https://github.com/sitzriese89/unique-band-name/issues/172
[173]: https://github.com/sitzriese89/unique-band-name/issues/173
[175]: https://github.com/sitzriese89/unique-band-name/issues/175
[178]: https://github.com/sitzriese89/unique-band-name/issues/178
[179]: https://github.com/sitzriese89/unique-band-name/issues/179
[180]: https://github.com/sitzriese89/unique-band-name/issues/180
[181]: https://github.com/sitzriese89/unique-band-name/issues/181
[182]: https://github.com/sitzriese89/unique-band-name/issues/182
[183]: https://github.com/sitzriese89/unique-band-name/issues/183
[184]: https://github.com/sitzriese89/unique-band-name/issues/184
[185]: https://github.com/sitzriese89/unique-band-name/issues/185
[186]: https://github.com/sitzriese89/unique-band-name/issues/186
[187]: https://github.com/sitzriese89/unique-band-name/issues/187
[188]: https://github.com/sitzriese89/unique-band-name/issues/188
[189]: https://github.com/sitzriese89/unique-band-name/issues/189
[190]: https://github.com/sitzriese89/unique-band-name/issues/190
[191]: https://github.com/sitzriese89/unique-band-name/issues/191
[195]: https://github.com/sitzriese89/unique-band-name/issues/195
[203]: https://github.com/sitzriese89/unique-band-name/issues/203
[204]: https://github.com/sitzriese89/unique-band-name/issues/204
[207]: https://github.com/sitzriese89/unique-band-name/issues/207
[210]: https://github.com/sitzriese89/unique-band-name/issues/210
[212]: https://github.com/sitzriese89/unique-band-name/issues/212
[219]: https://github.com/sitzriese89/unique-band-name/issues/219
[220]: https://github.com/sitzriese89/unique-band-name/issues/220
[222]: https://github.com/sitzriese89/unique-band-name/issues/222
[223]: https://github.com/sitzriese89/unique-band-name/issues/223
[224]: https://github.com/sitzriese89/unique-band-name/issues/224
[225]: https://github.com/sitzriese89/unique-band-name/issues/225
[226]: https://github.com/sitzriese89/unique-band-name/issues/226
[227]: https://github.com/sitzriese89/unique-band-name/issues/227
[228]: https://github.com/sitzriese89/unique-band-name/issues/228
[229]: https://github.com/sitzriese89/unique-band-name/issues/229
[230]: https://github.com/sitzriese89/unique-band-name/issues/230
[238]: https://github.com/sitzriese89/unique-band-name/issues/238
