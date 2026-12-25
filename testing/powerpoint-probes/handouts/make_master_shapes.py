"""Writes <out dir>/notes-master.pptx: notes pages under a notes master that draws shapes of its own, to
ask which of them `showMasterSp` of `p:notes` takes away.

The notes master of testing/fixtures/notes/notes.pptx gains a rectangle filled 0070C0 with the word
MASTER. Every slide is one solid background colour; slide 1's notes page states no `showMasterSp`, slide
2's `1` and slide 3's `0`, and slide 4's states `0` and holds a rectangle of its own filled 00B050.

Usage: python3 -I make_master_shapes.py <out dir>
"""

import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import make_decks as notes  # noqa: E402
from probe_deck import write_deck  # noqa: E402

STATED = ["", ' showMasterSp="1"', ' showMasterSp="0"', ' showMasterSp="0"']


def rectangle(sid, name, at, fill, word):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr userDrawn="1"/></p:nvSpPr><p:spPr><a:xfrm>'
            f'<a:off x="{at[0]}" y="{at[1]}"/><a:ext cx="1828800" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>'
            f'<a:p><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{word}</a:t></a:r></a:p></p:txBody></p:sp>')


def main(out):
    os.makedirs(out, exist_ok=True)
    with zipfile.ZipFile(notes.BASE) as base:
        master = base.read("ppt/notesMasters/notesMaster1.xml").decode()
    assert master.count("</p:spTree>") == 1
    master = master.replace("</p:spTree>", rectangle(90, "Master Mark", (228600, 4343400), "0070C0", "MASTER") + "</p:spTree>")
    slides = notes.slides()[:len(STATED)]
    for i, (slide, stated) in enumerate(zip(slides, STATED), 1):
        name = f"ppt/notesSlides/notesSlide{i}.xml"
        kind, data = slide.parts[name]
        page = data.decode().replace("<p:notes ", f"<p:notes{stated} ", 1)
        if i == 4:
            page = page.replace("</p:spTree>", rectangle(80, "Own Mark", (4572000, 4343400), "00B050", "OWN") + "</p:spTree>")
        slide.parts[name] = (kind, page.encode())
    path = os.path.join(out, "notes-master.pptx")
    write_deck(notes.BASE, path, slides, replace={"ppt/notesMasters/notesMaster1.xml": master.encode()})
    notes.fix_relationship_overrides(path)
    print(path)


if __name__ == "__main__":
    main(sys.argv[1])
