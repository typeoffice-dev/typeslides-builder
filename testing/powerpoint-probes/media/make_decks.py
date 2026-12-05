"""Writes the media probe decks (README.md) over latin-bullets.pptx's masters.

- `gif.pptx`: one slide of five animated GIFs side by side, each two frames (red, green) looping
  without end, with the delays in DELAYS (hundredths of a second), and under them two GIFs of
  20 hundredths a frame whose loop count is LOOPS (`None`: no NETSCAPE2.0 extension); the slide
  advances after 4 s, so a movie of it shows each GIF's frame rate and how often it plays.
- `highlight.pptx`: three slides, each a blue shape running `ppaction://noaction` on a click: a
  box with `highlightClick="1"`, the box without it, and an ellipse with it (HIGHLIGHT_SLIDES).

Usage: python3 -I make_decks.py <out-dir>; also writes `<out-dir>/media.json`, the boxes the
readers check and the slide-show driver's plan for `highlight.pptx`.
"""

import io
import json
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
# The GIFs' frame delays, in hundredths of a second.
DELAYS = [0, 1, 2, 5, 10]
# The loop counts of the lower GIFs: the NETSCAPE2.0 value, or `None` for no extension.
LOOPS = [1, None]
LOOP_TOP = 375.0
GIF_BOX = 150.0
GIF_TOP = 195.0
BACKGROUND = "FFFFFF"
# Off the screen's middle, where a system prompt would cover it.
HIGHLIGHT_BOX = [600.0, 120.0, 300.0, 160.0]
# Each highlight slide's geometry and whether its link highlights the click.
HIGHLIGHT_SLIDES = [("rect", True), ("rect", False), ("ellipse", True)]


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def slide(tree, transition=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg(BACKGROUND)}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>"
    )


def gif(delay, loop=0):
    """A 16 by 16 GIF of a red frame and a green frame, `delay` hundredths each, its NETSCAPE2.0
    loop count `loop` (0 without end), or no such extension for `None`."""
    frames = [Image.new("RGB", (16, 16), c) for c in ((255, 0, 0), (0, 160, 0))]
    out = io.BytesIO()
    looping = {} if loop is None else {"loop": loop}
    # Pillow takes the delay in ms and writes it in hundredths.
    frames[0].save(out, "GIF", save_all=True, append_images=frames[1:], duration=delay * 10,
                   disposal=1, optimize=False, **looping)
    return out.getvalue()


def picture(spid, rid, box):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="Gif {spid}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def button(geometry, highlight):
    attr = ' highlightClick="1"' if highlight else ""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Button"><a:hlinkClick r:id="" action="ppaction://noaction"{attr}/>'
        f'</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*HIGHLIGHT_BOX)}'
        f'<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="3080D0"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    layout = ("rIdL", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    boxes = []
    tree = ""
    media = {}
    rels = [layout]
    for i, delay in enumerate(DELAYS):
        box = [30.0 + i * (GIF_BOX + 30.0), GIF_TOP, GIF_BOX, GIF_BOX]
        boxes.append({"delay_cs": delay, "box": box})
        name = f"image{i + 1}.gif"
        media[name] = gif(delay)
        rels.append((f"rIdG{i}", IMAGE_REL, f"../media/{name}"))
        tree += picture(10 + i, f"rIdG{i}", box)
    loops = []
    for i, loop in enumerate(LOOPS):
        box = [30.0 + i * (GIF_BOX + 30.0), LOOP_TOP, GIF_BOX, GIF_BOX]
        loops.append({"loop": loop, "box": box})
        name = f"loop{i + 1}.gif"
        media[name] = gif(20, loop)
        rels.append((f"rIdL{i}", IMAGE_REL, f"../media/{name}"))
        tree += picture(20 + i, f"rIdL{i}", box)
    advance = '<p:transition advTm="4000"/>'
    write_deck(BASE, os.path.join(out, "gif.pptx"), [Slide(slide(tree, advance), relationships(*rels), media)])
    write_deck(
        BASE,
        os.path.join(out, "highlight.pptx"),
        [Slide(slide(button(g, h)), relationships(layout)) for g, h in HIGHLIGHT_SLIDES],
    )
    hold = [
        {"do": "shot"},
        {"do": "down", "shape": HIGHLIGHT_BOX},
        {"do": "wait", "s": 0.6},
        {"do": "shot"},
        {"do": "up"},
        {"do": "wait", "s": 1.0},
        {"do": "shot"},
    ]
    plan = {"slides": [{"background": BACKGROUND, "script": hold} for _ in HIGHLIGHT_SLIDES]}
    with open(os.path.join(out, "media.json"), "w") as f:
        cases = {
            "gifs": boxes,
            "loops": loops,
            "highlight_box": HIGHLIGHT_BOX,
            "highlight_slides": [{"geometry": g, "highlight_click": h} for g, h in HIGHLIGHT_SLIDES],
            "plan": plan,
        }
        json.dump(cases, f, indent=1)
        f.write("\n")
    with open(os.path.join(out, "highlight-plan.json"), "w") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
