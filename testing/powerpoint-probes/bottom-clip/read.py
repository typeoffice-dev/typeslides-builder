"""Join the two readings of the bottom-clip deck into readings.json: what PowerPoint's text
ranges report (`ranges.json`, from `caret-places/read.py`) and what the page it draws shows.

    python3 -I read.py <cases.json> <ranges.json> <deck.pdf> <readings.json>

Needs pdftotext and pdftoppm (poppler) on PATH. For each case, relative to its box's top left
corner in points:

- `ranges`: each paragraph's first line (top and height) from the text ranges;
- `words`: each paragraph's first word, as the PDF positions it, whether or not it is visible
  (`pdftotext -bbox`), so a line PowerPoint leaves out of the page is missing;
- `ink`: the extents of the rows (a horizontal body) or columns (a turned one) that carry ink in
  the raster, in the window around the box, as bands.
"""
import json
import re
import subprocess
import sys
import tempfile

DPI = 144


def page_words(pdf, page):
    text = subprocess.run(
        ["pdftotext", "-bbox", "-f", str(page), "-l", str(page), pdf, "-"], check=True, capture_output=True, text=True
    ).stdout
    size = re.search(r'<page width="([\d.]+)" height="([\d.]+)"', text)
    scale = 720.0 / float(size.group(1))
    words = []
    for m in re.finditer(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">(.*?)</word>', text):
        x0, y0, x1, y1 = (float(v) * scale for v in m.groups()[:4])
        words.append((m.group(5), x0, y0, x1, y1))
    return words


def page_raster(pdf, page):
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            ["pdftoppm", "-gray", "-r", str(DPI), "-f", str(page), "-l", str(page), pdf, f"{tmp}/p"], check=True
        )
        name = subprocess.run(["ls", tmp], capture_output=True, text=True).stdout.split()[0]
        data = open(f"{tmp}/{name}", "rb").read()
    header = re.match(rb"P5\s+(\d+)\s+(\d+)\s+(\d+)\s", data)
    width, height = int(header.group(1)), int(header.group(2))
    return width, height, data[header.end():]


def bands(flags, lo, per_pt):
    """Runs of true flags, joined across gaps under 2 pt, as (start, end) in points from `lo`."""
    out, start, last = [], None, None
    for i, on in enumerate(flags):
        if not on:
            continue
        if start is None:
            start = last = i
        elif i - last > 2 * per_pt:
            out.append((start, last + 1))
            start = i
        last = i
    if start is not None:
        out.append((start, last + 1))
    return [(round((a / per_pt) + lo, 1), round((b / per_pt) + lo, 1)) for a, b in out]


def ink(raster, box, attrs):
    width, height, pixels = raster
    per_pt = DPI / 72.0
    x, y, w, h = box
    turned = attrs.get("vert", "horz") != "horz"
    if turned:
        x0, x1, y0, y1 = max(0, x - 75), min(720, x + w + 75), y - 2, y + h + 2
    else:
        up = attrs.get("anchor") == "b"
        x0, x1 = x - 2, x + w + 2
        y0, y1 = (y - 140, y + h + 5) if up else (y - 60, y + h + 140)
        y0, y1 = max(0, y0), min(540, y1)
    px0, px1, py0, py1 = (round(v * per_pt) for v in (x0, x1, y0, y1))
    rows = [
        any(b < 160 for b in pixels[r * width + px0 : r * width + px1]) for r in range(py0, py1)
    ]
    cols = [
        any(pixels[r * width + c] < 160 for r in range(py0, py1)) for c in range(px0, px1)
    ]
    if turned:
        return [(round(a - x, 1), round(b - x, 1)) for a, b in bands(cols, x0, per_pt)]
    return [(round(a - y, 1), round(b - y, 1)) for a, b in bands(rows, y0, per_pt)]


def main(cases_path, ranges_path, pdf, out_path):
    cases = json.load(open(cases_path, encoding="utf-8"))
    ranges = {r["case"]: r for r in json.load(open(ranges_path, encoding="utf-8"))}
    rasters, words = {}, {}
    result = []
    for case in cases:
        page = case["slide"] + 1
        if page not in rasters:
            rasters[page] = page_raster(pdf, page)
            words[page] = page_words(pdf, page)
        bx, by, bw, bh = case["box"]
        code = case["case"]
        first = {}
        for text, x0, y0, x1, y1 in words[page]:
            if re.fullmatch(rf"{code}\d+", text):
                first[text] = {"left": round(x0 - bx, 1), "top": round(y0 - by, 1), "right": round(x1 - bx, 1), "bottom": round(y1 - by, 1)}
        reading = ranges.get(code, {})
        lines = reading.get("lines", [])
        result.append(
            {
                "case": code,
                "box": case["box"],
                "body": case["body"],
                "paragraphs": len(case["paragraphs"]),
                "ranges": [{"top": l["top"], "left": l["left"], "height": l["height"], "width": l["width"]} for l in lines],
                "words": first,
                "ink": ink(rasters[page], case["box"], case["body"]),
            }
        )
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(json.dumps(result, ensure_ascii=False, indent=1) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:5])
