"""Reads a movie of `gif.pptx` (make_decks.py) that PowerPoint saved: for each GIF, the colour at its
box's middle in every frame (`R` red, `G` green, `-` neither) and the runs of one colour. A movie
samples about 30 frames a second, so a delay shorter than two frames aliases: each GIF's delay is
the one (10 to 200 ms, with its phase) whose red and green, sampled at the frames' own
timestamps, matches the most frames. For each loop-count GIF, the colour changes it makes and
the time of the last one, from the slide's first frame.

Usage: python3 -I read_gif_movie.py <movie> <media.json>
"""

import json
import subprocess
import sys

SLIDE_PT = (960.0, 540.0)


def probe(movie):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,avg_frame_rate",
         "-of", "json", movie],
        check=True, capture_output=True, text=True,
    ).stdout
    s = json.loads(out)["streams"][0]
    num, den = s["avg_frame_rate"].split("/")
    return s["width"], s["height"], float(num) / float(den)


def timestamps(movie):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=best_effort_timestamp_time",
         "-of", "csv=p=0", movie],
        check=True, capture_output=True, text=True,
    ).stdout
    return [float(line.strip().rstrip(",")) * 1000.0 for line in out.splitlines() if line.strip()]


def fit(seq, times):
    """The delays (ms) whose alternation, at its best phase, matches the most coloured frames:
    `[(matched share, delay, phase)]`, best first."""
    shown = [(t, c) for t, c in zip(times, seq) if c != "-"]
    if not shown:
        return []
    start = shown[0][0]
    out = []
    for delay in range(10, 201, 10):
        best = (0.0, 0)
        for phase in range(delay):
            hits = sum(1 for t, c in shown if "RG"[int((t - start + phase) // delay) % 2] == c)
            best = max(best, (hits / len(shown), phase))
        out.append((round(best[0], 3), delay, best[1]))
    return sorted(out, reverse=True)[:3]


def colour(rgb):
    r, g, b = rgb
    if r > 180 and g < 90 and b < 90:
        return "R"
    if g > 100 and r < 90 and b < 90:
        return "G"
    return "-"


def main():
    movie, cases = sys.argv[1], json.load(open(sys.argv[2]))
    w, h, fps = probe(movie)
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", movie, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        check=True, capture_output=True,
    ).stdout
    times = timestamps(movie)
    size = w * h * 3
    frames = [raw[i:i + size] for i in range(0, len(raw) - size + 1, size)]
    report = {"movie": {"width": w, "height": h, "fps": round(fps, 2), "frames": len(frames)}, "gifs": []}
    for case in cases["gifs"]:
        x, y, bw, bh = case["box"]
        px = int((x + bw / 2) / SLIDE_PT[0] * w)
        py = int((y + bh / 2) / SLIDE_PT[1] * h)
        at = (py * w + px) * 3
        seq = "".join(colour(tuple(f[at:at + 3])) for f in frames)
        runs = []
        for c in seq:
            if c == "-":
                continue
            if runs and runs[-1][0] == c:
                runs[-1][1] += 1
            else:
                runs.append([c, 1])
        report["gifs"].append({
            "delay_cs": case["delay_cs"],
            "changes": len(runs) - 1,
            "runs": [n for _, n in runs][:40],
            "fits": fit(seq, times),
        })
    report["loops"] = []
    for case in cases.get("loops", []):
        x, y, bw, bh = case["box"]
        px = int((x + bw / 2) / SLIDE_PT[0] * w)
        py = int((y + bh / 2) / SLIDE_PT[1] * h)
        at = (py * w + px) * 3
        seq = [colour(tuple(f[at:at + 3])) for f in frames]
        shown = [(t, c) for t, c in zip(times, seq) if c != "-"]
        changes = [t for (t, c), (_, b) in zip(shown[1:], shown) if c != b]
        report["loops"].append({
            "loop": case["loop"],
            "changes": len(changes),
            "last_change_ms": round(changes[-1] - shown[0][0]) if changes else None,
            "rests_on": shown[-1][1] if shown else None,
        })
    print(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()
