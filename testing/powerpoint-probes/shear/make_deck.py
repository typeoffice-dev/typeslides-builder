"""Writes the shear probe's deck: a box on each slide whose `xshear` or `yshear` runs from 0 to a value in
one second and stays, alone and with a turn, a size and a scale (README.md).

Usage: python3 -I make_deck.py <out.pptx> [sizes|brackets]
`sizes` writes the slides that set a size beside the lean instead, with numbers and with a time table;
`brackets` those that state the ends of a width's change as formulas in brackets and without.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
X, Y, W, H = 360, 210, 240, 120
TARGET = '<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>'


def box(more="", text="", fill='<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>'):
    body = (
        f'<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/>'
        f'<a:r><a:rPr lang="en-US" sz="6000" b="1"/><a:t>{text}</a:t></a:r></a:p></p:txBody>' if text else ""
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(X, Y, W, H).replace("<a:xfrm>", f"<a:xfrm{more}>")}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}'
        f"<a:ln><a:noFill/></a:ln></p:spPr>{body}</p:sp>"
    )


def group():
    inner = "".join(
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="part {i}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(x, y, 80, 60)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{c}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
        for i, x, y, c in ((3, X, Y, "4472C4"), (4, X + W - 80, Y + H - 60, "ED7D31"))
    )
    e = 9525
    at = f'x="{X * e}" y="{Y * e}"', f'cx="{W * e}" cy="{H * e}"'
    return (
        '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>'
        f"<a:off {at[0]}/><a:ext {at[1]}/><a:chOff {at[0]}/><a:chExt {at[1]}/></a:xfrm></p:grpSpPr>{inner}</p:grpSp>"
    )


def anim(name, to, start="0"):
    return (
        f'<p:anim from="{start}" to="{to}" calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{{id}}" dur="1000" fill="hold"/>{TARGET}'
        f"<p:attrNameLst><p:attrName>{name}</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"
    )


SCALE = (
    f'<p:animScale><p:cBhvr><p:cTn id="{{id}}" dur="1000" fill="hold"/>{TARGET}</p:cBhvr>'
    '<p:from x="100000" y="100000"/><p:to x="50000" y="100000"/></p:animScale>'
)
TURN = (
    f'<p:animRot by="2700000"><p:cBhvr><p:cTn id="{{id}}" dur="1000" fill="hold"/>{TARGET}'
    "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
)


def light_speed():
    """The entrance numbered 34 as PowerPoint 16.114 writes it."""
    late = '<p:stCondLst><p:cond delay="600"/></p:stCondLst>'
    return (
        f'<p:set><p:cBhvr><p:cTn id="{{id}}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{TARGET}'
        "<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>"
        f'<p:anim from="(-#ppt_w/2)" to="(#ppt_x)" calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{{id}}" dur="600" fill="hold">'
        f'<p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{TARGET}<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr></p:anim>'
        f'<p:anim from="0" to="-1.0" calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{{id}}" dur="200" decel="50000" autoRev="1" fill="hold">{late}</p:cTn>'
        f"{TARGET}<p:attrNameLst><p:attrName>xshear</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"
        f'<p:animScale><p:cBhvr><p:cTn id="{{id}}" dur="200" decel="100000" autoRev="1" fill="hold">{late}</p:cTn>{TARGET}</p:cBhvr>'
        '<p:from x="100000" y="100000"/><p:to x="80000" y="100000"/></p:animScale>'
        f'<p:anim by="(#ppt_h/3+#ppt_w*0.1)" calcmode="lin" valueType="num"><p:cBhvr additive="sum"><p:cTn id="{{id}}" dur="200" decel="100000" autoRev="1" fill="hold">'
        f"{late}</p:cTn>{TARGET}<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"
    )


# (name, the tree, the behaviours, the effect's class and number)
SLIDES = [
    ("x 0.5", box(), anim("xshear", "0.5"), ("emph", 0)),
    ("x -0.5", box(), anim("xshear", "-0.5"), ("emph", 0)),
    ("x 1", box(), anim("xshear", "1"), ("emph", 0)),
    ("y 0.5", box(), anim("yshear", "0.5"), ("emph", 0)),
    ("x 0.5 y 0.5", box(), anim("xshear", "0.5") + anim("yshear", "0.5"), ("emph", 0)),
    ("x 0.5, turned shape", box(' rot="1800000"'), anim("xshear", "0.5"), ("emph", 0)),
    ("x 0.5, turning", box(), anim("xshear", "0.5") + TURN, ("emph", 0)),
    ("x 0.5, half as wide", box(), anim("xshear", "0.5") + anim("ppt_w", "#ppt_w/2", "#ppt_w"), ("emph", 0)),
    ("x 0.5, scaled", box(), anim("xshear", "0.5") + SCALE, ("emph", 0)),
    ("x 0.5, flipped shape", box(' flipH="1"'), anim("xshear", "0.5"), ("emph", 0)),
    ("x 0.5, group", group(), anim("xshear", "0.5"), ("emph", 0)),
    ("x 0.5, text", box(text="HHH", fill="<a:noFill/>"), anim("xshear", "0.5"), ("emph", 0)),
    ("entrance 34", box(), light_speed(), ("entr", 34)),
]


def table(name, start, to):
    """The change of `anim` written as a time table."""
    return (
        f'<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{{id}}" dur="1000" fill="hold"/>{TARGET}'
        f"<p:attrNameLst><p:attrName>{name}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>"
        f'<p:tav tm="0"><p:val><p:strVal val="{start}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{to}"/></p:val></p:tav>'
        "</p:tavLst></p:anim>"
    )


SIZES = [
    ("width", box(), anim("ppt_w", "#ppt_w/2", "#ppt_w"), ("emph", 0)),
    ("width in brackets", box(), anim("ppt_w", "(#ppt_w/2)", "(#ppt_w)"), ("emph", 0)),
    ("width by a table", box(), table("ppt_w", "#ppt_w", "#ppt_w/2"), ("emph", 0)),
    ("x 0.5, width by a table", box(), anim("xshear", "0.5") + table("ppt_w", "#ppt_w", "#ppt_w/2"), ("emph", 0)),
    ("x 0.5, height by a table", box(), anim("xshear", "0.5") + table("ppt_h", "#ppt_h", "#ppt_h/2"), ("emph", 0)),
    ("x 0.5 by a table", box(), table("xshear", "0", "0.5"), ("emph", 0)),
]


def ends(**values):
    """A width's change that states the ends given."""
    stated = "".join(f' {name}="{value}"' for name, value in values.items())
    return (
        f'<p:anim{stated} calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{{id}}" dur="1000" fill="hold"/>{TARGET}'
        "<p:attrNameLst><p:attrName>ppt_w</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"
    )


