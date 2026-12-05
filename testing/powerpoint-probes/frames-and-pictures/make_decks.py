"""Writes the frames-and-pictures probe decks into <out dir>, with manifest.json naming each slide's
deck, case and box.

Every slide is 960 x 720 px (10 x 7.5 in) on white and holds one case in BOX unless the case says
otherwise. Colours are chosen so a region's colours tell what PowerPoint drew: a fallback picture
is solid magenta (FF00FF), a 3D model's stored raster solid green (00B050), the model itself blue.

- blip-xfrm / blip-xfrm-stripped: a coded picture (red carries x, green y) with `a:xfrm` inside
  `a:blip` (scale, skew, offset, scale with greyscale), and the same deck without the `a:xfrm`.
- svg: pictures whose `asvg:svgBlip` is an SVG and whose `a:blip` is the magenta fallback: a plain
  rectangle, a blur (a primitive the display list carries), turbulence, diffuse and specular
  lighting, a displacement map, a convolution, a tile, primitives in two colour spaces, and text in
  Arial, Calibri and a family no machine has.
- svg-fonts: SVG text in each family list a case names: a missing family, none, the generic
  families (`sans-serif`, `serif`, `monospace`, `cursive`, `fantasy`, `system-ui`, and lists
  naming one after a missing or before an installed family), and named faces a generic family
  may stand for.
- svg-filters: the primitives PowerPoint draws apart from the SVG definition, one parameter changed
  per slide (SVG_FILTER_CASES): specular lighting alone, diffuse lighting from a point light,
  displacement by a one-colour flood, and tiles at fractional subregions.
- svg-maps: an edge displaced by a one-colour flood at opacities 0.05 to 1 in both colour spaces,
  for how PowerPoint stores a translucent map, and a flood moved by fractional raster pixels.
- svg-blurs: an edge blurred by 48 to 200 raster pixels of deviation, for the shape of a large
  blur.
- svg-boxes: the blurred picture of `svg` in boxes of other sizes, for the size of the raster
  PowerPoint draws an SVG picture into.
- emf-plus: EMF+ only metafiles (no EMF drawing records) whose one image object is a 16 x 16
  bitmap of four colour quadrants (red, green, blue, yellow) at 1, 4 and 8 bits per pixel through a
  palette, and at 24 and 32 bits per pixel, each drawn over the whole frame.
- jpeg: the same 64 x 64 coded picture written by `cjpeg` (libjpeg-turbo 3) as baseline,
  progressive, arithmetic, progressive arithmetic, lossless, 12-bit and 12-bit lossless JPEGs.
- frames: graphic frames of content no reader knows: an unknown element in an `mc:Choice` that
  requires a namespace PowerPoint knows (`a14`), beside a magenta `mc:Fallback` picture; the same in
  an `mc:Choice` requiring an unknown namespace; a locked canvas (`lc:lockedCanvas`) holding a red
  rectangle.
- frame-unknown-bare: an unknown element in a graphic frame with no `mc:AlternateContent`, in a
  deck of its own since PowerPoint may ask to repair it.
- model3d: an `am3d:model3d` frame (a blue cube, a glTF binary part) whose stored raster is green,
  in an `mc:Choice` beside a magenta `mc:Fallback` picture; and the same frame with no raster.

Needs `cjpeg` from libjpeg-turbo 3 on the path, and Pillow.

Usage: python3 -I make_decks.py <out dir>
"""

import io
import json
import os
import struct
import subprocess
import sys
import tempfile
import zipfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The base deck's masters, as emf-pen uses them.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"

EMU_PER_PX = 9525
BOX = (180, 120, 600, 450)
MODEL3D_REL = "http://schemas.microsoft.com/office/2017/06/relationships/model3d"
DEFAULTS = {
    "png": "image/png",
    "jpeg": "image/jpeg",
    "svg": "image/svg+xml",
    "emf": "image/x-emf",
    "glb": "model/gltf.binary",
}

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" '
    'xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" '
    'xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" '
    'xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main"'
)
PROBE_NS = "urn:typeslides:probe"


def emu(v):
    return round(v * EMU_PER_PX)


def xfrm(box, tag="a:xfrm"):
    x, y, w, h = (emu(v) for v in box)
    return f'<{tag}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></{tag}>'


def slide_xml(shapes, ignorable=""):
    attr = f' mc:Ignorable="{ignorable}"' if ignorable else ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}{attr}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        "<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"
        + "".join(shapes)
        + "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def png(image):
    out = io.BytesIO()
    image.save(out, format="PNG", dpi=(96, 96))
    return out.getvalue()


def solid_png(rgb, side=16):
    return png(Image.new("RGB", (side, side), rgb))


def coded(side):
    image = Image.new("RGB", (side, side))
    for x in range(side):
        for y in range(side):
            image.putpixel((x, y), (round(255 * x / (side - 1)), round(255 * y / (side - 1)), 0))
    return image


def picture(pid, name, blip, box=BOX, fill_extra=""):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{pid}" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f"<p:blipFill>{blip}{fill_extra}<a:stretch><a:fillRect/></a:stretch></p:blipFill>"
        f'<p:spPr>{xfrm(box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def layout_rels(*more):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"), *more)


# -- blip-xfrm ---------------------------------------------------------------------------------

BLIP_XFRM_CASES = [
    ("plain", ""),
    ("scale", '<a:xfrm sx="50000" sy="50000"/>'),
    ("skew", '<a:xfrm kx="1200000" ky="-600000"/>'),
    ("offset", '<a:xfrm tx="571500" ty="381000"/>'),
    ("grey-scaled", '<a:grayscl/><a:xfrm sx="70000" sy="140000" tx="381000"/>'),
]


