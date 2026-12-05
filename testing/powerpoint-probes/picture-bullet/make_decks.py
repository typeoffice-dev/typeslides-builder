"""Writes the probe deck for a picture bullet (`a:buBlip`): the form the builder writes
(`<a:buBlip><a:blip r:embed="rId2"/></a:buBlip>` with an image relationship to a media part), and
what PowerPoint draws and writes back for it.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/pbullet.pptx: one slide, a text box of three paragraphs, the first with the
picture bullet at the text's size, the second at 50% (`a:buSzPct`), the third with none. The
picture is 16 by 16 px in four colours. run.sh saves the deck as PDF (`pdfimages -list` shows the
bullets drawn) and as a presentation (`saved.pptx` holds the form PowerPoint writes).

What readings.json shows (PowerPoint 16.114 for Mac): the bullet is drawn, the first at 16 pt (72 ppi) and the
half size one at 8 pt (144 ppi), and the deck written again holds the same form: `<a:buBlip><a:blip
r:embed="rId2"/></a:buBlip>` with an `image` relationship `rId2` to `../media/image1.png`.

What readings.json shows (PowerPoint 16.114 for Mac): the bullet is drawn, the first at 16 pt (72 ppi) and the
half size one at 8 pt (144 ppi), and the deck written again holds the same form: `<a:buBlip><a:blip
r:embed="rId2"/></a:buBlip>` with an `image` relationship `rId2` to `../media/image1.png`.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, Slide, deck_at, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
COLOURS = {(0, 0): (255, 0, 0), (1, 0): (0, 255, 0), (0, 1): (0, 0, 255), (1, 1): (255, 192, 0)}


def paragraph(text, bullet):
    return (f'<a:p><a:pPr marL="266700" indent="-266700">{bullet}</a:pPr><a:r><a:rPr lang="en-US" sz="2400">'
            f'<a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Arial"/></a:rPr>'
            f'<a:t>{text}</a:t></a:r></a:p>')


BLIP = '<a:buBlip><a:blip r:embed="rId2"/></a:buBlip>'
shape = (
    '<p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
    f'{xfrm(60, 60, 500, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
    '<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>'
    + paragraph("bullet at the text's size", BLIP)
    + paragraph("the same bullet at half the size", '<a:buSzPct val="50000"/>' + BLIP)
    + paragraph("no bullet on this line", "<a:buNone/>")
    + '</p:txBody></p:sp>'
)
picture = png(16, 16, lambda x, y: COLOURS[(x // 8, y // 8)])
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                     ("rId2", IMAGE_REL, "../media/text-swatch.png"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "pbullet.pptx"),
           [Slide(slide_xml(shape), rels, media={"text-swatch.png": picture})])
