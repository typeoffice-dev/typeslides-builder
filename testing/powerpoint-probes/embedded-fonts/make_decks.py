"""Writes the decks of the embedded-fonts probe: text in faces installed for the probe, nothing
embedded, for PowerPoint to open and save with its 「파일에 글꼴 포함」 setting, so the saved
packages show what PowerPoint embeds.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/cases.json.

A deck named `*-used` states `embedTrueTypeFonts` and `saveSubsetFonts` (「사용된 문자만 포함」),
one named `*-all` only `embedTrueTypeFonts` (「모든 문자 포함」). The faces are those `fonts.py`
makes, installed in ~/Library/Fonts while the probe runs.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# A 720 x 405 pt slide, one empty layout, a master stating no placeholder, Calibri (the base of
# TypeCORE's undrawn-parts probe).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
CASES = {}
USED = ' embedTrueTypeFonts="1" saveSubsetFonts="1"'
ALL = ' embedTrueTypeFonts="1"'


def run(text, face, slots, bold=False, italic=False):
    font = "".join(f'<a:{slot} typeface="{face}"/>' for slot in slots)
    flags = (' b="1"' if bold else "") + (' i="1"' if italic else "")
    return (f'<a:r><a:rPr lang="en-US" sz="3200"{flags}><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
            f'{font}</a:rPr><a:t>{text}</a:t></a:r>')


def text_box(sid, y, runs):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Text {sid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(36, y, 648, 60)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
            f'<p:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p>{"".join(runs)}</a:p></p:txBody></p:sp>')


def deck(name, case, attrs, lines):
    """A deck whose one slide holds a text box per line (a list of runs), its presentation stating
    `attrs` in place of the base deck's saveSubsetFonts."""
    base = deck_at(FIXTURES_COMMIT, BASE)
    pres = zipfile.ZipFile(base).read("ppt/presentation.xml").decode().replace(' saveSubsetFonts="1"', attrs, 1)
    tree = "".join(text_box(2 + i, 40 + 70 * i, runs) for i, runs in enumerate(lines))
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    write_deck(base, os.path.join(OUT, name + ".pptx"), [Slide(slide_xml(tree), layout)],
               {"ppt/presentation.xml": pres.encode()})
    CASES[name] = case


LATIN = ("latin",)
EA = ("latin", "ea")
for mode, attrs in (("used", USED), ("all", ALL)):
    deck(f"crimson-regular-{mode}", f"Crimson Text regular only, {mode}", attrs,
         [[run("Embed Crimson WWW iii", "Crimson Text", LATIN)]])
    deck(f"gowun-{mode}", f"Gowun Dodum, Hangul and Latin, {mode}", attrs,
         [[run("한글 임베드 가나다 Hangul", "Gowun Dodum", EA)]])
    deck(f"cff-{mode}", f"SG Embed CFF (CFF outlines), {mode}", attrs,
         [[run("Cubic Probe", "SG Embed CFF", LATIN)]])
    deck(f"ttc-{mode}", f"SG Embed TTC B (second face of a collection), {mode}", attrs,
         [[run("Collection Probe", "SG Embed TTC B", LATIN)]])
deck("crimson-styles-used", "Crimson Text regular, bold, italic, bold italic, used", USED,
     [[run("Regular ", "Crimson Text", LATIN), run("Bold ", "Crimson Text", LATIN, bold=True),
       run("Italic ", "Crimson Text", LATIN, italic=True),
       run("Both", "Crimson Text", LATIN, bold=True, italic=True)]])
for kind in ("Installable", "Restricted", "Preview", "Editable", "NoSubset", "Bitmap"):
    for mode, attrs in (("used", USED), ("all", ALL)):
        deck(f"fstype-{kind.lower()}-{mode}", f"SG Embed {kind}, {mode}", attrs,
             [[run("Permission Probe", f"SG Embed {kind}", LATIN)]])

# Faces macOS 26 installs, which PowerPoint reads from its start: one per licence and outline
# format these offer (the fsType each states is in the case).
SYSTEM = [
    ("verdana", "Verdana", "TrueType, fsType 8 (editable)", LATIN),
    ("chancery", "Apple Chancery", "TrueType, fsType 0 (installable)", LATIN),
    ("din", "DIN Alternate", "TrueType, fsType 4 (preview and print)", LATIN),
    ("futura", "Futura", "TrueType collection, fsType 6 (preview and print, restricted)", LATIN),
    ("ayuthaya", "Ayuthaya", "TrueType, fsType 2 (restricted)", LATIN),
    ("songti", "Songti SC", "TrueType collection, fsType 2 (restricted)", EA),
    ("signpainter", "SignPainter", "CFF collection, fsType 4 (preview and print)", LATIN),
    ("sdgothic", "Apple SD Gothic Neo", "CFF collection, fsType 8 (editable), Hangul", EA),
    ("notokr", "Noto Sans CJK KR", "CFF OpenType, fsType 0 (installable), Hangul", EA),
    ("ptsans", "PT Sans", "TrueType collection, fsType 0 (installable), no AAT tables", LATIN),
    ("charter", "Charter", "TrueType collection, fsType 4 (preview and print), no AAT tables", LATIN),
    ("stix", "STIX Two Text", "TrueType, fsType 0 (installable), no AAT tables", LATIN),
]
for slug, face, what, slots in SYSTEM:
    text = "한글 임베드 가나다 Hangul" if slots == EA else "Embed WWW iii"
    for mode, attrs in (("used", USED), ("all", ALL)):
        deck(f"sys-{slug}-{mode}", f"{face}: {what}, {mode}", attrs,
             [[run(text, face, slots), run(" Bold", face, slots, bold=True)]])

# The faces `licence_faces.py` makes: Carlito under each OS/2 fsType value, and a Japanese face of
# the Shift JIS character set whose subset shows what PowerPoint adds besides the deck's text.
for fs_type in (0x0000, 0x0001, 0x0002, 0x0004, 0x0008, 0x0010, 0x0020, 0x0040, 0x0080,
                0x0006, 0x000A, 0x000C, 0x0100, 0x0200):
    tag = f"{fs_type:04X}"
    deck(f"licence-{tag.lower()}-used", f"SG Licence {tag}: fsType 0x{tag}, used", USED,
         [[run("Licence Probe", f"SG Licence {tag}", LATIN)]])
deck("japanese-used", "SG Japanese, Shift JIS character set: テスト and ASCII, used", USED,
     [[run("テスト Probe", "SG Japanese", EA)]])

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
