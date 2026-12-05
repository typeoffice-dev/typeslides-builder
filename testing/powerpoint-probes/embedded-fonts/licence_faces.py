"""Makes the faces of the embedded-fonts probe's licence and Japanese decks from the app font set.

Usage: python3 -I licence_faces.py <app font set dir> <out dir>

<out dir> receives:

- `SGLicence-<hex>.ttf`: Carlito Regular (SIL Open Font License 1.1) renamed `SG Licence <hex>`, its
  OS/2 fsType set to the value `<hex>` names: each bit of 0x00FF alone, two permissions together
  (0x000A, 0x000C, 0x0006) and the subsetting and bitmap bits alone (0x0100, 0x0200), so a
  subset or a refusal tells which bits PowerPoint reads as a licence;
- `SGJapanese.ttf`: Noto Sans CJK JP Regular (SIL Open Font License 1.1) cut to the characters of
  `JAPANESE` and printable ASCII, its outlines turned quadratic so it is a `glyf` face PowerPoint
  subsets, renamed `SG Japanese`, its code page bits the Japanese (JIS) one alone, so PowerPoint
  reads it as a face of the Shift JIS character set.
"""

import os
import sys

from fontTools import subset
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

SRC, OUT = sys.argv[1], sys.argv[2]
FS_TYPES = [0x0000, 0x0001, 0x0002, 0x0004, 0x0008, 0x0010, 0x0020, 0x0040, 0x0080,
            0x0006, 0x000A, 0x000C, 0x0100, 0x0200]
# Every character a Japanese face's subset may gain besides the deck's: era names, date and time
# words, weekdays and numerals, and characters no date or number uses (猫 犬 空 海 桜), which no
# rule should add.
JAPANESE = (
    "昭和平成令大正明治元年月日時分秒曜午後前上下火水木金土"
    "〇一二三四五六七八九十百千万亍零"
    "猫犬空海桜"
    "あいうえおかきくけこアイウエオテスト"
)
ASCII = "".join(chr(c) for c in range(0x20, 0x7F))


def rename(font, family):
    name = font["name"]
    postscript = family.replace(" ", "")
    for nid in (16, 17, 21, 22):
        name.removeNames(nameID=nid)
    for nid, text in {1: family, 2: "Regular", 3: f"{postscript};typeslides-probe", 4: family, 6: postscript}.items():
        name.removeNames(nameID=nid)
        name.setName(text, nid, 3, 1, 0x409)
        name.setName(text, nid, 1, 0, 0)


def licence_faces():
    for fs_type in FS_TYPES:
        font = TTFont(os.path.join(SRC, "Carlito-Regular.ttf"))
        tag = f"{fs_type:04X}"
        rename(font, f"SG Licence {tag}")
        font["OS/2"].fsType = fs_type
        font.save(os.path.join(OUT, f"SGLicence-{tag}.ttf"))


def japanese_face():
    font = TTFont(os.path.join(SRC, "NotoSansCJKjp-Regular.otf"))
    options = subset.Options()
    options.name_IDs = ["*"]
    options.layout_features = []
    options.notdef_outline = True
    sub = subset.Subsetter(options)
    sub.populate(text=ASCII + JAPANESE)
    sub.subset(font)
    order = font.getGlyphOrder()
    glyphs = font.getGlyphSet()
    quadratic = {}
    for g in order:
        pen = TTGlyphPen(glyphs)
        glyphs[g].draw(Cu2QuPen(pen, 1.0, reverse_direction=True))
        quadratic[g] = pen.glyph()
    upm = font["head"].unitsPerEm
    builder = FontBuilder(upm, isTTF=True)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap(font.getBestCmap())
    builder.setupGlyf(quadratic)
    builder.setupHorizontalMetrics(dict(font["hmtx"].metrics))
    hhea = font["hhea"]
    builder.setupHorizontalHeader(ascent=hhea.ascent, descent=hhea.descent)
    os2 = font["OS/2"]
    builder.setupOS2(
        sTypoAscender=os2.sTypoAscender, sTypoDescender=os2.sTypoDescender, sTypoLineGap=os2.sTypoLineGap,
        usWinAscent=os2.usWinAscent, usWinDescent=os2.usWinDescent, fsType=0,
        ulCodePageRange1=1 << 17, ulCodePageRange2=0,
        ulUnicodeRange1=os2.ulUnicodeRange1, ulUnicodeRange2=os2.ulUnicodeRange2,
        ulUnicodeRange3=os2.ulUnicodeRange3, ulUnicodeRange4=os2.ulUnicodeRange4,
        panose=os2.panose, achVendID="SGPR",
    )
    builder.setupNameTable({"familyName": "SG Japanese", "styleName": "Regular"})
    builder.setupPost()
    out = builder.font
    rename(out, "SG Japanese")
    out.save(os.path.join(OUT, "SGJapanese.ttf"))


os.makedirs(OUT, exist_ok=True)
licence_faces()
japanese_face()
