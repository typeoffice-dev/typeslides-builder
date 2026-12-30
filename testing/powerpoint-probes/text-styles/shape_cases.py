"""Shapes that are no placeholder and the small placeholders, under default text styles that say more or less."""

import re

from pptx_deck import background, rectangle
from style_parts import FULL, OTHER, level, table_frame, themed_deck, wrapped

DEFAULTS = {
    # All of a look, at levels 1 to 3.
    "full": FULL,
    # Some properties of level 1, others of level 2, nothing of level 3.
    "some": level(1, "", 'sz="800" b="1"') + level(2, 'algn="ctr"', 'u="sng"'),
    # `a:defPPr` alone: a style without any level.
    "bare": '<a:defPPr><a:defRPr lang="en-US"/></a:defPPr>',
    "none": None,
}

STYLED = ('<p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef>'
          '<a:fillRef idx="0"><a:schemeClr val="accent2"/></a:fillRef>'
          '<a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>'
          '<a:fontRef idx="minor"><a:schemeClr val="accent1"/></a:fontRef></p:style>')

# The small placeholders: type, the layout's index, x.
SMALL = [("dt", 10, 300000), ("ftr", 11, 3300000), ("sldNum", 12, 6300000)]


def shape(ident, x, y, said, locks="", style="", paragraph=""):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{said}"/><p:cNvSpPr{locks}/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'{rectangle(x, y, 2600000, 500000)}<a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/>'
            f'</a:solidFill></a:ln></p:spPr>{style}<p:txBody><a:bodyPr/><a:lstStyle/><a:p>{paragraph}'
            f'<a:r><a:rPr lang="en-US"/><a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')


def small(ident, kind, idx, x, said, placed=True):
    box = rectangle(x, 6000000, 2400000, 400000) if placed else ""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{kind} {ident}"/><p:cNvSpPr><a:spLocks noGrp="1"/>'
            f'</p:cNvSpPr><p:nvPr><p:ph type="{kind}" sz="quarter" idx="{idx}"/></p:nvPr></p:nvSpPr>'
            f'<p:spPr>{box}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/>'
            f'<a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')


def grouped():
    return ('<p:grpSp><p:nvGrpSpPr><p:cNvPr id="30" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
            '<a:xfrm><a:off x="6300000" y="300000"/><a:ext cx="2600000" cy="500000"/>'
            '<a:chOff x="6300000" y="300000"/><a:chExt cx="2600000" cy="500000"/></a:xfrm></p:grpSpPr>'
            f'{shape(31, 6300000, 300000, "D grouped")}</p:grpSp>')


def one_cell():
    cell = ('<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>G cell</a:t></a:r></a:p>'
            '</a:txBody><a:tcPr/></a:tc>')
    table = f'<a:tblPr/><a:tblGrid><a:gridCol w="2600000"/></a:tblGrid><a:tr h="500000">{cell}</a:tr>'
    return table_frame(40, "table", 300000, 2300000, 2600000, 500000, table)


def deck_of(default):
    deck = themed_deck()
    master = "ppt/slideMasters/slideMaster1.xml"
    deck.restyle(master, "p:otherStyle", wrapped("p:otherStyle", OTHER))
    # The master's own small placeholders give way to ones that state no list style.
    xml = deck.files[master].decode()
    for found in re.findall(r"<p:sp>.*?</p:sp>", xml, flags=re.S):
        if re.search(r'type="(dt|ftr|sldNum)"', found):
            xml = xml.replace(found, "")
    deck.files[master] = xml.encode()
    on_master = "".join(small(70 + k, kind, k + 2, x, f"master {kind}") for k, (kind, _, x) in enumerate(SMALL))
    deck.master(on_master + shape(80, 3300000, 5300000, "on the master"), background(1001, "bg1"))
    on_layout = "".join(small(60 + k, kind, idx, x, f"layout {kind}") for k, (kind, idx, x) in enumerate(SMALL))
    deck.layout(7, on_layout + shape(81, 300000, 5300000, "on the layout"))
    deck.restyle("ppt/presentation.xml", "p:defaultTextStyle", wrapped("p:defaultTextStyle", default))
    deck.slide(7, shape(10, 300000, 300000, "A shape")
               + shape(11, 3300000, 300000, "B text box", locks=' txBox="1"')
               + grouped()
               + shape(12, 300000, 1300000, "C styled", style=STYLED)
               + shape(13, 3300000, 1300000, "E level 2", paragraph='<a:pPr lvl="1"/>')
               + shape(14, 6300000, 1300000, "F level 3", paragraph='<a:pPr lvl="2"/>')
               + one_cell()
               + "".join(small(20 + k, kind, idx, x, f"H {kind}", placed=False)
                         for k, (kind, idx, x) in enumerate(SMALL)))
    return deck


def other(out):
    for name, default in DEFAULTS.items():
        deck_of(default).save(out, f"other-{name}")
