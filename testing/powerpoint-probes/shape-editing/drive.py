"""Drives PowerPoint on screen through the decks make_screen_decks.py writes and prints one JSON line
per reading. It brings PowerPoint to the front, so it runs only with the person's consent and only
under the PowerPoint lock, which it takes for the whole burst unless its caller holds it
(../lib/powerpoint.py), and it closes every deck it opened on every way out:

    python3 -I drive.py <deck dir> <shot dir> <tools dir> <reading...>

<tools dir> holds `mouse` (mouse.swift, built by ../lib/powerpoint.py) and `ppt-windows` (../screen-readings/ppt-windows.swift),
compiled. Readings: explore, merge, points, freeform, warp, crop. Every reading opens its deck,
brings PowerPoint to the front, acts through mouse events and the ribbon's accessibility elements,
saves a copy of the deck where it changed it, and closes the deck without saving; at the end
PowerPoint is hidden again. Escape is the only key posted to a dialog.
"""

import json
import os
import subprocess
import sys
import time

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint  # noqa: E402
from make_screen_decks import MARK_SIDE, MARKERS, MERGES, STROKES  # noqa: E402

KEY_ESC = 53


class Stop(Exception):
    """A state the run must not carry on through."""


def osa(script, timeout=60):
    r = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def jxa(script, *args, timeout=120):
    r = subprocess.run(["osascript", "-l", "JavaScript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body):
    return osa(f'tell application "Microsoft PowerPoint"\nwith timeout of 40 seconds\n{body}\nend timeout\nend tell')


def sysev(body):
    return osa(f'tell application "System Events" to tell process "Microsoft PowerPoint"\n{body}\nend tell')


TOOLS = ""


def dump(want=""):
    """Every accessibility element of PowerPoint's front window and open menus whose title or
    description holds `want`: role, title, description, value, x, y, w, h (ax.swift)."""
    r = subprocess.run([os.path.join(TOOLS, "ax"), "dump", want], capture_output=True, text=True, timeout=120)
    return [line.split("\t") for line in r.stdout.splitlines() if line]


def find(name, role=None):
    """The first element titled or described `name`, and its centre; raises when none is."""
    for row in dump(name):
        if name in (row[1], row[2]) and (role is None or row[0] == role):
            x, y, w, h = (float(v) for v in row[4:8])
            return row, (x + w / 2, y + h / 2)
    raise Stop(f"no control named {name} ({len(dump())} elements read)")


def press(name, role=None):
    """AXPress on the first element titled or described `name`; answers its row."""
    row, _ = find(name, role)
    args = [os.path.join(TOOLS, "ax"), "press", name] + ([role] if role else [])
    subprocess.run(args, capture_output=True, text=True, timeout=60)
    time.sleep(0.8)
    return row


class Mapping:
    def __init__(self, shot, win):
        img = Image.open(shot).convert("RGB")
        _, wx, wy, ww, _ = win
        scale = img.size[0] / ww
        big = [b for b in blobs(img) if b[0] > 50][:2]
        if len(big) != 2:
            raise Stop(f"markers not found in {shot}: {big}")
        big.sort(key=lambda b: b[1])
        tl, br = [((b[1] + b[3]) / 2 / scale + wx, (b[2] + b[4]) / 2 / scale + wy) for b in big]
        itl = [v + MARK_SIDE / 2 for v in MARKERS["MarkTL"]]
        ibr = [v + MARK_SIDE / 2 for v in MARKERS["MarkBR"]]
        self.sx = (br[0] - tl[0]) / (ibr[0] - itl[0])
        self.sy = (br[1] - tl[1]) / (ibr[1] - itl[1])
        self.ox = tl[0] - itl[0] * self.sx
        self.oy = tl[1] - itl[1] * self.sy
        self.scale = scale
        self.win = win

    def pt(self, xin, yin):
        return self.ox + xin * self.sx, self.oy + yin * self.sy

    def inches(self, sx, sy):
        return (sx - self.ox) / self.sx, (sy - self.oy) / self.sy


def blobs(img):
    px = img.load()
    w, h = img.size
    seen = set()
    found = []
    for y in range(0, h, 2):
        for x in range(0, w, 2):
            if (x, y) in seen:
                continue
            r, g, b = px[x, y][:3]
            if not (r > 200 and g < 90 and b > 200):
                continue
            stack = [(x, y)]
            x0 = x1 = x
            y0 = y1 = y
            n = 0
            while stack:
                cx, cy = stack.pop()
                if (cx, cy) in seen or not (0 <= cx < w and 0 <= cy < h):
                    continue
                rr, gg, bb = px[cx, cy][:3]
                if not (rr > 200 and gg < 90 and bb > 200):
                    continue
                seen.add((cx, cy))
                n += 1
                x0, x1, y0, y1 = min(x0, cx), max(x1, cx), min(y0, cy), max(y1, cy)
                stack.extend(((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)))
            found.append((n, x0, y0, x1, y1))
    found.sort(reverse=True)
    return found


class Run:
    def __init__(self, deck_dir, shot_dir, tools):
        self.deck_dir, self.shot_dir, self.tools = deck_dir, shot_dir, tools
        self.decks = []
        self.fronted = False
        self.session = powerpoint.Session()

    def emit(self, item, **values):
        print(json.dumps({"item": item, "at": time.strftime("%H:%M:%S"), **values}, ensure_ascii=False), flush=True)

    def foreign_dialogs(self):
        out = sysev(
            'set r to ""\nrepeat with w in windows\nif subrole of w is "AXDialog" then set r to r & (name of w) & linefeed\n'
            "end repeat\nreturn r"
        )
        return [n for n in out.splitlines() if n.strip() and not any(n.startswith(d) for d in self.decks)]

    def check_dialogs(self):
        found = self.foreign_dialogs()
        if found:
            time.sleep(1.0)
            found = self.foreign_dialogs()
        if found:
            raise Stop(f"dialog not caused by this run: {found}")

    def open(self, deck):
        self.check_dialogs()
        self.session.watch(deck + ".pptx")
        ppt(f'open POSIX file "{os.path.join(self.deck_dir, deck + ".pptx")}"')
        self.decks.append(deck)
        for _ in range(40):
            if deck + ".pptx" in ppt("return name of every presentation"):
                break
            time.sleep(0.5)
        else:
            raise Stop(f"{deck} did not open")
        self.check_dialogs()
        ppt(f'set zoom to fit of view of document window 1 of presentation "{deck}.pptx" to true')

    def close(self, deck):
        if deck + ".pptx" in ppt("return name of every presentation"):
            ppt(f'close presentation "{deck}.pptx" saving no')
        for _ in range(20):
            if deck + ".pptx" not in ppt("return name of every presentation"):
                break
            time.sleep(0.5)
        if deck in self.decks:
            self.decks.remove(deck)

    def save_copy(self, deck, name):
        path = os.path.join(self.deck_dir, name + ".pptx")
        # Saving under a new name renames the open presentation.
        if deck in self.decks:
            self.decks.remove(deck)
        self.decks.append(name)
        self.session.watch(name + ".pptx")
        osa(
            'tell application "Microsoft PowerPoint"\nwith timeout of 120 seconds\n'
            f'save presentation "{deck}.pptx" in POSIX file "{path}" as save as Open XML presentation\n'
            "end timeout\nend tell",
            timeout=150,
        )
        for _ in range(20):
            if os.path.exists(path) and os.path.getsize(path) > 0:
                break
            time.sleep(0.5)
        return name

    def front(self, deck):
        ppt("activate")
        sysev("set visible to true\nset frontmost to true")
        self.fronted = True
        time.sleep(1.5)
        win = self.window(deck)
        shot = os.path.join(self.shot_dir, f"{deck}-start.png")
        self.capture(win[0], shot)
        return Mapping(shot, win)

    def window(self, deck):
        rows = []
        tool = os.path.join(self.tools, "ppt-windows")
        for line in subprocess.run([tool], capture_output=True, text=True).stdout.splitlines():
            wid, layer, x, y, w, h, name = (line.split("\t") + [""])[:7]
            if layer == "0":
                row = (int(wid), int(x), int(y), int(w), int(h))
                if name.startswith(deck):
                    return row
                rows.append(row)
        if rows:
            return max(rows, key=lambda r: r[3] * r[4])
        raise Stop(f"no on-screen window for {deck}")

    def capture(self, wid, path):
        subprocess.run(["screencapture", "-x", "-o", "-l", str(wid), path], check=True)
        for _ in range(20):
            if os.path.exists(path) and os.path.getsize(path) > 0:
                return path
            time.sleep(0.1)
        raise Stop(f"no capture at {path}")

    def shot(self, m, tag):
        return self.capture(m.win[0], os.path.join(self.shot_dir, f"{tag}.png"))

    def mouse(self, *args):
        powerpoint.post([os.path.join(self.tools, "mouse"), *[round(a, 2) if isinstance(a, float) else a for a in args]])
        time.sleep(0.7)

    def click(self, xy, shift=False):
        self.mouse("click", xy[0], xy[1], *(["shift"] if shift else []))

    def key(self, code, *held):
        powerpoint.post([os.path.join(self.tools, "mouse"), "key", code, *held])
        time.sleep(0.5)

    def escape(self):
        self.key(KEY_ESC)

    def go(self, deck, n):
        ppt(f'go to slide (view of document window 1 of presentation "{deck}.pptx") number {n}')
        time.sleep(0.8)

    def deselect(self, m):
        self.click(m.pt(9.0, 1.0))
        self.escape()

    def hide(self):
        if self.fronted:
            sysev("set visible to false")


def item_explore(run):
    """Names of the ribbon controls with two shapes, one shape and a picture selected."""
    deck = "fg-merge"
    run.open(deck)
    m = run.front(deck)
    run.click(m.pt(2.5, 2.5))
    run.click(m.pt(6.5, 5.0), shift=True)
    time.sleep(0.8)
    rows = dump()
    run.shot(m, "explore-two")
    run.emit("explore-two-shapes", controls=["|".join(r) for r in rows])
    run.deselect(m)
    run.close(deck)


MERGE_WORDS = {"union": "통합", "combine": "결합", "fragment": "조각", "intersect": "교차", "subtract": "빼기"}


def menu_items():
    """The items of a ribbon menu open on screen: menu buttons and menu items in its popup window."""
    return [r for r in dump() if r[0] in ("AXMenuItem", "AXMenuButton")]


def item_merge(run):
    """Each merge of the rectangle and the ellipse (selected in that order) from the Shape Format
    tab's 도형 병합 menu, then a saved copy whose geometry is read."""
    deck = "fg-merge"
    run.open(deck)
    m = run.front(deck)
    out = []
    for n, op in enumerate(MERGES, start=1):
        run.go(deck, n)
        run.deselect(m)
        run.click(m.pt(2.5, 2.5))
        run.click(m.pt(6.5, 5.0), shift=True)
        press("도형 서식", "AXRadioButton")
        row = press("도형 병합")
        items = menu_items()
        pick = next((r for r in items if MERGE_WORDS[op] in (r[1] + r[2])), None)
        if pick is None:
            run.escape()
            raise Stop(f"no {op} item among {[r[1] or r[2] for r in items]}")
        press(pick[1] or pick[2], pick[0])
        out.append({"slide": n, "op": op, "button": row[:3], "items": [r[1] or r[2] for r in items], "picked": pick[1] or pick[2]})
        run.shot(m, f"merge-{op}")
    run.deselect(m)
    copy = run.save_copy(deck, "fg-merge-saved")
    run.emit("merge", steps=out, saved=copy)
    run.close(copy)


def item_explore_menu(run):
    """What the ribbon shows once 도형 병합 is pressed with two shapes selected."""
    deck = "fg-merge"
    run.open(deck)
    m = run.front(deck)
    run.click(m.pt(2.5, 2.5))
    run.click(m.pt(6.5, 5.0), shift=True)
    press("도형 서식", "AXRadioButton")
    tab = dump()
    row = press("도형 병합")
    time.sleep(0.5)
    run.shot(m, "explore-merge-menu")
    after = dump()
    run.emit("explore-menu", button=row, tab=["|".join(r) for r in tab], after=["|".join(r) for r in after])
    run.escape()
    run.deselect(m)
    run.close(deck)


# Per slide of fg-points: the shape's centre, the vertices whose kind is read by a right click,
# and one vertex dragged (from, to), all in slide inches.
POINTS = [
    ("ellipse", (5.0, 3.5), [(5.0, 2.0), (3.0, 3.5)], ((5.0, 2.0), (5.0, 1.5))),
    ("rounded", (5.0, 3.5), [(3.5, 2.0), (3.0, 2.5)], ((3.5, 2.0), (3.5, 1.5))),
    ("rect", (5.0, 3.5), [(3.0, 2.0)], ((3.0, 2.0), (2.5, 1.5))),
    ("custom", (4.5, 3.2), [(4.0, 2.4), (5.0, 2.0), (6.0, 3.0)], ((5.0, 2.0), (5.0, 1.5))),
]


def context_items():
    return [f"{r[1] or r[2]}|{r[3]}" for r in dump() if r[0] == "AXMenuItem"]


def item_points(run):
    """Point editing of four shapes: the vertices drawn, each read vertex's context menu (the kind
    it shows checked), one vertex dragged, and the saved copy's geometry."""
    deck = "fg-points"
    run.open(deck)
    m = run.front(deck)
    out = []
    for n, (name, centre, kinds, (a, b)) in enumerate(POINTS, start=1):
        run.go(deck, n)
        run.deselect(m)
        run.click(m.pt(*centre))
        press("도형 서식", "AXRadioButton")
        press("도형 편집")
        items = menu_items()
        pick = next((r for r in items if "점 편집" in (r[1] + r[2])), None)
        if pick is None:
            run.escape()
            raise Stop(f"no 점 편집 among {[r[1] or r[2] for r in items]}")
        press(pick[1] or pick[2], pick[0])
        time.sleep(0.5)
        run.shot(m, f"points-{name}")
        menus = []
        for v in kinds:
            run.mouse("right", *m.pt(*v))
            time.sleep(0.6)
            menus.append({"vertex": v, "items": context_items()})
            run.escape()
        run.mouse("drag", *m.pt(*a), *m.pt(*b), 12)
        time.sleep(0.5)
        run.shot(m, f"points-{name}-dragged")
        run.escape()
        run.deselect(m)
        out.append({"slide": n, "shape": name, "menus": menus, "dragged": [a, b]})
    copy = run.save_copy(deck, "fg-points-saved")
    run.emit("points", steps=out, saved=copy)
    run.close(copy)


def enter_points(run, m, centre):
    run.click(m.pt(*centre))
    press("도형 서식", "AXRadioButton")
    press("도형 편집")
    pick = next((r for r in menu_items() if "점 편집" in (r[1] + r[2])), None)
    if pick is None:
        run.escape()
        raise Stop("no 점 편집")
    press(pick[1] or pick[2], pick[0])
    time.sleep(0.5)


def item_kinds(run):
    """The kind each vertex shows, one right click per entry into point editing: the custom
    geometry's three vertices and the ellipse's top and left; and the handles a clicked ellipse
    vertex shows."""
    deck = "fg-points"
    run.open(deck)
    m = run.front(deck)
    out = []
    for slide, centre, vertex in [(4, (4.5, 3.2), (4.0, 2.4)), (4, (4.5, 3.2), (5.0, 2.0)), (4, (4.5, 3.2), (6.0, 3.0)),
                                  (1, (5.0, 3.5), (5.0, 2.0)), (1, (5.0, 3.5), (3.0, 3.5))]:
        run.go(deck, slide)
        run.deselect(m)
        enter_points(run, m, centre)
        run.mouse("right", *m.pt(*vertex))
        time.sleep(0.8)
        out.append({"slide": slide, "vertex": vertex, "items": context_items()})
        run.escape()
        run.escape()
        run.deselect(m)
    run.go(deck, 1)
    enter_points(run, m, (5.0, 3.5))
    run.click(m.pt(5.0, 2.0))
    run.shot(m, "kinds-ellipse-handles")
    run.escape()
    run.deselect(m)
    run.emit("kinds", steps=out)
    run.close(deck)


def item_kinds2(run):
    deck = "fg-kinds"
    run.open(deck)
    m = run.front(deck)
    out = []
    for vertex in [(3.0, 3.0), (4.5, 2.5), (6.0, 3.0)]:
        run.deselect(m)
        enter_points(run, m, (4.0, 3.6))
        run.shot(m, f"kinds2-{vertex[0]}")
        run.mouse("right", *m.pt(*vertex))
        time.sleep(0.8)
        out.append({"vertex": vertex, "items": context_items()})
        run.escape()
        run.escape()
    run.deselect(m)
    run.emit("kinds2", steps=out)
    run.close(deck)


def item_crop(run):
    """Crop > 채우기 on slide 1's picture and Crop > 맞춤 on slide 2's, then a saved copy."""
    deck = "fg-crop"
    run.open(deck)
    m = run.front(deck)
    out = []
    for n, word in [(1, "채우기"), (2, "맞춤")]:
        run.go(deck, n)
        run.deselect(m)
        run.click(m.pt(5.0, 3.5))
        press("그림 서식", "AXRadioButton")
        row, _ = find("자르기", "AXMenuButton")
        x, y, w, h = (float(v) for v in row[4:8])
        before = {"|".join(r) for r in dump()}
        # The menu opens from the arrow at the button's top right.
        run.click((x + w - 7, y + h * 0.27))
        time.sleep(0.8)
        new = [r for r in dump() if "|".join(r) not in before]
        pick = next((r for r in new if (r[1] or r[2]) == word), None)
        run.shot(m, f"crop-menu-{n}")
        if pick is None:
            run.escape()
            raise Stop(f"no {word} among {[r[1] or r[2] for r in new]}")
        press(word, pick[0])
        run.shot(m, f"crop-{word}")
        run.escape()
        run.deselect(m)
        out.append({"slide": n, "command": word, "menu": [r[1] or r[2] for r in new]})
    copy = run.save_copy(deck, "fg-crop-saved")
    run.emit("crop", steps=out, saved=copy)
    run.close(copy)


def item_warp(run):
    """A capture of each warped text box selected, for its warp handle."""
    deck = "fg-warp"
    run.open(deck)
    m = run.front(deck)
    for n, name in [(1, "arch"), (2, "wave")]:
        run.go(deck, n)
        run.deselect(m)
        run.click(m.pt(3.05, 2.55))
        time.sleep(0.5)
        shot = run.shot(m, f"warp-{name}")
        run.emit("warp", slide=n, shot=shot, mapping=[m.ox, m.oy, m.sx, m.sy, m.scale, list(m.win)])
    run.deselect(m)
    run.close(deck)


# A scribble: a half circle of radius 1.5 in about (5, 4.5) from the left, then a straight run down
# to the right; pointer samples every 2 degrees and every 0.05 in.
def scribble_points():
    import math

    pts = [(5.0 - 1.5 * math.cos(math.radians(a)), 4.5 - 1.5 * math.sin(math.radians(a))) for a in range(0, 181, 2)]
    pts += [(6.5 + 0.05 * i, 4.5 + 0.05 * i) for i in range(1, 21)]
    return pts


def item_freeform(run):
    """The 자유 곡선 tool from the Home tab's shape gallery, a scribble through known samples, and a
    saved copy."""
    deck = "fg-freeform"
    run.open(deck)
    m = run.front(deck)
    run.deselect(m)
    press("도형")
    time.sleep(0.8)
    press("자유 곡선", "AXRadioButton")
    time.sleep(0.5)
    samples = scribble_points()
    screen = [c for p in samples for c in m.pt(*p)]
    run.mouse("path", *screen)
    time.sleep(1.0)
    run.shot(m, "freeform-drawn")
    run.escape()
    run.deselect(m)
    copy = run.save_copy(deck, "fg-freeform-saved")
    run.emit("freeform", samples_in=samples, saved=copy, px_per_in=[m.sx, m.sy])
    run.close(copy)


def item_explore_more(run):
    """The items of the Home tab's shape gallery and of the picture tab's crop menu."""
    deck = "fg-crop"
    run.open(deck)
    m = run.front(deck)
    run.click(m.pt(5.0, 3.5))
    run.deselect(m)
    before = {"|".join(r) for r in dump()}
    press("도형")
    time.sleep(0.8)
    run.shot(m, "explore-gallery")
    gallery = [r for r in dump() if "|".join(r) not in before]
    run.escape()
    run.click(m.pt(5.0, 3.5))
    press("그림 서식", "AXRadioButton")
    before = {"|".join(r) for r in dump()}
    crop_row = press("자르기")
    time.sleep(0.8)
    run.shot(m, "explore-crop")
    crop = [r for r in dump() if "|".join(r) not in before]
    run.escape()
    run.deselect(m)
    run.emit("explore-more", gallery=["|".join(r) for r in gallery], crop_button=crop_row, crop=["|".join(r) for r in crop])
    run.close(deck)


# A scribble with a sharp turn: a half circle of radius 1.5 in about (5, 4.5) from the left, a
# straight run down to the right, then a right-angle turn and a straight run up to the right.
def scribble_turn_points():
    import math

    pts = [(5.0 - 1.5 * math.cos(math.radians(a)), 4.5 - 1.5 * math.sin(math.radians(a))) for a in range(0, 181, 2)]
    pts += [(6.5 + 0.05 * i, 4.5 + 0.05 * i) for i in range(1, 21)]
    pts += [(7.5 + 0.05 * i, 5.5 - 0.05 * i) for i in range(1, 21)]
    return pts


# Each drawing: (slide, zoom percent or None for fit, milliseconds between pointer moves).
FREEFORM_RUNS = [(1, None, 15), (2, None, 4), (3, None, 40), (4, 60, 15)]


def item_freeform_speeds(run):
    """The same scribble drawn with 자유 곡선 at three pointer speeds and two zooms, one slide each,
    then a saved copy; prints the screen points each sample was posted at."""
    deck = "fg-freeform"
    run.open(deck)
    m = run.front(deck)
    out = []
    samples = scribble_turn_points()
    for slide, zoom, step in FREEFORM_RUNS:
        run.go(deck, slide)
        win = f'document window 1 of presentation "{deck}.pptx"'
        if zoom is None:
            ppt(f"set zoom to fit of view of {win} to true")
        else:
            ppt(f"set zoom of view of {win} to {zoom}")
        time.sleep(1.0)
        shot = run.shot(m, f"freeform-speed-{slide}-start")
        mm = Mapping(shot, m.win)
        run.deselect(mm)
        press("도형")
        time.sleep(0.8)
        press("자유 곡선", "AXRadioButton")
        time.sleep(0.5)
        screen = [c for p in samples for c in mm.pt(*p)]
        os.environ["MOUSE_STEP_MS"] = str(step)
        run.mouse("path", *screen)
        os.environ.pop("MOUSE_STEP_MS", None)
        time.sleep(1.0)
        run.shot(mm, f"freeform-speed-{slide}")
        run.escape()
        run.deselect(mm)
        out.append({"slide": slide, "zoom": zoom, "step_ms": step, "px_per_in": [mm.sx, mm.sy], "origin": [mm.ox, mm.oy]})
    ppt(f'set zoom to fit of view of document window 1 of presentation "{deck}.pptx" to true')
    copy = run.save_copy(deck, "fg-freeform-speeds-saved")
    run.emit("freeform-speeds", runs=out, samples_in=samples, saved=copy)
    run.close(copy)


def stroke_points(m, length, bulge, step=4.0):
    """Screen points of a horizontal stroke `length` points long from (2, 3.75) in, its middle
    bulging up by `bulge` points along a circular arc, a sample every `step` points."""
    import math

    x0, y0 = (round(v) for v in m.pt(2.0, 3.75))
    n = max(2, round(length / step))
    pts = []
    if bulge == 0:
        return [(x0 + length * i / n, y0) for i in range(n + 1)]
    r = (length * length / 4 + bulge * bulge) / (2 * bulge)
    cx, cy = x0 + length / 2, y0 - bulge + r
    for i in range(n + 1):
        x = x0 + length * i / n
        pts.append((x, cy - math.sqrt(r * r - (x - cx) ** 2)))
    return pts


def ribbon_shown():
    """Shows the ribbon's commands when it is collapsed to its tab names: pressing the selected
    tab collapses or shows it, so it is pressed only when the Home tab's 도형 is missing."""
    try:
        find("도형")
    except Stop:
        press("홈", "AXRadioButton")
        time.sleep(1.0)


def item_strokes(run):
    """One stroke of STROKES per slide drawn with 자유 곡선 at fit zoom, then a saved copy."""
    deck = "fg-strokes"
    run.open(deck)
    run.front(deck)
    ribbon_shown()
    ppt(f'set zoom to fit of view of document window 1 of presentation "{deck}.pptx" to true')
    time.sleep(1.0)
    m = run.front(deck)
    out = []
    for slide, (length, bulge) in enumerate(STROKES, start=1):
        run.go(deck, slide)
        run.deselect(m)
        press("도형")
        time.sleep(0.8)
        press("자유 곡선", "AXRadioButton")
        time.sleep(0.5)
        pts = [(round(x), round(y)) for x, y in stroke_points(m, length, bulge)]
        run.mouse("path", *[c for p in pts for c in p])
        time.sleep(0.8)
        run.escape()
        run.deselect(m)
        out.append({"slide": slide, "length_pt": length, "bulge_pt": bulge, "samples": len(pts)})
    run.shot(m, "strokes-last")
    copy = run.save_copy(deck, "fg-strokes-saved")
    run.emit("strokes", strokes=out, px_per_in=[m.sx, m.sy], origin=[m.ox, m.oy], saved=copy)
    run.close(copy)


READINGS = {"strokes": item_strokes, "freeform_speeds": item_freeform_speeds, "crop": item_crop, "warp": item_warp, "freeform": item_freeform, "kinds2": item_kinds2, "kinds": item_kinds, "explore_more": item_explore_more, "points": item_points, "explore_menu": item_explore_menu, "explore": item_explore, "merge": item_merge}


def main():
    powerpoint.hold_lock()
    deck_dir, shot_dir, tools = sys.argv[1:4]
    wanted = [a for a in sys.argv[4:] if not a.startswith("{")]
    args = next((json.loads(a) for a in sys.argv[4:] if a.startswith("{")), {})
    os.makedirs(shot_dir, exist_ok=True)
    global TOOLS
    TOOLS = tools
    run = Run(deck_dir, shot_dir, tools)
    run.args = args
    with run.session:
        drive(run, wanted)


def read(run, name):
    """The reading `name`, from its start again when it was disturbed."""

    def once():
        try:
            READINGS[name](run)
        except powerpoint.Disturbed:
            for deck in list(run.decks):
                run.close(deck)
            raise

    powerpoint.undisturbed(once)


def drive(run, wanted):
    t0 = time.time()
    try:
        for name in wanted:
            try:
                read(run, name)
            except (Stop, RuntimeError, subprocess.SubprocessError) as e:
                print(json.dumps({"item": name, "error": str(e)}, ensure_ascii=False), flush=True)
                try:
                    run.escape()
                    run.escape()
                except (powerpoint.Disturbed, RuntimeError, subprocess.SubprocessError):
                    pass
                for deck in list(run.decks):
                    try:
                        run.close(deck)
                    except (RuntimeError, subprocess.SubprocessError) as e2:
                        print(json.dumps({"close_error": deck, "error": str(e2)}), flush=True)
                if isinstance(e, Stop):
                    break
    finally:
        for deck in list(run.decks):
            run.close(deck)
        run.hide()
        print(json.dumps({"seconds": round(time.time() - t0, 1), "start": time.strftime("%H:%M:%S", time.localtime(t0))}), flush=True)


if __name__ == "__main__":
    main()
