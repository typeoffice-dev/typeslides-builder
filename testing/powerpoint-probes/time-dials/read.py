"""Reads the dials of a movie PowerPoint exported of a deck of dials.py: the angle and the opacity of
each dial, the colour of each sampled point and, of what each marked area shows beside the clock, the
middle and the amount over the slide's time, told by the slide's clock.

A slide's frames are those whose lower right corner has its background's colour. Its time runs from
the clock dial, which turns steadily from CLOCK_AT ms: a line is fitted through the clock's angles
over the movie's own times. A dial's course is printed as the straight runs it holds,

    A  0..3500 ms: 5.0 -> 180.2 deg (50.1 deg/s); 3500..7000 ms: 180.2 deg

its opacity beside them where it is not whole.

Usage: python3 -I read.py <movie.mp4> <deck.json> [<slide name> ...] [--rows]
`--rows` prints each frame's values instead. Needs numpy, ffmpeg and ffprobe.
"""

import json
import math
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import BAR, CELL, CELLS, CLOCK, CLOCK_AT, CLOCK_MS, CLOCK_TURN  # noqa: E402

WIDTH, HEIGHT = 960, 540
# How far, in levels, a frame's corner may be from its slide's background.
SAME_SLIDE = 7
# A run of frames is straight while each lies this near its line, in degrees or hundredths.
STRAIGHT = 0.9


def frames(movie):
    """The movie's frames as `(ms, array)`, scaled to a pixel a point. PowerPoint writes BT.709 colours
    of limited range."""
    times = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=pts_time", "-of", "csv=p=0", movie],
        check=True, capture_output=True, text=True,
    ).stdout.split()
    reader = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-i", movie, "-fps_mode", "passthrough", "-vf",
         f"scale={WIDTH}:{HEIGHT}:flags=area:in_color_matrix=bt709:in_range=tv", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        stdout=subprocess.PIPE,
    )
    size = WIDTH * HEIGHT * 3
    for time in times:
        data = reader.stdout.read(size)
        if len(data) < size:
            break
        yield float(time.strip(",")) * 1000, np.frombuffer(data, np.uint8).reshape(HEIGHT, WIDTH, 3)
    reader.stdout.close()
    reader.wait()


def rgb(text):
    return np.array([int(text[i:i + 2], 16) for i in (0, 2, 4)], float)


def dial_at(frame, spid, back):
    """The `(angle, opacity)` of the dial `spid`: where its white half stands from its black one, and
    how far its bar is from the background, whole being 1."""
    x, y = CELLS[spid]
    cell = frame[y:y + CELL[1], x:x + CELL[0]].astype(float)
    # Green is the background's middle channel: white is above it and black below.
    level = cell[:, :, 1] - back[1]
    light = np.clip(level / (255 - back[1]), 0, 1)
    dark = np.clip(-level / back[1], 0, 1)
    light[light < 0.06] = 0
    dark[dark < 0.06] = 0
    whole = BAR[0] * BAR[1] / 2
    opacity = (light.sum() + dark.sum()) / (2 * whole)
    if light.sum() < 0.02 * whole or dark.sum() < 0.02 * whole:
        return math.nan, opacity
    rows, cols = np.mgrid[0:cell.shape[0], 0:cell.shape[1]]
    dx = (light * cols).sum() / light.sum() - (dark * cols).sum() / dark.sum()
    dy = (light * rows).sum() / light.sum() - (dark * rows).sum() / dark.sum()
    return math.degrees(math.atan2(dy, dx)) % 360, opacity


def sample(frame, place):
    if len(place) == 2:
        x, y = place
        place = (x - 1, y - 1, 3, 3)
    x, y, w, h = (round(v) for v in place)
    return frame[y:y + h, x:x + w].reshape(-1, 3).mean(axis=0)


def middle(frame, place, back):
    """The middle, across and down, of what the area `place` shows over the background, in points of
    the slide, and how much it shows, a white point being 1; not a number for an area that shows
    nothing. The clock's cell is left out."""
    x, y, w, h = (round(v) for v in place)
    shown = abs(frame[y:y + h, x:x + w].astype(float) - back).max(axis=2)
    shown[shown < 24] = 0
    rows, cols = np.mgrid[y:y + h, x:x + w]
    left, top = CELLS[CLOCK]
    shown[(cols >= left) & (cols < left + CELL[0]) & (rows >= top) & (rows < top + CELL[1])] = 0
    amount = shown.sum()
    if amount < 24 * 20:
        return math.nan, math.nan, 0.0
    return (shown * cols).sum() / amount, (shown * rows).sum() / amount, amount / (255 - back.min())


def slides(movie, plan):
    """Each slide's frames read: name to `(times, {dial: (angles, opacities)}, {sample: colours},
    {mark: middles})`, the times of the movie."""
    backs = [rgb(entry["background"]) for entry in plan]
    read = {}
    at = 0
    for ms, frame in frames(movie):
        corner = frame[-12:-4, -12:-4].reshape(-1, 3).mean(axis=0)
        near = [abs(corner - back).max() for back in backs]
        # The movie shows the slides in order: the frame's slide is this one or a later one.
        later = [i for i in range(at, len(plan)) if near[i] <= SAME_SLIDE]
        if not later:
            continue
        at = later[0]
        entry = plan[at]
        times, dials, colours, middles = read.setdefault(entry["name"], ([], {}, {}, {}))
        times.append(ms)
        for spid in (*entry["dials"], CLOCK) if entry["name"] != "end" else ():
            dials.setdefault(spid, []).append(dial_at(frame, spid, backs[at]))
        for name, place in entry["samples"].items():
            colours.setdefault(name, []).append(sample(frame, place))
        for name, place in entry.get("marks", {}).items():
            middles.setdefault(name, []).append(middle(frame, place, backs[at]))
    return read


