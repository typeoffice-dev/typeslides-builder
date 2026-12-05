"""Writes text-fills.pptx, preset-shadows.pptx, fill-overlays.pptx, overlay-dangling.pptx and
manifest.json into <out-dir>.

One slide per case, on a 10 x 7.5 in slide (960 x 720 px at 96 dpi), every shape on white.

- text-fills: Arial Bold `H`s filled with a pattern, a picture or a group fill (`a:rPr`).
  The picture is `coded(256)`: red is 255 * x / 255 and green 255 * y / 255 across a
  256 x 256 px picture, so a pixel of ink tells where in the picture it came from.
- preset-shadows: a red 200 x 150 px rectangle with a preset shadow (blue) beside a scaled or
  skewed outer shadow (green), each alone and the two together.
- fill-overlays: a red 200 x 150 px rectangle with a fill overlay PowerPoint might draw as
  nothing: a group fill, no fill, a pattern stating no colours, a picture fill with no blip.
- overlay-dangling: a fill overlay whose picture names a relationship the slide does not
  hold, in a deck of its own since PowerPoint may ask to repair it.

Usage: python3 -I make_decks.py <out-dir>
"""

import io
import json
import os
import sys

from lxml import etree
from PIL import Image
from pptx import Presentation
from pptx.util import Emu

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
EMU_PER_PX = 9525
EMU_PER_PT = 12700


def px(v):
    return round(v * EMU_PER_PX)


def coded(side):
    """A `side` x `side` PNG at 96 dpi: red carries x, green carries y, blue is 0."""
    image = Image.new("RGB", (side, side))
    for x in range(side):
        for y in range(side):
            image.putpixel((x, y), (round(255 * x / (side - 1)), round(255 * y / (side - 1)), 0))
    out = io.BytesIO()
    image.save(out, format="PNG", dpi=(96, 96))
    return out.getvalue()


def xfrm(box, group=False):
    x, y, w, h = (px(v) for v in box)
    child = f'<a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/>' if group else ""
    return f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>{child}</a:xfrm>'


class Ids:
    def __init__(self):
        self.n = 1

    def __call__(self):
        self.n += 1
        return self.n


def text_box(ids, name, box, runs, insets=(0, 0, 0, 0), wrap="none", sp_fill="<a:noFill/>", algn="l"):
    """A rectangle at `box` (px) holding one paragraph per entry of `runs`, each a list of
    `(text, fill_xml, size_pt)`, in Arial Bold."""
    l, t, r, b = (px(v) for v in insets)
    paras = ""
    for para in runs:
        rs = "".join(
            f'<a:r><a:rPr lang="en-US" sz="{size * 100}" b="1" dirty="0">{fill}'
            f'<a:latin typeface="Arial"/><a:cs typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r>'
            for text, fill, size in para
        )
        paras += f'<a:p><a:pPr algn="{algn}"/>{rs}</a:p>'
    return (
        f'<p:sp {NS}><p:nvSpPr><p:cNvPr id="{ids()}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/>'
        f'</p:nvSpPr><p:spPr>{xfrm(box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{sp_fill}'
        f'</p:spPr><p:txBody><a:bodyPr wrap="{wrap}" lIns="{l}" tIns="{t}" rIns="{r}" bIns="{b}" '
        f'anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>'
    )


def rect(ids, name, box, fill, effects="", line="<a:ln><a:noFill/></a:ln>"):
    return (
        f'<p:sp {NS}><p:nvSpPr><p:cNvPr id="{ids()}" name="{name}"/><p:cNvSpPr/><p:nvPr/>'
        f'</p:nvSpPr><p:spPr>{xfrm(box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}'
        f'{line}{effects}</p:spPr></p:sp>'
    )


def group(ids, name, box, fill, children):
    """A group whose box is `box` and whose children are laid out in slide pixels (child
    offset and extent equal to its own)."""
    return (
        f'<p:grpSp {NS}><p:nvGrpSpPr><p:cNvPr id="{ids()}" name="{name}"/><p:cNvGrpSpPr/><p:nvPr/>'
        f'</p:nvGrpSpPr><p:grpSpPr>{xfrm(box, group=True)}{fill}</p:grpSpPr>'
        + "".join(children)
        + "</p:grpSp>"
    )


