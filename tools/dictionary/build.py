#!/usr/bin/env python3
"""Builds assets/dictionary/english.dict from free dictionaries.

    build.py WORDNET.zip SIMPLE.jsonl.gz ENGLISH.jsonl.gz OUT

WORDNET is the JSON edition of Open English WordNet:
    https://github.com/globalwordnet/english-wordnet/releases
SIMPLE is Simple English Wiktionary, as extracted by Wiktextract:
    https://kaikki.org/simplewiktionary/rawdata.html
ENGLISH is the English part of the large Wiktionary, for where words come from:
    https://kaikki.org/dictionary/English/

WordNet has only nouns, verbs, adjectives and adverbs. Wiktionary adds the small words: "whom", "upon", "because".

The file is sorted records in compressed blocks, so a lookup reads one block:
    "KUIWIDICT1\\n", block count (u32), then for each block its offset, packed and full sizes (u32), and first key
    (u16 length, then UTF-8), then the blocks. All little-endian. Offsets count from the end of this table.
A record is key TAB word TAB body NEWLINE. A body is lines parted by "|", told apart by their first letter:
    # part of speech   / pronunciation   - definition   > example   = similar words   ~ where it comes from
    @ see this word instead
"""
import gzip, json, re, struct, sys, unicodedata, zipfile, zlib
from collections import defaultdict

BLOCK = 32 * 1024
PARTS = {"n": "noun", "v": "verb", "a": "adjective", "s": "adjective", "r": "adverb"}
SMALL = {"pron": "pronoun", "prep": "preposition", "det": "determiner", "conj": "conjunction", "article": "article",
         "particle": "particle", "intj": "interjection", "num": "number", "contraction": "contraction"}
OTHER = {"noun": "noun", "verb": "verb", "adj": "adjective", "adv": "adverb", "phrase": "phrase", "prefix": "prefix",
         "suffix": "suffix"}
MODALS = {"will", "would", "shall", "should", "can", "could", "may", "might", "must", "ought"}
FORMS = {"plural", "past", "participle", "comparative", "superlative", "third-person", "present", "singular"}


def key(word):
    return unicodedata.normalize("NFC", word).replace("\u2019", "'").lower()


def tidy(text):
    return re.sub(r"[\s|]+", " ", text).strip()


def example(e):
    text = e if isinstance(e, str) else e.get("text", "")
    text = tidy(text)
    quotes = "\"\u201c\u201d"
    if len(text) > 2 and text[0] in quotes and text[-1] in quotes and not set(text[1:-1]) & set(quotes):
        text = text[1:-1]
    return text


def wordnet(path, words, forms):
    synsets, entries = {}, {}
    with zipfile.ZipFile(path) as z:
        for name in z.namelist():
            if not name.endswith(".json") or name.endswith("frames.json"):
                continue
            (entries if "/entries-" in name else synsets).update(json.loads(z.read(name)))
    for word, parts in entries.items():
        for part, entry in sorted(parts.items(), key=lambda p: "nvasr".index(p[0][0])):
            body = ["#" + PARTS[part[0]]]
            said = [p["value"] for p in entry.get("pronunciation", []) if p.get("variety") in (None, "US")]
            body += ["/" + tidy(p) for p in said[:1]]
            for sense in entry["sense"]:
                synset = synsets[sense["synset"]]
                body.append("-" + tidy(synset["definition"][0]))
                body += [">" + example(e) for e in synset.get("example", [])[:2] if example(e)]
                like = [tidy(m) for m in synset["members"] if m.lower() != word.lower()][:4]
                body += ["=" + ", ".join(like)] if like else []
            words[word].append("|".join(body))
            for form in entry.get("form", []):
                forms[form].add(word)


