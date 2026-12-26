"""Drives jumpback.pptx (make_deck.py) through PowerPoint's slide show: from slide 1 a slide jump
forward past other slides, then back twice, by the left arrow key and by the slide show view's
`go to previous slide`; prints where the show stands after each, one JSON line per case.

Usage: python3 -I drive_jumpback.py <job-dir> <mouse-tool>. Holds the PowerPoint lock
(../lib/powerpoint.py), taken by run_jumpback.sh or here when run alone.
"""

import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "lib"))

import drive  # noqa: E402
import powerpoint  # noqa: E402

drive.DECK = "jumpback.pptx"


def left_arrow():
    """The left arrow key, posted to PowerPoint's process (it stands in front for the show)."""
    pid = drive.osa('tell application "System Events" to unix id of process "Microsoft PowerPoint"')
    subprocess.run(
        [
            "osascript", "-l", "JavaScript", "-e",
            'ObjC.import("CoreGraphics"); [true, false].forEach(function (d) { '
            f"$.CGEventPostToPid({pid}, $.CGEventCreateKeyboardEvent(null, 123, d)); delay(0.03); }});",
        ],
        check=True, capture_output=True, timeout=30,
    )
    time.sleep(2.0)


def main():
    powerpoint.hold_lock()
    job, mouse = sys.argv[1], sys.argv[2]
    boxes = json.load(open(os.path.join(job, "buttons.json")))["jumpback"]
    drive.ppt(f'open POSIX file "{os.path.join(job, drive.DECK)}"')
    for _ in range(60):
        if drive.DECK in drive.ppt("return name of every presentation"):
            break
        time.sleep(1)
    show = drive.Show(mouse)
    try:
        drive.osa('tell application "Microsoft PowerPoint" to activate')
        # The deck's buttons stand on slide 1; `last-on-3` is the box of slide 3's button in the
        # links deck, which this deck does not have.
        for name in ("to-4", "to-6"):
            for back, how in [(left_arrow, "left arrow"), (show.previous, "go to previous slide")]:
                show.start()
                steps = [drive.state()]
                show.click_box(boxes[name])
                steps.append(drive.state())
                for _ in range(2):
                    back()
                    steps.append(drive.state())
                drive.emit(f"{name}, back by {how}", steps=steps)
                show.end()
    finally:
        show.end()
        try:
            drive.ppt(f'close presentation "{drive.DECK}" saving no')
        except RuntimeError as e:
            drive.emit("close failed", error=str(e))
        drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')


if __name__ == "__main__":
    powerpoint.undisturbed(main)
