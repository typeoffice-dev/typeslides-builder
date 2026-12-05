"""Writes the handout and notes-page probe decks into <out-dir>.

Each slide is one solid background colour and nothing else, a different colour per slide, so on
a printed handout every slide is the bounding box of its colour and nothing else on the sheet
shares it. Ten slides fill a nine-to-a-sheet handout and start a second sheet, so every layout
shows a full sheet and a partial one. Each slide carries a one-line speaker note, so its notes
page holds the slide picture and a body line.

- handouts-wide.pptx: 13.333 x 7.5 in slides (16:9), the base deck's size;
- handouts-standard.pptx: 10 x 7.5 in slides (4:3), the same slides, so the two decks tell a
  cell's shape from the slide's.

The masters, the notes master and the theme are testing/fixtures/notes/notes.pptx's.

Usage: python3 -I make_decks.py <out-dir>
"""

import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, write_deck  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = os.path.join(HERE, "../../fixtures/notes/notes.pptx")
NOTES_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide"
NOTES_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"
SLIDE_REL_BACK = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
NOTES_MASTER_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster"

# Ten colours far apart in every channel from each other, from white and from the greys a
# frame or a ruled line is drawn in.
COLOURS = [
    "E6194B", "3CB44B", "4363D8", "F58231", "911EB4",
    "42D4F4", "F032E6", "BFEF45", "800000", "000075",
]

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
EMPTY_TREE = (
    '<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
    "<p:grpSpPr/></p:spTree>"
)


def slide_xml(colour):
    return (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<p:sld {NS}><p:cSld>'
        f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'
        f"{EMPTY_TREE}</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def notes_xml(number):
    body = (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 1"/>'
        '<p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr>'
        '<p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>'
        '<p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 2"/>'
        '<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr>'
        '</p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>'
        f'<a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>Notes of slide {number}</a:t></a:r></a:p>'
        "</p:txBody></p:sp>"
    )
    return (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<p:notes {NS}><p:cSld>'
        '<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f"<p:grpSpPr/>{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"
    )


def slides():
    out = []
    for i, colour in enumerate(COLOURS):
        n = i + 1
        notes_name = f"ppt/notesSlides/notesSlide{n}.xml"
        notes_rels = relationships(
            ("rId1", NOTES_MASTER_REL, "../notesMasters/notesMaster1.xml"),
            ("rId2", SLIDE_REL_BACK, f"../slides/slide{n}.xml"),
        )
        out.append(
            Slide(
                xml=slide_xml(colour),
                rels=relationships(
                    ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                    ("rId2", NOTES_REL, f"../notesSlides/notesSlide{n}.xml"),
                ),
                parts={
                    notes_name: (NOTES_TYPE, notes_xml(n).encode()),
                    f"ppt/notesSlides/_rels/notesSlide{n}.xml.rels": (
                        "application/vnd.openxmlformats-package.relationships+xml",
                        notes_rels.encode(),
                    ),
                },
            )
        )
    return out


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    with zipfile.ZipFile(BASE) as base:
        presentation = base.read("ppt/presentation.xml").decode()
        types = base.read("[Content_Types].xml").decode()
    # A relationships part takes its type from the package's Default, not an Override.
    types = re.sub(r'<Override PartName="/ppt/notesSlides/_rels/[^"]*"[^>]*/>', "", types)
    for name, width in (("handouts-wide.pptx", 12192000), ("handouts-standard.pptx", 9144000)):
        text, n = re.subn(r'<p:sldSz cx="\d+" cy="6858000"/>', f'<p:sldSz cx="{width}" cy="6858000"/>', presentation)
        assert n == 1
        path = os.path.join(out, name)
        write_deck(BASE, path, slides(), replace={"ppt/presentation.xml": text.encode()})
        fix_relationship_overrides(path)
        print(path)


def fix_relationship_overrides(path):
    """Drops the Override write_deck gave each notes relationships part: a .rels part takes
    the package's Default for its extension."""
    with zipfile.ZipFile(path) as zin:
        items = [(item, zin.read(item.filename)) for item in zin.infolist()]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        for item, data in items:
            if item.filename == "[Content_Types].xml":
                data = re.sub(r'<Override PartName="/ppt/notesSlides/_rels/[^"]*"[^>]*/>', "", data.decode()).encode()
            zout.writestr(item, data)


if __name__ == "__main__":
    main()
