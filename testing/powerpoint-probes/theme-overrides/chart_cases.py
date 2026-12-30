"""The cases `chart` and `over-charts`: a chart with a theme override of its own, and the shapes drawn over it."""

import re

from chart_parts import (SHAPES_TYPE, SWAPPED, add_chart, chart, chart_slide, drawing, drawn_shape,
                         paragraph)
from pptx_deck import (CHART_C, GRADIENT, HEAD, MASTER_C, OVERRIDE_TYPE, R, SLIDE_C, TESTING, A, Deck, background,
                       colours, fonts, formats, read_package, style_refs, write_package)

EXTENDED_BASE = TESTING / "corpus/decks/first-product/chartex-waterfall.pptx"


def user_shapes():
    """Two shapes drawn over a chart, styled by the first and the second fill."""
    def one(ident, left, idx):
        run = f'<a:r><a:rPr lang="en-US" sz="1000"/><a:t>user {idx}</a:t></a:r>'
        refs = style_refs(1, idx, 0, tag="cdr:style")
        return drawn_shape("user", ident, left, 0.2, 0.2, 0.5, "", refs, paragraph(run))

    return drawing(one(2, 0.2, 1) + one(3, 0.5, 2))


def themed_charts(out, name, pictured):
    """Charts with and without an override of their own on slides with and without one: a slide's and the master's theme
    differ in colours, fonts and formats. `pictured`: the formats fill with pictures, else with gradients."""
    deck = Deck()

    def scheme(who, first):
        gradient = None if pictured else GRADIENT.format(first=first)
        return formats(who, second=gradient, third=gradient)

    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), scheme("M", "000000"),
               pictured="master" if pictured else None)
    deck.master("", background(1001, "bg1"))
    slide_override = deck.over(colours("S", SLIDE_C, "004400"), fonts("S", "Courier New"), scheme("S", "FFFFFF"),
                               pictured="slide" if pictured else None)
    count = 0

    def part(over=None, shapes=False, **how):
        nonlocal count
        count += 1
        entries = []
        if over:
            entries.append(("rId1", "themeOverride", f"../theme/{over}", ""))
        if shapes:
            deck.add(f"ppt/drawings/drawing{count}.xml", user_shapes(), SHAPES_TYPE)
            entries.append(("rId2", "chartUserShapes", f"../drawings/drawing{count}.xml", ""))
        return add_chart(deck, count, chart(shapes="rId2" if shapes else None, **how), entries)

    def chart_override(*parts):
        filled = pictured and any("fmtScheme" in held for held in parts)
        return deck.over(*parts, pictured="chart" if filled else None)

    def whole():
        return chart_override(colours("K", CHART_C, "665500"), fonts("K", "Impact"), scheme("K", "0000FF"))

    places = [(300000, 200000), (4600000, 200000), (300000, 3000000), (4600000, 3000000)]

    def shown(targets, over=None):
        chart_slide(deck, targets, places, over)

    for over in (None, slide_override):
        shown([part(title="plain"), part(title="plain, K", over=whole()), part(title="style 18", number_style=18),
               part(title="style 18, K", number_style=18, over=whole())], over)
    shown([part(title="K colours", over=chart_override(colours("K", CHART_C, "665500")), number_style=18),
           part(title="K fonts", over=chart_override(fonts("K", "Impact")), number_style=18),
           part(title="K formats", over=chart_override(scheme("K", "0000FF")), number_style=18),
           part(title="K and map", over=whole(), number_style=18, own_map=SWAPPED)])
    shown([part(title="shapes", shapes=True), part(title="shapes, K", shapes=True, over=whole()),
           part(title="style 34", number_style=34), part(title="style 34, K", number_style=34, over=whole())])
    deck.save(out, name)


