"""Reads a movie PowerPoint exported of a deck of make_deck.py: for each frame of a transition, which
slide a pixel shows, which point of it, and how bright it is drawn (README.md).

Usage: python3 -I read.py <movie.mp4> <deck.json> <out-dir> [<transition>...] [--step <px>]
Writes `<out-dir>/<transition>.npz` for each transition asked for (every one without a name), read at
every `px`-th pixel (8 unless given) across and down:
- `ms`: the frames' times in the movie, the first and the last one still frames of the slides before
  and after the transition;
- `slide`: 0 where neither slide shows, 1 the outgoing slide, 2 the incoming one, 3 and 4 the flat
  background of the outgoing and the incoming slide of a `content` deck;
- `u`, `v`: the point of the slide, 0 to 1 across and down; `k`: its brightness, 1 as the slide has it;
- `rgb`: the pixels themselves.
Prints for each transition its frames' first and last time, and how much of the frame changed when.
Needs numpy, ffmpeg and ffprobe.
"""

import json
import os
import subprocess
import sys

import numpy as np

HEIGHT = 1080
# How far, in levels, a still frame's pixels lie from the picture on average.
STILL = 3.0
# A pixel whose greater of green and blue is under this shows neither slide.
SHOWN = 26


def width_of(movie):
    """The movie's width in pixels: 1920 of a deck of 16:9 slides, 1440 of one of 4:3."""
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", movie],
        check=True, capture_output=True, text=True,
    ).stdout.strip().strip(",").split(",")
    if int(out[1]) != HEIGHT:
        raise SystemExit(f"{movie}: {out[1]} rows, not {HEIGHT}")
    return int(out[0])


def frames(movie, width):
    """The movie's frames as `(ms, array)`. PowerPoint writes BT.709 colours of limited range."""
    times = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=pts_time", "-of", "csv=p=0", movie],
        check=True, capture_output=True, text=True,
    ).stdout.split()
    reader = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-i", movie, "-fps_mode", "passthrough", "-vf",
         "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        stdout=subprocess.PIPE,
    )
    size = width * HEIGHT * 3
    for time in times:
        data = reader.stdout.read(size)
        if len(data) < size:
            break
        yield float(time.strip(",")) * 1000, np.frombuffer(data, np.uint8).reshape(HEIGHT, width, 3)
    reader.stdout.close()
    reader.wait()


def pictures(step, width):
    """The coded pictures of the odd and the even slides at the pixels read."""
    x = (np.arange(step // 2, width, step) + 0.5) / width
    y = (np.arange(step // 2, HEIGHT, step) + 0.5) / HEIGHT
    u, v = np.meshgrid(204 * x, 204 * y)
    whole = np.full_like(u, 255)
    return np.dstack((u, whole, v)), np.dstack((u, v, whole))


def shown(pixels, odd):
    """What the pixels show in a transition from a slide of odd number (`odd`) or of even number:
    `(slide, u, v, k)`."""
    c = pixels.astype(np.float32)
    r, g, b = c[..., 0], c[..., 1], c[..., 2]
    most, least = np.maximum(g, b), np.minimum(g, b)
    first = (g > b) == odd
    slide = np.where(most < SHOWN, 0, np.where(first, 1, 2)).astype(np.uint8)
    # A flat background is red alone, darker on the slides of odd number.
    flat = (most < SHOWN) & (r > 40)
    dark = r < 0x80
    slide[flat] = np.where(dark[flat] == odd, 3, 4)
    whole = np.where(slide > 0, np.where(flat, r / np.where(dark, 0x60, 0xA0) * 255, most), 1)
    with np.errstate(divide="ignore", invalid="ignore"):
        u, v = r / (0.8 * most), least / (0.8 * most)
    outside = (slide == 0) | flat
    u[outside], v[outside] = np.nan, np.nan
    return slide, u.astype(np.float32), v.astype(np.float32), (whole / 255).astype(np.float32)


def transitions(movie, plan, step):
    """Each transition of the movie in turn: its entry and its frames `[(ms, pixels)]`, a still frame
    at either end."""
    width = width_of(movie)
    still = pictures(step, width)
    at = 0
    kept = None
    run = []
    for ms, frame in frames(movie, width):
        pixels = frame[step // 2::step, step // 2::step].copy()
        error = [abs(pixels.astype(np.float32) - picture).mean() for picture in still]
        own, other = at % 2, 1 - at % 2
        if error[own] < STILL and not run:
            kept = (ms, pixels)
            continue
        if kept is None:
            continue
        if not run:
            run = [kept]
        run.append((ms, pixels))
        if error[other] < STILL:
            at += 1
            if at >= len(plan):
                return
            yield plan[at], run
            kept, run = (ms, pixels), []


def main(args):
    step = 8
    if "--step" in args:
        at = args.index("--step")
        step = int(args[at + 1])
        del args[at:at + 2]
    movie, plan_path, out, *names = args
    with open(plan_path, encoding="utf-8") as f:
        plan = json.load(f)
    os.makedirs(out, exist_ok=True)
    for number, (entry, run) in enumerate(transitions(movie, plan, step)):
        name = entry["name"]
        ms = np.array([t for t, _ in run])
        rgb = np.stack([pixels for _, pixels in run])
        first, last = rgb[0].astype(np.int16), rgb[-1].astype(np.int16)
        moved = (abs(rgb.astype(np.int16) - first).max(axis=3) > 24).mean(axis=(1, 2))
        settled = (abs(rgb.astype(np.int16) - last).max(axis=3) > 24).mean(axis=(1, 2))
        half = np.searchsorted(moved, 0.5)
        print(
            f"{name}: {ms[0]:.0f}..{ms[-1]:.0f} ms, {len(ms)} frames, changed from {ms[np.argmax(moved > 0.002)]:.0f}, "
            f"half at {ms[min(half, len(ms) - 1)]:.0f}, settled by {ms[len(ms) - 1 - np.argmax(settled[::-1] > 0.002)]:.0f}"
        )
        if names and name not in names:
            continue
        slide, u, v, k = shown(rgb, number % 2 == 0)
        np.savez_compressed(os.path.join(out, f"{name}.npz"), ms=ms, slide=slide, u=u, v=v, k=k, rgb=rgb)


if __name__ == "__main__":
    main(sys.argv[1:])
