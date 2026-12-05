"""Makes the faces of the embedded-fonts probe from OFL sources with fontTools.

Usage: python3 -I fonts.py <source dir> <out dir>

<source dir> holds Crimson Text (CrimsonText-{Regular,Bold,Italic,BoldItalic}.ttf) and Gowun Dodum
(GowunDodum-Regular.ttf), both from google/fonts under the SIL Open Font License 1.1. <out dir>
receives:

- `SGEmbed-<Kind>.ttf`: Crimson Text Regular renamed `SG Embed <Kind>`, its OS/2 fsType set to the
  permission the name gives (Installable 0, Restricted 2, Preview 4, Editable 8, NoSubset 0x0108,
  Bitmap 0x0208);
- `SGEmbed-CFF.otf`: the same outlines as CFF (cubic) under `SG Embed CFF`;
- `SGEmbed-TTC.ttc`: a collection of `SG Embed TTC A` and `SG Embed TTC B`;
- the four Crimson Text faces and Gowun Dodum as they are.
"""

import os
import shutil
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.ttLib import TTCollection, TTFont

SRC, OUT = sys.argv[1], sys.argv[2]
CRIMSON = os.path.join(SRC, "CrimsonText-Regular.ttf")
FS_TYPES = {
    "Installable": 0x0000,
    "Restricted": 0x0002,
    "Preview": 0x0004,
    "Editable": 0x0008,
    "NoSubset": 0x0108,
    "Bitmap": 0x0208,
}


def rename(font, family, style="Regular"):
    """Names `font` `family` `style` on every platform, dropping typographic names."""
    name = font["name"]
    full = family if style == "Regular" else f"{family} {style}"
    postscript = full.replace(" ", "")
    for nid in (16, 17, 21, 22):
        name.removeNames(nameID=nid)
    for nid, text in {1: family, 2: style, 3: f"{postscript};typeslides-probe", 4: full, 6: postscript}.items():
        name.removeNames(nameID=nid)
        name.setName(text, nid, 3, 1, 0x409)
        name.setName(text, nid, 1, 0, 0)


def cff(src, family):
    """`src`'s outlines as a CFF face named `family`."""
    order = src.getGlyphOrder()
    glyphs = src.getGlyphSet()
    hmtx = src["hmtx"].metrics
    charstrings = {}
    for g in order:
        pen = T2CharStringPen(hmtx[g][0], glyphs)
        glyphs[g].draw(pen)
        charstrings[g] = pen.getCharString()
    upm = src["head"].unitsPerEm
    fb = FontBuilder(upm, isTTF=False)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(src.getBestCmap())
    postscript = family.replace(" ", "")
    fb.setupCFF(postscript, {"FullName": family}, charstrings, {})
    fb.setupHorizontalMetrics({g: hmtx[g] for g in order})
    hhea = src["hhea"]
    fb.setupHorizontalHeader(ascent=hhea.ascent, descent=hhea.descent)
    os2 = src["OS/2"]
    fb.setupOS2(
        sTypoAscender=os2.sTypoAscender,
        sTypoDescender=os2.sTypoDescender,
        sTypoLineGap=os2.sTypoLineGap,
        usWinAscent=os2.usWinAscent,
        usWinDescent=os2.usWinDescent,
        fsType=0,
        achVendID="SGPR",
    )
    fb.setupNameTable({"familyName": family, "styleName": "Regular", "psName": postscript})
    fb.setupPost()
    return fb.font


def main():
    os.makedirs(OUT, exist_ok=True)
    for kind, fs_type in FS_TYPES.items():
        font = TTFont(CRIMSON)
        rename(font, f"SG Embed {kind}")
        font["OS/2"].fsType = fs_type
        font.save(os.path.join(OUT, f"SGEmbed-{kind}.ttf"))
    cff(TTFont(CRIMSON), "SG Embed CFF").save(os.path.join(OUT, "SGEmbed-CFF.otf"))
    collection = TTCollection()
    for member in ("A", "B"):
        font = TTFont(CRIMSON)
        rename(font, f"SG Embed TTC {member}")
        collection.fonts.append(font)
    collection.save(os.path.join(OUT, "SGEmbed-TTC.ttc"))
    for name in ("CrimsonText-Regular", "CrimsonText-Bold", "CrimsonText-Italic",
                 "CrimsonText-BoldItalic", "GowunDodum-Regular"):
        shutil.copy(os.path.join(SRC, f"{name}.ttf"), os.path.join(OUT, f"{name}.ttf"))


main()