def blip_xfrm_slides(strip):
    slides, cases = [], []
    picture_bytes = png(coded(256))
    for name, inner in BLIP_XFRM_CASES:
        if strip:
            inner = inner.replace(inner[inner.find("<a:xfrm"):], "") if "<a:xfrm" in inner else inner
        blip = f'<a:blip r:embed="rIdPicture">{inner}</a:blip>'
        rels = layout_rels(("rIdPicture", IMAGE_REL, "../media/coded.png"))
        slides.append(Slide(slide_xml([picture(2, name, blip)]), rels, {"coded.png": picture_bytes}))
        cases.append({"case": name, "box": BOX})
    return slides, cases


# -- svg ---------------------------------------------------------------------------------------

SVG_HEAD = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="150" viewBox="0 0 200 150">'
SVG_CASES = {
    "plain": '<rect x="20" y="20" width="160" height="110" fill="#0070C0"/>',
    "blur": '<filter id="f"><feGaussianBlur stdDeviation="6"/></filter>'
    '<rect x="20" y="20" width="160" height="110" fill="#0070C0" filter="url(#f)"/>',
    "turbulence": '<filter id="f" x="0" y="0" width="1" height="1">'
    '<feTurbulence type="turbulence" baseFrequency="0.05" numOctaves="2" seed="3"/></filter>'
    '<rect x="20" y="20" width="160" height="110" fill="#0070C0" filter="url(#f)"/>',
    "diffuse": '<filter id="f"><feGaussianBlur in="SourceAlpha" stdDeviation="4" result="b"/>'
    '<feDiffuseLighting in="b" surfaceScale="5" diffuseConstant="1" lighting-color="#FFC000">'
    '<feDistantLight azimuth="45" elevation="45"/></feDiffuseLighting></filter>'
    '<rect x="20" y="20" width="160" height="110" fill="#0070C0" filter="url(#f)"/>',
    "specular": '<filter id="f"><feGaussianBlur in="SourceAlpha" stdDeviation="4" result="b"/>'
    '<feSpecularLighting in="b" surfaceScale="5" specularConstant="1" specularExponent="20" '
    'lighting-color="#FFFFFF" result="s"><fePointLight x="60" y="40" z="80"/></feSpecularLighting>'
    '<feComposite in="s" in2="SourceAlpha" operator="in" result="t"/>'
    '<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="t"/></feMerge></filter>'
    '<rect x="20" y="20" width="160" height="110" fill="#0070C0" filter="url(#f)"/>',
    "displacement": '<filter id="f" x="0" y="0" width="1" height="1">'
    '<feTurbulence type="fractalNoise" baseFrequency="0.03" numOctaves="1" seed="5" result="n"/>'
    '<feDisplacementMap in="SourceGraphic" in2="n" scale="30" xChannelSelector="R" '
    'yChannelSelector="G"/></filter>'
    '<g filter="url(#f)"><rect x="0" y="0" width="200" height="150" fill="#FFFFFF"/>'
    + "".join(f'<rect x="{x}" y="0" width="10" height="150" fill="#0070C0"/>' for x in range(0, 200, 20))
    + "</g>",
    "convolve": '<filter id="f"><feConvolveMatrix order="3" kernelMatrix="-1 -1 -1 -1 8 -1 -1 -1 -1" '
    'preserveAlpha="true"/></filter>'
    '<g filter="url(#f)"><rect x="20" y="20" width="160" height="110" fill="#0070C0"/>'
    '<circle cx="100" cy="75" r="40" fill="#FFC000"/></g>',
    "tile": '<filter id="f" x="0" y="0" width="1" height="1">'
    '<feFlood flood-color="#0070C0" x="20" y="20" width="20" height="20" result="a"/>'
    '<feOffset in="a" dx="10" dy="10" x="20" y="20" width="40" height="40" result="b"/>'
    '<feTile in="b"/></filter>'
    '<rect x="0" y="0" width="200" height="150" fill="#FFC000" filter="url(#f)"/>',
    "two-spaces": '<filter id="f" x="-0.2" y="-0.2" width="1.4" height="1.4">'
    '<feGaussianBlur stdDeviation="8" color-interpolation-filters="linearRGB" result="b"/>'
    '<feColorMatrix in="b" type="hueRotate" values="90" color-interpolation-filters="sRGB"/></filter>'
    '<rect x="30" y="30" width="140" height="90" fill="#0070C0" filter="url(#f)"/>',
    "text-arial": '<text x="20" y="100" font-family="Arial" font-size="72" fill="#0070C0">Hg</text>',
    "text-calibri": '<text x="20" y="100" font-family="Calibri" font-size="72" fill="#0070C0">Hg</text>',
    "text-missing": '<text x="20" y="100" font-family="NoSuchFace" font-size="72" '
    'fill="#0070C0">Hg</text>',
}

# The filter primitives PowerPoint draws apart from the SVG definition, one parameter changed per
# slide: specular lighting alone (no merge) over a blurred alpha, a flat surface and a distant
# light; diffuse lighting from the same point light; displacement by a flood of one colour (a
# uniform shift) in either colour space and half transparent; tiles at fractional subregions.
SVG_CASES_DISPLACEMENT_SRGB = SVG_CASES["displacement"].replace(
    'yChannelSelector="G"/>', 'yChannelSelector="G" color-interpolation-filters="sRGB"/>')
SPEC_BLUR = '<feGaussianBlur in="SourceAlpha" stdDeviation="4" result="b"/>'
SPEC_RECT = '<rect x="20" y="20" width="160" height="110" fill="#0070C0" filter="url(#f)"/>'


def spec(light='<fePointLight x="60" y="40" z="80"/>', attrs="", surface=SPEC_BLUR, src="b",
         colour="#FFFFFF"):
    lit = {"surfaceScale": "5", "specularConstant": "1", "specularExponent": "20"}
    lit.update(dict(a.split("=", 1) for a in attrs.split()) if attrs else {})
    stated = " ".join(f'{k}="{v.strip(chr(34))}"' for k, v in lit.items())
    return (f'<filter id="f">{surface}<feSpecularLighting in="{src}" {stated} '
            f'lighting-color="{colour}">{light}</feSpecularLighting></filter>' + SPEC_RECT)


