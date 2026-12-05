"""Writes the probe deck for JPEG files whose entropy-coded data ends early: what PowerPoint draws
for a picture cut short, and for a small file claiming a picture far larger than its data.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/jpeg-ends.pptx, one picture a slide, <out dir>/cases.json (what each slide holds)
and <out dir>/sources/<n>.jpg, the file each slide embeds.

The source picture is 256 by 256: four quadrants (red, green, blue, white) over which runs a
one-pixel black diagonal, encoded by Pillow at quality 90 (4:2:0, baseline or progressive). A file
claiming a larger picture is that file with its frame header's size changed and its entropy data
cut to 200 bytes; the large pictures are the same quadrants at their own size.
"""

import io
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
OUT = sys.argv[1]
os.makedirs(os.path.join(OUT, "sources"), exist_ok=True)


def source(progressive=False):
    from PIL import Image

    image = Image.new("RGB", (256, 256))
    px = image.load()
    for y in range(256):
        for x in range(256):
            quad = (x >= 128) + 2 * (y >= 128)
            px[x, y] = [(220, 30, 30), (30, 180, 60), (30, 60, 220), (255, 255, 255)][quad]
            if x == y:
                px[x, y] = (0, 0, 0)
    out = io.BytesIO()
    kw = {"quality": 90, "subsampling": 2, "progressive": progressive}
    image.save(out, "JPEG", **kw)
    return out.getvalue()


def entropy_start(data):
    """The offset of the first byte after the first SOS segment."""
    at = 2
    while at < len(data):
        assert data[at] == 0xFF
        marker = data[at + 1]
        length = struct.unpack(">H", data[at + 2:at + 4])[0]
        if marker == 0xDA:
            return at + 2 + length
        at += 2 + length
    raise ValueError("no SOS")


def cut(data, fraction, eoi):
    """`data` cut `fraction` of the way through its first scan's entropy data, with an EOI marker
    after the cut or none."""
    start = entropy_start(data)
    end = start + int((len(data) - 2 - start) * fraction)
    return data[:end] + (b"\xff\xd9" if eoi else b"")


def claiming(data, width, height, keep):
    """`data` with its frame header stating `width` by `height` and only the first `keep` bytes of
    its entropy data, then EOI."""
    out = bytearray(data[:entropy_start(data) + keep] + b"\xff\xd9")
    at = 2
    while True:
        marker = out[at + 1]
        length = struct.unpack(">H", out[at + 2:at + 4])[0]
        if marker in (0xC0, 0xC1, 0xC2):
            out[at + 5:at + 9] = struct.pack(">HH", height, width)
            return bytes(out)
        at += 2 + length


