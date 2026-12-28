"""Writes the probe deck for what PowerPoint draws of an SVG picture whose root says too little, or
whose file is no SVG document.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/svg-roots.pptx and <out dir>/cases.json. Every slide holds one picture, 300 by
225 pt at (100, 100) pt, whose blip has a blue PNG and beside it the SVG file of the case: a green
box of 400 by 300 px at the origin and in it a yellow circle of radius 90 px at (200, 150). run.sh
saves the deck as PDF, and read.py tells where the box and the circle stand.

PowerPoint 16.114 never draws the PNG. A side of the picture is the root's `width` or `height` where
that is a length above 0. Else it is the `viewBox`'s, in its proportion to the other side where that one
is a length; without a `viewBox` it is 500 px, or as many percent of them as the root states. An `em` is
the root's `font-size`, 12 px where it states none, an `ex` half an `em`, and a size in the root's `style`
is not read. An `svg` root without a namespace is drawn as one of SVG's. Of a whole document with another
root, or with an `svg` root of another namespace, nothing is drawn. A file that is cut off, no markup,
packed, in UTF-16 or with a prefix it does not declare is drawn as the frame of a picture that cannot be
shown. A file in ISO-8859-1 is drawn, whether it says so or not.
"""

import gzip
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import (  # noqa: E402
    IMAGE_REL,
    LAYOUT_REL,
    Slide,
    deck_at,
    png,
    relationships,
    slide_xml,
    write_deck,
    xfrm,
)

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)

NS = 'xmlns="http://www.w3.org/2000/svg"'
SIZE = 'width="400" height="300"'
DRAWN = '<rect width="400" height="300" fill="#2E9E5B"/><circle cx="200" cy="150" r="90" fill="#FFD23F"/>'
ACCENT = "<title>caf\u00e9</title>"
DOCTYPE = (
    '<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"'
    ' [ <!ENTITY c "#FFD23F"> ]>'
)


def svg(attrs, inside=DRAWN, ns=NS):
    return f"<svg {ns} {attrs}>{inside}</svg>"


def saying(encoding):
    return f'<?xml version="1.0" encoding="{encoding}"?>' + svg(SIZE, DRAWN + ACCENT)


GOOD = svg(SIZE)
PREFIXED = GOOD.replace("<", "<s:").replace("<s:/", "</s:").replace("xmlns=", "xmlns:s=")

CASES = [
    ("width and height", GOOD),
    ("nothing", svg("")),
    ("width", svg('width="400"')),
    ("height", svg('height="300"')),
    ("both 100%", svg('width="100%" height="100%"')),
    ("both 50%", svg('width="50%" height="50%"')),
    ("width, height 100%", svg('width="400" height="100%"')),
    ("both 0", svg('width="0" height="0"')),
    ("width below 0", svg('width="-400" height="300"')),
    ("viewBox 800 by 300", svg('viewBox="0 0 800 300"')),
    ("both 100%, viewBox 800 by 300", svg('width="100%" height="100%" viewBox="0 0 800 300"')),
    ("both 50%, viewBox 800 by 300", svg('width="50%" height="50%" viewBox="0 0 800 300"')),
    ("both 0, viewBox 800 by 300", svg('width="0" height="0" viewBox="0 0 800 300"')),
    ("width, viewBox 800 by 600", svg('width="400" viewBox="0 0 800 600"')),
    ("height, viewBox 800 by 300", svg('height="300" viewBox="0 0 800 300"')),
    ("25em by 20em", svg('width="25em" height="20em"')),
    ("25em by 20em, font size 20", svg('width="25em" height="20em" font-size="20"')),
    ("50ex by 40ex", svg('width="50ex" height="40ex"')),
    ("width and height in the style", svg('style="width:400px;height:300px"')),
    ("no namespace", svg(SIZE, ns="")),
    ("another namespace", svg(SIZE, ns='xmlns="http://example.org/other"')),
    ("a prefix with SVG's namespace", PREFIXED),
    ("a prefix that is not declared", svg(SIZE, DRAWN + '<use xlink:href="#a"/>')),
    ("a document type with an entity", DOCTYPE + GOOD.replace("#FFD23F", "&c;")),
    ("a comment before the root", '<!-- <svg width="10" height="10"> -->' + GOOD),
    ("a root of HTML", f"<html><body>{GOOD}</body></html>"),
    ("a root of HTML, cut off", f"<html><body>{GOOD[:-20]}"),
    ("another document", "<note><to>x</to></note>"),
    ("cut off", GOOD[: GOOD.index('r="90"') + 3]),
    ("no markup", "not a picture"),
    ("packed by gzip", gzip.compress(GOOD.encode(), mtime=0)),
    ("UTF-8 with its mark", b"\xef\xbb\xbf" + GOOD.encode()),
    ("UTF-16 with its mark", b"\xff\xfe" + GOOD.encode("utf-16-le")),
    ("UTF-16, little end first, said so", b"\xff\xfe" + saying("UTF-16").encode("utf-16-le")),
    ("UTF-16, big end first, said so", b"\xfe\xff" + saying("UTF-16").encode("utf-16-be")),
    ("ISO-8859-1, said so", saying("ISO-8859-1").encode("latin-1")),
    ("ISO-8859-1, not said", svg(SIZE, DRAWN + ACCENT).encode("latin-1")),
]

PICTURE = (
    '<p:pic><p:nvPicPr><p:cNvPr id="2" name="P"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>'
    '<a:blip r:embed="rId2"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip'
    ' xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId3"/></a:ext></a:extLst>'
    "</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>"
    f'<p:spPr>{xfrm(100, 100, 300, 225)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
)
BESIDE = png(4, 3, lambda x, y: (47, 85, 151))


def slide(number, file):
    media = {"beside.png": BESIDE, f"case{number}.svg": file if isinstance(file, bytes) else file.encode()}
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
        ("rId2", IMAGE_REL, "../media/beside.png"),
        ("rId3", IMAGE_REL, f"../media/case{number}.svg"),
    )
    return Slide(slide_xml(PICTURE), rels, media)


write_deck(
    deck_at(FIXTURES_COMMIT, BASE),
    os.path.join(OUT, "svg-roots.pptx"),
    [slide(n, file) for n, (_, file) in enumerate(CASES, 1)],
)
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
