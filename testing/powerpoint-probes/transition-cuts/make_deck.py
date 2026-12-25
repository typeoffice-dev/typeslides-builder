"""Writes the decks of cuts and of transitions stated above the slide (README.md): `cuts` holds slides
that come in by a cut, plain and through black at several lengths, then slides whose layout states a
transition; `master` slides whose master states one. Each slide is one flat colour, so the colour of a
frame's points tells what it shows. A JSON file beside the deck names the slides and their colours.

Usage: python3 -I make_deck.py <out.pptx> cuts|master
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, ".."), os.path.join(HERE, "..", "narration")]

from make_deck import tone  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, with_layouts, write_deck  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"'
)
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
STAY = 1500
# The slides' colours, in turn; none is near black.
COLOURS = ("C04040", "40C040", "4060E0", "D0C040", "C040C0", "40C0C0", "E0E0E0")
STAYS = f'<p:transition advClick="0" advTm="{STAY}"/>'


def through_black(attrs):
    return f'<p:transition {attrs} advClick="0" advTm="{STAY}"><p:cut thruBlk="1"/></p:transition>'


# What the layouts state, by the layout's number: a push of a second, a cut through black, a push that
# also states a time to move on, and one that brings a sound.
LAYOUTS = {
    2: '<p:transition spd="slow"><p:push dir="u"/></p:transition>',
    3: '<p:transition spd="slow"><p:cut thruBlk="1"/></p:transition>',
    4: '<p:transition spd="slow" advClick="0" advTm="800"><p:push dir="l"/></p:transition>',
    5: (
        '<p:transition spd="slow" advClick="0" advTm="1500"><p:push dir="l"/><p:sndAc><p:stSnd>'
        '<p:snd r:embed="rIdChime" name="chime.wav"/></p:stSnd></p:sndAc></p:transition>'
    ),
}
AUDIO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"
ON_MASTER = '<p:transition spd="slow"><p:push dir="u"/></p:transition>'
# (name, the slide's transition element, its layout)
DECKS = {
    "cuts": [
        ("start", STAYS, 1),
        ("plain", f'<p:transition spd="slow" advClick="0" advTm="{STAY}"><p:cut/></p:transition>', 1),
        ("fast", through_black('spd="fast"'), 1),
        ("med", through_black('spd="med"'), 1),
        ("slow", through_black('spd="slow"'), 1),
        ("dur-2000", through_black('spd="slow" p14:dur="2000"'), 1),
        ("dur-100", through_black('spd="slow" p14:dur="100"'), 1),
        ("unstated", through_black(""), 1),
        ("layout-stays", STAYS, 2),
        ("layout-black", STAYS, 3),
        ("layout-overridden", f'<p:transition spd="slow" advClick="0" advTm="{STAY}"><p:wipe dir="l"/></p:transition>', 2),
        ("layout-bare", "", 2),
        ("layout-timed", "", 4),
        ("end", STAYS, 1),
    ],
    "master": [
        ("start", STAYS, 1),
        ("master-stays", STAYS, 1),
        ("master-layout", STAYS, 4),
        ("master-bare", "", 1),
        ("layout-sound", "", 5),
        ("end", STAYS, 1),
    ],
}


def solid(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def tree():
    return '<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree>'


def slide(rgb, transition):
    return (
        f"{HEAD}<p:sld {NS}><p:cSld>{solid(rgb)}{tree()}</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>"
        f"{transition}</p:sld>"
    )


def layout(number, transition):
    return (
        f'{HEAD}<p:sldLayout {NS} preserve="1" userDrawn="1"><p:cSld name="Layout {number}">{tree()}</p:cSld>'
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sldLayout>"
    )


def main(path, which):
    cases = DECKS[which]
    layouts = {number: layout(number, body) for number, body in LAYOUTS.items()}
    chime = {5: [("rIdChime", AUDIO_REL, "../media/chime.wav")]}
    replace, parts, extra = with_layouts(BASE, layouts, ON_MASTER if which == "master" else "", rels=chime)
    parts["ppt/media/chime.wav"] = ("audio/x-wav", tone(1000, 1.0))
    slides = []
    for i, (_, transition, number) in enumerate(cases):
        rels = relationships(("rId1", LAYOUT_REL, f"../slideLayouts/slideLayout{number}.xml"))
        slides.append(Slide(slide(COLOURS[i % len(COLOURS)], transition), rels, {}, parts if i == 0 else {}))
    write_deck(BASE, path, slides, replace=replace, extra=extra)
    plan = [{"name": name, "background": COLOURS[i % len(COLOURS)]} for i, (name, _, _) in enumerate(cases)]
    with open(re.sub(r"\.pptx$", ".json", path), "w", encoding="utf-8") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
