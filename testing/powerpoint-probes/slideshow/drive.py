"""Plays slides of a deck (testing/vrt/playback/make_deck.py --show, --triggers) as slide shows on
the main display, each through the script its plan gives, and keeps a picture at each `shot`, for
the playback VRT's slide-show references. It brings PowerPoint to the front, so it runs only under
the PowerPoint lock, which it takes for the whole burst (../lib/powerpoint.py; run.sh starts it
under the lock already), and it closes the deck, a repaired copy too, on every way out:

    python3 -I drive.py <deck.pptx> <plan.json> <out-dir>

Each slide whose plan holds a `script` is shown alone (the show's range set to it). A script is a
list of steps: `{"do": "right"}` and `{"do": "left"}` (the arrows), `{"do": "click", "shape": [x, y, w, h], "spid":
<p:cNvPr@id>}` (a press on the middle of that box, in slide points), `{"do": "down", "shape": [x, y, w, h]}` and `{"do": "up"}` (the button held down on the middle of
that box, and let up there), `{"do": "wait", "s": <seconds>}` and `{"do": "shot"}` (a picture). The positions are not written here: the playback VRT replays each
show's inputs through the show plan to the time of each picture.
Every click of a script is on one shape: a pointer move a program posts during the show is not
taken as the pointer coming over a shape, so the pointer goes there before the show starts and
stays. Keys and presses go through `click.swift`, which prints when it posted them, and pictures
through `grab.swift` (ScreenCaptureKit), which prints when the picture was asked for and when it
came back, all on CLOCK_UPTIME_RAW; a picture's times count from when it was asked for, and its
`window_ms` says how much later the moment it shows can be.

Each picture is a grab of the main display, taken from the display's colour space to sRGB through the
profile the capture carries, cut to the slide (the show letterboxes it in black) and written as
`show-<n>.png`, with the box of the show's control bar over the slide's lower left corner recorded
as the picture's `chrome` (the deck keeps that corner empty). `show.json` names each picture's slide
and the time of its capture, and each show's inputs with their times, all from the show's start. A dialog the run
did not cause stops it before any input, and so does a picture that does not show the slide.
"""

import hashlib
import io
import json
import os
import subprocess
import sys
import time

from PIL import Image, ImageCms

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

import powerpoint  # noqa: E402
KEYS = {"right": 124, "left": 123}
KEY_ESC = 53
# How long each input's effects take at most, with room for the show to draw its last frame.
SETTLE_S = 2.5
# The show draws its controls over the slide's lower left while the pointer moves and hides them
# once it rests this long.
REST_S = 4.0
SLIDE_PT = (960.0, 540.0)
# How far a captured background may be from the slide's own, in levels: the display profile's
# round trip to sRGB keeps a flat colour within one level.
BACKGROUND_TOLERANCE = 6
# The share of the slide's width and height, from its lower left corner, the show's control bar is
# looked for in, and how far its box is grown for the bar's soft edge, in pixels. PowerPoint 16.114
# draws the bar over the lower left corner of the slide for the whole show (480 x 56 of a
# 4096 x 2304 picture on this Mac).
CONTROL_REGION = (0.2, 0.06)
CONTROL_MARGIN = 4


class Stop(Exception):
    """A state the run must not carry on through (a dialog it did not cause, a lost show)."""


def osa(script, *args):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=60)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def ppt(body, *args):
    return osa(
        "on run argv\ntell application \"Microsoft PowerPoint\"\nwith timeout of 40 seconds\n"
        f"{body}\nend timeout\nend tell\nend run",
        *args,
    )


def dialogs(deck):
    """Titles of PowerPoint's dialog windows other than the deck's own (a PowerPoint started
    hidden lists each document window as a text-less AXDialog titled with the deck's name, with or
    without its extension)."""
    out = osa(
        'set r to ""\ntell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\ntry\nif subrole of w is \"AXDialog\" then set r to r & (name of w) & linefeed\n"
        "end try\nend repeat\nend tell\nreturn r"
    )
    return [n for n in out.splitlines() if n.strip() and not n.startswith(os.path.splitext(deck)[0])]


