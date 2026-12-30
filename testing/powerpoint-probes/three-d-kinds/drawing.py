"""The pieces the decks of this probe are drawn with: elements of a slide, their fills, lines, scenes
and 3-D formats, and the three test pictures. Lengths are in pixels at 96 dpi unless a name says EMU."""

import os
import sys
from xml.sax.saxutils import quoteattr

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import png  # noqa: E402

PX = 9525
# A cell of the grid the cases stand in, and the element inside it.
CELL = (320, 240)
BOX = (60, 50, 200, 140)
PALETTE = ("000000", "555555", "808080", "AAAAAA", "FFFFFF", "C00000", "00B050", "4472C4")
PICTURE = (400, 280)


def rgb(hex6):
    return tuple(int(hex6[i:i + 2], 16) for i in (0, 2, 4))


def blocks():
    """8 by 7 blocks of the palette, every edge of the picture holding seven of its colours or more."""
    w, h = PICTURE
    return png(w, h, lambda x, y: rgb(PALETTE[(x * 8 // w + 3 * (y * 7 // h)) % 8]))


def rings():
    """Rings 4 px wide on the slide, black and white in turn from the edge inward, the third red and the
    sixth green, so that a point of the band tells how far from the picture's edge it was taken."""
    w, h = PICTURE

    def at(x, y):
        k = min(x, w - 1 - x, y, h - 1 - y) // 8
        return {2: (255, 0, 0), 5: (0, 176, 80)}.get(k, (255,) * 3 if k % 2 else (0,) * 3)
    return png(w, h, at)


def clear():
    """Four quarters: opaque red, the same half clear, nothing at all, opaque blue."""
    w, h = PICTURE

    def at(x, y):
        left, top = x < w // 2, y < h // 2
        if top:
            return (*rgb("C04040"), 255 if left else 128)
        return (0, 0, 0, 0) if left else (*rgb("4472C4"), 255)
    return png(w, h, at, clear=True)


def columns():
    """Columns 1.5 px wide on a shape 240 px wide, their hues going round red, yellow, green, cyan, blue
    and magenta, so that the order in which a row meets them tells where each point of it was taken."""
    hues = [rgb(hex6) for hex6 in ("FF0000", "FFFF00", "00FF00", "00FFFF", "0000FF", "FF00FF")]
    return png(960, 40, lambda x, y: hues[x // 6 % 6])


PICTURES = {"blocks": blocks, "rings": rings, "clear": clear, "columns": columns}


def solid(hex6, inner=""):
    return f'<a:solidFill><a:srgbClr val="{hex6}">{inner}</a:srgbClr></a:solidFill>'


def gradient(first="C00000", last="4472C4", path=False):
    way = '<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>' if path else '<a:lin ang="0" scaled="0"/>'
    return (f'<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="{first}"/></a:gs>'
            f'<a:gs pos="100000"><a:srgbClr val="{last}"/></a:gs></a:gsLst>{way}</a:gradFill>')


def pattern():
    return ('<a:pattFill prst="wdUpDiag"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr>'
            '<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>')


STRETCH = "<a:stretch><a:fillRect/></a:stretch>"


def blip(picture="blocks", effects="", crop="", place=STRETCH, tag="a:blipFill", attrs=""):
    """A picture fill; `crop` holds the attributes of `a:srcRect`."""
    crop = f"<a:srcRect {crop}/>" if crop else ""
    return f'<{tag}{attrs}><a:blip r:embed="{picture}">{effects}</a:blip>{crop}{place}</{tag}>'


def line(width_emu, fill=None, attrs="", inner=""):
    return f'<a:ln w="{width_emu}"{attrs}>{fill or solid("C00000")}{inner}</a:ln>'


NO_LINE = "<a:ln><a:noFill/></a:ln>"


def scene(camera="orthographicFront", rig="threePt", rot=None, fov=None, turn=None):
    """A scene; `rot` is the camera's (latitude, longitude, revolution) in degrees, `turn` the rig's."""
    def rotation(r):
        return f'<a:rot lat="{r[0] * 60000}" lon="{r[1] * 60000}" rev="{r[2] * 60000}"/>' if r else ""
    lens = f' fov="{fov}"' if fov else ""
    return (f'<a:scene3d><a:camera prst="{camera}"{lens}>{rotation(rot)}</a:camera>'
            f'<a:lightRig rig="{rig}" dir="t">{rotation(turn)}</a:lightRig></a:scene3d>')


def solid_format(depth=0, bevel=None, back=None, contour=0, material=None, side=None, edge="FF0000", z=0):
    """`a:sp3d`, lengths in EMU; a bevel is (width, height) or (width, height, preset)."""
    attrs = f' z="{z}"' if z else ""
    attrs += f' extrusionH="{depth}"' if depth else ""
    attrs += f' contourW="{contour}"' if contour else ""
    attrs += f' prstMaterial="{material}"' if material else ""
    inner = ""
    for tag, b in (("bevelT", bevel), ("bevelB", back)):
        if b:
            preset = f' prst="{b[2]}"' if len(b) > 2 else ""
            inner += f'<a:{tag} w="{b[0]}" h="{b[1]}"{preset}/>'
    inner += f'<a:extrusionClr><a:srgbClr val="{side}"/></a:extrusionClr>' if side else ""
    inner += f'<a:contourClr><a:srgbClr val="{edge}"/></a:contourClr>' if contour else ""
    return f"<a:sp3d{attrs}>{inner}</a:sp3d>"


def transform(box, rot=0, flips="", tag="a:xfrm", child=False):
    x, y, w, h = (round(v * PX) for v in box)
    turned = f' rot="{rot * 60000}"' if rot else ""
    inner = f'<a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/>' if child else ""
    return f'<{tag}{turned}{flips}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>{inner}</{tag}>'


def preset(name, guides=""):
    """The geometry `name`, or `name` itself where it is a geometry already."""
    if name.startswith("<"):
        return name
    return f'<a:prstGeom prst="{name}"><a:avLst>{guides}</a:avLst></a:prstGeom>'


def polygon(points, size):
    """A closed outline through `points` in a space of `size`, in place of a preset's."""
    way = "".join(f'<a:{"lnTo" if k else "moveTo"}><a:pt x="{round(x * 100)}" y="{round(y * 100)}"/></a:{"lnTo" if k else "moveTo"}>'
                  for k, (x, y) in enumerate(points))
    return (f'<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>'
            f'<a:path w="{size[0] * 100}" h="{size[1] * 100}">{way}<a:close/></a:path></a:pathLst></a:custGeom>')


def guide(name, value):
    return f'<a:gd name="{name}" fmla="val {value}"/>'


def style(effect):
    """References to no line and no fill, and to the effect style `effect`."""
    colour = '<a:schemeClr val="accent2"/>'
    return (f'<p:style><a:lnRef idx="0">{colour}</a:lnRef><a:fillRef idx="0">{colour}</a:fillRef>'
            f'<a:effectRef idx="{effect}">{colour}</a:effectRef><a:fontRef idx="minor">{colour}</a:fontRef></p:style>')


class Drawer:
    """Elements at one place of a slide, each with an id of its own. An element takes the box of its
    cell unless it states one relative to the cell's corner."""

    def __init__(self):
        self.last = 1

    def named(self, name):
        self.last += 1
        return f'<p:cNvPr id="{self.last}" name={quoteattr(name)}/>'

    def pic(self, name, at, fill=None, geom="rect", guides="", behind="", ln="", effects="", three_d="",
            rot=0, flips="", styled="", box=BOX):
        fill = fill or blip(tag="p:blipFill")
        return (f'<p:pic><p:nvPicPr>{self.named(name)}<p:cNvPicPr/><p:nvPr/></p:nvPicPr>{fill}<p:spPr>'
                f'{transform(moved(box, at), rot, flips)}{preset(geom, guides)}{behind}{ln}{effects}{three_d}</p:spPr>{styled}</p:pic>')

    def sp(self, name, at, fill=None, geom="rect", guides="", ln=NO_LINE, effects="", three_d="", rot=0,
           flips="", styled="", box=BOX):
        fill = fill or solid("808080")
        return (f'<p:sp><p:nvSpPr>{self.named(name)}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
                f'{transform(moved(box, at), rot, flips)}{preset(geom, guides)}{fill}{ln}{effects}{three_d}</p:spPr>{styled}</p:sp>')

    def cxn(self, name, at, ln, geom="line", guides="", effects="", three_d="", rot=0, flips="", styled="",
            box=BOX):
        return (f'<p:cxnSp><p:nvCxnSpPr>{self.named(name)}<p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>'
                f'{transform(moved(box, at), rot, flips)}{preset(geom, guides)}{ln}{effects}{three_d}</p:spPr>{styled}</p:cxnSp>')

    def group(self, name, at, children, three_d, rot=0, flips="", box=BOX):
        named = self.named(name)
        return (f'<p:grpSp><p:nvGrpSpPr>{named}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
                f'{transform(moved(box, at), rot, flips, child=True)}{three_d}</p:grpSpPr>{"".join(children)}</p:grpSp>')


def moved(box, at):
    return (box[0] + at[0], box[1] + at[1], box[2], box[3])
