"""The drawing tools 곡선 and 자유형 and the point editing of a shape, driven in PowerPoint:

    python3 -I draw_cases.py decks <deck dir>
    python3 -I draw_cases.py drive <deck dir> <shot dir> <tools dir> [draw|points|more|warp...]
    python3 -I draw_cases.py read <deck dir>/<saved deck>.pptx <out.xml>

`decks` writes `draw-cases.pptx` (one empty slide per entry of DRAWINGS), `point-cases.pptx` and
`point-more.pptx` (one shape per entry of POINTS and of POINTS_MORE) and `warp-cases.pptx`; `drive` draws, edits and drags, captures the
screen after each step and saves a copy of each deck; `read` writes each slide's shapes. `drive`
brings PowerPoint to the front under its lock (guarded.py).
"""

import os
import re
import sys
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
from drive import Stop, context_items, dump, enter_points, find, press, ribbon_shown  # noqa: E402
from guarded import opened, run_guarded  # noqa: E402
from make_screen_decks import KINDS, deck, prst, solid, sp, warp_text  # noqa: E402

KEY_ESC, KEY_RETURN, KEY_BACKSPACE, KEY_RIGHT, KEY_Z = 53, 36, 51, 124, 6
P1, P2, P3, P4 = (2.0, 3.0), (4.0, 2.0), (6.0, 4.0), (8.0, 3.0)
SCRIBBLE = [(4.0 + 0.1 * i, 2.0 + (0.4 if i % 10 < 5 else 0.0) + 0.1 * i) for i in range(1, 21)]

# Each drawing: its name, the tool, and what is done after the tool is chosen: a click at a place in
# slide inches ("at", place), one offset from it by screen points ("off", place, dx, dy), a double
# click, a drag through places, or a key.
DRAWINGS = [
    ("curve-double", "곡선", [("at", P1), ("at", P2), ("at", P3), ("double", P4)]),
    ("curve-return", "곡선", [("at", P1), ("at", P2), ("at", P3), ("at", P4), ("key", KEY_RETURN)]),
    ("curve-escape", "곡선", [("at", P1), ("at", P2), ("at", P3), ("at", P4), ("key", KEY_ESC)]),
    ("curve-closed", "곡선", [("at", P1), ("at", P2), ("at", P3), ("at", P4), ("at", P1)]),
    ("curve-two", "곡선", [("at", P1), ("double", P2)]),
    ("curve-three", "곡선", [("at", P1), ("at", P2), ("double", P3)]),
    ("curve-backspace", "곡선", [("at", P1), ("at", P2), ("at", P3), ("key", KEY_BACKSPACE), ("double", P4)]),
    ("free-double", "자유형", [("at", P1), ("at", P2), ("at", P3), ("double", P4)]),
    ("free-return", "자유형", [("at", P1), ("at", P2), ("at", P3), ("key", KEY_RETURN)]),
    ("free-escape", "자유형", [("at", P1), ("at", P2), ("at", P3), ("key", KEY_ESC)]),
    ("free-closed", "자유형", [("at", P1), ("at", P2), ("at", P3), ("at", P1)]),
    ("free-mixed", "자유형", [("at", P1), ("path", [P2, *SCRIBBLE]), ("at", P4), ("double", (8.0, 5.0))]),
    ("free-near-3", "자유형", [("at", P1), ("at", P2), ("at", P3), ("off", P1, 3, 0)]),
    ("free-near-6", "자유형", [("at", P1), ("at", P2), ("at", P3), ("off", P1, 6, 0)]),
    ("free-near-9", "자유형", [("at", P1), ("at", P2), ("at", P3), ("off", P1, 9, 0)]),
    ("free-near-14", "자유형", [("at", P1), ("at", P2), ("at", P3), ("off", P1, 14, 0)]),
    ("scribble-near-6", "자유 곡선", [("path", [P1, P2, P3, (4.0, 5.0)], P1, 6)]),
    ("scribble-near-14", "자유 곡선", [("path", [P1, P2, P3, (4.0, 5.0)], P1, 14)]),
]

