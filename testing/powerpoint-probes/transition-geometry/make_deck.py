"""Writes decks that show where a transition draws each point of its two slides (README.md): every
slide is one picture whose colour says which of the two it is and which point of it a pixel is, so a
frame of PowerPoint's movie gives, for each of its pixels, the slide, the point and how bright it is
drawn.

A point `(u, v)` of a slide, 0 to 1 across and down, is drawn `(0.8 u, 1, 0.8 v)` on the slides of odd
number and `(0.8 u, 0.8 v, 1)` on those of even number: the greater of green and blue names the slide,
its value the brightness, and the other two over it the point.

Usage: python3 -I make_deck.py <out.pptx> <background|content|options|content-options|narrow|presets-narrow|presets-mirrored|inverted|inverted-tall|classic> [<ms> [<part> <parts>]]
- `background`: every p14 transition, the p15 presets and newsflash with their default options over
  slides whose background is the picture, a fade before the first and after every fourth;
- `content`: the same over slides of a flat background with the picture as their one shape;
- `options`, `content-options`: the transitions' other options, over either kind of slide;
- `narrow`: the p14 transitions of `content` on slides of 4:3, which tell what is measured in slide
  widths from what is measured in heights;
- `presets-narrow`, `presets-mirrored`: the p15 presets on slides of 4:3; and those `options` leaves out,
  turned over top to bottom and both ways, over the slides of `content`;
- `inverted`, `inverted-tall`: the prism seen from inside on slides of 4:3 and 3:4, which tell how far
  back it is pushed by the size of its faces, and the reveal to the right and through black;
- `classic`: the transitions of ECMA-376 with a course of their own, over the slides of `background`.
Each transition lasts `ms` (4000 unless given) and its slide rests 500 ms. With `part` (from 1) and `parts`
the deck holds that share of them, for a movie that is over sooner. Beside the deck a JSON file names
each slide and its transition.
"""

import json
import os
import re
import struct
import sys
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
    'xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main"'
)
SIZE = (1920, 1080)
# The slide's width and height in pt, and those of the modes on other slides.
WIDE, NARROW, TALL = (960, 540), (720, 540), (540, 720)
SIZES = {"narrow": NARROW, "presets-narrow": NARROW, "inverted": NARROW, "inverted-tall": TALL}
REST_MS = 500
PRESETS = (
    "fallOver", "drape", "curtains", "wind", "prestige", "fracture", "crush", "peelOff", "pageCurlDouble",
    "pageCurlSingle", "airplane", "origami",
)
DEFAULTS = [
    ("newsflash", "<p:newsflash/>"),
    ("vortex", '<p14:vortex dir="r"/>'),
    ("switch", '<p14:switch dir="r"/>'),
    ("flip", '<p14:flip dir="r"/>'),
    ("ripple", '<p14:ripple dir="center"/>'),
    ("honeycomb", "<p14:honeycomb/>"),
    ("prism", '<p14:prism dir="l"/>'),
    ("doors", '<p14:doors dir="vert"/>'),
    ("window", '<p14:window dir="vert"/>'),
    ("ferris", '<p14:ferris dir="l"/>'),
    ("gallery", '<p14:gallery dir="l"/>'),
    ("conveyor", '<p14:conveyor dir="l"/>'),
    ("pan", '<p14:pan dir="d"/>'),
    ("glitter", '<p14:glitter dir="l" pattern="diamond"/>'),
    ("warp", '<p14:warp dir="in"/>'),
    ("flythrough", '<p14:flythrough dir="in"/>'),
    ("flash", "<p14:flash/>"),
    ("shred", '<p14:shred pattern="strip" dir="in"/>'),
    ("reveal", '<p14:reveal thruBlk="0" dir="l"/>'),
] + [(name, f'<p15:prstTrans prst="{name}"/>') for name in PRESETS]
CLASSIC = (
    [(f"cover-{d}", f'<p:cover dir="{d}"/>') for d in ("l", "u", "ld", "ru")]
    + [(f"pull-{d}", f'<p:pull dir="{d}"/>') for d in ("l", "u", "ld", "ru")]
    + [(f"zoom-{d}", f'<p:zoom dir="{d}"/>') for d in ("in", "out")]
    + [(f"split-{o}-{d}", f'<p:split orient="{o}" dir="{d}"/>') for o in ("horz", "vert") for d in ("in", "out")]
    + [(name, f"<p:{name}/>") for name in ("circle", "diamond", "plus", "wedge")]
    + [(f"wheel-{n}", f'<p:wheel spokes="{n}"/>') for n in (1, 3)]
    + [("strips-ld", '<p:strips dir="ld"/>'), ("wipe-l", '<p:wipe dir="l"/>'), ("push-l", '<p:push dir="l"/>')]
    + [(f"comb-{d}", f'<p:comb dir="{d}"/>') for d in ("horz", "vert")]
    + [("blinds-horz", '<p:blinds dir="horz"/>'), ("checker-horz", '<p:checker dir="horz"/>')]
)


