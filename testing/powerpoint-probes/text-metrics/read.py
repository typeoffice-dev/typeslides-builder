"""Reads what PowerPoint drew for the decks of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz), uharfbuzz and fontTools. Lengths are in points, read from the PDF PowerPoint saved:
each character's origin (`rawdict`), grouped into lines by baseline inside its box.

Kerning: each line's span from its first glyph's origin to its last against the sum of the
face's advances with the `kern` feature off and on (HarfBuzz over the faces PowerPoint draws
with, listed in FACE_FILES), as the fraction of the face's kerning applied, and each pair's mean
step less its unkerned advance in thousandths of the size.
Pitch: each line's baseline below its box's top, and on the page, beside where the rule of
README.md puts it (`predicted`): the baselines a single-spaced stack steps to from an ascender
below the block's top, each drawn on the whole point below the block's top nearest to it (a half
going down the page), and that point drawn on the PDF's grid of 0.24 pt from the page's foot.
Mixed: each line's baseline and the faces the PDF draws it in, beside where each candidate rule
for a line of several faces (`COMBINE`, over each set of `face_sets`) puts it; `predicted` is the
rule of README.md (`RULE`), and `mixed_rules` counts what every candidate misses.
Rounding: the boxes of `rounding.pptx`, `rounding-deep.pptx` and `rounding-pct.pptx` read as `mixed`
(`rounding`, `rounding-deep`, `rounding-pct` and their `_rules`); their rows also hold each line's
offset below the block before it is drawn on its whole point (`offsets`, by the rule of README.md),
which a row is given whenever its deck is read. Every prediction lays a stated line spacing out at
the whole percent PowerPoint holds it to (`held_percent`).
Breaks: the boxes of `breaks.pptx` read as `mixed` (`breaks`, `breaks_rules`), with one candidate
more, `old-lift`: the lift for a break in another face that commit 500ea2a removed. Every face's
vertical metrics come from its tables (fontTools) and are written under `faces`.
"""

import collections
import json
import math
import os
import sys
import unicodedata

import fitz
import uharfbuzz as hb
from fontTools.ttLib import TTFont

DECKS, OUT, DEST = sys.argv[1:4]
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))
DFONTS = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts"
LIBRARY = os.path.expanduser("~/Library/Fonts")
FACE_FILES = {
    "calibri": (os.path.join(DFONTS, "calibri.ttf"), 0),
    "noto-sans-kr": (os.path.join(LIBRARY, "NotoSansCJK.ttc"), 26),
    "noto-serif-kr": (os.path.join(LIBRARY, "NotoSerifCJK.ttc"), 11),
    "yu-gothic": (os.path.join(DFONTS, "YuGothR.ttc"), 0),
    "noto-sans": (os.path.join(LIBRARY, "NotoSans-Regular.ttf"), 0),
    "meiryo": (os.path.join(DFONTS, "meiryo.ttc"), 0),
    "arial": (os.path.join(DFONTS, "arial.ttf"), 0),
    "malgun-gothic": (os.path.join(DFONTS, "malgun.ttf"), 0),
    "verdana": (os.path.join(DFONTS, "verdana.ttf"), 0),
    "microsoft-jhenghei": (os.path.join(DFONTS, "MSJH.ttf"), 0),
    "microsoft-yahei": (os.path.join(DFONTS, "msyh.ttc"), 0),
}
_fonts = {}


def hb_font(face):
    if face not in _fonts:
        path, index = FACE_FILES[face]
        hb_face = hb.Face(hb.Blob.from_file_path(path), index)
        _fonts[face] = (hb.Font(hb_face), hb_face.upem)
    return _fonts[face]


def advances(face, text, kern):
    font, upem = hb_font(face)
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf, {"kern": kern})
    assert len(buf.glyph_positions) == len(text), text
    return [p.x_advance / upem for p in buf.glyph_positions]


def page(name, slide):
    pages = json.load(open(os.path.join(OUT, name, "reference.json")))["pages"]
    return fitz.open(os.path.join(OUT, name, "deck.pdf"))[pages.index(slide)]


def chars(pg):
    out = []
    for b in pg.get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                for c in s["chars"]:
                    if c["c"].strip():
                        out.append({"c": c["c"], "x": c["origin"][0], "y": c["origin"][1], "font": s["font"], "size": s["size"]})
    return out