LINE = '<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
FILL = solid("9DC3E6")
# Each shape edited: its name, a place inside it, and the steps taken in point editing, a right
# click reading the menu that opens (then Escape), a click selecting a point, a drag from one place
# to another, a drag captured before it is let go ("held"), a press of the row of the menu a right
# click opens whose name matches a pattern, a click holding a key ("with"), a key and ⌘Z.
RECT, KIND = (5.0, 3.5), (4.0, 3.6)
SEGMENT_OUT = "(구간|선분|세그먼트) 삭제"
POINTS = [
    ("rect-menus", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("menu", (3.0, 2.0)), ("menu", (5.0, 2.0)), ("menu", (5.0, 3.5)), ("menu", (8.5, 6.0))]),
    ("rect-handles", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (3.0, 2.0)), ("drag", (3.0, 2.0), (2.5, 2.4))]),
    ("ellipse-handles", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("click", (5.0, 2.0)), ("menu", (5.0, 2.0)), ("handle", (5.0, 2.0), (6.1046, 2.0), (6.1046, 1.5))]),
    ("rect-segment", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("drag", (5.0, 2.0), (5.0, 1.5))]),
    ("rect-add", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (4.0, 2.0), "점 추가")]),
    ("rect-delete-point", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "점 삭제")]),
    ("rect-delete-segment", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (5.0, 2.0), SEGMENT_OUT)]),
    ("rect-open", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "경로 열기")]),
    ("rect-smooth", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "부드러운 점")]),
    ("rect-straight", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "직선 점")]),
    ("rect-curved", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (5.0, 2.0), "곡선 (구간|선분|세그먼트)")]),
    ("kinds-corner", sp(2, "Kinds", (2, 2, 6, 2), KINDS, FILL, LINE), KIND, [("click", (3.0, 3.0)), ("row", (3.0, 3.0), "꼭지 점")]),
    ("rect-delete-key", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (3.0, 2.0)), ("key", KEY_BACKSPACE)]),
    ("rect-arrow-key", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (3.0, 2.0)), ("key", KEY_RIGHT)]),
    ("rect-click-inside", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (5.0, 3.5))]),
    ("rect-click-outside", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (8.5, 6.0))]),
    ("rect-escape", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (3.0, 2.0)), ("key", KEY_ESC), ("key", KEY_ESC)]),
    ("rect-segment-click", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("click", (5.0, 2.0))]),
    ("ellipse-held", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("click", (5.0, 2.0)), ("held", (5.0, 2.0), (5.0, 1.5))]),
    ("rect-undo", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("drag", (3.0, 2.0), (2.5, 2.4)), ("undo",)]),
    ("rect-command-point", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("with", (3.0, 2.0), "command")]),
    ("rect-command-segment", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("with", (4.0, 2.0), "command")]),
    ("rect-option-point", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("with", (3.0, 2.0), "option")]),
    ("rect-option-segment", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("with", (4.0, 2.0), "option")]),
    ("ellipse-straight", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("row", (6.4142, 2.4393), "직선 (구간|선분|세그먼트)")]),
    ("rect-open-close", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "경로 열기"), ("drag", (3.0, 2.0), (2.5, 2.4)), ("row", (2.5, 2.4), "경로 닫기")]),
    ("rect-two-segments", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (5.0, 2.0), SEGMENT_OUT), ("row", (5.0, 5.0), SEGMENT_OUT)]),
    ("rect-add-at-point", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "점 추가")]),
    ("rect-straight-handles", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "부드러운 점"), ("menu", (3.0, 2.0)), ("menu", (5.0, 2.0))]),
]
# What the first readings left open: the path opened from a segment, closed again, a point added a
# little beside a straight edge and on a curve, a handle dragged off a straight edge, a curve dragged
# and made corner, and a segment taken out of a curve.
POINTS_MORE = [
    ("open-segment", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (6.0, 2.0), "경로 열기")]),
    ("open-close", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "경로 열기"), ("row", (7.0, 5.0), "경로 닫기")]),
    ("add-beside", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (4.0, 2.03), "점 추가")]),
    ("add-curve", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("row", (6.4142, 2.4393), "점 추가")]),
    ("drag-curve", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("drag", (6.4142, 2.4393), (6.9, 2.1))]),
    ("line-handle", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("handle", (3.0, 2.0), (4.3333, 2.0), (4.3333, 1.5))]),
    ("curve-out", sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), FILL, LINE), RECT, [("row", (6.4142, 2.4393), SEGMENT_OUT)]),
    ("end-row", sp(2, "Rect", (3, 2, 4, 3), prst("rect"), FILL, LINE), RECT, [("row", (3.0, 2.0), "점 편집 끝내기")]),
]
WARPS = [("textArchUp", (3.0, 3.5), (3.4, 2.9)), ("textWave1", (3.0, 2.75), (3.0, 3.0))]


