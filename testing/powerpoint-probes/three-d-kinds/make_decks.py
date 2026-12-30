"""Writes the decks of this probe into <dir>, and beside each <deck>.json: the pages of the deck, each a
list of its cases with the cell they stand in (left, top, width, height, in pixels at 96 dpi).

    python3 -I make_decks.py <dir> [--prefix <text>] [<deck>...]

Without a deck all of them are written: those of `cases.py`, and `ole` and `video`, which are decks of the
corpus whose embedded objects and video are given a scene and a 3-D format. `--prefix` begins every file
name.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from cases import BEVEL, DECKS, TURNED  # noqa: E402
from drawing import CELL, PICTURES, Drawer, scene, solid_format  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, relationships, slide_xml, write_deck  # noqa: E402

CORPUS = os.path.join(HERE, "..", "..", "corpus", "decks")
BASE = os.path.join(CORPUS, "generated", "latin-bullets.pptx")
THEME = "ppt/theme/theme1.xml"
SLIDE = 1280
# The scene and format of the theme's third effect style.
STYLED = scene() + solid_format(bevel=(127000, 63500))


def element(drawer, at, name, kind, options):
    options = dict(options)
    if kind == "group":
        options["children"] = [element(drawer, at, *child) for child in options["children"]]
    return getattr(drawer, kind)(name, at, **options)


def slides(pages, media):
    """The slides of `pages` and, for each, the names and cells of its cases."""
    named = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *((n, IMAGE_REL, f"../media/{n}.png") for n in media))
    out, told = [], []
    for page in pages:
        cell, cases = page if isinstance(page, tuple) else (CELL, page)
        columns = SLIDE // cell[0]
        drawer, xml, places = Drawer(), "", []
        for k, (name, kind, options) in enumerate(cases):
            at = (k % columns * cell[0], k // columns * cell[1])
            xml += element(drawer, at, name, kind, options)
            places.append({"name": name, "cell": [*at, *cell]})
        out.append(Slide(slide_xml(xml), named, {f"{n}.png": data for n, data in media.items()}))
        told.append(places)
    return out, told


def styled_theme():
    theme = zipfile.ZipFile(BASE).read(THEME).decode()
    styles = theme.split("<a:effectStyle>")
    assert len(styles) == 4, "three effect styles"
    styles[3] = styles[3].replace("<a:effectLst/>", f"<a:effectLst/>{STYLED}", 1)
    return {THEME: "<a:effectStyle>".join(styles).encode()}


def with_formats(source, slide, path, formats):
    """The deck `source` with the scene and 3-D format of `formats`, in order, given to the pictures of its
    embedded objects and its videos on the slide `slide`, and every other part as it was."""
    zin, zout = zipfile.ZipFile(source), zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED)
    left = list(formats)

    def formatted(m):
        whole = m.group(0)
        if "<p:oleObj" not in whole and "<a:videoFile" not in whole:
            return whole
        three_d = left.pop(0)
        end = whole.rindex("</p:spPr>")
        extras = whole.rfind("<a:extLst>", 0, end)
        begin = whole.rindex("<p:spPr", 0, end)
        end = extras if extras > whole.find("</a:prstGeom>", begin) > 0 else end
        return whole[:end] + three_d + whole[end:]
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == slide:
            data = re.sub(r"<p:(graphicFrame|pic)>.*?</p:\1>", formatted, data.decode(), flags=re.S).encode()
        zout.writestr(item, data)
    zout.close()
    assert not left, "an object for every format"


def main():
    args = sys.argv[1:]
    prefix = ""
    if "--prefix" in args:
        at = args.index("--prefix")
        prefix = args[at + 1]
        del args[at:at + 2]
    out, chosen = args[0], args[1:]
    os.makedirs(out, exist_ok=True)
    media = {name: make() for name, make in PICTURES.items()}
    for deck, pages in DECKS.items():
        if chosen and deck not in chosen:
            continue
        drawn, told = slides(pages(), media)
        write_deck(BASE, os.path.join(out, f"{prefix}{deck}.pptx"), drawn, replace=styled_theme())
        with open(os.path.join(out, f"{prefix}{deck}.json"), "w") as f:
            json.dump(told, f, indent=0)
    raised = TURNED + solid_format(depth=190500, bevel=BEVEL)
    for deck, source, slide, count in (("ole", "009_table.pptx", "ppt/slides/slide2.xml", 2), ("video", "040_video.pptx", "ppt/slides/slide1.xml", 1)):
        if not chosen or deck in chosen:
            with_formats(os.path.join(CORPUS, "shapecrawler", source), slide, os.path.join(out, f"{prefix}{deck}.pptx"), [raised] * count)


if __name__ == "__main__":
    main()
