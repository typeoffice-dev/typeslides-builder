"""A run of the on-screen readings (drive.py) that posts no event it cannot place: every press of the
mouse and of a key is preceded by a check that PowerPoint is in front with the run's own deck and,
for the mouse, that the point belongs to PowerPoint (`ax at`, ax.swift). A check that fails ends the
run, closing the decks it opened. The tool that posts asks again right before every event
(../lib/events.swift); a run it ended as disturbed is read again from its start, and one disturbed each time ends with exit
code 5.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import drive  # noqa: E402
import powerpoint  # noqa: E402
from drive import Run, Stop, find, press, sysev  # noqa: E402

POWERPOINT = "com.microsoft.Powerpoint"
# The program that shows the system's notices.
NOTICES = "com.apple.UserNotificationCenter"
# The width of a window whose ribbon shows every group of 도형 서식, in points.
WIDE = 1400


class Guarded(Run):
    """A run that posts no event it cannot place."""

    def in_front(self, *points):
        """Stops unless PowerPoint is in front with this run's deck and owns every point given."""
        if not points:
            points = ((self.at.win[1] + self.at.win[3] / 2, self.at.win[2] + 8),)
        for x, y in points:
            front, owner = self.owner(x, y)
            if owner == NOTICES and self.close_notice():
                front, owner = self.owner(x, y)
            if front != POWERPOINT or owner != POWERPOINT:
                raise Stop(f"({x:.0f}, {y:.0f}) is {owner or 'nobody'}'s with {front or 'nothing'} in front")
        if self.window(self.decks[-1]) != self.at.win:
            raise Stop("the deck's window moved")

    def owner(self, x, y):
        """The bundle identifiers of the application in front and of the one at the point."""
        r = subprocess.run(
            [os.path.join(self.tools, "ax"), "at", str(round(x)), str(round(y))], capture_output=True, text=True, timeout=30
        )
        return (r.stdout.strip().split("\t") + ["", ""])[:2]

    def close_notice(self):
        """Closes the notice of macOS that a program quit, which lies over every window, with
        「무시」; any other prompt of the system is left alone. Whether one was closed."""
        r = subprocess.run([os.path.join(self.tools, "notice"), "close"], capture_output=True, text=True, timeout=30)
        self.emit("notice", words=r.stdout.strip(), closed=r.returncode == 0)
        time.sleep(1.0)
        return r.returncode == 0

    def front(self, deck):
        self.at = super().front(deck)
        return self.at

    def mouse(self, kind, *args):
        numbers = [a for a in args if isinstance(a, (int, float))]
        points = list(zip(numbers[0::2], numbers[1::2])) if kind != "drag" else [tuple(numbers[0:2]), tuple(numbers[2:4])]
        if kind == "path":
            points = points[::10] + points[-1:]
        self.in_front(*points)
        super().mouse(kind, *args)

    def key(self, code, *held):
        self.in_front()
        super().key(code, *held)


def opened(run, deck):
    """Opens `deck` in front, in a window wide enough that no group of the ribbon is folded, and
    answers where its slide stands on the screen."""
    run.open(deck)
    if run.front(deck).win[3] < WIDE:
        sysev(f"set size of front window to {{{WIDE}, 860}}")
        time.sleep(1.0)
    return run.front(deck)


def select(run, m, places):
    """Selects what stands at each of `places` (slide inches), in order, the later ones with ⇧ held:
    the ribbon shows the tab of what is selected only for a selection made with the mouse. A place
    on a text box's words is (x, y, "words"): pressed first it sets the caret, which Escape turns
    into the box selected."""
    for i, (x, y, *words) in enumerate(places):
        run.click(m.pt(x, y), shift=i > 0)
        if words and i == 0:
            run.escape()
    time.sleep(0.6)


def show_shape_tab(command):
    """Shows 도형 서식 with its commands, `command` among them: pressing the tab that is shown folds
    the ribbon, and pressed again it opens. The tab follows the selection by a moment, on a busy
    machine by seconds."""
    for look in range(12):
        try:
            find("도형 서식", "AXRadioButton")
            break
        except Stop:
            if look == 11:
                raise
            time.sleep(0.7)
    press("도형 서식", "AXRadioButton")
    try:
        find(command)
    except Stop:
        press("도형 서식", "AXRadioButton")


def run_guarded(places, reading):
    """Runs `reading` with a guarded run of `places` (the decks' folder, the captures' and the
    tools') under the PowerPoint lock, and leaves no deck of it open."""
    powerpoint.hold_lock()
    deck_dir, shot_dir, tools = places
    os.makedirs(shot_dir, exist_ok=True)
    drive.TOOLS = tools

    def once():
        """Reads once; answers whether it came to its end."""
        run = Guarded(deck_dir, shot_dir, tools)
        with run.session:
            run.session.refuse_if_blocked()
            try:
                reading(run)
            except (Stop, RuntimeError, subprocess.SubprocessError) as error:
                print(json.dumps({"error": str(error)}, ensure_ascii=False), flush=True)
                return False
            finally:
                for deck in list(run.decks):
                    run.close(deck)
                run.hide()
        return True

    try:
        ended = powerpoint.undisturbed(once)
    except powerpoint.Disturbed:
        sys.exit(5)
    if not ended:
        sys.exit(4)
