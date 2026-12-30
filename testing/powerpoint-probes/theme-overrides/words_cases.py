"""The words of shapes drawn over a chart: what they inherit, and where they break and kern."""

import re

from chart_parts import SHAPES_TYPE, add_chart, chart, drawing, drawn_shape, frame
from pptx_deck import CHART_C, MASTER_C, Deck, background, colours, fonts, formats, rectangle

ACCENT = '<a:schemeClr val="accent1"/>'
OWN_LIST = '<a:lstStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="1200" b="1"/></a:lvl1pPr></a:lstStyle>'
GREY_LINE = '<a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln>'
# The look the second chart states for its own text.
CHART_TEXT = ('<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="r"><a:defRPr sz="900" i="1"><a:solidFill>'
              '<a:schemeClr val="accent5"/></a:solidFill><a:latin typeface="Verdana"/></a:defRPr></a:pPr>'
              '<a:endParaRPr lang="en-US"/></a:p></c:txPr>')
# Words that break inside a narrow shape only where a break inside a word is allowed, and pairs a kerned line sets
# closer together.
LONG = "documentation of unmistakable characteristics"
PAIRS = "AVAVAVAV ToToToTo WAWAWAWA"
CALIBRI = '<a:latin typeface="Calibri"/>'


def levels(tag, algn, flags, face, colour, sizes):
    """A text style of two levels, each 18 pt further in than the one above."""
    listed = "".join(
        f'<a:lvl{level}pPr marL="{(level - 1) * 228600}" algn="{algn}"><a:defRPr sz="{size}" {flags}>'
        f'<a:solidFill><a:schemeClr val="{colour}"/></a:solidFill><a:latin typeface="{face}"/></a:defRPr>'
        f"</a:lvl{level}pPr>"
        for level, size in enumerate(sizes, 1))
    return f"<{tag}>{listed}</{tag}>"


def restyle(deck, part, tag, style):
    xml, count = re.subn(rf"<{tag}>.*?</{tag}>", style, deck.files[part].decode(), count=1, flags=re.S)
    assert count == 1
    deck.files[part] = xml.encode()


def font_refs(idx, colour, tag):
    """A shape style that names no line, fill or effect of the theme, and a font in `colour`."""
    return (f'<{tag}><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef>'
            '<a:fillRef idx="0"><a:schemeClr val="accent2"/></a:fillRef>'
            f'<a:effectRef idx="0">{ACCENT}</a:effectRef><a:fontRef idx="{idx}">{colour}</a:fontRef></{tag}>')


def body(said, props="", list_style="<a:lstStyle/>", run='<a:rPr lang="en-US"/>'):
    return f"<a:bodyPr/>{list_style}<a:p>{props}<a:r>{run}<a:t>{said}</a:t></a:r></a:p>"


def nine_shapes():
    def styled(idx, colour=ACCENT):
        return font_refs(idx, colour, "cdr:style")

    cases = [
        (0.03, 0.12, "", body("A plain", run="")),
        (0.35, 0.12, styled("minor"), body("B minor accent1")),
        (0.67, 0.12, styled("minor", ""), body("C minor")),
        (0.03, 0.42, styled("major"), body("D major")),
        (0.35, 0.42, "", body("E own list", list_style=OWN_LIST)),
        (0.67, 0.42, "", body("F level 2", props='<a:pPr lvl="1"/>')),
        (0.03, 0.72, styled("none"), body("G none")),
        (0.35, 0.72, "", body("H 14", run='<a:rPr lang="en-US" sz="1400"/>')),
        (0.67, 0.72, "", body("I bullet", props='<a:pPr marL="228600" indent="-228600"><a:buChar char="-"/></a:pPr>')),
    ]
    return drawing("".join(drawn_shape("over", ident, left, top, 0.29, top + 0.24, GREY_LINE, refs, words_of)
                           for ident, (left, top, refs, words_of) in enumerate(cases, 2)))


def beside(number, x, said, refs=""):
    """A shape of the slide, to tell what the master and the presentation give there."""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{40 + number}" name="beside {number}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f"<p:spPr>{rectangle(x, 6100000, 2000000, 500000)}{GREY_LINE}</p:spPr>{refs}"
            f"<p:txBody>{body(said)}</p:txBody></p:sp>")


