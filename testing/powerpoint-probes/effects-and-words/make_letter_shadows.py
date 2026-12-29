"""Writes letter-shadows.pptx and letter-shadows.json into <out-dir>: how far the shadows of letters
lie from their edges, and how soft they are, by the size of the letters.

One text box a slide on a 720 x 405 pt slide: the square of Wingdings and the I of Arial Black, yellow,
with a red shadow of the run's own. Hard inner shadows and hard outer ones at two distances over nine
sizes, then further distances and directions, blurred ones, and a square shape of 100 pt with an inner
shadow of its own. letter-shadows.json holds what each slide states: `of` (letters or shape), `kind`,
`size`, `dist` and `blur` in points and `dir` in degrees.

Usage: python3 -I make_letter_shadows.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

from make_deck import BASE, FIXTURES_COMMIT, E, colour  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

SIZES = (10, 20, 40, 80, 160)
BOX = (60, 80, 600, 245)
SQUARE = (310, 150, 100, 100)
NO_LINE = "<a:ln><a:noFill/></a:ln>"


def case(size, dist, blur=0, direction=0, kind="inner", of="letters"):
    return {"of": of, "kind": kind, "size": size, "dist": dist, "blur": blur, "dir": direction}


CASES = (
    [case(size, dist) for size in SIZES for dist in (3, 9)]
    + [case(40, 1.5), case(40, 27), case(40, 9, direction=45), case(160, 27, direction=90)]
    + [case(size, 9) for size in (14, 28, 60, 120)]
    + [case(size, 0, blur=8) for size in SIZES]
    + [case(40, 9, blur=8), case(160, 9, blur=8)]
    + [case(size, dist, kind="outer") for size in (10, 14, 20, 28, 40, 60, 80, 120, 160) for dist in (3, 9)]
    + [case(40, 27, kind="outer"), case(40, 9, direction=45, kind="outer")]
    + [case(size, 4, direction=45, kind="outer") for size in (12, 14, 48)]
    + [case(size, 27, blur=8, kind="outer") for size in (20, 40, 80, 160)]
    + [case(None, 9, of="shape"), case(None, 0, blur=8, of="shape")]
)


def shadow(stated):
    tag = {"inner": "innerShdw", "outer": "outerShdw"}[stated["kind"]]
    more = ' algn="tl" rotWithShape="0"' if stated["kind"] == "outer" else ""
    numbers = f' blurRad="{round(stated["blur"] * E)}" dist="{round(stated["dist"] * E)}" dir="{stated["dir"] * 60000}"'
    return f'<a:effectLst>{colour(tag, "FF0000", numbers + more)}</a:effectLst>'


def letters(stated):
    def run(face, text):
        return (
            f'<a:r><a:rPr lang="en-US" sz="{stated["size"] * 100}">{colour("solidFill", "FFFF00")}{shadow(stated)}'
            f'<a:latin typeface="{face}"/></a:rPr><a:t>{text}</a:t></a:r>'
        )

    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="letters"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(*BOX)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>{NO_LINE}</p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"><a:noAutofit/></a:bodyPr>'
        f'<a:lstStyle/><a:p><a:pPr algn="ctr"/>{run("Wingdings", "n")}{run("Arial Black", "I")}</a:p></p:txBody></p:sp>'
    )


def shape(stated):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="square"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(*SQUARE)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{colour("solidFill", "FFFF00")}{NO_LINE}'
        f"{shadow(stated)}</p:spPr></p:sp>"
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    drawn = {"letters": letters, "shape": shape}
    slides = [Slide(slide_xml(drawn[stated["of"]](stated)), rels) for stated in CASES]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "letter-shadows.pptx"), slides)
    print(len(slides), "slides")
    with open(os.path.join(out, "letter-shadows.json"), "w") as f:
        json.dump(CASES, f, indent=1)


if __name__ == "__main__":
    main()
