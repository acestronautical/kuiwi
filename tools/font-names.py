#!/usr/bin/env python3
"""Writes the name of each font to download in that font, so people see it before they choose.

The names are kept in catalogue.json as outlines, 1000 units to the em with the baseline at 0.
Run this after adding a font there. Needs fonttools and uharfbuzz.
"""

import hashlib
import io
import json
import sys
import urllib.request
from pathlib import Path

import uharfbuzz as hb
from fontTools.misc.transform import Transform
from fontTools.pens.basePen import BasePen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

CATALOGUE = Path(__file__).parent.parent / "crates/kuiwi/src/catalogue.json"


class Outline(BasePen):
    """Whole numbers, each from the last point, as `read_outline` in canvas.rs takes them."""

    def __init__(self, glyphs):
        super().__init__(glyphs)
        self.out, self.at = [], (0, 0)

    def add(self, command, points):
        points = [(round(x), round(y)) for x, y in points]
        numbers = " ".join(f"{x - self.at[0]} {y - self.at[1]}" for x, y in points)
        self.out.append(command + numbers.replace(" -", "-"))
        self.at = points[-1]

    def _moveTo(self, point):
        self.add("m", [point])
        self.start = self.at

    def _lineTo(self, point):
        self.add("l", [point])

    def _curveToOne(self, a, b, end):
        self.add("c", [a, b, end])

    def _closePath(self):
        self.out.append("z")
        self.at = self.start


def written(name, data):
    font = TTFont(io.BytesIO(data))
    glyphs, order = font.getGlyphSet(), font.getGlyphOrder()
    text = hb.Buffer()
    text.add_str(name)
    text.guess_segment_properties()
    hb.shape(hb.Font(hb.Face(data)), text)
    scale = 1000 / font["head"].unitsPerEm
    pen, x = Outline(glyphs), 0
    for info, place in zip(text.glyph_infos, text.glyph_positions):
        at = Transform(scale, 0, 0, -scale, (x + place.x_offset) * scale, -place.y_offset * scale)
        glyphs[order[info.codepoint]].draw(TransformPen(pen, at))
        x += place.x_advance
    return "".join(pen.out)


def main():
    catalogue = json.loads(CATALOGUE.read_text())
    for font in catalogue["fonts"]:
        if font.get("look") and "--all" not in sys.argv:
            continue
        # The upright one is listed first.
        file = font["files"][0]
        with urllib.request.urlopen(file["url"], timeout=60) as answer:
            data = answer.read()
        if hashlib.sha256(data).hexdigest() != file["sha256"]:
            sys.exit(f"{font['name']}: not the file that was meant")
        font["look"] = written(font["name"], data)
        print(font["name"], len(font["look"]), "bytes")
    CATALOGUE.write_text(json.dumps(catalogue, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main()