def solid(hex_):
    return f'<a:solidFill><a:srgbClr val="{hex_}"/></a:solidFill>'


RED = solid("FF0000")
GREEN = solid("00B050")
CHECK = (
    '<a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr>'
    '<a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>'
)
CHECK_BARE = '<a:pattFill prst="lgCheck"/>'
CHECK_FG_ONLY = '<a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr></a:pattFill>'
CHECK_BG_ONLY = '<a:pattFill prst="lgCheck"><a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>'
GRAD = (
    '<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>'
    '<a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/>'
    "</a:gradFill>"
)


def picture(rid, mode="stretch"):
    tail = (
        "<a:stretch><a:fillRect/></a:stretch>"
        if mode == "stretch"
        else '<a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/>'
    )
    return f'<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/>{tail}</a:blipFill>'


# The text frames: Arial Bold, `H`s, whose stems are 0.15 em wide.
TEXT_BOX = (96, 96, 768, 220)
TEXT_INSETS = (9.6, 4.8, 9.6, 4.8)


def text_fill_slides():
    """(case, builder(ids, rid) -> shape xml, notes); `rid` is the slide's coded picture."""
    cases = []

    # Pattern anchor: three boxes whose left edges differ by 2.5 pt, a third of a tile.
    def patterns(ids, rid):
        out = []
        for i, dx in enumerate((0.0, 2.5 * 4 / 3, 5.0 * 4 / 3)):
            box = (96 + dx, 60 + 210 * i, 768, 200)
            out.append(text_box(ids, f"pattern-{i}", box, [[("HHHH", CHECK, 120)]]))
        return out

    cases.append(("text-pattern-anchor", patterns, {"boxes_x": [96, 96 + 10 / 3, 96 + 20 / 3]}))

    def pattern_bare(ids, rid):
        return [
            text_box(ids, "pattern-bare", (96, 96, 768, 200), [[("HHHH", CHECK_BARE, 120)]]),
            text_box(ids, "pattern-bg-only", (96, 260, 768, 200), [[("HHHH", CHECK_BG_ONLY, 120)]]),
            text_box(ids, "pattern-fg-only", (96, 460, 768, 200), [[("HHHH", CHECK_FG_ONLY, 120)]]),
        ]

    cases.append(("text-pattern-colourless", pattern_bare, {}))

    def pic_one_line(ids, rid):
        return [
            text_box(ids, "pic-one-line", TEXT_BOX, [[("HHHH", picture(rid), 120)]], insets=TEXT_INSETS)
        ]

    cases.append(("text-picture-one-line", pic_one_line, {"box": TEXT_BOX, "insets": TEXT_INSETS}))

    def pic_wrapped(ids, rid):
        box = (96, 96, 560, 520)
        return [
            text_box(ids, "pic-wrapped", box, [[("HHHH HH", picture(rid), 120)]],
                     insets=TEXT_INSETS, wrap="square")
        ]

    cases.append(("text-picture-wrapped", pic_wrapped, {"box": (96, 96, 560, 520), "insets": TEXT_INSETS}))

    def pic_two_runs(ids, rid):
        return [
            text_box(ids, "pic-two-runs", TEXT_BOX,
                     [[("HH", picture(rid), 120), ("HH", picture(rid), 120)]], insets=TEXT_INSETS),
            text_box(ids, "pic-after-solid", (96, 400, 768, 220),
                     [[("HH", solid("000000"), 120), ("HH", picture(rid), 120)]], insets=TEXT_INSETS),
        ]

    cases.append(("text-picture-two-runs", pic_two_runs, {"box": TEXT_BOX, "insets": TEXT_INSETS}))

    def pic_tile(ids, rid):
        return [
            text_box(ids, "pic-tile", TEXT_BOX, [[("HHHH", picture(rid, "tile"), 120)]], insets=TEXT_INSETS)
        ]

    cases.append(("text-picture-tile", pic_tile, {"box": TEXT_BOX, "insets": TEXT_INSETS, "tile": 64}))

    def pic_tile_wrapped(ids, rid):
        box = (96, 96, 560, 520)
        return [
            text_box(ids, "pic-tile-wrapped", box, [[("HHHH HH", picture(rid, "tile"), 120)]],
                     insets=TEXT_INSETS, wrap="square")
        ]

    cases.append(("text-picture-wrapped-tile", pic_tile_wrapped,
                  {"box": (96, 96, 560, 520), "insets": TEXT_INSETS, "tile": 64}))

    # 100 pt lines are 160 px apart, half a tile, and centred lines start apart.
    def pic_tile_centred(ids, rid):
        box = (96, 96, 560, 520)
        return [
            text_box(ids, "pic-tile-centred", box, [[("HHHH HH", picture(rid, "tile"), 100)]],
                     insets=TEXT_INSETS, wrap="square", algn="ctr")
        ]

    cases.append(("text-picture-centred-tile", pic_tile_centred,
                  {"box": (96, 96, 560, 520), "insets": TEXT_INSETS, "tile": 64}))

    group_box = (48, 48, 864, 600)
    def grp(fill, inner=None):
        def build(ids, rid):
            marker = rect(ids, "group-frame", group_box, "<a:noFill/>",
                          line='<a:ln w="3175"><a:solidFill><a:srgbClr val="BFBFBF"/></a:solidFill></a:ln>')
            text = text_box(ids, "group-text", TEXT_BOX, [[("HHHH", "<a:grpFill/>", 120)]], insets=TEXT_INSETS)
            if inner is None:
                return [group(ids, "group", group_box, fill, [marker, text])]
            inner_box = (96, 96, 768, 220)
            return [group(ids, "outer", group_box, fill,
                          [marker, group(ids, "inner", inner_box, inner, [text])])]

        return build

    cases.append(("text-group-solid", grp(GREEN), {"group": group_box}))
    cases.append(("text-group-gradient", grp(GRAD), {"group": group_box, "box": TEXT_BOX}))
    cases.append(("text-group-pattern", grp(CHECK), {"group": group_box}))
    cases.append(("text-group-nested", grp(GREEN, inner=""), {"group": group_box}))
    cases.append(("text-group-no-fill", grp("<a:noFill/>"), {"group": group_box}))

    def no_group(ids, rid):
        return [text_box(ids, "no-group", TEXT_BOX, [[("HHHH", "<a:grpFill/>", 120)]], insets=TEXT_INSETS)]

    cases.append(("text-group-none", no_group, {}))
    return cases


