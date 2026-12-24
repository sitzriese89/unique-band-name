"""Draws "Tour Dagger", the display font of the theme Metal, and writes it as WOFF2.

Every letter is a few strokes in a unit box (y down). A stroke is brushed into an outline that
is broad at its start and ends in a point, the outlines are united, and the spacing and the
kerning are taken from the shapes. No other font goes into it. See README.md to run it.

Two rules for new letters: no S that can lean into a jagged one, and no letter that reads as a
rune or another sign (so T never droops, O has no legs and Z no bar through it).
"""

import math
import sys
from pathlib import Path

import pathops
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = Path(__file__).resolve().parents[2] / "web/static/themes/fonts/tour-dagger.woff2"

CAP = 700.0  # height of a capital
WIDE = 460.0  # width of an average capital
WEIGHT = 66.0  # half width of a full stroke
SPIKE = 250.0  # how far a point reaches
SMALL = 0.93  # height of the small capitals, which stand for the small letters
GAP = 38  # the space beside a letter

# ---- points and outlines --------------------------------------------------------------------


def add(a, b):
    return (a[0] + b[0], a[1] + b[1])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def mul(a, k):
    return (a[0] * k, a[1] * k)


def length(a):
    return math.hypot(a[0], a[1])


def norm(a):
    size = max(length(a), 1e-9)
    return (a[0] / size, a[1] / size)


def mix(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def clamp(x, low, high):
    return min(max(x, low), high)


def area(c):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(c, c[1:] + c[:1])) / 2


def solid(c):
    """The contour turned so that its area is positive."""
    return c[::-1] if area(c) < 0 else c


def path_len(p):
    return sum(length(sub(b, a)) for a, b in zip(p, p[1:]))


def tangent(p, i):
    return norm(sub(p[min(i + 1, len(p) - 1)], p[max(i - 1, 0)]))


def resample(p, n):
    """Points at equal distances along a line."""
    d = [0.0]
    for a, b in zip(p, p[1:]):
        d.append(d[-1] + length(sub(b, a)))
    out, j = [], 0
    for i in range(n + 1):
        t = d[-1] * i / n
        while j + 2 < len(p) and d[j + 1] < t:
            j += 1
        out.append(mix(p[j], p[j + 1], clamp((t - d[j]) / max(d[j + 1] - d[j], 1e-9), 0, 1)))
    return out


def smooth(p, k):
    """A smooth line through the points (centripetal Catmull-Rom), `k` samples per piece."""
    n = len(p)
    if n < 3:
        return [mix(p[0], p[n - 1], i / k) for i in range(k + 1)]
    q = [sub(mul(p[0], 2), p[1]), *p, sub(mul(p[n - 1], 2), p[n - 2])]
    out = []
    for i in range(1, n):
        a, b, c, d = q[i - 1 : i + 3]
        t1 = max(math.sqrt(length(sub(b, a))), 1e-4)
        t2 = t1 + max(math.sqrt(length(sub(c, b))), 1e-4)
        t3 = t2 + max(math.sqrt(length(sub(d, c))), 1e-4)
        for j in range(k):
            t = t1 + (t2 - t1) * j / k

            def at(u, v, s, e, t=t):
                return add(mul(u, (e - t) / (e - s)), mul(v, (t - s) / (e - s)))

            a1, a2, a3 = at(a, b, 0, t1), at(b, c, t1, t2), at(c, d, t2, t3)
            out.append(at(at(a1, a2, 0, t2), at(a2, a3, t1, t3), t1, t2))
    out.append(p[n - 1])
    return out


def thin(c, tol):
    """Leaves out the points a line can do without (Douglas-Peucker)."""
    if len(c) < 3:
        return list(c)
    a, b = c[0], c[-1]
    d = sub(b, a)
    size = length(d)
    most, k = 0.0, 0
    for i in range(1, len(c) - 1):
        e = sub(c[i], a)
        h = length(e) if size < 1e-9 else abs((e[0] * d[1] - e[1] * d[0]) / size)
        if h > most:
            most, k = h, i
    if most <= tol:
        return [a, b]
    return thin(c[: k + 1], tol)[:-1] + thin(c[k:], tol)


def brush(line, width):
    """The outline of a stroke whose half width follows `width(t)`, t from 0 to 1."""
    n = int(clamp(int(path_len(line) / 4), 8, 200))
    p = resample(line, n)
    left, right = [], []
    for i in range(n + 1):
        h = max(width(i / n), 0)
        t = tangent(p, i)
        q = (-t[1], t[0])
        left.append(add(p[i], mul(q, h)))
        right.append(sub(p[i], mul(q, h)))
    return solid(thin(left, 0.12) + thin(right[::-1], 0.12))