def write_decks(out):
    os.makedirs(out, exist_ok=True)
    deck(out, "draw-cases", [""] * len(DRAWINGS))
    deck(out, "point-cases", [tree for _, tree, _, _ in POINTS])
    deck(out, "point-more", [tree for _, tree, _, _ in POINTS_MORE])
    deck(out, "warp-cases", [sp(2, "Warp", (3, 2.5, 4, 2), prst("rect"), "<a:noFill/>", text=warp_text(name)) for name, _, _ in WARPS])


def draw_step(run, m, step):
    kind, *args = step
    if kind == "at":
        run.click(m.pt(*args[0]))
    elif kind == "off":
        x, y = m.pt(*args[0])
        run.click((x + args[1], y + args[2]))
    elif kind == "double":
        run.mouse("double", *m.pt(*args[0]))
    elif kind == "key":
        run.key(args[0])
    elif kind == "path":
        # Every place joined by samples a few points apart; one ending beside a place by points.
        places = [m.pt(*p) for p in args[0]]
        if len(args) > 1:
            x, y = m.pt(*args[1])
            places.append((x + args[2], y))
        samples = [places[0]]
        for a, b in zip(places, places[1:]):
            n = max(1, round(max(abs(b[0] - a[0]), abs(b[1] - a[1])) / 5))
            samples += [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(1, n + 1)]
        run.mouse("path", *[float(round(c)) for p in samples for c in p])


def tool_chosen(run, m, tool):
    """Chooses a drawing tool in 홈 › 도형. The gallery opens a moment after its button is pressed, on
    a busy machine seconds after, and is pressed open again once; a gallery without the tool is
    captured and its tiles named before the reading stops."""
    for press_again in (False, True):
        if press_again:
            run.escape()
        press("도형")
        for _ in range(10):
            try:
                find(tool, "AXRadioButton")
            except Stop:
                time.sleep(0.7)
                continue
            press(tool, "AXRadioButton")
            time.sleep(0.4)
            return
    run.shot(m, "draw-no-tool")
    run.emit("tiles", names=[t or d for role, t, d, *_ in dump() if role == "AXRadioButton"])
    raise Stop(f"no tool named {tool}")


def draw(run):
    name = "draw-cases"
    opened(run, name)
    ribbon_shown()
    m = run.front(name)
    for n, (case, tool, steps) in enumerate(DRAWINGS, start=1):
        run.go(name, n)
        run.deselect(m)
        press("홈", "AXRadioButton") if n == 1 else None
        ribbon_shown()
        tool_chosen(run, m, tool)
        for i, step in enumerate(steps, start=1):
            draw_step(run, m, step)
            if case in ("curve-double", "free-mixed") or i == len(steps):
                run.shot(m, f"draw-{case}-{i}")
        # Whatever is still being drawn ends without what the case did not ask for.
        run.escape()
        run.deselect(m)
        run.emit("drawing", slide=n, case=case)
    copy = run.save_copy(name, "draw-cases-saved")
    run.emit("saved", copy=copy)
    run.close(copy)


def held(run, m, start, to, shot):
    """A drag captured before it is let go."""
    run.mouse("down", *m.pt(*start))
    run.mouse("dragto", *m.pt(*to), 10)
    run.shot(m, shot)
    run.mouse("up", *m.pt(*to))


