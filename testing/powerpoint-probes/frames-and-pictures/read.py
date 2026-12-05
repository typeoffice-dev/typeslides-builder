"""Reads what PowerPoint drew and saved for make_decks.py's cases into readings.json.

- Every slide: the colours drawn in the case's box, most frequent first, white left out, and the
  shares of the box that are magenta (a fallback picture) and green (a 3D model's raster).
- blip-xfrm against blip-xfrm-stripped: per slide, the pixels where any channel differs.
- svg-fonts: each generic family's slide (and the lists naming one) against the slides of the
  named faces it could stand for, the pixels where any channel differs.
- svg and svg-boxes: the size of the raster PowerPoint embedded for each picture (`pdfimages`).
- svg-filters and svg-maps, exported once as PDF: each page's 300 dpi raster (PyMuPDF, kept as
  `raster-N.png` beside the PDF for comparing with a renderer's print raster) and what it shows:
  the alpha of a red specular highlight along y 40 every 5 units, the blue runs of a tile or an
  offset along a row and a column, and the edge a displacement map moved with the map level it
  stands for (scale 200: one level is 7.4 raster pixels). svg-blurs: the Gaussian deviation, in
  raster pixels, that fits the alpha (the raster's soft mask) across the blurred edge.
- Saved copies: for each `a:blip` of every slide, the names of its children (whether a save
  keeps an `a:xfrm` there); for the 3D model deck, the elements of each slide's
  `mc:AlternateContent` branches and the media parts the package holds.
- The JPEG deck, exported twice as PDF: each page's embedded picture (`pdfimages`), its
  encoding and size, its largest channel difference from the source picture, and whether
  the two exports embed the same pixels.
- A deck PowerPoint did not draw is recorded with the reference tool's status.

Usage: python3 -I read.py <manifest.json> <render root> <saved dir> <readings.json> <version>
"""

import json
import math
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from collections import Counter

from PIL import Image, ImageChops

MAGENTA = (255, 0, 255)
GREEN = (0, 176, 80)


def near(p, q, tol=24):
    return all(abs(a - b) <= tol for a, b in zip(p, q))


def box_pixels(image, box):
    x, y, w, h = box
    return [image.getpixel((X, Y)) for Y in range(int(y), int(y + h)) for X in range(int(x), int(x + w))]


def slide_reading(path, box):
    image = Image.open(path).convert("RGB")
    pixels = box_pixels(image, box)
    counts = Counter(p for p in pixels if p != (255, 255, 255))
    total = len(pixels)
    return {
        "colours": [[list(c), k] for c, k in counts.most_common(6)],
        "ink_share": round(sum(counts.values()) / total, 4),
        "magenta_share": round(sum(1 for p in pixels if near(p, MAGENTA)) / total, 4),
        "green_share": round(sum(1 for p in pixels if near(p, GREEN)) / total, 4),
    }


def blips(xml):
    return [
        re.findall(r"<(a:[A-Za-z]+)", inner)
        for inner in re.findall(r"<a:blip\b[^>]*?(?:/>|>(.*?)</a:blip>)", xml, re.S)
    ]


def saved_reading(path):
    if not os.path.exists(path) or os.path.getsize(path) == 0:
        return {"status": "no copy"}
    z = zipfile.ZipFile(path)
    slides = sorted(
        (n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)),
        key=lambda n: int(re.search(r"\d+", n).group()),
    )
    out = {"app": re.findall(r"<Application>(.*?)</Application>", z.read("docProps/app.xml").decode())}
    out["slides"] = []
    for name in slides:
        xml = z.read(name).decode()
        branches = [
            {"branch": tag, "requires": req, "elements": sorted(set(re.findall(r"<([a-z0-9]+:[A-Za-z0-9]+)", body)))}
            for tag, req, body in re.findall(
                r"<mc:(Choice|Fallback)(?:\s+Requires=\"([^\"]*)\")?[^>]*>(.*?)</mc:\1>", xml, re.S
            )
        ]
        out["slides"].append({"part": name, "blips": blips(xml), "alternate": branches})
    out["media"] = sorted(n for n in z.namelist() if n.startswith("ppt/media/"))
    return out


def jpeg_source(x, y):
    """The picture every JPEG case of make_decks.py encodes."""
    return (x * 4, y * 4, 128)