def open_deck(path, seconds=180):
    """Opens the deck and answers whether PowerPoint lists it before `seconds` have passed. A PowerPoint
    busy with other work leaves a request unanswered for a while and takes it up later, so the
    opening is not waited for, only its result."""
    ppt("ignoring application responses\nopen POSIX file (item 1 of argv)\nend ignoring", path)
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        try:
            if os.path.basename(path) in ppt("return name of every presentation as text"):
                return True
        except RuntimeError:
            continue
        time.sleep(1)
    return False


def end_show():
    """Ends the slide show that runs, if one does, without an event."""
    if int(ppt("return count of slide show windows")):
        ppt("exit slide show (slide show view of slide show window 1)")


def fill_display():
    """PowerPoint in front with its window over the whole main display, so a pointer moved before the
    show starts stands on PowerPoint wherever the slide will be."""
    ppt("activate")
    w, h = screen_points()
    osa(
        'tell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "set visible to true\nset frontmost to true\nset position of front window to {0, 0}\n"
        f"set size of front window to {{{w:.0f}, {h:.0f}}}\nend tell"
    )
    time.sleep(1)


def uptime():
    """Now, in seconds of CLOCK_UPTIME_RAW, the clock click.swift and grab.swift print."""
    return time.clock_gettime_ns(time.CLOCK_UPTIME_RAW) / 1e9


def posted(tool, *args):
    """Runs click.swift with `args` and returns when its first event was posted, in seconds of
    CLOCK_UPTIME_RAW."""
    return int(powerpoint.post([tool, *args], timeout=30).split()[0]) / 1e9


def grab(tool, path):
    """A picture of the main display through grab.swift into `path`; returns when it was asked for
    and when it came back, in seconds of CLOCK_UPTIME_RAW."""
    out = subprocess.run([tool, path], check=True, timeout=30, capture_output=True, text=True).stdout
    asked, came = out.split()[:2]
    return int(asked) / 1e9, int(came) / 1e9


def screen_points():
    """The main display's size in points."""
    out = osa(
        'use framework "AppKit"\nset f to current application\'s NSScreen\'s mainScreen()\'s frame()\n'
        "return ((item 1 of item 2 of f) as text) & \" \" & ((item 2 of item 2 of f) as text)"
    )
    w, h = out.split()
    return float(w), float(h)


def capture(path):
    subprocess.run(["screencapture", "-x", "-D", "1", path], check=True, timeout=30)


def in_srgb(img):
    """A capture's pixels in sRGB: a capture is in the display's colour space, tagged with its
    profile (a flat sRGB 3080D0 is captured as 477FC9 on this Mac's display and comes back within
    one level)."""
    rgb = img.convert("RGB")
    profile = img.info.get("icc_profile")
    if not profile:
        raise Stop("a capture without the display's colour profile")
    source = ImageCms.ImageCmsProfile(io.BytesIO(profile))
    return ImageCms.profileToProfile(
        rgb, source, ImageCms.createProfile("sRGB"), renderingIntent=1, outputMode="RGB"
    )


def shows_slide(picture, background):
    """Whether `picture` (sRGB, cut to the slide) shows a slide whose flat background is `background`
    (`RRGGBB`): its corner pixel within a few levels of it. A capture of anything else on the screen
    (a window in front of the show, a show on another display) fails here."""
    want = tuple(int(background[i:i + 2], 16) for i in (0, 2, 4))
    got = picture.convert("RGB").getpixel((8, 8))
    return all(abs(a - b) <= BACKGROUND_TOLERANCE for a, b in zip(got, want))


