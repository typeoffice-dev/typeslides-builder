"""Drives links.pptx (make_deck.py) through PowerPoint's slide show and prints one JSON line per
reading: where each link takes the show, what PowerPoint shows for the macro, file and presentation
links, and where back goes in a custom show.

Usage: python3 -I drive.py <job-dir> <mouse-tool>. Holds the PowerPoint lock (../lib/powerpoint.py;
run.sh starts it under the lock already) and closes the deck, a repaired copy too, on every way
out. Brings PowerPoint to the front for the clicks and hides it after; answers every dialog it
causes with the button that opens and runs nothing (취소), never with Return. The probe's text file,
which the file link opens in TextEdit, is closed through accessibility (scripting TextEdit asks the
person first).
"""

import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "lib"))

import powerpoint  # noqa: E402

DECK = "links.pptx"
SLIDE_W, SLIDE_H = 960.0, 540.0


def osa(script, timeout=90):
    r = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body):
    return osa(f'tell application "Microsoft PowerPoint"\nwith timeout of 60 seconds\n{body}\nend timeout\nend tell')


def dialogs():
    """Every PowerPoint window that is a dialog or a sheet, with its texts and buttons."""
    out = osa(
        'set r to ""\ntell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\n"
        "set t to \"\"\ntry\nset t to (value of every static text of w) as text\nend try\n"
        "set b to \"\"\ntry\nset b to (name of every button of w) as text\nend try\n"
        "set r to r & (name of w) & \" | \" & (subrole of w) & \" | \" & t & \" | \" & b & linefeed\n"
        "end repeat\nend tell\nreturn r"
    )
    return [line for line in out.splitlines() if line.strip()]


def state():
    try:
        windows = int(ppt("return count of slide show windows"))
    except (RuntimeError, ValueError):
        windows = 0
    if windows == 0:
        return {"slide": None, "show": "ended"}
    out = ppt(
        "set v to slide show view of slide show window 1\n"
        'set r to (slide index of slide of v as text) & "," & (is named show of v as text) & "," & '
        "(slide show name of v) & \",\" & (current show position of v as text) & \",\" & (slide state of v as text)\n"
        "return r"
    )
    index, named, name, position, slide_state = (out.split(",") + [""] * 5)[:5]
    slide = int(index) if index.isdigit() else index
    return {"slide": slide, "named": named == "true", "show": name, "position": position, "state": slide_state}


def answer(seen):
    """Presses the button of PowerPoint's dialog that runs and opens nothing: 아니요 or 취소, or its
    only button. Never 예."""
    if not any("AXDialog" in line for line in seen):
        return
    osa(
        'tell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\nif subrole of w is \"AXDialog\" then\n"
        "set names to name of every button of w\n"
        "repeat with b in buttons of w\n"
        "set n to name of b as text\n"
        "if n starts with \"아니요\" or n starts with \"취소\" or n is \"Cancel\" or n is \"No\" then\n"
        "click b\nreturn n\nend if\nend repeat\n"
        "if (count of buttons of w) is 1 then\nclick button 1 of w\nreturn \"only\"\nend if\n"
        "end if\nend repeat\nend tell\nreturn \"\""
    )


class Show:
    def __init__(self, mouse):
        self.mouse = mouse
        self.rect = None

    def start(self):
        ppt(f'run slide show (slide show settings of presentation "{DECK}")')
        time.sleep(2.5)
        bounds = ppt("return bounds of slide show window 1")
        left, top, right, bottom = [float(v) for v in bounds.split(", ")]
        w, h = right - left, bottom - top
        scale = min(w / SLIDE_W, h / SLIDE_H)
        sw, sh = SLIDE_W * scale, SLIDE_H * scale
        self.rect = (left + (w - sw) / 2, top + (h - sh) / 2, scale)

    def click_pt(self, x_pt, y_pt):
        left, top, scale = self.rect
        powerpoint.post([self.mouse, "click", left + x_pt * scale, top + y_pt * scale])
        time.sleep(2.5)

    def previous(self):
        ppt("go to previous slide (slide show view of slide show window 1)")
        time.sleep(2.0)

    def click_box(self, box):
        _, x, y, w, h = box
        self.click_pt(x + w / 2, y + h / 2)

    def end(self):
        try:
            ppt("exit slide show (slide show view of slide show window 1)")
        except RuntimeError:
            pass
        time.sleep(1.0)


def emit(item, **values):
    print(json.dumps({"item": item, **values}, ensure_ascii=False), flush=True)


def main():
    job, mouse = sys.argv[1], sys.argv[2]
    boxes = json.load(open(os.path.join(job, "buttons.json")))
    ppt(f'open POSIX file "{os.path.join(job, DECK)}"')
    for _ in range(60):
        if DECK in ppt("return name of every presentation"):
            break
        time.sleep(1)
    show = Show(mouse)
    blank = (900.0, 500.0)
    try:
        osa('tell application "Microsoft PowerPoint" to activate')
        # Custom shows with and without return: the link, then clicks on bare slide.
        for name, item in [("cs-return", "custom show with return"), ("cs", "custom show without return")]:
            show.start()
            steps = [state()]
            show.click_box(boxes[name])
            steps.append(state())
            for _ in range(3):
                show.click_pt(*blank)
                steps.append(state())
            emit(item, steps=steps)
            show.end()

        # Back inside a custom show: to its second slide, then back three times.
        show.start()
        show.click_box(boxes["cs-return"])
        steps = [state()]
        show.click_pt(*blank)
        steps.append(state())
        for _ in range(3):
            show.previous()
            steps.append(state())
        emit("back in a custom show", steps=steps)
        show.end()

        # Last slide viewed: 1, 2, 3 by clicks, the link on slide 3, a click, the link again.
        show.start()
        steps = [state()]
        show.click_pt(*blank)
        steps.append(state())
        show.click_pt(*blank)
        steps.append(state())
        show.click_box(boxes["last-on-3"])
        steps.append(state())
        show.click_pt(*blank)
        steps.append(state())
        show.click_box(boxes["last-on-3"])
        steps.append(state())
        emit("last slide viewed", steps=steps)
        show.end()

        # Last slide viewed with none viewed: the link on the first slide.
        show.start()
        steps = [state()]
        show.click_box(boxes["last"])
        steps.append(state())
        emit("last slide viewed with none", steps=steps)
        show.end()

        # The links PowerPoint asks about: what it shows, then its answer that runs and opens
        # nothing (취소), or its only button. The program link is not driven (README.md). The file
        # link opens the probe's text file in TextEdit without asking; close it afterwards.
        for name in ["macro", "file", "pres"]:
            show.start()
            show.click_box(boxes[name])
            seen = dialogs()
            emit(f"{name} link", dialogs=seen, after=state())
            answer(seen)
            time.sleep(1.5)
            emit(f"{name} link after the answer", dialogs=dialogs())
            show.end()
            if subprocess.run(["pgrep", "-x", "TextEdit"], capture_output=True).returncode == 0:
                osa(
                    'tell application "System Events" to tell process "TextEdit"\n'
                    'if exists window "typeslides-probe.txt" then click (first button of window "typeslides-probe.txt" '
                    'whose subrole is "AXCloseButton")\nend tell',
                    timeout=30,
                )
    finally:
        show.end()
        try:
            ppt(f'close presentation "{DECK}" saving no')
        except RuntimeError as e:
            emit("close failed", error=str(e))
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')


if __name__ == "__main__":
    powerpoint.hold_lock()

    def reading():
        with powerpoint.Session() as session:
            session.watch(DECK)
            main()

    powerpoint.undisturbed(reading)