def jpeg_pages(folder, cases):
    """Each page's embedded picture in the two exports, against the source picture."""
    out = []
    pictures = {}
    for export in ("a", "b"):
        pdf = os.path.join(folder, f"{export}.pdf")
        if not os.path.exists(pdf):
            return {"status": "not exported"}
        listing = subprocess.run(["pdfimages", "-list", pdf], check=True, capture_output=True,
                                 text=True).stdout.splitlines()[2:]
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(["pdfimages", "-png", pdf, os.path.join(tmp, "p")], check=True)
            files = sorted(f for f in os.listdir(tmp) if f.endswith(".png"))
            pictures[export] = [(line.split(), Image.open(os.path.join(tmp, f)).convert("RGB").copy())
                                for line, f in zip(listing, files)]
    for i, case in enumerate(cases):
        fields, image = pictures["a"][i]
        _, again = pictures["b"][i]
        diff = max(max(abs(a - b) for a, b in zip(image.getpixel((x, y)), jpeg_source(x, y)))
                   for y in range(image.height) for x in range(image.width))
        black = sum(1 for p in image.getdata() if p == (0, 0, 0))
        out.append({"case": case["case"], "encoding": fields[8], "size": [int(fields[3]), int(fields[4])],
                    "max_delta_from_source": diff, "black_pixels": black,
                    "exports_agree": list(image.getdata()) == list(again.getdata())})
    return out


# Each slide of svg-fonts whose family list names a generic family, against the slides of the
# named faces it may draw in.
GENERIC_PAIRS = {
    "sans-serif": ["arial", "helvetica"],
    "serif": ["times"],
    "monospace": ["courier-new", "courier", "menlo", "monaco"],
    "missing-then-monospace": ["courier-new"],
    "cursive": ["comic-sans", "apple-chancery"],
    "fantasy": ["gabriola", "papyrus", "impact"],
    "system-ui": ["arial", "helvetica-neue", "lucida-grande"],
    "system-ui-then-calibri": ["missing-then-calibri", "arial"],
}


def pixels_differing(a, b):
    diff = ImageChops.difference(Image.open(a).convert("RGB"), Image.open(b).convert("RGB"))
    return sum(1 for p in diff.getdata() if p != (0, 0, 0))


def generic_faces(root, cases):
    names = [case["case"] for case in cases]
    png = lambda name: os.path.join(root, "svg-fonts", f"slide-{names.index(name) + 1}.png")
    out = []
    for generic, faces in GENERIC_PAIRS.items():
        if generic not in names or not os.path.exists(png(generic)):
            continue
        for face in faces:
            if face in names and os.path.exists(png(face)):
                out.append({"generic": generic, "face": face,
                            "pixels_differing": pixels_differing(png(generic), png(face))})
    return out


def raster_sizes(deck_dir, cases):
    pdf = os.path.join(deck_dir, "deck.pdf")
    if not os.path.exists(pdf):
        return []
    listing = subprocess.run(["pdfimages", "-list", pdf], check=True, capture_output=True,
                             text=True).stdout.splitlines()[2:]
    images = [line.split() for line in listing if line.split()[2] == "image"]
    return [{"case": case["case"], "box": case["box"], "raster": [int(f[3]), int(f[4])],
             "ppi": [int(f[12]), int(f[13])]} for case, f in zip(cases, images)]


RASTER_PX = 300 / 96 * 3  # raster pixels per user unit: 600 px boxes for 200 unit pictures


def runs(values, dark=128):
    """The runs of values below `dark`, as [start, end) pairs."""
    out, start = [], None
    for i, v in enumerate(list(values) + [255]):
        if v < dark and start is None:
            start = i
        if v >= dark and start is not None:
            out.append([start, i])
            start = None
    return out


def filter_reading(image, case):
    name = case["case"]
    width, height = image.size
    reading = {"case": name, "raster": [width, height]}
    red = image.getchannel("R")
    green = image.getchannel("G")
    if name.startswith("red-"):
        y = int(40 * RASTER_PX)
        reading["alpha_at_y40"] = [
            [u, round(1 - green.getpixel((int(u * RASTER_PX), y)) / 255, 3)]
            for u in range(20, 181, 5)
        ]
    elif name.startswith(("tile-", "offset-")):
        across = 15 if name.startswith("offset-") else 16 if name.startswith("tile-small") else 35
        at = int(across * RASTER_PX)
        reading["runs_x"] = runs(red.getpixel((x, at)) for x in range(width))[:6]
        reading["runs_y"] = runs(red.getpixel((at, y)) for y in range(height))[:6]
    elif name.startswith(("edge-", "disp-")):
        row = [red.getpixel((x, int(75 * RASTER_PX))) for x in range(width)]
        reading["runs_x"] = runs(row)[:6]
        if name.startswith("edge-"):
            edge = next((x for x in range(width) if row[x] >= 128), None)
            if edge:
                reading["edge"] = edge
                reading["map_level"] = round(255 * (0.5 + (937.5 - edge) / (200 * RASTER_PX)), 1)
    return reading


