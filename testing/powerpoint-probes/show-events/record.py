"""Records a slide show over the show-events deck (README.md) in PowerPoint's recording view:
camera off and microphone muted (checked again right before recording starts; the run stops
otherwise), two clicks with known gaps, one trigger click, one play and one pause of the sound, a
move to slide 2 and its click, then 「쇼 마침」, a saved copy and the deck closed. It takes the
PowerPoint lock for the whole burst (../lib/powerpoint.py), brings PowerPoint to the front, takes
no screen capture, and stops with Escape when input it did not make arrives (HID idle under 5 s
that its own last input does not explain). Accessibility is not read while recording: PowerPoint
16.114 answered no dump of the recording view within 60 s then.

    python3 -I record.py <deck.pptx> <out-dir>

Writes <out-dir>/record.json (the inputs with their times after 「녹음 시작」, taken when each
osascript returned) and <out-dir>/saved.pptx. A saved copy holds no recording of a person when
the microphone and camera are off; delete it once its readings are written down."""
import json
import os
import shutil
import subprocess
import sys
import time

PROBES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, os.path.join(PROBES, "lib"))
import powerpoint  # noqa: E402

SLIDE_PT = (960.0, 540.0)
TRIGGER = (80, 360, 200, 80)
SOUND = (720, 360, 80, 80)

HELPS = r'''
on run argv
  set out to ""
  tell application "System Events" to tell process "Microsoft PowerPoint"
    repeat with w in windows
      try
        if (subrole of w as text) is "AXUnknown" then
          repeat with g in UI elements of w
            repeat with e in UI elements of g
              set h to ""
              try
                set h to "" & (help of e)
              end try
              set pp to position of e
              set ss to size of e
              set out to out & (role of e) & tab & h & tab & (item 1 of pp) & tab & (item 2 of pp) & tab & (item 1 of ss) & tab & (item 2 of ss) & linefeed
            end repeat
          end repeat
        end if
      end try
    end repeat
  end tell
  return out
end run
'''

PRESS = r'''
on run argv
  set want to item 1 of argv
  tell application "System Events" to tell process "Microsoft PowerPoint"
    repeat with w in windows
      try
        if (subrole of w as text) is "AXUnknown" then
          repeat with g in UI elements of w
            repeat with e in buttons of g
              try
                if (help of e as text) is want then
                  perform action "AXPress" of e
                  return "pressed"
                end if
              end try
            end repeat
          end repeat
        end if
      end try
    end repeat
  end tell
  return "none"
end run
'''


