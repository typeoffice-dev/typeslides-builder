"""Plays a deck as a slide show on its own timings and records the main display into a movie
(stream.swift), for readings that need every frame of a transition or an effect. The show is the
real one: what it draws and when are the machine's, and a frame's time is the time the display
showed it. A movie PowerPoint exports (../playback/run.sh) has steadier frames and is the first
choice where a deck can be exported.

    python3 -I record.py <deck.pptx> <out.mp4> [--slides <first>-<last>] [--press <seconds>]

The deck's slides move on by their own `advTm`, or, with `--press`, by the right arrow alone, pressed
every so many seconds until the show ends. The movie is the slide alone, 1920 x 1080, without the
black bars above and below it. Beside it `<out>.json` holds the show's planned length, when it was
asked for, when each key was pressed and how many frames came, all from the movie's first frame. It
runs under the PowerPoint lock (../lib/powerpoint.py) and only while nobody uses the machine: a touch
ends the show.
"""

import argparse

import json
import os
import re
import subprocess
import sys
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

import powerpoint  # noqa: E402
from drive import (  # noqa: E402
    KEYS,
    SLIDE_PT,
    Stop,
    dialogs,
    end_show,
    fill_display,
    open_deck,
    osa,
    posted,
    ppt,
    screen_points,
    uptime,
)

SIZE = (1920, 1080)
# How long nobody has to have used the machine before the show starts.
QUIET_S = 60
SPEEDS = {"fast": 500, "med": 750, "slow": 1000}
# A show moved on by keys is given up after so many of them a slide.
MOST_PRESSES = 12


def slide_parts(z):
    """The names of the deck's slide parts, as the probe decks number them in order."""
    names = [n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)]
    return sorted(names, key=lambda n: int(re.findall(r"\d+", n)[0]))


def planned_seconds(deck, first, last):
    """How long the timings of the deck's slides `first` to `last` take: each one's transition and
    rest."""
    total = 0
    with zipfile.ZipFile(deck) as z:
        for name in slide_parts(z)[first - 1:last]:
            found = re.search(r"<p:transition\b[^>]*>", z.read(name).decode("utf-8"))
            tag = found.group(0) if found else ""
            rest = re.search(r'\badvTm="(\d+)"', tag)
            if not rest:
                raise Stop(f"{name} states no advTm")
            length = re.search(r'\bp14:dur="(\d+)"', tag)
            speed = re.search(r'\bspd="(\w+)"', tag)
            total += int(rest.group(1)) + (int(length.group(1)) if length else SPEEDS[speed.group(1) if speed else "fast"])
    return total / 1000


def played(clicker, press, planned, pressed, start):
    """Waits for the show's end, pressing the right arrow every `press` seconds when it is given, the
    times noted in `pressed`; answers what ended the wait."""
    began = time.monotonic()
    touched = began
    looked = began
    while time.monotonic() - began < planned + 12:
        time.sleep(0.05)
        now = time.monotonic()
        if press and now - began >= press * (len(pressed) + 1):
            pressed.append(round(posted(clicker, "--key", str(KEYS["right"])) - start, 3))
            touched = time.monotonic()
        if now - looked < (3 if press else 1):
            continue
        looked = now
        # The keys pressed here count as use of the machine too: only one that came later is a person's.
        if powerpoint.idle_seconds() < now - touched - 1:
            return "somebody is at the machine"
        if (press or now - began > planned + 3) and ppt("return (count of slide show windows) as text") == "0":
            return "the show ended"
    return "the show's time has passed"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("deck")
    parser.add_argument("out")
    parser.add_argument("--slides")
    parser.add_argument("--press", type=float)
    args = parser.parse_args()
    deck, out = args.deck, args.out
    name = os.path.basename(deck)
    with zipfile.ZipFile(deck) as z:
        slides = len(slide_parts(z))
    first, last = (int(n) for n in args.slides.split("-")) if args.slides else (1, slides)
    count = last - first + 1
    planned = count * MOST_PRESSES * args.press if args.press else planned_seconds(deck, first, last)
    work = os.path.splitext(out)[0]
    clicker, streamer = work + ".click-tool", work + ".stream-tool"
    powerpoint.tool(os.path.join(HERE, "click.swift"), clicker)
    subprocess.run(["swiftc", "-O", "-o", streamer, os.path.join(HERE, "stream.swift")], check=True)
    if dialogs(name):
        raise Stop(f"a dialog is up before the run: {dialogs(name)}")
    if powerpoint.idle_seconds() < QUIET_S:
        raise Stop("somebody is at the machine")
    record = {"deck": name, "slides": [first, last], "planned_s": planned, "pressed_s": []}
    stream = None
    try:
        if not open_deck(deck):
            raise Stop("the deck did not open")
        time.sleep(2)
        if dialogs(name):
            raise Stop(f"the deck brought up a dialog: {dialogs(name)}")
        # The pointer rests in the black bar above the slide, away from everything the show draws, on
        # PowerPoint's window below the menu bar.
        sw, sh = screen_points()
        fit = min(sw / SLIDE_PT[0], sh / SLIDE_PT[1])
        w, h = SLIDE_PT[0] * fit, SLIDE_PT[1] * fit
        fill_display()
        powerpoint.post([clicker, "--move", sw / 2, max((sh - h) / 2 - 8, 2)], timeout=30)
        time.sleep(1)
        box = [(sw - w) / 2, (sh - h) / 2, w, h]
        stream = subprocess.Popen(
            [streamer, out, *(f"{v:.3f}" for v in box), *map(str, SIZE)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )
        ready = stream.stdout.readline().split()
        if ready[:1] != ["ready"]:
            raise Stop("the recorder did not start")
        start = int(ready[1]) / 1e9
        settings = "slide show settings of presentation (item 1 of argv)"
        way = "manual advance" if args.press else "use slide timings"
        ppt(
            f"set range type of {settings} to slide show range\n"
            f"set starting slide of {settings} to {first}\n"
            f"set ending slide of {settings} to {last}\n"
            f"set advance mode of {settings} to slide show advance {way}\n"
            f"set loop until stopped of {settings} to false\n"
            f"activate\nrun slide show {settings}",
            name,
        )
        record["asked_s"] = round(uptime() - start, 3)
        record["ended"] = played(clicker, args.press, planned, record["pressed_s"], start)
    finally:
        if stream is not None:
            try:
                said = stream.communicate("", timeout=120)[0].split()
            except subprocess.TimeoutExpired:
                stream.kill()
                said = []
            if "written" in said:
                at = said.index("written")
                record["frames"], record["left_out"] = int(said[at + 1]), int(said[at + 2])
        try:
            end_show()
            time.sleep(1.5)
            ppt(
                "if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no",
                name,
            )
        except (RuntimeError, subprocess.SubprocessError):
            pass
        try:
            osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        except RuntimeError:
            pass
        for tool in (clicker, streamer):
            if os.path.exists(tool):
                os.remove(tool)
        with open(work + ".json", "w", encoding="utf-8") as f:
            json.dump(record, f, indent=1)
            f.write("\n")
        print(json.dumps(record))


if __name__ == "__main__":
    powerpoint.hold_lock()
    try:
        with powerpoint.Session() as session:
            session.watch(sys.argv[1])
            main()
    except (Stop, powerpoint.Disturbed) as e:
        print(json.dumps({"stopped": str(e)}))
        sys.exit(1)
