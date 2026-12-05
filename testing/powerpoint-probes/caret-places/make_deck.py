"""Write the caret-places probe deck: one text box per case, named by its case.

    python3 -I make_deck.py <out.pptx> <cases.json>

PowerPoint's own character boxes are read back through AppleScript (the bounds of every
character and every line of a shape's text range) by read_places.applescript, so the deck
holds only the texts and the body properties each case is about: spaces a wrapped line ends
in, stacked (`wordArtVert`, `wordArtVertRtl`) and `mongolianVert` bodies, and paragraphs a
clipped body cuts off.
"""
import json
import sys
from xml.sax.saxutils import escape

from lxml import etree
from pptx import Presentation
from pptx.util import Emu, Pt

A = "http://schemas.openxmlformats.org/drawingml/2006/main"

LATIN = "Arial"
EA = "Malgun Gothic"

# (case, slide, (left, top, width, height) in pt, body attributes, paragraph alignment,
# paragraphs as (text, lang)). Insets are zero so a box's edges are its words' edges.
CASES = [
    # Spaces a wrapped line ends in.
    ("trail_one", 0, (20, 20, 150, 120), {}, "l", [("alpha beta gamma delta", "en-US")]),
    ("trail_three", 0, (200, 20, 150, 120), {}, "l", [("alpha   beta   gamma   delta", "en-US")]),
    ("trail_long", 0, (380, 20, 150, 120), {}, "l", [("alpha" + " " * 40 + "beta", "en-US")]),
    ("trail_ctr", 0, (560, 20, 150, 120), {}, "ctr", [("alpha beta gamma delta", "en-US")]),
    ("trail_r", 0, (20, 180, 150, 120), {}, "r", [("alpha beta gamma delta", "en-US")]),
    ("trail_ko", 0, (200, 180, 150, 120), {}, "l", [("한국어 문장을 편집합니다", "ko-KR")]),
    ("trail_end", 0, (380, 180, 300, 120), {}, "l", [("alpha   ", "en-US"), ("beta", "en-US")]),
    ("trail_vert", 0, (720, 20, 120, 150), {"vert": "vert"}, "l", [("alpha beta gamma delta", "en-US")]),
    ("trail_nowrap", 0, (720, 220, 60, 60), {"wrap": "none"}, "l", [("alpha   ", "en-US")]),
    # Stacked and mongolianVert bodies.
    ("stack_mixed", 1, (20, 20, 60, 300), {"vert": "wordArtVert"}, "l", [("AB가나日本", "ko-KR"), ("C 다", "ko-KR")]),
    ("stack_wrap", 1, (120, 20, 120, 110), {"vert": "wordArtVert"}, "l", [("가나다라마바사아", "ko-KR")]),
    ("stack_rtl", 1, (280, 20, 120, 110), {"vert": "wordArtVertRtl"}, "l", [("가나다라마바사아", "ko-KR")]),
    ("stack_empty", 1, (440, 200, 160, 150), {"vert": "wordArtVert"}, "l", [("가나", "ko-KR"), ("", "ko-KR"), ("다라", "ko-KR")]),
    ("mongol_latin", 1, (440, 20, 120, 150), {"vert": "mongolianVert"}, "l", [("alpha beta gamma delta", "en-US")]),
    ("mongol_ko", 1, (600, 20, 120, 150), {"vert": "mongolianVert"}, "l", [("한국어 문장을", "ko-KR"), ("편집합니다", "ko-KR")]),
    ("vert270_ko", 1, (760, 20, 120, 150), {"vert": "vert270"}, "l", [("한국어 문장을", "ko-KR"), ("편집합니다", "ko-KR")]),
    # Paragraphs a body that does not grow cuts off.
    ("cut_clip", 2, (20, 20, 200, 60), {"vertOverflow": "clip"}, "l", [("first line", "en-US"), ("second line", "en-US"), ("third line", "en-US"), ("fourth line", "en-US")]),
    ("cut_ellipsis", 2, (260, 20, 200, 60), {"vertOverflow": "ellipsis"}, "l", [("first line", "en-US"), ("second line", "en-US"), ("third line", "en-US"), ("fourth line", "en-US")]),
    ("cut_overflow", 2, (500, 20, 200, 60), {}, "l", [("first line", "en-US"), ("second line", "en-US"), ("third line", "en-US"), ("fourth line", "en-US")]),
    ("cut_wrapped", 2, (20, 200, 120, 60), {"vertOverflow": "clip"}, "l", [("one two three four five six seven", "en-US")]),
    ("cut_bottom", 2, (260, 200, 200, 60), {"vertOverflow": "clip", "anchor": "b"}, "l", [("first line", "en-US"), ("second line", "en-US"), ("third line", "en-US"), ("fourth line", "en-US")]),
    ("cut_vert", 2, (500, 200, 60, 200), {"vertOverflow": "clip", "vert": "vert"}, "l", [("first line", "en-US"), ("second line", "en-US"), ("third line", "en-US"), ("fourth line", "en-US")]),
]


def body_xml(attrs, algn, paragraphs):
    base = {"wrap": "square", "lIns": "0", "tIns": "0", "rIns": "0", "bIns": "0", "anchor": "t"}
    base.update(attrs)
    body = " ".join(f'{k}="{v}"' for k, v in base.items())
    paras = "".join(
        f'<a:p><a:pPr algn="{algn}"/><a:r><a:rPr lang="{lang}" sz="2400">'
        f'<a:latin typeface="{LATIN}"/><a:ea typeface="{EA}"/></a:rPr>'
        f"<a:t xml:space=\"preserve\">{escape(text)}</a:t></a:r></a:p>"
        for text, lang in paragraphs
    )
    return f'<p:txBody xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="{A}"><a:bodyPr {body}><a:noAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody>'


def main(out, cases_json):
    prs = Presentation()
    prs.slide_width = Emu(12192000)
    prs.slide_height = Emu(6858000)
    slides = [prs.slides.add_slide(prs.slide_layouts[6]) for _ in range(1 + max(c[1] for c in CASES))]
    for case, slide, (x, y, w, h), attrs, algn, paragraphs in CASES:
        box = slides[slide].shapes.add_textbox(Pt(x), Pt(y), Pt(w), Pt(h))
        box.name = case
        old = box._element.txBody
        old.getparent().replace(old, etree.fromstring(body_xml(attrs, algn, paragraphs)))
    prs.save(out)
    with open(cases_json, "w", encoding="utf-8") as f:
        json.dump(
            [
                {"case": c, "box": list(b), "body": a, "algn": al, "paragraphs": [t for t, _ in p], "langs": [l for _, l in p]}
                for c, _, b, a, al, p in CASES
            ],
            f,
            ensure_ascii=False,
            indent=1,
        )


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
