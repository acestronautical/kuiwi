#!/usr/bin/env python3
"""Gets the icons Kuiwi uses from Lucide, and writes them to crates/kuiwi-ui/src/icons/lucide.rs.

Run this after adding one to the list. Needs fonttools.
"""

import urllib.request
from pathlib import Path

from fontTools.pens.basePen import BasePen
from fontTools.svgLib import SVGPath

VERSION = "1.94.0"
ICONS = """
arrow-big-up arrow-down-wide-narrow arrow-left arrow-right arrow-up-wide-narrow book book-open bookmark calendar chevron-first chevron-last
chevron-left chevron-right circle-minus circle-plus circle-question-mark clock cloud corner-down-left delete download egg ellipsis-vertical
file-text globe info landmark layout-grid library list minus moon pencil plane plus refresh-cw rotate-ccw-clock rows-4 search settings sliders-horizontal
smartphone square-terminal sun tablet thermometer trash wifi wifi-high wifi-low wifi-zero x
""".split()
OUT = Path(__file__).parent.parent / "crates/kuiwi-ui/src/icons/lucide.rs"


class Lines(BasePen):
    """Only moves, lines, curves and closing, as `read_outline` in canvas.rs takes them."""

    def __init__(self):
        super().__init__(None)
        self.out = []

    def put(self, command, *points):
        self.out.append(command + " ".join(f"{round(n, 2):g}" for point in points for n in point))

    def _moveTo(self, to):
        self.put("M", to)

    def _lineTo(self, to):
        self.put("L", to)

    def _curveToOne(self, a, b, to):
        self.put("C", a, b, to)

    def _closePath(self):
        self.put("Z")

    def _endPath(self):
        pass


text = f"""//! Icons from Lucide {VERSION}, as lines on a square of 24. See `assets/icons/LUCIDE-LICENSE`. Written by `tools/icons.py`.

"""
for name in ICONS:
    with urllib.request.urlopen(f"https://raw.githubusercontent.com/lucide-icons/lucide/{VERSION}/icons/{name}.svg") as answer:
        lines = Lines()
        SVGPath.fromstring(answer.read()).draw(lines)
        text += f'pub const {name.replace("-", "_").upper()}: &str = "{"".join(lines.out)}";\n'
OUT.write_text(text)
