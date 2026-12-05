"""Writes one deck per transition case for the transition probe (README.md).

Each case is testing/corpus/decks/generated/latin-bullets.pptx with its first slide's
transition set to the case's extension transition, inside mc:AlternateContent with no
mc:Fallback, so whatever fallback a PowerPoint save holds is PowerPoint's own. A case of a
standard transition with p14:dur shows what PowerPoint writes for an extension attribute,
and a case with a fallback of its own shows whether a save keeps an authored fallback.

Usage: python3 -I make_decks.py <work-dir>; writes <work-dir>/<case>.pptx and cases.json.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")

NAMESPACES = {
    "p14": "http://schemas.microsoft.com/office/powerpoint/2010/main",
    "p15": "http://schemas.microsoft.com/office/powerpoint/2012/main",
    "p159": "http://schemas.microsoft.com/office/powerpoint/2015/09/main",
}

# (case, the namespace the choice requires, the transition's own element[, its fallback])
CASES = [
    ("vortex-l", "p14", '<p14:vortex dir="l"/>'),
    ("vortex-u", "p14", '<p14:vortex dir="u"/>'),
    ("switch-r", "p14", '<p14:switch dir="r"/>'),
    ("flip-l", "p14", '<p14:flip dir="l"/>'),
    ("ripple", "p14", "<p14:ripple/>"),
    ("ripple-lu", "p14", '<p14:ripple dir="lu"/>'),
    ("honeycomb", "p14", "<p14:honeycomb/>"),
    ("prism", "p14", "<p14:prism/>"),
    ("prism-content", "p14", '<p14:prism isContent="1"/>'),
    ("prism-inverted", "p14", '<p14:prism isInverted="1"/>'),
    ("doors-vert", "p14", '<p14:doors dir="vert"/>'),
    ("doors-horz", "p14", '<p14:doors dir="horz"/>'),
    ("window-vert", "p14", '<p14:window dir="vert"/>'),
    ("ferris-l", "p14", '<p14:ferris dir="l"/>'),
    ("gallery-l", "p14", '<p14:gallery dir="l"/>'),
    ("conveyor-l", "p14", '<p14:conveyor dir="l"/>'),
    ("pan-u", "p14", '<p14:pan dir="u"/>'),
    ("pan-l", "p14", '<p14:pan dir="l"/>'),
    ("glitter-diamond", "p14", '<p14:glitter dir="l" pattern="diamond"/>'),
    ("glitter-hexagon", "p14", '<p14:glitter pattern="hexagon"/>'),
    ("warp-in", "p14", '<p14:warp dir="in"/>'),
    ("flythrough-in", "p14", '<p14:flythrough dir="in"/>'),
    ("flythrough-bounce", "p14", '<p14:flythrough hasBounce="1"/>'),
    ("flash", "p14", "<p14:flash/>"),
    ("shred-strip", "p14", '<p14:shred pattern="strip" dir="in"/>'),
    ("shred-rectangle", "p14", '<p14:shred pattern="rectangle"/>'),
    ("reveal-l", "p14", '<p14:reveal dir="l"/>'),
    ("reveal-black", "p14", '<p14:reveal thruBlk="1"/>'),
    ("wheelReverse-1", "p14", '<p14:wheelReverse spokes="1"/>'),
    ("wheelReverse-4", "p14", '<p14:wheelReverse spokes="4"/>'),
    ("prstTrans-curtains", "p15", '<p15:prstTrans prst="curtains"/>'),
    ("prstTrans-fallOver", "p15", '<p15:prstTrans prst="fallOver"/>'),
    ("prstTrans-drape", "p15", '<p15:prstTrans prst="drape"/>'),
    ("prstTrans-wind", "p15", '<p15:prstTrans prst="wind"/>'),
    ("prstTrans-prestige", "p15", '<p15:prstTrans prst="prestige"/>'),
    ("prstTrans-fracture", "p15", '<p15:prstTrans prst="fracture"/>'),
    ("prstTrans-crush", "p15", '<p15:prstTrans prst="crush"/>'),
    ("prstTrans-peelOff", "p15", '<p15:prstTrans prst="peelOff"/>'),
    ("prstTrans-pageCurlDouble", "p15", '<p15:prstTrans prst="pageCurlDouble"/>'),
    ("prstTrans-pageCurlSingle", "p15", '<p15:prstTrans prst="pageCurlSingle"/>'),
    ("prstTrans-airplane", "p15", '<p15:prstTrans prst="airplane"/>'),
    ("prstTrans-origami", "p15", '<p15:prstTrans prst="origami"/>'),
    ("prstTrans-inverted", "p15", '<p15:prstTrans prst="curtains" invX="1"/>'),
    ("morph", "p159", '<p159:morph option="byObject"/>'),
    ("fade-dur", "p14", "<p:fade/>"),
    ("push-dur", "p14", '<p:push dir="u"/>'),
    ("flash-authored-fallback", "p14", "<p14:flash/>", "<p:fade/>"),
]


def transition(requires, element, fallback=None):
    ns = NAMESPACES[requires]
    dur_ns = f' xmlns:p14="{NAMESPACES["p14"]}"' if requires != "p14" else ""
    return (
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        f'<mc:Choice xmlns:{requires}="{ns}"{dur_ns} Requires="{requires}">'
        f'<p:transition spd="slow" p14:dur="1250">{element}</p:transition>'
        "</mc:Choice>"
        + (f'<mc:Fallback><p:transition spd="slow">{fallback}</p:transition></mc:Fallback>' if fallback else "")
        + "</mc:AlternateContent>"
    )


def main(work):
    os.makedirs(work, exist_ok=True)
    with zipfile.ZipFile(BASE) as z:
        parts = {n: z.read(n) for n in z.namelist()}
    slide = parts["ppt/slides/slide1.xml"].decode("utf-8")
    end = slide.index("</p:cSld>") + len("</p:cSld>")
    if slide[end:].startswith("<p:clrMapOvr>"):
        end = slide.index("</p:clrMapOvr>") + len("</p:clrMapOvr>")
    names = []
    for name, requires, element, *fallback in CASES:
        out = dict(parts)
        xml = transition(requires, element, *fallback)
        out["ppt/slides/slide1.xml"] = (slide[:end] + xml + slide[end:]).encode("utf-8")
        with zipfile.ZipFile(os.path.join(work, name + ".pptx"), "w", zipfile.ZIP_DEFLATED) as z:
            for n, data in out.items():
                z.writestr(n, data)
        names.append(name)
    with open(os.path.join(work, "cases.json"), "w") as f:
        json.dump(names, f)


if __name__ == "__main__":
    main(sys.argv[1])
