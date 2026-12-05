"""Writes picture-tile.pptx and manifest.json into <out-dir>.

One slide per case, each holding one 4 x 3 in frame at (1 in, 1 in) filled with the probe
picture (quadrants.py: 40 x 20 px) tiled by `a:tile`: on a picture (`p:pic`) or, as the
control, on a rectangle's picture fill (`p:sp`). The picture is a PNG at 96 dpi (3780 pixels
per metre, 30 x 15 pt) unless a case says otherwise: the `res-` cases tile it at 100 % from
files stating other resolutions, a PNG's pixels per metre, a JPEG's JFIF density or a TIFF's
resolution tags, to show
how PowerPoint turns a stated resolution into the tile's size.

Usage: python3 -I make_deck.py <out-dir>
"""

import io
import json
import os
import sys

from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from quadrants import jpeg, png, png_per_metre, tiff  # noqa: E402

FRAME = (914400, 914400, 3657600, 2743200)
# (case, element, picture, tile attributes); a picture is ("png", dpi), ("ppm", pixels per
# metre), ("jpeg", JFIF units, density) or ("tiff", XResolution, YResolution, ResolutionUnit),
# a resolution as [numerator, denominator] and None for a tag left out.
TILE = {"tx": "0", "ty": "0", "sx": "100000", "sy": "100000", "flip": "none", "algn": "tl"}
CASES = [
    ("pic-100", "pic", ("png", 96), {}),
    ("sp-100", "sp", ("png", 96), {}),
    ("pic-50", "pic", ("png", 96), {"sx": "50000", "sy": "50000"}),
    ("sp-50", "sp", ("png", 96), {"sx": "50000", "sy": "50000"}),
    ("pic-offset", "pic", ("png", 96), {"tx": "114300", "ty": "57150"}),
    ("sp-offset", "sp", ("png", 96), {"tx": "114300", "ty": "57150"}),
    ("pic-ctr", "pic", ("png", 96), {"algn": "ctr"}),
    ("sp-ctr", "sp", ("png", 96), {"algn": "ctr"}),
    ("pic-flip-xy", "pic", ("png", 96), {"flip": "xy"}),
    ("sp-flip-xy", "sp", ("png", 96), {"flip": "xy"}),
    ("pic-192dpi", "pic", ("png", 192), {}),
    ("sp-192dpi", "sp", ("png", 192), {}),
    ("pic-200x50-br", "pic", ("png", 96), {"sx": "200000", "sy": "50000", "algn": "br"}),
    ("sp-200x50-br", "sp", ("png", 96), {"sx": "200000", "sy": "50000", "algn": "br"}),
    ("res-ppm-3779", "sp", ("ppm", 3779), {}),
    ("res-ppm-2834", "sp", ("ppm", 2834), {}),
    ("res-ppm-2835", "sp", ("ppm", 2835), {}),
    ("res-ppm-3937", "sp", ("ppm", 3937), {}),
    ("res-ppm-3938", "sp", ("ppm", 3938), {}),
    ("res-ppm-4000", "sp", ("ppm", 4000), {}),
    ("res-ppm-5905", "sp", ("ppm", 5905), {}),
    ("res-ppm-11811", "sp", ("ppm", 11811), {}),
    ("res-jpeg-dpi-96", "sp", ("jpeg", 1, 96), {}),
    ("res-jpeg-dpi-150", "sp", ("jpeg", 1, 150), {}),
    ("res-jpeg-dpcm-37", "sp", ("jpeg", 2, 37), {}),
    ("res-jpeg-dpcm-38", "sp", ("jpeg", 2, 38), {}),
    ("res-tiff-in-96", "sp", ("tiff", [96, 1], [96, 1], 2), {}),
    ("res-tiff-in-72", "sp", ("tiff", [72, 1], [72, 1], 2), {}),
    ("res-tiff-in-150", "sp", ("tiff", [150, 1], [150, 1], 2), {}),
    ("res-tiff-in-300", "sp", ("tiff", [300, 1], [300, 1], 2), {}),
    ("res-tiff-in-94.49", "sp", ("tiff", [9449, 100], [9449, 100], 2), {}),
    ("res-tiff-in-96.6", "sp", ("tiff", [966, 10], [966, 10], 2), {}),
    ("res-tiff-cm-37", "sp", ("tiff", [37, 1], [37, 1], 3), {}),
    ("res-tiff-cm-37.8", "sp", ("tiff", [378, 10], [378, 10], 3), {}),
    ("res-tiff-no-unit-300", "sp", ("tiff", [300, 1], [300, 1], 1), {}),
    ("res-tiff-unit-unstated-150", "sp", ("tiff", [150, 1], [150, 1], None), {}),
    ("res-tiff-unstated", "sp", ("tiff", None, None, None), {}),
    ("res-tiff-unstated-inch", "sp", ("tiff", None, None, 2), {}),
    ("res-tiff-x-only-150", "sp", ("tiff", [150, 1], None, 2), {}),
    ("res-tiff-in-96x192", "sp", ("tiff", [96, 1], [192, 1], 2), {}),
    ("res-tiff-y-only-150", "sp", ("tiff", None, [150, 1], 2), {}),
    ("res-tiff-y-only-192", "sp", ("tiff", None, [192, 1], 2), {}),
    ("res-tiff-y-only-unit-unstated-150", "sp", ("tiff", None, [150, 1], None), {}),
    ("res-tiff-y-only-cm-37.8", "sp", ("tiff", None, [378, 10], 3), {}),
]


def picture_bytes(picture):
    kind, *args = picture
    return {"png": png, "ppm": png_per_metre, "jpeg": jpeg, "tiff": tiff}[kind](*args)


def tile_fill(blip_fill, attrs):
    for child in list(blip_fill):
        if child.tag != qn("a:blip"):
            blip_fill.remove(child)
    etree.SubElement(blip_fill, qn("a:tile"), **{**TILE, **attrs})


def main():
    out = sys.argv[1]
    prs = Presentation()
    prs.slide_width = Emu(9144000)
    prs.slide_height = Emu(6858000)
    manifest = []
    x, y, cx, cy = FRAME
    for case, element, source, attrs in CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        picture = io.BytesIO(picture_bytes(source))
        if element == "pic":
            pic = slide.shapes.add_picture(picture, Emu(x), Emu(y), Emu(cx), Emu(cy))
            pic.name = case
            tile_fill(pic._element.find(qn("p:blipFill")), attrs)
        else:
            sh = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Emu(x), Emu(y), Emu(cx), Emu(cy))
            sh.name = case
            sp = sh._element
            sp.remove(sp.find(qn("p:style")))
            _, rid = slide.part.get_or_add_image_part(picture)
            fill = etree.Element(qn("a:blipFill"), rotWithShape="1")
            etree.SubElement(fill, qn("a:blip"), {qn("r:embed"): rid})
            tile_fill(fill, attrs)
            sp.spPr.find(qn("a:prstGeom")).addnext(fill)
            ln = etree.SubElement(sp.spPr, qn("a:ln"))
            etree.SubElement(ln, qn("a:noFill"))
        manifest.append({"case": case, "element": element, "picture": list(source),
                         "tile": {**TILE, **attrs}, "frame_emu": list(FRAME)})
    prs.save(f"{out}/picture-tile.pptx")
    with open(f"{out}/manifest.json", "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