def circle(c, r):
    n = int(clamp(math.sqrt(r) * 6, 16, 128))
    return [
        (c[0] + r * math.cos(i / n * math.tau), c[1] + r * math.sin(i / n * math.tau))
        for i in range(n)
    ]


def unite(contours):
    """The union of the contours; outer ones and holes turn in opposite directions."""
    path = pathops.Path()
    pen = path.getPen()
    for c in contours:
        pen.moveTo(c[0])
        for point in c[1:]:
            pen.lineTo(point)
        pen.closePath()
    out = []
    for contour in pathops.op(path, pathops.Path(), pathops.PathOp.UNION).contours:
        points = [args[-1] for _, args in contour.segments if args]
        if len(points) > 1 and points[0] == points[-1]:
            points.pop()
        out.append(points)
    return out


def light(c, tol):
    half = len(c) // 2
    first = thin(c[: half + 1], tol)[:-1]
    return first + thin(c[half:] + [c[0]], tol)[:-1]


# ---- the letters ----------------------------------------------------------------------------


def s(weight, a, b, *points):
    """A stroke: weight, whether the first and last point is a free end, and its points."""
    return (weight, a, b, list(points))


BOWL_LEFT = [(0.5, 0.0), (0.2, 0.14), (0.07, 0.5), (0.2, 0.86), (0.5, 1.0)]
BOWL_RIGHT = [(0.5, 0.0), (0.8, 0.14), (0.93, 0.5), (0.8, 0.86), (0.5, 1.0)]
ROUND_O = [s(1.0, 0, 0, *BOWL_LEFT), s(1.0, 0, 0, *BOWL_RIGHT)]

