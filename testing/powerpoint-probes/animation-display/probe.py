"""Opens the animation probe deck in PowerPoint (under its lock), dumps the window's accessibility
names, optionally presses ribbon buttons by name and takes pictures. usage: probe.py <out> <steps json>"""
import json, os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint
OUT = sys.argv[1]; STEPS = json.loads(sys.argv[2])
JOB = os.environ["ANIM_JOB"]
DECK = os.environ.get("ANIM_DECK", "am.pptx")
os.makedirs(OUT, exist_ok=True)

def osa(script, *args, timeout=90):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0: raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()

def ppt(body, *args):
    return osa('on run argv\ntell application "Microsoft PowerPoint"\nwith timeout of 40 seconds\n' + body + "\nend timeout\nend tell\nend run", *args)

DUMP = r'''
set r to ""
tell application "System Events" to tell process "Microsoft PowerPoint"
  repeat with w in windows
    set r to r & "W " & (name of w as text) & linefeed
    repeat with e in (entire contents of w)
      try
        set c to class of e as text
        if c is in {"button", "radio button", "tab group", "checkbox", "static text", "menu button", "pop up button"} then
          set nm to ""
          try
            set nm to name of e as text
          end try
          set ps to ""
          try
            set ps to (position of e as text) & " " & (size of e as text)
          end try
          set r to r & "  " & c & " | " & nm & " | " & ps & linefeed
        end if
      end try
    end repeat
  end repeat
end tell
return r
'''
PRESS = r'''
on run argv
  set lab to item 1 of argv
  tell application "System Events" to tell process "Microsoft PowerPoint"
    repeat with w in windows
      repeat with e in (entire contents of w)
        try
          if (name of e as text) is lab then
            perform action "AXPress" of e
            return "pressed"
          end if
        end try
      end repeat
    end repeat
  end tell
  return "none"
end run
'''

def shot(tag):
    subprocess.run(["screencapture", "-x", "-D", "1", f"{OUT}/{tag}.png"], timeout=30)

if __name__ == "__main__":
    powerpoint.hold_lock()
    def reading():
        with powerpoint.Session() as s:
            s.watch(DECK)
            powerpoint.launch()
            s.refuse_if_blocked(DECK)
            now = powerpoint.presentations()
            if now and now != ['missing value']:
                raise SystemExit(f"presentations open: {now}")
            try:
                ppt("open POSIX file (item 1 of argv)", f"{JOB}/{DECK}")
                time.sleep(4)
                ppt("activate")
                time.sleep(2)
                for st in STEPS:
                    if st[0] == "dump":
                        open(f"{OUT}/{st[1]}.ax.txt", "w").write(osa(DUMP, timeout=180))
                    elif st[0] == "press":
                        print("press", st[1], osa(PRESS, st[1], timeout=120)); time.sleep(1.5)
                    elif st[0] == "click":
                        powerpoint.post([os.environ["ANIM_INPUT"], "click", st[1], st[2]]); time.sleep(1.5)
                    elif st[0] == "rclick":
                        powerpoint.post([os.environ["ANIM_INPUT"], "rclick", st[1], st[2]]); time.sleep(1.5)
                    elif st[0] == "key":
                        powerpoint.post([os.environ["ANIM_INPUT"], "key", *st[1:]]); time.sleep(1)
                    elif st[0] == "shot":
                        shot(st[1])
                    elif st[0] == "wait":
                        time.sleep(st[1])
            finally:
                try: ppt("close presentation (item 1 of argv) saving no", DECK)
                except Exception as e: print("close", e)
                try: osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
                except Exception: pass

    powerpoint.undisturbed(reading)