def filter_rasters(deck_dir, cases):
    """Needs PyMuPDF: `pdfimages -png` turns these ICC-tagged JPEGs into other colours."""
    import pymupdf

    pdf = os.path.join(deck_dir, "deck.pdf")
    if not os.path.exists(pdf):
        return {"status": "not exported"}
    doc = pymupdf.open(pdf)
    readings = []
    for case, page in zip(cases, doc):
        largest = None
        mask = None
        for info in page.get_images(full=True):
            pix = pymupdf.Pixmap(doc, info[0])
            if pix.alpha:
                pix = pymupdf.Pixmap(pix, 0)
            if pix.n != 3:
                pix = pymupdf.Pixmap(pymupdf.csRGB, pix)
            if largest is None or pix.width * pix.height > largest.width * largest.height:
                largest = pix
                mask = pymupdf.Pixmap(doc, info[1]) if info[1] else None
        if largest is None:
            readings.append({"case": case["case"], "status": "no raster"})
            continue
        image = Image.frombytes("RGB", (largest.width, largest.height), largest.samples)
        image.save(os.path.join(deck_dir, f"raster-{page.number + 1}.png"))
        reading = filter_reading(image, case)
        if case["case"].startswith("blur-") and mask is not None:
            reading["gaussian_px"] = blur_deviation(mask, float(case["case"][5:-2]))
        readings.append(reading)
    return {"status": "ok", "cases": readings}


def blur_deviation(mask, stated):
    """The deviation of the Gaussian that best fits the mask's middle row across the edge at
    x 100 units, searched within 20 % of the stated one."""
    row = [mask.pixel(x, mask.height // 2)[0] / 255 for x in range(mask.width)]
    edge = 100 * RASTER_PX + 0.5
    xs = [x for x in range(mask.width) if abs(x + 0.5 - edge) < 3 * stated]

    def error(dev):
        return sum((0.5 * (1 + math.erf((x + 0.5 - edge) / dev / math.sqrt(2))) - row[x]) ** 2
                   for x in xs)

    return min((error(d / 10), d / 10) for d in range(int(stated * 8), int(stated * 12)))[1]


def main():
    manifest_path, root, saved, readings_path, version = sys.argv[1:6]
    manifest = json.load(open(manifest_path))
    readings = {"powerpoint": version, "slides": {}, "blip_xfrm_vs_stripped": [], "saved": {}}
    for deck, cases in manifest.items():
        deck_dir = os.path.join(root, deck)
        if deck == "jpeg":
            readings["jpeg"] = jpeg_pages(deck_dir, cases)
            continue
        if deck in ("svg-filters", "svg-maps", "svg-blurs"):
            readings.setdefault("svg_filter_rasters", {})[deck] = filter_rasters(deck_dir, cases)
            continue
        reference = os.path.join(deck_dir, "reference.json")
        status = json.load(open(reference)).get("status") if os.path.exists(reference) else "not rendered"
        entries = []
        for i, case in enumerate(cases):
            png = os.path.join(deck_dir, f"slide-{i + 1}.png")
            entry = {"case": case["case"]}
            if os.path.exists(png):
                entry.update(slide_reading(png, case["box"]))
            else:
                entry["status"] = status
            entries.append(entry)
        readings["slides"][deck] = {"status": status, "cases": entries}
    for i, case in enumerate(manifest.get("blip-xfrm", [])):
        a = os.path.join(root, "blip-xfrm", f"slide-{i + 1}.png")
        b = os.path.join(root, "blip-xfrm-stripped", f"slide-{i + 1}.png")
        if os.path.exists(a) and os.path.exists(b):
            diff = ImageChops.difference(Image.open(a).convert("RGB"), Image.open(b).convert("RGB"))
            changed = sum(1 for p in diff.getdata() if p != (0, 0, 0))
            readings["blip_xfrm_vs_stripped"].append({"case": case["case"], "pixels_differing": changed})
    readings["svg_generic_faces"] = generic_faces(root, manifest.get("svg-fonts", []))
    readings["svg_rasters"] = {deck: raster_sizes(os.path.join(root, deck), manifest.get(deck, []))
                               for deck in ("svg", "svg-boxes")}
    for name in sorted(os.listdir(saved)) if os.path.isdir(saved) else []:
        if name.endswith(".pptx"):
            readings["saved"][name[:-5]] = saved_reading(os.path.join(saved, name))
    with open(readings_path, "w") as f:
        json.dump(readings, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
