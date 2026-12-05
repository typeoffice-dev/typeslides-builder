"""The ink keep probe's show (README.md): draws two pen strokes in a PowerPoint slide show (and,
with `highlighter`, a highlighter stroke over the title chosen from the show's menu), ends the
show, answers the keep prompt, saves the deck under a new name, reopens it and saves it as PDF.
It brings PowerPoint to the front for the burst, so it runs under the PowerPoint lock, which it
takes for the whole burst, and closes its decks on every way out.

    python3 -I drive.py <job-dir> <deck-name> <out-dir> <keep|discard> [highlighter]

The menu and prompt places are this Mac's (a 2048 by 1280 point display): `HL_AT` names the
highlighter's row as `x,y`.
"""
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint  # noqa: E402

# The input tool, compiled from input.swift into the job folder by run.sh.
INP = os.environ.get("INK_KEEP_INPUT", "")
LOG = []


def log(*a):
    line = " ".join(str(x) for x in a)
    LOG.append(line)
    print(line, flush=True)


def osa(script, *args, timeout=60):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body, *args):
    return osa(
        "on run argv\ntell application \"Microsoft PowerPoint\"\nwith timeout of 40 seconds\n"
        f"{body}\nend timeout\nend tell\nend run",
        *args,
    )


AXDUMP = r'''
set r to ""
tell application "System Events" to tell process "Microsoft PowerPoint"
  repeat with w in windows
    try
      set r to r & "W[" & (subrole of w as text) & "] " & (name of w as text) & linefeed
      repeat with e in (entire contents of w)
        try
          set c to class of e as text
          if c is "button" or c is "static text" or c is "radio button" or c is "checkbox" then
            set nm to ""
            try
              set nm to name of e as text
            end try
            set v to ""
            try
              set v to value of e as text
            end try
            set r to r & "  " & c & " | " & nm & " | " & v & linefeed
          end if
        end try
      end repeat
    end try
  end repeat
end tell
return r
'''


def axdump(tag, out):
    try:
        text = osa(AXDUMP, timeout=90)
    except (RuntimeError, subprocess.TimeoutExpired) as e:
        text = f"ERR {e}"
    with open(os.path.join(out, f"{tag}.ax.txt"), "w") as f:
        f.write(text)
    return text


def shot(tag, out):
    subprocess.run(["screencapture", "-x", "-D", "1", os.path.join(out, f"{tag}.png")], timeout=30)


def inp(*args):
    r = subprocess.run([INP, *[str(a) for a in args]], capture_output=True, text=True, timeout=60)
    if r.returncode != 0:
        raise RuntimeError(f"inp {args}: {r.stderr.strip()}")


def press_button(label):
    found = osa(
        'on run argv\nset lab to item 1 of argv\n'
        'tell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\n"
        "repeat with e in (entire contents of w)\n"
        "try\n"
        'if (class of e as text) is "button" and (name of e as text) is lab then\n'
        "perform action \"AXPress\" of e\nreturn \"pressed\"\nend if\n"
        "end try\nend repeat\nend repeat\nend tell\nreturn \"none\"\nend run",
        label,
        timeout=90,
    )
    return found


def screen_points():
    out = osa(
        'use framework "AppKit"\nset f to current application\'s NSScreen\'s mainScreen()\'s frame()\n'
        "return ((item 1 of item 2 of f) as text) & \" \" & ((item 2 of item 2 of f) as text)"
    )
    w, h = out.split()
    return float(w), float(h)


def wait_written(path, limit=120):
    last = -1
    for _ in range(limit):
        size = os.path.getsize(path) if os.path.exists(path) else -1
        if size > 0 and size == last:
            return True
        last = size
        time.sleep(1)
    return False


def open_deck(path, name):
    for attempt in range(4):
        try:
            ppt("open POSIX file (item 1 of argv)", path)
        except RuntimeError as err:
            log("open error", attempt, err)
        for _ in range(15):
            if name in ppt("return name of every presentation as text"):
                return
            time.sleep(1)
    raise SystemExit(f"{name} did not open")