def extended(out):
    """Extended charts whose part is related to a theme override."""
    files = read_package(EXTENDED_BASE)
    types = files["[Content_Types].xml"].decode()
    if 'Extension="png"' not in types:
        default = r'\1<Default Extension="png" ContentType="image/png"/>'
        types = re.sub(r"(<Types [^>]*>)", default, types, count=1)
    count = 0
    for part in sorted(files):
        if re.match(r"ppt/charts/_rels/chartEx.*\.xml\.rels$", part):
            count += 1
            name = f"themeOverride{count}.xml"
            gradient = GRADIENT.format(first="0000FF")
            schemes = (colours("K", CHART_C, "665500") + fonts("K", "Impact")
                       + formats("K", second=gradient, third=gradient))
            xml = f'{HEAD}<a:themeOverride xmlns:a="{A}" xmlns:r="{R}">{schemes}</a:themeOverride>'
            files[f"ppt/theme/{name}"] = xml.encode()
            declared = f'<Override PartName="/ppt/theme/{name}" ContentType="{OVERRIDE_TYPE}"/></Types>'
            types = types.replace("</Types>", declared)
            related = (f'<Relationship Id="rIdOver" Type="{R}/themeOverride" Target="../theme/{name}"/>'
                       "</Relationships>")
            files[part] = files[part].decode().replace("</Relationships>", related).encode()
    assert count
    files["[Content_Types].xml"] = types.encode()
    write_package(out / "chart-extended.pptx", files)


def chart_cases(out):
    themed_charts(out, "chart", False)
    themed_charts(out, "chart-pictures", True)
    extended(out)


def over_charts(out):
    """Shapes over a chart: words that state a slot, a shape without a style, under an override and a colour map."""
    deck = Deck()
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), formats("M"), pictured="master")
    deck.master("", background(1001, "bg1"))
    slide_override = deck.over(colours("S", SLIDE_C, "004400"), fonts("S", "Courier New"), formats("S"),
                               pictured="slide")

    def run(colour, said):
        return f'<a:r><a:rPr lang="en-US" sz="1200">{colour}</a:rPr><a:t>{said}</a:t></a:r>'

    def slot(name):
        return f'<a:solidFill><a:schemeClr val="{name}"/></a:solidFill>'

    refs = style_refs(1, 1, 0, tag="cdr:style")

    def over(ident, left, top, props, style, runs):
        return drawn_shape("over", ident, left, top, 0.28, top + 0.3, props, style, paragraph(runs))

    drawn = drawing(
        over(2, 0.1, 0.15, "", refs, run("", "styled ") + run(slot("accent1"), "accent1"))
        + over(3, 0.45, 0.15, "", "", run("", "plain ") + run(slot("accent1"), "accent1"))
        + over(4, 0.1, 0.55, slot("accent1") + f'<a:ln w="50800">{slot("accent3")}</a:ln>', "",
               run("", "filled ") + run(slot("accent5"), "accent5"))
        + over(5, 0.45, 0.55, slot("accent1"), refs, run(slot("tx2"), "tx2 ") + run(slot("bg2"), "bg2")))

    def whole():
        return deck.over(colours("K", CHART_C, "665500"), fonts("K", "Impact"), formats("K"), pictured="chart")

    cases = [("plain", "", None), ("K", "", whole()), ("map", SWAPPED, None), ("K and map", SWAPPED, whole())]
    targets = []
    for number, (title, own_map, theme) in enumerate(cases, 1):
        entries = [("rId2", "chartUserShapes", f"../drawings/drawing{number}.xml", "")]
        if theme:
            entries.append(("rId1", "themeOverride", f"../theme/{theme}", ""))
        deck.add(f"ppt/drawings/drawing{number}.xml", drawn, SHAPES_TYPE)
        targets.append(add_chart(deck, number, chart(shapes="rId2", title=title, own_map=own_map), entries))
    places = [(200000, 200000), (4600000, 200000), (200000, 3300000), (4600000, 3300000)]
    chart_slide(deck, targets, places, slide_override, (4200000, 2900000))
    deck.save(out, "over-charts")