def control_bar(picture, background):
    """The box PowerPoint's show control bar takes in `picture` (sRGB, cut to the slide), as
    `[x0, y0, x1, y1]` with the ends exclusive: every pixel of the slide's lower left corner
    (CONTROL_REGION of its width and height) that is not the flat `background`, grown by
    CONTROL_MARGIN for its soft edge; `None` when the corner is flat. The deck leaves that corner
    empty, so whatever is drawn there is the show's own chrome."""
    want = tuple(int(background[i:i + 2], 16) for i in (0, 2, 4))
    rgb = picture.convert("RGB")
    w, h = rgb.size
    px = rgb.load()
    x_end = int(w * CONTROL_REGION[0])
    y_start = h - int(h * CONTROL_REGION[1])
    xs, ys = [], []
    for y in range(y_start, h):
        for x in range(x_end):
            if any(abs(a - b) > BACKGROUND_TOLERANCE for a, b in zip(px[x, y], want)):
                xs.append(x)
                ys.append(y)
    if not xs:
        return None
    return [
        max(min(xs) - CONTROL_MARGIN, 0),
        max(min(ys) - CONTROL_MARGIN, 0),
        min(max(xs) + 1 + CONTROL_MARGIN, w),
        min(max(ys) + 1 + CONTROL_MARGIN, h),
    ]