def lines_in(all_chars, bx):
    inside = [c for c in all_chars if bx["x"] - 1 <= c["x"] <= bx["x"] + bx["w"] + 1 and bx["y"] <= c["y"] <= bx["y"] + bx["h"] + 1]
    inside.sort(key=lambda c: (round(c["y"], 1), c["x"]))
    lines = []
    for c in inside:
        if lines and abs(lines[-1][0]["y"] - c["y"]) < 0.2:
            lines[-1].append(c)
        else:
            lines.append([c])
    return [sorted(ln, key=lambda c: c["x"]) for ln in lines]


def rendered(name):
    return os.path.exists(os.path.join(OUT, name, "deck.pdf"))


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}
pages = {}


def page_chars(name, slide):
    if (name, slide) not in pages:
        pages[(name, slide)] = chars(page(name, slide))
    return pages[(name, slide)]


for deck in [n for n in ("kerning", "kerning-faces") if rendered(n)]:
    rows = []
    for bx in BOXES[deck]:
        face, cls, size, arm = bx["label"].split("/")
        drawn = lines_in(page_chars(deck, bx["slide"]), bx)
        assert len(drawn) == len(bx["lines"]), (bx["label"], len(drawn))
        for spec, ln in zip(bx["lines"], drawn):
            # The PDF maps some ideographs to their Kangxi radicals (文 as U+2F42).
            text = spec["text"]
            assert unicodedata.normalize("NFKC", "".join(c["c"] for c in ln)) == text, (bx["label"], ln)
            size = spec["size"]
            xs = [c["x"] for c in ln]
            off, on = advances(face, text, False), advances(face, text, True)
            span = xs[-1] - xs[0]
            span_off, span_on = sum(off[:-1]) * size, sum(on[:-1]) * size
            pairs = collections.defaultdict(list)
            for i in range(len(text) - 1):
                pairs[text[i:i + 2]].append(((xs[i + 1] - xs[i]) / size - off[i], on[i] - off[i]))
            kerned_pairs = {p: {"measured": round(1000 * sum(m for m, _ in v) / len(v), 1), "face": round(1000 * v[0][1], 1), "n": len(v)}
                            for p, v in pairs.items() if abs(v[0][1]) > 1e-9}
            rows.append({
                "face": face, "class": cls, "size": size, "arm": arm, "lang": spec["lang"],
                "pdf_font": sorted({c["font"] for c in ln}),
                "span": round(span, 3), "span_unkerned": round(span_off, 3), "span_kerned": round(span_on, 3),
                "kern_applied": round((span_off - span) / (span_off - span_on), 3) if span_off != span_on else None,
                "unkerned_pairs_off_by": round(1000 * max((abs((xs[i + 1] - xs[i]) / size - off[i]) for i in range(len(text) - 1)
                                                          if abs(on[i] - off[i]) < 1e-9), default=0.0), 1),
                "kerned_pairs": kerned_pairs,
                "x": [round(x, 3) for x in xs],
            })
    readings[deck] = rows

# Every face the decks name, by family: its file in PowerPoint's fonts or the user's, and its
# vertical metrics (written to readings.json under `faces`).
FAMILY_FILES = {
    "Calibri": FACE_FILES["calibri"], "Arial": FACE_FILES["arial"], "Malgun Gothic": FACE_FILES["malgun-gothic"],
    "Meiryo": FACE_FILES["meiryo"], "Yu Gothic": FACE_FILES["yu-gothic"], "Noto Sans CJK KR": FACE_FILES["noto-sans-kr"],
    "Noto Sans": FACE_FILES["noto-sans"], "Microsoft JhengHei": FACE_FILES["microsoft-jhenghei"],
    "Microsoft YaHei": FACE_FILES["microsoft-yahei"],
}


def face_metrics(family):
    path, index = FAMILY_FILES[family]
    font = TTFont(path, fontNumber=index, lazy=True)
    hhea, os2 = font["hhea"], font["OS/2"]
    return {
        "file": os.path.basename(path), "index": index, "postscript": font["name"].getDebugName(6),
        "units_per_em": font["head"].unitsPerEm,
        "hhea": [hhea.ascent, -hhea.descent, hhea.lineGap],
        "typo": [os2.sTypoAscender, -os2.sTypoDescender, os2.sTypoLineGap],
        "win": [os2.usWinAscent, os2.usWinDescent, 0],
        "use_typo_metrics": bool(os2.fsSelection & 0x80),
    }


