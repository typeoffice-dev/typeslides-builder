"""Writes the decks the on-screen readings drive, one per reading, into <out-dir>.

Every slide carries two magenta markers (named MarkTL and MarkBR) at known slide positions;
drive.py finds them in a capture of the document window and maps slide inches to screen
points from them, so no reading depends on the window's place, size or zoom.

Usage: python3 -I make_decks.py <out-dir>
"""

import sys

from pptx import Presentation
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Inches, Pt

# Marker squares: top-left corner inches and side.
MARKERS = {"MarkTL": (0.2, 0.2), "MarkBR": (12.8, 7.0)}
MARK_SIDE = 0.3


def new_slide():
    prs = Presentation()
    prs.slide_width = Inches(13.333)
    prs.slide_height = Inches(7.5)
    slide = prs.slides.add_slide(prs.slide_layouts[6])
    for name, (x, y) in MARKERS.items():
        m = shape(slide, MSO_SHAPE.RECTANGLE, name, x, y, MARK_SIDE, MARK_SIDE)
        fill(m, "FF00FF")
        m.line.fill.background()
    return prs, slide


def shape(slide, kind, name, x, y, w, h):
    sh = slide.shapes.add_shape(kind, Inches(x), Inches(y), Inches(w), Inches(h))
    sh.name = name
    style = sh._element.find(qn("p:style"))
    if style is not None:
        sh._element.remove(style)
    return sh


def fill(sh, rgb):
    sh.fill.solid()
    sh.fill.fore_color.rgb = RGBColor.from_string(rgb)


def outline(sh, rgb, width_pt):
    sh.line.color.rgb = RGBColor.from_string(rgb)
    sh.line.width = Pt(width_pt)


def textbox(slide, name, x, y, w, h, text, size_pt):
    tb = slide.shapes.add_textbox(Inches(x), Inches(y), Inches(w), Inches(h))
    tb.name = name
    tf = tb.text_frame
    tf.word_wrap = True
    tf.text = text
    for run in tf.paragraphs[0].runs:
        run.font.size = Pt(size_pt)
        run.font.color.rgb = RGBColor(0, 0, 0)
    # No autofit, so the box keeps the size written and the wrap stays where it was read.
    body = tb._element.find(qn("p:txBody")).find(qn("a:bodyPr"))
    for child in list(body):
        body.remove(child)
    return tb


def backspace():
    prs, slide = new_slide()
    textbox(slide, "Hangul", 2, 2, 6, 1.5, "한글", 40)
    return prs


def end_key():
    prs, slide = new_slide()
    # A 3 in box at 28 pt wraps this paragraph after a space; the first line ends in it.
    textbox(slide, "Wrapped", 2, 2, 3, 3, "alpha beta gamma delta epsilon zeta", 28)
    return prs


def overlap():
    prs, slide = new_slide()
    a = shape(slide, MSO_SHAPE.RECTANGLE, "Filled", 2, 1.5, 4, 3)
    fill(a, "4472C4")
    outline(a, "1F3864", 1)
    b = shape(slide, MSO_SHAPE.RECTANGLE, "NoFill", 4, 2.5, 4, 3)
    b.fill.background()
    outline(b, "C00000", 3)
    textbox(slide, "TextOnly", 5, 3.5, 5, 2.5, "Text only", 28)
    return prs


def adjust():
    prs, slide = new_slide()
    rr = shape(slide, MSO_SHAPE.ROUNDED_RECTANGLE, "Rounded", 3, 2, 4, 3)
    fill(rr, "70AD47")
    return prs


def flipv():
    prs, slide = new_slide()
    tri = shape(slide, MSO_SHAPE.ISOSCELES_TRIANGLE, "Flipped", 4, 2, 4, 3)
    fill(tri, "ED7D31")
    tri._element.spPr.find(qn("a:xfrm")).set("flipV", "1")
    return prs


def group():
    prs, slide = new_slide()
    grp = slide.shapes.add_group_shape()
    grp.name = "Grp"
    m1 = grp.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(3), Inches(2), Inches(3), Inches(2))
    m1.name = "Member1"
    m2 = grp.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(7), Inches(3.5), Inches(3), Inches(2))
    m2.name = "Member2"
    for m, rgb in ((m1, "5B9BD5"), (m2, "FFC000")):
        style = m._element.find(qn("p:style"))
        if style is not None:
            m._element.remove(style)
        fill(m, rgb)
    return prs


DECKS = {
    "sr-backspace": backspace,
    "sr-end-key": end_key,
    "sr-overlap": overlap,
    "sr-adjust": adjust,
    "sr-flipv": flipv,
    "sr-group": group,
}


def main():
    out = sys.argv[1]
    for name, build in DECKS.items():
        build().save(f"{out}/{name}.pptx")


if __name__ == "__main__":
    main()