def idle_s():
    out = subprocess.run(["ioreg", "-c", "IOHIDSystem"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        if "HIDIdleTime" in line:
            return int(line.split()[-1]) / 1e9
    return 0.0


def osa(script, *args, timeout=180):
    try:
        r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        raise Away(f"osascript did not answer within {timeout} s") from None
    return (r.stdout + r.stderr).strip()


class Away(Exception):
    pass


def main(deck, out):
    log = {"events": []}
    cam = subprocess.run(["defaults", "read", "com.microsoft.Powerpoint", "RecordSlideShowVideoDeviceActive"],
                         capture_output=True, text=True).stdout.strip()
    if cam != "0":
        print("CAMERA SETTING NOT OFF", cam)
        return 6
    os.makedirs(out, exist_ok=True)
    clicker = os.path.join(out, "click-tool")
    subprocess.run(["swiftc", "-O", "-o", clicker, os.path.join(PROBES, "slideshow", "click.swift")], check=True)
    job = os.path.expanduser(f"~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/show-events-{os.getpid()}")
    os.makedirs(job, exist_ok=True)
    name = f"rec-{os.getpid()}.pptx"
    path = os.path.join(job, name)
    saved = os.path.join(job, f"saved-{os.getpid()}.pptx")
    shutil.copy(deck, path)
    mine = [time.monotonic()]

    def guard():
        since = time.monotonic() - mine[0]
        i = idle_s()
        if i < 5 and i < since - 1.5:
            raise Away(f"idle {i:.1f} s, {since:.1f} s after the last input of the run")

    def helps():
        rows = []
        for line in osa(HELPS).splitlines():
            f = line.split("\t")
            if len(f) == 6:
                rows.append((f[0], f[1], *map(float, f[2:])))
        return rows

    def press(h):
        guard()
        r = osa(PRESS, h)
        mine[0] = time.monotonic()
        return r

    t0 = None

    def note(what):
        log["events"].append({"what": what, "t": round(time.monotonic() - t0, 3) if t0 else None})

    with powerpoint.Session() as s:
        s.watch(name)
        s.watch(os.path.basename(saved))
        s.refuse_if_blocked(name)
        powerpoint.launch()
        s.osascript('on run argv\ntell application "Microsoft PowerPoint" to open POSIX file (item 1 of argv)\nend run', path)
        for _ in range(60):
            if name in (powerpoint.presentations() or []):
                break
            time.sleep(1)
        time.sleep(2)
        if powerpoint.dialog([name]):
            powerpoint.escape()
            print("DIALOG after open")
            return 1
        try:
            guard()
            osa('tell application "Microsoft PowerPoint" to activate')
            time.sleep(2)
            osa('tell application "System Events" to tell process "Microsoft PowerPoint" to click menu item "슬라이드 쇼 녹화" of menu 1 of menu bar item "슬라이드 쇼" of menu bar 1')
            mine[0] = time.monotonic()
            for _ in range(20):
                rows = helps()
                if any(r[1] == "녹음 시작" for r in rows):
                    break
                time.sleep(1)
            else:
                raise Away("no recording view")
            hs = {r[1] for r in rows}
            log["before"] = sorted(hs)
            if "카메라 끄기" in hs:
                press("카메라 끄기")
                time.sleep(2)
                hs = {r[1] for r in helps()}
            if "카메라 켜기" not in hs:
                raise Away(f"camera state unknown: {sorted(hs)}")
            if "마이크 끄기" in hs:
                press("마이크 끄기")
                time.sleep(2)
                hs = {r[1] for r in helps()}
            log["camera_off"] = "카메라 켜기" in hs
            log["mic_muted"] = "마이크 켜기" in hs
            image = max((r for r in helps() if r[0] == "AXImage"), key=lambda r: r[4] * r[5])
            x0, y0, w, h = image[2:]
            log["slide_image"] = [x0, y0, w, h]

            def at(box):
                return (x0 + (box[0] + box[2] / 2) * w / SLIDE_PT[0], y0 + (box[1] + box[3] / 2) * h / SLIDE_PT[1])

            tx, ty = at(TRIGGER)
            sx, sy = at(SOUND)
            guard()
            subprocess.run([clicker, "--move", str(tx), str(ty)], check=True, timeout=30)
            mine[0] = time.monotonic()
            hs = {r[1] for r in helps()}
            cam = subprocess.run(["defaults", "read", "com.microsoft.Powerpoint", "RecordSlideShowVideoDeviceActive"],
                                 capture_output=True, text=True).stdout.strip()
            if "카메라 켜기" not in hs or cam != "0" or "마이크 켜기" not in hs:
                raise Away(f"camera or microphone not off before recording: {cam} {sorted(hs)}")
            t0 = time.monotonic()
            note("record pressed " + press("녹음 시작"))
            time.sleep(4.0)

            def key_right(label):
                guard()
                osa('tell application "System Events" to key code 124')
                mine[0] = time.monotonic()
                note(label)

            def click_at(x, y, label):
                guard()
                subprocess.run([clicker, "--move", str(x), str(y)], check=True, timeout=30)
                mine[0] = time.monotonic()
                subprocess.run([clicker, "--press", str(x), str(y)], check=True, timeout=30)
                mine[0] = time.monotonic()
                note(label)

            def until(t):
                while time.monotonic() - t0 < t:
                    time.sleep(0.05)

            until(6.0)
            key_right("right 1 (first box)")
            until(9.0)
            key_right("right 2 (second box)")
            click_at(tx, ty, "trigger click")
            # The pointer moves for 4.5 s before each press, so the sound's clicks are spaced by it.
            click_at(sx, sy, "sound click 1 (play)")
            time.sleep(1.5)
            subprocess.run([clicker, "--press", str(sx), str(sy)], check=True, timeout=30)
            mine[0] = time.monotonic()
            note("sound click 2 (pause)")
            time.sleep(2.0)
            key_right("right 3 (slide 2)")
            time.sleep(3.0)
            key_right("right 4 (slide 2 box)")
            time.sleep(3.0)
            note("end show " + press("쇼 마침"))
            time.sleep(3.0)
        except (Away, subprocess.CalledProcessError) as e:
            log["stopped"] = str(e)
            powerpoint.escape()
            time.sleep(2)
            print("STOPPED:", e)
        finally:
            decline = osa('tell application "System Events" to tell process "Microsoft PowerPoint"\nrepeat with w in windows\nrepeat with b in (buttons of w)\ntry\nif (name of b as text) is in {"아니요", "사용 안 함"} then\nperform action "AXPress" of b\nreturn "declined " & (name of b)\nend if\nend try\nend repeat\nend repeat\nend tell\nreturn ""')
            if decline:
                log["security_prompt"] = decline
            log["after"] = osa('tell application "System Events" to tell process "Microsoft PowerPoint" to get name of every window')
            log["dialog"] = powerpoint.dialog([name])
        if "stopped" not in log and not log["dialog"]:
            r = s.run(["osascript", "-e", 'on run argv\ntell application "Microsoft PowerPoint"\nwith timeout of 100 seconds\nsave presentation (item 1 of argv) in POSIX file (item 2 of argv) as save as Open XML presentation\nend timeout\nend tell\nend run', name, saved], output=saved)
            log["save"] = (r.returncode, r.stdout.strip(), r.stderr.strip())
            time.sleep(3)
            if os.path.exists(saved):
                shutil.copy(saved, os.path.join(out, "saved.pptx"))
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
    os.remove(clicker)
    with open(os.path.join(out, "record.json"), "w") as f:
        json.dump(log, f, indent=1, ensure_ascii=False)
    shutil.rmtree(job, ignore_errors=True)
    print(json.dumps(log, ensure_ascii=False)[:3000])
    return 0


if __name__ == "__main__":
    powerpoint.hold_lock()
    sys.exit(main(sys.argv[1], sys.argv[2]))
