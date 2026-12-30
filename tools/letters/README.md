# Own letters

`tour_dagger.py` draws **Tour Dagger**, the display font of the theme Metal, and writes
`web/static/themes/fonts/tour-dagger.woff2`, which is committed. The letters are made for this
project from hand-placed strokes; no other font went into them. Script and font have the
project's licence (MIT OR Apache-2.0).

The build of the site doesn't run it. After changing a letter, with Python 3.11 or newer:

```bash
python3 -m venv /tmp/letters
/tmp/letters/bin/pip install -r tools/letters/requirements.txt
/tmp/letters/bin/python tools/letters/tour_dagger.py        # or give another output path
```

Commit the script and the new WOFF2 together, then look at names with é, ö, ø, ß, ł, č and an
apostrophe. The font has capitals and small capitals (ß is drawn as SS); a letter it doesn't
have falls back to the text font.

## Changed fonts

`changed_fonts.py` makes **Bandstand Hand** (Jazz), **Deck Display** and **Black Book Tag**
(Hip-hop) from open fonts (SIL OFL 1.1) and writes them to `web/static/themes/fonts/`, where
their licences are too. A changed font never keeps a reserved name. It takes Jersey 25 and
Sedgwick Ave Display from `web/node_modules` and downloads Petaluma Script from its repository,
at a fixed commit and checked against its hash.

```bash
pnpm --dir web install
/tmp/letters/bin/python tools/letters/changed_fonts.py
```

The files of a theme keep their names, so a changed font needs a new one to get past a
browser's cache (ADR-57).

## Fonts shipped whole

`theme_fonts.py` fetches the fonts of the themes that have a reserved name, so they are shipped as
they were published (ADR-59): **Righteous** (Pop). It writes them with their licences to
`web/static/themes/fonts/`, from the commit and with the hash check of the logo fonts.

```bash
/tmp/letters/bin/python tools/letters/theme_fonts.py
```

## Fonts of the logos

`logo_fonts.py` fetches the open fonts that some logo styles are drawn with (ADR-59) and writes them
with their licences to `crates/logo/fonts/`. They come from the repository of Google Fonts, at a fixed
commit and checked against their hashes. It cuts each down to the letters a logo can have; one with a
reserved name is written as it was published. A variable font is first set to one weight (Outfit at
500), which is refused for a font with a reserved name.

```bash
/tmp/letters/bin/python tools/letters/logo_fonts.py
```
