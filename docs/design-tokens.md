# Design tokens

The look of the site (SPEC §9): a bold music poster. Dark background, big condensed display type,
and strong traffic-light colours for the verdict. The tokens are defined once, in the `@theme`
block of [`web/src/app.css`](../web/src/app.css); Tailwind turns them into utilities
(`bg-ink`, `text-paper`, `font-display`, `text-display`, `bg-verdict-green`, …). Pages use these
tokens, not raw colours or Tailwind's default palette.

## Fonts

Both are self-hosted from npm packages (no requests to a font CDN) and licensed under the
SIL Open Font License 1.1. They are imported in `web/src/routes/+layout.svelte`.

| Token | Family | Package | Use |
|---|---|---|---|
| `font-display` | Anton | `@fontsource/anton` | Headings, the site name, buttons, verdict badges. Always uppercase. |
| `font-sans` | Inter (variable) | `@fontsource-variable/inter` | Body text, the name input. The default font. |

## Type scale

Tailwind's default scale (`text-sm` … `text-9xl`) plus three fluid sizes for poster type:

| Token | Size | Line height | Use |
|---|---|---|---|
| `text-display` | `clamp(3.5rem, 14vw, 9rem)` | 0.9 | The page headline. |
| `text-headline` | `clamp(2rem, 7vw, 4rem)` | 1 | Section headlines, the verdict on the result page. |
| `text-input` | `clamp(1.75rem, 6vw, 3rem)` | 1.1 | The name input and its button. |

## Colours

| Token | Value | Use |
|---|---|---|
| `ink` | `#0c0b10` | Page background; text on light fills (buttons, badges). |
| `surface` | `#1a1822` | Cards, inputs. |
| `line` | `#3a3646` | Decorative dividers only (header, footer). |
| `line-strong` | `#7a7488` | Borders of controls. |
| `paper` | `#f6f1e7` | Body text. |
| `muted` | `#a9a3b5` | Secondary text. |
| `faint` | `#8a8496` | Tertiary and inactive text, placeholders. |
| `accent` | `#ff4f9a` | Links, focus ring, the primary button. |
| `verdict-green` | `#3ddc84` | Verdict "Likely free". |
| `verdict-amber` | `#ffb020` | Verdict "Used by small acts". |
| `verdict-red` | `#ff5b4f` | Verdict "Taken by a known band"; error messages. |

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

The badge is the verdict colour filled, with `ink` text and icon on it.

## Contrast (WCAG AA)

Ratios by the WCAG 2.x relative-luminance formula. AA needs 4.5:1 for body text, 3:1 for large
text (24px, or 19px bold) and for borders of controls (1.4.11). Every pair in use passes AA for
body text; the display pairs pass AAA (7:1) except where marked.

| Foreground | Background | Ratio | Passes |
|---|---|---|---|
| `paper` | `ink` | 17.42 | AAA |
| `paper` | `surface` | 15.58 | AAA |
| `muted` | `ink` | 8.02 | AAA |
| `muted` | `surface` | 7.17 | AAA |
| `faint` | `ink` | 5.44 | AA |
| `faint` (placeholder) | `surface` | 4.86 | AA |
| `accent` | `ink` | 6.38 | AA |
| `ink` | `accent` (button) | 6.38 | AA |
| `verdict-green` | `ink` | 10.99 | AAA |
| `verdict-amber` | `ink` | 10.72 | AAA |
| `verdict-red` | `ink` | 6.41 | AA |
| `ink` | `verdict-green` (badge) | 10.99 | AAA |
| `ink` | `verdict-amber` (badge) | 10.72 | AAA |
| `ink` | `verdict-red` (badge) | 6.41 | AA |
| `line-strong` (control border) | `ink` | 4.37 | AA non-text (3:1) |
| `line-strong` (control border) | `surface` | 3.91 | AA non-text (3:1) |
| `accent` (focus ring) | `ink` | 6.38 | AA non-text (3:1) |

`line` (`#3a3646`, 1.68:1 on `ink`) is decorative only and must not be the only boundary of a
control. Text on `paper` (the button hover) is `ink`: 17.42.

When you add a colour, add its pairs here.