def red_flat(attrs="", light='<fePointLight x="60" y="40" z="80"/>'):
    """Specular lighting of a flat surface in red: over the white slide its green channel is
    255 times one less the result's alpha, its red the colour."""
    return spec(light=light, attrs=attrs, surface="", src="SourceAlpha", colour="#FF0000")


def diffuse_flat(attrs="", light='<fePointLight x="60" y="40" z="80"/>', surface_scale=5):
    return (f'<filter id="f"><feDiffuseLighting in="SourceAlpha" surfaceScale="{surface_scale}" '
            f'diffuseConstant="1" lighting-color="#FFFFFF" {attrs}>{light}</feDiffuseLighting>'
            '</filter>' + SPEC_RECT)


def flood_displacement(colour, attrs="", opacity="1", scale="30"):
    return ('<filter id="f" x="0" y="0" width="1" height="1">'
            f'<feFlood flood-color="{colour}" flood-opacity="{opacity}" result="m"/>'
            f'<feDisplacementMap in="SourceGraphic" in2="m" scale="{scale}" xChannelSelector="R" '
            f'yChannelSelector="G" {attrs}/></filter>'
            '<g filter="url(#f)"><rect x="0" y="0" width="200" height="150" fill="#FFFFFF"/>'
            + "".join(f'<rect x="{x}" y="20" width="10" height="110" fill="#0070C0"/>'
                      for x in range(20, 180, 20))
            + "</g>")


def tile(x, y, w, h, dx, dy):
    return ('<filter id="f" x="0" y="0" width="1" height="1">'
            f'<feFlood flood-color="#0070C0" x="{x}" y="{y}" width="{w}" height="{h}" result="a"/>'
            f'<feOffset in="a" dx="{dx}" dy="{dy}" x="{x}" y="{y}" width="{2 * w}" height="{2 * h}" '
            'result="b"/><feTile in="b"/></filter>'
            '<rect x="0" y="0" width="200" height="150" fill="#FFC000" filter="url(#f)"/>')


SVG_FILTER_CASES = {
    "spec-raw": spec(),
    "spec-exp1": spec(attrs='specularExponent="1"'),
    "spec-exp5": spec(attrs='specularExponent="5"'),
    "spec-exp40": spec(attrs='specularExponent="40"'),
    "spec-ss1": spec(attrs='surfaceScale="1"'),
    "spec-ss10": spec(attrs='surfaceScale="10"'),
    "spec-const05": spec(attrs='specularConstant="0.5"'),
    "spec-const2": spec(attrs='specularConstant="2"'),
    "spec-z40": spec(light='<fePointLight x="60" y="40" z="40"/>'),
    "spec-z160": spec(light='<fePointLight x="60" y="40" z="160"/>'),
    "spec-srgb": spec(attrs='color-interpolation-filters="sRGB"'),
    "spec-distant": spec(light='<feDistantLight azimuth="45" elevation="45"/>'),
    "spec-flat": spec(surface="", src="SourceAlpha"),
    "spec-flat-exp1": spec(attrs='specularExponent="1"', surface="", src="SourceAlpha"),
    "spec-flat-srgb": spec(attrs='color-interpolation-filters="sRGB"', surface="",
                           src="SourceAlpha"),
    "diffuse-point": '<filter id="f">' + SPEC_BLUR
    + '<feDiffuseLighting in="b" surfaceScale="5" diffuseConstant="1" lighting-color="#FFFFFF">'
    '<fePointLight x="60" y="40" z="80"/></feDiffuseLighting></filter>' + SPEC_RECT,
    "disp-flood": flood_displacement("#C08040"),
    "disp-flood-srgb": flood_displacement("#C08040", 'color-interpolation-filters="sRGB"'),
    "disp-flood-half": flood_displacement("#C08040", opacity="0.5"),
    "disp-flood-scale60": flood_displacement("#C08040", scale="60"),
    "disp-flood-dark": flood_displacement("#402080"),
    "disp-turb-srgb": SVG_CASES_DISPLACEMENT_SRGB,
    "tile-frac": tile(20.3, 20.3, 20.2, 20.2, 10, 10),
    "tile-small": tile(10, 10, 7, 7, 3.5, 3.5),
    "tile-offset": tile(25, 15, 20, 20, 0, 0),
    "red-flat": red_flat(),
    "red-flat-exp1": red_flat('specularExponent="1"'),
    "red-flat-exp5": red_flat('specularExponent="5"'),
    "red-flat-exp40": red_flat('specularExponent="40"'),
    "red-flat-z40": red_flat(light='<fePointLight x="60" y="40" z="40"/>'),
    "red-flat-z160": red_flat(light='<fePointLight x="60" y="40" z="160"/>'),
    "red-flat-const05": red_flat('specularConstant="0.5"'),
    "red-flat-srgb": red_flat('color-interpolation-filters="sRGB"'),
    "red-flat-srgb-exp1": red_flat('specularExponent="1" color-interpolation-filters="sRGB"'),
    "red-flat-ss20": red_flat('surfaceScale="20"'),
    "red-flat-distant": red_flat(light='<feDistantLight azimuth="45" elevation="60"/>'),
    "red-blur": spec(colour="#FF0000"),
    "red-blur-srgb": spec(attrs='color-interpolation-filters="sRGB"', colour="#FF0000"),
    "diffuse-flat-srgb": diffuse_flat('color-interpolation-filters="sRGB"'),
    "diffuse-flat-srgb-z40": diffuse_flat('color-interpolation-filters="sRGB"',
                                          '<fePointLight x="60" y="40" z="40"/>'),
    "diffuse-flat-srgb-ss20": diffuse_flat('color-interpolation-filters="sRGB"', surface_scale=20),
    "disp-flood-q1": flood_displacement("#C08040", opacity="0.25"),
    "disp-flood-q3": flood_displacement("#C08040", opacity="0.75"),
    "disp-flood-half-srgb": flood_displacement("#C08040", 'color-interpolation-filters="sRGB"',
                                               opacity="0.5"),
    "disp-flood-half-white": flood_displacement("#FFFFFF", opacity="0.5"),
    "disp-flood-half-black": flood_displacement("#000000", opacity="0.5"),
    "noise-fractal": SVG_CASES["displacement"].split("<feDisplacementMap")[0]
    + '</filter><rect x="0" y="0" width="200" height="150" fill="#FFFFFF" filter="url(#f)"/>',
    "noise-fractal-srgb": SVG_CASES["displacement"].split("<feDisplacementMap")[0].replace(
        'result="n"', 'result="n" color-interpolation-filters="sRGB"')
    + '</filter><rect x="0" y="0" width="200" height="150" fill="#FFFFFF" filter="url(#f)"/>',
}



