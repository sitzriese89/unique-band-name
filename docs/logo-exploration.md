# Band logos for generated names: what is possible

Exploration, 2026-12-24, for milestone M12 of the [roadmap](roadmap.md). The prototypes, their
pictures and the page to try them are not in the repo. The numbers of usable logos are the count of
the one who made them, not a blind review.

## In short

- **Yes, a program can draw good band logos, without an image model.** Ten styles came out of one small
  Rust engine. Of 200 logos in a row, nothing left out, I would hand **127 (64 %)** to a band as they
  are. That is my own mark, not a blind one, and I made them. The maintainer's marks decide.
- **Recommendation: draw by rules, in the visitor's browser.** Use own letters for metal, funk and
  metalcore, open fonts for the rest, and own emblems. The main reason: metal is where fonts fail and
  where own letters work, because a program that knows the strokes can make a spike grow *out of* a
  stem. It also costs nothing to run and needs no key.
- **Image models only offline, if at all**, to collect ideas for ingredients that a person redraws.
- **First step:** the maintainer marks a blind sheet of these logos (M12.1). It costs little and
  answers the only question that can sink the plan: are they good enough?
- **First impression of the maintainer:** Thorn has to be much more death and black metal; the other
  styles are liked. Real logos are looked at for that (M12.2).

## The ways compared

| Way | Quality today | Effort | Cost per logo | Licence and ownership | Main risk |
|---|---|---|---|---|---|
| 1. Fonts changed by rule | Good for rock, soul, posters. Looks like a font in metal. | Low | None | OFL fonts are fine for logos [1] | Looks like everybody's font |
| 2. Own letters | **Best result**: metal and funk | High at first, then low per style | None | All ours | A person must draw and judge |
| 3. Emblems | Good for indie; weak on top of metal letters | About 20 lines for each emblem | None | Own drawings: nobody to credit | A random emblem says nothing |
| 4. Hosted models | Not tried (no key, no money) | Low | $0.006 to $0.30 [2–6] | Differs by provider; copyright doubtful [7, 8] | Cost and abuse on a site without accounts |
| 4b. Open models, self-run | Not tried | High: a graphics card | A server with 13 to 16 GB of video memory [9, 10] | Apache 2.0 for the two below | Can't run on a free small server |
| 5. Rules, models offline for ideas | Sensible later | Low | Cents, once | Redrawn by hand | Little gain so far |

## What the prototypes showed

| Style | For | Letters | Usable of 20 | Time, median / slowest | SVG |
|---|---|---|---|---|---|
| Thorn | black and extreme metal | own | 13 | 53 / 88 ms | 32 KB |
| Root | death metal, doom | own | 12 | 77 / 109 ms | 47 KB |
| Crest | metal with a symbol | own and emblem | 9 | 63 / 96 ms | 33 KB |
| Cut | metalcore, industrial | own, on a grid | 13 | 0.5 / 1 ms | 2 KB |
| Groove | funk, disco, pop | own, on a grid | **17** | 51 / 92 ms | 36 KB |
| Stack | rock, posters | fonts | 14 | 19 / 67 ms | 13 KB |
| Paper | punk, garage | fonts | 12 | 1 / 3 ms | 5 KB |
| Bubble | pop, hip-hop | fonts | 9 | 88 / 174 ms | 14 KB |
| Script | soul, rock and roll | fonts | 14 | 36 / 52 ms | 16 KB |
| Badge | indie, folk | fonts and emblem | 14 | 2 / 13 ms | 8 KB |

Times: native, one core of a laptop (i5-8365U) while other work was running, 80 logos per style,
"extreme" at 0.65.

**In the browser** the slow styles take about 1.3 to 1.7 times as long. With the processor slowed
down six times, as a stand-in for a cheap phone, a metal logo takes 0.5 to 0.9 seconds and the slowest Bubble 1.3. I had no
real phone. The engine with all fonts is 592 KB compressed and used 15 MB of memory.

**The "extreme" slider works.** The same metal letters go from a clean word to a tangle.

### What made them better

1. **Everything must grow out of a letter.** An arc under the metal word looked stuck on in three
   versions. Without it, and with the spikes longer in the middle, it was right at once.
2. **Fewer, longer blades.** Many short thorns look like fuzz.
3. **Stretch the letter, not its weight.** Own strokes keep their thickness at any width. That lets a
   letter and its partner on the other side get the same width, and the mirror works for any name.
4. **Fill the inner corners a little.** Ink gathers in a drawn joint. This took the "font with spikes"
   look away.
5. **A gap where things overlap.** It keeps a word readable, also in one colour.

### What stays bad