def options():
    out = [(f"vortex-{d}", f'<p14:vortex dir="{d}"/>') for d in "lud"]
    out += [(f"{name}-l", f'<p14:{name} dir="l"/>') for name in ("switch", "flip")]
    out += [(f"ripple-{d}", f'<p14:ripple dir="{d}"/>') for d in ("ld", "lu", "rd", "ru")]
    out += [(f"prism-{d}", f'<p14:prism dir="{d}"/>') for d in "rud"]
    for name, attrs in (("content", 'isContent="1"'), ("inverted", 'isInverted="1"'), ("both", 'isContent="1" isInverted="1"')):
        out += [(f"prism-{name}-{d}", f'<p14:prism dir="{d}" {attrs}/>') for d in "lu"]
    out += [(f"{name}-horz", f'<p14:{name} dir="horz"/>') for name in ("doors", "window")]
    out += [(f"{name}-r", f'<p14:{name} dir="r"/>') for name in ("ferris", "gallery", "conveyor")]
    out += [(f"pan-{d}", f'<p14:pan dir="{d}"/>') for d in "lur"]
    out += [(f"glitter-{d}", f'<p14:glitter dir="{d}" pattern="diamond"/>') for d in "rud"]
    out += [(f"glitter-hexagon-{d}", f'<p14:glitter dir="{d}" pattern="hexagon"/>') for d in "lu"]
    out += [("warp-out", '<p14:warp dir="out"/>'), ("flythrough-out", '<p14:flythrough dir="out"/>')]
    out += [(f"flythrough-bounce-{d}", f'<p14:flythrough dir="{d}" hasBounce="1"/>') for d in ("in", "out")]
    out += [("shred-strip-out", '<p14:shred pattern="strip" dir="out"/>')]
    out += [(f"shred-rectangle-{d}", f'<p14:shred pattern="rectangle" dir="{d}"/>') for d in ("in", "out")]
    out += [("reveal-r", '<p14:reveal thruBlk="0" dir="r"/>')]
    out += [(f"reveal-black-{d}", f'<p14:reveal thruBlk="1" dir="{d}"/>') for d in "lr"]
    out += [(f"{name}-invX", f'<p15:prstTrans prst="{name}" invX="1"/>') for name in PRESETS]
    out += [(f"{name}-invY", f'<p15:prstTrans prst="{name}" invY="1"/>') for name in ("fallOver", "drape", "wind", "airplane")]
    return out


def mirrored():
    """The presets with the values of `invY` that `options` leaves out, alone and with `invX`."""
    done = [name for name, _ in options()]
    ways = (("invY", 'invY="1"'), ("both", 'invX="1" invY="1"'))
    kinds = [(f"{name}-{way}", f'<p15:prstTrans prst="{name}" {attrs}/>') for name in PRESETS for way, attrs in ways]
    return [k for k in kinds if k[0] not in done]


