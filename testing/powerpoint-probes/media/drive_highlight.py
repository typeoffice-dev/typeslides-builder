"""Shows each slide of `highlight.pptx` (make_decks.py) alone as a slide show on the main display and
keeps three pictures of its blue shape: at rest, while the button is held down on it, and after it is
let up. It brings PowerPoint to the front for the burst, so it runs only under the PowerPoint lock,
which it takes for the whole run (../lib/powerpoint.py), and it closes the deck on every way out:

    python3 -I drive_highlight.py <highlight.pptx> <media.json> <out-dir>

Presses go through ../slideshow/click.swift and pictures through `screencapture`, each cut to the
slide (the show letterboxes it in black) and taken from the display's colour space to sRGB.
`highlight.json` gives, per slide and picture, the box's mean colour and the share of its pixels
that differ from its colour at rest by more than a few levels.
"""

import json
import os
import subprocess
import sys
import time

from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
sys.path.insert(0, os.path.join(HERE, "..", "slideshow"))

import powerpoint  # noqa: E402
from drive import KEY_ESC, SLIDE_PT, Stop, capture, end_show, fill_display, in_srgb, osa, ppt, screen_points, slide_box  # noqa: E402

# How far a pixel may move from its colour at rest and still count as unchanged, in levels.
CHANGED = 6


def box_stats(picture, box, rest=None):
    """The box's mean colour in `picture` (sRGB, cut to the slide) and, against `rest`, the share of
    its pixels that changed."""
    w, h = picture.size
    sx, sy = w / SLIDE_PT[0], h / SLIDE_PT[1]
    x, y, bw, bh = box
    # A margin of a tenth keeps the box's antialiased edge out.
    crop = (int((x + bw * 0.1) * sx), int((y + bh * 0.1) * sy), int((x + bw * 0.9) * sx), int((y + bh * 0.9) * sy))
    part = picture.crop(crop).convert("RGB")
    pixels = list(part.getdata())
    mean = [round(sum(p[i] for p in pixels) / len(pixels), 1) for i in range(3)]
    out = {"mean": mean}
    if rest is not None:
        diff = ImageChops.difference(part, rest.crop(crop).convert("RGB"))
        out["changed_share"] = round(sum(1 for p in diff.getdata() if max(p) > CHANGED) / len(pixels), 4)
    # The ring just outside the box shows an outline drawn around it.
    ring = (int((x - 6) * sx), int((y - 6) * sy), int((x + bw + 6) * sx), int((y - 1) * sy))
    out["above_edge_mean"] = [round(v, 1) for v in
                              [sum(p[i] for p in picture.crop(ring).convert("RGB").getdata()) /
                               max(1, (ring[2] - ring[0]) * (ring[3] - ring[1])) for i in range(3)]]
    return out


def main():
    deck_path, cases_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
    cases = json.load(open(cases_path))
    box = cases["highlight_box"]
    os.makedirs(out, exist_ok=True)
    name = os.path.basename(deck_path)
    clicker = os.path.join(out, "click-tool")
    powerpoint.tool(os.path.join(HERE, "..", "slideshow", "click.swift"), clicker)
    sw, sh = screen_points()
    fit = min(sw / SLIDE_PT[0], sh / SLIDE_PT[1])
    px = (sw - SLIDE_PT[0] * fit) / 2 + (box[0] + box[2] / 2) * fit
    py = (sh - SLIDE_PT[1] * fit) / 2 + (box[1] + box[3] / 2) * fit
    report = {"box": box, "slides": []}
    opened = False
    try:
        ppt("open POSIX file (item 1 of argv)", deck_path)
        opened = True
        for _ in range(60):
            if name in ppt("return name of every presentation as text"):
                break
            time.sleep(1)
        else:
            raise Stop("the deck did not open")
        time.sleep(2)
        for number, case in enumerate(cases["highlight_slides"], start=1):
            fill_display()
            powerpoint.post([clicker, "--move", px, py], timeout=30)
            settings = "slide show settings of presentation (item 1 of argv)"
            ppt(
                f"set range type of {settings} to slide show range\n"
                f"set starting slide of {settings} to {number}\n"
                f"set ending slide of {settings} to {number}",
                name,
            )
            ppt(f"activate\nrun slide show {settings}", name)
            time.sleep(4)
            pictures = {}
            for step in ("rest", "held", "after"):
                if step == "held":
                    powerpoint.post([clicker, "--down", px, py], timeout=30)
                    time.sleep(0.6)
                raw = os.path.join(out, f"slide{number}-{step}-raw.png")
                capture(raw)
                img = Image.open(raw)
                picture = in_srgb(img).crop(slide_box(img))
                os.remove(raw)
                picture.save(os.path.join(out, f"slide{number}-{step}.png"))
                pictures[step] = picture
                if step == "held":
                    powerpoint.post([clicker, "--up", px, py], timeout=30)
                    time.sleep(1.0)
            rest = pictures["rest"]
            report["slides"].append({
                "slide": number,
                **case,
                **{step: box_stats(p, box, None if step == "rest" else rest) for step, p in pictures.items()},
            })
            powerpoint.post([clicker, "--key", KEY_ESC], timeout=30)
            time.sleep(1.5)
    finally:
        try:
            end_show()
            time.sleep(1)
        except RuntimeError:
            pass
        if opened:
            try:
                ppt(
                    "if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no",
                    name,
                )
            except RuntimeError:
                pass
        try:
            osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        except RuntimeError:
            pass
        if os.path.exists(clicker):
            os.remove(clicker)
    with open(os.path.join(out, "highlight.json"), "w") as f:
        json.dump(report, f, indent=1)
        f.write("\n")
    print(json.dumps(report))


if __name__ == "__main__":
    powerpoint.hold_lock()

    def reading():
        with powerpoint.Session() as session:
            session.watch(sys.argv[1])
            session.refuse_if_blocked(sys.argv[1])
            main()

    try:
        powerpoint.undisturbed(reading)
    except Stop as e:
        print(json.dumps({"stopped": str(e)}))
        sys.exit(1)
