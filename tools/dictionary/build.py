#!/usr/bin/env python3
"""Builds assets/dictionary/english.dict from two free dictionaries.

    build.py WORDNET.zip SIMPLE.jsonl.gz OUT

WORDNET is the JSON edition of Open English WordNet:
    https://github.com/globalwordnet/english-wordnet/releases
SIMPLE is Simple English Wiktionary, as extracted by Wiktextract:
    https://kaikki.org/simplewiktionary/rawdata.html

WordNet has only nouns, verbs, adjectives and adverbs. Wiktionary adds the small words: "whom", "upon", "because".

The file is sorted records in compressed blocks, so a lookup reads one block:
    "KUIWIDICT1\\n", block count (u32), then for each block its offset, packed and full sizes (u32), and first key
    (u16 length, then UTF-8), then the blocks. All little-endian. Offsets count from the end of this table.
A record is key TAB word TAB body NEWLINE. A body is lines parted by "|", told apart by their first letter:
    # part of speech   / pronunciation   - definition   > example   = similar words   @ see this word instead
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


def main(wordnet_file, simple_file, out):
    words, forms = defaultdict(list), defaultdict(set)
    wordnet(wordnet_file, words, forms)
    simple(simple_file, words, forms)
    records = [(key(w), w, "|".join(bodies)) for w, bodies in words.items()]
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
