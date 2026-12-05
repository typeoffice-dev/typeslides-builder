"""Drives the linked-show probe's decks (make_decks.py) through PowerPoint's slide show and prints
one JSON line per reading: after each press, where every slide show window stands (its
presentation, slide and state), which presentations are open, which windows PowerPoint lists and
the dialogs it shows.

Usage: python3 -I drive.py <job-dir> <mouse-tool> <shots-dir> [<scenario>...] (every scenario
when none is named). Run by run.sh under the PowerPoint lock. Brings PowerPoint to the front for
the presses and hides it after. A dialog the press brings up is read, then answered with the
button that opens and runs nothing (취소, 아니요), never with Return; a prompt drawn inside a
window that lists no button is answered with Escape posted to PowerPoint's process. Every
presentation a scenario opened is closed without saving before the next one starts.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

import powerpoint  # noqa: E402

# The deck whose show the scenarios start; the timed scenarios run with their own deck alone.
DECK = os.environ.get("LINKED_DECK", "links.pptx")
DECKS = ["links.pptx", "timed.pptx", "timed-still.pptx", "timed-control.pptx", "media.pptx", "other.pptx", "other2.pptx", "other.ppsx", "third.pptx", "locked.pptx", "broken.pptx"]
SLIDE_W, SLIDE_H = 960.0, 540.0
# A point of every probe slide that holds no link: a press there moves the show on.
BLANK = (480.0, 380.0)


def osa(script, *args, timeout=90):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body, *args):
    return osa('on run argv\ntell application "Microsoft PowerPoint"\nwith timeout of 60 seconds\n'
               + body + "\nend timeout\nend tell\nend run", *args)


def shows():
    """Every slide show window: its presentation, the slide it stands on and its state."""
    try:
        out = ppt(
            'set collected to ""\nrepeat with i from 1 to (count of slide show windows)\n'
            'set deckName to "?"\ntry\nset deckName to name of presentation of slide show window i\nend try\n'
            'set slideAt to "-"\ntry\nset slideAt to (slide index of slide of slide show view of slide show window i) as text\nend try\n'
            'set stateNow to "?"\ntry\nset stateNow to (slide state of slide show view of slide show window i) as text\nend try\n'
            'set collected to collected & deckName & "|" & slideAt & "|" & stateNow & linefeed\nend repeat\nreturn collected')
    except RuntimeError as e:
        return [f"error: {e}"]
    return [line for line in out.splitlines() if line.strip()]


def dialogs():
    """Every PowerPoint window that is a dialog, with its texts and buttons."""
    try:
        out = osa(
            'set r to ""\ntell application "System Events" to tell process "Microsoft PowerPoint"\n'
            "repeat with w in windows\ntry\nif subrole of w is \"AXDialog\" then\n"
            "set t to \"\"\ntry\nset t to (value of every static text of w) as text\nend try\n"
            "set b to \"\"\ntry\nset b to (name of every button of w) as text\nend try\n"
            "set r to r & (name of w) & \" | \" & t & \" | \" & b & linefeed\n"
            "end if\nend try\nend repeat\nend tell\nreturn r", timeout=30)
    except RuntimeError as e:
        return [f"error: {e}"]
    return [line for line in out.splitlines() if line.strip()]


def reading():
    # Reading a slide show view through AppleScript while the show runs leaves PowerPoint taking
    # the next press on a link as a press on the slide (every link press of a run that read the
    # views moved the show on): the views are read only when READ_VIEWS is set.
    return {
        "shows": shows() if os.environ.get("READ_VIEWS") else [],
        "presentations": powerpoint.presentations(),
        "windows": powerpoint.windows(),
        "dialogs": dialogs(),
    }


def answer():
    """Presses the button of a PowerPoint dialog that opens and runs nothing; never 예 or 열기."""
    return osa(
        'tell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\ntry\nif subrole of w is \"AXDialog\" then\n"
        "repeat with b in buttons of w\nset n to name of b as text\n"
        'if n starts with "취소" or n starts with "아니요" or n is "Cancel" or n is "No" then\n'
        "click b\nreturn n\nend if\nend repeat\nend if\nend try\nend repeat\nend tell\nreturn \"\"", timeout=30)


class Probe:
    def __init__(self, mouse, shots, buttons):
        self.mouse = mouse
        self.shots = shots
        self.buttons = buttons
        self.scenario = ""
        self.step = 0

    def emit(self, what, **values):
        self.step += 1
        tag = f"{self.scenario}-{self.step:02d}"
        subprocess.run(["screencapture", "-x", "-D", "1", os.path.join(self.shots, tag + ".png")], timeout=30,
                       check=False)
        print(json.dumps({"scenario": self.scenario, "step": self.step, "what": what, "t": round(time.monotonic(), 2),
                          **reading(), **values},
                         ensure_ascii=False), flush=True)

    def rect(self):
        bounds = ppt("return bounds of slide show window 1")
        left, top, right, bottom = [float(v) for v in bounds.split(", ")]
        w, h = right - left, bottom - top
        scale = min(w / SLIDE_W, h / SLIDE_H)
        sw, sh = SLIDE_W * scale, SLIDE_H * scale
        return left + (w - sw) / 2, top + (h - sh) / 2, scale

    def click(self, x_pt, y_pt):
        """Moves the pointer onto the slide point, rests, then clicks there: the show takes a
        press as a link's only once the pointer has moved over the link."""
        left, top, scale = self.rect()
        x, y = left + x_pt * scale, top + y_pt * scale
        for dx in (-6, 0):
            subprocess.run(
                ["osascript", "-l", "JavaScript", "-e",
                 'ObjC.import("CoreGraphics"); function run(argv) { $.CGEventPost(0, '
                 "$.CGEventCreateMouseEvent(null, 5, {x: parseFloat(argv[0]), y: parseFloat(argv[1])}, 0)); }",
                 str(x + dx), str(y)], check=True, timeout=20)
            time.sleep(0.4)
        time.sleep(0.8)
        subprocess.run([self.mouse, "click", str(x), str(y)], check=True)
        time.sleep(3.0)

    def press(self, deck, case):
        x, y, w, h = self.buttons[deck][case]
        self.click(x + w / 2, y + h / 2)
        self.emit(f"pressed {case} on {deck}")

    def blank(self):
        self.click(*BLANK)
        self.emit("pressed the slide")

    def escape(self):
        powerpoint.escape()
        time.sleep(2.5)
        self.emit("escape")

    def start(self, deck=DECK):
        """Starts the show of `deck` and presses the slide once, onto its second slide."""
        ppt(f'run slide show (slide show settings of presentation "{deck}")')
        time.sleep(4.0)
        self.click(*BLANK)
        self.emit("links show on its second slide")

    def clear(self):
        """Ends every show and closes every presentation but links.pptx, without saving; answers
        a dialog left up."""
        for _ in range(4):
            if dialogs():
                answer()
                time.sleep(1.5)
            try:
                n = int(ppt("return count of slide show windows"))
            except (RuntimeError, ValueError):
                n = 0
            for _ in range(n):
                try:
                    ppt("exit slide show (slide show view of slide show window 1)")
                except RuntimeError:
                    pass
                time.sleep(1.0)
            for name in powerpoint.presentations() or []:
                if name not in (DECK, "timed.pptx", "timed-still.pptx") and powerpoint.names_any(name, DECKS):
                    powerpoint.close_presentation(name)
            time.sleep(1.0)


