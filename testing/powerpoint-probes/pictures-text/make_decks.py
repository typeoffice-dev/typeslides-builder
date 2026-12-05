"""Writes the probe decks for plan 06 G1b (pictures, colour and output modes) and G2b (text): each
deck asks what PowerPoint draws for one row.

Usage: python3 -I make_decks.py <out dir> <links dir>
Writes <out dir>/<deck>.pptx, <out dir>/cases.json (what each slide states) and the files the
`links` deck links into <links dir>, which run.sh places at
`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/s4-links/` beside the job
folders, so a link `../s4-links/<file>` from a deck in a job folder reaches it.

- `links`: pictures linking their file (`a:blip@r:link`, `asvg:svgBlip@r:link`) by a relative and
  an absolute path, reachable and missing, alone and beside an embedded picture.
- `sysclr`: a box per `a:ST_SystemColorVal` token, each with a `lastClr` of its own that no
  platform colour matches, and one with no `lastClr`.
- `big`: pictures past 4096 by 4096 pixels (PNG and JPEG) with a one-pixel checker, colour
  quadrants and stripes, so the reduction PowerPoint draws them with shows.
- `svgblend`: SVG pictures whose shapes state `mix-blend-mode`, over a grey PNG fallback.
- `emfplus`: an EMF+-only metafile, and a dual one whose EMF+ records draw red and whose EMF
  records draw blue.
- `same-wordart-flags`: `a:bodyPr@fromWordArt` and `@forceAA`, on plain and on warped text.
- `wordart-fill`: a warped body with and without `fromWordArt`, in a box much larger than its text.
- `warp-glyphs`: a warped body holding a colour emoji and a character no face carries.
- `txsp`: a locked canvas shape whose text shape lies in the shape's rectangle (`a:useSpRect`) or in
  its own (`a:xfrm`).
- `ole`: OLE frames holding no preview picture: an embedded workbook and a linked file.
"""

import io
import json
import os
import struct
import sys
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
LINKS = sys.argv[2]
LINKS_IN_CONTAINER = os.path.expanduser(
    "~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/s4-links")

LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
PACKAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package"
OLE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject"
SVG_NS = "http://schemas.microsoft.com/office/drawing/2016/SVG/main"
SVG_URI = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}"
CANVAS_URI = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
OLE_URI = "http://schemas.openxmlformats.org/presentationml/2006/ole"
XLSX_TYPE = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
CASES = {}


def layout_rels(*extra):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *extra)


def external(rels, target):
    """`rels` with the relationship to `target` marked external."""
    return rels.replace(f'Target="{target}"/>', f'Target="{target}" TargetMode="External"/>')


def deck(name, slides, cases, **kw):
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides, **kw)
    CASES[name] = cases


