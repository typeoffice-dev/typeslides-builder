"""Writes leaning-shadows.pptx, leaning-reflections.pptx and leaning.json into <out-dir>: about which box the outer
shadow of a run's letters is scaled and skewed, and what the distance it lies at goes by.

One text box a slide on a 720 x 405 pt slide. Only the letters under test have a fill: yellow squares of
Wingdings with a red shadow of the run's own; the words round them take their room and draw nothing. The box
of the run, of its line, of its paragraph and of the body differ in every slide, so the point that stays
where it is under a shadow scaled about `@algn` tells which of them it is taken from. The slides after them
hold shadows of the letters' own size, 100 pt away and nearer: squares of 8 to 160 pt alone, and squares in
lines of other sizes and faces. Then come inner shadows, `inner`, of squares alone and beside larger letters,
and last a shape of 160 x 80 pt whose shadow is scaled and skewed at once. leaning-reflections.pptx turns the
shape and letters over in the same ways, with no fade. leaning.json holds what each slide of each deck states:
`case`, the name of its body, and the attributes of its shadow or its `mirror`, `dist` and `blur` in points, angles in
degrees and scales in percent.

Usage: python3 -I make_leaning_shadows.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

from make_deck import BASE, FIXTURES_COMMIT, E  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

PLACE = (60, 40, 560, 300)
SHAPE = (260, 160, 160, 80)
INSETS = (20, 10, 30, 15)


def words(text, size, face="Arial"):
    """Words that take their room and draw nothing."""
    return (text, size, False, face)


def squares(text, size):
    return (text, size, True, "Wingdings")


# Each body: its paragraphs, a paragraph its lines, a line its runs.
BODIES = {
    "small between large": [[[words("HH", 40), squares("n", 24), words("HHH", 60)], [words("HH", 30)]], [[words("HHHH", 20)]]],
    "large between small": [[[words("HH", 20), squares("n", 60), words("HHH", 24)], [words("HH", 30)]], [[words("HHHH", 20)]]],
    "second line": [[[words("HHHH", 60)], [words("HH", 40), squares("n", 24), words("H", 30)]], [[words("HHHH", 20)]]],
    "second paragraph": [[[words("HHHH", 40)], [words("HH", 30)]], [[words("HH", 24), squares("n", 36), words("H", 48)]]],
    "two squares": [[[words("HH", 40), squares("n n", 24), words("HHH", 60)]], [[words("HHHH", 20)]]],
    "two runs": [[[words("H", 40), squares("n", 24), words("H", 60), squares("n", 40)]], [[words("HHHH", 20)]]],
    "alone": [[[squares("n", 48)]]],
    "wrapped": [[[squares("nn nn nn nn nn nn nn nn nn", 48)]]],
}
SIZES = (8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 44, 54, 60, 66, 72, 80, 88, 96, 120, 160)
# Bodies of one line, by the size and the face of what is largest in it.
LINES = {f"alone at {size}": [[[squares("n", size)]]] for size in SIZES}
LINES |= {f"beside letters of {size}": [[[words("H", size), squares("n", size)]]] for size in (10, 20, 40, 48, 60, 80)}
LINES |= {f"before letters of {size}": [[[squares("n", 24), words("H", size)]]] for size in (24, 36, 40, 48, 60, 80)}
LINES |= {f"before {face} of {size}": [[[squares("n", 24), words("H", size, face)]]]
          for face in ("Arial Black", "Calibri", "Malgun Gothic", "Times New Roman") for size in (40, 60)}
LINES |= {f"100 before {face} of 150": [[[squares("n", 100), words("H", 150, face)]]] for face in ("Arial", "Calibri", "Malgun Gothic")}
LINES |= {f"{size} before Arial of 150": [[[squares("n", size), words("H", 150)]]] for size in (60, 140)}
LINES["one line"] = [[[words("HH", 40), squares("n", 24), words("HHH", 60)]]]
LINES["a paragraph after it"] = [[[words("HH", 40), squares("n", 24), words("HHH", 60)]], [[words("HHHH", 20)]]]


def run_xml(run, effects, more=""):
    text, size, drawn, face = run
    fill = '<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>' + effects if drawn else "<a:noFill/>"
    return f'<a:r><a:rPr lang="en-US" sz="{size * 100}"{more if drawn else ""}>{fill}<a:latin typeface="{face}"/></a:rPr><a:t>{text}</a:t></a:r>'


def shadow(stated):
    colour = '<a:srgbClr val="FF0000"/>'
    if stated.get("mirror"):
        turned = "".join(f' {name}="{round(stated[name] * unit)}"' for name, unit in (("sx", 1000), ("sy", 1000), ("kx", 60000), ("ky", 60000)) if name in stated)
        return (
            '<a:effectLst><a:reflection blurRad="0" stA="100000" stPos="0" endA="100000" endPos="100000" dist="0" dir="0" fadeDir="5400000"'
            f'{turned} algn="{stated["algn"]}" rotWithShape="0"/></a:effectLst>'
        )
    if stated.get("inner"):
        return f'<a:effectLst><a:innerShdw blurRad="0" dist="{round(stated["dist"] * E)}" dir="0">{colour}</a:innerShdw></a:effectLst>'
    numbers = {
        "blurRad": round(stated.get("blur", 0) * E),
        "dist": round(stated.get("dist", 0) * E),
        "dir": round(stated.get("dir", 0) * 60000),
        "sx": round(stated["sx"] * 1000) if "sx" in stated else None,
        "sy": round(stated["sy"] * 1000) if "sy" in stated else None,
        "kx": round(stated["kx"] * 60000) if "kx" in stated else None,
        "ky": round(stated["ky"] * 60000) if "ky" in stated else None,
        "algn": stated.get("algn"),
        "rotWithShape": stated.get("turns", 0),
    }
    said = "".join(f' {name}="{value}"' for name, value in numbers.items() if value is not None)
    return f"<a:effectLst><a:outerShdw{said}>{colour}</a:outerShdw></a:effectLst>"


def shape(stated):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="shape"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*SHAPE)}<a:prstGeom prst="rect"><a:avLst/>'
        f'</a:prstGeom><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:ln><a:noFill/></a:ln>{shadow(stated)}</p:spPr></p:sp>'
    )


def body(stated):
    if stated["case"] == "a shape":
        return shape(stated)
    effects = shadow(stated)
    more = stated.get("run", "")
    paragraphs = []
    for lines in {**BODIES, **LINES}[stated["case"]]:
        runs = "<a:br><a:rPr lang=\"en-US\" sz=\"2000\"/></a:br>".join("".join(run_xml(r, effects, more) for r in line) for line in lines)
        paragraphs.append(f'<a:p><a:pPr algn="{stated.get("across", "l")}">{stated.get("spacing", "")}</a:pPr>{runs}</a:p>')
    left, top, right, bottom = (v * E for v in INSETS)
    at = xfrm(*PLACE)
    if "turn" in stated:
        at = at.replace("<a:xfrm>", f'<a:xfrm rot="{stated["turn"] * 60000}">')
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="body"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{at}'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square" vert="{stated.get("vert", "horz")}" lIns="{left}" tIns="{top}" rIns="{right}" bIns="{bottom}" '
        f'anchor="{stated.get("anchor", "t")}">{stated.get("inside", "<a:noAutofit/>")}</a:bodyPr><a:lstStyle/>{"".join(paragraphs)}</p:txBody></p:sp>'
    )


DOWN = {"dist": 100, "dir": 90}
ASIDE = {"dist": 100, "dir": 0}
HALF = {"sx": 50, "sy": 50}


def cases():
    first = "small between large"
    out = []

    def add(case, **stated):
        out.append({"case": case, **stated})

    # Where a shadow of its own size stands, then the point each alignment keeps, from both sides.
    for way in (DOWN, ASIDE):
        add(first, **way)
        for algn in ("tl", "ctr", "br"):
            add(first, algn=algn, **HALF, **way)
    for algn in (None, "t", "l", "r", "b", "tr", "bl"):
        add(first, **({"algn": algn} if algn else {}), **HALF, **DOWN)
    # What leans alone, what is turned over, and all of it together.
    for algn in ("tl", "ctr", "br"):
        add(first, kx=30, algn=algn, **DOWN)
        add(first, ky=30, algn=algn, **DOWN)
    add(first, sy=-50, algn="bl", **ASIDE)
    add(first, sx=-50, algn="bl", **DOWN)
    add(first, sx=150, sy=50, kx=30, algn="bl", **DOWN)
    add(first, sx=50, sy=150, kx=-20, ky=10, algn="br", **ASIDE)
    # The same in other bodies, and in other places of the body.
    for case in list(BODIES)[1:]:
        for algn in ("tl", "ctr", "br"):
            add(case, algn=algn, **HALF, **DOWN)
    for across in ("ctr", "r"):
        for algn in ("tl", "br"):
            add(first, algn=algn, across=across, **HALF, **DOWN)
    for algn in ("tl", "br"):
        add(first, algn=algn, anchor="b", **HALF, **DOWN)
        add(first, algn=algn, spacing='<a:lnSpc><a:spcPct val="200000"/></a:lnSpc><a:spcBef><a:spcPts val="3000"/></a:spcBef>', **HALF, **DOWN)
        add(first, algn=algn, run=' baseline="30000"', **HALF, **DOWN)
    # The other parts of a run, and letters turned with their body.
    add(first, algn="bl", run=' u="sng" strike="sngStrike"', **HALF, **DOWN)
    for turns in (0, 1):
        add("alone", turn=30, turns=turns, **ASIDE)
        add("alone", turn=30, turns=turns, sy=50, kx=30, algn="bl", **ASIDE)
        add("alone", vert="vert", turns=turns, **ASIDE)
        add("alone", vert="vert", turns=turns, sy=50, kx=30, algn="bl", **ASIDE)
    # Whether the blur is scaled with the letters.
    add("alone", blur=12, **DOWN)
    add("alone", blur=12, sy=50, algn="bl", **DOWN)
    add("alone", blur=12, sx=50, algn="bl", **DOWN)
    add("alone", blur=12, sx=200, sy=200, algn="bl", **DOWN)
    # What decks state.
    for blur in (0, 60007 / E):
        add(first, blur=blur, dist=200025 / E, dir=250, sy=30, kx=-30, algn="bl")
        add(first, blur=blur, dir=25, sy=-30, kx=13.34, algn="bl")
    add(first, blur=19, sx=103, sy=103, algn="ctr")
    add(first, dist=20000 / E, dir=90, sx=0, sy=0)
    add(first, blur=2, dist=2, dir=55, sx=96, sy=96, algn="tl")
    # How far a shadow of the letters' own size lies, by their size, by what stands beside them and by what it states.
    for case in ("large between small", "second line", "second paragraph", "two squares", "two runs", *LINES):
        if "of 150" not in case:
            add(case, **ASIDE)
    for case in ("alone at 18", "alone at 40"):
        for dist in (0.25, 0.5, 1, 2, 3, 5, 10, 20, 50):
            add(case, dist=dist, dir=0)
    for percent in (50, 200):
        add(first, spacing=f'<a:lnSpc><a:spcPct val="{percent}000"/></a:lnSpc>', **ASIDE)
    add("alone at 80", inside='<a:normAutofit fontScale="50000"/>', **ASIDE)
    for dist in (0.3, 0.35, 0.39, 0.4, 0.41, 0.45):
        add("alone at 40", dist=dist, dir=0)
    for case in ("alone at 60", "alone at 120", "alone at 160", *(name for name in LINES if "of 150" in name)):
        add(case, dist=40, inner=True)
    for stated in (
        {"sy": 50, "kx": 30, "algn": "bl"},
        {"sx": 150, "sy": 50, "kx": 30, "algn": "bl"},
        {"sx": 50, "kx": 30, "algn": "bl"},
        {"sx": 50, "sy": 150, "ky": 10, "algn": "br"},
        {"sx": 50, "sy": 150, "kx": -20, "ky": 10, "algn": "br"},
        {"sx": 200, "sy": -30, "kx": 13.34, "algn": "bl"},
    ):
        add("a shape", **stated)
    return out


def mirrors():
    return [
        {"case": case, "mirror": True, **stated}
        for case in ("a shape", "alone at 72")
        for stated in (
            {"sy": -100, "algn": "bl"},
            {"sy": -100, "kx": 30, "algn": "bl"},
            {"sx": 50, "sy": -100, "kx": 30, "algn": "bl"},
            {"sx": 50, "sy": -50, "kx": 20, "ky": 10, "algn": "br"},
        )
    ]


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    decks = {"leaning-shadows": cases(), "leaning-reflections": mirrors()}
    for name, listed in decks.items():
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), [Slide(slide_xml(body(stated)), rels) for stated in listed])
        print(name, len(listed), "slides")
    with open(os.path.join(out, "leaning.json"), "w") as f:
        json.dump(decks, f, indent=1)


if __name__ == "__main__":
    main()
