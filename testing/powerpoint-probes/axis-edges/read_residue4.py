"""Reads the sixth residue probe's pictures (make_residue4.py) into residue4-readings.json.

Usage: python3 -I read_residue4.py <residue4.json> <PowerPoint png dir> <readings.json> [<typeslides png dir>]

For every rectangle of slides 1 and 2 it reads the column through the middle of the top and the
bottom side, device pixel by device pixel, and records the painted runs (a pixel darker than mid
grey) as (start, length) from the side's own place on the picture's grid; for slide 3 it records
the grey levels of that column across the top side's line, outside in.
"""

import json
import math
import struct
import sys
import zlib


def png_grey(path):
    """The picture's grey levels (the green channel), rows top first."""
    data = open(path, "rb").read()
    pos, chunks = 8, {}
    idat = b""
    while pos < len(data):
        n = struct.unpack(">I", data[pos:pos + 4])[0]
        kind = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            chunks["w"], chunks["h"], depth, colour = struct.unpack(">IIBB", body[:10])
            if depth != 8 or colour not in (2, 6):
                raise SystemExit(f"{path}: 8-bit RGB or RGBA expected")
            chunks["bpp"] = 3 if colour == 2 else 4
        elif kind == b"IDAT":
            idat += body
        pos += 12 + n
    w, h, bpp = chunks["w"], chunks["h"], chunks["bpp"]
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(h):
        f = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(bytes(line[1::bpp]))
        prev = line
    return w, h, rows


def runs(column):
    out, start = [], None
    for i, v in enumerate(column):
        if v < 128 and start is None:
            start = i
        elif v >= 128 and start is not None:
            out.append([start, i - start])
            start = None
    if start is not None:
        out.append([start, len(column) - start])
    return out


def main(boxes_path, pp_dir, readings_path, typeslides_dir=None):
    boxes = json.load(open(boxes_path))
    out = {}
    pictures = {}
    for b in boxes:
        s = b["slide"]
        for src, d in (("powerpoint", pp_dir), ("typeslides", typeslides_dir)):
            if d is None:
                continue
            key = (src, s)
            if key not in pictures:
                pictures[key] = png_grey(f"{d}/group-{s}.png")
            w, h, rows = pictures[key]
            k = w / 960
            x = int((b["x"] + b["w"] / 2) * k)
            col = [rows[y][x] for y in range(h)]
            top, bottom = b["y"] * k, (b["y"] + b["h"]) * k
            entry = out.setdefault(f"{s}-{b['row']}-{b.get('col', b.get('phase'))}", {
                "slide": s, "kind": b["kind"], "y": b["y"], "h": b["h"], "x": b["x"], "line": b["line"],
                "top_dpx": top, "bottom_dpx": bottom})
            lo, hi = int(top) - 4, int(top + 12)
            if b["kind"] == "inset-dbl":
                t0 = int(math.floor(top)) - 3
                b0 = int(math.floor(bottom)) - 10
                entry[src] = {"top": [[a + t0, n] for a, n in runs(col[t0:t0 + 14])],
                              "bottom": [[a + b0, n] for a, n in runs(col[b0:b0 + 14])]}
            else:
                width = b["line"] * k
                lo = int(math.floor(top - width / 2)) - 2
                entry[src] = {"from": lo, "levels": list(col[lo:lo + int(width) + 6])}
    json.dump(out, open(readings_path, "w"), indent=0)


if __name__ == "__main__":
    main(*sys.argv[1:])
