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
| `ui-page`, `ui-header`, `ui-footer` | The page and its header and footer, for ornament. |

## Fonts

All are self-hosted (no requests to a font CDN). Classic's two come from npm packages under the
SIL Open Font License 1.1, imported in `web/src/routes/+layout.svelte`; a theme's come with its
stylesheet.

| Token | Role | Classic | Metal |
|---|---|---|---|
| `font-display` | Headings, the site name, buttons. | Anton | Tour Dagger |
| `font-name` | A shown name. | as `display` | Tour Dagger, larger |
| `font-badge` | Verdict badges. | as `display` | Archivo Narrow, bold |
| `font-label` | Labels, choices, small buttons, tags, the header links. | as `sans` | as `sans` |
| `font-sans` | Body text, the name input. The default. | Inter (variable) | Archivo Narrow (variable) |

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

## Colours

| Token | Use | Classic | Metal |
|---|---|---|---|
| `ink` | Page background; the field in a box. | `#0c0b10` | `#1b1a1a` |
| `surface` | Inputs and choices. | `#1a1822` | `#252322` |
| `line` | Decorative dividers only (header, footer). | `#3a3646` | `#4a4642` |
| `line-strong` | Borders of controls. | `#7a7488` | `#8d8679` |
| `paper` | Body text. | `#f6f1e7` | `#ece6d7` |
| `muted` | Secondary text. | `#a9a3b5` | `#b9b2a2` |
| `faint` | Tertiary and inactive text, placeholders. | `#8a8496` | `#a19a8b` |
| `accent` | Links, marks, the waiting dots, a checkbox. | `#ff4f9a` | `#ece6d7` |
| `focus` | The focus ring and the border of the field in use. | as `accent` | `#ece6d7` |
| `link-hover` | A link under the pointer. | as `paper` | `#1b1a1a` |
| `link-hover-fill` | The fill behind it. | `transparent` | `#ece6d7` |
| `button` | The fill of the main button. | as `accent` | `#ece6d7` |
| `on-button` | The text on it. | as `ink` | `#1b1a1a` |
| `button-hover` | The main button under the pointer. | as `paper` | `#1b1a1a` |
| `on-button-hover` | The text on it then. | as `ink` | `#fffdf6` |
| `hover-fill` | The fill of a plain button under the pointer. | `transparent` | `#ece6d7` |
| `hover-line` | Its border then. | as `accent` | `#ece6d7` |
| `on-hover` | Its text then. | as `accent` | `#1b1a1a` |
| `chosen` | The fill of the chosen choice. | as `surface` | `#ece6d7` |
| `on-chosen` | The text on it. | as `accent` | `#1b1a1a` |
| `chosen-line` | Its border. | as `accent` | `#ece6d7` |
| `choice-focus` | The focus ring around a choice. | `currentColor` | `#ece6d7` |
| `box` | The fill of a box. | as `surface` | `transparent` |
| `box-line` | The border of a box and a note. | as `line-strong` | `#ece6d7` |
| `field-invalid` | The border of a refused field. | as `line-strong` | `#ff6759` |
| `verdict-green` | Verdict "Likely free". | `#3ddc84` | `#46cf7b` |
| `verdict-amber` | Verdict "Used by small acts". | `#ffb020` | `#ffb224` |
| `verdict-red` | Verdict "Taken by a known band". | `#ff5b4f` | `#ff4b3e` |
| `verdict-red-text` | Red as text or line: error messages, the deciding match. | as `verdict-red` | `#ff6759` |
| `on-verdict` | Text and icon on a verdict fill. | as `ink` | `#141212` |

A box may be dark on a light page, or the other way round. A theme then sets the colour tokens
again in one rule, `[data-theme='…'] :is(.ui-box, .ui-note)`, and both sets are tested.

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

| Foreground | Background | Classic | Metal |
|---|---|---|---|
| `paper` | `ink` | 17.42 | 13.95 |
| `paper` | `surface` | 15.58 | 12.57 |
| `muted` | `ink` | 8.02 | 8.23 |
| `muted` | `box` | 7.17 | 8.23 |
| `faint` | `ink` | 5.44 | 6.21 |
| `faint` | `surface` | 4.86 | 5.60 |
| `accent` | `ink` | 6.38 | 13.95 |
| `accent` | `box` | 5.71 | 13.95 |
| `verdict-red-text` | `ink` | 6.41 | 6.07 |
| `link-hover` | `link-hover-fill` | 17.42 | 13.95 |
| `on-button` | `button` | 6.38 | 13.95 |
| `on-button-hover` | `button-hover` | 17.42 | 17.06 |
| `on-hover` | `hover-fill` | 6.38 | 13.95 |
| `on-chosen` | `chosen` | 5.71 | 13.95 |
| `on-verdict` | `verdict-green` | 10.99 | 9.31 |
| `on-verdict` | `verdict-amber` | 10.72 | 10.35 |
| `on-verdict` | `verdict-red` | 6.41 | 5.62 |
| `line-strong` | `ink` | 4.37 | 4.81 |
| `line-strong` | `surface` | 3.91 | 4.34 |
| `focus` | `ink` | 6.38 | 13.95 |
| `focus` | `surface` | 5.71 | 12.57 |
| `chosen-line` | `ink` | 6.38 | 13.95 |
| `hover-line` | `ink` | 6.38 | 13.95 |

`line` is decorative only and must not be the only boundary of a control. Disabled controls are
dimmed and are not covered (1.4.3 excepts them). The lowest ratio of the drawn pages, measured
with the background images behind the text, is 4.86 for text in Classic and 5.60 in Metal.

The verdict colours stay green, amber and red in every look and apart from the accent; the test
checks both. When you add a colour, add its pairs to the test and here.