def main():
    job, deck, out, answer = sys.argv[1:5]
    highlighter = len(sys.argv) > 5 and sys.argv[5] == "highlighter"
    os.makedirs(out, exist_ok=True)
    deck_path = os.path.join(job, deck)
    saved_name = os.path.splitext(deck)[0] + "-saved.pptx"
    saved_path = os.path.join(job, saved_name)
    sw, sh = screen_points()
    fit = min(sw / 960.0, sh / 540.0)
    ox, oy = (sw - 960 * fit) / 2, (sh - 540 * fit) / 2

    def pt(x, y):
        return (ox + x * fit, oy + y * fit)

    log("screen", sw, sh, "fit", fit, "origin", ox, oy)
    open_deck(deck_path, deck)
    time.sleep(2)
    settings = "slide show settings of presentation (item 1 of argv)"
    ppt(f"activate\nrun slide show {settings}", deck)
    time.sleep(4)
    shot("show-start", out)
    inp("key", 35, "cmd")  # Cmd-P: pen
    time.sleep(1)
    # Stroke 1: a zigzag from (200,200) through (300,300) to (400,200), in slide points.
    a, b, c = pt(200, 200), pt(300, 300), pt(400, 200)
    inp("poly", a[0], a[1], b[0], b[1], c[0], c[1])
    time.sleep(0.8)
    # Stroke 2: a horizontal line from (500,250) to (800,250).
    d, e = pt(500, 250), pt(800, 250)
    inp("poly", d[0], d[1], e[0], e[1])
    time.sleep(0.8)
    log("strokes drawn", a, b, c, d, e)
    if highlighter:
        # The show's context menu: pointer options, highlighter.
        m = pt(480, 450)
        inp("rclick", m[0], m[1])
        time.sleep(1.5)
        shot("context-menu", out)
        inp("move", 1070, 1103)  # 포인터 옵션
        time.sleep(1.5)
        shot("submenu", out)
        hl = os.environ.get("HL_AT")
        if hl:
            x, y = hl.split(",")
            inp("move", x, 1103)
            time.sleep(0.6)
            inp("click", x, y)
            time.sleep(1)
            f, g = pt(150, 120), pt(560, 120)  # over the title text
            inp("poly", f[0], f[1], g[0], g[1])
            time.sleep(0.8)
        else:
            inp("key", 53)
            time.sleep(0.5)
            inp("key", 53)
            time.sleep(1)
    shot("after-strokes", out)
    inp("key", 53)  # Escape: the pen goes off
    time.sleep(1.2)
    inp("key", 53)  # Escape: the show ends
    time.sleep(2.5)
    shot("prompt", out)
    text = axdump("prompt", out)
    log("prompt dump lines", len(text.splitlines()))
    if "슬라이드 쇼" not in text:
        raise SystemExit("no slide show window at the prompt")
    # The prompt's buttons are 아니요(D) and 예(K); accessibility lists none, so the access key.
    # Measured place of the prompt's buttons on this display, in points: 예(K) and 아니요(D).
    inp("click", *((1083, 421) if answer == "keep" else (965, 421)))
    for _ in range(20):
        time.sleep(1)
        if "슬라이드 쇼" not in axdump("after-prompt", out):
            break
    else:
        raise SystemExit("the show did not end after the prompt")
    log("answered", answer)
    shot("after-prompt", out)
    axdump("after-prompt", out)
    ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv))", deck, saved_path)
    log("saved", wait_written(saved_path))
    ppt("close presentation (item 1 of argv) saving no", saved_name)
    time.sleep(3)
    # Reopen the saved deck: a repair prompt shows as a dialog.
    open_deck(saved_path, saved_name)
    time.sleep(4)
    shot("reopen", out)
    text = axdump("reopen", out)
    log("reopen windows", [l for l in text.splitlines() if l.startswith("W[")])
    log("screen-windows", powerpoint.screen_windows())
    names = ppt("return name of every presentation as text")
    log("presentations", names)
    pdf = os.path.join(job, os.path.splitext(deck)[0] + "-saved.pdf")
    if saved_name in names:
        try:
            ppt("save presentation (item 1 of argv) in (POSIX file (item 2 of argv)) as save as PDF", saved_name, pdf)
            log("pdf", wait_written(pdf))
        except RuntimeError as err:
            log("pdf failed", err)
        ppt("close presentation (item 1 of argv) saving no", saved_name)
    for name in (saved_name, os.path.basename(pdf)):
        src = os.path.join(job, name)
        if os.path.exists(src):
            subprocess.run(["cp", src, os.path.join(out, name)], check=True)


if __name__ == "__main__":
    powerpoint.hold_lock()
    out_dir = sys.argv[3]
    try:
        with powerpoint.Session() as session:
            session.watch(sys.argv[2])
            session.watch(os.path.splitext(sys.argv[2])[0] + "-saved.pptx")
            main()
    finally:
        try:
            osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        except RuntimeError:
            pass
        with open(os.path.join(out_dir, "log.json"), "w") as f:
            json.dump(LOG, f, indent=1, ensure_ascii=False)