# The strokes of each letter and its width (1 = an average letter).
GLYPHS = {
    "A": (1.05, [s(0.8, -1, 1, (0.53, 0.0), (0.33, 0.45), (0.05, 1.0)), s(1.0, -1, 1, (0.47, 0.0), (0.7, 0.5), (0.95, 1.0)), s(0.4, 0, 0, (0.1, 0.72), (0.5, 0.64), (0.9, 0.72))]),
    "B": (0.95, [s(1.0, -1, 1, (0.16, 0.0), (0.16, 1.0)), s(0.75, 0, 0, (0.0, 0.08), (0.5, 0.01), (0.84, 0.22), (0.6, 0.43), (0.18, 0.49)), s(0.85, 0, 0, (0.2, 0.47), (0.66, 0.5), (0.93, 0.74), (0.62, 0.97), (0.0, 0.94))]),
    "C": (0.95, [s(1.0, 0, 0, (0.95, 0.24), (0.72, 0.02), (0.28, 0.1), (0.08, 0.5), (0.26, 0.9), (0.7, 0.99), (0.98, 0.76)), s(0.35, -1, 0, (0.72, 0.03), (0.78, 0.2))]),
    "D": (1.0, [s(1.0, -1, 1, (0.17, 0.0), (0.17, 1.0)), s(0.9, 0, 0, (0.0, 0.06), (0.5, 0.03), (0.9, 0.3), (0.9, 0.68), (0.52, 0.97), (0.0, 0.95))]),
    "E": (0.88, [s(1.0, -1, 1, (0.2, 0.0), (0.2, 1.0)), s(0.7, 0, 0, (0.02, 0.08), (0.5, 0.09), (0.98, 0.0)), s(0.5, 0, 0, (0.12, 0.5), (0.5, 0.48), (0.86, 0.53)), s(0.75, 0, 0, (0.02, 0.93), (0.5, 0.91), (1.0, 1.0))]),
    "F": (0.85, [s(1.0, -1, 1, (0.22, 0.0), (0.22, 1.0)), s(0.75, 0, 0, (0.0, 0.09), (0.5, 0.1), (1.0, 0.0)), s(0.5, 0, 0, (0.1, 0.5), (0.5, 0.48), (0.88, 0.55))]),
    "G": (1.0, [s(1.0, 0, 0, (0.94, 0.22), (0.7, 0.02), (0.27, 0.1), (0.08, 0.5), (0.26, 0.9), (0.62, 0.99), (0.86, 0.86)), s(0.8, 0, 1, (0.84, 0.48), (0.84, 1.0)), s(0.45, 0, 0, (0.5, 0.58), (0.78, 0.53), (1.02, 0.56))]),
    "H": (1.0, [s(1.0, -1, 1, (0.15, 0.0), (0.15, 1.0)), s(1.0, -1, 1, (0.85, 0.0), (0.85, 1.0)), s(0.55, 0, 0, (0.0, 0.56), (0.5, 0.46), (1.0, 0.56))]),
    "I": (0.5, [s(1.0, -1, 1, (0.5, 0.0), (0.5, 1.0)), s(0.45, 0, 0, (0.0, 0.05), (0.5, 0.11), (1.0, 0.05)), s(0.45, 0, 0, (0.0, 0.95), (0.5, 0.89), (1.0, 0.95))]),
    "J": (0.75, [s(1.0, -1, 0, (0.68, 0.0), (0.72, 0.62), (0.45, 1.0), (0.02, 0.8)), s(0.45, 0, 0, (0.2, 0.06), (0.65, 0.1), (1.0, 0.04))]),
    "K": (1.0, [s(1.0, -1, 1, (0.16, 0.0), (0.16, 1.0)), s(0.75, -1, 0, (0.9, 0.0), (0.58, 0.34), (0.18, 0.56)), s(0.95, 0, 1, (0.36, 0.42), (0.66, 0.72), (0.95, 1.0))]),
    "L": (0.8, [s(1.0, -1, 1, (0.2, 0.0), (0.2, 1.0)), s(0.8, 0, 0, (0.0, 0.93), (0.5, 0.93), (0.86, 0.96), (1.04, 0.8))]),
    "M": (1.35, [s(1.0, -1, 1, (0.11, 0.0), (0.09, 1.0)), s(1.0, -1, 1, (0.89, 0.0), (0.91, 1.0)), s(0.75, 0, 1, (0.1, 0.02), (0.33, 0.38), (0.5, 0.78)), s(0.75, 0, 0, (0.9, 0.02), (0.67, 0.38), (0.5, 0.78))]),
    "N": (1.05, [s(0.8, -1, 1, (0.13, 0.0), (0.13, 1.0)), s(0.8, -1, 1, (0.87, 0.0), (0.87, 1.0)), s(1.0, 0, 0, (0.1, 0.0), (0.5, 0.46), (0.9, 1.0))]),
    "O": (1.02, ROUND_O),
    "P": (0.92, [s(1.0, -1, 1, (0.18, 0.0), (0.18, 1.0)), s(0.85, 0, 0, (0.0, 0.07), (0.54, 0.01), (0.92, 0.27), (0.62, 0.54), (0.16, 0.58))]),
    "Q": (1.05, ROUND_O + [s(0.8, 0, 1, (0.55, 0.62), (0.74, 0.84), (1.0, 1.08))]),
    "R": (1.0, [s(1.0, -1, 1, (0.16, 0.0), (0.16, 1.0)), s(0.8, 0, 0, (0.0, 0.07), (0.52, 0.01), (0.88, 0.25), (0.6, 0.48), (0.16, 0.54)), s(0.95, 0, 1, (0.38, 0.5), (0.66, 0.76), (0.96, 1.0))]),
    # Always round, two bowls and no straight middle: a pair of S must never read as runes.
    "S": (0.9, [s(1.0, 0, 0, (0.93, 0.22), (0.72, 0.03), (0.32, 0.03), (0.1, 0.24), (0.3, 0.43), (0.7, 0.56), (0.9, 0.77), (0.68, 0.97), (0.28, 0.97), (0.05, 0.78))]),
    "T": (0.95, [s(1.0, -1, 1, (0.5, 0.03), (0.5, 1.0)), s(0.8, 0, 0, (-0.02, 0.0), (0.24, 0.08), (0.5, 0.08), (0.76, 0.08), (1.02, 0.0))]),
    "U": (1.0, [s(1.0, -1, 0, (0.14, 0.0), (0.13, 0.62), (0.42, 0.98), (0.84, 0.78)), s(1.0, -1, 1, (0.86, 0.0), (0.86, 1.0))]),
    "V": (1.0, [s(1.0, -1, 1, (0.05, 0.0), (0.27, 0.5), (0.52, 1.0)), s(0.8, -1, 1, (0.95, 0.0), (0.73, 0.5), (0.48, 1.0))]),
    "W": (1.4, [s(1.0, -1, 1, (0.04, 0.0), (0.14, 0.5), (0.29, 1.0)), s(0.75, 0, 0, (0.5, 0.2), (0.42, 0.55), (0.27, 1.0)), s(0.75, -1, 0, (0.5, 0.2), (0.58, 0.55), (0.73, 1.0)), s(1.0, -1, 1, (0.96, 0.0), (0.86, 0.5), (0.71, 1.0))]),
    "X": (1.0, [s(1.0, -1, 1, (0.06, 0.0), (0.46, 0.5), (0.94, 1.0)), s(0.75, -1, 1, (0.94, 0.0), (0.54, 0.5), (0.06, 1.0))]),
    "Y": (1.0, [s(0.9, -1, 0, (0.05, 0.0), (0.24, 0.34), (0.5, 0.56)), s(0.9, -1, 0, (0.95, 0.0), (0.76, 0.34), (0.5, 0.56)), s(1.0, 0, 1, (0.5, 0.4), (0.5, 1.0))]),
    # No bar through the Z.
    "Z": (0.95, [s(0.75, 0, 0, (0.0, 0.14), (0.36, 0.05), (0.96, 0.03)), s(1.0, 0, 0, (0.93, 0.02), (0.55, 0.48), (0.07, 0.98)), s(0.8, 0, 1, (0.04, 0.97), (0.55, 0.93), (0.98, 1.0))]),
    "Æ": (1.45, [s(0.8, 0, 1, (0.56, 0.02), (0.34, 0.45), (0.03, 1.0)), s(0.45, 0, 0, (0.2, 0.7), (0.4, 0.66), (0.6, 0.69)), s(1.0, -1, 1, (0.58, 0.0), (0.58, 1.0)), s(0.7, 0, 0, (0.42, 0.07), (0.75, 0.09), (1.0, 0.0)), s(0.5, 0, 0, (0.58, 0.5), (0.75, 0.48), (0.94, 0.53)), s(0.75, 0, 0, (0.5, 0.94), (0.75, 0.92), (1.02, 1.0))]),
    "1": (0.5, [s(1.0, -1, 1, (0.6, 0.0), (0.6, 1.0)), s(0.5, 0, 0, (0.6, 0.02), (0.0, 0.25))]),
    "2": (0.9, [s(1.0, 0, 0, (0.06, 0.26), (0.4, 0.0), (0.86, 0.2), (0.6, 0.58), (0.06, 0.96)), s(0.8, 0, 1, (0.02, 0.95), (0.5, 0.92), (0.98, 1.0))]),
    "3": (0.88, [s(0.8, 0, 0, (0.06, 0.1), (0.6, 0.02), (0.84, 0.24), (0.36, 0.47)), s(0.95, 0, 0, (0.34, 0.45), (0.92, 0.66), (0.6, 0.98), (0.04, 0.86))]),
    "4": (0.95, [s(0.8, -1, 0, (0.6, 0.0), (0.02, 0.7)), s(0.6, 0, 0, (0.0, 0.68), (0.5, 0.65), (1.0, 0.7)), s(1.0, 0, 1, (0.7, 0.36), (0.7, 1.0))]),
    "5": (0.88, [s(0.7, 0, 0, (0.2, 0.05), (0.92, 0.02)), s(0.7, -1, 0, (0.22, 0.02), (0.14, 0.45)), s(1.0, 0, 0, (0.12, 0.45), (0.66, 0.4), (0.92, 0.7), (0.56, 0.98), (0.04, 0.86))]),
    "6": (0.9, [s(1.0, -1, 0, (0.75, 0.0), (0.2, 0.4), (0.14, 0.8), (0.5, 1.0), (0.88, 0.76), (0.6, 0.5), (0.14, 0.66))]),
    "7": (0.88, [s(0.8, 0, 0, (0.02, 0.12), (0.4, 0.05), (0.98, 0.02)), s(1.0, 0, 1, (0.95, 0.02), (0.55, 0.5), (0.34, 1.0))]),
    "8": (0.9, [s(0.9, 0, 0, (0.5, 0.48), (0.14, 0.26), (0.5, 0.0), (0.86, 0.26), (0.5, 0.48)), s(1.0, 0, 0, (0.5, 0.46), (0.06, 0.74), (0.5, 1.0), (0.94, 0.74), (0.5, 0.46))]),
    "9": (0.9, [s(1.0, 0, 1, (0.86, 0.34), (0.4, 0.5), (0.12, 0.24), (0.5, 0.0), (0.86, 0.2), (0.8, 0.6), (0.3, 1.0))]),
    "&": (1.05, [s(0.9, 0, 1, (0.62, 0.24), (0.42, 0.0), (0.22, 0.22), (0.6, 0.66), (1.0, 1.02)), s(0.9, 0, 0, (0.5, 0.42), (0.06, 0.74), (0.44, 1.0), (0.92, 0.58))]),
    "?": (0.8, [s(1.0, 0, 0, (0.05, 0.2), (0.4, 0.0), (0.88, 0.16), (0.66, 0.46), (0.45, 0.68)), s(1.25, 0, 0, (0.43, 0.88), (0.45, 0.99))]),
    "!": (0.32, [s(1.05, -1, 0, (0.5, 0.0), (0.5, 0.68)), s(1.25, 0, 0, (0.48, 0.88), (0.5, 0.99))]),
    ".": (0.28, [s(1.25, 0, 0, (0.48, 0.88), (0.5, 0.99))]),
    ",": (0.28, [s(1.1, 0, 0, (0.55, 0.88), (0.6, 1.0), (0.3, 1.18))]),
    ":": (0.28, [s(1.25, 0, 0, (0.48, 0.86), (0.5, 0.97)), s(1.25, 0, 0, (0.48, 0.36), (0.5, 0.47))]),
    "-": (0.5, [s(0.8, 0, 0, (0.0, 0.56), (0.5, 0.53), (1.0, 0.56))]),
    "'": (0.34, [s(1.5, 0, 0, (0.66, -0.06), (0.5, 0.14), (0.22, 0.44))]),
    "(": (0.4, [s(0.8, 0, 0, (0.95, -0.05), (0.3, 0.3), (0.3, 0.75), (0.95, 1.1))]),
    ")": (0.4, [s(0.8, 0, 0, (0.05, -0.05), (0.7, 0.3), (0.7, 0.75), (0.05, 1.1))]),
}
GLYPHS["0"] = GLYPHS["O"]