def slide_box(img):
    """The slide's pixel box in a capture of the show: everything not letterbox black."""
    rgb = img.convert("RGB")
    w, h = rgb.size
    px = rgb.load()
    rows = [y for y in range(h) if max(px[w // 2, y]) > 12]
    cols = [x for x in range(w) if max(px[x, h // 2]) > 12]
    if not rows or not cols:
        raise Stop("no slide on the main display")
    return (min(cols), min(rows), max(cols) + 1, max(rows) + 1)


def main():
    deck_path, plan_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
    plan = json.load(open(plan_path))
    os.makedirs(out, exist_ok=True)
    name = os.path.basename(deck_path)
    clicker = os.path.join(out, "click-tool")
    grabber = os.path.join(out, "grab-tool")
    powerpoint.tool(os.path.join(HERE, "click.swift"), clicker)
    subprocess.run(["swiftc", "-O", "-o", grabber, os.path.join(HERE, "grab.swift")], check=True)
    if dialogs(name):
        raise Stop(f"a dialog is up before the run: {dialogs(name)}")
    opened = False
    frames = []
    shows = []
    try:
        opened = True
        if not open_deck(deck_path):
            raise Stop("the deck did not open")
        time.sleep(2)
        if dialogs(name):
            raise Stop(f"the deck brought up a dialog: {dialogs(name)}")
        for number, planned in enumerate(plan["slides"], start=1):
            if "script" in planned:
                shows.append(play_script(name, number, planned, out, (clicker, grabber), frames))
    finally:
        try:
            end_show()
            time.sleep(1)
        except RuntimeError:
            pass
        if opened:
            try:
                ppt(
                    "if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no",
                    name,
                )
            except RuntimeError:
                pass
        try:
            osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
        except RuntimeError:
            pass
        for tool in (clicker, grabber):
            if os.path.exists(tool):
                os.remove(tool)
    deck_bytes = open(deck_path, "rb").read()
    build = subprocess.run(
        ["defaults", "read", "/Applications/Microsoft PowerPoint.app/Contents/Info", "CFBundleVersion"],
        capture_output=True,
        text=True,
    ).stdout.strip()
    record = {
        "deck": {"sha256": hashlib.sha256(deck_bytes).hexdigest()},
        "powerpoint": {"build": build},
        "capture": "grab.swift (ScreenCaptureKit) of the slide show, display profile to sRGB, cut to the slide",
        "plan": plan,
        "shows": shows,
        "frames": frames,
    }
    with open(os.path.join(out, "show.json"), "w") as f:
        json.dump(record, f, indent=1)
        f.write("\n")
    print(json.dumps({"frames": len(frames)}))


def play_script(name, number, planned, out, tools, frames):
    """Slide `number` played as a show of that slide alone through its script, the pictures added
    to `frames`; returns the inputs as delivered, each with its time from the show's start."""
    clicker, grabber = tools
    script = planned["script"]
    clicks = [step["shape"] for step in script if step["do"] in ("click", "down")]
    if any(c != clicks[0] for c in clicks):
        raise Stop(f"slide {number}: a script clicks one shape, the one the pointer rests on")
    # A pointer move a program posts during the show is not taken as the pointer coming over a
    # shape, so the pointer goes onto the clicked shape before the show starts and stays there.
    sw, sh = screen_points()
    fit = min(sw / SLIDE_PT[0], sh / SLIDE_PT[1])
    target = clicks[0] if clicks else [SLIDE_PT[0] - 40, 20, 0, 0]
    px = (sw - SLIDE_PT[0] * fit) / 2 + (target[0] + target[2] / 2) * fit
    py = (sh - SLIDE_PT[1] * fit) / 2 + (target[1] + target[3] / 2) * fit
    fill_display()
    powerpoint.post([clicker, "--move", px, py], timeout=30)
    settings = "slide show settings of presentation (item 1 of argv)"
    ppt(
        f"set range type of {settings} to slide show range\n"
        f"set starting slide of {settings} to {number}\n"
        f"set ending slide of {settings} to {number}",
        name,
    )
    ppt(f"activate\nrun slide show {settings}", name)
    start = uptime()
    inputs = [{"do": "start", "at": 0.0}]
    time.sleep(SETTLE_S + 1)
    raw = os.path.join(out, "capture.png")
    grab(grabber, raw)
    first = Image.open(raw)
    box = slide_box(first)
    starting = in_srgb(first).crop(box)
    os.remove(raw)
    background = planned["background"]
    if not shows_slide(starting, background):
        raise Stop(f"slide {number}: the slide show is not on the main display in front")
    time.sleep(REST_S)
    for step in script:
        if step["do"] == "wait":
            time.sleep(step["s"])
        elif step["do"] in KEYS:
            at = posted(clicker, "--key", str(KEYS[step["do"]]))
            inputs.append({"do": step["do"], "at": at - start})
        elif step["do"] == "click":
            at = posted(clicker, "--press", str(px), str(py))
            inputs.append({"do": "click", "spid": step["spid"], "at": at - start})
        elif step["do"] in ("down", "up"):
            at = posted(clicker, f"--{step['do']}", str(px), str(py))
            inputs.append({"do": step["do"], "at": at - start})
        elif step["do"] == "shot":
            asked, came = grab(grabber, raw)
            at = asked - start
            img = Image.open(raw)
            picture = in_srgb(img).crop(box)
            os.remove(raw)
            n = len(frames) + 1
            if not shows_slide(picture, background):
                raise Stop(f"picture {n} does not show slide {number} (the show is not in front)")
            file = f"show-{n}.png"
            picture.save(os.path.join(out, file))
            timed = inputs + [{"now": at}]
            # The picture is of some moment between asking for it and getting it back: its times
            # are the earliest, and `window_ms` how much later it can be.
            frame = {
                "file": file,
                "slide": number,
                "captured_at": round(at, 3),
                "window_ms": round((came - asked) * 1000),
            }
            bar = control_bar(picture, background)
            if bar is not None:
                frame["chrome"] = [bar]
            frames.append(frame)
        else:
            raise Stop(f"slide {number}: an unknown script step {step['do']}")
    posted(clicker, "--key", str(KEY_ESC))
    time.sleep(1.5)
    return {"slide": number, "inputs": [{k: (round(v, 3) if k == "at" else v) for k, v in i.items()} for i in inputs]}


if __name__ == "__main__":
    powerpoint.hold_lock()

    def reading():
        with powerpoint.Session() as session:
            session.watch(sys.argv[1])
            main()

    try:
        powerpoint.undisturbed(reading)
    except Stop as e:
        print(json.dumps({"stopped": str(e)}))
        sys.exit(1)
