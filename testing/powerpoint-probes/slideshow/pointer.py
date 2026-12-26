"""Runs the pointer deck (testing/vrt/playback/make_deck.py --pointer) as a slide show on the main
display and records which trigger sequences the pointer starts: the pointer moving onto the first
top box (`onMouseOver`), moving off the second (`onMouseOut`) and a double click on the third
(`onDblClick`), each sequence turning the black box below its shape by a quarter turn. Like
drive.py it brings PowerPoint to the front, so it runs only under the PowerPoint lock:

    lockf /tmp/typeoffice-powerpoint.lock python3 -I pointer.py <deck.pptx> <plan.json> <out-dir>

After each input and a wait for its effect, the show is captured (drive.py's capture, profile and
crop) and `pointer.json` records, per input, the slide shown (by its background, none once the show
has ended) and which of the three boxes stand turned (a box turned by a quarter stands taller than wide: a point above its
resting box is black).
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

from PIL import Image  # noqa: E402

import drive  # noqa: E402
import powerpoint  # noqa: E402

SLIDE_PT = drive.SLIDE_PT
# make_deck.POINTER_SOURCES and POINTER_TURNED.
SOURCES = [(120, 80, 160, 120), (400, 80, 160, 120), (680, 80, 160, 120)]
TURNED = [(110, 330, 180, 90), (390, 330, 180, 90), (670, 330, 180, 90)]
# A point on no shape, where the pointer rests between inputs.
REST_POINT = (480, 500)


def others(name):
    """The dialog windows drive.dialogs finds, less the deck's own window, which PowerPoint may
    title without the file's extension."""
    stem = os.path.splitext(name)[0]
    return [d for d in drive.dialogs(name) if d.strip() != stem]


def centre(box):
    x, y, w, h = box
    return x + w / 2, y + h / 2


def main():
    deck_path, plan_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
    plan = json.load(open(plan_path))
    os.makedirs(out, exist_ok=True)
    name = os.path.basename(deck_path)
    clicker = os.path.join(out, "click-tool")
    powerpoint.tool(os.path.join(HERE, "click.swift"), clicker)
    if others(name):
        raise drive.Stop(f"a dialog is up before the run: {others(name)}")
    opened = False
    readings = []
    try:
        drive.ppt("open POSIX file (item 1 of argv)", deck_path)
        opened = True
        for _ in range(60):
            if name in drive.ppt("return name of every presentation as text"):
                break
            time.sleep(1)
        else:
            raise drive.Stop("the deck did not open")
        time.sleep(2)
        if others(name):
            raise drive.Stop(f"the deck brought up a dialog: {others(name)}")
        sw, sh = drive.screen_points()
        fit = min(sw / SLIDE_PT[0], sh / SLIDE_PT[1])

        def screen(x, y):
            return (sw - SLIDE_PT[0] * fit) / 2 + x * fit, (sh - SLIDE_PT[1] * fit) / 2 + y * fit

        def pointer(mode, point):
            x, y = screen(*point)
            powerpoint.post([clicker, mode, x, y], timeout=30)

        drive.fill_display()
        pointer("--move", REST_POINT)
        drive.ppt("activate\nrun slide show slide show settings of presentation (item 1 of argv)", name)
        time.sleep(drive.SETTLE_S + 1)

        def read(input_):
            raw = os.path.join(out, "capture.png")
            # The show can take a few seconds to cover the display after it starts.
            for attempt in range(6):
                drive.capture(raw)
                img = Image.open(raw)
                try:
                    box = drive.slide_box(img)
                    break
                except drive.Stop:
                    if attempt == 5:
                        # The show has ended: what is on the display is no slide.
                        os.remove(raw)
                        readings.append({"input": input_, "picture": None, "slide": None, "turned": None})
                        return
                    time.sleep(2)
            picture = drive.in_srgb(img).crop(box)
            os.remove(raw)
            n = len(readings) + 1
            picture.save(os.path.join(out, f"pointer-{n}.png"))
            px = picture.load()
            sx, sy = picture.size[0] / SLIDE_PT[0], picture.size[1] / SLIDE_PT[1]
            slide = None
            for i, s in enumerate(plan["slides"]):
                if drive.shows_slide(picture, s["background"]):
                    slide = i + 1
            turned = []
            for x, y, w, h in TURNED:
                # A quarter turn about the centre makes the box h wide and w tall: the point a
                # third of w above the centre is black only when turned.
                cx, cy = x + w / 2, y + h / 2
                level = max(px[int(cx * sx), int((cy - w / 3) * sy)])
                turned.append(level < 40)
            readings.append({"input": input_, "picture": f"pointer-{n}.png", "slide": slide, "turned": turned})

        time.sleep(drive.REST_S)
        read("start, the pointer resting on no shape")
        pointer("--move", centre(SOURCES[0]))
        time.sleep(drive.REST_S)
        read("pointer moved onto the onMouseOver shape")
        pointer("--move", REST_POINT)
        time.sleep(drive.REST_S)
        read("pointer moved off it")
        pointer("--move", centre(SOURCES[1]))
        time.sleep(drive.REST_S)
        read("pointer moved onto the onMouseOut shape")
        pointer("--move", REST_POINT)
        time.sleep(drive.REST_S)
        read("pointer moved off the onMouseOut shape")
        pointer("--move", centre(SOURCES[2]))
        time.sleep(drive.REST_S)
        read("pointer moved onto the onDblClick shape")
        pointer("--double", centre(SOURCES[2]))
        time.sleep(drive.REST_S)
        read("double click on the onDblClick shape")
    finally:
        try:
            drive.end_show()
            time.sleep(1)
        except RuntimeError:
            pass
        if opened:
            try:
                drive.ppt(
                    "if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no",
                    name,
                )
            except RuntimeError:
                pass
        try:
            drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        except RuntimeError:
            pass
        if os.path.exists(clicker):
            os.remove(clicker)
    with open(os.path.join(out, "pointer.json"), "w") as f:
        json.dump({"plan": plan, "readings": readings}, f, indent=1)
        f.write("\n")
    print(json.dumps(readings))


if __name__ == "__main__":
    try:
        powerpoint.undisturbed(main)
    except drive.Stop as e:
        print(json.dumps({"stopped": str(e)}))
        sys.exit(1)
