"""Writes the probe deck for black-and-white and greyscale display: what each `bwMode` value
(a:ST_BlackWhiteMode) makes of a shape's fill, line and text, and of a picture, when PowerPoint
shows the slides in black and white.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/bw.pptx and <out dir>/cases.json. Each slide holds one item per mode, in the
order of MODES, on a 4 by 3 grid (the last cell holds an item stating no bwMode):
- slide 1: a rectangle filled ED7D31 with a 6 pt 4472C4 line and the bold text "Ag" in 70AD47;
- slide 2: a rectangle filled with a linear gradient from C00000 to 0070C0, no line, the text in
  FFC000;
- slide 3: a picture of four quadrants (DC1E1E, 1EB43C, 1E3CDC, FFFFFF);
- slide 4: the slide 1 rectangles over a background filled 5B9BD5 whose p:bg states no bwMode;
- slide 5: rectangles filled with the theme's accent colours 1 to 6 (schemeClr), no line, no
  text, every one stating `gray`, then each light and dark grey 10 % steps (srgbClr 000000 to
  FFFFFF) stating `blackWhite`, to read the grey formula and the black-and-white threshold;
- slides 6 and 7: per mode (the first eleven, in MODES order, six rows a column) four rectangles
  whose 9 pt line (slide 6, white fill) or fill (slide 7, no line) is FF0000, 00B050, FFFFFF and
  000000.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"

MODES = ["clr", "auto", "gray", "ltGray", "invGray", "grayWhite", "blackGray", "blackWhite",
         "black", "white", "hidden", None]


def cell(i):
    """The box of grid cell `i` in points."""
    return (20 + (i % 4) * 172, 20 + (i // 4) * 168, 150, 130)


def attr(mode):
    return f' bwMode="{mode}"' if mode else ""


def rect(sid, box, mode, fill, line, text):
    body = (f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r>'
            f'<a:rPr lang="en-US" sz="4000" b="1"><a:solidFill><a:srgbClr val="{text}"/></a:solidFill>'
            f'</a:rPr><a:t>Ag</a:t></a:r></a:p></p:txBody>') if text else ""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Mode {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr{attr(mode)}>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}{line}'
            f'</p:spPr>{body}</p:sp>')


SOLID = '<a:solidFill><a:srgbClr val="ED7D31"/></a:solidFill>'
LINE = '<a:ln w="76200"><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></a:ln>'
NO_LINE = "<a:ln><a:noFill/></a:ln>"
GRADIENT = ('<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs>'
            '<a:gs pos="100000"><a:srgbClr val="0070C0"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>')
QUADS = png(64, 64, lambda x, y: [(220, 30, 30), (30, 180, 60), (30, 60, 220), (255, 255, 255)][(x >= 32) + 2 * (y >= 32)])
RELS = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                     ("rId3", IMAGE_REL, "../media/quads.png"))


def picture(sid, box, mode):
    return (f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="Picture {sid}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr{attr(mode)}>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')


SLIDES = ["solid fill, line, text", "gradient fill, text", "picture",
          "solid on a coloured background", "accent greys and grey steps",
          "line colours per mode", "fill colours per mode"]


solid = "".join(rect(i + 2, cell(i), m, SOLID, LINE, "70AD47") for i, m in enumerate(MODES))
gradient = "".join(rect(i + 2, cell(i), m, GRADIENT, NO_LINE, "FFC000") for i, m in enumerate(MODES))
pictures = "".join(picture(i + 2, cell(i), m) for i, m in enumerate(MODES))
BG = '<p:bg><p:bgPr><a:solidFill><a:srgbClr val="5B9BD5"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'
greys = []
for i in range(6):
    greys.append(rect(i + 2, (20 + i * 112, 20, 100, 150), "gray",
                      f'<a:solidFill><a:schemeClr val="accent{i + 1}"/></a:solidFill>', NO_LINE, None))
for i in range(11):
    v = "%02X" % round(i * 25.5)
    greys.append(rect(i + 10, (20 + i * 62, 220, 56, 150), "blackWhite",
                      f'<a:solidFill><a:srgbClr val="{v}{v}{v}"/></a:solidFill>', NO_LINE, None))
# Slide 6: per mode a row of four small rectangles, white fill, 9 pt lines FF0000, 00B050,
# FFFFFF and 000000, to read each mode's line rule; slide 7 the same with fills of those colours
# and no line, to read the fill rule over saturated, white and black colours.
LINE_COLOURS = ["FF0000", "00B050", "FFFFFF", "000000"]
lines, fills = [], []
for row, mode in enumerate(MODES[:11]):
    for col, colour in enumerate(LINE_COLOURS):
        box = (24 + col * 70 + (row // 6) * 340, 14 + (row % 6) * 64, 56, 44)
        sid = 2 + row * 4 + col
        lines.append(rect(sid, box, mode, '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>',
                          f'<a:ln w="114300"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:ln>', None))
        fills.append(rect(sid, box, mode, f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>', NO_LINE, None))
BW_SLIDES = [
    Slide(slide_xml(solid), RELS, media={"quads.png": QUADS}),
    Slide(slide_xml(gradient), RELS),
    Slide(slide_xml(pictures), RELS),
    Slide(slide_xml(solid, bg=BG), RELS),
    Slide(slide_xml("".join(greys)), RELS),
    Slide(slide_xml("".join(lines)), RELS),
    Slide(slide_xml("".join(fills)), RELS),
]


def main(out):
    os.makedirs(out, exist_ok=True)
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "bw.pptx"), BW_SLIDES)
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump({"modes": [m or "none" for m in MODES], "slides": SLIDES}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
