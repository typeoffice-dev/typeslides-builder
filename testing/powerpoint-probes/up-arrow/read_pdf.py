"""Reads the vertices of the path each page of PowerPoint's PDF fills with the probe colour
into readings.json.

Each page's content stream is inflated and walked: `q`, `Q` and `cm` keep the current
transformation, `sc` and `rg` the fill colour, `m` and `l` add a vertex, `h` closes the
subpath, and `f` or `f*` fills the path; a path ended by `n` (a clip) is dropped. Every
vertex is mapped through the transformation, measured from the page's top-left corner in
points and converted to EMU (12,700 per point). PowerPoint fills the page white before the
shapes, so a page must hold exactly one path filled 4472C4, made of straight segments. The
numbers PowerPoint writes are kept as written, so the precision of a reading is the number
of decimals it was written with.

Usage: python3 -I read_pdf.py <manifest.json> <up-arrow.pdf> <powerpoint version> <readings.json>
"""

import json
import re
import sys
import zlib

EMU_PER_PT = 12700
PAGE_HEIGHT_PT = 540
PROBE_FILL = "4472C4"
TOKEN = re.compile(rb"\[|\]|/[^\s/\[\]()<>]+|\((?:\\.|[^\\)])*\)|<[^>]*>|[^\s/\[\]()<>]+")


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
    out = []

    def walk(node):
        kids = re.search(rb"/Kids\s*\[(.*?)\]", node, re.S)
        if kids is None:
            refs = re.search(rb"/Contents\s*(\[.*?\]|\d+ 0 R)", node, re.S).group(1)
            out.append(b"".join(stream(objs[int(r)]) for r in re.findall(rb"(\d+) 0 R", refs)))
            return
        for k in re.findall(rb"(\d+) 0 R", kids.group(1)):
            walk(objs[int(k)])

    walk(root)
    return out


def number(token):
    try:
        return float(token)
    except ValueError:
        return None


def multiply(m, n):
    a, b, c, d, e, f = m
    a2, b2, c2, d2, e2, f2 = n
    return (a * a2 + b * c2, a * b2 + b * d2, c * a2 + d * c2, c * b2 + d * d2,
            e * a2 + f * c2 + e2, e * b2 + f * d2 + f2)


def filled_paths(content):
    """Every filled path: its fill colour as hex, its vertices in page points (y down) and
    the operands as written."""
    ctm = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    fill = None
    stack = []
    operands = []
    path = []
    out = []
    for raw in TOKEN.findall(content):
        token = raw.decode("latin1")
        if number(token) is not None:
            operands.append(token)
            continue
        if token == "q":
            stack.append((ctm, fill))
        elif token == "Q":
            ctm, fill = stack.pop()
        elif token in ("sc", "scn", "rg") and len(operands) >= 3:
            fill = "".join(f"{round(float(v) * 255):02X}" for v in operands[-3:])
        elif token == "cm":
            ctm = multiply(tuple(float(v) for v in operands[-6:]), ctm)
        elif token in ("m", "l"):
            x, y = (float(v) for v in operands[-2:])
            a, b, c, d, e, f = ctm
            px, py = a * x + c * y + e, b * x + d * y + f
            path.append({"op": token, "written": operands[-2:], "pt": [px, PAGE_HEIGHT_PT - py]})
        elif token in ("c", "v", "y", "re"):
            path.append({"op": token, "written": operands[:]})
        elif token == "h":
            path.append({"op": "h"})
        elif token in ("f", "f*", "B", "B*"):
            out.append((fill, path))
            path = []
        elif token in ("n", "S", "s"):
            path = []
        operands = []
    return out


def main():
    manifest_path, pdf_path, version, readings_path = sys.argv[1:]
    manifest = json.load(open(manifest_path))
    contents = pages(open(pdf_path, "rb").read())
    if len(contents) != len(manifest):
        sys.exit(f"{len(contents)} pages for {len(manifest)} cases")
    cases = []
    for case, content in zip(manifest, contents):
        paths = [path for fill, path in filled_paths(content) if fill == PROBE_FILL]
        if len(paths) != 1:
            sys.exit(f"{case['case']}: {len(paths)} paths filled {PROBE_FILL}")
        path = paths[0]
        if any(seg["op"] not in ("m", "l", "h") for seg in path):
            sys.exit(f"{case['case']}: a segment other than a line: {path}")
        decimals = max(len(v.split(".")[1]) if "." in v else 0
                       for seg in path for v in seg.get("written", []))
        vertices = [[round(seg["pt"][0] * EMU_PER_PT, 1), round(seg["pt"][1] * EMU_PER_PT, 1)]
                    for seg in path if "pt" in seg]
        cases.append({**case, "ops": "".join(seg["op"] for seg in path),
                      "decimals_written": decimals, "vertices_emu": vertices,
                      "written": [seg["written"] for seg in path if "written" in seg]})
    with open(readings_path, "w") as f:
        json.dump({"powerpoint": f"Microsoft PowerPoint for Mac {version}", "cases": cases},
                  f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
