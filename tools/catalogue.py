#!/usr/bin/env python3
"""Makes crates/kuiwi/src/catalogue.json, the fonts and dictionaries people can download in Settings.

    catalogue.py

It asks the sources below what they have, keeps what suits reading, and notes a checksum for every file. Fonts that are
suggested to everyone, and dictionaries from Wiktionary, stay as they are there. What is there already is not downloaded again.
A font has its name written in that font, so people see it before they choose: as outlines, 1000 units to the em with the
baseline at 0. Needs fonttools and uharfbuzz, and `gh`.

    https://github.com/google/fonts      all under free licences
    https://freedict.org                 dictionaries between two languages, with their own checksums
    KOReader's copies of some others     see DICTIONARIES
"""

import hashlib
import io
import json
import re
import subprocess
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import uharfbuzz as hb
from fontTools.misc.transform import Transform
from fontTools.pens.basePen import BasePen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).parent.parent
CATALOGUE = ROOT / "crates/kuiwi/src/catalogue.json"
KOREADER = "https://gitlab.com/koreader/stardict-dictionaries/uploads/"
# The language, the name of its folder, what it is called in that list, a little about it, and where it is.
DICTIONARIES = [
    ("English", "English GCIDE", "English (Webster's 1913 and more)", 108121, "https://build.koreader.rocks/download/dict/gcide.tar.gz"),
    ("English", "English - Swedish Folkets", "English to Swedish (Folkets lexikon)", 53618, KOREADER + "619cbab2537b4d115d5503cdd023ce05/folkets_en-sv.tar.gz"),
    ("French", "French Littré", "French (Littré)", 78428, "https://deb.debian.org/debian/pool/main/s/stardict-xmlittre/stardict-xmlittre_1.0.orig.tar.gz"),
    ("French", "French Académie", "French (Académie, 1935)", 31934, KOREADER + "b8e8ba6b8941a78762675ff2ef95d1d1/acadfran.tar.gz"),
    ("Ancient Greek", "Greek Pape", "Ancient Greek to German (Pape, 1880)", 98893, "https://build.koreader.rocks/download/dict/pape_gr-de.tar.gz"),
    ("Latin", "Latin Georges", "Latin to German (Georges, 1913)", 54831, KOREADER + "6339585b68ac485bedb8ee67892cb974/georges_lat-de.tar.gz"),
    ("Swedish", "Swedish - English Folkets", "Swedish to English (Folkets lexikon)", 36513, KOREADER + "53a0a9fea8cab8661cf930ddd2353a4c/folkets_sv-en.tar.gz"),
]
LANGUAGES = {
    "afr": "Afrikaans", "ara": "Arabic", "bre": "Breton", "bul": "Bulgarian", "cat": "Catalan", "ces": "Czech", "ckb": "Kurdish (Sorani)",
    "cym": "Welsh", "dan": "Danish", "deu": "German", "ell": "Greek", "eng": "English", "epo": "Esperanto", "est": "Estonian",
    "fin": "Finnish", "fra": "French", "gla": "Scottish Gaelic", "gle": "Irish", "hin": "Hindi", "hrv": "Croatian", "hun": "Hungarian",
    "ind": "Indonesian", "isl": "Icelandic", "ita": "Italian", "jpn": "Japanese", "kmr": "Kurdish (Kurmanji)", "kur": "Kurdish",
    "lat": "Latin", "lit": "Lithuanian", "nld": "Dutch", "nor": "Norwegian", "oci": "Occitan", "pol": "Polish", "por": "Portuguese",
    "rom": "Romani", "ron": "Romanian", "rus": "Russian", "san": "Sanskrit", "slk": "Slovak", "slv": "Slovenian", "spa": "Spanish",
    "srp": "Serbian", "swe": "Swedish", "swh": "Swahili", "tur": "Turkish", "ukr": "Ukrainian", "wol": "Wolof", "zho": "Chinese",
}
# Fewer words than this find too little.
FEWEST = 3000
# Larger fonts are mostly for Chinese, Japanese and Korean, which take too long to open on an e-reader.
LARGEST_FONT = 5_000_000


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
    # Some that have every weight in one file start with the thinnest.
    regular = {"wght": 400} if "fvar" in font else {}
    glyphs, order = font.getGlyphSet(location=regular), font.getGlyphOrder()
    text = hb.Buffer()
    text.add_str(name)
    text.guess_segment_properties()
    shaper = hb.Font(hb.Face(data))
    shaper.set_variations(regular)
    hb.shape(shaper, text)
    scale = 1000 / font["head"].unitsPerEm
    pen, x = Outline(glyphs), 0
    for info, place in zip(text.glyph_infos, text.glyph_positions):
        at = Transform(scale, 0, 0, -scale, (x + place.x_offset) * scale, -place.y_offset * scale)
        glyphs[order[info.codepoint]].draw(TransformPen(pen, at))
        x += place.x_advance
    return "".join(pen.out)


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Kuiwi"}), timeout=120) as answer:
        return answer.read()


def words(count):
    return f"{count:,} words"