# Letters with a mark: the letter under it and the mark.
MARKED = {}
for marked, base, mark in [
    ("ÄËÏÖÜ", "AEIOU", "¨"),
    ("ÁÉÍÓÚÝ", "AEIOUY", "´"),
    ("ÀÈÌÒÙ", "AEIOU", "`"),
    ("ÂÊÎÔÛ", "AEIOU", "^"),
    ("ÑÃÕ", "NAO", "~"),
    ("Å", "A", "°"),
    ("Ø", "O", "/"),
    ("Ç", "C", ","),
    ("ČŠŽĚŘŇĎŤ", "CSZERNDT", "v"),
    ("ŐŰ", "OU", '"'),
    ("ĂĞ", "AG", "u"),
    ("ĀĒĪŌŪ", "AEIOU", "_"),
    ("ŻĖİ", "ZEI", "."),
    ("ĄĘ", "AE", "g"),
    ("Ł", "L", "l"),
    ("Đ", "D", "d"),
    ("ŚĆŃŹ", "SCNZ", "´"),
    ("ŞȘȚ", "SST", ","),
    ("Ů", "U", "°"),
]:
    MARKED.update({m: (b, mark) for m, b in zip(marked, base)})

CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZÆÄËÏÖÜÁÉÍÓÚÝÀÈÌÒÙÂÊÎÔÛÑÃÕÅØÇ0123456789?!.,:-'()&ŁŐŰČŠŽĚŘŇĎŤĂĞĀĒĪŌŪĄĘŚĆŃŹŻĖİŞȘȚŮĐ"