def big(w, h):
    """A `w` by `h` baseline picture of the four quadrants, a black diagonal band across each."""
    from PIL import Image, ImageDraw

    image = Image.new("RGB", (w, h))
    draw = ImageDraw.Draw(image)
    colours = [(220, 30, 30), (30, 180, 60), (30, 60, 220), (255, 255, 255)]
    for quad, colour in enumerate(colours):
        x0, y0 = (quad % 2) * w // 2, (quad // 2) * h // 2
        draw.rectangle([x0, y0, x0 + w // 2, y0 + h // 2], fill=colour)
    draw.line([0, 0, w, h], fill=(0, 0, 0), width=max(w, h) // 64)
    out = io.BytesIO()
    image.save(out, "JPEG", quality=90, subsampling=2)
    return out.getvalue()


BASELINE = source()
PROGRESSIVE = source(progressive=True)
CASES = [
    ("baseline, whole", BASELINE),
    ("baseline, cut at a half, no EOI", cut(BASELINE, 0.5, False)),
    ("baseline, cut at a half, EOI", cut(BASELINE, 0.5, True)),
    ("baseline, cut at a tenth, EOI", cut(BASELINE, 0.1, True)),
    ("baseline, no entropy data, EOI", cut(BASELINE, 0.0, True)),
    ("progressive, whole", PROGRESSIVE),
    ("progressive, cut in its first scan at a half, EOI", cut(PROGRESSIVE, 0.5, True)),
    ("progressive, cut at 60 % of the file, EOI", PROGRESSIVE[:int(len(PROGRESSIVE) * 0.6)] + b"\xff\xd9"),
    ("baseline claiming 30000 x 30000, 200 entropy bytes, EOI", claiming(BASELINE, 30000, 30000, 200)),
    ("baseline claiming 4096 x 4096, 200 entropy bytes, EOI", claiming(BASELINE, 4096, 4096, 200)),
    ("baseline claiming 4096 x 3072, 200 entropy bytes, EOI", claiming(BASELINE, 4096, 3072, 200)),
    ("baseline claiming 4112 x 3072, 200 entropy bytes, EOI", claiming(BASELINE, 4112, 3072, 200)),
    ("baseline claiming 2048 x 2048, 200 entropy bytes, EOI", claiming(BASELINE, 2048, 2048, 200)),
    ("baseline claiming 8192 x 8192, 200 entropy bytes, EOI", claiming(BASELINE, 8192, 8192, 200)),
    ("baseline claiming 12000 x 12000, 200 entropy bytes, EOI", claiming(BASELINE, 12000, 12000, 200)),
    ("baseline claiming 16384 x 16384, 200 entropy bytes, EOI", claiming(BASELINE, 16384, 16384, 200)),
    ("baseline claiming 20000 x 20000, 200 entropy bytes, EOI", claiming(BASELINE, 20000, 20000, 200)),
    ("baseline claiming 25000 x 25000, 200 entropy bytes, EOI", claiming(BASELINE, 25000, 25000, 200)),
    ("baseline claiming 65000 x 1000, 200 entropy bytes, EOI", claiming(BASELINE, 65000, 1000, 200)),
    ("baseline claiming 9000 x 9000, 200 entropy bytes, EOI", claiming(BASELINE, 9000, 9000, 200)),
    ("baseline claiming 10000 x 10000, 200 entropy bytes, EOI", claiming(BASELINE, 10000, 10000, 200)),
    ("baseline claiming 11000 x 11000, 200 entropy bytes, EOI", claiming(BASELINE, 11000, 11000, 200)),
    ("baseline claiming 16384 x 4096, 200 entropy bytes, EOI", claiming(BASELINE, 16384, 4096, 200)),
    ("baseline claiming 16385 x 1000, 200 entropy bytes, EOI", claiming(BASELINE, 16385, 1000, 200)),
    ("baseline claiming 20000 x 1000, 200 entropy bytes, EOI", claiming(BASELINE, 20000, 1000, 200)),
    ("baseline claiming 32767 x 1000, 200 entropy bytes, EOI", claiming(BASELINE, 32767, 1000, 200)),
    ("baseline claiming 32768 x 1000, 200 entropy bytes, EOI", claiming(BASELINE, 32768, 1000, 200)),
    ("baseline claiming 1000 x 40000, 200 entropy bytes, EOI", claiming(BASELINE, 1000, 40000, 200)),
    ("baseline claiming 8192 x 8193, 200 entropy bytes, EOI", claiming(BASELINE, 8192, 8193, 200)),
    ("baseline claiming 10240 x 100, 200 entropy bytes, EOI", claiming(BASELINE, 10240, 100, 200)),
    ("baseline claiming 10241 x 100, 200 entropy bytes, EOI", claiming(BASELINE, 10241, 100, 200)),
    ("baseline claiming 10100 x 100, 200 entropy bytes, EOI", claiming(BASELINE, 10100, 100, 200)),
    ("baseline claiming 10500 x 100, 200 entropy bytes, EOI", claiming(BASELINE, 10500, 100, 200)),
    ("baseline claiming 100 x 10241, 200 entropy bytes, EOI", claiming(BASELINE, 100, 10241, 200)),
    ("baseline claiming 100 x 10240, 200 entropy bytes, EOI", claiming(BASELINE, 100, 10240, 200)),
    ("baseline claiming 10000 x 10240, 200 entropy bytes, EOI", claiming(BASELINE, 10000, 10240, 200)),
    ("baseline claiming 10001 x 100, 200 entropy bytes, EOI", claiming(BASELINE, 10001, 100, 200)),
    ("baseline 10001 x 100, whole", big(10001, 100)),
    ("baseline 12000 x 500, whole", big(12000, 500)),
    ("baseline 100 x 12000, whole", big(100, 12000)),
    ("baseline 12000 x 500, cut at a half, EOI", cut(big(12000, 500), 0.5, True)),
    ("baseline 6000 x 4000, cut at a half, EOI", cut(big(6000, 4000), 0.5, True)),
    ("baseline 4096 x 3072, cut at a half, EOI", cut(big(4096, 3072), 0.5, True)),
]


def picture(sid, box, rid):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="Picture {sid}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


slides = []
for n, (_, data) in enumerate(CASES, 1):
    name = f"case{n}.jpeg"
    with open(os.path.join(OUT, "sources", f"{n}.jpg"), "wb") as f:
        f.write(data)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                         ("rId3", IMAGE_REL, f"../media/{name}"))
    slides.append(Slide(slide_xml(picture(2, (240, 60, 240, 240), "rId3")), rels, media={name: data}))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "jpeg-ends.pptx"), slides)
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
