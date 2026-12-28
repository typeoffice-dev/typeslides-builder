"""Shows browsed.pptx (make_deck.py) in PowerPoint's window for a browsed show and reads what the
window is, what it does with the inputs of a show and how it fits the slide at other sizes.

Usage: python3 -I read_show.py <deck.pptx> <out-dir>. Holds the PowerPoint lock (../lib/powerpoint.py;
run.sh starts it under the lock already), brings PowerPoint to the front for the show and hides it
after, and closes the deck, a repaired copy too, on every way out.

Every reading is written into <out-dir>/browsed.json as soon as it is made, with a picture of the
show's window beside it (`<reading>.png`, without its shadow). An input is posted only while
PowerPoint is the front app and the show's window holds the focus, and to a point inside that
window; anything else ends the run. The window is put back to the box it opened with at the end.
"""

import json
import os
import subprocess
import sys
import time

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "slideshow"))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
sys.path.insert(0, HERE)

import drive as show_driver  # noqa: E402
import powerpoint  # noqa: E402
from make_deck import COLOURS  # noqa: E402

KEYS = {"right": 124, "left": 123, "escape": 53, "end": 119, "home": 115}
SETTLE_S = 2.0
# Sizes the window is given, in points: wider and taller than the slide, small, and smaller than any
# window PowerPoint keeps.
SIZES = [(1300, 500), (600, 800), (400, 300), (120, 90)]


class Stop(Exception):
    """A state the run must not carry on through."""


class Browsed:
    def __init__(self, deck, out):
        self.deck = deck
        self.name = os.path.basename(deck)
        self.stem = os.path.splitext(self.name)[0]
        self.out = out
        self.readings = []
        self.window = None
        self.tools = {}
        for tool, source in (("windows", os.path.join(HERE, "windows.swift")),
                             ("click", os.path.join(HERE, "..", "slideshow", "click.swift")),
                             ("mouse", os.path.join(HERE, "..", "shape-editing", "mouse.swift"))):
            path = os.path.join(out, f"{tool}-tool")
            if tool == "windows":
                subprocess.run(["swiftc", "-O", "-o", path, source], check=True)
            else:
                powerpoint.tool(source, path)
            self.tools[tool] = path

    def ask(self, *args):
        """An answer of windows.swift, or None when the window it names is not there."""
        r = subprocess.run([self.tools["windows"], *map(str, args)], capture_output=True, text=True, timeout=30, check=False)
        return json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else None

    def shows(self):
        """The show's window as the window list gives it: the one of the deck's windows that was not
        there before the show began."""
        return [w for w in self.ask("list") or [] if w["id"] not in self.before and w["layer"] == 0 and w["box"][2] > 60]

    def begin(self):
        """Starts the deck's show with the settings it states."""
        self.before = {w["id"] for w in self.ask("list") or []}
        show_driver.ppt("activate\nrun slide show (slide show settings of presentation (item 1 of argv))", self.name)
        time.sleep(3.5)
        opened = self.shows()
        if len(opened) != 1:
            raise Stop(f"{len(opened)} windows came up for the show: {opened}")
        self.window = opened[0]

    def standing(self):
        """The show's window now, or None once it has closed."""
        return next((w for w in self.ask("list") or [] if w["id"] == self.window["id"]), None)

    def guard(self):
        """Ends the run unless PowerPoint is in front with the show's window focused."""
        seen = self.ask("front")
        here = self.standing()
        if here is None:
            raise Stop("the show's window has closed")
        focused = (seen or {}).get("window", {}).get("box")
        if not seen or not seen["front"] or focused is None or any(abs(a - b) > 2 for a, b in zip(focused, here["box"])):
            raise Stop(f"the show's window is not in front: {seen}, {here}")
        return here["box"]

    def key(self, name):
        self.guard()
        powerpoint.post([self.tools["click"], "--key", str(KEYS[name])], timeout=30)
        time.sleep(SETTLE_S)

    def middle(self):
        x, y, w, h = self.guard()
        return x + w / 2, y + h / 2

    def press(self):
        x, y = self.middle()
        powerpoint.post([self.tools["mouse"], "click", str(x), str(y)], timeout=30)
        time.sleep(SETTLE_S)

    def read(self, name, **values):
        """Keeps a reading: the show's window with a picture of it, and `values`."""
        here = self.standing()
        reading = {"reading": name, "window": here, **values}
        if here is not None:
            path = os.path.join(self.out, f"{name}.png")
            subprocess.run(["screencapture", "-x", "-o", "-l", str(here["id"]), path], check=False, timeout=30)
            if os.path.exists(path):
                reading["slide"] = slide_in(path, here["box"])
        self.readings.append(reading)
        with open(os.path.join(self.out, "browsed.json"), "w", encoding="utf-8") as f:
            json.dump(self.readings, f, ensure_ascii=False, indent=1)
            f.write("\n")
        return reading


