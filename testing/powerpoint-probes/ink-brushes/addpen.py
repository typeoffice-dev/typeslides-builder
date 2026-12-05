"""Opens a deck, picks the Draw tab, opens 「추가」 and records its menu, under the lock.
python3 -I addpen.py <job-dir> <deck> <out-dir> [item to press] [then draw]"""
import os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint
sys.path.insert(0, os.path.join(HERE, "..", "ink-keep"))
import drive

OPEN = r'''
on run argv
tell application "System Events" to tell process "Microsoft PowerPoint"
  set frontmost to true
  set w to (first window whose name contains "draw-probe")
  click (first radio button of (first tab group of w) whose name is "그리기")
  delay 2
end tell
end run
'''

DUMP = r'''
on run argv
tell application "System Events" to tell process "Microsoft PowerPoint"
  set r to ""
  repeat with w in windows
    try
    set es to entire contents of w
    on error
    set es to {}
    end try
    repeat with e in es
      try
        set c to class of e as text
        set nm to name of e as text
        if nm is not "missing value" and nm is not "" then set r to r & c & " | " & nm & " | " & (position of e as text) & " | " & (size of e as text) & linefeed
      end try
    end repeat
  end repeat
  return r
end tell
end run
'''

def main():
    job, deck, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    count = powerpoint.osascript('tell application "Microsoft PowerPoint" to return count of presentations')
    if count != (0, "0"):
        raise SystemExit(f"presentations open: {count}")
    drive.open_deck(os.path.join(job, deck), deck)
    time.sleep(3)
    drive.osa(OPEN, timeout=240)
    # 「추가」 at its place on this display (drawtab.txt: 510,254 size 50x66), its arrow at the bottom.
    drive.inp("click", 535, 305)
    time.sleep(1.5)
    sub = os.environ.get("SUB")
    if sub:
        x, y = sub.split(",")
        drive.inp("move", x, y)
        time.sleep(1.0)
        if os.environ.get("SUB_CLICK"):
            drive.inp("click", x, y)
            time.sleep(1.5)
    drive.shot("addmenu", out)
    try:
        text = drive.osa(DUMP, timeout=240)
    except RuntimeError as e:
        text = f"ERR {e}"
    open(os.path.join(out, "addmenu.txt"), "w").write(text)
    if not os.environ.get("KEEP_MENU"):
        drive.inp("key", 53)

if __name__ == "__main__":
    powerpoint.hold_lock()
    with powerpoint.Session() as session:
        session.watch(sys.argv[2])
        try:
            main()
        finally:
            try:
                drive.osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
            except RuntimeError:
                pass
