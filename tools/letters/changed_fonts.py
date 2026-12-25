"""Makes the fonts of the themes that are changed open fonts (SIL OFL 1.1), under new names, and
writes them to web/static/themes/fonts/. Their licences are beside them.

- "Bandstand Hand" (Jazz): Petaluma Script, cut down to the letters the site needs, plus accented
  letters, æ, œ, ß and dashes made of its own letters and marks.
- "Deck Display" (Hip-hop): Jersey 25 with a V and v that taper, because its own V reads as U.
- "Black Book Tag" (Hip-hop): Sedgwick Ave Display, cut down to the word "taken?".

Jersey 25 and Sedgwick Ave Display come from web/node_modules (`pnpm --dir web install`).
Petaluma Script is downloaded from its repository, at a fixed commit.
"""

import hashlib
import io
import math
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from shapely.geometry import box
from shapely.ops import unary_union

ROOT = Path(__file__).resolve().parents[2]
PACKAGES = ROOT / "web/node_modules/@fontsource"
OUT = ROOT / "web/static/themes/fonts"

PETALUMA = (
    "https://raw.githubusercontent.com/steinbergmedia/petaluma/"
    "95d295f722128cfc8521c2899366615732896373/redist/otf/PetalumaScript.otf"
)
PETALUMA_SHA256 = "3b4be972cc9f857a7c1019ff49cd07cb083d5cc99058c0fb8563897fc75c32c8"

# The letters of Western and Central European names, and the punctuation around them.
LETTERS = [
    *range(0x20, 0x7F),
    *range(0xA0, 0x180),
    *range(0x218, 0x21C),
    0x1E9E,
    *(0x2013, 0x2014, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E, 0x2022, 0x2026),
]


def rename(font, name):
    """Gives the font its own name; the source's may be reserved."""
    compact = name.replace(" ", "")
    for record in font["name"].names:
        if record.nameID in (1, 3, 4, 6, 16):
            record.string = compact if record.nameID == 6 else name
    if "CFF " in font:
        font["CFF "].cff.fontNames = [compact]
        top = font["CFF "].cff.topDictIndex[0]
        for key in ("FullName", "FamilyName"):
            if hasattr(top, key):
                setattr(top, key, name)


def cut(font, unicodes):
    options = subset.Options()
    options.layout_features = ["kern", "liga", "mark", "mkmk"]
    options.hinting = False
    options.desubroutinize = True
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)


def save(font, file):
    font.flavor = "woff2"
    # The same input gives the same file.
    font.recalcTimestamp = False
    font.save(OUT / file)
    print(file, (OUT / file).stat().st_size, "bytes")


def adder(font):
    """A function that adds a glyph drawn from other glyphs of the CFF font."""
    cff = font["CFF "].cff
    top = cff.topDictIndex[0]
    private = top.Private if hasattr(top, "Private") else top.FDArray[0].Private

    def add(codepoint, parts, advance):
        pen = T2CharStringPen(advance, None)
        for drawing, matrix in parts:
            drawing.replay(TransformPen(pen, matrix))
        string = pen.getCharString(private=private, globalSubrs=cff.GlobalSubrs)
        name = f"own{codepoint:04X}"
        top.charset.append(name)
        top.CharStrings.charStrings[name] = len(top.CharStrings.charStringsIndex)
        top.CharStrings.charStringsIndex.append(string)
        font.setGlyphOrder(top.charset)
        font["hmtx"].metrics[name] = (advance, 0)
        font["maxp"].numGlyphs = len(top.charset)
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[codepoint] = name

    return add


def drawer(font):
    """A function that gives a letter's drawing, its bounds and its advance."""
    cmap = font.getBestCmap()
    glyphs = font.getGlyphSet()

    def draw(letter):
        glyph = glyphs[cmap[ord(letter)]]
        drawing = DecomposingRecordingPen(glyphs)
        glyph.draw(drawing)
        bounds = BoundsPen(glyphs)
        glyph.draw(bounds)
        return drawing, bounds.bounds, glyph.width

    return draw


