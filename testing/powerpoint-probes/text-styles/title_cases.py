"""Titles and bodies under master styles that say little or are missing, and where words break and kern."""

from pptx_deck import background, rectangle
from style_parts import FULL, LONG, OTHER, cells, dressed, level, shape, slot, wrapped

# Pairs of letters a kerned line sets closer together.
PAIRS = "AVAVAVAV ToToToTo WAWAWAWA"
CALIBRI = '<a:latin typeface="Calibri"/>'
SIZE = '<a:lvl1pPr><a:defRPr sz="3000"/></a:lvl1pPr>'
MASTER = "ppt/slideMasters/slideMaster1.xml"


def placeholder(ident, kind, idx, said, box, body, paragraphs):
    of = f'type="{kind}"' + (f' idx="{idx}"' if idx else "")
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{kind}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
            f'<p:nvPr><p:ph {of}/></p:nvPr></p:nvSpPr><p:spPr>{box}</p:spPr>'
            f'<p:txBody><a:bodyPr{body}/><a:lstStyle/>{paragraphs(said)}</p:txBody></p:sp>')


def run(said, properties=""):
    return f'<a:p>{properties}<a:r><a:rPr lang="en-US"/><a:t>{said}</a:t></a:r></a:p>'


def pair(said, placed):
    """A title and a body, the body with a paragraph of level 2; `placed` gives them boxes."""
    def one(ident, kind, idx, y, paragraphs):
        box = rectangle(300000, y, 6000000, 900000) if placed else ""
        return placeholder(ident, kind, idx, f"{said} {kind}", box, "", paragraphs)

    return (one(60, "title", None, 300000, run)
            + one(61, "body", 1, 1500000, lambda words: run(words) + run(f"{words} level 2", '<a:pPr lvl="1"/>')))


def titles(out):
    """The master's title and body styles state a size alone, are empty or are left out."""
    for name, inside in (("size", SIZE), ("empty", ""), ("none", None)):
        deck = dressed(OTHER, FULL)
        for tag in ("p:titleStyle", "p:bodyStyle"):
            deck.restyle(MASTER, tag, wrapped(tag, inside))
        deck.master(pair("on the master", True), background(1001, "bg1"))
        deck.layout(7, pair("on the layout", True))
        deck.slide(7, pair("on the slide", False) + shape(13, 300000, 3300000, "shape"))
        deck.save(out, f"titles-{name}")


def stated(levels):
    return "".join(level(i, "", 'sz="2000"', slot("tx1") + CALIBRI) for i in range(1, levels + 1))


def narrow(ident, kind, idx, x, y, said, width):
    box = (rectangle(x, y, width, 2600000)
           + '<a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln>')
    return placeholder(ident, kind, idx, said, box, ' anchor="t"', run)


def words(out):
    """Titles, bodies, shapes and cells whose styles state a size, a colour and a font, and nothing of breaks or
    kerning, with and without the default text style and the other style."""
    decks = (("default", stated(2), stated(2)), ("no-default", None, stated(2)),
             ("no-other", stated(2), None), ("neither", None, None))
    for name, default, other in decks:
        deck = dressed(other, default)
        for tag in ("p:titleStyle", "p:bodyStyle"):
            deck.restyle(MASTER, tag, wrapped(tag, stated(2)))
        deck.layout(7, narrow(60, "title", None, 300000, 300000, "x", 1700000)
                    + narrow(61, "body", 1, 2300000, 300000, "x", 1700000))
        for said, width in ((LONG, 1700000), (PAIRS, 4300000)):
            step = width + 300000
            columns = 4 if width < 2000000 else 2
            put = [(300000 + step * (n % columns), 300000 + 3000000 * (n // columns)) for n in range(4)]
            deck.slide(7, narrow(10, "title", None, *put[0], said, width)
                       + narrow(11, "body", 1, *put[1], said, width)
                       + shape(12, *put[2], said, width=width, height=2600000)
                       + cells(13, *put[3], None, said, width=width))
        deck.save(out, f"words-{name}")