def edge_displacement(red, opacity, space=""):
    """An edge at x 100 displaced by a flood of `red` (green and blue 0x80) at `opacity`, scale
    200: the edge lands at 100 less 200 times (the map's red less 0.5), so one 8-bit level of the
    map is 7.4 raster pixels."""
    return ('<filter id="f" x="0" y="0" width="1" height="1">'
            f'<feFlood flood-color="#{red:02X}8080" flood-opacity="{opacity}" result="m"/>'
            f'<feDisplacementMap in="SourceGraphic" in2="m" scale="200" xChannelSelector="R" '
            f'yChannelSelector="A" {space}/></filter>'
            '<g filter="url(#f)"><rect x="0" y="0" width="200" height="150" fill="#FFFFFF"/>'
            '<rect x="0" y="0" width="100" height="150" fill="#0070C0"/></g>')


def offset_only(dx):
    """A flood from x 10, 7 wide, moved by `dx`."""
    return ('<filter id="f" x="0" y="0" width="1" height="1">'
            '<feFlood flood-color="#0070C0" x="10" y="10" width="7" height="7" result="a"/>'
            f'<feOffset in="a" dx="{dx}" dy="{dx}"/></filter>'
            '<rect x="0" y="0" width="200" height="150" fill="#FFC000" filter="url(#f)"/>')


def noise_part(matrix):
    """The displacement probe's fractal noise (linearRGB) with one of its channels shown opaque
    in grey through an sRGB colour matrix."""
    noise = SVG_CASES["displacement"].split("<feDisplacementMap")[0]
    return (noise + f'<feColorMatrix in="n" type="matrix" values="{matrix}" '
            'color-interpolation-filters="sRGB"/></filter>'
            '<rect x="0" y="0" width="200" height="150" fill="#FFFFFF" filter="url(#f)"/>')


def grey_of(channel):
    row = " ".join("1" if i == channel else "0" for i in range(4)) + " 0"
    return f"{row} {row} {row} 0 0 0 0 1"


NOISE_PARTS = {"red": grey_of(0), "green": grey_of(1), "alpha": grey_of(3)}

OPACITIES = [round(0.05 * i, 2) for i in range(1, 21)]
SVG_MAP_CASES = {
    **{f"edge-lin-{o}": edge_displacement(0xC0, o) for o in OPACITIES},
    **{f"edge-srgb-{o}": edge_displacement(0xC0, o, 'color-interpolation-filters="sRGB"')
       for o in OPACITIES},
    **{f"edge-lin-90-{o}": edge_displacement(0x90, o) for o in OPACITIES[1::2]},
    **{f"edge-srgb-90-{o}": edge_displacement(0x90, o, 'color-interpolation-filters="sRGB"')
       for o in OPACITIES[1::2]},
    **{f"offset-{f}": offset_only(round((32 + f) / 9.375, 4)) for f in (0.1, 0.3, 0.5, 0.7, 0.9)},
    **{f"noise-{part}": noise_part(matrix) for part, matrix in NOISE_PARTS.items()},
}



def edge_blur(px):
    """An edge at x 100 (blue to its right) blurred by `px` raster pixels of deviation (9.375 a
    unit), in a filter region of the whole picture."""
    return ('<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="200" height="150">'
            f'<feGaussianBlur stdDeviation="{round(px / 9.375, 4)}"/></filter>'
            '<rect x="100" y="0" width="100" height="150" fill="#0070C0" filter="url(#f)"/>')


SVG_BLUR_CASES = {f"blur-{px}px": edge_blur(px) for px in (48, 75, 100, 150, 200)}

SVG_FONT_CASES = {
    "missing": 'font-family="NoSuchFace"',
    "none": "",
    "sans-serif": 'font-family="sans-serif"',
    "serif": 'font-family="serif"',
    "helvetica": 'font-family="Helvetica"',
    "arial": 'font-family="Arial"',
    "times": 'font-family="Times New Roman"',
    "missing-then-calibri": "font-family=\"NoSuchFace, Calibri\"",
    "monospace": 'font-family="monospace"',
    "cursive": 'font-family="cursive"',
    "fantasy": 'font-family="fantasy"',
    "system-ui": 'font-family="system-ui"',
    "missing-then-monospace": 'font-family="NoSuchFace, monospace"',
    "system-ui-then-calibri": 'font-family="system-ui, Calibri"',
    "courier-new": 'font-family="Courier New"',
    "courier": 'font-family="Courier"',
    "menlo": 'font-family="Menlo"',
    "monaco": 'font-family="Monaco"',
    "comic-sans": 'font-family="Comic Sans MS"',
    "apple-chancery": 'font-family="Apple Chancery"',
    "papyrus": 'font-family="Papyrus"',
    "impact": 'font-family="Impact"',
    "gabriola": 'font-family="Gabriola"',
    "helvetica-neue": 'font-family="Helvetica Neue"',
    "lucida-grande": 'font-family="Lucida Grande"',
}
SVG_EXT = '<a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}">' \
    '<asvg:svgBlip r:embed="{rid}"/></a:ext></a:extLst>'