def joined_letters(font):
    """æ, œ, ß and the long dashes, which the source lacks or draws too small."""
    draw, add = drawer(font), adder(font)
    for letter, first, second, overlap in (
        ("æ", "a", "e", 95),
        ("œ", "o", "e", 75),
        ("Æ", "A", "E", 150),
        ("Œ", "O", "E", 120),
        ("ß", "s", "s", 10),
    ):
        (a, _, wide), (b, _, other) = draw(first), draw(second)
        x = wide - overlap
        add(ord(letter), [(a, (1, 0, 0, 1, 0, 0)), (b, (1, 0, 0, 1, x, 0))], x + other)
    hyphen, _, wide = draw("-")
    for letter, stretch in (("–", 1.5), ("—", 2.4)):
        add(ord(letter), [(hyphen, (stretch, 0, 0, 1, 0, 0))], int(wide * stretch))


# Letters of Central and Eastern Europe that the source lacks: the mark, then pairs of the letter
# and the letter it is made of.
ACCENTED = {
    "caron": "čcČCšsŠSžzŽZěeĚEřrŘRňnŇNĎDŤT",
    "apostrophe": "ďdťt",
    "acute": "śsŚSćcĆCńnŃNźzŹZ",
    "double acute": "őoŐOűuŰU",
    "dot": "żzŻZėeĖEİI",
    "macron": "āaĀAēeĒEīiĪIōoŌOūuŪU",
    "breve": "ăaĂAğgĞG",
    "ring": "ůuŮU",
    "ogonek": "ąaĄAęeĘE",
    "cedilla": "şsŞSșsȘSțtȚT",
    "stroke": "łlŁL",
    "bar": "đdĐD",
}


def accented_letters(font):
    """Composes them from the font's own letters and marks."""
    draw, add = drawer(font), adder(font)

    def fit(mark, x, y, sx, sy):
        drawing, (left, bottom, right, _), _ = draw(mark)
        return drawing, (sx, 0, 0, sy, x - (left + right) / 2 * sx, y - bottom * sy)

    def compose(letter, base, kind):
        drawing, (left, bottom, right, top), advance = draw("ı" if base == "i" else base)
        middle, over, height = (left + right) / 2 + 15, top + 45, top - bottom
        parts = [(drawing, (1, 0, 0, 1, 0, 0))]
        if kind in ("caron", "breve"):
            hat, (l, _, r, t), _ = draw("^")
            flat = 0.75 if kind == "caron" else 0.6
            x = middle - (l + r) / 2 * 0.8
            parts.append((hat, (0.8, 0, 0, -0.8 * flat, x, over + t * 0.8 * flat)))
        elif kind == "acute":
            parts.append(fit("´", middle + 20, over, 0.8, 0.8))
        elif kind == "double acute":
            parts += [fit("´", middle + x + 15, over, 0.62, 0.85) for x in (-75, 85)]
        elif kind == "dot":
            parts.append(fit(".", middle, over, 0.85, 0.85))
        elif kind == "macron":
            parts.append(fit("-", middle, over + 15, 0.8, 0.62))
        elif kind == "ring":
            parts.append(fit("o", middle, over - 10, 0.42, 0.38))
        elif kind == "ogonek":
            tail, (l, _, _, t), _ = draw("¸")
            parts.append((tail, (-0.75, 0, 0, 0.75, right - 20 + l * 0.75, bottom + 45 - t * 0.75)))
        elif kind == "cedilla":
            tail, (l, _, r, t), _ = draw("¸")
            x = middle - (l + r) / 2 * 0.8
            parts.append((tail, (0.8, 0, 0, 0.8, x, bottom + 30 - t * 0.8)))
        elif kind == "stroke":
            line, (l, b, r, t), _ = draw("-")
            x = (left + right) / 2 if base == "l" else left + (right - left) * 0.27
            cos, sin = math.cos(0.5) * 0.8, math.sin(0.5) * 0.8
            mx, my = (l + r) / 2, (b + t) / 2
            shift = (x - (mx * cos - my * sin * 0.8), bottom + height * 0.5 - (mx * sin + my * cos * 0.8))
            parts.append((line, (cos, sin, -sin * 0.8, cos * 0.8, *shift)))
        elif kind == "bar":
            line, (l, b, r, _), _ = draw("-")
            x = right - 40 if base == "d" else left + 60
            y = bottom + height * (0.78 if base == "d" else 0.45)
            parts.append((line, (0.7, 0, 0, 0.62, x - (l + r) / 2 * 0.7, y - b * 0.62)))
        elif kind == "apostrophe":
            comma, (l, _, _, t), _ = draw(",")
            parts.append((comma, (0.8, 0, 0, 0.8, right + 5 - l * 0.8, top - t * 0.8)))
            advance += 110
        add(ord(letter), parts, advance)

    have = font.getBestCmap()
    for kind, pairs in ACCENTED.items():
        for letter, base in zip(pairs[::2], pairs[1::2]):
            if ord(letter) not in have:
                compose(letter, base, kind)


