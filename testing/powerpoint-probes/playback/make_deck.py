"""Writes the playback probe deck (README.md): six slides over latin-bullets.pptx's masters, each
with its own flat background so a movie frame names its slide by one pixel, and solid shapes
without text so a frame's state is read from colour areas.

Usage: python3 -I make_deck.py <out.pptx>; also writes <out>.json, the cases the reader checks.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import Slide, relationships, write_deck, xfrm, LAYOUT_REL  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
    'xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main"'
)

# Slide backgrounds: the reader names a frame's slide by the pixel at (8, 8).
BACKGROUNDS = ["C00000", "00A000", "0000C0", "C0C000", "00C0C0", "C000C0"]


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def rect(spid, name, box, rgb):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def slide(tree, background, transition="", timing=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg(background)}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>"
    )


def visible(ctn, spid):
    return (
        f'<p:set><p:cBhvr><p:cTn id="{ctn}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/>'
        f'</p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst>'
        "<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/>"
        "</p:to></p:set>"
    )


def fade_in(ctn, spid, dur, node_type):
    """PowerPoint's fade entrance (presetID 10), as testing/powerpoint-probes/effects measured it."""
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" '
        f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f"{visible(ctn + 1, spid)}"
        f'<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{ctn + 2}" dur="{dur}"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
    )


def fly_in_left(ctn, spid, dur, node_type):
    """PowerPoint's fly-in from the left (presetID 2, subtype 8)."""
    axis = (
        '<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{id}" dur="{dur}" '
        'fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>{attr}'
        '</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{a}"/>'
        '</p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{b}"/></p:val></p:tav></p:tavLst></p:anim>'
    )
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="2" presetClass="entr" presetSubtype="8" fill="hold" '
        f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f"{visible(ctn + 1, spid)}"
        + axis.format(id=ctn + 2, dur=dur, spid=spid, attr="ppt_x", a="0-#ppt_w/2", b="#ppt_x")
        + axis.format(id=ctn + 3, dur=dur, spid=spid, attr="ppt_y", a="#ppt_y", b="#ppt_y")
        + "</p:childTnLst></p:cTn></p:par>"
    )


def spin(ctn, spid, dur, node_type):
    """PowerPoint's spin emphasis (presetID 8): a full turn."""
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" '
        f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'<p:animRot by="21600000"><p:cBhvr><p:cTn id="{ctn + 1}" dur="{dur}" fill="hold"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName>'
        "</p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par>"
    )


def timing(groups):
    """A main sequence of click groups; each group is a list of (delay, [effect xml]) start groups.
    Time node ids run from 1 in document order, so effects are written with ids from 6 and the
    group wrappers take theirs from a separate counter below them."""
    body = ""
    nid = 3
    for click in groups:
        inner = ""
        click_id = nid
        nid += 1
        for delay, effects in click:
            start_id = nid
            nid += 1
            inner += (
                f'<p:par><p:cTn id="{start_id}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/>'
                f"</p:stCondLst><p:childTnLst>{''.join(e(nid + 10 * i) for i, e in enumerate(effects))}"
                "</p:childTnLst></p:cTn></p:par>"
            )
            nid += 10 * len(effects)
        body += (
            f'<p:par><p:cTn id="{click_id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/>'
            f"</p:stCondLst><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par>"
        )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" '
        f'nodeType="mainSeq"><p:childTnLst>{body}</p:childTnLst></p:cTn><p:prevCondLst><p:cond '
        'evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst>'
        '<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
        "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )


# Boxes in points on the 960 x 540 pt slide.
LEFT = (80, 170, 200, 200)
MIDDLE = (380, 170, 200, 200)
RIGHT = (680, 170, 200, 200)


def slides():
    """The probe's slides with what each settles."""
    out = []
    # 1. Static, auto-advance after 2 s, no transition: the lead-in and advTm alone.
    out.append(("static-advtm-2000", slide(rect(2, "still", MIDDLE, "FFFFFF"), BACKGROUNDS[0],
                                             '<p:transition advClick="0" advTm="2000"/>')))
    # 2. Fade transition of 1 s; one click effect, a 1 s fade-in, then advTm 3 s: whether the
    #    movie plays a click effect at all, when, and the fade's opacity curve.
    out.append(("fade-click-fadein", slide(
        rect(2, "fade", MIDDLE, "FFFFFF"), BACKGROUNDS[1],
        '<p:transition spd="slow" advClick="0" advTm="3000" p14:dur="1000"><p:fade/></p:transition>',
        timing([[(0, [lambda i: fade_in(i, 2, 1000, "clickEffect")])]]))))
    # 3. Push from below; a 2 s fly-in after the previous effect, advTm 1 s: whether auto-advance
    #    waits for the animation, and the fly-in's position curve.
    out.append(("push-flyin-advtm-short", slide(
        rect(2, "fly", MIDDLE, "FFFFFF"), BACKGROUNDS[2],
        '<p:transition spd="slow" advClick="0" advTm="1000" p14:dur="1000"><p:push dir="u"/></p:transition>',
        timing([[(0, [lambda i: fly_in_left(i, 2, 2000, "afterEffect")])]]))))
    # 4. Wipe, no advTm: the movie's default time on a slide; a spin on click, then a second click
    #    group with a fade-in: how two click steps are spaced.
    out.append(("wipe-no-advtm-two-clicks", slide(
        rect(2, "!!box", LEFT, "FFFFFF") + rect(3, "spin", RIGHT, "000000") + rect(4, "late", MIDDLE, "808080"),
        BACKGROUNDS[3],
        '<p:transition spd="slow" p14:dur="1000"><p:wipe dir="r"/></p:transition>',
        timing([[(0, [lambda i: spin(i, 3, 1000, "clickEffect")])],
                [(0, [lambda i: fade_in(i, 4, 500, "clickEffect")])]]))))
    # 5. Morph from slide 4: the !!box moves from left to right and turns black; 2 s, advTm 2 s.
    out.append(("morph", slide(
        rect(2, "!!box", RIGHT, "000000"), BACKGROUNDS[4],
        '<p:transition spd="slow" advClick="0" advTm="2000" p14:dur="2000"><p159:morph option="byObject"/>'
        "</p:transition>")))
    # 6. The end: a 1 s fade in from slide 5 and advTm 1 s.
    out.append(("end", slide(rect(2, "end", MIDDLE, "FFFFFF"), BACKGROUNDS[5],
                              '<p:transition spd="slow" advClick="0" advTm="1000" p14:dur="1000"><p:fade/></p:transition>')))
    return out


def main(path):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    cases = slides()
    write_deck(BASE, path, [Slide(xml, rels) for _, xml in cases])
    with open(os.path.splitext(path)[0] + ".json", "w") as f:
        json.dump({"slides": [name for name, _ in cases], "backgrounds": BACKGROUNDS}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