FACES = {family: face_metrics(family) for family in FAMILY_FILES}
BY_POSTSCRIPT = {m["postscript"]: family for family, m in FACES.items()}
for m in FACES.values():
    for table in ("hhea", "typo", "win"):
        a, d, _ = m[table]
        m[f"share_{table}"] = round(1.2 * a / (a + d), 6)


def share(family, table="win"):
    """The face's share of a single line (1.2 of the size) above the baseline: its ascent over
    its ascent and descent in `table` (`auto`: OS/2 typo where USE_TYPO_METRICS is set, else win)."""
    m = FACES[family]
    if table == "auto":
        table = "typo" if m["use_typo_metrics"] else "win"
    a, d, _ = m[table]
    return 1.2 * a / (a + d)


def max_shares(faces, table="win"):
    """The rule of README.md: each face's single line split at its own share, the line taking the
    largest part above and the largest below, and its share the first over their sum."""
    above = max(share(f, table) for f in faces)
    below = max(1.2 - share(f, table) for f in faces)
    return 1.2 * above / (above + below)


def raw_max(faces):
    """The largest win ascent and win descent of `faces` in em, as a share of 1.2."""
    a = max(FACES[f]["win"][0] / FACES[f]["units_per_em"] for f in faces)
    d = max(FACES[f]["win"][1] / FACES[f]["units_per_em"] for f in faces)
    return 1.2 * a / (a + d)


def quarter(own, faces):
    """`own`'s share moved a quarter of the way toward the highest other share and two thirds
    toward the lowest (each face's share as `share(.., "auto")` gives it)."""
    mine = share(own, "auto")
    hi = max([mine] + [share(f, "auto") for f in faces])
    lo = min([mine] + [share(f, "auto") for f in faces])
    return mine + (hi - mine) * 0.25 + (lo - mine) * 2 / 3


ASCENDER = {"calibri": share("Calibri"), "noto-sans-kr": share("Noto Sans CJK KR")}
# A line of Han letters whose run names Calibri as its Latin face and Noto Sans CJK KR as its East
# Asian face (README.md, `Mixed faces`).
CALIBRI_HAN = max_shares(["Calibri", "Noto Sans CJK KR"])
PAGE_H = 540.0


def below_baseline(size, ratio, pitch):
    """crates/typecore-text below_baseline_pt: the part of a line's box below its baseline."""
    single, descent, quarter_pitch = 1.2 * size, size * (1.2 - ratio), 0.25 * pitch
    spaced = max(quarter_pitch, descent + 0.25 * (pitch - single))
    if pitch <= single + 1e-9:
        return min(descent, spaced)
    return descent if descent >= quarter_pitch else spaced


def whole_point(offset):
    """crates/typecore-font baseline_on_whole_point_pt: held to the hundredth (half up), then the
    nearest whole point, a half going down the block."""
    return math.floor(math.floor(offset * 100 + 0.5) / 100 + 0.5)


def held_percent(pct):
    """The line spacing PowerPoint lays out for a stated percent: the nearest whole percent, a half
    going up (README.md, `Line spacing`)."""
    return math.floor(pct + 0.5)


def stepped_offsets(size, pct, ratios):
    """Each baseline of a stack of lines at `ratios` below the block's top, before it is drawn on
    its whole point; `pct`, the stated line spacing."""
    pitch = held_percent(pct) / 100 * size * 1.2
    stepped = [pitch - below_baseline(size, ratios[0], pitch)]
    for prev, ratio in zip(ratios, ratios[1:]):
        stepped.append(stepped[-1] + below_baseline(size, prev, pitch) + pitch - below_baseline(size, ratio, pitch))
    return stepped