# Bowls made of straight pieces. The S keeps a level middle, so that it never leans like a rune.
FACETS = {
    "S": [(0.95, 0.2), (0.72, 0.02), (0.26, 0.02), (0.09, 0.17), (0.09, 0.33), (0.26, 0.47), (0.74, 0.53), (0.91, 0.67), (0.91, 0.83), (0.74, 0.98), (0.26, 0.98), (0.04, 0.8)],
    "C": [(0.96, 0.2), (0.66, 0.02), (0.12, 0.22), (0.12, 0.78), (0.62, 0.98), (0.96, 0.8)],
    "D": [(0.0, 0.04), (0.5, 0.04), (0.9, 0.26), (0.9, 0.74), (0.5, 0.96), (0.0, 0.96)],
    "P": [(0.0, 0.05), (0.58, 0.04), (0.9, 0.2), (0.9, 0.4), (0.6, 0.56), (0.16, 0.57)],
    "R": [(0.0, 0.05), (0.58, 0.04), (0.88, 0.18), (0.88, 0.36), (0.6, 0.5), (0.16, 0.52)],
    "U": [(0.14, 0.0), (0.14, 0.8), (0.4, 0.98), (0.86, 0.8)],
    "J": [(0.7, 0.0), (0.7, 0.78), (0.42, 0.98), (0.02, 0.82)],
}
# The number of points a stroke must have to be replaced, where that says which stroke it is.
FACETED_STROKES = {"C": 7, "G": 7, "D": 6, "P": 5, "R": 5, "U": 4, "J": 4}
ROUND = set("SOCGQ0356892&?UJ()")


def facet(points, c):
    if c == "S":
        return FACETS["S"]
    if c in "O0Q" and len(points) == 5:
        if points[1][0] < 0.5:
            return [(0.52, 0.0), (0.12, 0.2), (0.12, 0.8), (0.52, 1.0)]
        return [(0.48, 0.0), (0.88, 0.2), (0.88, 0.8), (0.48, 1.0)]
    if c == "B" and len(points) == 5:
        if points[0][1] < 0.3:
            return [(0.0, 0.05), (0.58, 0.04), (0.84, 0.17), (0.84, 0.32), (0.62, 0.47), (0.18, 0.48)]
        return [(0.2, 0.48), (0.66, 0.49), (0.93, 0.64), (0.93, 0.8), (0.64, 0.96), (0.0, 0.96)]
    if FACETED_STROKES.get(c) == len(points):
        return FACETS["C" if c == "G" else c]
    return points


# ---- one glyph ------------------------------------------------------------------------------


