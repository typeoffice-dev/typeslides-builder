"""Writes the deck a slide show is recorded over (README.md): two slides over latin-bullets.pptx's
masters, the first with two click steps, a trigger shape that fades a third box in, and a sound
whose icon pauses and resumes it on a click, the second with one click step.

Usage: python3 -I make_deck.py <out-dir>
Writes show-events.pptx and boxes.json, the box of every shape the recording clicks, in points.
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import write_deck  # noqa: E402

_spec = importlib.util.spec_from_file_location("narration_deck", os.path.join(HERE, "..", "narration", "make_deck.py"))
narration = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(narration)

BOXES = {"first": (80, 140, 160, 160), "second": (300, 140, 160, 160), "trigger": (80, 360, 200, 80),
         "triggered": (520, 140, 160, 160), "sound": (720, 360, 80, 80)}
TONE_SECONDS = 8


def fade(ctn, spid, node_type):
    """A 0.5 s fade entrance of `spid` with time node ids from `ctn`."""
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" '
        f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr>'
        f'<p:cTn id="{ctn + 1}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName>'
        '</p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>'
        f'<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{ctn + 2}" dur="500"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
    )


def click(ctn, effect):
    """One click step of the main sequence holding `effect`, with time node ids from `ctn`."""
    return (
        f'<p:par><p:cTn id="{ctn}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst>'
        f'<p:childTnLst><p:par><p:cTn id="{ctn + 1}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
        f'<p:childTnLst>{effect}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
    )


def main_seq(steps):
    return (
        '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        f'<p:childTnLst>{steps}</p:childTnLst></p:cTn>'
        '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
    )


def interactive(ctn, trigger, effect):
    """An interactive sequence started by a click on `trigger`, as PowerPoint writes one."""
    return (
        f'<p:seq concurrent="1" nextAc="seek"><p:cTn id="{ctn}" restart="whenNotActive" fill="hold" '
        'evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0">'
        f'<p:tgtEl><p:spTgt spid="{trigger}"/></p:tgtEl></p:cond></p:stCondLst><p:endSync evt="end" delay="0">'
        f'<p:rtn val="all"/></p:endSync><p:childTnLst>{click(ctn + 1, effect).replace(" delay=\"indefinite\"", " delay=\"0\"", 1)}'
        '</p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onClick" delay="0">'
        f'<p:tgtEl><p:spTgt spid="{trigger}"/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
    )


def toggle(ctn, spid):
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="2" presetClass="mediacall" presetSubtype="0" fill="hold" '
        'nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'<p:cmd type="call" cmd="togglePause"><p:cBhvr><p:cTn id="{ctn + 1}" dur="1" fill="hold"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>'
    )


def audio_node(ctn, spid):
    return (
        f'<p:audio><p:cMediaNode vol="80000"><p:cTn id="{ctn}" fill="hold" display="0"><p:stCondLst>'
        '<p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0">'
        f'<p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/>'
        '</p:tgtEl></p:cMediaNode></p:audio>'
    )


def timing(body, built):
    bld = "".join(f'<p:bldP spid="{s}" grpId="0" animBg="1"/>' for s in built)
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        f'<p:childTnLst>{body}</p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst>{bld}</p:bldLst></p:timing>'
    )


def first_slide():
    tree = (narration.box(2, "first", BOXES["first"], "FFFFFF") + narration.box(3, "second", BOXES["second"], "FFFF00")
            + narration.box(4, "trigger", BOXES["trigger"], "404040")
            + narration.box(5, "triggered", BOXES["triggered"], "00FFFF")
            + narration.audio_pic(6, "Sound 500", BOXES["sound"]))
    steps = click(3, fade(5, 2, "clickEffect")) + click(8, fade(10, 3, "clickEffect"))
    body = (main_seq(steps) + interactive(13, 4, fade(16, 5, "clickEffect"))
            + interactive(19, 6, toggle(22, 6)) + audio_node(24, 6))
    xml = narration.slide(tree, narration.BACKGROUNDS[0], '<p:transition/>', timing(body, (2, 3, 5)))
    return ("first", xml, narration.audio_rels(6, "tone500.wav"), {"tone500.wav": narration.tone(500, TONE_SECONDS)})


def second_slide():
    xml = narration.slide(narration.box(2, "late", BOXES["first"], "FFFFFF"), narration.BACKGROUNDS[1],
                          '<p:transition/>', timing(main_seq(click(3, fade(5, 2, "clickEffect"))), (2,)))
    return ("second", xml, [], {})


def main(out_dir):
    cases = [first_slide(), second_slide()]
    path = os.path.join(out_dir, "show-events.pptx")
    write_deck(narration.BASE, path, narration.slides_of([(n, x, r, m, {}) for n, x, r, m in cases]))
    narration.add_parts(path, None)
    with open(os.path.join(out_dir, "boxes.json"), "w") as f:
        json.dump({"slide_points": [960, 540], "boxes": BOXES}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
