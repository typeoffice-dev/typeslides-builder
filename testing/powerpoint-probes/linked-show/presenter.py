"""The linked-show probe in the presenter view (README.md): links.pptx (make_decks.py) is shown with
its presenter view on the main display and the slide show on an added 1600 x 900 display, the show
is moved to slide 2, the file link to other.pptx is pressed on the added display, then Escape is
pressed twice; both displays are captured after each step and PowerPoint's windows and
presentations are printed as one JSON line per step.

Usage: run by presenter.sh, which holds the end-to-end lane's display lock and the PowerPoint lock:
python3 -I presenter.py <job-dir> <shots-dir> <mouse-tool> <virtual-display-binary>. Closes every
presentation of the probe on every way out and removes the added display.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

import powerpoint  # noqa: E402

DECK = "links.pptx"
DECKS = ["links.pptx", "other.pptx", "other2.pptx", "other.ppsx", "third.pptx", "locked.pptx", "broken.pptx"]
SLIDE_W, SLIDE_H = 960.0, 540.0


def osa(script, *args, timeout=60):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body, *args):
    return osa('on run argv\ntell application "Microsoft PowerPoint"\nwith timeout of 40 seconds\n' + body
               + "\nend timeout\nend tell\nend run", *args)


def screens():
    """The displays' frames, (x, y, w, h) in points, the main display first."""
    out = osa('use framework "AppKit"\nset r to ""\nrepeat with s in current application\'s NSScreen\'s screens()\n'
              'set f to s\'s frame()\nset r to r & (item 1 of item 1 of f) & "," & (item 2 of item 1 of f) & "," & '
              '(item 1 of item 2 of f) & "," & (item 2 of item 2 of f) & ";"\nend repeat\nreturn r')
    frames = []
    for part in out.split(";"):
        if part.strip():
            frames.append(tuple(float(v) for v in part.split(",")))
    return frames


def main(job, shots, inp):
    def emit(step):
        for d in (1, 2):
            subprocess.run(["screencapture", "-x", "-D", str(d), os.path.join(shots, f"presenter-{step}-d{d}.png")],
                           timeout=30, check=False)
        print(json.dumps({"step": step, "presentations": powerpoint.presentations(),
                          "windows": powerpoint.windows()}, ensure_ascii=False), flush=True)

    def key(code):
        """Posts the key `code` to PowerPoint's process alone."""
        pid = powerpoint.powerpoint_pid()
        subprocess.run(
            ["osascript", "-l", "JavaScript", "-e",
             'ObjC.import("CoreGraphics"); function run(argv) { var pid = parseInt(argv[0]); '
             "[true, false].forEach(function (down) { $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent("
             "null, parseInt(argv[1]), down)); delay(0.03); }); }", str(pid), str(code)],
            check=True, timeout=20)
        time.sleep(3.0)

    def move(x, y):
        subprocess.run(
            ["osascript", "-l", "JavaScript", "-e",
             'ObjC.import("CoreGraphics"); function run(argv) { $.CGEventPost(0, '
             "$.CGEventCreateMouseEvent(null, 5, {x: parseFloat(argv[0]), y: parseFloat(argv[1])}, 0)); }",
             str(x), str(y)], check=True, timeout=20)
        time.sleep(0.4)

    frames = screens()
    print(json.dumps({"screens": frames}), flush=True)
    main_frame = frames[0]
    added = frames[1]
    ppt("open POSIX file (item 1 of argv)", os.path.join(job, DECK))
    time.sleep(3)
    ppt("set show with presenter of slide show settings of presentation (item 1 of argv) to true", DECK)
    ppt("activate\nrun slide show slide show settings of presentation (item 1 of argv)", DECK)
    time.sleep(6)
    emit("start")
    key(124)
    emit("slide-2")
    # The added display's frame is in AppKit's coordinates (origin bottom left of the main
    # display); the input tool takes points from the main display's top left.
    x0 = added[0]
    y0 = main_frame[3] - (added[1] + added[3])
    scale = min(added[2] / SLIDE_W, added[3] / SLIDE_H)
    left = x0 + (added[2] - SLIDE_W * scale) / 2
    top = y0 + (added[3] - SLIDE_H * scale) / 2
    bx, by = 40 + 100, 40 + 45
    x, y = left + bx * scale, top + by * scale
    move(x - 6, y)
    move(x, y)
    time.sleep(0.8)
    subprocess.run([inp, "click", str(x), str(y)], check=True, timeout=60)
    time.sleep(3.0)
    emit("pressed-file")
    key(53)
    emit("escape-1")
    key(53)
    emit("escape-2")


if __name__ == "__main__":
    powerpoint.hold_lock()
    job, shots, inp, display = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
    os.makedirs(shots, exist_ok=True)
    vd = subprocess.Popen([display, "1600", "900"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        vd.stdout.readline()
        time.sleep(2)
        with powerpoint.Session() as session:
            for deck in DECKS:
                session.watch(deck)
            powerpoint.launch()
            session.refuse_if_blocked(*DECKS)
            try:
                main(job, shots, inp)
            finally:
                for _ in range(3):
                    try:
                        if int(ppt("return count of slide show windows")) == 0:
                            break
                        ppt("exit slide show (slide show view of slide show window 1)")
                    except (RuntimeError, ValueError):
                        break
                    time.sleep(1)
    finally:
        vd.stdin.close()
        try:
            vd.wait(timeout=8)
        except subprocess.TimeoutExpired:
            vd.kill()
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        # The lock is let go only once PowerPoint shows no dialog, modal state or window on screen.
        for _ in range(5):
            left = powerpoint.blocked(DECKS) + powerpoint.screen_windows()
            if not left:
                break
            subprocess.run(["osascript", os.path.join(HERE, "..", "cancel-dialog.applescript"), DECK],
                           capture_output=True, timeout=120, check=False)
            time.sleep(3)
        else:
            print(f"NOT CLEAR: {left}", flush=True)
