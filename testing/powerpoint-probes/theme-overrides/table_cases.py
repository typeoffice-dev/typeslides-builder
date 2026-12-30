"""The cases `table` and `tiles`: the pictures and theme fills of table styles, tables and cells."""

import re

from pptx_deck import (A, HEAD, MASTER_C, R, SLIDE_C, STRETCH, TILE, Deck, background, colours, fonts, formats, rels)

STYLE_ID = "{{11111111-2222-3333-4444-{:012d}}}"
DEFAULT_STYLE = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"
PLACES = [(300000, 300000), (4500000, 300000), (300000, 3000000), (4500000, 3000000)]
# The size of each column and row of a table.
WIDTH, HEIGHT = 700000, 450000


def cell_words(row, column):
    return f'<a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="900"/><a:t>{row}.{column}</a:t>'


def table(ident, x, y, props, cells=None):
    """A table of four rows by four columns; `cells` gives a cell's own properties by place."""
    cells = cells or {}

    def cell(row, column):
        own = cells.get((row, column), "")
        return f"<a:tc>{cell_words(row + 1, column + 1)}</a:r></a:p></a:txBody><a:tcPr>{own}</a:tcPr></a:tc>"

    grid = f'<a:gridCol w="{WIDTH}"/>' * 4
    body = "".join(f'<a:tr h="{HEIGHT}">' + "".join(cell(row, column) for column in range(4)) + "</a:tr>"
                   for row in range(4))
    return (f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{ident}" name="table {ident}"/><p:cNvGraphicFramePr>'
            '<a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
            f'<p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{WIDTH * 4}" cy="{HEIGHT * 4}"/></p:xfrm>'
            f'<a:graphic><a:graphicData uri="{A.replace("/main", "/table")}"><a:tbl>{props}'
            f"<a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>")


def table_style(ident, name, behind="", whole="", first_row="", band="", first_column="", tag="a:tblStyle"):
    text = '<a:tcTxStyle><a:fontRef idx="minor"/><a:schemeClr val="tx1"/></a:tcTxStyle>'

    def region(part, fill):
        return f"<a:{part}>{text}<a:tcStyle><a:tcBdr/>{fill}</a:tcStyle></a:{part}>" if fill else ""

    line = '<a:ln w="6350"><a:solidFill><a:srgbClr val="FF00FF"/></a:solidFill></a:ln>'
    borders = "".join(f"<a:{side}>{line}</a:{side}>"
                      for side in ("left", "right", "top", "bottom", "insideH", "insideV"))
    whole_table = f"<a:wholeTbl>{text}<a:tcStyle><a:tcBdr>{borders}</a:tcBdr>{whole}</a:tcStyle></a:wholeTbl>"
    background_fill = f"<a:tblBg>{behind}</a:tblBg>" if behind else ""
    return (f'<{tag} styleId="{ident}" styleName="{name}">{background_fill}{whole_table}{region("band1H", band)}'
            f'{region("firstCol", first_column)}{region("firstRow", first_row)}</{tag}>')


def filled(xml):
    return f"<a:fill>{xml}</a:fill>"


def reference(idx):
    return f'<a:fillRef idx="{idx}"><a:schemeClr val="accent2"/></a:fillRef>'


def list_styles(deck, styles, *pictures):
    """Gives the deck's list `styles` and relates it to `pictures` as rId1 and on."""
    xml = f'{HEAD}<a:tblStyleLst xmlns:a="{A}" xmlns:r="{R}" def="{DEFAULT_STYLE}">{"".join(styles)}</a:tblStyleLst>'
    deck.files["ppt/tableStyles.xml"] = xml.encode()
    entries = [(f"rId{number}", "image", f"media/{name}.png", "") for number, name in enumerate(pictures, 1)]
    deck.files["ppt/_rels/tableStyles.xml.rels"] = rels(*entries)


def table_deck():
    deck = Deck()
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), formats("M"), pictured="master")
    deck.master("", background(1001, "bg1"))
    return deck


