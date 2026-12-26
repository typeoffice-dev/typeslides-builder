"""Drives sidcid.pptx (make_deck.py) through PowerPoint's slide show: for each slide jump that
names its slide by number, slide id and custom show id, where the link lands and where two
clicks on bare slide go after it. Saves a copy first, to read what PowerPoint writes back.

Usage: python3 -I drive_sidcid.py <job-dir> <mouse-tool>, under the PowerPoint lock (run_sidcid.sh).
"""

import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import drive  # noqa: E402
import powerpoint  # noqa: E402

DECK = "sidcid.pptx"


def main():
    job, mouse = sys.argv[1], sys.argv[2]
    drive.DECK = DECK
    boxes = json.load(open(os.path.join(job, "buttons.json")))["sidcid"]
    drive.ppt(f'open POSIX file "{os.path.join(job, drive.DECK)}"')
    for _ in range(60):
        if drive.DECK in drive.ppt("return name of every presentation"):
            break
        time.sleep(1)
    saved = os.path.join(job, "sidcid-saved.pptx")
    drive.ppt(f'save presentation "{drive.DECK}" in POSIX file "{saved}" as save as Open XML presentation')
    for _ in range(60):
        if drive.DECK in drive.ppt("return name of every presentation"):
            break
        if "sidcid-saved.pptx" in drive.ppt("return name of every presentation"):
            break
        time.sleep(1)
    names = drive.ppt("return name of every presentation")
    deck = "sidcid-saved.pptx" if "sidcid-saved.pptx" in names else drive.DECK
    drive.DECK = deck
    show = drive.Show(mouse)
    blank = (900.0, 500.0)
    try:
        drive.osa('tell application "Microsoft PowerPoint" to activate')
        for name in boxes:
            show.start()
            steps = [drive.state()]
            show.click_box(boxes[name])
            steps.append(drive.state())
            for _ in range(2):
                show.click_pt(*blank)
                steps.append(drive.state())
            drive.emit(name, steps=steps)
            show.end()
    finally:
        show.end()
        try:
            drive.ppt(f'close presentation "{deck}" saving no')
        except RuntimeError as e:
            drive.emit("close failed", error=str(e))
        drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')


if __name__ == "__main__":
    powerpoint.undisturbed(main)