def svg_slides(table=None, prefix="probe"):
    slides, cases = [], []
    magenta = solid_png((255, 0, 255))
    for i, (name, body) in enumerate((table or SVG_CASES).items()):
        media = f"{prefix}{i + 1}.svg"
        svg = (SVG_HEAD + body + "</svg>").encode()
        blip = f'<a:blip r:embed="rIdFallback">{SVG_EXT.format(rid="rIdSvg")}</a:blip>'
        rels = layout_rels(
            ("rIdFallback", IMAGE_REL, "../media/magenta.png"),
            ("rIdSvg", IMAGE_REL, f"../media/{media}"),
        )
        slides.append(Slide(slide_xml([picture(2, name, blip)]), rels,
                            {"magenta.png": magenta, media: svg}))
        cases.append({"case": name, "box": BOX, "svg": SVG_HEAD + body + "</svg>"})
    return slides, cases


def svg_font_slides():
    slides, cases = [], []
    magenta = solid_png((255, 0, 255))
    for i, (name, family) in enumerate(SVG_FONT_CASES.items()):
        media = f"font{i + 1}.svg"
        body = f'<text x="10" y="100" {family} font-size="64" fill="#0070C0">Hamburgefonts</text>'
        svg = '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="150" viewBox="0 0 600 150">'
        svg += body + "</svg>"
        blip = f'<a:blip r:embed="rIdFallback">{SVG_EXT.format(rid="rIdSvg")}</a:blip>'
        rels = layout_rels(
            ("rIdFallback", IMAGE_REL, "../media/magenta.png"),
            ("rIdSvg", IMAGE_REL, f"../media/{media}"),
        )
        box = (60, 240, 840, 210)
        slides.append(Slide(slide_xml([picture(2, name, blip, box)]), rels,
                            {"magenta.png": magenta, media: svg.encode()}))
        cases.append({"case": name, "box": box, "svg": svg})
    return slides, cases


# The filtered picture drawn in boxes of other sizes, for the size of the raster PowerPoint
# embeds for a filtered SVG picture.
SVG_BOXES = {
    "blur-333x251": (180, 120, 333, 251),
    "blur-100x77": (180, 120, 100, 77),
    "blur-601x450": (180, 120, 601, 450),
}


def svg_box_slides():
    slides, cases = [], []
    magenta = solid_png((255, 0, 255))
    svg = SVG_HEAD + SVG_CASES["blur"] + "</svg>"
    for name, box in SVG_BOXES.items():
        blip = f'<a:blip r:embed="rIdFallback">{SVG_EXT.format(rid="rIdSvg")}</a:blip>'
        rels = layout_rels(
            ("rIdFallback", IMAGE_REL, "../media/magenta.png"),
            ("rIdSvg", IMAGE_REL, "../media/box.svg"),
        )
        slides.append(Slide(slide_xml([picture(2, name, blip, box)]), rels,
                            {"magenta.png": magenta, "box.svg": svg.encode()}))
        cases.append({"case": name, "box": box, "svg": svg})
    return slides, cases


# -- emf-plus ----------------------------------------------------------------------------------

QUADRANTS = [(255, 0, 0), (0, 176, 80), (0, 112, 192), (255, 192, 0)]
SIDE = 16
# PixelFormat values ([MS-EMFPLUS] 2.1.1.25).
FORMATS = {
    "1bpp-indexed": (0x00030101, 1),
    "4bpp-indexed": (0x00030402, 4),
    "8bpp-indexed": (0x00030803, 8),
    "24bpp": (0x00021808, 24),
    "32bpp-argb": (0x0026200A, 32),
}