SHADOW_BOX = (380, 200, 200, 150)


def shadow_slides():
    def outer(kind):
        common = 'blurRad="0" dist="381000" dir="2700000" rotWithShape="0"'
        if kind == "scaled":
            return f'<a:outerShdw {common} sx="60000" sy="60000" algn="tl"><a:srgbClr val="00B050"/></a:outerShdw>'
        if kind == "skewed":
            return f'<a:outerShdw {common} kx="1200000" algn="b"><a:srgbClr val="00B050"/></a:outerShdw>'
        return f'<a:outerShdw {common}><a:srgbClr val="00B050"/></a:outerShdw>'

    def preset(n):
        return f'<a:prstShdw prst="shdw{n}" dist="254000" dir="8100000"><a:srgbClr val="0070C0"/></a:prstShdw>'

    cases = []
    for name, effects in [
        ("shadow-preset3", preset(3)),
        ("shadow-outer-scaled", outer("scaled")),
        ("shadow-preset3-outer-scaled", outer("scaled") + preset(3)),
        ("shadow-preset9-outer-scaled", outer("scaled") + preset(9)),
        ("shadow-preset10-outer-skewed", outer("skewed") + preset(10)),
        ("shadow-preset4-outer-skewed", outer("skewed") + preset(4)),
        ("shadow-preset3-outer-plain", outer("plain") + preset(3)),
    ]:
        def build(ids, rid, effects=effects, name=name):
            return [rect(ids, name, SHADOW_BOX, RED, effects=f"<a:effectLst>{effects}</a:effectLst>")]

        cases.append((name, build, {"box": SHADOW_BOX}))
    return cases


def overlay(fill, blend="over"):
    return f'<a:effectLst><a:fillOverlay blend="{blend}">{fill}</a:fillOverlay></a:effectLst>'


OVERLAY_BOX = (380, 260, 200, 150)


