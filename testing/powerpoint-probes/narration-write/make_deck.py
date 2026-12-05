"""Writes the deck the narration write probe narrates (README.md): two slides over
latin-bullets.pptx's masters, each with its own flat background so a movie frame names its slide,
the first with two click steps (0.5 s fades of a white box on the left and one in the middle),
the second with one (the white box on the left); and a 48 kHz mono tone to record from.

Usage: python3 -I make_deck.py <out-dir>
Writes base.pptx, deck.json (the backgrounds read_movie.py names slides by) and tone.wav.
"""

import io
import json
import math
import os
import struct
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

import importlib.util  # noqa: E402

from probe_deck import LAYOUT_REL, Slide, relationships, write_deck  # noqa: E402

_spec = importlib.util.spec_from_file_location("narration_deck", os.path.join(HERE, "..", "narration", "make_deck.py"))
narration = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(narration)

# read_movie.py samples the box centres at x 180, 480 and 780 pt, y 270 pt.
LEFT = (80, 170, 200, 200)
MIDDLE = (380, 170, 200, 200)
RATE = 48000


def fade(ctn, spid):
    """A 0.5 s fade entrance of `spid` on a click, with time node ids from `ctn`."""
    return (
        f'<p:par><p:cTn id="{ctn}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst>'
        f'<p:childTnLst><p:par><p:cTn id="{ctn + 1}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
        f'<p:childTnLst><p:par><p:cTn id="{ctn + 2}" presetID="10" presetClass="entr" presetSubtype="0" '
        'fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'<p:set><p:cBhvr><p:cTn id="{ctn + 3}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/>'
        f'</p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst>'
        '<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/>'
        f'</p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{ctn + 4}" dur="500"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
        '</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
    )


def timing(steps, built):
    bld = "".join(f'<p:bldP spid="{s}" grpId="0" animBg="1"/>' for s in built)
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        f'<p:childTnLst>{steps}</p:childTnLst></p:cTn>'
        '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst>'
        f'</p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst>{bld}</p:bldLst></p:timing>'
    )


def tone(freq, seconds):
    """A mono 16-bit 48 kHz WAV of a sine at `freq` Hz, half of full scale."""
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(
            struct.pack("<h", int(16384 * math.sin(2 * math.pi * freq * i / RATE)))
            for i in range(int(RATE * seconds))))
    return out.getvalue()


def main(out_dir):
    first = narration.slide(
        narration.box(2, "left", LEFT, "FFFFFF") + narration.box(3, "middle", MIDDLE, "FFFFFF"),
        narration.BACKGROUNDS[0], "", timing(fade(3, 2) + fade(8, 3), (2, 3)))
    second = narration.slide(narration.box(2, "left", LEFT, "FFFFFF"), narration.BACKGROUNDS[1], "",
                             timing(fade(3, 2), (2,)))
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    write_deck(narration.BASE, os.path.join(out_dir, "base.pptx"), [Slide(first, rels, {}), Slide(second, rels, {})])
    with open(os.path.join(out_dir, "deck.json"), "w") as f:
        json.dump({"backgrounds": narration.BACKGROUNDS[:2], "tones": {"700": "narration"}}, f, indent=1)
    with open(os.path.join(out_dir, "tone.wav"), "wb") as f:
        f.write(tone(700, 6))


if __name__ == "__main__":
    main(sys.argv[1])