def quadrant(x, y):
    return (1 if x >= SIDE // 2 else 0) + (2 if y >= SIDE // 2 else 0)


def bitmap_pixels(bits):
    """Rows top-down, each padded to four bytes: palette indices for an indexed format (the
    1-bit picture shows quadrants 0 and 1 only, red and green), BGR or BGRA otherwise."""
    rows = []
    for y in range(SIDE):
        if bits in (1, 4, 8):
            indices = [quadrant(x, y) % (2 if bits == 1 else 4) for x in range(SIDE)]
            per_byte = 8 // bits
            row = bytearray()
            for start in range(0, SIDE, per_byte):
                value = 0
                for k, index in enumerate(indices[start:start + per_byte]):
                    value |= index << (8 - bits * (k + 1))
                row.append(value)
        else:
            row = bytearray()
            for x in range(SIDE):
                r, g, b = QUADRANTS[quadrant(x, y)]
                row += bytes([b, g, r] + ([255] if bits == 32 else []))
        while len(row) % 4:
            row.append(0)
        rows.append(bytes(row))
    return len(rows[0]), b"".join(rows)


def plus_record(kind, flags, data):
    return struct.pack("<HHII", kind, flags, 12 + len(data), len(data)) + data


def emf_plus_metafile(fmt):
    pixel_format, bits = FORMATS[fmt]
    stride, pixels = bitmap_pixels(bits)
    palette = b""
    if bits in (1, 4, 8):
        entries = QUADRANTS[:2] if bits == 1 else QUADRANTS
        palette = struct.pack("<II", 0, len(entries)) + b"".join(
            struct.pack("<I", 0xFF000000 | (r << 16) | (g << 8) | b) for r, g, b in entries
        )
    image = struct.pack("<II", 0xDBC01002, 1) + struct.pack(
        "<iiiII", SIDE, SIDE, stride, pixel_format, 0
    ) + palette + pixels
    device = 200
    stream = b"".join([
        plus_record(0x4001, 0, struct.pack("<IIII", 0xDBC01002, 1, 96, 96)),
        plus_record(0x4030, 2, struct.pack("<f", 1.0)),  # SetPageTransform: UnitPixel
        plus_record(0x4008, (5 << 8) | 0, image),  # Object: Image, id 0
        plus_record(0x401A, 0, struct.pack("<II4f4f", 0xFFFFFFFF, 2, 0, 0, SIDE, SIDE,
                                           0, 0, device, device)),  # DrawImage
        plus_record(0x4002, 0, b""),
    ])
    while len(stream) % 4:
        stream += b"\0"
    comment = struct.pack("<III", 70, 12 + 4 + len(stream), 4 + len(stream)) + b"EMF+" + stream
    eof = struct.pack("<IIIII", 14, 20, 0, 16, 20)
    body = comment + eof
    millimetres = 53
    frame = round(device / 96 * 2540)
    size = 88 + len(body)
    header = struct.pack(
        "<II4i4iIIIIHHIII2i2i",
        1, 88,
        0, 0, device - 1, device - 1,
        0, 0, frame, frame,
        0x464D4520, 0x10000, size, 3, 1, 0, 0, 0, 0,
        device, device, millimetres, millimetres,
    )
    return header + body


def indexed_metafile(bits, side, index_of, style=0, entries=None):
    """An EMF+ only metafile drawing one `side` x `side` indexed bitmap whose pixel (x, y) is
    palette index `index_of(x, y)`, its palette `entries` (ARGB; by default every index is
    magenta, so a drawn palette shows magenta) under PaletteStyleFlags `style`."""
    pixel_format = {1: 0x00030101, 4: 0x00030402, 8: 0x00030803}[bits]
    count = 1 << bits
    entries = entries if entries is not None else [0xFFFF00FF] * count
    rows = []
    per_byte = 8 // bits
    for y in range(side):
        row = bytearray()
        for start in range(0, side, per_byte):
            value = 0
            for k in range(per_byte):
                if start + k < side:
                    value |= index_of(start + k, y) << (8 - bits * (k + 1))
            row.append(value)
        while len(row) % 4:
            row.append(0)
        rows.append(bytes(row))
    palette = struct.pack("<II", style, len(entries)) + b"".join(struct.pack("<I", e) for e in entries)
    image = struct.pack("<II", 0xDBC01002, 1) + struct.pack(
        "<iiiII", side, side, len(rows[0]), pixel_format, 0
    ) + palette + b"".join(rows)
    return wrap_plus(image, side)


def wrap_plus(image, side):
    device = 200
    stream = b"".join([
        plus_record(0x4001, 0, struct.pack("<IIII", 0xDBC01002, 1, 96, 96)),
        plus_record(0x4030, 2, struct.pack("<f", 1.0)),
        plus_record(0x4008, (5 << 8) | 0, image),
        plus_record(0x401A, 0, struct.pack("<II4f4f", 0xFFFFFFFF, 2, 0, 0, side, side,
                                           0, 0, device, device)),
        plus_record(0x4002, 0, b""),
    ])
    while len(stream) % 4:
        stream += b"\0"
    comment = struct.pack("<III", 70, 12 + 4 + len(stream), 4 + len(stream)) + b"EMF+" + stream
    eof = struct.pack("<IIIII", 14, 20, 0, 16, 20)
    body = comment + eof
    frame = round(device / 96 * 2540)
    header = struct.pack(
        "<II4i4iIIIIHHIII2i2i",
        1, 88, 0, 0, device - 1, device - 1, 0, 0, frame, frame,
        0x464D4520, 0x10000, 88 + len(body), 3, 1, 0, 0, 0, 0,
        device, device, 53, 53,
    )
    return header + body


EMF_PALETTE_CASES = {
    # Every index once, row-major: the fixed palette PowerPoint draws indices through.
    "8bpp-every-index": (8, 16, lambda x, y: 16 * y + x, 0, None),
    "4bpp-every-index": (4, 4, lambda x, y: 4 * y + x, 0, None),
    "1bpp-every-index": (1, 2, lambda x, y: x, 0, None),
    # The same with the palette's style stating alpha, and stating greyscale.
    "8bpp-has-alpha": (8, 16, lambda x, y: 16 * y + x, 1, None),
    "8bpp-greyscale": (8, 16, lambda x, y: 16 * y + x, 2, None),
    # Indices 16 to 39, which the fixed palette leaves out, over a red rectangle.
    "8bpp-reserved-over-red": (8, 16, lambda x, y: 16 + (16 * y + x) % 24, 0, None),
    # A palette of four entries only.
    "8bpp-short-palette": (8, 16, lambda x, y: 16 * y + x, 0, [0xFFFF00FF] * 4),
}


def emf_palette_slides():
    slides, cases = [], []
    box = (280, 160, 400, 400)
    for i, (name, (bits, side, index_of, style, entries)) in enumerate(EMF_PALETTE_CASES.items()):
        media = f"palette{i + 1}.emf"
        rels = layout_rels(("rIdMetafile", IMAGE_REL, f"../media/{media}"))
        emf = indexed_metafile(bits, side, index_of, style, entries)
        shapes = [picture(3, name, '<a:blip r:embed="rIdMetafile"/>', box)]
        if name.endswith("over-red"):
            shapes.insert(0, '<p:sp><p:nvSpPr><p:cNvPr id="2" name="red"/><p:cNvSpPr/><p:nvPr/>'
                          f'</p:nvSpPr><p:spPr>{xfrm(box)}<a:prstGeom prst="rect"><a:avLst/>'
                          '</a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'
                          '<a:ln><a:noFill/></a:ln></p:spPr></p:sp>')
        slides.append(Slide(slide_xml(shapes), rels, {media: emf}))
        cases.append({"case": name, "box": box, "side": side})
    return slides, cases


def emf_plus_slides():
    slides, cases = [], []
    for i, fmt in enumerate(FORMATS):
        media = f"plus{i + 1}.emf"
        blip = '<a:blip r:embed="rIdMetafile"/>'
        rels = layout_rels(("rIdMetafile", IMAGE_REL, f"../media/{media}"))
        box = (280, 160, 400, 400)
        slides.append(Slide(slide_xml([picture(2, fmt, blip, box)]), rels,
                            {media: emf_plus_metafile(fmt)}))
        cases.append({"case": fmt, "box": box})
    return slides, cases


# -- jpeg --------------------------------------------------------------------------------------

JPEG_CASES = {
    "baseline": [],
    "progressive": ["-progressive"],
    "arithmetic": ["-arithmetic"],
    "progressive-arithmetic": ["-arithmetic", "-progressive"],
    "lossless": ["-lossless", "1"],
    "12-bit": ["-precision", "12"],
    "12-bit-lossless": ["-precision", "12", "-lossless", "1"],
}


def jpeg_bytes(args):
    image = Image.new("RGB", (64, 64))
    for x in range(64):
        for y in range(64):
            image.putpixel((x, y), (x * 4, y * 4, 128))
    with tempfile.TemporaryDirectory() as tmp:
        source = os.path.join(tmp, "in.ppm")
        image.save(source)
        return subprocess.run(["cjpeg", *args, source], check=True, capture_output=True).stdout


def jpeg_slides():
    slides, cases = [], []
    for i, (name, args) in enumerate(JPEG_CASES.items()):
        media = f"probe{i + 1}.jpeg"
        blip = '<a:blip r:embed="rIdPicture"/>'
        rels = layout_rels(("rIdPicture", IMAGE_REL, f"../media/{media}"))
        slides.append(Slide(slide_xml([picture(2, name, blip)]), rels, {media: jpeg_bytes(args)}))
        cases.append({"case": name, "box": BOX, "cjpeg": args})
    return slides, cases


# -- frames ------------------------------------------------------------------------------------


def frame(fid, name, uri, content, box=BOX):
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{fid}" name="{name}"/>'
        "<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"
        f"{xfrm(box, 'p:xfrm')}<a:graphic><a:graphicData uri=\"{uri}\">{content}</a:graphicData>"
        "</a:graphic></p:graphicFrame>"
    )


