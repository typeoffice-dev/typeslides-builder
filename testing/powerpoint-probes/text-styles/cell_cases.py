"""Table cells under other styles and table styles that say more or less, and where their words and a shape's break."""

from pptx_deck import A
from style_parts import FULL, LONG, MEDIUM, OTHER, PLAIN, cells, dressed, level, shape, slot

BARE, BOLD, NAMED, UNKNOWN = (f"{{0000000{n}-1111-4222-8333-444444444444}}" for n in (1, 2, 3, 4))

FILL = '<a:tcStyle><a:tcBdr/><a:fill><a:solidFill><a:srgbClr val="F0F0F0"/></a:solidFill></a:fill></a:tcStyle>'


def table_style(ident, name, text=""):
    return f'<a:tblStyle styleId="{ident}" styleName="{name}"><a:wholeTbl>{text}{FILL}</a:wholeTbl></a:tblStyle>'


# A table style without a text style, one that states bold alone and one that states a colour alone.
STYLES = (table_style(BARE, "Bare")
          + table_style(BOLD, "Bold", '<a:tcTxStyle b="on"/>')
          + table_style(NAMED, "Named", '<a:tcTxStyle><a:schemeClr val="accent1"/></a:tcTxStyle>'))


def cell(out):
    for name, other in (("full", OTHER), ("none", None), ("some", level(1, "", 'i="1"')), ("empty", "")):
        deck = dressed(other, FULL)
        deck.slide(7, cells(10, 300000, 300000, None, "no style")
                   + cells(11, 3300000, 300000, PLAIN, "plain style")
                   + cells(12, 6300000, 300000, MEDIUM, "medium style")
                   + shape(13, 300000, 2300000, "shape"))
        deck.save(out, f"cell-{name}")


def list_styles(deck):
    """Adds STYLES to the deck's list of table styles."""
    part = "ppt/tableStyles.xml"
    xml = deck.files[part].decode()
    if "</a:tblStyleLst>" in xml:
        xml = xml.replace("</a:tblStyleLst>", STYLES + "</a:tblStyleLst>")
    else:
        head = f'<a:tblStyleLst xmlns:a="{A}"'
        assert head in xml and xml.rstrip().endswith("/>")
        xml = xml.rstrip()[:-2] + f">{STYLES}</a:tblStyleLst>"
    deck.files[part] = xml.encode()


def styled(out):
    places = ((None, "no style"), (BARE, "bare style"), (BOLD, "bold style"), (NAMED, "coloured style"),
              (UNKNOWN, "unknown style"), (MEDIUM, "medium style"))
    for name, other in (("full", OTHER), ("none", None)):
        deck = dressed(other, FULL)
        list_styles(deck)
        deck.slide(7, "".join(cells(10 + n, 300000 + 3000000 * (n % 3), 300000 + 1500000 * (n // 3), style, said)
                              for n, (style, said) in enumerate(places)))
        deck.slide(7, cells(10, 300000, 300000, None, LONG, width=1500000)
                   + shape(11, 3300000, 300000, LONG, width=1500000, height=2500000))
        deck.save(out, f"styled-{name}")


def breaks(out):
    """The other style and the default text style each state `latinLnBrk`: a value, the other value or nothing."""
    def stated(value):
        given = f' latinLnBrk="{value}"' if value else ""
        return level(1, f'marL="0" algn="l"{given}', 'sz="1800"', slot("tx1") + '<a:latin typeface="Arial"/>')

    for name, other, default in (("other", "1", "0"), ("default", "0", "1"), ("neither", None, None)):
        deck = dressed(stated(other), stated(default))
        deck.slide(7, cells(10, 300000, 300000, PLAIN, LONG, width=1500000)
                   + shape(11, 3300000, 300000, LONG, width=1500000, height=2500000))
        deck.save(out, f"breaks-{name}")
