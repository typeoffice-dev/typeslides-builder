"""Write the text-fit probe deck: text boxes whose width sits just around one line's width.

    python3 -I make_cases.py <font.ttf> <family> <out.pptx> <manifest.json>

One slide per (text, size). Every box holds one line of `text` with no insets and wraps
(`wrap="square"`); the boxes differ only in width, set around the line's width on
PowerPoint's advance grid: each glyph's advance at the size, put on the nearest 1/8 pt
and summed (`typecore_font::shaping::snap_advance_px`). The texts have no kerned
pair, so that sum is the whole line. A box name is `<offset>`: the width less the
line's width, in EMU, so a box named `-1` is one EMU under it and `+0.5` is the line's
width rounded up to the next whole EMU. PowerPoint's own width of the line is read back
with the line count, so a case whose prediction is off says so.
"""
import json
import math
import sys

from fontTools.ttLib import TTFont
from lxml import etree
from pptx import Presentation
from pptx.oxml.ns import qn
from pptx.util import Emu

EMU_PER_PT = 12700
GRID_PT = 1 / 8
TEXTS = ["12345 67890", "1234 5678 9"]
SIZES_PT = [18, 19, 21, 24]


def line_width_eighths(font, text, size_pt):
    cmap = font.getBestCmap()
    hmtx = font["hmtx"]
    upm = font["head"].unitsPerEm
    eighths = 0
    for ch in text:
        advance = hmtx[cmap[ord(ch)]][0]
        eighths += round(advance * size_pt / upm / GRID_PT)
    return eighths


def offsets(width_emu):
    """Box widths around `width_emu` (which may end in half an EMU), as (name, cx)."""
    floor, ceil = math.floor(width_emu), math.ceil(width_emu)
    cases = [
        ("-1587", floor - 1587),
        ("-794", floor - 794),
        ("-2", floor - 2),
        ("-1", floor - 1),
        ("-0.5" if floor != width_emu else "+0", floor),
        ("+0.5" if ceil != width_emu else "+0", ceil),
        ("+1", ceil + 1),
        ("+2", ceil + 2),
        ("+794", ceil + 794),
    ]
    seen, out = set(), []
    for name, cx in cases:
        if cx not in seen:
            seen.add(cx)
            out.append((name, cx))
    return out


def text_box(slide, name, cx, top, text, size_pt, family):
    shape = slide.shapes.add_textbox(Emu(457200), Emu(top), Emu(cx), Emu(2 * size_pt * EMU_PER_PT * 2))
    shape.name = name
    body = shape.text_frame._txBody
    body_pr = body.find(qn("a:bodyPr"))
    for child in list(body_pr):
        body_pr.remove(child)
    for attr, value in (("wrap", "square"), ("lIns", "0"), ("tIns", "0"), ("rIns", "0"), ("bIns", "0")):
        body_pr.set(attr, value)
    etree.SubElement(body_pr, qn("a:noAutofit"))
    paragraph = shape.text_frame.paragraphs[0]
    run = paragraph.add_run()
    run.text = text
    r_pr = run._r.get_or_add_rPr()
    r_pr.set("lang", "en-US")
    r_pr.set("sz", str(size_pt * 100))
    latin = etree.SubElement(r_pr, qn("a:latin"))
    latin.set("typeface", family)


def main():
    font_path, family, out, manifest_path = sys.argv[1:5]
    font = TTFont(font_path)
    prs = Presentation()
    prs.slide_width = Emu(12192000)
    prs.slide_height = Emu(6858000)
    manifest = []
    for text in TEXTS:
        for size_pt in SIZES_PT:
            eighths = line_width_eighths(font, text, size_pt)
            width_emu = eighths * GRID_PT * EMU_PER_PT
            slide = prs.slides.add_slide(prs.slide_layouts[6])
            top = 228600
            cases = offsets(width_emu)
            for name, cx in cases:
                text_box(slide, name, cx, top, text, size_pt, family)
                top += int(size_pt * EMU_PER_PT * 2.6)
            manifest.append(
                {
                    "text": text,
                    "size_pt": size_pt,
                    "line_eighths": eighths,
                    "line_emu": width_emu,
                    "cases": [{"name": n, "cx": cx} for n, cx in cases],
                }
            )
    prs.save(out)
    with open(manifest_path, "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
