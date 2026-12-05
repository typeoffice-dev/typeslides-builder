"""Opens a deck in PowerPoint under the lock, records its windows (a repair prompt shows as one
of its own), saves it as PDF beside it and closes it.

    python3 -I reopen.py <job-dir> <deck-name> <out-dir>
"""
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
sys.path.insert(0, HERE)
import powerpoint  # noqa: E402
import drive  # noqa: E402

def main():
    job, deck, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    path = os.path.join(job, deck)
    drive.open_deck(path, deck)
    time.sleep(4)
    drive.shot("reopen", out)
    text = drive.axdump("reopen", out)
    drive.log("windows", [l for l in text.splitlines() if l.startswith("W[")])
    drive.log("screen-windows", powerpoint.screen_windows())
    pdf = os.path.join(job, os.path.splitext(deck)[0] + ".pdf")
    drive.ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv)) as save as PDF", deck, pdf)
    drive.log("pdf", drive.wait_written(pdf))
    drive.ppt("close presentation (item 1 of argv) saving no", deck)
    subprocess.run(["cp", pdf, out], check=True)

if __name__ == "__main__":
    powerpoint.hold_lock()
    with powerpoint.Session() as session:
        session.watch(sys.argv[2])
        main()
    drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
