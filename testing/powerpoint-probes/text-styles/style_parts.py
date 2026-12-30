"""Text styles that each have a look of their own, and the shapes and tables whose words take them."""

from pptx_deck import A, MASTER_C, Deck, background, colours, fonts, formats, rectangle

# The IDs of the built-in table styles `No Style, No Grid` and `Medium Style 2, Accent 1`.
PLAIN = "{2D5ABB26-0587-4C30-8999-92F81FD0307C}"
MEDIUM = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"

# Words that break inside a narrow box only where a break inside a word is allowed.
LONG = "documentation of unmistakable characteristics"

COURIER = '<a:latin typeface="Courier New"/>'
IMPACT = '<a:latin typeface="Impact"/>'


def slot(name):
    return f'<a:solidFill><a:schemeClr val="{name}"/></a:solidFill>'


def level(number, paragraph="", letters="", inside=""):
    return f'<a:lvl{number}pPr {paragraph}><a:defRPr {letters}>{inside}</a:defRPr></a:lvl{number}pPr>'


# The master's other style: italic, at the right, in accent 2 and Courier New, a size to a level.
OTHER = "".join(level(i, f'marL="{(i - 1) * 228600}" algn="r"', f'sz="{1500 - 100 * i}" i="1"',
                      slot("accent2") + COURIER) for i in (1, 2, 3))
# The default text style: bold, underlined, centred, in accent 3 and Impact, a size to a level.
FULL = "".join(level(i, f'marL="{(i - 1) * 300000}" algn="ctr"', f'sz="{1000 - 100 * i}" b="1" u="sng"',
                     slot("accent3") + IMPACT) for i in (1, 2, 3))


def wrapped(tag, inside):
    """The element of a text style holding `inside`; None leaves the element out."""
    return "" if inside is None else f"<{tag}>{inside}</{tag}>"


def themed_deck():
    deck = Deck()
    deck.theme(colours("M", MASTER_C, "00AA00"), fonts("M", "Georgia"), formats("M"), pictured="master")
    return deck


def dressed(other, default):
    """A deck whose master states the other style `other` and whose presentation states `default`, with an empty
    layout 7; None leaves the element out."""
    deck = themed_deck()
    deck.master("", background(1001, "bg1"))
    deck.layout(7, "")
    deck.restyle("ppt/slideMasters/slideMaster1.xml", "p:otherStyle", wrapped("p:otherStyle", other))
    deck.restyle("ppt/presentation.xml", "p:defaultTextStyle", wrapped("p:defaultTextStyle", default))
    return deck


def shape(ident, x, y, said, width=2600000, height=500000):
    """An outlined rectangle whose words say what it is."""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{said[:20]}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'{rectangle(x, y, width, height)}<a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/>'
            '</a:solidFill></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/>'
            f'<a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')


def table_frame(ident, name, x, y, width, height, table):
    return (f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{ident}" name="{name}"/><p:cNvGraphicFramePr>'
            '<a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
            f'<p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></p:xfrm>'
            f'<a:graphic><a:graphicData uri="{A.replace("/main", "/table")}"><a:tbl>{table}</a:tbl>'
            "</a:graphicData></a:graphic></p:graphicFrame>")


def cells(ident, x, y, style, said, width=2600000):
    """A table of one column in the table style `style`: a cell with a paragraph of level 1, one with level 2."""
    def row(text, number):
        indented = f'<a:pPr lvl="{number}"/>' if number else ""
        return (f'<a:tr h="450000"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p>{indented}'
                f'<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc></a:tr>')

    named = f"<a:tblPr><a:tableStyleId>{style}</a:tableStyleId></a:tblPr>" if style else "<a:tblPr/>"
    table = f'{named}<a:tblGrid><a:gridCol w="{width}"/></a:tblGrid>{row(said, 0)}{row(said + " 2", 1)}'
    return table_frame(ident, f"table {ident}", x, y, width, 900000, table)