def picture(even):
    """The coded picture of the slides of even or odd number, as a PNG."""
    w, h = SIZE
    level = [round(204 * (i + 0.5) / w) for i in range(w)]
    rows = []
    for y in range(h):
        v = round(204 * (y + 0.5) / h)
        rows.append(b"\x00" + b"".join(bytes((u, v, 255) if even else (u, 255, v)) for u in level))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


def transition(body, ms):
    timing = f'spd="slow" advClick="0" advTm="{REST_MS}"'
    if not body:
        return f"<p:transition {timing}/>"
    if "<p14:" not in body and "<p15:" not in body:
        return f'<p:transition {timing} p14:dur="{ms}">{body}</p:transition>'
    requires = "p15" if "<p15:" in body else "p14"
    return (
        f'<mc:AlternateContent><mc:Choice Requires="{requires}"><p:transition {timing} p14:dur="{ms}">{body}</p:transition>'
        f"</mc:Choice><mc:Fallback><p:transition {timing}><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"
    )


def slide(number, body, ms, content, size=WIDE):
    # A flat background is red alone, which no point of the pictures is.
    flat = "600000" if number % 2 else "A00000"
    blip = '<a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch>'
    if content:
        back = f'<a:solidFill><a:srgbClr val="{flat}"/></a:solidFill>'
        shape = (
            '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture 2"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f"<p:blipFill>{blip}</p:blipFill><p:spPr>{xfrm(0, 0, *size)}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>"
            "</p:spPr></p:pic>"
        )
    else:
        back, shape = f"<a:blipFill>{blip}</a:blipFill>", ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld><p:bg><p:bgPr>{back}<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr>"
        f'<p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shape}</p:spTree></p:cSld>'
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition(body, ms)}</p:sld>"
    )


def sized(size):
    """The base deck's presentation with slides of `size`; nothing for the size it has."""
    if size == WIDE:
        return {}
    name = "ppt/presentation.xml"
    with zipfile.ZipFile(BASE) as z:
        text = z.read(name).decode()
    text, n = re.subn(r"<p:sldSz [^>]*/>", f'<p:sldSz cx="{size[0] * 12700}" cy="{size[1] * 12700}"/>', text)
    assert n == 1
    return {name: text.encode()}


def main(path, mode, ms=4000, part=1, parts=1):
    cases = [("start", "")]
    kinds = options() if mode.endswith("options") else CLASSIC if mode == "classic" else DEFAULTS
    size = SIZES.get(mode, WIDE)
    if mode == "narrow":
        kinds = [k for k in kinds if "<p14:" in k[1]]
    if mode == "content-options":
        kinds = [k for k in kinds if k[0].split("-")[0] in ("prism", "window", "ferris", "conveyor", "pan", "flythrough")]
    if mode == "presets-narrow":
        kinds = [k for k in kinds if "<p15:" in k[1]]
    if mode == "presets-mirrored":
        kinds = mirrored()
    if mode.startswith("inverted"):
        kinds = [k for k in options() if k[0].startswith(("prism-inverted", "reveal-r", "reveal-black-l"))]
    share = -(-len(kinds) // parts)
    kinds = kinds[(part - 1) * share:part * share]
    for i, case in enumerate(kinds):
        if i % 4 == 0:
            cases.append((f"fade-{i // 4}", "<p:fade/>"))
        cases.append(case)
    cases.append((f"fade-{(len(kinds) + 3) // 4}", "<p:fade/>"))
    pictures = {"odd.png": picture(False), "even.png": picture(True)}
    slides = []
    for number, (_, body) in enumerate(cases, 1):
        media = "even.png" if number % 2 == 0 else "odd.png"
        rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", IMAGE_REL, f"../media/{media}"))
        slides.append(Slide(slide(number, body, ms, mode.startswith(("content", "presets")) or mode in SIZES, size), rels, {media: pictures[media]}))
    write_deck(BASE, path, slides, replace=sized(size))
    with open(os.path.splitext(path)[0] + ".json", "w", encoding="utf-8") as f:
        json.dump([{"name": name, "transition_ms": ms if body else 0, "rest_ms": REST_MS} for name, body in cases], f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], *(int(a) for a in sys.argv[3:6]))
