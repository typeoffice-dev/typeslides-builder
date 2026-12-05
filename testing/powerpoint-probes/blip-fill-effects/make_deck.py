"""Writes blip-fill-effects.pptx and manifest.json into <out-dir>.

One slide per case. The probe picture (`../picture-tile/quadrants.py`: 40 x 20 px, 96 dpi,
four coloured quadrants) is drawn with a picture effect inside its `a:blip`, on one of the
sites a picture fill takes: a picture (`p:pic`), a rectangle's picture fill (`p:sp`),
stretched or tiled, or the slide's background (`p:bg`), stretched or tiled. A frame is 4 x 3
in at (1 in, 1 in); a background covers the slide.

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

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "picture-tile"))
from quadrants import png  # noqa: E402

FRAME = (914400, 914400, 3657600, 2743200)
EFFECTS = {
    "grayscl": ("a:grayscl", {}),
    "alpha50": ("a:alphaModFix", {"amt": "50000"}),
    "lum": ("a:lum", {"bright": "50000"}),
}
# (case, site, mode, effect)
CASES = [
    ("pic-stretch-grayscl", "pic", "stretch", "grayscl"),
    ("sp-stretch-grayscl", "sp", "stretch", "grayscl"),
    ("sp-tile-grayscl", "sp", "tile", "grayscl"),
    ("bg-stretch-grayscl", "bg", "stretch", "grayscl"),
    ("bg-tile-grayscl", "bg", "tile", "grayscl"),
    ("pic-stretch-lum", "pic", "stretch", "lum"),
    ("sp-stretch-lum", "sp", "stretch", "lum"),
    ("sp-tile-lum", "sp", "tile", "lum"),
    ("bg-tile-lum", "bg", "tile", "lum"),
    ("pic-stretch-alpha50", "pic", "stretch", "alpha50"),
    ("sp-tile-alpha50", "sp", "tile", "alpha50"),
    ("bg-tile-alpha50", "bg", "tile", "alpha50"),
]


def blip_fill(tag, rid, mode, effect):
    fill = etree.Element(qn(tag), rotWithShape="1")
    blip = etree.SubElement(fill, qn("a:blip"), {qn("r:embed"): rid})
    name, attrs = EFFECTS[effect]
    etree.SubElement(blip, qn(name), **attrs)
    if mode == "stretch":
        etree.SubElement(etree.SubElement(fill, qn("a:stretch")), qn("a:fillRect"))
    else:
        etree.SubElement(fill, qn("a:tile"), tx="0", ty="0", sx="100000", sy="100000",
                         flip="none", algn="tl")
    return fill


def main():
    out = sys.argv[1]
    prs = Presentation()
    prs.slide_width = Emu(9144000)
    prs.slide_height = Emu(6858000)
    manifest = []
    x, y, cx, cy = FRAME
    for case, site, mode, effect in CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        _, rid = slide.part.get_or_add_image_part(io.BytesIO(png(96)))
        if site == "pic":
            pic = slide.shapes.add_picture(io.BytesIO(png(96)), Emu(x), Emu(y), Emu(cx), Emu(cy))
            pic.name = case
            old = pic._element.find(qn("p:blipFill"))
            rid = old.find(qn("a:blip")).get(qn("r:embed"))
            old.addnext(blip_fill("p:blipFill", rid, mode, effect))
            pic._element.remove(old)
        elif site == "sp":
            sh = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Emu(x), Emu(y), Emu(cx), Emu(cy))
            sh.name = case
            sp = sh._element
            sp.remove(sp.find(qn("p:style")))
            sp.spPr.find(qn("a:prstGeom")).addnext(blip_fill("a:blipFill", rid, mode, effect))
            ln = etree.SubElement(sp.spPr, qn("a:ln"))
            etree.SubElement(ln, qn("a:noFill"))
        else:
            c_sld = slide._element.find(qn("p:cSld"))
            bg = etree.Element(qn("p:bg"))
            bg_pr = etree.SubElement(bg, qn("p:bgPr"))
            bg_pr.append(blip_fill("a:blipFill", rid, mode, effect))
            etree.SubElement(bg_pr, qn("a:effectLst"))
            c_sld.insert(0, bg)
        manifest.append({"case": case, "site": site, "mode": mode, "effect": effect,
                         "frame_emu": list(FRAME) if site != "bg" else [0, 0, 9144000, 6858000]})
    prs.save(f"{out}/blip-fill-effects.pptx")
    with open(f"{out}/manifest.json", "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