def row_named(pattern):
    """The title of the open menu's row whose name matches `pattern`, the invisible characters some
    titles end with left out; none when no row does."""
    for role, title, described, *_ in dump():
        name = title or described
        if role == "AXMenuItem" and re.fullmatch(pattern, re.sub("[\u200b-\u200d\ufeff]", "", name).strip()):
            return name
    return None


def points(run, name="point-cases", cases=POINTS, only=()):
    """The steps of each case, or of the cases named in `only`, on its slide of the deck `name`."""
    m = opened(run, name)
    for n, (case, _, inside, steps) in enumerate(cases, start=1):
        if only and case not in only:
            continue
        run.go(name, n)
        run.deselect(m)
        enter_points(run, m, inside)
        run.shot(m, f"points-{case}")
        for i, (kind, *args) in enumerate(steps, start=1):
            if kind == "menu":
                run.mouse("right", *m.pt(*args[0]))
                time.sleep(0.6)
                run.shot(m, f"points-{case}-{i}")
                run.emit("point-menu", case=case, at=args[0], items=context_items())
                run.escape()
                continue
            if kind == "row":
                run.mouse("right", *m.pt(*args[0]))
                time.sleep(0.6)
                run.emit("point-menu", case=case, at=args[0], items=context_items())
                title = row_named(args[1])
                if title is None:
                    run.escape()
                    continue
                press(title, "AXMenuItem")
            elif kind == "click":
                run.click(m.pt(*args[0]))
            elif kind == "with":
                run.mouse("click", *m.pt(*args[0]), args[1])
            elif kind == "drag":
                run.mouse("drag", *m.pt(*args[0]), *m.pt(*args[1]), 12)
            elif kind == "handle":
                run.click(m.pt(*args[0]))
                run.mouse("drag", *m.pt(*args[1]), *m.pt(*args[2]), 12)
            elif kind == "held":
                held(run, m, *args, f"points-{case}-{i}-dragging")
            elif kind == "key":
                run.key(args[0])
            elif kind == "undo":
                run.key(KEY_Z, "command")
            time.sleep(0.4)
            run.shot(m, f"points-{case}-{i}")
        run.escape()
        run.deselect(m)
        run.emit("points", slide=n, case=case)
    copy = run.save_copy(name, f"{name}-saved")
    run.emit("saved", copy=copy)
    run.close(copy)


def warp(run):
    name = "warp-cases"
    m = opened(run, name)
    for n, (preset, handle, to) in enumerate(WARPS, start=1):
        run.go(name, n)
        run.deselect(m)
        run.click(m.pt(3.05, 2.52))
        run.shot(m, f"warp-{preset}")
        held(run, m, handle, to, f"warp-{preset}-dragging")
        run.shot(m, f"warp-{preset}-dragged")
        run.deselect(m)
        run.emit("warp", slide=n, preset=preset, handle=handle, to=to)
    copy = run.save_copy(name, "warp-cases-saved")
    run.emit("saved", copy=copy)
    run.close(copy)


def read_saved(path, out):
    parts = []
    with zipfile.ZipFile(path) as z:
        names = sorted((n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)), key=lambda n: int(re.search(r"\d+", n[10:]).group()))
        for name in names:
            shapes = [s for s in re.findall(r"<p:sp>.*?</p:sp>", z.read(name).decode(), re.S) if not re.search(r'name="Mark(TL|BR)"', s)]
            parts.append(f"<!-- {name} -->\n" + "\n".join(shapes))
    with open(out, "w") as f:
        f.write("\n".join(parts) + "\n")


READINGS = {"warp": warp, "draw": draw, "points": points, "more": lambda run: points(run, "point-more", POINTS_MORE), "close": lambda run: points(run, "point-more", POINTS_MORE, ("open-close", "add-beside"))}


def main():
    what, *args = sys.argv[1:]
    if what == "decks":
        write_decks(args[0])
    elif what == "read":
        read_saved(*args)
    elif what == "drive":
        wanted = args[3:] or list(READINGS)
        run_guarded(args[:3], lambda run: [READINGS[w](run) for w in wanted])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