BRACKETS = [
    ("start alone in brackets", box(), ends(**{"from": "(#ppt_w)", "to": "#ppt_w/2"}), ("emph", 0)),
    ("end alone in brackets", box(), ends(**{"from": "#ppt_w", "to": "(#ppt_w/2)"}), ("emph", 0)),
    ("end in brackets, no start", box(), ends(to="(#ppt_w/2)"), ("emph", 0)),
    ("end without, no start", box(), ends(to="#ppt_w/2"), ("emph", 0)),
    ("a name alone", box(), ends(**{"from": "#ppt_w", "to": "#ppt_h"}), ("emph", 0)),
    ("part in brackets", box(), ends(**{"from": "(#ppt_w)", "to": "(#ppt_w)/2"}), ("emph", 0)),
    ("a sign before the bracket", box(), ends(**{"from": "(#ppt_w)", "to": "-(-#ppt_w/2)"}), ("emph", 0)),
    ("sum of numbers", box(), ends(**{"from": "0.25", "to": "0.25/2"}), ("emph", 0)),
    ("by in brackets", box(), ends(by="(#ppt_w/2)"), ("emph", 0)),
    ("by without", box(), ends(by="#ppt_w/2"), ("emph", 0)),
]


def timing(behaviours, kind):
    preset = f' presetID="{kind[1]}" presetClass="{kind[0]}" presetSubtype="0"' if kind[1] else ""
    tree = (
        '<p:timing><p:tnLst><p:par><p:cTn id="{id}" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
        '<p:seq concurrent="1" nextAc="seek"><p:cTn id="{id}" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
        '<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst>'
        '<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'<p:par><p:cTn id="{{id}}"{preset} fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="500"/></p:stCondLst>'
        f"<p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>"
        '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
        "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )
    parts = tree.split("{id}")
    return "".join(part + (str(i + 1) if i < len(parts) - 1 else "") for i, part in enumerate(parts))


def main(out, which=""):
    layout = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    slides = []
    for _, tree, behaviours, kind in {"sizes": SIZES, "brackets": BRACKETS}.get(which, SLIDES):
        more = '<p:transition advClick="0" advTm="2500"/>' + timing(behaviours, kind)
        slides.append(Slide(slide_xml(tree).replace("</p:clrMapOvr>", "</p:clrMapOvr>" + more), relationships(layout)))
    write_deck(BASE, out, slides)


if __name__ == "__main__":
    main(*sys.argv[1:])