def on_page(top, size, pct, ratios, lifts=None):
    """Each baseline of a stack of lines at `ratios` on the page, as the PDF states it; `lifts`, how
    far each line stands above that place before it is drawn on its whole point."""
    stepped = stepped_offsets(size, pct, ratios)
    lifts = lifts or [0.0] * len(stepped)
    drawn = [top + whole_point(b - lift) for b, lift in zip(stepped, lifts)]
    return [round(PAGE_H - math.floor((PAGE_H - y) / 0.24 + 0.5 + 1e-9) * 0.24, 3) for y in drawn]


def predicted(label, top, count):
    parts = label.split("/")
    if parts[0] == "scripts":
        size, pct, top = int(parts[1]), 100, top + 3.6
        ratios = [ASCENDER["calibri"]] + [CALIBRI_HAN] * (count - 1)
    elif parts[0] == "han-calibri":
        size, pct = int(parts[2]), 100
        ratios = [CALIBRI_HAN] * count
        if parts[3] == "after-calibri":
            ratios[0] = ASCENDER["calibri"]
    else:
        size, pct = int(parts[2]), int(parts[1])
        ratios = [ASCENDER[parts[0]]] * count
    return on_page(top, size, pct, ratios)


if rendered("pitch"):
    rows = []
    for bx in BOXES["pitch"]:
        drawn = lines_in(page_chars("pitch", bx["slide"]), bx)
        baselines = [ln[0]["y"] for ln in drawn]
        rows.append({
            "box": bx["label"], "top": round(bx["y"], 4),
            "baselines": [round(b - bx["y"], 3) for b in baselines],
            "page_baselines": [round(b, 3) for b in baselines],
            "steps": [round(b - a, 3) for a, b in zip(baselines, baselines[1:])],
            "texts": ["".join(c["c"] for c in ln) for ln in drawn],
            "pdf_font": sorted({c["font"] for ln in drawn for c in ln}),
            "predicted": predicted(bx["label"], bx["y"], len(baselines)),
        })
        rows[-1]["mispredicted"] = [k + 1 for k, (a, b) in enumerate(zip(rows[-1]["predicted"], rows[-1]["page_baselines"]))
                                    if abs(a - b) > 0.005]
    readings["pitch"] = rows
    print("pitch: baselines", sum(len(r["baselines"]) for r in rows), "mispredicted",
          sum(len(r["mispredicted"]) for r in rows), [(r["box"], r["mispredicted"]) for r in rows if r["mispredicted"]])



def face_sets(spec, drawn):
    """The faces a line could take its share from: those its glyphs are drawn in (`drawn`, from the
    PDF); those plus the Latin face of the mark that ends the line (the paragraph mark or the
    `<a:br>`, none for a wrapped line); those plus both faces of that mark; those plus each run's
    Latin face; and every face its runs name with the drawn ones."""
    mark = spec["mark"] or {}
    return {
        "drawn": sorted(set(drawn)),
        "drawn+mark": sorted(set(drawn) | ({mark["latin"]} if mark else set())),
        "drawn+mark-faces": sorted(set(drawn) | set(mark.values())),
        "drawn+latin": sorted(set(drawn) | {r["latin"] for r in spec["runs"]}),
        "named": sorted({f for r in spec["runs"] for f in (r["latin"], r["ea"])} | set(drawn)),
    }


# Candidate rules: how the faces of a line give its share, over which faces.
COMBINE = {
    "max-shares": lambda own, faces: max_shares(faces),
    "max-shares-auto": lambda own, faces: max_shares(faces, "auto"),
    "max-shares-hhea": lambda own, faces: max_shares(faces, "hhea"),
    "raw-max": lambda own, faces: raw_max(faces),
    "quarter": lambda own, faces: quarter(own, faces),
    "latin-face": lambda own, faces: share(own, "auto"),
}
RULE = ("max-shares-auto", "drawn+mark")


def old_lifts(bx, owns, count):
    """The lifts the rule 500ea2a removed puts on the lines of a `breaks` box: a line ended by a
    break in another face stands above where its text's share puts it by the size times the text's
    share less the break's share moved toward it (two thirds of the way when the text's share is the
    lower, a quarter when it is the higher); the first line of the box at up to 100 %, a later line
    at 100 % only. Every other line, and the lines after a lifted one, keep their places."""
    lifts = [0.0] * count
    if "break_face" not in bx or bx["break_face"] == bx["text_face"]:
        return lifts
    text, pivot = share(bx["text_face"], "auto"), share(bx["break_face"], "auto")
    slope = 2 / 3 if text < pivot else 0.25
    lift = bx["lines"][0]["size"] * (text - (pivot + (text - pivot) * slope))
    for k, spec in enumerate(bx["lines"]):
        if spec["ends"] == "break" and (bx["spacing"] <= 100 if k == 0 else bx["spacing"] == 100):
            lifts[k] = lift
    return lifts