def blade(line, w, a, b, wedge):
    """Broad near the start, a point at the end."""

    def width(t):
        body = w * (1 + 0.18 * wedge - 0.62 * wedge * t)
        start = clamp(t * 7, 0, 1) ** 0.8 if a else 1
        end = clamp((1 - t) * 4.2, 0, 1) ** 0.9 if b else 1
        return body * start * end

    return brush(line, width)


def pen_stroke(line, hw):
    """A broad pen: uprights full, level strokes thin."""
    n = len(line) - 1

    def width(t):
        d = tangent(line, int(clamp(math.floor(t * n + 0.5), 1, n - 1)))
        ends = clamp(min(t, 1 - t) * 9, 0, 1) ** 0.8
        return hw * (0.58 + 0.5 * abs(d[1]) ** 1.2) * ends

    return brush(line, width)


def build(c, mark, variant):
    """The width and outlines of a letter. `variant`: "cap", "low" or "end" of a word."""
    gw, strokes = GLYPHS[c]
    letter = c.isalpha()
    big = variant == "cap" and letter
    h = CAP if big or not letter else CAP * SMALL
    w = gw * WIDE * (1.06 if big else 1)
    sw = WEIGHT * (1.06 if big else 1)
    top = CAP - h  # y down, the foot is on CAP

    def at(p):
        return (p[0] * w, top + p[1] * h)

    shape = []
    reach_up = SPIKE * {"cap": 1.0, "end": 0.75, "low": 0.3}[variant]
    reach_down = SPIKE * {"cap": 0.9, "end": 1.0, "low": 0.42}[variant]
    for index, (weight, a, b, points) in enumerate(strokes):
        # Strokes sit inside the box, not on its edge.
        lowest = top + sw * 0.55 - (40 if len(points) > 9 else 0)
        pts = [(x, clamp(y, lowest, CAP + 130)) for x, y in map(at, points)]
        hw = sw * (0.36 + 0.64 * weight)
        # Dots are small diamonds.
        if not letter and len(points) == 2:
            if abs(points[0][1] - points[1][1]) < 0.15 and abs(points[0][0] - points[1][0]) < 0.2:
                m, q = mix(pts[0], pts[1], 0.5), sw * 0.95
                shape.append(solid([(m[0], m[1] - q * 1.15), (m[0] + q, m[1]), (m[0], m[1] + q * 1.15), (m[0] - q, m[1])]))
                continue
        is_round = c in ROUND
        flat = len(pts) >= 2 and abs(pts[0][1] - pts[-1][1]) < h * 0.2 and not is_round
        straight = a == 0 and b == 0 and not flat
        if is_round:
            line = [(x, clamp(y, top + sw * 0.5, CAP + 130)) for x, y in map(at, facet(points, c))]
        elif letter and straight:
            line = [at(p) for p in facet(points, c)]
        else:
            line = smooth(pts, 5)
        if is_round or straight:
            line = [mix(p, q, i / 12) for p, q in zip(line, line[1:]) for i in range(12)] + [line[-1]]
        if flat:
            # A slash: thick in the first third, out to a long point, lifted at the end.
            hw *= 0.78
            d = tangent(line, len(line) - 1)
            line.append(add(line[-1], mul((d[0], d[1] - 0.10), sw * 0.9)))
            shape.append(brush(line, lambda t, hw=hw: hw * 1.15 * (1 - t) ** 0.75 * clamp(t * 9, 0.25, 1)))
            continue
        free_start, free_end = a != 0, b != 0
        if free_end:
            d = tangent(line, len(line) - 1)
            line.append(add(line[-1], mul(d, reach_down * (0.85 if index == 0 or big else 0.5))))
        if free_start:
            line.insert(0, sub(line[0], mul(tangent(line, 0), reach_up * 0.45)))
        if not free_start and not free_end:
            shape.append(pen_stroke(line, hw))
        else:
            shape.append(blade(line, hw * 1.12, free_start, free_end, 0.4 if is_round else 0.55))
        # A slanted flag at the head, like a pen that bites.
        if free_start:
            e = pts[0]
            shape.append(solid([(e[0] - hw * 2.1, e[1] - hw * 0.5), (e[0] + hw * 0.9, e[1] - hw * 0.1), (e[0] + hw * 0.6, e[1] + hw * 1.9)]))

    if mark:
        shape += draw_mark(mark, w, top, h, sw)
    out = [light(c, 0.9) for c in unite(shape) if len(c) > 3]
    return w, [c for c in out if len(c) > 2 and abs(area(c)) >= 90]


