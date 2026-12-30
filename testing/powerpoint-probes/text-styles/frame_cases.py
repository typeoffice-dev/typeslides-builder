"""The words of a SmartArt and of a locked canvas, under styles that state a look or are missing."""

import re

from notes_cases import NOTED
from pptx_deck import read_package, rectangle, replace_element, write_package
from style_parts import FULL, LONG, OTHER, dressed, wrapped
from title_cases import PAIRS

DRAWING = "ppt/diagrams/drawing1.xml"
DATA = "ppt/diagrams/data1.xml"
CANVAS = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
SLIDE_RELS = "ppt/slides/_rels/slide1.xml.rels"
# The words of the SmartArt's nodes, by those of the base deck.
LAID = {"President": "internationalization documentation", "VP – HR": "unmistakable characteristics",
        "VP - Marketing": LONG, "Manager 1": "a representative misunderstanding"}


def broken(levels):
    """`levels`, each letting a Latin word break at any character."""
    return re.sub(r"(<a:lvl\dpPr )", r'\1latinLnBrk="1" ', levels)


def paragraph(said, letters="", properties=""):
    return f'<a:p>{properties}<a:r><a:rPr lang="en-US"{letters}/><a:t>{said}</a:t></a:r></a:p>'


def styled(default, other):
    """The base deck, whose presentation and master state the styles `default` and `other`, `tx1` in green."""
    files = read_package(NOTED)
    replace_element(files, "ppt/presentation.xml", "p:defaultTextStyle", wrapped("p:defaultTextStyle", default))
    replace_element(files, "ppt/slideMasters/slideMaster1.xml", "p:otherStyle", wrapped("p:otherStyle", other))
    replace_element(files, "ppt/theme/theme1.xml", "a:dk1", '<a:dk1><a:srgbClr val="00AA00"/></a:dk1>')
    return files


# A default text style and an other style that state a look each, both letting words break, and neither.
STYLES = (("stated", broken(FULL), broken(OTHER)), ("none", None, None))


def diagram(out):
    """A SmartArt with long words and without its drawing part, which PowerPoint lays out anew."""
    for name, default, other in STYLES:
        files = styled(default, other)
        data = files[DATA].decode()
        for said, words in LAID.items():
            assert f"<a:t>{said}</a:t>" in data, said
            data = data.replace(f"<a:t>{said}</a:t>", f"<a:t>{words}</a:t>")
        files[DATA] = data.encode()
        related, count = re.subn(r'<Relationship [^>]*diagramDrawing"[^>]*/>', "", files[SLIDE_RELS].decode())
        assert count == 1
        files[SLIDE_RELS] = related.encode()
        del files[DRAWING]
        types = files["[Content_Types].xml"].decode()
        files["[Content_Types].xml"] = re.sub(rf'<Override PartName="/{DRAWING}"[^>]*/>', "", types).encode()
        write_package(out / f"diagram-{name}.pptx", files)


def in_canvas(ident, place, paragraphs):
    """An outlined rectangle of a locked canvas at `place`, a column and a row, whose words are `paragraphs`."""
    column, row = place
    return (f'<a:sp><a:nvSpPr><a:cNvPr id="{ident}" name="R{ident}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
            f"{rectangle(column * 2400000, row * 900000, 2280000, 820000)}<a:noFill/>"
            '<a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln></a:spPr><a:txSp><a:txBody>'
            f'<a:bodyPr wrap="square" anchor="t"/><a:lstStyle/>{paragraphs}</a:txBody><a:useSpRect/></a:txSp></a:sp>')


def canvas(out):
    """Shapes of a locked canvas that state nothing, levels, long words and kerning pairs."""
    levels = "".join(paragraph(f"level {i + 1}", properties=f'<a:pPr lvl="{i}"/>') for i in range(3))
    held = (paragraph("says nothing"), levels, paragraph(LONG, ' sz="2000"'), paragraph(PAIRS, ' sz="2000"'))
    shapes = "".join(in_canvas(10 + i, (i % 2, i // 2), words) for i, words in enumerate(held))
    size = '<a:ext cx="4680000" cy="1720000"/>'
    group = (f'<a:xfrm><a:off x="0" y="0"/>{size}<a:chOff x="0" y="0"/>{size.replace("a:ext", "a:chExt")}</a:xfrm>')
    frame = ('<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="40" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
             f'</p:nvGraphicFramePr><p:xfrm><a:off x="600000" y="600000"/>{size}</p:xfrm><a:graphic>'
             f'<a:graphicData uri="{CANVAS}"><lc:lockedCanvas xmlns:lc="{CANVAS}"><a:nvGrpSpPr>'
             '<a:cNvPr id="0" name=""/>'
             f"<a:cNvGrpSpPr/></a:nvGrpSpPr><a:grpSpPr>{group}</a:grpSpPr>{shapes}</lc:lockedCanvas></a:graphicData>"
             "</a:graphic></p:graphicFrame>")
    for name, default, other in STYLES:
        deck = dressed(other, default)
        deck.slide(7, frame)
        deck.save(out, f"canvas-{name}")