for deck in [n for n in ("mixed", "breaks", "rounding", "rounding-deep", "rounding-pct") if rendered(n)]:
    rows, tally = [], collections.defaultdict(lambda: [0, 0, []])
    for bx in BOXES[deck]:
        drawn = lines_in(page_chars(deck, bx["slide"]), bx)
        assert len(drawn) == len(bx["lines"]), (bx["label"], len(drawn))
        texts = [unicodedata.normalize("NFKC", "".join(c["c"] for c in ln)) for ln in drawn]
        assert texts == [spec["text"] for spec in bx["lines"]], (bx["label"], texts)
        fonts = [sorted({BY_POSTSCRIPT.get(c["font"], c["font"]) for c in ln}) for ln in drawn]
        unknown = {f for line in fonts for f in line if f not in FACES}
        assert not unknown, (bx["label"], unknown)
        baselines = [ln[0]["y"] for ln in drawn]
        size = bx["lines"][0]["size"]
        sets = [face_sets(spec, f) for spec, f in zip(bx["lines"], fonts)]
        owns = [spec["runs"][0]["latin"] for spec in bx["lines"]]
        by_rule = {}
        for combine, fn in COMBINE.items():
            for faces in ("drawn", "drawn+mark", "drawn+mark-faces", "drawn+latin", "named"):
                ratios = [fn(own, st[faces]) for own, st in zip(owns, sets)]
                pred = on_page(bx["y"], size, bx["spacing"], ratios)
                missed = [k + 1 for k, (a, b) in enumerate(zip(pred, baselines)) if abs(a - b) > 0.005]
                rule = f"{combine}/{faces}"
                by_rule[rule] = (pred, missed, ratios)
                tally[rule][0] += len(baselines)
                tally[rule][1] += len(missed)
                if missed:
                    tally[rule][2].append(bx["label"])
        if deck == "breaks":
            ratios = [share(own, "auto") for own in owns]
            pred = on_page(bx["y"], size, bx["spacing"], ratios, old_lifts(bx, owns, len(baselines)))
            missed = [k + 1 for k, (a, b) in enumerate(zip(pred, baselines)) if abs(a - b) > 0.005]
            by_rule["old-lift"] = (pred, missed, ratios)
            tally["old-lift"][0] += len(baselines)
            tally["old-lift"][1] += len(missed)
            if missed:
                tally["old-lift"][2].append(bx["label"])
        pred, missed, ratios = by_rule["/".join(RULE)]
        rows.append({
            "box": bx["label"], "top": round(bx["y"], 4), "spacing": bx["spacing"], "size": size,
            "baselines": [round(b - bx["y"], 3) for b in baselines],
            "whole_points": [round(b - bx["y"]) for b in baselines],
            "page_baselines": [round(b, 3) for b in baselines],
            "texts": texts, "drawn_faces": fonts, "faces": [st["drawn+mark"] for st in sets],
            "share": [round(r, 5) for r in ratios], "predicted": pred, "mispredicted": missed,
            "offsets": [round(o, 6) for o in stepped_offsets(size, bx["spacing"], ratios)],
            "missed_by_rule": {rule: v[1] for rule, v in by_rule.items() if v[1]},
        })
    readings[deck] = rows
    readings[f"{deck}_rules"] = {rule: {"baselines": n, "missed": m, "boxes_missed": boxes}
                                 for rule, (n, m, boxes) in sorted(tally.items(), key=lambda kv: kv[1][1])}
    for rule, (n, m, boxes) in sorted(tally.items(), key=lambda kv: kv[1][1]):
        print(f"{deck} {rule}: {m} of {n} missed in {len(boxes)} boxes", boxes[:4])

readings["faces"] = FACES
json.dump(readings, open(DEST, "w"), ensure_ascii=False, indent=1)
print("readings:", ", ".join(f"{k} {len(v)}" for k, v in readings.items()))
