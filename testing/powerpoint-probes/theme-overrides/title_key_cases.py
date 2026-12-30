"""The cases `titles` and `keys`: the words of chart titles, and the fills of legend keys and of series."""

import re

from chart_parts import END_PROPERTIES, add_chart, chart, chart_slide, text_props
from pptx_deck import (DUOTONE, GRADIENT, MASTER_C, SLIDE_C, STRETCH, TILE, Deck, background, colours, fonts, formats)

PLACES = [(200000, 150000), (4600000, 150000), (200000, 3400000), (4600000, 3400000)]
SIZE = (4200000, 3100000)


def titled(text, defaults=True):
    props = "<a:pPr><a:defRPr></a:defRPr></a:pPr>" if defaults else ""
    return (f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p>{props}<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t>'
            '</a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>')


def titles(out):
    """The colour of the words of titles, over themes whose text is not black, in the light and dark chart styles."""
    deck = Deck()
    gradient = GRADIENT.format(first="FFFFFF")
    deck.theme(colours("M", MASTER_C, "884400"), fonts("M", "Georgia"),
               formats("M", second=gradient, third=gradient))
    deck.master("", background(1001, "bg1"))

    def slide_override():
        return deck.over(colours("S", SLIDE_C, "004400"), fonts("S", "Courier New"))

    # Each slide under an override has one of its own: PowerPoint repairs a deck whose slides share one.
    first_override = slide_override()
    second_override = slide_override()
    count = 0

    def part(head, axis_title="", number_style=None, series=3):
        nonlocal count
        count += 1
        xml = chart(title="X", number_style=number_style)
        deleted = '<c:autoTitleDeleted val="0"/>'
        xml = re.sub(rf"<c:title>.*?</c:title>{deleted}", lambda match: head + deleted, xml, count=1, flags=re.S)
        if axis_title:
            for after in ('<c:axPos val="b"/>', "<c:majorGridlines/>"):
                xml = xml.replace(after, after + axis_title)
        if series == 1:
            xml = re.sub(r"(<c:ser>.*?</c:ser>)<c:ser>.*</c:ser>", r"\1", xml, count=1, flags=re.S)
        return add_chart(deck, count, xml)

    from_cell = ('<c:title><c:tx><c:strRef><c:f>S!$F$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0">'
                 '<c:v>from a cell</c:v></c:pt></c:strCache></c:strRef></c:tx><c:overlay val="0"/></c:title>')
    cell_defaults = ('<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>'
                     f'{END_PROPERTIES}</a:p></c:txPr></c:title>')
    celled = from_cell.replace("</c:title>", cell_defaults)
    empty = '<c:title><c:overlay val="0"/></c:title>'

    def shown(targets, over=None):
        chart_slide(deck, targets, PLACES, over, SIZE)

    for number_style, over in ((None, None), (42, None), (None, first_override), (42, second_override)):
        shown([part(titled("defaults"), titled("axis defaults"), number_style),
               part(titled("no defaults", False), titled("axis none", False), number_style),
               part(from_cell, "", number_style),
               part(empty, "", number_style, series=1)], over)
    shown([part(celled), part(celled, "", 42), part(titled("typed one"), "", 42, series=1),
           part(titled("defaults 34"), titled("axis 34"), 34)])
    deck.save(out, "titles")


def keys(out):
    """The keys of legends whose series and points are filled by the theme's formats or by pictures of their own."""
    deck = Deck()
    pictures = formats("M", second=TILE.format(rid="rId1"), third=STRETCH.format(rid="rId1"))
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), pictures, pictured="master")
    deck.master("", background(1001, "bg1"))
    gradient = GRADIENT.format(first="FFFFFF")
    deck.theme(formats("M", second=gradient, third=DUOTONE.format(rid="rId1")))
    count = 0

    def part(xml, pictured=False):
        nonlocal count
        count += 1
        entries = [("rId1", "image", "../media/slide.png", "")] if pictured else []
        return add_chart(deck, count, xml, entries)

    def filled_series(fill, number_style=None):
        xml = chart(title="own fill", number_style=number_style)
        return re.sub(r"(</c:tx>)(<c:invertIfNegative)", rf"\1<c:spPr>{fill}</c:spPr>\2", xml)

    def of_kind(kind, number_style):
        """A pie, doughnut or area chart of the columns' series."""
        xml = chart(title=kind, number_style=number_style)
        found = re.search(r"<c:ser>.*</c:ser>", xml, flags=re.S).group(0)
        found = found.replace('<c:invertIfNegative val="0"/>', "")
        if kind in ("pie", "doughnut"):
            one = re.search(r"<c:ser>.*?</c:ser>", found, flags=re.S).group(0)
            hole = '<c:holeSize val="50"/>' if kind == "doughnut" else ""
            plot = (f'<c:{kind}Chart><c:varyColors val="1"/>{one}<c:firstSliceAng val="0"/>{hole}'
                    f"</c:{kind}Chart>")
            return re.sub(r"<c:barChart>.*</c:valAx>", lambda match: plot, xml, count=1, flags=re.S)
        plot = (f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{found}<c:axId val="111"/>'
                '<c:axId val="222"/></c:areaChart>')
        return re.sub(r"<c:barChart>.*</c:barChart>", lambda match: plot, xml, count=1, flags=re.S)

    def big(xml):
        return xml.replace(text_props(), text_props(2800))

    def shown(targets):
        chart_slide(deck, targets, PLACES, size=SIZE)

    shown([part(chart(title=f"style {number}", number_style=number)) for number in (10, 18, 26, 42)])
    shown([part(of_kind("pie", 18)), part(of_kind("doughnut", 26)), part(of_kind("area", 18)),
           part(of_kind("area", 26))])
    blue = gradient.replace('<a:schemeClr val="phClr"/>', '<a:srgbClr val="0000FF"/>')
    shown([part(filled_series(STRETCH.format(rid="rId1")), True), part(filled_series(TILE.format(rid="rId1")), True),
           part(filled_series(blue)), part(filled_series(STRETCH.format(rid="rId1"), 18), True)])
    shown([part(big(chart(title="style 18, 28 pt", number_style=18))),
           part(big(filled_series(TILE.format(rid="rId1"))), True),
           part(big(of_kind("pie", 18)))])
    deck.save(out, "keys")