def draw_mark(mark, w, top, h, sw):
    r = sw * 0.95
    cx = w * 0.5
    cy = top - 95 - r * 0.3

    def diamond(p):
        return solid([(p[0], p[1] - r * 1.5), (p[0] + r, p[1]), (p[0], p[1] + r * 1.4), (p[0] - r, p[1])])

    def point(a, b, start, fall):
        return brush([a, b], lambda t: r * start * (1 - t) ** fall)

    def taper(a, b, start):
        return brush([a, b], lambda t: r * start * (1 - t * 0.8))

    if mark == "¨":
        d = max(w * 0.24, r * 1.25)
        return [diamond((cx - d, cy)), diamond((cx + d, cy))]
    if mark == "°":
        return [solid(circle((cx, cy), r * 1.8)), solid(circle((cx, cy), r * 0.85))[::-1]]
    if mark == "/":
        return [brush([(w * 1.02, top - 30), (w * -0.02, CAP + 30)], lambda t: r * 0.62 * math.sqrt(max(math.sin(math.pi * t), 0)))]
    if mark == ",":
        line = smooth([(cx, CAP - 5), (cx + r * 1.4, CAP + 70), (cx - r * 1.2, CAP + 130)], 8)
        return [brush(line, lambda t: r * (1 - t * 0.9))]
    if mark == "^":
        return [taper((cx, cy - r * 1.2), (cx + q * r * 2.4, cy + r * 0.9), 0.8) for q in (-1, 1)]
    if mark == "~":
        line = smooth([(cx - r * 2.8, cy + r * 0.5), (cx - r, cy - r * 0.5), (cx + r, cy + r * 0.5), (cx + r * 2.8, cy - r * 0.5)], 8)
        return [brush(line, lambda t: r * 0.75 * math.sqrt(max(math.sin(math.pi * t), 0)))]
    if mark == "v":
        return [taper((cx, cy + r * 1.1), (cx + q * r * 2.2, cy - r * 1.2), 0.85) for q in (-1, 1)]
    if mark == '"':
        return [
            point((x + r * 1.1, cy - r * 1.5), (x - r * 0.6, cy + r * 1.1), 0.85, 0.7)
            for x in (cx + q * r * 1.15 + r * 0.2 for q in (-1, 1))
        ]
    if mark == "u":
        line = [(cx - r * 2, cy - r), (cx - r * 0.9, cy + r * 0.6), (cx + r * 0.9, cy + r * 0.6), (cx + r * 2, cy - r)]
        return [brush(line, lambda t: r * (0.35 + 0.35 * math.sin(math.pi * t)))]
    if mark == "_":
        return [point((cx - r * 2.3, cy), (cx + r * 2.6, cy - r * 0.15), 0.62, 0.35)]
    if mark == ".":
        return [diamond((cx, cy))]
    if mark == "g":
        x = w * 0.78
        line = smooth([(x, CAP - 25), (x - r * 1.1, CAP + 70), (x + r * 1.2, CAP + 125)], 8)
        return [brush(line, lambda t: r * 0.75 * (1 - t * 0.85))]
    if mark == "l":
        return [point((w * 0.5, top + h * 0.36), (w * -0.16, top + h * 0.62), 0.72, 0.4)]
    if mark == "d":
        return [point((w * -0.14, top + h * 0.5), (w * 0.5, top + h * 0.49), 0.72, 0.4)]
    d = 1 if mark == "´" else -1  # acute or grave
    return [point((cx + d * r * 1.5, cy - r * 1.5), (cx - d * r * 0.8, cy + r * 1.1), 1.05, 0.7)]


# ---- the font -------------------------------------------------------------------------------


def side_profiles(outlines):
    """The left and right edge of a glyph at thirteen heights of the letter band."""
    left, right = [], []
    for y in (60 + i * 48 for i in range(13)):
        xs = [
            a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            for c in outlines
            for a, b in zip(c, c[1:] + c[:1])
            if (a[1] <= y) != (b[1] <= y)
        ]
        if xs:
            left.append(min(xs))
            right.append(max(xs))
    return left, right


