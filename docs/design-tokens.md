# Design tokens

The look of the site (SPEC §9). The tokens are defined once, in the `@theme` block of
[`web/src/app.css`](../web/src/app.css); Tailwind turns them into utilities (`bg-ink`,
`text-paper`, `font-display`, `text-display`, `bg-verdict-green`, …). Pages use these tokens and
the parts below, not raw colours or Tailwind's default palette.

A token names a role, not a colour. The values in `app.css` are the look **Classic**, the default;
a theme gives them other values (ADR-57, [how to add one](../CONTRIBUTING.md#adding-a-theme)).

## The looks

| Look | `data-theme` | Scheme | Display, names | Text | Downloaded for Western European names |
|---|---|---|---|---|---|
| Classic: a bold music poster, dark, big condensed type | none | dark | Anton | Inter | fonts 67 KB |
| Metal, "Tour Shirt": washed black, bone, the verdicts as the only colour, lists like tour dates | `metal` | dark | Tour Dagger (own, [tools/letters](../tools/letters/README.md)) | Archivo Narrow | fonts 35 KB, stylesheet 11 KB |
| Rock, "Camper": the side of an old camper van in surf green, a belt line, boxes as rounded windows, surfboards and a sun | `rock` | light | Shrikhand | Besley | fonts 51 KB, stylesheet 28 KB |
| Pop, "Dance Floor": purple, a lit floor, a mirror ball, box borders in changing colours | `pop` | dark | Righteous (whole, as published) | Outfit | fonts 74 KB, stylesheet 21 KB |
| Jazz, "Lead Sheet": cream paper, a lead sheet hand, real notation, lists as numbered bars | `jazz` | light | Bandstand Hand (changed, [tools/letters](../tools/letters/README.md)) | STIX Two Text | fonts 63 KB, stylesheet 39 KB |
| Hip-hop, "Boombox": a silver front with speakers and a radio dial, black plates, names on lit displays | `hiphop` | light | Chakra Petch; names in Deck Display (changed) | B612 | fonts 63 KB, stylesheet 24 KB |

Stylesheet sizes are before compression (4 to 10 KB as sent with gzip).

## Parts

Each is one class in `app.css`; a theme reaches it by that class. Utilities on an element (size,
spacing) win over it.

| Class | Part |
|---|---|
| `ui-title`, `ui-title-mark` | The page heading; the marked words of the start page. |
| `ui-heading` | Section headings. |
| `ui-site`, `ui-nav` | The site name and the links of the header. |
| `ui-name`, `ui-name-big` | A generated or checked name: in a list, or large on its own. |
| `ui-button-main`, `ui-button`, `ui-button-small` | The main button, a plain one, a small one. |
| `ui-display` | Other text set like a heading (and, with `ui-button-small`, a small button set so). |
| `ui-choice` | One of a row of choices (the length). |
| `ui-field`, `ui-field-entry`, `ui-field-small`, `ui-picker` | A field; one for typing a name; the field in a box; the box of the idea picker. |
| `ui-label` | The label of a field. |
| `ui-box`, `ui-box-thin`, `ui-entry` | A card with content; with a thin edge; a name of a list. |
| `ui-note` | A note or panel without a fill. |
| `ui-tag` | Small tags and the shortlist count. |
| `ui-badge`, `-sm`, `-md`, `-lg`, `-none` | The verdict badge in three sizes; "Couldn't be checked". |
| `ui-link` | A link, or a button that looks like one. |
| `ui-more` | The "More info" link of a name in a list. |
| `ui-page`, `ui-header`, `ui-footer` | The page and its header and footer, for ornament. |

## Fonts

All are self-hosted (no requests to a font CDN). Classic's two come from npm packages under the
SIL Open Font License 1.1, imported in `web/src/routes/+layout.svelte`; a theme's come with its
stylesheet. The page `/licences` lists them all, with the fonts of the logos. A font with a reserved
name is shipped as it was published or not at all (ADR-59): Righteous is one TTF with all its
letters. `web/src/lib/fontNames.test.ts` checks this.

| Token | Role | Classic | Metal | Rock | Pop | Jazz | Hip-hop |
|---|---|---|---|---|---|---|---|
| `font-display` | Headings, the site name, buttons. | Anton | Tour Dagger | Shrikhand | Righteous | Bandstand Hand | Chakra Petch |
| `font-name` | A shown name. | as `display` | Tour Dagger, larger | Shrikhand | as `display` | Bandstand Hand, larger | Deck Display |
| `font-badge` | Verdict badges. | as `display` | Archivo Narrow, bold | Besley, bold (the large one Shrikhand) | as `display` | as `display` | Chakra Petch |
| `font-label` | Labels, choices, small buttons, tags, the header links. | as `sans` | as `sans` | as `sans` | as `sans` | as `sans` | Chakra Petch |
| `font-sans` | Body text, the name input. The default. | Inter (variable) | Archivo Narrow (variable) | Besley (variable) | Outfit (variable) | STIX Two Text | B612 |

Hip-hop's marked words of the start page are in Black Book Tag (changed). B612 has no letters
beyond Western European ones; in body text they come from Verdana or the system's sans. Jazz, as
Metal, draws ß as two letters "s" in its display hand.

A font's size by role is not a token: a theme sets `size-adjust` in its `@font-face` to make up
for narrow or wide letters, which leaves line heights and layout alone.

| Token | Sets |
|---|---|
| `--display-case`, `--display-weight`, `--display-tracking` | Case, weight and letter spacing of headings and buttons. |
| `--name-case`, `--name-weight`, `--name-tracking` | The same for shown names. |
| `--badge-case`, `--badge-weight`, `--badge-tracking` | The same for verdict badges. |

## Type scale

Tailwind's default scale (`text-sm` … `text-9xl`) plus three fluid sizes for poster type:

| Token | Size | Line height (Classic, Metal) | Use |
|---|---|---|---|
| `text-display` | `clamp(3.5rem, 14vw, 9rem)` | 0.9, 1 | The page headline. |
| `text-headline` | `clamp(2rem, 7vw, 4rem)` | 1, 1.08 | Section headlines, a long name. |
| `text-input` | `clamp(1.75rem, 6vw, 3rem)` | 1.1, 1.1 | The name input and its button. |

The themes set their own line heights. Rock and Hip-hop, with wide letters, also set a smaller
`text-display` for phones.

## Corners, edges, background

| Token | Sets | Classic | Metal |
|---|---|---|---|
| `--radius-control` | Corners of buttons, choices and fields. | 0.25rem | 0 |
| `--radius-box` | Corners of boxes and notes. | 0.25rem | 0 |
| `--radius-badge` | Corners of verdict badges. | 0.25rem | 0 |
| `--radius-small` | Corners of small buttons, fields and tags. | 0.25rem | 0 |
| `--badge-border` | The outline of a verdict badge. | none | none |
| `--box-border`, `--box-border-thin` | Border widths of a box (one to four values). | 2px, 1px | a rule above |
| `--note-border` | Border widths of a note. | 2px | rules above and below |
| `--box-shadow` | The shadow of a box. | none | none |
| `--page-image` | A background image of the page. | none | a woven texture |

Rock rounds everything (16px, 20px, full badges and small buttons) and gives boxes a window frame.
Pop rounds to 12px and 14px with 3px borders. Jazz draws uneven corners and boxes as bars, a line
on each side. Hip-hop has 6px keys and 8px plates, on a brushed-metal page.

A theme may have colours of its own, `--theme-…`. A fill `--theme-x` with text on it has the
token `--theme-on-x`, and the test checks the pair: Pop's tiles (`tile`), Hip-hop's lit display
(`lcd`).

## Colours

| Token | Use | Classic | Metal | Rock | Pop | Jazz | Hip-hop |
|---|---|---|---|---|---|---|---|
| `ink` | Page background; the field in a box. | `#0c0b10` | `#1b1a1a` | `#80c9bc` | `#531dc8` | `#faf6e9` | `#c9ced3` |
| `surface` | Inputs and choices. | `#1a1822` | `#252322` | `#fffdf7` | `#390d99` | `#fffdf5` | `#eef1f3` |
| `line` | Decorative dividers only (header, footer). | `#3a3646` | `#4a4642` | `#10243f` | `#8a5cf0` | `#1a1a22` | `#15181c` |
| `line-strong` | Borders of controls. | `#7a7488` | `#8d8679` | `#3b4f6b` | `#c2a6ff` | `#4b4a55` | `#4a525a` |
| `paper` | Body text. | `#f6f1e7` | `#ece6d7` | `#10243f` | `#ffffff` | `#1a1a22` | `#15181c` |
| `muted` | Secondary text. | `#a9a3b5` | `#b9b2a2` | `#21344c` | `#e8dcff` | `#4a4954` | `#333a41` |
| `faint` | Tertiary and inactive text, placeholders. | `#8a8496` | `#a19a8b` | `#2f4259` | `#ddceff` | `#63616c` | `#3f474f` |
| `accent` | Links, marks, the waiting dots, a checkbox. | `#ff4f9a` | `#ece6d7` | `#0a3d91` | `#8cecff` | `#2149b8` | `#0c3a9c` |
| `focus` | The focus ring and the border of the field in use. | as `accent` | `#ece6d7` | `#0a3d91` | `#8cecff` | `#2149b8` | `#0c3a9c` |
| `link-hover` | A link under the pointer. | as `paper` | `#1b1a1a` | `#10243f` | `#ffffff` | `#1a1a22` | `#15181c` |
| `link-hover-fill` | The fill behind it. | `transparent` | `#ece6d7` | `transparent` | `transparent` | `transparent` | `transparent` |
| `button` | The fill of the main button. | as `accent` | `#ece6d7` | `#10243f` | `#ffe23d` | `#1a1a22` | `#1c2025` |
| `on-button` | The text on it. | as `ink` | `#1b1a1a` | `#fffaf0` | `#1d0457` | `#faf6e9` | `#ffffff` |
| `button-hover` | The main button under the pointer. | as `paper` | `#1b1a1a` | `#ffd23f` | `#ffffff` | `#2149b8` | `#0c3a9c` |
| `on-button-hover` | The text on it then. | as `ink` | `#fffdf6` | `#10243f` | `#1d0457` | `#ffffff` | `#ffffff` |
| `hover-fill` | The fill of a plain button under the pointer. | `transparent` | `#ece6d7` | `#ffd23f` | `transparent` | `transparent` | `#eef1f3` |
| `hover-line` | Its border then. | as `accent` | `#ece6d7` | `#10243f` | `#8cecff` | `#2149b8` | `#0c3a9c` |
| `on-hover` | Its text then. | as `accent` | `#1b1a1a` | `#10243f` | `#8cecff` | `#2149b8` | `#0c3a9c` |
| `chosen` | The fill of the chosen choice. | as `surface` | `#ece6d7` | `#10243f` | `#ff8be0` | `#1a1a22` | `#7fdcff` |
| `on-chosen` | The text on it. | as `accent` | `#1b1a1a` | `#ffd23f` | `#1d0457` | `#faf6e9` | `#06202e` |
| `chosen-line` | Its border. | as `accent` | `#ece6d7` | `#10243f` | `#ffffff` | `#1a1a22` | `#15181c` |
| `choice-focus` | The focus ring around a choice. | `currentColor` | `#ece6d7` | `#0a3d91` | `#ffffff` | `#2149b8` | `#0c3a9c` |
| `box` | The fill of a box. | as `surface` | `transparent` | `#fffdf7` | `#390d99` | `transparent` | `#202429` |
| `box-line` | The border of a box and a note. | as `line-strong` | `#ece6d7` | `#10243f` | `#ff6ad5` | `#1a1a22` | `#0c0e11` |
| `field-invalid` | The border of a refused field. | as `line-strong` | `#ff6759` | `#8b0f07` | `#ffa79c` | `#bb1c12` | `#9d140b` |
| `verdict-green` | Verdict "Likely free". | `#3ddc84` | `#46cf7b` | `#57c43f` | `#3fe28a` | `#58cf83` | `#46d483` |
| `verdict-amber` | Verdict "Used by small acts". | `#ffb020` | `#ffb224` | `#ffb629` | `#ffb01f` | `#ffb53d` | `#ffb52e` |
| `verdict-red` | Verdict "Taken by a known band". | `#ff5b4f` | `#ff4b3e` | `#ff5a48` | `#ff6e5e` | `#ff7564` | `#ff6655` |
| `verdict-red-text` | Red as text or line: error messages, the deciding match. | as `verdict-red` | `#ff6759` | `#8b0f07` | `#ffa79c` | `#bb1c12` | `#9d140b` |
| `on-verdict` | Text and icon on a verdict fill. | as `ink` | `#141212` | `#10182c` | `#180347` | `#1a1a22` | `#111418` |

A box may be dark on a light page, or the other way round. A theme then sets the colour tokens
again, under `[data-theme='…']` followed by one of these, and nowhere else; the test checks each
set. (A rule may set `--color-box-line` alone anywhere: a border carries no text.)

| Part | Checked there |
|---|---|
| `:is(.ui-box, .ui-note)` | Every pair. |
| `:is(.ui-box, .ui-note) .ui-field` | The field's text, placeholder, focus and refused border. |
| `:is(.ui-box, .ui-note) .ui-button` | The button's text, also under the pointer. |
| `:is(.ui-header, .ui-footer)` | Their text, links, the theme switcher and the focus ring. |

A token that points at another (`--color-focus: var(--color-accent)`) is computed where it is
declared, so a part sets each of the two.

## Verdicts

A verdict is never shown by colour alone: it always has its words and an icon, and each level's
icon has its own shape, so it reads without colour too. Use the `VerdictBadge` component
(`web/src/lib/VerdictBadge.svelte`; labels and icons in `web/src/lib/verdict.ts`):

```svelte
<VerdictBadge level="red" />            <!-- level: 'green' | 'amber' | 'red' -->
<VerdictBadge level="green" size="lg" /> <!-- size: 'sm' | 'md' (default) | 'lg' -->
```

| Level | Colour | Icon | Words |
|---|---|---|---|
| `green` | `verdict-green` | check in a circle | Likely free |
| `amber` | `verdict-amber` | exclamation in a triangle | Used by small acts |
| `red` | `verdict-red` | cross in an octagon | Taken by a known band |

The badge is the verdict colour filled, with `on-verdict` text and icon on it. Red as text or as
a line, without a fill (error messages, the match that decides), is `verdict-red-text`.

## Contrast (WCAG AA)

Ratios by the WCAG 2.x relative-luminance formula. AA needs 4.5:1 for body text, 3:1 for large
text (24px, or 19px bold) and for borders of controls and the focus ring (1.4.11).
`web/src/lib/themes.test.ts` reads every look's tokens and checks every pair in use, outside and
inside boxes. `box` is `ink` where a box has no fill.

| Foreground | Background | Classic | Metal | Rock | Pop | Jazz | Hip-hop |
|---|---|---|---|---|---|---|---|
| `paper` | `ink` | 17.42 | 13.95 | 8.17 | 8.83 | 15.99 | 11.24 |
| `paper` | `surface` | 15.58 | 12.57 | 15.34 | 12.41 | 16.97 | 15.70 |
| `muted` | `ink` | 8.02 | 8.23 | 6.62 | 6.78 | 8.19 | 7.27 |
| `muted` | `box` | 7.17 | 8.23 | 12.44 | 9.53 | 8.19 | 9.43 |
| `faint` | `ink` | 5.44 | 6.21 | 5.38 | 6.03 | 5.62 | 5.95 |
| `faint` | `surface` | 4.86 | 5.60 | 10.10 | 8.48 | 5.96 | 8.32 |
| `accent` | `ink` | 6.38 | 13.95 | 5.26 | 6.54 | 7.17 | 6.31 |
| `accent` | `box` | 5.71 | 13.95 | 9.88 | 9.20 | 7.17 | 11.08 |
| `verdict-red-text` | `ink` | 6.41 | 6.07 | 5.07 | 4.74 | 5.91 | 5.22 |
| `link-hover` | `link-hover-fill` | 17.42 | 13.95 | 8.17 | 8.83 | 15.99 | 11.24 |
| `on-button` | `button` | 6.38 | 13.95 | 14.99 | 13.42 | 15.99 | 16.37 |
| `on-button-hover` | `button-hover` | 17.42 | 17.06 | 10.80 | 17.40 | 7.75 | 10.00 |
| `on-hover` | `hover-fill` | 6.38 | 13.95 | 10.80 | 6.54 | 7.17 | 8.81 |
| `on-chosen` | `chosen` | 5.71 | 13.95 | 10.80 | 8.30 | 15.99 | 10.83 |
| `on-verdict` | `verdict-green` | 10.99 | 9.31 | 7.88 | 10.90 | 8.78 | 9.68 |
| `on-verdict` | `verdict-amber` | 10.72 | 10.35 | 10.07 | 10.05 | 9.82 | 10.47 |
| `on-verdict` | `verdict-red` | 6.41 | 5.62 | 5.73 | 6.69 | 6.57 | 6.41 |
| `line-strong` | `ink` | 4.37 | 4.81 | 4.37 | 4.29 | 8.06 | 5.01 |
| `line-strong` | `surface` | 3.91 | 4.34 | 8.20 | 6.03 | 8.56 | 7.00 |
| `focus` | `ink` | 6.38 | 13.95 | 5.26 | 6.54 | 7.17 | 6.31 |
| `focus` | `surface` | 5.71 | 12.57 | 9.88 | 9.20 | 7.61 | 8.81 |
| `chosen-line` | `ink` | 6.38 | 13.95 | 8.17 | 8.83 | 15.99 | 11.24 |
| `hover-line` | `ink` | 6.38 | 13.95 | 8.17 | 6.54 | 7.17 | 6.31 |

`line` is decorative only and must not be the only boundary of a control. Disabled controls are
dimmed and are not covered (1.4.3 excepts them). The lowest ratio of the drawn pages, measured
with the background images behind the text, is 4.86 for text in Classic and 5.60 in Metal.

The colours set again inside the boxes, on the box:

| Foreground | Rock | Pop | Jazz | Hip-hop |
|---|---|---|---|---|
| `paper` | 15.34 | 12.41 | 15.99 | 14.25 |
| `muted` | 12.44 | 9.53 | 8.19 | 9.43 |
| `faint` | 10.10 | 8.48 | 5.62 | 8.39 |
| `accent` | 9.88 | 9.20 | 7.17 | 11.08 |
| `verdict-red-text` | 9.52 | 6.66 | 5.91 | 7.31 |

The lowest ratios of the drawn pages, at 1280 and 390 px:

| | Rock | Pop | Jazz | Hip-hop |
|---|---|---|---|---|
| Text (4.5 needed) | 5.07 | 4.74 | 5.62 | 4.85 |
| Large text, icons, control borders (3 needed) | 5.07 | 4.29 | 5.91 | 3.82 |
| Keyboard focus ring (3 needed) | 5.26 | 6.54 | 7.17 | 3.68 |

The verdict colours stay green, amber and red in every look and apart from the accent; the test
checks both. When you add a colour, add its pairs to the test and here.