def styles_and_cells_deck():
    """Table styles of the list and of a table, and fills of tables and cells, tiled and stretched."""
    deck = table_deck()
    slide_override = deck.over(colours("S", SLIDE_C), fonts("S", "Courier New"), formats("S"), pictured="slide")
    behind, first, bands = "rId1", "rId2", "rId3"
    listed = []
    for i, (name, form) in enumerate((("tiled", TILE), ("stretched", STRETCH))):
        listed.append(table_style(STYLE_ID.format(10 + i), f"behind {name}", behind=filled(form.format(rid=behind))))
        listed.append(table_style(STYLE_ID.format(20 + i), f"rows {name}", first_row=filled(form.format(rid=first)),
                                  band=filled(form.format(rid=bands))))
        listed.append(table_style(STYLE_ID.format(30 + i), f"both {name}", behind=filled(form.format(rid=behind)),
                                  first_row=filled(form.format(rid=first))))
        listed.append(table_style(STYLE_ID.format(40 + i), f"whole {name}", whole=filled(form.format(rid=behind)),
                                  first_column=filled(form.format(rid=bands))))
    listed.append(table_style(STYLE_ID.format(50), "referred", behind=reference(3), first_row=reference(2)))
    listed.append(table_style(STYLE_ID.format(51), "referred whole", whole=reference(3)))
    list_styles(deck, listed, "other", "layout", "chart")

    def named(number):
        return (f'<a:tblPr firstRow="1" bandRow="1" firstCol="1"><a:tableStyleId>{STYLE_ID.format(number)}'
                "</a:tableStyleId></a:tblPr>")

    # The slide names other pictures by the same IDs, so a picture looked up in the slide shows.
    mine = [("rId3", "image", "../media/third.png", "")]
    for i in range(2):
        deck.slide(7, "".join(table(10 + k, *PLACES[k], named(10 * (k + 1) + i)) for k in range(4)), more=mine)
    referred = "".join(table(10 + k, *PLACES[k], named(50 + k)) for k in range(2))
    deck.slide(7, referred)
    deck.slide(7, referred, over=slide_override)
    # A style of the table's own, a fill of the table's own and of its cells, all of the slide's pictures.
    own = [("rId4", "image", "../media/slide.png", ""), ("rId5", "image", "../media/master.png", "")]
    inline = table_style(STYLE_ID.format(90), "inline", behind=filled(STRETCH.format(rid="rId4")),
                         first_row=filled(TILE.format(rid="rId5")), tag="a:tableStyle")
    cells = {(1, 1): STRETCH.format(rid="rId5"), (1, 2): TILE.format(rid="rId5"),
             (2, 1): STRETCH.format(rid="rId5"), (2, 2): TILE.format(rid="rId5")}
    deck.slide(7, table(10, *PLACES[0], f'<a:tblPr firstRow="1">{inline}</a:tblPr>')
               + table(11, *PLACES[1], f'<a:tblPr>{STRETCH.format(rid="rId4")}</a:tblPr>')
               + table(12, *PLACES[2], f'<a:tblPr>{TILE.format(rid="rId4")}</a:tblPr>')
               + table(13, *PLACES[3], "<a:tblPr/>", cells), more=own)
    return deck


def tables(out):
    styles_and_cells_deck().save(out, "table")


def tile(anchor, rid="rId1", tx=0):
    return (f'<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/>'
            f'<a:tile tx="{tx}" ty="0" sx="100000" sy="100000" flip="none" algn="{anchor}"/></a:blipFill>')


def uneven(ident, x, y, props, cells=None, widths=(500000, 900000, 700000, 600000),
           heights=(400000, 600000, 450000, 500000)):
    """A table whose columns and rows differ in size."""
    xml = table(ident, x, y, props, cells)
    xml = xml.replace(f'<a:gridCol w="{WIDTH}"/>' * 4, "".join(f'<a:gridCol w="{width}"/>' for width in widths))
    for height in heights:
        xml = xml.replace(f'<a:tr h="{HEIGHT}">', f'<a:tr h="{height:07d}">', 1)
    xml = re.sub(r'<a:tr h="0*(\d+)">', r'<a:tr h="\1">', xml)
    return xml.replace(f'cx="{WIDTH * 4}" cy="{HEIGHT * 4}"', f'cx="{sum(widths)}" cy="{sum(heights)}"')


def tiles(out):
    """Pictures tiled over uneven cells, over regions that start inside the table, and in cells of their own."""
    deck = table_deck()
    forms = [tile("tl"), tile("ctr"), tile("br"), tile("b", tx=100000)]
    listed = [table_style(STYLE_ID.format(60 + i), f"tiled {i}", whole=filled(form)) for i, form in enumerate(forms)]
    listed += [table_style(STYLE_ID.format(70 + i), f"regions {i}", first_row=filled(form), band=filled(form),
                           first_column=filled(form)) for i, form in enumerate(forms)]
    list_styles(deck, listed, "other")

    def named(number, more=""):
        return f'<a:tblPr{more}><a:tableStyleId>{STYLE_ID.format(number)}</a:tableStyleId></a:tblPr>'

    places = [(300000, 300000), (4500000, 300000), (300000, 3400000), (4500000, 3400000)]
    deck.slide(7, "".join(uneven(10 + i, *places[i], named(60 + i)) for i in range(4)))
    regions = ' firstRow="1" bandRow="1" firstCol="1"'
    deck.slide(7, "".join(uneven(10 + i, *places[i], named(70 + i, regions)) for i in range(4)))
    own = [("rId4", "image", "../media/slide.png", "")]
    cells = {(1, 1): tile("tl", "rId4"), (1, 2): tile("ctr", "rId4"), (2, 1): tile("br", "rId4"),
             (2, 2): tile("tl", "rId4", tx=200000)}
    centred = {(row, column): tile("ctr", "rId4") for row in range(1, 4) for column in range(1, 4)}
    deck.slide(7, uneven(10, *places[0], "<a:tblPr/>", cells) + uneven(11, *places[1], '<a:tblPr rtl="1"/>', cells)
               + uneven(12, *places[2], "<a:tblPr/>", centred)
               + uneven(13, *places[3], '<a:tblPr rtl="1"/>', centred), more=own)
    deck.save(out, "tiles")