def slide_in(path, box):
    """The slide found in a picture of the window: its number by its background and its box in
    points from the window's upper left corner; None when no slide's colour is there."""
    img = show_driver.in_srgb(Image.open(path))
    scale = img.width / box[2]
    found = {}
    pixels = img.load()
    step = max(int(scale), 1)
    for y in range(0, img.height, step):
        for x in range(0, img.width, step):
            for number, colour in enumerate(COLOURS, start=1):
                want = tuple(int(colour[i:i + 2], 16) for i in (0, 2, 4))
                if all(abs(a - b) <= show_driver.BACKGROUND_TOLERANCE for a, b in zip(pixels[x, y], want)):
                    b = found.setdefault(number, [x, y, x, y, 0])
                    b[0], b[1] = min(b[0], x), min(b[1], y)
                    b[2], b[3], b[4] = max(b[2], x), max(b[3], y), b[4] + 1
    if not found:
        return None
    number = max(found, key=lambda n: found[n][4])
    x0, y0, x1, y1, _ = found[number]
    return {"number": number, "box": [round(v / scale, 1) for v in (x0, y0, x1 - x0 + step, y1 - y0 + step)]}


def measure(show):
    show.begin()
    title = show.window["title"] or show.stem
    show.read("start", tree=show.ask("tree", title), menus=show.ask("menus"), windows=show.ask("list"))
    show.guard()
    show.key("right")
    show.read("next-key")
    show.press()
    show.read("press")
    show.key("left")
    show.read("back-key")
    # The menu over the slide, and what stays of the show once Escape has closed it.
    x, y = show.middle()
    powerpoint.post([show.tools["mouse"], "right", str(x), str(y)], timeout=30)
    time.sleep(1.0)
    listed = show.ask("list")
    show.read("menu", popup=show.ask("popup"), windows=listed)
    for w in listed or []:
        if w["layer"] > 0:
            path = os.path.join(show.out, f"menu-{w['id']}.png")
            subprocess.run(["screencapture", "-x", "-o", "-l", str(w["id"]), path], check=False, timeout=30)
    powerpoint.post([show.tools["click"], "--key", str(KEYS["escape"])], timeout=30)
    time.sleep(1.0)
    show.read("menu-closed", popup=show.ask("popup"))
    # Other sizes of the window, and the slide in it.
    first = show.window["box"]
    for w, h in SIZES:
        show.guard()
        given = show.ask("size", title, w, h)
        time.sleep(0.8)
        show.read(f"size-{w}x{h}", given=given)
    show.ask("size", title, first[2], first[3])
    show.ask("place", title, first[0], first[1])
    time.sleep(0.8)
    show.read("size-back")
    # To the last slide and past it.
    for name in ("to-slide-2", "to-slide-3", "past-the-end", "past-that"):
        if show.standing() is None:
            break
        show.key("right")
        show.read(name)
    if show.standing() is not None:
        show.key("escape")
    show.read("after-the-end", windows=show.ask("list"), front=show.ask("front"))
    # Escape in the middle of a show; the window opens again as it was left.
    show.begin()
    show.read("again")
    show.key("right")
    show.key("escape")
    show.read("escape", windows=show.ask("list"), front=show.ask("front"))


def main():
    deck, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    name = os.path.basename(deck)
    if show_driver.dialogs(name):
        raise Stop(f"a dialog is up before the run: {show_driver.dialogs(name)}")
    show = Browsed(deck, out)
    try:
        if not show_driver.open_deck(deck):
            raise Stop("the deck did not open")
        time.sleep(2)
        if show_driver.dialogs(name):
            raise Stop(f"the deck brought up a dialog: {show_driver.dialogs(name)}")
        measure(show)
    finally:
        try:
            show_driver.ppt("if (count of slide show windows) > 0 then exit slide show (slide show view of slide show window 1)")
        except RuntimeError:
            pass
        time.sleep(1)
        try:
            show_driver.ppt(
                "if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no",
                name,
            )
        except RuntimeError:
            pass
        show_driver.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        for tool in show.tools.values():
            if os.path.exists(tool):
                os.remove(tool)
    print(json.dumps({"readings": len(show.readings)}))


if __name__ == "__main__":
    powerpoint.hold_lock()
    try:
        with powerpoint.Session() as session:
            session.watch(sys.argv[1])
            main()
    except (Stop, powerpoint.Disturbed) as e:
        print(json.dumps({"stopped": str(e)}, ensure_ascii=False))
        sys.exit(1)