- Metal seeds are cousins of each other. It needs more builds, not more seeds.
- Names with a round letter at the rim (Glass Moss) have no stem to grow from.
- Crest: the emblem has another line than the letters.
- Cut is close to a techno font. For metalcore this is the style to put work into.
- Bubble closes the holes of O and E. It is not graffiti.
- **There is no real jazz style.** Paper reads as punk.
- Curves have more points than a designer would set, with small kinks at 3000 pixels.

## What makes a logo of a scene recognisable

General craft knowledge and what the trials showed, not a study. No real logo was copied or used.

| Scene | In terms a program can use |
|---|---|
| Black and death metal | Mirror line in the middle; first and last letter larger; words fill one outline; strokes swell and end in points; spikes fan out from the centre; one colour |
| Metalcore | Hard, wide capitals of even weight; one or two cuts through the whole word; a few stems drawn out; much empty space |
| Rock | Heavy letters, one block, bent as a whole, solid shadow |
| Funk, disco | Round letters, parallel lines, letters that share a rhythm, warm colours |
| Pop | Fat and round, bounce, few colours, a shine |
| Hip-hop | Letters lie over each other, slant, heavy shadow; script with a tail |
| Jazz | Uneven base line, few shapes, much paper, one colour block |
| Indie | Quiet type, one drawn thing, a lot of air |

**What looks cheap:** an unchanged font; spikes with no foot; the same thorn repeated; gaps of
different size between letters; stretched letters with thick and thin parts mixed up; effects such as
glow or metal colour; an emblem that has nothing to do with the name; "of" as large as the nouns.

## How it follows from the name

- **Length and words:** short words share a line, "of" and "with" shrink. 2,000 generated names have a
  median of 13 letters; 10 % have more than 22, and those need two or three lines.
- **Symmetry:** partners get the same width; one line if two words are about equally long.
- **Letters:** stems grow, bowls don't. Mark which letters can carry what.
- **Words:** 37 emblems cover **56 %** of the 1,269 names that are not invented words. For the rest a
  quiet version without an emblem is better than a random one.
- **Tone and idea:** use them only to choose which style is shown first. Never hide a style:
  Breakfast With Foxes in Thorn is one of the best.

## How a visitor steers it

Style, a slider from readable to extreme, "Six more", and a click on the one they like. That was
enough in the trial. The next useful step is "keep this, change that": separate seeds for outline,
growth and colour. No editor: a band that wants one takes the SVG to a drawing program.

## What a band needs

- **SVG** in one colour, black, white and transparent, plus colour where the style has it.
- **PNG**, transparent, 3000 pixels wide. Browsers make it from the SVG; it works in the trial.
- **Small sizes:** at 64 pixels a metal logo is only a texture. The first letter alone in the same
  style works as a profile picture; for a favicon it needs the quiet end of the slider.
- **Print:** a check for the thinnest line at 30 cm is still missing.

## With the shortlist and the themes

- **Shortlist (M11.2):** keep the recipe (name, style, seed, slider, engine version), a few bytes. A new
  engine draws a recipe differently, so the saved file is the safe copy.
- **Themes (M11.4):** a theme may choose the style that is shown first, no more. Styles are named after
  their look, not after a genre. This keeps the decision of M10.8.
- **Same seed, same logo?** Of 200 logos, 197 were the same to the byte in the browser and native; 3
  differed. Probable cause: sine and cosine are not the same code in both. If both sides ever draw,
  the maths must come from one library.

## Models: facts of 2026-12-24

| Model | Price per image | Notes |
|---|---|---|
| Recraft V4.1 Vector / Pro Vector | $0.08 / $0.30 | Real SVG [2] |
| Ideogram, text to SVG | from $0.13 | Images from $0.008 [3] |
| GPT-Image-2.6, 1024×1024 | $0.025 low, $0.053 high, $0.211 max | Pixels. "can still struggle with precise text placement and clarity"; "up to 2 minutes" [4] |
| Gemini Nano Banana 3, 1K | $0.034 | Pixels. No free tier for output [5] |
| FLUX.2 pro / klein 4B, 1 megapixel | $0.03 / $0.014 | Pixels [6] |
| FLUX.2 klein 4B, own machine | none | Apache 2.0, about 13 GB video memory; its card says text "may be inaccurate or subject to distortion" [9] |
| Z-Image-Turbo, own machine | none | Apache 2.0, 6B parameters, "within 16G VRAM"; claims accurate English and Chinese text [10] |

- **Cost here:** one click on "Six more" with Recraft's vector model is $0.48. A thousand clicks are
  $480. The site has no budget and no accounts, so one script could spend it in a night.
- **Ownership:** Recraft's API terms give the images to the developer who calls the API; the visitor
  gets nothing by them directly [11]. On Recraft's free plan Recraft owns the images [12].
- **Copyright:** the Munich local court found on 13 February 2026 that three logos made by prompt were
  not protected works; it depends on how much human creative influence remains [7]. It is a first
  instance and binds no other court. The US Copyright Office says prompts alone are not enough [8].

