"""Measures how far series of arrow presses move a shape in PowerPoint's normal view.

    python3 -I probe.py <job dir> <out dir> [<rounds> [<key tool> [<case>...]]]

Writes `nudge.pptx` into <job dir> (one 120 x 60 pt rectangle at (100, 100) pt on a 960 x 540 pt
slide), opens it under the PowerPoint lock, sets the view's zoom to 100 and, for each case of
`CASES` and each round, puts the rectangle back at left 100 pt, selects it, waits a second so no
series runs on, presses → `count` times `gap` ms apart (`keys`, built from keys.swift, with
PowerPoint brought forward for the burst; a key tool already allowed to post input may be named
instead, taking `keys <code> <count> <gap ms>`) and reads the rectangle's left. PowerPoint is hidden
again and the deck closed on every way out; the lock is released only once PowerPoint shows no
dialog, modal state or window on screen. Writes <out dir>/readings.json: per case the moves read in
each round, with the load average at the time.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, PROBES)
sys.path.insert(0, os.path.join(PROBES, "lib"))

import powerpoint  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(PROBES, "..", "corpus", "decks", "generated", "latin-bullets.pptx")
DECK = "nudge.pptx"
RIGHT = 124
# (name, presses, gap in ms): gaps either side of the 150 ms a series is said to hold over, and a
# held key long enough for the step to reach and pass its stated top of 10 points.
CASES = [
    ("gap-100", 6, 100), ("gap-120", 6, 120), ("gap-130", 6, 130), ("gap-140", 6, 140),
    ("gap-145", 6, 145), ("gap-150", 6, 150), ("gap-155", 6, 155),
    ("gap-170", 6, 170), ("gap-250", 6, 250), ("held-40", 36, 40),
]


def ppt(body, timeout=60):
    status, out = powerpoint.osascript(
        f'tell application "Microsoft PowerPoint"\nwith timeout of 50 seconds\n{body}\nend timeout\nend tell',
        timeout=timeout)
    if status != 0:
        raise RuntimeError(out)
    return out


def left():
    return float(ppt(f'return left position of shape 1 of slide 1 of presentation "{DECK}"').replace(",", "."))


def clear():
    """Nothing PowerPoint shows that would hold the next lane up."""
    return powerpoint.blocked([]) == "" and powerpoint.screen_windows() == ""


def main():
    job, out = sys.argv[1], sys.argv[2]
    rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 3
    os.makedirs(out, exist_ok=True)
    if len(sys.argv) > 4:
        press = [sys.argv[4], "keys"]
    else:
        keys = os.path.join(out, "keys")
        subprocess.run(["swiftc", "-O", "-o", keys, os.path.join(HERE, "keys.swift")], check=True)
        press = [keys]
    tree = ('<p:sp><p:nvSpPr><p:cNvPr id="2" name="A"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(100, 100, 120, 60)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            '<a:solidFill><a:srgbClr val="C00000"/></a:solidFill></p:spPr></p:sp>')
    write_deck(BASE, os.path.join(job, DECK),
               [Slide(slide_xml(tree), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))])
    cases = [c for c in CASES if len(sys.argv) <= 5 or c[0] in sys.argv[5:]]
    readings = {name: [] for name, _, _ in cases}
    with powerpoint.locked(), powerpoint.Session() as session:
        powerpoint.launch()
        session.refuse_if_blocked(DECK)
        session.watch(DECK)
        try:
            ppt(f'open POSIX file "{os.path.join(job, DECK)}"')
            time.sleep(4)
            ppt("activate")
            time.sleep(1)
            ppt(f'set zoom of view of document window 1 of presentation "{DECK}" to 100')
            for _ in range(rounds):
                for name, count, gap in cases:
                    ppt(f'set left position of shape 1 of slide 1 of presentation "{DECK}" to 100')
                    ppt(f'select shape 1 of slide 1 of presentation "{DECK}"')
                    time.sleep(1)
                    load = os.getloadavg()[0]
                    subprocess.run([*press, str(RIGHT), str(count), str(gap)], check=True, timeout=60)
                    time.sleep(1)
                    moved = round(left() - 100, 3)
                    readings[name].append({"moved": moved, "load": round(load, 2)})
                    print(name, moved, round(load, 2), flush=True)
        finally:
            try:
                ppt(f'close presentation "{DECK}" saving no')
            except RuntimeError as e:
                print("close:", e, flush=True)
            time.sleep(2)
            powerpoint.osascript('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
            for _ in range(5):
                if clear():
                    break
                subprocess.run(["osascript", os.path.join(PROBES, "cancel-dialog.applescript"), DECK],
                               capture_output=True, timeout=60)
                time.sleep(3)
    with open(os.path.join(out, "readings.json"), "w") as f:
        json.dump(readings, f, indent=1)


main()
