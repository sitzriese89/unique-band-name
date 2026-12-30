"""Fetches the open fonts of the logo styles (SIL OFL 1.1) with their licences and writes them to
crates/logo/fonts/, one folder for each.

A font is cut down to the letters the logos draw (SPEC §6.7), without its tables for text. One
whose licence or own copyright line reserves a name may not be changed under that name: it is
written as it was published. A variable font is first set to one weight, which changes it too, so
one with a reserved name can't be taken that way.

They come from the repository of Google Fonts, at a fixed commit, checked against their hashes.
"""

import hashlib
import re
import urllib.parse
import urllib.request
from io import BytesIO
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

OUT = Path(__file__).resolve().parents[2] / "crates/logo/fonts"
SOURCE = (
    "https://raw.githubusercontent.com/google/fonts/"
    "d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/"
)
FONTS = {
    "anton/Anton-Regular.ttf": (
        "a4ba3a92350ebb031da0cb47630ac49eb265082ca1bc0450442f4a83ab947cab"
    ),
    "shrikhand/Shrikhand-Regular.ttf": (
        "8ba32f6d6a96fb8dbc92fc1acfbc4d2123d5348063d89b2c3dd784e7afcb81af"
    ),
    "bevan/Bevan-Regular.ttf": (
        "8d16c0920330f1def84e342ce70626c27fbf179b4294e6391b19301ff5873469"
    ),
    "delagothicone/DelaGothicOne-Regular.ttf": (
        "4ff87a0965f1b0505e5a2c58424bc6ad3cff27e56a82f21c2fc9d6b0e3857ee2"
    ),
    "oleoscript/OleoScript-Bold.ttf": (
        "7e4843c9d74233f00a2815954177e33758c1c42a08d218b11c131cf7d818f1d5"
    ),
    "bagelfatone/BagelFatOne-Regular.ttf": (
        "9286944032c5a9b20ad70940105417beae14013e0b4f5fc292425afdc4330245"
    ),
    "coiny/Coiny-Regular.ttf": (
        "ef02d723a54abe4819bea54ea8b2ecf72d77d258010bb336cd4862a37705eac7"
    ),
    "outfit/Outfit-Medium.ttf": (
        "fc7287273e66929776e2ba54f144fe699080bec29f61bf649d70d871468aeade"
    ),
}

# Written from a variable font: the published file, and the weight it is set to.
VARIABLE = {
    "outfit/Outfit-Medium.ttf": ("outfit/Outfit[wght].ttf", {"wght": 500}),
}

LETTERS = (
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
    "&+-_=.,:;!?'\"’‘“”–—…/\\()#*%$"
    "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ"
    "ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĢģĪīĮįİıĶķĹĺĻļĽľŁłŃńŅņŇňŌōŐőŒœŔŕŖŗŘřŚśŞşŠšȘș"
    "ŢţŤťȚțŪūŮůŰűŲųŸŹźŻżŽžẞ"
)


def fetch(path):
    with urllib.request.urlopen(SOURCE + urllib.parse.quote(path)) as answer:
        return answer.read()


def reserves_a_name(font, licence):
    """The licence's head may name one, or only the font itself; "no Reserved Font Name" is none."""
    head = licence.decode().split("This Font Software")[0]
    own = " ".join(str(n) for n in font["name"].names if n.nameID in (0, 13))
    text = " ".join(f"{head} {own}".split())
    return re.search(r"(?<!\bno )reserved ?font ?name", text, re.IGNORECASE) is not None


def cut(font):
    options = subset.Options()
    options.layout_features = []
    options.hinting = False
    options.notdef_outline = False
    # The names, with the copyright and the licence, stay in the font.
    options.name_IDs = [0, 1, 2, 4, 5, 6, 13, 14]
    options.drop_tables += ["GDEF", "GPOS", "GSUB", "STAT", "gasp", "kern"]
    subsetter = subset.Subsetter(options)
    subsetter.populate(text=LETTERS)
    subsetter.subset(font)
    font.recalcTimestamp = False
    out = BytesIO()
    font.save(out)
    return out.getvalue()


if __name__ == "__main__":
    for path, sha256 in FONTS.items():
        folder, file = path.split("/")
        published, weight = VARIABLE.get(path, (path, None))
        data = fetch(published)
        if hashlib.sha256(data).hexdigest() != sha256:
            raise SystemExit(f"{path} is not the font it was")
        licence = fetch(f"{folder}/OFL.txt")
        font = TTFont(BytesIO(data), recalcTimestamp=False)
        whole = reserves_a_name(font, licence)
        if weight:
            if whole:
                raise SystemExit(f"{path} has a reserved name and can't be set to a weight")
            font = instantiateVariableFont(font, weight, updateFontNames=True)
        written = data if whole else cut(font)
        (OUT / folder).mkdir(parents=True, exist_ok=True)
        (OUT / folder / file).write_bytes(written)
        # Lines end as everywhere in the repository.
        (OUT / folder / "OFL.txt").write_bytes(licence.replace(b"\r\n", b"\n"))
        print(file, len(written), "bytes,", "whole" if whole else "cut down")