def scenarios(p):
    def opened_then_escape(case):
        p.start()
        p.press("links", case)
        if dialogs():
            p.emit("answered", answered=answer())
            time.sleep(1.5)
            p.emit("after the answer")
        else:
            p.escape()
            p.escape()

    def file():
        # Where the linked show starts, a press inside it, Escape back.
        p.start()
        p.press("links", "file")
        p.blank()
        p.escape()
        p.escape()

    def to_end():
        # The linked show played to its end and past it.
        p.start()
        p.press("links", "file")
        for _ in range(5):
            p.blank()

    def nested():
        p.start()
        p.press("links", "file")
        p.blank()
        p.press("other", "third")
        p.press("third", "other")
        p.escape()
        p.escape()
        p.escape()
        p.escape()

    def nested_to_end():
        p.start()
        p.press("links", "file")
        p.blank()
        p.press("other", "third")
        for _ in range(4):
            p.blank()

    def back():
        p.start()
        p.press("links", "file")
        p.blank()
        p.press("other", "back")
        p.escape()
        p.escape()
        p.escape()

    def twice():
        # The same link pressed again after the linked show ended.
        p.start()
        p.press("links", "file")
        p.escape()
        p.press("links", "file")
        p.escape()
        p.escape()

    def timed(deck="timed.pptx"):
        # The linking slide plays a video and moves on after ADVANCE_MS: whether either goes on,
        # waits or starts again while the linked show covers it is read from the captures and the
        # times of the readings.
        p.start(deck)
        # A link press opened nothing once the slide had stood for some seconds and a reading came
        # between (runs 10 to 16): the link is pressed at once, as in the other scenarios.
        p.press("timed", "file")
        time.sleep(9.0)
        p.emit("in the linked show, past the linking slide's time")
        p.escape()
        for _ in range(8):
            time.sleep(1.0)
            p.emit("back")

    def media():
        # The linking slide is the first and plays a video with a tone: the link is pressed the
        # moment the show stands, with no reading before; the video's frame counter in the
        # captures before, under and after the linked show tells whether it paused, stopped or
        # played on.
        ppt(f'run slide show (slide show settings of presentation "{DECK}")')
        time.sleep(2.5)
        p.press("timed", "file")
        time.sleep(6.0)
        p.emit("in the linked show")
        p.escape()
        for _ in range(4):
            time.sleep(1.0)
            p.emit("back")

    return {
        "media": media,
        "timed": timed,
        "timed-still": lambda: timed("timed-still.pptx"),
        "timed-control": lambda: timed("timed-control.pptx"),
        "file": file,
        "to-end": to_end,
        "nested": nested,
        "nested-to-end": nested_to_end,
        "back": back,
        "twice": twice,
        "plain": lambda: opened_then_escape("plain"),
        "sub": lambda: opened_then_escape("sub"),
        "whole": lambda: opened_then_escape("whole"),
        "show-file": lambda: opened_then_escape("show-file"),
        "self": lambda: opened_then_escape("self"),
        "fragment": lambda: opened_then_escape("fragment"),
        "slide": lambda: opened_then_escape("slide"),
        "gone": lambda: opened_then_escape("gone"),
        "locked": lambda: opened_then_escape("locked"),
        "broken": lambda: opened_then_escape("broken"),
    }


def main():
    job, mouse, shots = sys.argv[1], sys.argv[2], sys.argv[3]
    os.makedirs(shots, exist_ok=True)
    buttons = json.load(open(os.path.join(job, "buttons.json")))
    for deck in dict.fromkeys((DECK,) if DECK != "links.pptx" else (DECK, "timed.pptx", "timed-still.pptx")):
        ppt(f'open POSIX file "{os.path.join(job, deck)}"')
        for _ in range(60):
            if deck in (powerpoint.presentations() or []):
                break
            time.sleep(1)
    p = Probe(mouse, shots, buttons)
    table = scenarios(p)
    names = sys.argv[4:] or list(table)
    try:
        osa('tell application "Microsoft PowerPoint" to activate')
        for name in names:
            p.scenario = name
            p.step = 0
            try:
                table[name]()
            except (RuntimeError, subprocess.SubprocessError) as e:
                p.emit("failed", error=str(e))
            p.clear()
            p.emit("cleared")
            osa('tell application "Microsoft PowerPoint" to activate')
    finally:
        p.clear()
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')


if __name__ == "__main__":
    powerpoint.hold_lock()
    with powerpoint.Session() as session:
        for deck in DECKS:
            session.watch(deck)
        main()
