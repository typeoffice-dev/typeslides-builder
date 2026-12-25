"""Reads the movie PowerPoint exported of the shear probe's deck: where the corners of what each slide
shows stand, in slide pixels, half way through the effect and after it (README.md).

Usage: python3 -I read.py <movie.mp4> [--every <slide>]
`--every` prints a slide's corners frame by frame, which its entrance is read by. Needs numpy, ffmpeg and
ffprobe.
"""

import subprocess
import sys

import numpy as np

WIDTH, HEIGHT = 1280, 720
SLIDES = 13
STAYS, WAITS, RUNS = 2.5, 0.5, 1.0


def frame_at(movie, seconds):
    """The movie's frame at `seconds`, in slide pixels."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-ss", f"{seconds:.3f}", "-i", movie, "-frames:v", "1", "-vf",
         f"scale={WIDTH}:{HEIGHT}:in_color_matrix=bt709:in_range=tv", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        capture_output=True, check=True,
    ).stdout
    return np.frombuffer(raw, np.uint8).reshape(HEIGHT, WIDTH, 3).astype(int) if raw else None


def corners(frame):
    """The left and right ends of the shape's first and last rows and the top and bottom ends of its
    first and last columns, two pixels inside its edges; none when the slide shows nothing."""
    shape = np.abs(frame - frame[2, 2]).max(axis=2) > 90
    rows, columns = np.flatnonzero(shape.any(axis=1)), np.flatnonzero(shape.any(axis=0))
    if len(rows) < 8 or len(columns) < 8:
        return None

    def ends(line):
        at = np.flatnonzero(line)
        return (int(at[0]), int(at[-1]) + 1) if len(at) else None

    return {
        "top": (int(rows[0]), ends(shape[rows[2]])), "bottom": (int(rows[-1]) + 1, ends(shape[rows[-3]])),
        "left": (int(columns[0]), ends(shape[:, columns[2]])), "right": (int(columns[-1]) + 1, ends(shape[:, columns[-3]])),
    }


def main(args):
    movie = args[0]
    if "--every" in args:
        slide = int(args[args.index("--every") + 1]) - 1
        for i in range(int(STAYS * 30)):
            at = slide * STAYS + i / 30
            frame = frame_at(movie, at)
            print(f"{i / 30 * 1000:6.0f} ms", corners(frame) if frame is not None else "no frame")
        return
    for slide in range(SLIDES):
        for name, at in (("half", WAITS + RUNS / 2), ("after", STAYS - 0.2)):
            frame = frame_at(movie, slide * STAYS + at)
            print(slide + 1, name, corners(frame) if frame is not None else "no frame")


if __name__ == "__main__":
    main(sys.argv[1:])