def words(out):
    """Words over charts in a deck whose master, presentation and second chart state a look of their own each."""
    deck = Deck()
    deck.theme(colours("M", MASTER_C, "00AA00"), fonts("M", "Georgia"), formats("M"), pictured="master")
    deck.master("", background(1001, "bg1"))
    restyle(deck, "ppt/slideMasters/slideMaster1.xml", "p:otherStyle",
            levels("p:otherStyle", "r", 'i="1"', "Courier New", "accent2", (1400, 1100)))
    restyle(deck, "ppt/presentation.xml", "p:defaultTextStyle",
            levels("p:defaultTextStyle", "ctr", 'b="1" u="sng"', "Impact", "accent3", (800, 700)))
    shapes = nine_shapes()
    override = deck.over(colours("K", CHART_C, "665500"), fonts("K", "Impact"), formats("K"), pictured="chart")
    targets = []
    for number, text_look, theme in ((1, "", None), (2, CHART_TEXT, None), (3, "", override)):
        entries = [("rId2", "chartUserShapes", f"../drawings/drawing{number}.xml", "")]
        if theme:
            entries.append(("rId1", "themeOverride", f"../theme/{theme}", ""))
        deck.add(f"ppt/drawings/drawing{number}.xml", shapes, SHAPES_TYPE)
        xml = chart(shapes="rId2", title=f"chart {number}")
        xml, count = re.subn(r"<c:txPr>.*?</c:txPr>(?=<c:userShapes)", text_look, xml, count=1, flags=re.S)
        assert count == 1
        targets.append(add_chart(deck, number, xml, entries))
    for target in targets:
        shown = (frame(10, 300000, 200000, "rId11", 8400000, 5700000) + beside(1, 300000, "slide plain")
                 + beside(2, 2600000, "slide styled", font_refs("minor", ACCENT, "p:style")))
        deck.slide(7, shown, more=[("rId11", "chart", target, "")])
    deck.save(out, "words")


def stated(tag):
    """A text style of two levels that states a size, a colour and a font, and nothing of breaks or kerning."""
    listed = "".join(f'<a:lvl{level}pPr ><a:defRPr sz="2000"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
                     f"{CALIBRI}</a:defRPr></a:lvl{level}pPr>" for level in (1, 2))
    return f"<{tag}>{listed}</{tag}>"


def long_and_paired():
    """Long words in two narrow shapes and kerning pairs in two wide ones, each without and with a `cdr:style`."""
    refs = font_refs("minor", ACCENT, "cdr:style")
    cases = [(0.03, 0.05, 0.19, LONG, ""), (0.25, 0.05, 0.19, LONG, refs),
             (0.03, 0.55, 0.45, PAIRS, ""), (0.52, 0.55, 0.45, PAIRS, refs)]
    run = f'<a:rPr lang="en-US" sz="2000">{CALIBRI}</a:rPr>'
    return drawing("".join(drawn_shape("over", ident, left, top, width, top + 0.4, GREY_LINE, style,
                                       body(said, run=run))
                           for ident, (left, top, width, said, style) in enumerate(cases, 2)))


def words_breaks(out):
    """Words over a chart in a presentation with and without its default text style."""
    for name, default in (("default", stated("p:defaultTextStyle")), ("none", "")):
        deck = Deck()
        deck.theme(colours("M", MASTER_C, "00AA00"), fonts("M", "Georgia"), formats("M"), pictured="master")
        deck.master("", background(1001, "bg1"))
        deck.layout(7, "")
        deck.restyle("ppt/slideMasters/slideMaster1.xml", "p:otherStyle", stated("p:otherStyle"))
        deck.restyle("ppt/presentation.xml", "p:defaultTextStyle", default)
        deck.add("ppt/drawings/drawing1.xml", long_and_paired(), SHAPES_TYPE)
        entries = [("rId2", "chartUserShapes", "../drawings/drawing1.xml", "")]
        target = add_chart(deck, 1, chart(shapes="rId2", title="chart"), entries)
        deck.slide(7, frame(10, 300000, 200000, "rId11", 8400000, 5700000), more=[("rId11", "chart", target, "")])
        deck.save(out, f"words-breaks-{name}")