def dictionaries(old):
    found = []
    for item in old:
        if "Wiktionary-Dictionaries" in item["files"][0]["url"]:
            language = item["name"]
            found.append({"name": language, "group": language.replace(" Bokmål", ""), "title": "English (Wiktionary)" if language == "English" else f"{language} to English (Wiktionary)", "files": item["files"]})
    before = {item["files"][0]["url"]: item for item in old}
    for group, name, title, count, url in DICTIONARIES:
        files = before[url]["files"] if url in before else None
        if not files:
            data = get(url)
            files = [{"url": url, "size": len(data), "sum": hashlib.sha256(data).hexdigest()}]
        found.append({"name": name, "group": group, "title": title, "about": words(count), "files": files})
    for item in json.loads(get("https://freedict.org/freedict-database.json")):
        if "name" not in item or int(item["headwords"]) < FEWEST:
            continue
        start, end = (LANGUAGES.get(part) for part in item["name"].split("-"))
        file = next((r for r in item["releases"] if r["platform"] == "stardict"), None)
        if not start or not end or not file:
            print("left out:", item["name"])
            continue
        source = {"url": file["URL"], "size": int(file["size"]), "sum": file["checksum"]}
        found.append({"name": f"{start} - {end} FreeDict", "group": start, "title": f"{start} to {end}", "about": words(int(item["headwords"])), "files": [source]})
    # English first. In each language those that explain it in itself come first, then those in English.
    return sorted(found, key=lambda item: (item["group"] != "English", item["group"], " to " in item["title"],
                                           not item["title"].startswith(item["group"] + " to English"), item["title"]))


def fonts(old):
    suggested = [item for item in old if not item.get("group")]
    before = {item["name"]: item for item in old}
    commit = json.loads(subprocess.check_output(["gh", "api", "repos/google/fonts/commits/main"]))["sha"]
    tree = json.loads(subprocess.check_output(["gh", "api", f"repos/google/fonts/git/trees/{commit}?recursive=1"]))["tree"]
    files = {}
    for entry in tree:
        parts = entry["path"].split("/")
        if len(parts) == 3 and parts[2].endswith(".ttf"):
            files.setdefault(parts[1], []).append((parts[2], entry["path"], entry["size"]))
    every = json.loads(get("https://api.fontsource.org/v1/fonts"))
    wanted = [f for f in every if f["type"] == "google" and f["category"] in ("serif", "sans-serif") and "latin" in f["subsets"]
              and "italic" in f["styles"] and {400, 700} <= set(f["weights"])]
    names = {f["family"] for f in wanted}

    def make(font):
        name = font["family"]
        # The same with small capitals, or a version for something else.
        if name in {item["name"] for item in suggested} or any(name != other and name.startswith(other + " ") for other in names):
            return None
        group = "More with serifs" if font["category"] == "serif" else "More without serifs"
        if name in before and before[name].get("look"):
            return before[name] | {"group": group}
        here = files.get(re.sub(r"[^a-z0-9]", "", name.lower()), [])
        by = {re.sub(r"^[^-\[]*-?", "", file[:-4]): (path, size) for file, path, size in here}
        upright = next((v for k, v in by.items() if k.startswith("[") and "wght" in k), None)
        slanted = next((v for k, v in by.items() if k.startswith("Italic[") and "wght" in k), None)
        chosen = {"Regular.ttf": upright, "Italic.ttf": slanted} if upright and slanted else {f"{k}.ttf": by.get(k) for k in ("Regular", "Italic", "Bold", "BoldItalic")}
        if not all(chosen.values()) or sum(size for _, size in chosen.values()) > LARGEST_FONT:
            print("left out:", name)
            return None
        sources, first = [], None
        for file, (path, size) in chosen.items():
            url = f"https://raw.githubusercontent.com/google/fonts/{commit}/{urllib.parse.quote(path)}"
            data = get(url)
            first = first or data
            sources.append({"url": url, "size": len(data), "sum": hashlib.sha256(data).hexdigest(), "file": file})
        return {"name": name, "group": group, "look": written(name, first), "files": sources}

    with ThreadPoolExecutor(8) as pool:
        more = [font for font in pool.map(make, wanted) if font]
    return suggested + sorted(more, key=lambda item: (item["group"], item["name"]))


def main():
    old = json.loads(CATALOGUE.read_text())
    for item in old["fonts"] + old["dictionaries"]:
        for file in item["files"]:
            file["sum"] = file.pop("sha256", file.get("sum"))
    made = {"fonts": fonts(old["fonts"]), "dictionaries": own(old["dictionaries"]) + dictionaries(old["dictionaries"])}
    CATALOGUE.write_text(json.dumps(made, indent=1, ensure_ascii=False) + "\n")
    print(len(made["fonts"]), "fonts,", len(made["dictionaries"]), "dictionaries,", CATALOGUE.stat().st_size, "bytes")


def own(old):
    """Kuiwi's own dictionary, for those who deleted it. From the newest commit that changed it, which has to be on GitHub."""
    path = "assets/dictionary/english.dict"
    commit = subprocess.check_output(["git", "log", "-1", "--format=%H", "--", path], cwd=ROOT, text=True).strip()
    data = (ROOT / path).read_bytes()
    source = {"url": f"https://raw.githubusercontent.com/acestronautical/kuiwi/{commit}/{path}", "size": len(data),
              "sum": hashlib.sha256(data).hexdigest(), "file": "english.dict"}
    return [{"name": "Kuiwi English", "group": "English", "title": "English, with origins (Kuiwi)", "files": [source]}]


if __name__ == "__main__":
    main()