def fallback_picture(pid):
    return picture(pid, "fallback", '<a:blip r:embed="rIdFallback"/>')


def alternate(requires, choice, fallback, declare=""):
    return (
        f'<mc:AlternateContent><mc:Choice {declare}Requires="{requires}">{choice}</mc:Choice>'
        f"<mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"
    )


UNKNOWN = f'<sgp:thing xmlns:sgp="{PROBE_NS}" colour="0070C0"/>'


CANVAS_URI = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"


def canvas_rect(sid, name, box, colour):
    return (
        f'<a:sp><a:nvSpPr><a:cNvPr id="{sid}" name="{name}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
        f'{xfrm(box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:spPr></a:sp>'
    )


def canvas(child_extent, shapes):
    """A locked canvas whose group box is the frame's size, its child space `child_extent` (px)."""
    cw, ch = child_extent
    return (
        f'<lc:lockedCanvas xmlns:lc="{CANVAS_URI}">'
        '<a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/></a:nvGrpSpPr>'
        f'<a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{emu(600)}" cy="{emu(450)}"/>'
        f'<a:chOff x="0" y="0"/><a:chExt cx="{emu(cw)}" cy="{emu(ch)}"/></a:xfrm></a:grpSpPr>'
        + "".join(shapes)
        + "</lc:lockedCanvas>"
    )


def frames_slides():
    magenta = solid_png((255, 0, 255))
    rels = layout_rels(("rIdFallback", IMAGE_REL, "../media/magenta.png"))
    one = [canvas_rect(2, "red", (100, 75, 400, 300), "FF0000")]
    two = [canvas_rect(2, "red", (100, 100, 200, 150), "FF0000"),
           canvas_rect(3, "blue", (400, 300, 150, 100), "0070C0")]
    specs = [
        ("unknown-in-known-choice",
         alternate("a14", frame(2, "unknown", PROBE_NS, UNKNOWN), fallback_picture(3))),
        ("unknown-choice",
         alternate("sgp", frame(2, "unknown", PROBE_NS, UNKNOWN), fallback_picture(3),
                   declare=f'xmlns:sgp="{PROBE_NS}" ')),
        # One shape, the group's child space its own box.
        ("locked-canvas", frame(2, "canvas", CANVAS_URI, canvas((600, 450), one))),
        # Two shapes apart, the child space the group's box, then twice it.
        ("locked-canvas-two", frame(2, "canvas", CANVAS_URI, canvas((600, 450), two))),
        ("locked-canvas-scaled", frame(2, "canvas", CANVAS_URI, canvas((1200, 900), two))),
    ]
    return {
        f"frame-{name}": ([Slide(slide_xml([shape]), rels, {"magenta.png": magenta})],
                          [{"case": name, "box": BOX}])
        for name, shape in specs
    }


def bare_slides():
    rels = layout_rels()
    return ([Slide(slide_xml([frame(2, "unknown", PROBE_NS, UNKNOWN)]), rels)],
            [{"case": "unknown-bare", "box": BOX}])


# -- model3d -----------------------------------------------------------------------------------


def cube_glb():
    """A glTF 2.0 binary of a cube 1 m on a side, centred, blue, unlit by nothing it needs."""
    faces = [
        ((1, 0, 0), [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)]),
        ((-1, 0, 0), [(-1, -1, 1), (-1, 1, 1), (-1, 1, -1), (-1, -1, -1)]),
        ((0, 1, 0), [(-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)]),
        ((0, -1, 0), [(-1, -1, 1), (-1, -1, -1), (1, -1, -1), (1, -1, 1)]),
        ((0, 0, 1), [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)]),
        ((0, 0, -1), [(1, -1, -1), (-1, -1, -1), (-1, 1, -1), (1, 1, -1)]),
    ]
    positions, normals, indices = b"", b"", b""
    for f, (normal, corners) in enumerate(faces):
        for c in corners:
            positions += struct.pack("<3f", *(0.5 * v for v in c))
            normals += struct.pack("<3f", *normal)
        base = 4 * f
        indices += struct.pack("<6H", base, base + 1, base + 2, base, base + 2, base + 3)
    binary = positions + normals + indices
    while len(binary) % 4:
        binary += b"\0"
    gltf = {
        "asset": {"version": "2.0", "generator": "typeslides probe"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2,
                                    "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [0.0, 0.16, 0.53, 1.0],
                                                "metallicFactor": 0.0, "roughnessFactor": 1.0}}],
        "buffers": [{"byteLength": len(binary)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": len(positions), "target": 34962},
            {"buffer": 0, "byteOffset": len(positions), "byteLength": len(normals), "target": 34962},
            {"buffer": 0, "byteOffset": len(positions) + len(normals), "byteLength": len(indices),
             "target": 34963},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 24, "type": "VEC3",
             "min": [-0.5, -0.5, -0.5], "max": [0.5, 0.5, 0.5]},
            {"bufferView": 1, "componentType": 5126, "count": 24, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": 36, "type": "SCALAR"},
        ],
    }
    text = json.dumps(gltf, separators=(",", ":")).encode()
    while len(text) % 4:
        text += b" "
    chunks = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(binary), b"BIN\0") + binary
    return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks


