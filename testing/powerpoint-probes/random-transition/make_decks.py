"""Writes the random-transition probe decks over latin-bullets.pptx's masters.

- `picks.pptx`: `PICKS` + 1 slides whose transition is `p:random`, every slide advancing after
  `ADVANCE` ms; the slides' backgrounds alternate red and blue and each holds the same white marks
  (`MARKS`), so a movie frame shows how far the next slide has come in and whether the marks move
  with it.
- `choices.pptx`: one slide per transition `p:random` may become (`CHOICES`, the legacy kinds and
  options the playback crate's random table lists), in the same layout, each named by
  `<kind>-<option>` in `choices.json`.
- `rand.pptx`: one slide whose square moves right by `rand(0.3)` of the slide's width once the
  slide starts, so two shows of the deck put the square where the two draws say.

Usage: python3 -I make_decks.py <out dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
PICKS = 60
ADVANCE = 600
COLOURS = ["C00000", "0000C0"]
# White marks in points on the 960 x 540 slide: an uneven set, so a moved copy never lands on the
# marks it left.
MARKS = [(60, 60, 120, 40), (420, 130, 40, 160), (700, 380, 180, 60), (160, 400, 60, 60), (560, 40, 90, 90)]
# (legacy kind, option, transition element): every transition the random table holds, once.
EIGHT = ["l", "u", "r", "d", "lu", "ru", "ld", "rd"]
CHOICES = (
    [(0, 0, '<p:cut/>'), (0, 1, '<p:cut thruBlk="1"/>')]
    + [(2, o, f'<p:blinds dir="{"horz" if o == 1 else "vert"}"/>') for o in range(2)]
    + [(3, o, f'<p:checker dir="{"horz" if o == 1 else "vert"}"/>') for o in range(2)]
    + [(4, o, f'<p:cover dir="{EIGHT[o]}"/>') for o in range(8)]
    + [(5, 0, '<p:dissolve/>'), (6, 0, '<p:fade thruBlk="1"/>')]
    + [(7, o, f'<p:pull dir="{EIGHT[o]}"/>') for o in range(8)]
    + [(8, o, f'<p:randomBar dir="{"horz" if o == 1 else "vert"}"/>') for o in range(2)]
    + [(9, o, f'<p:strips dir="{EIGHT[4 + o]}"/>') for o in range(4)]
    + [(10, o, f'<p:wipe dir="{EIGHT[o]}"/>') for o in range(4)]
    + [(11, o, f'<p:zoom dir="{"in" if o == 1 else "out"}"/>') for o in range(2)]
    + [(13, o, f'<p:split orient="{"horz" if o < 2 else "vert"}" dir="{"out" if o % 2 == 0 else "in"}"/>')
       for o in range(4)]
    + [(26, o, f'<p:wheel spokes="{o + 1}"/>') for o in range(4)]
)


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def rect(spid, box, rgb="FFFFFF"):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="Mark {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def slide(colour, transition, timing=""):
    tree = "".join(rect(10 + i, box) for i, box in enumerate(MARKS))
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sld {NS}><p:cSld>{bg(colour)}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>'
        f'<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>"
    )


def transition(inner):
    return f'<p:transition spd="slow" advClick="0" advTm="{ADVANCE}">{inner}</p:transition>'


def rand_timing():
    """The square (spid 20) moves right by rand(0.3) of the slide's width once the slide starts."""
    anim = (
        '<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="4" dur="10" fill="hold"/>'
        '<p:tgtEl><p:spTgt spid="20"/></p:tgtEl><p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst>'
        '</p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="#ppt_x"/></p:val></p:tav>'
        '<p:tav tm="100000"><p:val><p:strVal val="#ppt_x+rand(0.3)"/></p:val></p:tav></p:tavLst></p:anim>'
    )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        '<p:childTnLst><p:par><p:cTn id="3" presetID="0" presetClass="path" fill="hold" nodeType="afterEffect">'
        '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'{anim}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" '
        'delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" '
        'delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn>'
        '</p:par></p:tnLst></p:timing>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    picks = [Slide(slide(COLOURS[i % 2], transition("<p:random/>") if i else transition("")), layout)
             for i in range(PICKS + 1)]
    write_deck(BASE, os.path.join(out, "picks.pptx"), picks)
    choices = [Slide(slide(COLOURS[0], transition("")), layout)]
    for i, (_, _, element) in enumerate(CHOICES):
        choices.append(Slide(slide(COLOURS[(i + 1) % 2], transition(element)), layout))
    write_deck(BASE, os.path.join(out, "choices.pptx"), choices)
    square = (
        '<p:sp><p:nvSpPr><p:cNvPr id="20" name="Square"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(40, 220, 100, 100)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )
    rand_xml = slide(COLOURS[1], transition(""), rand_timing()).replace("</p:spTree>", square + "</p:spTree>")
    write_deck(BASE, os.path.join(out, "rand.pptx"), [Slide(rand_xml, layout)])
    with open(os.path.join(out, "choices.json"), "w") as f:
        json.dump([f"{k}-{o}" for k, o, _ in CHOICES], f)


main()
