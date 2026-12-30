"""Fetches the open fonts of the themes that are shipped whole, as they were published (SIL OFL
1.1, ADR-59), and writes them with their licences to web/static/themes/fonts/.

"Righteous" (Pop) has a reserved name, so it is neither cut down nor made a WOFF2: the file is
the published one, byte for byte. A test of the frontend checks it against the hash here.

It comes from the repository of Google Fonts, at the commit the logo fonts come from.
"""

import hashlib
from pathlib import Path

from logo_fonts import fetch

OUT = Path(__file__).resolve().parents[2] / "web/static/themes/fonts"
# The published file and its hash, by the name the file has here.
FONTS = {
    "righteous": (
        "righteous/Righteous-Regular.ttf",
        "2ffb3fe5c27d7e6571210b800448c4e234e651b46c6b4426c1bb567e5341348a",
    ),
}


if __name__ == "__main__":
    for name, (path, sha256) in FONTS.items():
        data = fetch(path)
        if hashlib.sha256(data).hexdigest() != sha256:
            raise SystemExit(f"{path} is not the font it was")
        licence = fetch(f"{path.split('/')[0]}/OFL.txt")
        (OUT / f"{name}.ttf").write_bytes(data)
        # Lines end as everywhere in the repository.
        (OUT / f"{name}-OFL.txt").write_bytes(licence.replace(b"\r\n", b"\n"))
        print(f"{name}.ttf", len(data), "bytes, whole")