def slide_time(times, clock):
    """The movie's times as ms into the slide, by its clock; `None` when the clock does not turn."""
    times = np.array(times)
    angles = np.array([a for a, _ in clock])
    turning = (angles > 5) & (angles < CLOCK_TURN - 5)
    if turning.sum() < 10:
        return None
    # The clock's own time against the movie's: the rate is the movie's, the offset the median's.
    offset = np.median(angles[turning] / CLOCK_TURN * CLOCK_MS + CLOCK_AT - times[turning])
    return times + offset


def unwrapped(angles):
    """Angles carried past a whole turn only where a frame's step says so."""
    out = np.array(angles, float)
    out[out > 345] -= 360
    return out


def runs(times, values):
    """The straight runs of `values`: `(first, last, fit)` indexes with the line's coefficients."""
    out = []
    first = 0
    n = len(values)
    while first < n:
        if math.isnan(values[first]):
            last = first
            while last + 1 < n and math.isnan(values[last + 1]):
                last += 1
            out.append((first, last, None))
            first = last + 1
            continue
        last = min(first + 2, n - 1)
        fit = None
        while True:
            span = slice(first, last + 1)
            if np.isnan(values[span]).any():
                last -= 1
                break
            line = np.polyfit(times[span], values[span], 1) if last > first else np.array([0.0, values[first]])
            if abs(np.polyval(line, times[span]) - values[span]).max() > STRAIGHT and last > first + 1:
                last -= 1
                break
            fit = line
            if last == n - 1:
                break
            last += 1
        last = max(last, first)
        if fit is None:
            fit = np.array([0.0, values[first]])
        out.append((first, last, fit))
        first = last + 1
    return out


def course(times, values, unit):
    """The runs of `values` as text, short ones between two others left as they are."""
    parts = []
    for first, last, fit in runs(times, values):
        span = f"{times[first]:.0f}..{times[last]:.0f}"
        if fit is None:
            parts.append(f"{span}: gone")
        elif abs(fit[0]) * 1000 < 1.5:
            parts.append(f"{span}: {np.mean(values[first:last + 1]):.1f}{unit}")
        else:
            parts.append(f"{span}: {values[first]:.1f}->{values[last]:.1f}{unit} ({fit[0] * 1000:.1f}/s)")
    return "; ".join(parts)


def report(entry, read, rows):
    times, dials, colours, middles = read
    timed = slide_time(times, dials[CLOCK])
    if timed is None:
        print(f"== {entry['name']}: the clock does not turn ({len(times)} frames), times from its first frame")
        timed = np.array(times) - times[0]
    else:
        print(f"== {entry['name']}: {len(times)} frames, {timed[0]:.0f}..{timed[-1]:.0f} ms")
    names = {2: "A", 3: "B", 4: "C", 5: "D", 6: "E", 7: "F", 8: "G"}
    angles = {spid: unwrapped([a for a, _ in values]) for spid, values in dials.items()}
    # The clock, always whole, is the measure of the others' opacity.
    whole = np.median([o for _, o in dials[CLOCK]])
    opacities = {spid: np.array([o for _, o in values]) / whole for spid, values in dials.items()}
    if rows:
        shown = [spid for spid in dials if spid != CLOCK]
        for i, t in enumerate(timed):
            line = "  ".join(f"{names[s]} {angles[s][i]:7.2f} {opacities[s][i]:4.2f}" for s in shown)
            more = "  ".join(f"{name} {'/'.join(f'{c:.0f}' for c in values[i])}" for name, values in colours.items())
            more += "  ".join(f"{name} {values[i][0]:.1f},{values[i][1]:.1f}" for name, values in middles.items())
            print(f"{t:7.0f}  {line}  {more}")
        return
    for spid in dials:
        if spid == CLOCK:
            continue
        print(f"  {names[spid]}  {course(timed, angles[spid], '')}")
        if opacities[spid].min() < 0.93 or opacities[spid].max() > 1.07:
            print(f"     opacity {course(timed, 100 * opacities[spid], '%')}")
    for name, values in colours.items():
        values = np.array(values)
        print(f"  {name}")
        for channel, letter in enumerate("rgb"):
            print(f"     {letter} {course(timed, values[:, channel], '')}")
    for name, values in middles.items():
        values = np.array(values)
        for axis, letter in enumerate("xy"):
            if np.nanmax(values[:, axis]) - np.nanmin(values[:, axis]) > 1:
                print(f"  {name} {letter}  {course(timed, values[:, axis], '')}")
        share = 100 * values[:, 2] / values[0, 2] if values[0, 2] else values[:, 2]
        if share.max() - share.min() > 5:
            print(f"  {name} shown  {course(timed, share, '%')}")


def main(args):
    rows = "--rows" in args
    args = [a for a in args if a != "--rows"]
    movie, plan_path, *only = args
    with open(plan_path, encoding="utf-8") as f:
        plan = json.load(f)
    read = slides(movie, plan)
    for entry in plan:
        if entry["name"] == "end" or (only and entry["name"] not in only):
            continue
        if entry["name"] not in read:
            print(f"== {entry['name']}: no frame")
            continue
        report(entry, read[entry["name"]], rows)


if __name__ == "__main__":
    main(sys.argv[1:])