def overlay_slides():
    group_box = (300, 200, 360, 270)

    def in_group(fill, gfill, blend="over"):
        def build(ids, rid):
            return [group(ids, "group", group_box, gfill,
                          [rect(ids, "frame", group_box, "<a:noFill/>",
                                line='<a:ln w="3175"><a:solidFill><a:srgbClr val="BFBFBF"/></a:solidFill></a:ln>'),
                           rect(ids, "overlaid", OVERLAY_BOX, RED, effects=overlay(fill, blend))])]

        return build

    def alone(fill, blend="over", base=RED):
        def build(ids, rid):
            return [rect(ids, "overlaid", OVERLAY_BOX, base, effects=overlay(fill.replace("RID", rid), blend))]

        return build

    return [
        ("overlay-group-solid-over", in_group("<a:grpFill/>", GREEN), {"box": OVERLAY_BOX}),
        ("overlay-group-solid-mult", in_group("<a:grpFill/>", GREEN, "mult"), {"box": OVERLAY_BOX}),
        ("overlay-group-gradient", in_group("<a:grpFill/>", GRAD, "mult"), {"box": OVERLAY_BOX}),
        ("overlay-group-none", alone("<a:grpFill/>"), {"box": OVERLAY_BOX}),
        ("overlay-no-fill", alone("<a:noFill/>"), {"box": OVERLAY_BOX}),
        ("overlay-pattern-bare", alone(CHECK_BARE), {"box": OVERLAY_BOX}),
        ("overlay-pattern-bare-white", alone(CHECK_BARE, base=solid("FFFFFF")), {"box": OVERLAY_BOX}),
        ("overlay-pattern-bg-only", alone(CHECK_BG_ONLY, base=solid("FFFFFF")), {"box": OVERLAY_BOX}),
        ("overlay-pattern-fg-only", alone(CHECK_FG_ONLY, base=solid("FFFFFF")), {"box": OVERLAY_BOX}),
        ("overlay-picture-no-blip",
         alone('<a:blipFill rotWithShape="1"><a:stretch><a:fillRect/></a:stretch></a:blipFill>'),
         {"box": OVERLAY_BOX}),
        ("shape-pattern-bare", lambda ids, rid: [rect(ids, "bare", OVERLAY_BOX, CHECK_BARE)],
         {"box": OVERLAY_BOX}),
        ("shape-pattern-bg-only", lambda ids, rid: [rect(ids, "bg-only", OVERLAY_BOX, CHECK_BG_ONLY)],
         {"box": OVERLAY_BOX}),
        ("shape-pattern-fg-only", lambda ids, rid: [rect(ids, "fg-only", OVERLAY_BOX, CHECK_FG_ONLY)],
         {"box": OVERLAY_BOX}),
    ]


def dangling_slides():
    return [
        ("overlay-picture-dangling",
         lambda ids, rid: [rect(ids, "overlaid", OVERLAY_BOX, RED,
                                effects=overlay(picture("rId99")))],
         {"box": OVERLAY_BOX}),
        ("text-picture-dangling",
         lambda ids, rid: [text_box(ids, "dangling", TEXT_BOX, [[("HHHH", picture("rId99"), 120)]],
                                    insets=TEXT_INSETS)],
         {"box": TEXT_BOX}),
    ]


def write(out, deck, cases, manifest):
    prs = Presentation()
    prs.slide_width = Emu(9144000)
    prs.slide_height = Emu(6858000)
    picture_bytes = coded(256)
    tile_bytes = coded(64)
    for case, build, notes in cases:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        bytes_ = tile_bytes if case.endswith("tile") else picture_bytes
        _, rid = slide.part.get_or_add_image_part(io.BytesIO(bytes_))
        tree = slide.shapes._spTree
        ids = Ids()
        for xml in build(ids, rid):
            tree.append(etree.fromstring(xml))
        manifest.append({"deck": deck, "case": case, **notes})
    prs.save(os.path.join(out, f"{deck}.pptx"))


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    manifest = []
    write(out, "text-fills", text_fill_slides(), manifest)
    write(out, "preset-shadows", shadow_slides(), manifest)
    write(out, "fill-overlays", overlay_slides(), manifest)
    write(out, "overlay-dangling", dangling_slides(), manifest)
    with open(os.path.join(out, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
