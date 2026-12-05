"""Reads the colour PowerPoint drew for every probe shape from the PDFs it saved, and the
fill each rectangle holds in the PPTX copy it saved.

Each page's content stream is inflated and walked: a fill colour (`sc`, `scn`, `rg`, `g`)
holds until the next one, a filled path (`f`, `f*`) is matched to the manifest shape whose
box equals the path's bounding box, and a text operator (`Tj`, `TJ`) is matched to the
page's text box. PowerPoint writes each channel as the byte over 255, so the colour is read
back as hex by rounding each value times 255. The fill PowerPoint writes back is the
`a:solidFill` child of the same-named shape in the saved copy.

Usage: python3 -I read_outputs.py <manifest.json> <dir of saved PDFs and copies> <readings.json>
"""

import json
import re
import sys
import zipfile
import zlib

EMU_PER_PT = 12700
PAGE_HEIGHT_PT = 540


def objects(pdf):
    return {int(m.group(1)): m.group(2)
            for m in re.finditer(rb"(\d+) 0 obj(.*?)endobj", pdf, re.S)}


def stream(body):
    m = re.search(rb"<<(.*?)>>\s*stream\r?\n(.*?)endstream", body, re.S)
    data = m.group(2)
    return zlib.decompress(data) if b"FlateDecode" in m.group(1) else data


def pages(pdf):
    """The content of each page, in page order."""
    objs = objects(pdf)
    root = next(b for b in objs.values() if re.search(rb"/Type\s*/Pages\b", b)
                and b"/Parent" not in b)
    kids = [int(k) for k in re.findall(rb"(\d+) 0 R", re.search(rb"/Kids\s*\[(.*?)\]", root, re.S).group(1))]
    out = []
    for k in kids:
        refs = re.search(rb"/Contents\s*(\[.*?\]|\d+ 0 R)", objs[k], re.S).group(1)
        out.append(b"".join(stream(objs[int(r)]) for r in re.findall(rb"(\d+) 0 R", refs)).decode("latin1"))
    return out


def hex_of(values):
    return "".join(f"{round(float(v) * 255):02X}" for v in values)


def marks(content):
    """(kind, colour, bbox) for every filled path and every text operator."""
    tokens = re.findall(r"\((?:\\.|[^\\)])*\)|\[|\]|/[^\s/\[\]()<>]+|[^\s\[\]()<>/]+", content)
    out, operands, colour, points = [], [], None, []
    for t in tokens:
        if re.fullmatch(r"-?[\d.]+", t):
            operands.append(t)
            continue
        if t in ("sc", "scn", "rg"):
            colour = hex_of(operands[-3:])
        elif t == "g":
            colour = hex_of(operands[-1:] * 3)
        elif t in ("m", "l"):
            points.append((float(operands[-2]), float(operands[-1])))
        elif t in ("f", "f*"):
            xs, ys = [p[0] for p in points], [p[1] for p in points]
            out.append(("path", colour, (min(xs), min(ys), max(xs), max(ys))))
        elif t in ("Tj", "TJ"):
            out.append(("text", colour, None))
        if t in ("n", "f", "f*", "S", "s", "B", "b"):
            points = []
        if not t.startswith(("(", "/")) and t not in ("[", "]"):
            operands = []
    return out


def written_fills(path):
    """The fill each named shape of the saved copy holds, as written."""
    out = {}
    z = zipfile.ZipFile(path)
    for name in z.namelist():
        if not re.fullmatch(r"ppt/slides/slide\d+\.xml", name):
            continue
        xml = z.read(name).decode()
        for sp in re.findall(r"<p:sp>.*?</p:sp>", xml, re.S):
            shape = re.search(r'<p:cNvPr id="\d+" name="([^"]*)"', sp).group(1)
            fill = re.search(r"<p:spPr>.*?<a:solidFill>(.*?)</a:solidFill>", sp, re.S)
            if fill:
                out[shape] = fill.group(1)
    return out


def main():
    manifest = json.load(open(sys.argv[1]))
    readings = []
    for deck in dict.fromkeys(s["deck"] for s in manifest["shapes"]):
        shapes = [s for s in manifest["shapes"] if s["deck"] == deck]
        content = pages(open(f"{sys.argv[2]}/{deck}.pdf", "rb").read())
        text_boxes = iter(s for s in shapes if "fill" not in s)
        written = written_fills(f"{sys.argv[2]}/{deck}.pptx")
        for page in content:
            for kind, colour, box in marks(page):
                if kind == "text":
                    readings.append({"deck": deck, "shape": next(text_boxes)["shape"],
                                     "drawn": colour})
                    break
                for s in shapes:
                    x, y, w, h = (v / EMU_PER_PT for v in s["box_emu"])
                    want = (x, PAGE_HEIGHT_PT - y - h, x + w, PAGE_HEIGHT_PT - y)
                    if all(abs(a - b) < 0.01 for a, b in zip(box, want)):
                        readings.append({"deck": deck, "shape": s["shape"],
                                         "fill": s["fill"], "drawn": colour,
                                         "saved_fill": written.get(s["shape"])})
    named = {r["shape"] for r in readings}
    missing = [s["shape"] for s in manifest["shapes"] if s["shape"] not in named]
    if missing:
        sys.exit(f"no mark found for {missing}")
    with open(sys.argv[3], "w") as f:
        json.dump(readings, f, indent=1)
        f.write("\n")
    for r in readings:
        print(f'{r["deck"]:14} {r["shape"]:26} {r["drawn"]}  {r.get("saved_fill") or ""}')


main()