def bandstand():
    data = urllib.request.urlopen(PETALUMA).read()
    if hashlib.sha256(data).hexdigest() != PETALUMA_SHA256:
        raise SystemExit("PetalumaScript.otf is not the expected file")
    font = TTFont(io.BytesIO(data))
    cut(font, LETTERS)
    rename(font, "Bandstand Hand")
    accented_letters(font)
    joined_letters(font)
    save(font, "bandstand-hand.woff2")


def tapered_v(font):
    """Jersey 25's letters are built from squares; so are the two new ones."""
    cmap = font.getBestCmap()
    for letter, height, width in (("V", 750, 600), ("v", 570, 570)):
        if ord(letter) not in cmap:
            continue
        squares = []
        for y in range(0, height, 30):
            share = max(0, min(1, (y - 30) / (height - 120)))
            x = round((30 + (1 - share) * (width / 2 - 30 - 75)) / 30) * 30
            squares += [box(x, y, x + 150, y + 30), box(width - x - 150, y, width - x, y + 30)]
        shape = unary_union(squares).simplify(0)
        pen = TTGlyphPen(None)
        for part in [shape] if shape.geom_type == "Polygon" else shape.geoms:
            for ring in [part.exterior, *part.interiors]:
                points = [(round(x), round(y)) for x, y in ring.coords[:-1]]
                area = sum(
                    a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])
                )
                if (area > 0) == (ring is part.exterior):
                    points.reverse()
                pen.moveTo(points[0])
                for point in points[1:]:
                    pen.lineTo(point)
                pen.closePath()
        name = cmap[ord(letter)]
        glyph = pen.glyph()
        font["glyf"][name] = glyph
        glyph.recalcBounds(font["glyf"])
        font["hmtx"][name] = (width, glyph.xMin)


def deck():
    for part, file in (("latin", "deck-display.woff2"), ("latin-ext", "deck-display-ext.woff2")):
        font = TTFont(PACKAGES / f"jersey-25/files/jersey-25-{part}-400-normal.woff2")
        tapered_v(font)
        for table in ("fpgm", "prep", "cvt ", "gasp"):
            if table in font:
                del font[table]
        rename(font, "Deck Display")
        save(font, file)


def tag():
    source = "sedgwick-ave-display/files/sedgwick-ave-display-latin-400-normal.woff2"
    font = TTFont(PACKAGES / source)
    cut(font, [ord(letter) for letter in "taken?"])
    rename(font, "Black Book Tag")
    save(font, "black-book-tag.woff2")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    bandstand()
    deck()
    tag()