## Risks

**Fonts.** The SIL FAQ (1.1-update8, November 2026) says: logos are welcome (1.1), the maker stays
author of the graphic (1.1.1), no credit is needed (1.1.2), and only the font part of a program must
stay under the OFL (1.3) [1]. We ship fonts to the browser, so their licence and copyright lines go
with them. Cutting a font down counts as a change, and then a **reserved name** may not be used (2.6).
Of the twelve fonts here five have one: Abril Fatface, Alfa Slab, Chango, Lilita, Oleo Script. Ship
those whole, or choose others.

**Who owns the logo.** The project should claim nothing and promise nothing. After the Munich ruling a
logo made by one click may not be protected by copyright at all, also when rules drew it. That is my
reading, not legal advice, and the page must say it in plain words.

**Similarity.** Nothing here has seen a real logo, but spiky mirrored words are a shared language and
one may come close to a real one. We can't check that. The page says so, like the trademark note.

**Nazi and far-right signs.** § 86a of the German criminal code also covers signs that are "zum
Verwechseln ähnlich" [13]. The Hessian brochure names the double Sig rune, the single Sig rune, the
SS skull, the equal-armed Celtic cross (punishable with reference to a banned group), and the codes 18,
28, 88 and 14/88; it lists the Wolfsangel and the black sun among signs without criminal relevance in
themselves, but as used by the scene [14].
- In both own letter sets the **S has round or square bowls, never a slanted zigzag.** "Glass Moss" and
  "SS Glass" were drawn in the sharp styles. That is a choice in the letter, not a filter.
- The Z has no bar (Wolfsangel). No emblem is a wheel cross, an eagle or a sun with bent rays.
- **Still open:** a stem with a spike and two spurs can come near the "life" or "death" rune, which the
  brochure also lists; the skull must stay far from the SS one; "&" is only a plus sign in the grid letters, which must not end up in a ring. Needs a test and
  a look at every letter pair (M12.8).

**Other hateful results.** The page draws what is typed. It needs the refused words of ADR-52 and a rule
for number codes.

**Letters.** é, ö, å and ß work (ß becomes SS). Other scripts don't; the page says which letter is
missing. No own style can grow Cyrillic without new letters.

**Accessibility.** A logo is a picture: its text is the name, plus the style. All controls work with the
keyboard. No motion.

**Load.** None on the server if the browser draws. A phone needs a waiting state and must draw outside
the main thread.

**Supply chain.** The engine needs two crates. `i_overlay` is released often, 9.5.0 on the day of this
trial, so I pinned 9.2.1.

## Could not be checked

- Any model's real quality with a band name: no key, no money, no graphics card.
- A real phone, a real print, and a real blind review.
- What drives `i_overlay`'s time; I only made the shapes lighter, which helped about threefold.
- Whether a logo made by rules can be registered as a trademark. That is for a lawyer.

## Sources (all read 2026-12-24)

1. SIL, OFL FAQ 1.1-update8, November 2026: https://openfontlicense.org/ofl-faq/
2. Recraft API prices: https://www.recraft.ai/docs/api-reference/pricing.md
3. Ideogram API prices: https://ideogram.ai/features/api-pricing
4. OpenAI image guide: https://developers.openai.com/api/docs/guides/image-generation
5. Google Gemini prices: https://aistudio.google.com/docs/pricing
6. Black Forest Labs prices: https://bfl.ai/pricing
7. AG München, 13.02.2026, 142 C 9786/25: https://www.gesetze-bayern.de/Content/Document/Y-300-Z-BECKRS-B-2026-N-1513
8. US Copyright Office, AI report part 2, 29 January 2025 (read through a search summary, not the report): https://www.copyright.gov/newsnet/2025/1060.html
9. FLUX.2 klein 4B model card: https://huggingface.co/black-forest-labs/FLUX.2-klein-4B
10. Z-Image-Turbo model card: https://huggingface.co/Tongyi-MAI/Z-Image-Turbo
11. Recraft Developer Terms, 20 October 2026, sections 3.5 and 6.2: https://www.recraft.ai/legal/developer-terms
12. Recraft Terms, 21 October 2026, section 7.1: https://www.recraft.ai/terms
13. § 86a StGB: https://www.gesetze-im-internet.de/stgb/__86a.html
14. Landesamt für Verfassungsschutz Hessen, Kennzeichen und Symbole (file of 2024): https://verfassungsschutz.lfv.hessen.de/sites/lfv.hessen.de/files/2022-08/broschuere_kennzeichen_und_symbole_2020.pdf
15. Icon sets, not used: game-icons.net is CC BY and wants a credit, awkward for a logo: https://game-icons.net/faq.html
