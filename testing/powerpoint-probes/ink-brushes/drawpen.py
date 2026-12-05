"""Draws one stroke with the Draw tab's pen at a gallery place and saves the deck under a new name,
under the lock. python3 -I drawpen.py <job-dir> <deck> <out-dir> <gallery x,y> <saved name>"""
import os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint
sys.path.insert(0, os.path.join(HERE, "..", "ink-keep"))
import drive

TAB = r'''
tell application "System Events" to tell process "Microsoft PowerPoint"
  set frontmost to true
  set w to (first window whose name contains "draw-probe")
  click (first radio button of (first tab group of w) whose name is "그리기")
  delay 2
end tell
'''

def main():
    job, deck, out, at, saved = sys.argv[1:6]
    os.makedirs(out, exist_ok=True)
    count = powerpoint.osascript('tell application "Microsoft PowerPoint" to return count of presentations')
    if count != (0, "0"):
        raise SystemExit(f"presentations open: {count}")
    drive.open_deck(os.path.join(job, deck), deck)
    time.sleep(3)
    drive.osa(TAB, timeout=120)
    x, y = at.split(",")
    drive.inp("click", x, y)
    time.sleep(1.5)
    drive.shot("picked", out)
    drive.inp("poly", 600, 520, 700, 560, 800, 520, 900, 560)
    time.sleep(1)
    drive.shot("drawn", out)
    path = os.path.join(job, saved)
    drive.ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv))", deck, path)
    drive.log("saved", drive.wait_written(path))
    drive.ppt("close presentation (item 1 of argv) saving no", saved)
    subprocess.run(["cp", path, out], check=True)

if __name__ == "__main__":
    powerpoint.hold_lock()
    with powerpoint.Session() as session:
        session.watch(sys.argv[2])
        session.watch(sys.argv[5])
        try:
            main()
        finally:
            try:
                drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
            except RuntimeError:
                pass
