"""Write the bottom-clip probe deck: bodies that do not grow, cut by `vertOverflow`, their
paragraphs one line each, at several anchors, overflow amounts and directions.

    python3 -I make_deck.py <out.pptx> <cases.json>

Each paragraph's first word is the case's code and the paragraph's number (`a1`, `a2`, ...), so
a word of the rendered page names its paragraph. `cases.json` lists every case in the format
`caret-places/read.py` reads, with the slide besides, so the same deck is read twice: the lines
and characters PowerPoint's text ranges report (`caret-places/read_places.applescript`) and the
page it draws (`testing/reference render`, read by `read.py`).

The deck is written over `kinsoku-strict.pptx`'s masters (read from the last commit that holds it).
"""
import json
import os
import sys
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/kinsoku-strict.pptx"
EMU_PER_PT = 12700
LATIN = "Arial"
CLIP_B = {"vertOverflow": "clip", "anchor": "b"}
WRAPPED = "{code}1 two three four five six seven eight nine ten"


# A horizontal frame is 200 pt wide and holds two 28.8 pt lines (Arial 24 pt) in 60 pt; the
# paragraphs overflow it by one to four lines, and by a fraction of a line (85 pt holds two
# whole lines and 27.4 pt of the third's 28.8).
def horz(code, slot, h, attrs, paragraphs, text=None):
    col, row = slot % 3, slot // 3
    return (code, (10 + 240 * col, 200 + 200 * row, 200, h), attrs, paragraphs, text)


def turned(code, slot, w, attrs, paragraphs):
    col, row = slot % 4, slot // 4
    return (code, (40 + 150 * col, 100 + 220 * row, w, 160), attrs, paragraphs, None)


# One list per slide.
SLIDES = [
    # Bottom-anchored and clipped, overflowing by one to four lines and by a fraction of one.
    [
        horz("a", 0, 60, CLIP_B, 3),
        horz("b", 1, 60, CLIP_B, 4),
        horz("c", 2, 60, CLIP_B, 5),
        horz("d", 3, 60, CLIP_B, 6),
        horz("e", 4, 70, CLIP_B, 4),
        horz("f", 5, 85, CLIP_B, 3),
    ],
    # A wrapped paragraph, an ellipsis, and fitting bodies.
    [
        horz("g", 0, 60, CLIP_B, 1, WRAPPED),
        horz("h", 1, 60, {"vertOverflow": "ellipsis", "anchor": "b"}, 4),
        horz("o", 2, 60, CLIP_B, 2),
        horz("p", 3, 100, CLIP_B, 3),
    ],
    # The same bodies anchored at the top and the middle, and overflowing.
    [
        horz("i", 0, 60, {"vertOverflow": "clip", "anchor": "t"}, 4),
        horz("j", 1, 60, {"vertOverflow": "clip", "anchor": "ctr"}, 4),
        horz("k", 2, 60, {"vertOverflow": "overflow", "anchor": "b"}, 4),
        horz("l", 3, 60, {"vertOverflow": "overflow", "anchor": "ctr"}, 4),
        horz("m", 4, 60, {"vertOverflow": "clip", "anchor": "ctr"}, 5),
        horz("n", 5, 60, {"vertOverflow": "ellipsis", "anchor": "ctr"}, 4),
    ],
    # Turned bodies: the lines run down columns, the anchor picks the side.
    [
        turned("q", 0, 60, {"vertOverflow": "clip", "anchor": "b", "vert": "vert"}, 4),
        turned("r", 1, 60, {"vertOverflow": "clip", "anchor": "t", "vert": "vert"}, 4),
        turned("s", 2, 60, {"vertOverflow": "clip", "anchor": "ctr", "vert": "vert"}, 4),
        turned("t", 3, 60, {"vertOverflow": "overflow", "anchor": "b", "vert": "vert"}, 4),
        turned("u", 4, 60, {"vertOverflow": "clip", "anchor": "b", "vert": "vert270"}, 4),
        turned("v", 5, 60, {"vertOverflow": "clip", "anchor": "t", "vert": "vert270"}, 4),
        turned("w", 6, 85, {"vertOverflow": "clip", "anchor": "b", "vert": "vert"}, 3),
        turned("x", 7, 60, {"vertOverflow": "clip", "anchor": "b", "vert": "eaVert"}, 4),
    ],
]


def paragraph_texts(code, count, text):
    if text:
        return [text.format(code=code)]
    return [f"{code}{i} line" for i in range(1, count + 1)]


def shape(number, code, box, attrs, paragraphs):
    e = lambda v: round(v * EMU_PER_PT)  # noqa: E731
    base = {"wrap": "square", "lIns": "0", "tIns": "0", "rIns": "0", "bIns": "0", "anchor": "t"}
    base.update(attrs)
    body = " ".join(f'{k}="{v}"' for k, v in base.items())
    paras = "".join(
        '<a:p><a:pPr algn="l"/><a:r><a:rPr lang="en-US" sz="2400">'
        f'<a:latin typeface="{LATIN}"/></a:rPr><a:t>{escape(t)}</a:t></a:r></a:p>'
        for t in paragraphs
    )
    x, y, w, h = box
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{number + 10}" name="{code}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f"<p:txBody><a:bodyPr {body}><a:noAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"
    )


def slide(shapes):
    xml = (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f"<p:grpSpPr/>{''.join(shapes)}</p:spTree></p:cSld></p:sld>"
    )
    return Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))


def main(out, cases_json):
    slides, listed, number = [], [], 0
    for index, cases in enumerate(SLIDES):
        shapes = []
        for code, box, attrs, count, text in cases:
            paragraphs = paragraph_texts(code, count, text)
            number += 1
            shapes.append(shape(number, code, box, attrs, paragraphs))
            listed.append(
                {
                    "case": code,
                    "slide": index,
                    "box": list(box),
                    "body": attrs,
                    "algn": "l",
                    "paragraphs": paragraphs,
                }
            )
        slides.append(slide(shapes))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), out, slides)
    with open(cases_json, "w", encoding="utf-8") as f:
        json.dump(listed, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
