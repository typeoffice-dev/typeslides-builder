"""Reads what PowerPoint drew of each probe deck into readings.json.

Usage: python3 -I read.py <deck dir> <render dir> <readings.json>
<deck dir> is where make_decks.py wrote the decks (colour-transforms.json is read from it);
<render dir> is what `testing/reference render` wrote: <probe>/deck.pdf and slide-N.png.
Needs PyMuPDF (`fitz`) for the PDF's text and fills, and Pillow for the PNGs.
"""

import json
import os
import re
import sys

import fitz
from PIL import Image

EMU_PER_PT = 12700
EMU_PER_PX = 9525


def page(render, probe, slide):
    """The PDF page PowerPoint drew `slide` of `probe` on."""
    folder = os.path.join(render, probe)
    pages = json.load(open(os.path.join(folder, "reference.json")))["pages"]
    return fitz.open(os.path.join(folder, "deck.pdf"))[pages.index(slide)]


def png(render, probe, slide):
    return Image.open(os.path.join(render, probe, f"slide-{slide}.png")).convert("RGB")


def spans(pdf_page):
    """Every text span: its font, size, origin and text."""
    out = []
    for block in pdf_page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            for s in line["spans"]:
                if s["text"].strip():
                    out.append(
                        {
                            "font": s["font"],
                            "size": round(s["size"], 2),
                            "x": round(s["origin"][0], 2),
                            "y": round(s["origin"][1], 2),
                            "text": s["text"].strip(),
                        }
                    )
    return out


def legend_order(render, probe):
    """The series the legend names, in reading order: each word after `Product`."""
    words = page(render, probe, 2).get_text("words")
    entries = [
        (round(words[i][1], 1), round(words[i][0], 1), words[i + 1][4])
        for i in range(len(words) - 1)
        if words[i][4] == "Product"
    ]
    return [name for _, _, name in sorted(entries)]


def colours(render, decks):
    """The fill PowerPoint drew for each base colour and transform of the grid."""
    grid = json.load(open(os.path.join(decks, "colour-transforms.json")))
    step = grid["step"] / EMU_PER_PT
    origin = grid["origin"] / EMU_PER_PT
    out = {}
    for d in page(render, "colour-transforms", 1).get_drawings():
        if d["type"] != "f" or not d.get("fill") or d["rect"].width > 100:
            continue
        col = round((d["rect"].x0 - origin) / step)
        row = round((d["rect"].y0 - origin) / step)
        rgb = "%02X%02X%02X" % tuple(round(c * 255) for c in d["fill"])
        out[f"{grid['bases'][row]}|{grid['transforms'][col]}"] = rgb
    return out


def scripts(render, probe, order):
    """For each paragraph: the script run's size and how far its baseline stands from the
    line's (`Hx`), positive upward, in points. `order` is the paragraphs' baseline values
    in the order make_decks.py wrote them; a paragraph past the page's foot is left out."""
    found = spans(page(render, probe, 1))
    lines = sorted((h for h in found if h["text"] == "Hx"), key=lambda h: h["y"])
    out = []
    for s in found:
        m = re.match(r"2b(-?\d+)", s["text"])
        if not m:
            continue
        baseline = int(m.group(1))
        index = order.index(baseline)
        if index >= len(lines):
            continue
        out.append(
            {
                "baseline": baseline,
                "size": s["size"],
                "raised_pt": round(lines[index]["y"] - s["y"], 2),
            }
        )
    return out


def has_colour(image, rgb, tolerance=6):
    target = tuple(int(rgb[i : i + 2], 16) for i in (0, 2, 4))
    return any(
        max(abs(a - b) for a, b in zip(p, target)) <= tolerance for p in image.getdata()
    )


def dark_pixels(image, x_emu, y_emu, cx_emu, cy_emu, margin=40):
    """Pixels darker than the faces around a shape: its extrusion's sides."""
    x0 = max(0, int(x_emu / EMU_PER_PX) - margin)
    y0 = max(0, int(y_emu / EMU_PER_PX) - margin)
    x1 = min(image.width, int((x_emu + cx_emu) / EMU_PER_PX) + margin)
    y1 = min(image.height, int((y_emu + cy_emu) / EMU_PER_PX) + margin)
    return sum(
        1
        for x in range(x0, x1)
        for y in range(y0, y1)
        if sum(image.getpixel((x, y))) < 210
    )


def main():
    decks, render, target = sys.argv[1:4]
    readings = {}
    readings["legend-order"] = {
        name: legend_order(render, name)
        for name in sorted(os.listdir(render))
        if name.startswith("legend-")
    }
    readings["colour-transforms"] = colours(render, decks)
    readings["bullet-font"] = {
        name: [
            {"font": s["font"], "text": s["text"]}
            for s in spans(page(render, name, 2))
            if s["x"] < 100
        ]
        for name in ("bullet-font-number", "bullet-font-character")
    }
    readings["label-parts"] = {
        name: [s["text"] for s in spans(page(render, name, 3 if "pie" in name else 1))]
        for name in sorted(os.listdir(render))
        if name.startswith("label-parts-")
    }
    readings["scripts"] = scripts(
        render, "scripts-raised", [10000, 30000, 50000, 100000, -10000, -25000, -50000]
    ) + scripts(render, "scripts-lowered", [-10000, -25000, -40000, -50000, 100000])
    no_geometry = png(render, "no-geometry", 1)
    readings["no-geometry"] = {
        # The p:sp's FF00FF fill and the picture's red quadrant where the picture stood.
        "shape fill drawn": has_colour(no_geometry, "FF00FF"),
        "shape text drawn": any(
            s["text"] == "no geometry" for s in spans(page(render, "no-geometry", 1))
        ),
        "picture drawn": no_geometry.getpixel((300, 460)) != (255, 255, 255),
    }
    readings["user-shapes"] = {
        name: has_colour(png(render, name, 1), "FFF2CC")
        for name in ("user-shapes-named", "user-shapes-unnamed")
    }
    outset = png(render, "alpha-outset", 1)
    readings["alpha-outset"] = {
        # The rectangle starts at x 60 px; its growth reaches about 9 px further out.
        "row 345 x 52..230 step 8": [
            "%02X%02X%02X" % outset.getpixel((x, 345)) for x in range(52, 231, 8)
        ]
    }
    cube_scene = {}
    for name in sorted(os.listdir(render)):
        if name.startswith("three-d-") and name != "three-d-presets":
            cube_scene[name] = dark_pixels(png(render, name, 2), 2286000, 1371600, 4572000, 2743200)
    readings["three-d"] = cube_scene
    presets = [
        "rect", "cube", "can", "bevel", "foldedCorner", "smileyFace", "donut",
        "flowChartMagneticDisk", "star5", "roundRect", "frame", "plaque",
    ]
    image = png(render, "three-d-presets", 2)
    readings["three-d-presets"] = {
        p: dark_pixels(
            image, 300000 + (k % 4) * 2200000, 900000 + (k // 4) * 1400000, 1400000, 900000
        )
        for k, p in enumerate(presets)
    }
    readings["wordart-vert-cells"] = [
        {"x": s["x"], "y": s["y"], "text": s["text"]}
        for s in spans(page(render, "wordart-vert-cells", 1))
        if s["x"] > 150
    ]
    with open(target, "w") as f:
        json.dump(readings, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