def png_rows(w, rows):
    """An RGB PNG of width `w` whose rows are the byte strings `rows` yields."""
    raw = b"".join(b"\x00" + r for r in rows)

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    h = len(rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def solid_png(rgb, w=32, h=32):
    return png_rows(w, [bytes(rgb) * w] * h)


def text_paras(text, size=2400, extra=""):
    return f'<a:p><a:r><a:rPr lang="en-US" sz="{size}"{extra}/><a:t>{text}</a:t></a:r></a:p>'


def text_shape(sid, box, paras, body="", sp_pr="", geom="rect"):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Text {sid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="{geom}"><a:avLst/></a:prstGeom>{sp_pr}</p:spPr>'
        f"<p:txBody><a:bodyPr {body}/><a:lstStyle/>{paras}</p:txBody></p:sp>"
    )


def box_shape(sid, box, fill):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Box {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill>{fill}</a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def picture(sid, box, blip_attrs, ext=""):
    ext_lst = f'<a:extLst><a:ext uri="{SVG_URI}">{ext}</a:ext></a:extLst>' if ext else ""
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="Picture {sid}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip {blip_attrs}>{ext_lst}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


# ── links ─────────────────────────────────────────────────────────────────────────────────────
RED = solid_png((220, 30, 30))
GREEN = solid_png((30, 160, 60))
GREEN_SVG = (b'<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">'
             b'<rect width="32" height="32" fill="#1EA03C"/><circle cx="16" cy="16" r="10" fill="#FFFFFF"/></svg>')
os.makedirs(LINKS, exist_ok=True)
for name, data in [("green.png", GREEN), ("green.svg", GREEN_SVG)]:
    with open(os.path.join(LINKS, name), "wb") as f:
        f.write(data)

BOX = (160, 80, 400, 245)
REL_GREEN = "../s4-links/green.png"
ABS_GREEN = "file://" + LINKS_IN_CONTAINER + "/green.png"
MISSING = "../s4-links/missing.png"
REL_SVG = "../s4-links/green.svg"
MISSING_SVG = "../s4-links/missing.svg"


def linked(blip_attrs, targets, embed_red=False, svg=None):
    rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")]
    media = {}
    if embed_red:
        rels.append(("rId3", IMAGE_REL, "../media/red.png"))
        media["red.png"] = RED
    for rid, target in targets:
        rels.append((rid, IMAGE_REL, target))
    text = relationships(*rels)
    for _, target in targets:
        text = external(text, target)
    ext = f'<asvg:svgBlip xmlns:asvg="{SVG_NS}" r:link="{svg}"/>' if svg else ""
    return Slide(slide_xml(picture(2, BOX, blip_attrs, ext)), text, media=media)


LINK_CASES = [
    ("embedded red PNG", linked('r:embed="rId3"', [], embed_red=True)),
    ("link only, relative, reachable green", linked('r:link="rId4"', [("rId4", REL_GREEN)])),
    ("link only, absolute file URL, reachable green", linked('r:link="rId4"', [("rId4", ABS_GREEN)])),
    ("link only, relative, missing", linked('r:link="rId4"', [("rId4", MISSING)])),
    ("embedded red and link to reachable green", linked('r:embed="rId3" r:link="rId4"', [("rId4", REL_GREEN)], embed_red=True)),
    ("embedded red and link to missing", linked('r:embed="rId3" r:link="rId4"', [("rId4", MISSING)], embed_red=True)),
    ("embedded red, svgBlip linking reachable green SVG", linked('r:embed="rId3"', [("rId5", REL_SVG)], embed_red=True, svg="rId5")),
    ("embedded red, svgBlip linking missing SVG", linked('r:embed="rId3"', [("rId5", MISSING_SVG)], embed_red=True, svg="rId5")),
]
deck("links", [s for _, s in LINK_CASES], [d for d, _ in LINK_CASES])

# ── system colours ────────────────────────────────────────────────────────────────────────────
SYSTEM_COLOURS = [
    "scrollBar", "background", "activeCaption", "inactiveCaption", "menu", "window", "windowFrame",
    "menuText", "windowText", "captionText", "activeBorder", "inactiveBorder", "appWorkspace",
    "highlight", "highlightText", "btnFace", "btnShadow", "grayText", "btnText",
    "inactiveCaptionText", "btnHighlight", "3dDkShadow", "3dLight", "infoText", "infoBk", "hotLight",
    "gradientActiveCaption", "gradientInactiveCaption", "menuHighlight", "menuBar",
]


def last_clr(i):
    """A `lastClr` of its own for token `i`: no two tokens share one, and none is a likely
    platform colour."""
    return f"{0x11 + 7 * i:02X}{0xC3 - 5 * i:02X}{0x5A + 3 * i:02X}"


def sysclr_slide(with_last):
    shapes = []
    for i, token in enumerate(SYSTEM_COLOURS):
        col, row = i % 6, i // 6
        last = f' lastClr="{last_clr(i)}"' if with_last else ""
        shapes.append(box_shape(2 + i, (20 + col * 115, 20 + row * 75, 100, 60),
                                f'<a:sysClr val="{token}"{last}/>'))
    return Slide(slide_xml("".join(shapes)), layout_rels())


deck("sysclr", [sysclr_slide(True), sysclr_slide(False)],
     [{"tokens": SYSTEM_COLOURS, "lastClr": [last_clr(i) for i in range(len(SYSTEM_COLOURS))]},
      {"tokens": SYSTEM_COLOURS, "lastClr": None}])


# ── pictures past 4096 by 4096 ────────────────────────────────────────────────────────────────
def big_rows(w, h):
    """Rows of a `w` x `h` picture: the top left quadrant a one-pixel black and white checker,
    the top right red, the bottom left one-pixel red and blue columns, the bottom right a
    horizontal grey ramp."""
    half = w // 2
    checker = [(b"\x00\x00\x00\xff\xff\xff" * (half // 2 + 1))[: half * 3],
               (b"\xff\xff\xff\x00\x00\x00" * (half // 2 + 1))[: half * 3]]
    red = b"\xdc\x1e\x1e" * (w - half)
    stripes = (b"\xdc\x1e\x1e\x1e\x3c\xdc" * (half // 2 + 1))[: half * 3]
    ramp = b"".join(bytes([v, v, v]) for v in (x * 255 // (w - half - 1) for x in range(w - half)))
    top = [checker[0] + red, checker[1] + red]
    bottom = stripes + ramp
    return [top[y % 2] for y in range(h // 2)] + [bottom] * (h - h // 2)


def jpeg(w, h):
    from PIL import Image

    image = Image.frombytes("RGB", (w, h), b"".join(big_rows(w, h)))
    out = io.BytesIO()
    image.save(out, "JPEG", quality=92)
    return out.getvalue()


BIG_CASES = [
    ("PNG 6000 x 6000", "big.png", lambda: png_rows(6000, big_rows(6000, 6000))),
    ("JPEG 6000 x 4000", "big.jpeg", lambda: jpeg(6000, 4000)),
    ("PNG 4097 x 4097", "edge.png", lambda: png_rows(4097, big_rows(4097, 4097))),
    ("PNG 4096 x 4096", "limit.png", lambda: png_rows(4096, big_rows(4096, 4096))),
    ("PNG 9000 x 1000", "wide9.png", lambda: png_rows(9000, big_rows(9000, 1000))),
    ("PNG 12500 x 900", "wide12.png", lambda: png_rows(12500, big_rows(12500, 900))),
    ("PNG 5000 x 200", "strip.png", lambda: png_rows(5000, big_rows(5000, 200))),
    ("JPEG 9000 x 6000", "big9.jpeg", lambda: jpeg(9000, 6000)),
]
big_slides = []
for _, name, make in BIG_CASES:
    data = make()
    big_slides.append(Slide(slide_xml(picture(2, (120, 20, 480, 360), 'r:embed="rId3"')),
                            layout_rels(("rId3", IMAGE_REL, f"../media/{name}")), media={name: data}))
deck("big", big_slides, [d for d, _, _ in BIG_CASES])

# ── SVG blend modes ───────────────────────────────────────────────────────────────────────────
BLENDS = ["normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn",
          "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity"]
GREY = solid_png((128, 128, 128))


def blend_svg(mode, isolate=False):
    group = ' style="isolation:isolate"' if isolate else ""
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120" viewBox="0 0 200 120">'
        '<rect width="200" height="120" fill="#FFFFFF"/>'
        f'<g{group}><rect x="10" y="10" width="120" height="100" fill="#E8A33C"/>'
        '<rect x="20" y="20" width="60" height="80" fill="#3C78E8"/>'
        f'<circle cx="120" cy="60" r="50" fill="#D23C8C" style="mix-blend-mode:{mode}"/></g></svg>'
    ).encode()


def svg_slide(modes):
    shapes, rels, media = [], [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                               ("rId2", IMAGE_REL, "../media/grey.png")], {"grey.png": GREY}
    parts = {}
    for i, mode in enumerate(modes):
        col, row = i % 4, i // 4
        rid = f"rId{10 + i}"
        rels.append((rid, IMAGE_REL, f"../media/blend-{mode}.svg"))
        shapes.append(picture(2 + i, (20 + col * 175, 20 + row * 95, 160, 96), 'r:embed="rId2"',
                              f'<asvg:svgBlip xmlns:asvg="{SVG_NS}" r:embed="{rid}"/>'))
        parts[f"ppt/media/blend-{mode}.svg"] = ("image/svg+xml", blend_svg(mode))
    return Slide(slide_xml("".join(shapes)), relationships(*rels), media=media, parts=parts)


deck("svgblend", [svg_slide(BLENDS)], [{"modes": BLENDS}])


# ── EMF+ ──────────────────────────────────────────────────────────────────────────────────────
def emf_record(kind, body):
    return struct.pack("<II", kind, 8 + len(body)) + body


def emf_header(width, height, records_bytes, n_records):
    """EMR_HEADER of a `width` x `height` px picture at 96 dpi on a 1920 x 1080 px device."""
    frame = (0, 0, round(width * 2540 / 96) - 1, round(height * 2540 / 96) - 1)
    body = struct.pack("<4i", 0, 0, width - 1, height - 1) + struct.pack("<4i", *frame)
    body += struct.pack("<IIIIHHIII", 0x464D4520, 0x10000, 0, n_records, 2, 0, 0, 0, 0)
    body += struct.pack("<2i2i", 1920, 1080, 508, 286)
    body += struct.pack("<III", 0, 0, 0) + struct.pack("<2i", 508000, 285750)
    header = emf_record(1, body)
    total = len(header) + records_bytes
    # nBytes is the whole file's size.
    return header[:48] + struct.pack("<I", total) + header[52:]


def emf_file(width, height, records):
    """An EMF of `records` (already framed) ending in EMR_EOF."""
    eof = emf_record(14, struct.pack("<III", 0, 16, 20))
    body = b"".join(records) + eof
    return emf_header(width, height, len(body), len(records) + 2) + body


def plus(kind, flags, data):
    return struct.pack("<HHII", kind, flags, 12 + len(data), len(data)) + data


def plus_comment(records):
    data = struct.pack("<I", 0x2B464D45) + b"".join(records)
    return emf_record(70, struct.pack("<I", len(data)) + data)


def argb(a, r, g, b):
    return struct.pack("<BBBB", b, g, r, a)


def plus_header(dual):
    return plus(0x4001, 1 if dual else 0, struct.pack("<IIII", 0xDBC01002, 1, 96, 96))


PLUS_PAGE = plus(0x4030, 2, struct.pack("<f", 1.0))  # SetPageTransform, UnitPixel, scale 1
PLUS_EOF = plus(0x4002, 0, b"")


def plus_fill_rect(colour, x, y, w, h):
    # FillRects with a colour brush (S) and float rectangles.
    return plus(0x400A, 0x8000, colour + struct.pack("<I4f", 1, x, y, w, h))


def plus_fill_ellipse(colour, x, y, w, h):
    return plus(0x400E, 0x8000, colour + struct.pack("<4f", x, y, w, h))


def plus_fill_polygon(colour, points):
    data = colour + struct.pack("<I", len(points)) + b"".join(struct.pack("<2f", *p) for p in points)
    return plus(0x400C, 0x8000, data)


def gdi_blue_rect(x0, y0, x1, y1):
    brush = emf_record(39, struct.pack("<IIII", 1, 0, 0x00DC781E, 0))  # BS_SOLID, COLORREF BGR
    select = emf_record(37, struct.pack("<I", 1))
    null_pen = emf_record(37, struct.pack("<I", 0x80000008))
    rect = emf_record(43, struct.pack("<4i", x0, y0, x1, y1))
    return [brush, select, null_pen, rect]


PLUS_DRAWING = [
    plus_fill_rect(argb(255, 220, 30, 30), 8, 8, 176, 80),
    plus_fill_ellipse(argb(255, 30, 160, 60), 24, 16, 64, 64),
    plus_fill_polygon(argb(200, 30, 60, 220), [(110, 80), (150, 16), (182, 80)]),
]
EMF_PLUS_ONLY = emf_file(192, 96, [plus_comment([plus_header(False), PLUS_PAGE] + PLUS_DRAWING + [PLUS_EOF])])
EMF_DUAL = emf_file(192, 96, [plus_comment([plus_header(True), PLUS_PAGE] + PLUS_DRAWING + [PLUS_EOF])]
                    + gdi_blue_rect(8, 8, 184, 88))
EMF_CASES = [("EMF+ only: red rectangle, green ellipse, translucent blue triangle", "plus-only.emf", EMF_PLUS_ONLY),
             ("dual: EMF+ as above, EMF a blue rectangle", "dual.emf", EMF_DUAL)]
deck("emfplus", [Slide(slide_xml(picture(2, (120, 60, 480, 240), 'r:embed="rId3"')),
                       layout_rels(("rId3", IMAGE_REL, f"../media/{name}")),
                       parts={f"ppt/media/{name}": ("image/x-emf", data)})
                 for _, name, data in EMF_CASES], [d for d, _, _ in EMF_CASES])

# ── WordArt flags ─────────────────────────────────────────────────────────────────────────────
WARP = '<a:prstTxWarp prst="textWave1"><a:avLst/></a:prstTxWarp>'


def flagged(flags, warp):
    body = f'wrap="square" {flags}'.strip()
    shape = (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Flags"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(80, 80, 560, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr {body}>{WARP if warp else ""}</a:bodyPr><a:lstStyle/>'
        f'{text_paras("Flags and WordArt", 3200)}</p:txBody></p:sp>'
    )
    return Slide(slide_xml(shape), layout_rels())


FLAG_CASES = [(f, w) for w in (False, True) for f in ("", 'fromWordArt="1"', 'forceAA="1"', 'fromWordArt="1" forceAA="1"')]
deck("same-wordart-flags", [flagged(f, w) for f, w in FLAG_CASES], [{"flags": f, "warp": w} for f, w in FLAG_CASES])


def wordart_fill(from_word_art, prst):
    attrs = 'wrap="none" fromWordArt="1"' if from_word_art else 'wrap="none"'
    shape = (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="WordArt"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(60, 40, 600, 320)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:ln w="6350"><a:solidFill><a:srgbClr val="A0A0A0"/></a:solidFill></a:ln></p:spPr>'
        f'<p:txBody><a:bodyPr {attrs}><a:prstTxWarp prst="{prst}"><a:avLst/></a:prstTxWarp><a:noAutofit/></a:bodyPr>'
        f'<a:lstStyle/>{text_paras("WordArt", 1800)}</p:txBody></p:sp>'
    )
    return Slide(slide_xml(shape), layout_rels())


FILL_CASES = [(f, p) for p in ("textPlain", "textArchUp", "textDeflate") for f in (False, True)]
deck("wordart-fill", [wordart_fill(f, p) for f, p in FILL_CASES], [{"fromWordArt": f, "prst": p} for f, p in FILL_CASES])


# ── warped glyphs without outlines ────────────────────────────────────────────────────────────
def warped(text, prst="textArchUp"):
    shape = (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Warp"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(80, 60, 560, 280)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square"><a:prstTxWarp prst="{prst}"><a:avLst/></a:prstTxWarp></a:bodyPr>'
        f'<a:lstStyle/>{text_paras(text, 4000)}</p:txBody></p:sp>'
    )
    return Slide(slide_xml(shape), layout_rels())


GLYPH_CASES = [
    ("plain letters", "ABCDEF"),
    ("a colour emoji among letters", "ABC\U0001F600DEF"),
    ("emoji only", "\U0001F600\U0001F680\U0001F308"),
    ("a private-use character no face carries", "ABC\U000F0001DEF"),
    ("an unassigned character", "ABC\U0001FFFEDEF"),
]
deck("warp-glyphs", [warped(t) for _, t in GLYPH_CASES] + [warped(t, "textPlain") for _, t in GLYPH_CASES[1:3]],
     [d for d, _ in GLYPH_CASES] + [d + ", textPlain" for d, _ in GLYPH_CASES[1:3]])


# ── text shape in a locked canvas ─────────────────────────────────────────────────────────────
def canvas_shape(rect_choice):
    text = text_paras("Canvas text", 2000)
    return (
        '<a:sp><a:nvSpPr><a:cNvPr id="3" name="Rectangle"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
        f'{xfrm(40, 40, 240, 120)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="C0E0FF"/></a:solidFill></a:spPr>'
        f'<a:txSp><a:txBody><a:bodyPr anchor="t"/><a:lstStyle/>{text}</a:txBody>{rect_choice}</a:txSp></a:sp>'
    )


def canvas_frame(children):
    x, y, w, h = 60, 60, 600, 280
    e = 12700
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(x, y, w, h, "p:xfrm")}<a:graphic><a:graphicData uri="{CANVAS_URI}">'
        f'<lc:lockedCanvas xmlns:lc="{CANVAS_URI}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w * e}" cy="{h * e}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w * e}" cy="{h * e}"/></a:xfrm></a:grpSpPr>{children}</lc:lockedCanvas></a:graphicData></a:graphic>'
        '</p:graphicFrame>'
    )


TXSP_CASES = [
    ("text shape in the shape's rectangle (useSpRect)", "<a:useSpRect/>"),
    ("text shape on its own rectangle (xfrm) right of the shape", xfrm(320, 40, 240, 120)),
]
deck("txsp", [Slide(slide_xml(canvas_frame(canvas_shape(c))), layout_rels()) for _, c in TXSP_CASES],
     [d for d, _ in TXSP_CASES])


# ── OLE frames without a preview ──────────────────────────────────────────────────────────────
def xlsx():
    out = io.BytesIO()
    z = zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED)
    z.writestr("[Content_Types].xml",
               '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
               '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
               '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
               '<Default Extension="xml" ContentType="application/xml"/>'
               '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
               '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
               '</Types>')
    z.writestr("_rels/.rels",
               '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
               '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
               '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>'
               '</Relationships>')
    z.writestr("xl/workbook.xml",
               '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
               '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
               'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
               '<sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>')
    z.writestr("xl/_rels/workbook.xml.rels",
               '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
               '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
               '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>'
               '</Relationships>')
    z.writestr("xl/worksheets/sheet1.xml",
               '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
               '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
               '<sheetData><row r="1"><c r="A1"><v>42</v></c></row></sheetData></worksheet>')
    z.close()
    return out.getvalue()


def ole_frame(inner):
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Object 1"/><p:cNvGraphicFramePr>'
        '<a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(160, 80, 400, 245, "p:xfrm")}<a:graphic><a:graphicData uri="{OLE_URI}">{inner}'
        '</a:graphicData></a:graphic></p:graphicFrame>'
    )


OLE_EMBED = ole_frame('<p:oleObj name="Worksheet" r:id="rId3" imgW="5080000" imgH="3111500" '
                      'progId="Excel.Sheet.12"><p:embed/></p:oleObj>')
OLE_LINK = ole_frame('<p:oleObj name="Worksheet" r:id="rId3" imgW="5080000" imgH="3111500" '
                     'progId="Excel.Sheet.12"><p:link updateAutomatic="0"/></p:oleObj>')
OLE_ICON = ole_frame('<p:oleObj name="Worksheet" r:id="rId3" imgW="5080000" imgH="3111500" '
                     'progId="Excel.Sheet.12" showAsIcon="1"><p:embed/></p:oleObj>')
XLSX = xlsx()
ole_parts = {"ppt/embeddings/Microsoft_Excel_Worksheet.xlsx": (XLSX_TYPE, XLSX)}
deck("ole", [
    Slide(slide_xml(OLE_EMBED), layout_rels(("rId3", PACKAGE_REL, "../embeddings/Microsoft_Excel_Worksheet.xlsx")), parts=ole_parts),
    Slide(slide_xml(OLE_ICON), layout_rels(("rId3", PACKAGE_REL, "../embeddings/Microsoft_Excel_Worksheet.xlsx")), parts=ole_parts),
    Slide(slide_xml(OLE_LINK), external(layout_rels(("rId3", OLE_REL, "../s4-links/book.xlsx")), "../s4-links/book.xlsx")),
], ["embedded workbook, no preview picture", "embedded workbook shown as an icon, no preview picture",
    "linked workbook, no preview picture"])
with open(os.path.join(LINKS, "book.xlsx"), "wb") as f:
    f.write(XLSX)

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