def make():
    order = [".notdef", "space"]
    cmap = {32: "space", 160: "space"}
    empty = TTGlyphPen(None)
    glyphs = {".notdef": empty.glyph(), "space": TTGlyphPen(None).glyph()}
    metrics = {".notdef": (300, 0), "space": (250, 0)}
    profiles = {}
    for c in CHARS:
        base, mark = MARKED.get(c, (c, None))
        # A small letter is a small capital; "end" reaches down again at the end of a word.
        for variant in ["cap", "low", "end"] if c.isalpha() else ["cap"]:
            _, shape = build(base, mark, variant)
            # y up from here on.
            outlines = [[(round(x), round(CAP - y)) for x, y in o] for o in shape]
            outlines = [o for o in outlines if len(o) > 2]
            name = "u%04X" % ord(c) + {"cap": "", "low": ".l", "end": ".e"}[variant]
            # The spacing looks at the letter band only, so that spikes don't push letters apart.
            left, right = ([], []) if c in "'.,:!" else side_profiles(outlines)
            if not left:
                xs = [p[0] for o in outlines for p in o]
                left, right = [min(xs)], [max(xs)]
            l0, r0, depth = min(left), max(right), 95
            lm = sum(min(x - l0, depth) for x in left) / len(left)
            rm = sum(min(r0 - x, depth) for x in right) / len(right)
            shift = GAP - l0 - lm * 0.62
            advance = r0 + shift + GAP - rm * 0.62
            pen = TTGlyphPen(None)
            for o in outlines:
                points = [(round(x + shift), round(y)) for x, y in o]
                pen.moveTo(points[0])
                for p in points[1:]:
                    pen.lineTo(p)
                pen.closePath()
            glyphs[name] = pen.glyph()
            metrics[name] = (round(advance), 0)
            order.append(name)
            profiles[name] = (
                ([x + shift for x in left], [advance - (x + shift) for x in right])
                if len(left) == 13
                else None
            )
            if variant == "cap":
                cmap[ord(c)] = name
            if variant == "low" and len(c.lower()) == 1:
                cmap[ord(c.lower())] = name

    # Sharp s: two S side by side.
    for tag in (".l", ".e"):
        a, b = "u0053.l", "u0053" + tag
        pen = TTGlyphPen(glyphs)
        width = metrics[a][0]
        pen.addComponent(a, (1, 0, 0, 1, 0, 0))
        pen.addComponent(b, (1, 0, 0, 1, width, 0))
        name = "u00DF" + tag
        glyphs[name] = pen.glyph()
        metrics[name] = (width + metrics[b][0], 0)
        order.append(name)
        profiles[name] = (profiles[a][0], profiles[b][1])
    cmap[0xDF] = cmap[0x1E9E] = "u00DF.l"

    # I needs room, or "T I" reads as "T T".
    for name in [n for n in order if n[1:5] in ("0049", "00CD", "00CF", "00CE", "00CC")]:
        extra = 18
        points = glyphs[name].coordinates
        for i in range(len(points)):
            points[i] = (points[i][0] + extra, points[i][1])
        metrics[name] = (metrics[name][0] + 2 * extra, 0)
        left, right = profiles[name]
        profiles[name] = ([v + extra for v in left], [v + extra for v in right])

    for code, like in [(0x2019, 0x27), (0x2018, 0x27), (0x2013, 0x2D), (0x2011, 0x2D)]:
        cmap[code] = cmap[like]

    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(order)
    font.setupCharacterMap(cmap)
    font.setupGlyf(glyphs)
    table = font.font["glyf"]
    font.setupHorizontalMetrics(
        {n: (metrics[n][0], getattr(table[n], "xMin", 0) or 0) for n in order}
    )
    font.setupHorizontalHeader(ascent=930, descent=-250)
    font.setupOS2(sTypoAscender=930, sTypoDescender=-250, usWinAscent=1100, usWinDescent=420, sCapHeight=700, sxHeight=650)
    font.setupPost()
    font.setupNameTable(
        {
            "familyName": "Tour Dagger",
            "styleName": "Regular",
            "copyright": "Drawn for Unique Band Name by tools/letters/tour_dagger.py. MIT OR Apache-2.0.",
        }
    )

    low = [n for n in order if n.endswith(".l")]
    end = [n for n in order if n.endswith(".e")]
    # Kerning for straight gaps: how far a pair is from the wanted distance.
    want = 2 * GAP * 0.78
    capitals = {"u%04X" % c for c in range(65, 91)}
    seconds = [n for n in low if n[:-2] in capitals]
    kerning = []
    for a in seconds + [n for n in order if n in capitals]:
        for b in seconds:
            first, second = profiles[a], profiles[b]
            if not first or not second:
                continue
            gaps = [x + y for x, y in zip(first[1], second[0])]
            closest = min(gaps)
            mean = sum(min(g, 170) for g in gaps) / 13
            if mean > want * 1.5:
                k = round(min(0, max(-closest + want * 0.62, -(mean - want * 1.5) * 0.7)))
                if k < -14:
                    kerning.append((a, b, k))
    features = (
        "@low=[%s];@end=[%s];" % (" ".join(low), " ".join(end))
        + "lookup toend { sub @low by @end; } toend;\n"
        # A small letter that no other follows ends its word.
        + "feature calt { ignore sub @low' @low; sub @low' lookup toend; } calt;\n"
        + "feature kern {\n"
        + "".join("pos %s %s %d;\n" % pair for pair in kerning)
        + "} kern;\n"
    )
    addOpenTypeFeaturesFromString(font.font, features)
    font.font.flavor = "woff2"
    # The same file from the same script: no time of day in it.
    font.font.recalcTimestamp = False
    font.font["head"].created = font.font["head"].modified = 3_849_984_000  # 2026-01-01
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    font.save(out)
    print(f"{out}: {len(order)} glyphs, {len(kerning)} kerning pairs, {out.stat().st_size} bytes")


if __name__ == "__main__":
    make()
