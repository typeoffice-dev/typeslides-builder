"""Drives PowerPoint on screen through the decks make_decks.py writes and prints one JSON line per
reading. It brings PowerPoint to the front, so it runs only with the person's consent and only
under the PowerPoint lock, which it takes for the whole burst unless its caller holds it
(../lib/powerpoint.py), and it closes every deck it opened on every way out:

    python3 -I drive.py <deck-dir> <shot-dir> [--dry]

`--dry` opens and closes each deck and runs every AppleScript read without activating PowerPoint
or posting any click or key, so the scripting can be checked while the person works.

Clicks go through cliclick, keys through System Events key codes, pictures through
`screencapture -l <window id>`. Slide inches map to screen points through the two magenta
markers every deck carries (make_decks.MARKERS), found in a capture of the document window.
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
from make_decks import MARK_SIDE, MARKERS  # noqa: E402

KEY_BACKSPACE, KEY_END, KEY_ESC, KEY_RIGHT = 51, 119, 53, 124


class Stop(Exception):
    """A state the run must not carry on through (a dialog it did not cause, a lost window)."""


def osa(script):
    r = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=60)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body):
    return osa(f'tell application "Microsoft PowerPoint"\nwith timeout of 40 seconds\n{body}\nend timeout\nend tell')


def win_ref(deck):
    return f'document window 1 of presentation "{deck}.pptx"'


def foreign_dialogs(decks):
    """Titles of PowerPoint dialog windows that are not one of `decks` (a hidden PowerPoint lists
    every document window as an AXDialog titled with the deck's name)."""
    out = osa(
        'set r to ""\ntell application "System Events" to tell process "Microsoft PowerPoint"\n'
        'repeat with w in windows\nif subrole of w is "AXDialog" then set r to r & (name of w) & linefeed\n'
        "end repeat\nend tell\nreturn r"
    )
    names = [n for n in out.splitlines() if n.strip()]
    return [n for n in names if not any(n.startswith(d) for d in decks)]


def check_dialogs(decks):
    found = foreign_dialogs(decks)
    if found:
        # PowerPoint 16.114 can list an untitled dialog for a moment while a window opens or closes.
        time.sleep(1.0)
        found = foreign_dialogs(decks)
    if found:
        raise Stop(f"dialog not caused by this run: {found}")


def window(deck, screen_tool):
    """The deck's document window; the largest layer-0 PowerPoint window when none carries the
    deck's name (the run holds one deck open at a time)."""
    rows = []
    for line in subprocess.run([screen_tool], capture_output=True, text=True).stdout.splitlines():
        wid, layer, x, y, w, h, name = (line.split("\t") + [""])[:7]
        if layer == "0":
            row = (int(wid), int(x), int(y), int(w), int(h))
            if name.startswith(deck):
                return row
            rows.append(row)
    if rows:
        return max(rows, key=lambda r: r[3] * r[4])
    raise Stop(f"no on-screen window for {deck}")


def capture(wid, path):
    subprocess.run(["screencapture", "-x", "-o", "-l", str(wid), path], check=True)
    for _ in range(20):
        if os.path.exists(path) and os.path.getsize(path) > 0:
            return
        time.sleep(0.1)
    raise Stop(f"no capture at {path}")


def blobs(img):
    """Bounding boxes of magenta regions, largest first."""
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


class Mapping:
    """Slide inches to screen points, from the two markers in a window capture."""

    def __init__(self, shot, win):
        img = Image.open(shot).convert("RGB")
        _, wx, wy, ww, _ = win
        scale = img.size[0] / ww
        big = [b for b in blobs(img) if b[0] > 50][:2]
        if len(big) != 2:
            raise Stop(f"markers not found in {shot}: {big}")
        big.sort(key=lambda b: b[1])
        (tl, br) = [((b[1] + b[3]) / 2 / scale + wx, (b[2] + b[4]) / 2 / scale + wy) for b in big]
        itl = [v + MARK_SIDE / 2 for v in MARKERS["MarkTL"]]
        ibr = [v + MARK_SIDE / 2 for v in MARKERS["MarkBR"]]
        self.sx = (br[0] - tl[0]) / (ibr[0] - itl[0])
        self.sy = (br[1] - tl[1]) / (ibr[1] - itl[1])
        self.ox = tl[0] - itl[0] * self.sx
        self.oy = tl[1] - itl[1] * self.sy
        self.scale = scale
        self.win = win

    def pt(self, xin, yin, dx=0.0, dy=0.0):
        return self.ox + xin * self.sx + dx, self.oy + yin * self.sy + dy

    def crop(self, shot, out, x0, y0, x1, y1, enlarge=3):
        """Cuts the slide-inch rectangle out of a window capture and enlarges it."""
        img = Image.open(shot)
        _, wx, wy, _, _ = self.win
        a = self.pt(x0, y0)
        b = self.pt(x1, y1)
        box = [int((a[0] - wx) * self.scale), int((a[1] - wy) * self.scale),
               int((b[0] - wx) * self.scale), int((b[1] - wy) * self.scale)]
        part = img.crop(box)
        part.resize((part.size[0] * enlarge, part.size[1] * enlarge), Image.NEAREST).save(out)


class Run:
    def __init__(self, deck_dir, shot_dir, dry):
        self.deck_dir, self.shot_dir, self.dry = deck_dir, shot_dir, dry
        self.screen = os.path.join(shot_dir, "ppt-windows")
        subprocess.run(["swiftc", "-O", "-o", self.screen, os.path.join(HERE, "ppt-windows.swift")],
                       check=True, capture_output=True)
        self.decks = []
        self.session = powerpoint.Session()

    def emit(self, item, **values):
        print(json.dumps({"item": item, "foreground": not self.dry, **values}, ensure_ascii=False), flush=True)

    def open(self, deck):
        check_dialogs(self.decks)
        path = os.path.join(self.deck_dir, deck + ".pptx")
        self.session.watch(deck + ".pptx")
        ppt(f'open POSIX file "{path}"')
        self.decks.append(deck)
        for _ in range(40):
            if deck + ".pptx" in ppt("return name of every presentation"):
                break
            time.sleep(0.5)
        else:
            raise Stop(f"{deck} did not open")
        check_dialogs(self.decks)
        ppt(f"set zoom to fit of view of {win_ref(deck)} to true")

    def close(self, deck):
        if deck + ".pptx" in ppt("return name of every presentation"):
            ppt(f'close presentation "{deck}.pptx" saving no')
        for _ in range(20):
            if deck + ".pptx" not in ppt("return name of every presentation"):
                break
            time.sleep(0.5)
        self.decks.remove(deck)

    def front(self, deck):
        """Activates PowerPoint, waits for the deck's window and returns its marker mapping."""
        if self.dry:
            return None
        # A PowerPoint launched hidden (`open -g -j`) stays invisible after `activate`; System
        # Events unhides it and brings it to the front.
        ppt("activate")
        osa('tell application "System Events" to tell process "Microsoft PowerPoint"\n'
            "set visible to true\nset frontmost to true\nend tell")
        print(json.dumps({"activated": deck, "at": time.strftime("%H:%M:%S")}), flush=True)
        time.sleep(1.5)
        win = window(deck, self.screen)
        shot = os.path.join(self.shot_dir, f"{deck}-start.png")
        capture(win[0], shot)
        return Mapping(shot, win)

    def shot(self, m, deck, tag):
        if self.dry:
            return None
        path = os.path.join(self.shot_dir, f"{deck}-{tag}.png")
        capture(m.win[0], path)
        return path

    def click(self, xy):
        if self.dry:
            return
        subprocess.run(["cliclick", f"c:{round(xy[0])},{round(xy[1])}"], check=True)
        time.sleep(0.8)

    def drag(self, a, b, steps=12):
        if self.dry:
            return
        args = [f"dd:{round(a[0])},{round(a[1])}"]
        for i in range(1, steps + 1):
            t = i / steps
            args.append(f"dm:{round(a[0] + (b[0] - a[0]) * t)},{round(a[1] + (b[1] - a[1]) * t)}")
        args.append(f"du:{round(b[0])},{round(b[1])}")
        subprocess.run(["cliclick", "-w", "40", *args], check=True)
        time.sleep(0.8)

    def key(self, code):
        if self.dry:
            return
        osa(f'tell application "System Events" to key code {code}')
        time.sleep(0.5)

    def deselect(self, m, deck):
        """A click on bare slide and Escape, so the next click starts from no selection."""
        self.click(m.pt(11.5, 1.0) if m else (0, 0))
        self.key(KEY_ESC)

    def selection(self, deck):
        w = win_ref(deck)
        return ppt(
            f"set s to selection of {w}\nset r to (selection type of s) as text\n"
            'try\nset r to r & "|range=" & ((name of shape range of s) as text)\nend try\n'
            'try\nset r to r & "|child=" & (has child shape range of s as text)\nend try\n'
            'try\nset r to r & "|childrange=" & ((name of child shape range of s) as text)\nend try\n'
            'try\nset t to text range of s\nset r to r & "|offset=" & (offset of t) & "|length=" & (text length of t)\nend try\n'
            "return r"
        )


def text_of(run, deck, name):
    return ppt(f'return content of text range of text frame of shape "{name}" of slide 1 of presentation "{deck}.pptx"')


def item_backspace(run):
    deck = "sr-backspace"
    run.open(deck)
    m = run.front(deck)
    before = text_of(run, deck, "Hangul")
    run.click(m.pt(2.4, 2.4) if m else None)
    for _ in range(4):
        run.key(KEY_RIGHT)
    caret = run.selection(deck)
    run.key(KEY_BACKSPACE)
    after = text_of(run, deck, "Hangul")
    caret_after = run.selection(deck)
    shot = run.shot(m, deck, "after")
    if shot:
        m.crop(shot, os.path.join(run.shot_dir, f"{deck}-text.png"), 1.9, 1.9, 4.5, 3.0)
    run.key(KEY_ESC)
    run.key(KEY_ESC)
    run.emit(1, before=before, caret_before_backspace=caret, after=after, caret_after=caret_after)
    run.close(deck)


def item_end(run):
    deck = "sr-end-key"
    run.open(deck)
    tr = f'text range of text frame of shape "Wrapped" of slide 1 of presentation "{deck}.pptx"'
    m = run.front(deck)
    # A hidden PowerPoint lays out no lines, so they are read once the window is on screen.
    lines = ppt(f'set r to ((count of lines of {tr}) as text)\nrepeat with i from 1 to count of lines of {tr}\nset r to r & "[" & content of line i of {tr} & "]"\nend repeat\nreturn r')
    run.click(m.pt(2.2, 2.35) if m else None)
    caret = run.selection(deck)
    run.key(KEY_END)
    caret_end = run.selection(deck)
    # The caret blinks, so several captures a quarter second apart; one of them shows it.
    for i in range(6):
        shot = run.shot(m, deck, f"end-{i}")
        if shot:
            m.crop(shot, os.path.join(run.shot_dir, f"{deck}-line1-{i}.png"), 1.9, 1.9, 5.3, 3.0)
        time.sleep(0.25)
    run.key(KEY_ESC)
    run.key(KEY_ESC)
    run.emit(2, lines=lines, caret_after_click=caret, caret_after_end=caret_end)
    run.close(deck)


def item_overlap(run):
    deck = "sr-overlap"
    run.open(deck)
    # The second glyph of the text-only box, in slide points from the slide's top left.
    ch = ppt(
        f'set c to character 2 of text range of text frame of shape "TextOnly" of slide 1 of presentation "{deck}.pptx"\n'
        'return ((left bounds of c) as text) & "|" & (top bounds of c) & "|" & (bounds width of c) & "|" & (bounds height of c)'
    )
    try:
        cl, ct, cw, chh = [float(v) for v in ch.split("|")]
    except ValueError:
        cl = ct = cw = chh = None
    m = run.front(deck)
    glyph = ((cl + cw / 2) / 72, (ct + chh / 2) / 72) if cl is not None else (5.3, 3.75)
    points = [
        ("filled only", (3.0, 2.0), 0, 0),
        ("filled under no-fill interior", (4.5, 3.0), 0, 0),
        ("no-fill interior only", (7.0, 3.0), 0, 0),
        ("text-only glyph over filled and no-fill", glyph, 0, 0),
        ("text-only empty area over filled and no-fill", (5.5, 4.4), 0, 0),
        ("text-only empty area over no-fill interior", (7.5, 5.0), 0, 0),
        ("text-only empty area alone", (9.5, 5.8), 0, 0),
        ("no-fill right edge line", (8.0, 3.0), 0, 0),
        ("no-fill right edge +3 pt outside", (8.0, 3.0), 3, 0),
        ("no-fill right edge +6 pt outside", (8.0, 3.0), 6, 0),
        ("no-fill right edge -4 pt inside", (8.0, 3.0), -4, 0),
        ("filled left edge -3 pt outside", (2.0, 2.0), -3, 0),
        ("filled left edge -6 pt outside", (2.0, 2.0), -6, 0),
    ] + [
        (f"no-fill right edge +{d} pt outside", (8.0, 3.0), d, 0) for d in (8, 10, 12, 16, 24)
    ] + [
        (f"filled left edge -{d} pt outside", (2.0, 2.0), -d, 0) for d in (8, 10, 12, 16, 24)
    ] + [
        (f"no-fill interior -{d} pt inside right edge", (8.0, 3.0), -d, 0) for d in (8, 12, 16)
    ]
    readings = []
    for label, (x, y), dx, dy in points:
        run.deselect(m, deck)
        xy = m.pt(x, y, dx, dy) if m else None
        run.click(xy)
        readings.append({"point": label, "inches": [round(x, 3), round(y, 3)], "screen_pt_offset": [dx, dy],
                         "screen": [round(v) for v in xy] if xy else None, "selection": run.selection(deck)})
    run.deselect(m, deck)
    run.emit(4, glyph_bounds_pt=ch, scale_pt_per_in=[m.sx, m.sy] if m else None, clicks=readings)
    run.close(deck)


def item_adjust(run):
    deck = "sr-adjust"
    run.open(deck)
    sh = f'shape "Rounded" of slide 1 of presentation "{deck}.pptx"'
    def read():
        r = ppt(f'return ((adjustment_value of adjustment 1 of {sh}) as text) & "|" & (left position of {sh}) & "|" & (top of {sh}) & "|" & (width of {sh}) & "|" & (height of {sh})')
        adj, left, top, w, h = [float(v) for v in r.split("|")]
        return {"adj": adj, "adj_x100000": round(adj * 100000), "left_pt": left, "top_pt": top, "width_pt": w, "height_pt": h}

    def handle(r):
        # roundRect's handle stands on the top edge at x = left + adj * min(w, h).
        return m.pt((r["left_pt"] + r["adj"] * min(r["width_pt"], r["height_pt"])) / 72, r["top_pt"] / 72)

    start = read()
    m = run.front(deck)
    run.click(m.pt(5.0, 3.5) if m else None)
    run.shot(m, deck, "selected")
    run.drag(handle(start) if m else None, m.pt(9.5, 2.0) if m else None)
    past_max = read()
    run.shot(m, deck, "past-max")
    past_min = None
    moved = (past_max["left_pt"], past_max["top_pt"]) != (start["left_pt"], start["top_pt"])
    if not moved:
        run.click(m.pt(5.0, 3.5) if m else None)
        run.drag(handle(past_max) if m else None, m.pt(1.0, 2.0) if m else None)
        past_min = read()
        run.shot(m, deck, "past-min")
    run.deselect(m, deck)
    run.emit(5, start=start, after_drag_past_max=past_max, after_drag_past_min=past_min,
             shape_moved_by_first_drag=moved)
    run.close(deck)


def item_flipv(run):
    deck = "sr-flipv"
    run.open(deck)
    m = run.front(deck)
    run.click(m.pt(6.0, 2.8) if m else None)
    sel = run.selection(deck)
    shot = run.shot(m, deck, "selected")
    if shot:
        m.crop(shot, os.path.join(run.shot_dir, f"{deck}-shape.png"), 3.3, 1.0, 8.7, 6.2, enlarge=2)
    run.deselect(m, deck)
    run.emit(6, selection=sel, crop=f"{deck}-shape.png" if shot else None)
    run.close(deck)


def item_group(run):
    deck = "sr-group"
    run.open(deck)
    m = run.front(deck)
    run.deselect(m, deck)
    run.click(m.pt(4.5, 3.0) if m else None)
    first = run.selection(deck)
    run.shot(m, deck, "first-click")
    time.sleep(0.6)
    run.click(m.pt(4.5, 3.0) if m else None)
    second = run.selection(deck)
    run.shot(m, deck, "second-click")
    run.deselect(m, deck)
    run.emit(7, first_click=first, second_click=second)
    run.close(deck)


# Reading number in the brief to its driver; reading 3 needs a Korean input source and is not driven.
ITEMS = {1: item_backspace, 2: item_end, 4: item_overlap, 5: item_adjust, 6: item_flipv, 7: item_group}


def main():
    powerpoint.hold_lock()
    deck_dir, shot_dir = sys.argv[1], sys.argv[2]
    dry = "--dry" in sys.argv
    only = [int(a) for a in sys.argv[3:] if a.isdigit()]
    os.makedirs(shot_dir, exist_ok=True)
    run = Run(deck_dir, shot_dir, dry)
    with run.session:
        drive(run, dry, only)


def drive(run, dry, only):
    t0 = time.time()
    try:
        for number, fn in ITEMS.items():
            if only and number not in only:
                continue
            try:
                fn(run)
            except Stop as e:
                print(json.dumps({"item": fn.__name__, "stop": str(e)}, ensure_ascii=False), flush=True)
                raise
            except (RuntimeError, subprocess.SubprocessError) as e:
                print(json.dumps({"item": fn.__name__, "error": str(e)}, ensure_ascii=False), flush=True)
                for deck in list(run.decks):
                    try:
                        run.close(deck)
                    except (RuntimeError, subprocess.SubprocessError) as e2:
                        print(json.dumps({"close_error": deck, "error": str(e2)}), flush=True)
    finally:
        for deck in list(run.decks):
            run.close(deck)
        if not dry:
            osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        print(json.dumps({"seconds": round(time.time() - t0, 1)}), flush=True)


if __name__ == "__main__":
    main()