def simple(path, words, forms):
    known = {key(word) for word in words}
    first = defaultdict(list)
    with gzip.open(path, "rt", encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            word, part = e.get("word", ""), e.get("pos")
            if e.get("lang_code") != "en" or not word or part not in SMALL | OTHER:
                continue
            for form in e.get("forms", []) if part != "contraction" else []:
                text = form.get("form", "")
                if FORMS & set(form.get("tags", [])) and text and " " not in text and text != word:
                    forms[text].add(word)
            if part in OTHER and key(word) in known and not (part == "verb" and word in MODALS):
                continue
            body = ["#" + (SMALL | OTHER)[part]]
            sounds = [s["ipa"].strip("/[]") for s in e.get("sounds", []) if s.get("ipa")]
            body += ["/" + tidy(s) for s in sounds[:1]]
            senses = set()
            for sense in e.get("senses", []):
                glosses = [tidy(g) for g in sense.get("glosses", []) if tidy(g)]
                target = (sense.get("form_of") or sense.get("alt_of") or [{}])[0].get("word")
                if target and target != word:
                    forms[word].add(target)
                    continue
                if not glosses or glosses[-1] in senses:
                    continue
                senses.add(glosses[-1])
                body.append("-" + glosses[-1])
                body += [">" + example(x) for x in sense.get("examples", [])[:2] if example(x)]
            if senses:
                first[word].append("|".join(body))
    # Before WordNet's entries, so that "he" is not helium first.
    for word, bodies in first.items():
        words[word] = bodies + words.get(word, [])


ASIDE = r"(?:Cognates?|Akin|Compare|Compared|Doublets?|See|More at|Displaced|Related|Piecewise|Superseded|Replaced|Partially displaced|By surface analysis|Also)\b"
LONGEST = 330
# What fonts for menus do not have: anything but Latin, Greek and Cyrillic. Wiktionary writes those in our letters after it.
FOREIGN = r"[\u0530-\u1cff\u2c00-\u2ddf\u2e80-\ua6ff\ua800-\uab2f\uabc0-\ufaff\ufb1d-\ufdff\ufe70-\ufeff\U00010000-\U0010ffff]"


def shorten(text, word):
    """Only the way the word came, without the tree Wiktionary draws of it, its relatives in other languages and notes."""
    lines = [line.strip() for line in text.split("\n") if line.strip()]
    if lines and lines[0].startswith("Etymology tree"):
        ends = [n for n, line in enumerate(lines) if line in (f"English {word}", f"English {word}.")]
        lines = lines[ends[-1] + 1:] if ends else []
    text = tidy(" ".join(lines))
    text = re.sub(r"\s*\[(?:from )?[^\]]*\d+(?:st|nd|rd|th)?[^\]]*\]", "", text)
    text = re.split(r"[;,.]?\s+(?:\(?[Cc]ognate|[Aa]kin|[Rr]elated) (?:with|to)\b", text)[0]
    text = re.sub(r"^PIE (?:word|root) (?:\S+ )", "", text)
    text = re.sub(rf"\*?{FOREIGN}[^(“;]*?\(([^,)“]+), ", r"\1 (", text)
    text = re.sub(rf"\*?{FOREIGN}[^(“;]*?\(([^,)“]+)\)", r"\1", text)
    text = tidy(re.sub(rf"{FOREIGN}+", "", text)).replace(" ,", ",").replace("( ", "(")
    kept = []
    for sentence in re.split(r"(?<=[.])\s+(?=[A-Z])", text):
        if re.match(ASIDE, sentence):
            break
        if kept and len(" ".join(kept)) + len(sentence) > LONGEST:
            break
        kept.append(sentence)
    text = " ".join(kept).strip(" ,;:")
    text = re.sub(r"(?:[\s,;:.(—-]+(?:and|or|also|ultimately|a|an|the|is|are|perhaps|probably|possibly|which|further|of|from|with|compare|Ultimately|Further|Perhaps))+[.\s]*$", "", text)
    if len(text) > LONGEST + 60:
        text = text[:LONGEST].rsplit(", ", 1)[0] + " …"
    if len(text) < 8 or not re.search(r"[a-z]{3}", text) or text.lower().startswith(("(this etymology", "unknown", "see ")):
        return ""
    return text if text[-1] in ".…?!" else text + "."


def origins(path, words):
    """Adds where words come from, after everything else about them."""
    found = defaultdict(list)
    parts = SMALL | OTHER
    with gzip.open(path, "rt", encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            word, part = e.get("word", ""), parts.get(e.get("pos"))
            if word not in words or not part or not e.get("etymology_text"):
                continue
            if all(sense.get("form_of") or sense.get("alt_of") for sense in e.get("senses", [])):
                continue
            text = shorten(e["etymology_text"], word)
            if text and all(text != other for _, other in found[word]):
                found[word].append((part, text))
    for word, texts in found.items():
        here = {body[1:].split("|")[0] for body in words[word]}
        texts = [(part, text) for part, text in texts if part in here]
        # The first two of each kind, as the others are rare.
        texts = [pair for n, pair in enumerate(texts) if [part for part, _ in texts[:n]].count(pair[0]) < 2][:4]
        several = len({part for part, _ in texts}) > 1
        words[word].append("|".join("~" + (f"({part}) " if several else "") + text for part, text in texts))
    return sum(1 for word in found if words[word][-1])


def main(wordnet_file, simple_file, english_file, out):
    words, forms = defaultdict(list), defaultdict(set)
    wordnet(wordnet_file, words, forms)
    simple(simple_file, words, forms)
    print(origins(english_file, words), "with where they come from")
    records = [(key(w), w, "|".join(filter(None, bodies))) for w, bodies in words.items()]
    for form, targets in forms.items():
        # "left" is a form of "leave", and not also of "leaves".
        targets = {t for t in targets if "'" not in t and not (forms.get(t, set()) - {t, form}) & targets}
        records += [(key(form), form, "@" + t) for t in sorted(targets) if t in words and key(t) != key(form)]
    # Whole entries before forms of other words.
    records.sort(key=lambda r: (r[0].encode(), r[2].startswith("@"), r[1]))
    blocks, now, last = [], [], None
    for k, w, body in records:
        if last != k and sum(len(r) for r in now) >= BLOCK:
            blocks.append(now)
            now = []
        now.append(f"{k}\t{tidy(w)}\t{body}\n".encode())
        last = k
    blocks.append(now)
    table, data = b"", b""
    for block in blocks:
        full = b"".join(block)
        packed = zlib.compress(full, 9)
        start = block[0].split(b"\t")[0]
        table += struct.pack("<IIIH", len(data), len(packed), len(full), len(start)) + start
        data += packed
    with open(out, "wb") as f:
        f.write(b"KUIWIDICT1\n" + struct.pack("<I", len(blocks)) + table + data)
    print(f"{len(words)} words, {len(records) - len(words)} forms, {len(blocks)} blocks, {len(table) + len(data)} bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
