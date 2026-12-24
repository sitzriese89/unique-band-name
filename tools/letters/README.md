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
