"""Writes the deck of effects played word by word (`p:iterate`) that repeat, reverse, change their pace
or state a length (README.md 「Words」): on the effect the iterate stands on, on the behaviour it
plays and on the group above it. A text of three words moves down word by word, each word 54 pt in
600 ms and 400 ms after the one before it, so a run of the effect lasts 1400 ms; the middle of each
word, read in its own area, is the time its own copy has played.

Usage: python3 -I words.py <out.pptx>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import NEXT, Case, Tree, ends, shape_target, write, xfrm  # noqa: E402

# The texts, two columns of three rows left of the clock: "HHH HHH HHH" in Arial of 40 pt, whose H
# is 0.722 em wide and whose space 0.278.
SIZE = 40
WORD, SPACE = 3 * 0.722 * SIZE, 0.278 * SIZE
PLACES = {30: (20, 20), 31: (350, 20), 32: (20, 150), 33: (350, 150), 34: (20, 280), 35: (350, 280)}
DOWN = 0.1
UNIT_MS, GAP_MS = 600, 400


def text(spid):
    x, y = PLACES[spid]
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="words {spid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(x, y, 3 * WORD + 2 * SPACE + 10, 50)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"/><a:lstStyle/><a:p><a:pPr algn="l"/>'
        f'<a:r><a:rPr lang="en-US" sz="{SIZE * 100}" b="0"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        '<a:latin typeface="Arial"/></a:rPr><a:t>HHH HHH HHH</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def areas(spid):
    """The area each word of the text `spid` moves in."""
    x, y = PLACES[spid]
    return {
        f"{'ABCDEF'[spid - 30]}{k + 1}": (x + k * (WORD + SPACE) - SPACE / 2, y, WORD + SPACE, 115)
        for k in range(3)
    }


def moved(tree, spid, behaviour="", effect="", group="", gap=f'<p:tmAbs val="{GAP_MS}"/>', back="", fill="hold", ending=""):
    """The group moving the text `spid` down word by word, each level's own attributes given as text."""
    path = (
        f'<p:animMotion origin="layout" path="M 0 0 L 0 {DOWN} E" pathEditMode="relative" ptsTypes="AA"><p:cBhvr>'
        f'<p:cTn id="{tree.id()}" dur="{UNIT_MS}"{behaviour} fill="hold"/>{shape_target(spid)}<p:attrNameLst>'
        "<p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
    )
    iterate = f'<p:iterate type="wd"{back}>{gap}</p:iterate>'
    inner = tree.effect(path, attrs=effect, preset=(42, "path", 0), fill=fill, ending=ending + iterate)
    return tree.group([inner], attrs=group)


def slide(name, *variants, events=()):
    tree = Tree()
    spids = list(PLACES)[: len(variants)]
    groups = [moved(tree, spid, **variant) for spid, variant in zip(spids, variants)]
    marks = {name: area for spid in spids for name, area in areas(spid).items()}
    return Case(
        name, tree.timing(tree.main([tree.click(groups, auto=True)])), events=list(events), dials=(),
        shapes="".join(text(spid) for spid in spids), marks=marks,
    )


def cases():
    twice, back = ' repeatCount="2000"', ' autoRev="1"'
    return [
        slide("effect", {}, {"effect": twice}, {"effect": back}, {"effect": ' spd="50000"'}, {"effect": ' repeatDur="2000"'},
              {"effect": ' dur="1000"'}),
        slide("others", {"behaviour": twice}, {"group": twice}, {"effect": twice + back}, {"group": back},
              {"group": ' spd="50000"'}, {"group": ' dur="1200"'}),
        slide("shaped", {"effect": ' tmFilter="0,0; .5,1; 1,0"' + twice}, {"effect": ' accel="50000"' + twice},
              {"effect": twice, "fill": "remove"}, {"effect": twice, "gap": '<p:tmPct val="50000"/>'},
              {"effect": twice, "back": ' backwards="1"'}, {"effect": ' dur="300"' + twice}),
        slide("until-next", {"effect": ' repeatCount="indefinite"', "ending": ends(NEXT)}, {"effect": ' repeatCount="1500"'},
              {"effect": ' repeatCount="2500"' + back}, {"effect": ' accel="50000" decel="50000"' + back},
              {"effect": ' spd="200000"' + twice}, {"effect": ' dur="1000"' + back}, events=[("onNext", 3500, 30)]),
    ]


if __name__ == "__main__":
    write(cases(), sys.argv[1])
