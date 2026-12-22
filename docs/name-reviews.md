# Blind reviews of generated names

The results of the blind reviews (SPEC §6.5; how to run one is in
[CONTRIBUTING.md](../CONTRIBUTING.md#blind-review-of-generated-names)). One person, the maintainer,
marks each name as good, fine or bad without seeing where it comes from. Add a section for each
review, newest first.

## Baseline, after M8 (2026-12-22)

200 names of the generator as of v0.7.0: 120 of the default draw and 20 of each level (seeds from 0).
**15 good, 45 fine, 140 bad.** In the default draw, which is what the site makes without a level, 10
good, 34 fine and 76 bad (63%).

What it says about M10:

- **The words are the main problem, and not only the verbs.** 37 of 44 names with a verb are bad (84%),
  but so are 103 of the 156 without one (66%).
- **Short names do better.** Bad are 11 of 21 names of one word (52%), 87 of 132 of two or three (66%)
  and 42 of 47 of four or more (89%).
- **The grammar patterns of M8.6 don't help yet:** 20 of their 22 names are bad, none is good.
- **Some sentence patterns had no hit:** `nouns-verb-the-noun` 9 of 9 bad, `we-verb-as-nouns` 6 of 6.

Good names: Steel Cogs, Heiress's Moths, Lost Phantom, Trail the Thorns, Motherly Wrangling, Azure as
Midnight, An Evening to Prophesy, The Walkers, Fondly Withdrawing, Ocean, Starharbor, Mime, The Pale
Flames, Chewy Orbits, Panther.

Most patterns have fewer than ten names here, so a single pattern's share says little.

```text
Blind review: 200 names on the sheet, 200 marked, 0 unmarked, 0 in more than one run.
The shares are of the marked names. A few names say little: read the counts.

                                | baseline
                                | marked       good       fine        bad unmarked
Total
all names                       |    200  15   (8%)  45  (23%) 140  (70%)        0
By pattern
a-time-to-verb                  |      5   1  (20%)   1  (20%)   3  (60%)        0
adjective-as-mass               |      9   1  (11%)   2  (22%)   6  (67%)        0
adjective-noun                  |      6   0   (0%)   4  (67%)   2  (33%)        0
adjective-nouns                 |     13   1   (8%)   3  (23%)   9  (69%)        0
adverb-verbing                  |      3   2  (67%)   0   (0%)   1  (33%)        0
as-i-lay-verbing                |      1   0   (0%)   0   (0%)   1 (100%)        0
as-pronoun-verb-beyond-the-noun |      3   0   (0%)   0   (0%)   3 (100%)        0
children-of-the-noun            |      1   0   (0%)   0   (0%)   1 (100%)        0
compound                        |     14   1   (7%)   4  (29%)   9  (64%)        0
idiom-noun                      |      3   1  (33%)   1  (33%)   1  (33%)        0
noun-and-the-nouns              |      5   0   (0%)   1  (20%)   4  (80%)        0
noun-nouns                      |      6   1  (17%)   1  (17%)   4  (67%)        0
nouns-in-mass                   |      7   0   (0%)   2  (29%)   5  (71%)        0
nouns-of-mass                   |     10   0   (0%)   4  (40%)   6  (60%)        0
nouns-of-the-noun               |      3   0   (0%)   1  (33%)   2  (67%)        0
nouns-verb-the-noun             |      9   0   (0%)   0   (0%)   9 (100%)        0
number-nouns                    |      3   0   (0%)   0   (0%)   3 (100%)        0
phrase-grammar                  |     15   0   (0%)   1   (7%)  14  (93%)        0
possessive-nouns                |     14   1   (7%)   3  (21%)  10  (71%)        0
sentence-grammar                |      7   0   (0%)   1  (14%)   6  (86%)        0
single-noun                     |      7   3  (43%)   2  (29%)   2  (29%)        0
the-adjective-nouns             |     11   1   (9%)   2  (18%)   8  (73%)        0
the-agents                      |      2   1  (50%)   1  (50%)   0   (0%)        0
the-idiom-nouns                 |      6   0   (0%)   4  (67%)   2  (33%)        0
the-noun-agents                 |      3   0   (0%)   2  (67%)   1  (33%)        0
the-noun-is-adjective           |      6   0   (0%)   1  (17%)   5  (83%)        0
the-noun-nouns                  |      5   0   (0%)   2  (40%)   3  (60%)        0
the-ordinal-noun                |      3   0   (0%)   1  (33%)   2  (67%)        0
two-adjectives-nouns            |      4   0   (0%)   0   (0%)   4 (100%)        0
verb-the-noun                   |      3   0   (0%)   1  (33%)   2  (67%)        0
verb-the-nouns                  |      4   1  (25%)   0   (0%)   3  (75%)        0
we-verb-as-nouns                |      6   0   (0%)   0   (0%)   6 (100%)        0
while-pronoun-verb              |      3   0   (0%)   0   (0%)   3 (100%)        0
By level
one                             |     21   4  (19%)   6  (29%)  11  (52%)        0
short                           |     59   7  (12%)  13  (22%)  39  (66%)        0
phrase                          |     83   3   (4%)  23  (28%)  57  (69%)        0
sentence                        |     37   1   (3%)   3   (8%)  33  (89%)        0
By draw (how the name was asked for)
default                         |    120  10   (8%)  34  (28%)  76  (63%)        0
level one                       |     20   4  (20%)   5  (25%)  11  (55%)        0
level phrase                    |     20   0   (0%)   3  (15%)  17  (85%)        0
level sentence                  |     20   1   (5%)   1   (5%)  18  (90%)        0
level short                     |     20   0   (0%)   2  (10%)  18  (90%)        0
```
