"""Opens each brush probe deck in PowerPoint under the lock, once and only while no presentation
is open (a deck that ends PowerPoint stops the run), records its windows, saves it as PDF, the
part's own picture (`save as picture`, with `BRUSH_PNG`) and a copy PowerPoint writes, and
closes it.

    python3 -I brush_run.py <job-dir> <out-dir> <deck-name>...
"""
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
sys.path.insert(0, os.path.join(HERE, "..", "ink-keep"))
import powerpoint  # noqa: E402
import drive  # noqa: E402


def one(job, deck, out):
    path = os.path.join(job, deck)
    stem = os.path.splitext(deck)[0]
    pid = powerpoint.powerpoint_pid()
    try:
        drive.ppt("open POSIX file (item 1 of argv)", path)
    except RuntimeError as err:
        drive.log(deck, "open error", err)
    for _ in range(20):
        if powerpoint.powerpoint_pid() != pid:
            drive.log(deck, "CRASHED: PowerPoint pid", pid, "->", powerpoint.powerpoint_pid())
            return False
        if deck in (powerpoint.presentations() or []):
            break
        time.sleep(1)
    else:
        drive.log(deck, "did not open")
        return False
    time.sleep(4)
    drive.shot("open-" + stem, out)
    text = drive.axdump("open-" + stem, out)
    drive.log(deck, "windows", [l for l in text.splitlines() if l.startswith("W[")])
    drive.log(deck, "screen-windows", powerpoint.screen_windows())
    pdf = os.path.join(job, stem + ".pdf")
    drive.ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv)) as save as PDF", deck, pdf)
    drive.log(deck, "pdf", drive.wait_written(pdf))
    if os.environ.get("BRUSH_PNG"):
        png = os.path.join(job, stem + "-ink.png")
        drive.ppt(
            "set p to presentation (item 1 of argv)\nset s to slide 1 of p\n"
            "save as picture (shape (count of shapes of s) of s) picture type save as PNG file file name (item 2 of argv)",
            deck, png)
        drive.log(deck, "png", drive.wait_written(png))
        subprocess.run(["cp", png, out], check=False)
    resaved = os.path.join(job, stem + "-ppt.pptx")
    drive.ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv)) as save as open XML presentation", deck, resaved)
    drive.log(deck, "resaved", drive.wait_written(resaved))
    names = powerpoint.presentations() or []
    for n in names:
        if n.startswith(stem):
            drive.ppt("close presentation (item 1 of argv) saving no", n)
    for f in (pdf, resaved):
        subprocess.run(["cp", f, out], check=True)
    return True


if __name__ == "__main__":
    powerpoint.hold_lock()
    job, out = sys.argv[1:3]
    os.makedirs(out, exist_ok=True)
    if not powerpoint.running():
        powerpoint.launch()
    count = powerpoint.osascript('tell application "Microsoft PowerPoint" to return count of presentations')
    if count != (0, "0"):
        raise SystemExit(f"presentations open: {count}")
    with powerpoint.Session() as session:
        for deck in sys.argv[3:]:
            session.watch(deck)
            session.watch(os.path.splitext(deck)[0] + "-ppt.pptx")
            if not one(job, deck, out):
                break
    drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
    import json
    open(os.path.join(out, "log.json"), "w").write(json.dumps(drive.LOG, indent=1, ensure_ascii=False))