def model3d(raster):
    x, y, w, h = (emu(v) for v in BOX)
    raster_xml = (
        '<am3d:raster rName="Office3DRenderer" rVer="16.0.8326"><am3d:blip r:embed="rIdRaster"/>'
        "</am3d:raster>" if raster else ""
    )
    return (
        '<am3d:model3d r:embed="rIdModel">'
        f'<am3d:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr>'
        '<am3d:camera><am3d:pos x="0" y="0" z="68000000"/><am3d:up dx="0" dy="36000000" dz="0"/>'
        '<am3d:lookAt x="0" y="0" z="0"/><am3d:perspective fov="2700000"/></am3d:camera>'
        '<am3d:trans><am3d:meterPerModelUnit n="25000000" d="1000000"/>'
        '<am3d:preTrans dx="0" dy="0" dz="0"/><am3d:scale><am3d:sx n="1000000" d="1000000"/>'
        '<am3d:sy n="1000000" d="1000000"/><am3d:sz n="1000000" d="1000000"/></am3d:scale>'
        '<am3d:rot ax="1800000" ay="2700000" az="0"/><am3d:postTrans dx="0" dy="0" dz="0"/>'
        f"</am3d:trans>{raster_xml}"
        f'<am3d:objViewport viewportSz="{min(w, h)}"/>'
        '<am3d:ambientLight><am3d:clr><a:scrgbClr r="50000" g="50000" b="50000"/></am3d:clr>'
        '<am3d:illuminance n="500000" d="1000000"/></am3d:ambientLight>'
        '<am3d:ptLight rad="0"><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>'
        '<am3d:intensity n="9765625" d="1000000"/><am3d:pos x="21959998" y="70920001" z="16344003"/>'
        "</am3d:ptLight></am3d:model3d>"
    )


def model3d_slides():
    glb = cube_glb()
    media = {"magenta.png": solid_png((255, 0, 255)), "raster.png": solid_png((0, 176, 80), 64),
             "cube.glb": glb}
    slides, cases = [], []
    for name, raster in (("model3d-raster", True), ("model3d-no-raster", False)):
        rels = layout_rels(
            ("rIdFallback", IMAGE_REL, "../media/magenta.png"),
            ("rIdRaster", IMAGE_REL, "../media/raster.png"),
            ("rIdModel", MODEL3D_REL, "../media/cube.glb"),
        )
        shape = alternate(
            "am3d",
            frame(2, "3D Model", "http://schemas.microsoft.com/office/drawing/2017/model3d",
                  model3d(raster)),
            fallback_picture(3),
        )
        slides.append(Slide(slide_xml([shape]), rels, media))
        cases.append({"case": name, "box": BOX})
    return slides, cases


# -- writing -----------------------------------------------------------------------------------


def add_defaults(path, overrides=None):
    """Adds a `Default` content type for each media extension the base deck lacks, `overrides`
    replacing an entry of DEFAULTS."""
    defaults = {**DEFAULTS, **(overrides or {})}
    with zipfile.ZipFile(path) as zin:
        items = [(item, zin.read(item.filename)) for item in zin.infolist()]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
        for item, data in items:
            if item.filename == "[Content_Types].xml":
                text = data.decode()
                extra = "".join(
                    f'<Default Extension="{ext}" ContentType="{kind}"/>'
                    for ext, kind in defaults.items()
                    if f'Extension="{ext}"' not in text
                )
                start = text.index(">", text.index("<Types")) + 1
                data = (text[:start] + extra + text[start:]).encode()
            zout.writestr(item, data)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    manifest = {}
    decks = {
        "blip-xfrm": blip_xfrm_slides(False),
        "blip-xfrm-stripped": blip_xfrm_slides(True),
        "svg": svg_slides(),
        "emf-plus": emf_plus_slides(),
        "emf-palette": emf_palette_slides(),
        "svg-fonts": svg_font_slides(),
        "svg-boxes": svg_box_slides(),
        "svg-filters": svg_slides(SVG_FILTER_CASES, "filter"),
        "svg-maps": svg_slides(SVG_MAP_CASES, "map"),
        "svg-blurs": svg_slides(SVG_BLUR_CASES, "blur"),
        "jpeg": jpeg_slides(),
        **frames_slides(),
        "frame-unknown-bare": bare_slides(),
        "model3d": model3d_slides(),
        "model3d-gltf-binary": model3d_slides(),
    }
    for deck, (slides, cases) in decks.items():
        # A media part shared by several slides is written once.
        seen = set()
        for slide in slides:
            slide.media = {k: v for k, v in slide.media.items() if k not in seen}
            seen.update(slide.media)
        path = os.path.join(out, f"{deck}.pptx")
        write_deck(deck_at(FIXTURES_COMMIT, BASE), path, slides)
        # The second 3D model deck names its part with the other content type in use.
        add_defaults(path, {"glb": "model/gltf-binary"} if deck == "model3d-gltf-binary" else None)
        manifest[deck] = cases
    with open(os.path.join(out, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
