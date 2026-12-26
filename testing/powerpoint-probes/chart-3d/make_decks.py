"""Writes the decks of the chart-3d probe (plan 06 G1a): 3D chart kinds under each `c:view3D`,
walls and floor, `c:gapDepth`, `c:shape`, surface bands and wireframe, `c:autoTitleDeleted`,
`c:showDLblsOverMax`, `c:minorTimeUnit` and patterned chart lines.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx, one chart a slide in a 648 x 333 pt frame, and <out dir>/cases.json,
what each slide states.
"""

import importlib.util
import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import chart_parts  # noqa: E402
import crowded_parts  # noqa: E402
import labelled_parts  # noqa: E402
import turned_parts  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# The fixture the decks are written over: a 720 x 405 pt slide, one empty layout, Calibri.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
OUT = sys.argv[1]
CASES = {}


IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
# A 64 x 64 picture of four coloured quadrants, for the picture-filled charts.
QUADRANTS = png(64, 64, lambda x, y: [(220, 40, 40), (40, 160, 40), (40, 80, 220), (230, 190, 30)][(x >= 32) + 2 * (y >= 32)])


def chart_slides(parts, picture=False):
    """One slide a chart part; `picture` says, for all of them or for each, whether the chart
    names the quadrants picture."""
    slides = []
    for i, part in enumerate(parts):
        with_picture = picture[i] if isinstance(picture, list) else picture
        frame = (
            '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
            '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
            '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
            "</a:graphicData></a:graphic></p:graphicFrame>"
        )
        rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                             ("rId2", CHART_REL, f"../charts/chart{i + 1}.xml"))
        chart_parts_of = {f"ppt/charts/chart{i + 1}.xml": (CHART_TYPE, part)}
        media = {}
        if with_picture:
            chart_parts_of[f"ppt/charts/_rels/chart{i + 1}.xml.rels"] = (
                "application/vnd.openxmlformats-package.relationships+xml",
                relationships(("rId1", IMAGE_REL, "../media/quadrants.png")).encode())
            media = {"quadrants.png": QUADRANTS}
        slides.append(Slide(slide_xml(frame), rels, media=media, parts=chart_parts_of))
    return slides


DECKS = {
    "view": chart_parts.deck_view,
    "light": chart_parts.deck_light,
    "sides": turned_parts.deck_sides,
    "rows": turned_parts.deck_rows,
    "rooms": turned_parts.deck_rooms,
    "labels": labelled_parts.deck_labels,
    "pie-labels": labelled_parts.deck_pie_labels,
    "pie-fit": labelled_parts.deck_pie_fit,
    "pie-wide": labelled_parts.deck_pie_wide,
    "crowded": crowded_parts.deck_crowded,
    "outside": crowded_parts.deck_outside,
    "axes": labelled_parts.deck_axes,
    "crossed": labelled_parts.deck_crossed,
    "bars": chart_parts.deck_bars,
    "walls": chart_parts.deck_walls,
    "kinds": chart_parts.deck_kinds,
    "solid": chart_parts.deck_solid,
    "flags": chart_parts.deck_flags,
    "title-lang": chart_parts.deck_title_lang,
    "dates": chart_parts.deck_dates,
    "patterns": chart_parts.deck_patterns,
    "g0": chart_parts.deck_g0,
    "pictures": chart_parts.deck_pictures,
}
os.makedirs(OUT, exist_ok=True)
for name, build in DECKS.items():
    cases = build()
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"),
               chart_slides([p for _, p in cases], picture=name == "pictures"))
    CASES[name] = [d for d, _ in cases]
# The VRT case testing/vrt/cases/chart-3d: one slide of each row, PowerPoint's render of it the
# reference.
VRT_PICKS = [("view", 1), ("view", 7), ("bars", 2), ("bars", 11), ("bars", 13), ("walls", 3),
             ("kinds", 1), ("kinds", 2), ("kinds", 4), ("kinds", 8), ("kinds", 9), ("kinds", 11),
             ("flags", 2), ("flags", 13), ("dates", 3), ("patterns", 3), ("g0", 2), ("g0", 4),
             ("pictures", 1), ("pictures", 2), ("pictures", 6), ("pictures", 9)]
built = {name: build() for name, build in DECKS.items()}
picks = [(f"{name} {n}: {built[name][n - 1][0]}", built[name][n - 1][1], name == "pictures")
         for name, n in VRT_PICKS]
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "vrt.pptx"),
           chart_slides([p for _, p, _ in picks], picture=[w for _, _, w in picks]))
CASES["vrt"] = [d for d, _, _ in picks]

# The extended chart rows, over the chartex-drawing probe's parts: a data label showing the
# series' name, a legend over the plot and a Pareto line's owner.
spec = importlib.util.spec_from_file_location(
    "chartex_drawing", os.path.join(HERE, "..", "chartex-drawing", "make_decks.py"))
cx = importlib.util.module_from_spec(spec)
sys.argv = [sys.argv[0], OUT]
spec.loader.exec_module(cx)


def pareto(owner):
    owner_attr = f' ownerIdx="{owner}"' if owner is not None else ""
    series = (cx.column_series()
              + f'<cx:series layoutId="paretoLine"{owner_attr}>{cx.tx_data("Pareto")}<cx:dataId val="0"/>'
              '<cx:axisId>2</cx:axisId></cx:series>')
    axes = (cx.axis(0, cx.CAT) + cx.axis(1, cx.VAL, major_grid="<cx:majorGridlines/>")
            + cx.axis(2, '<cx:valScaling max="1" min="0"/>', num_fmt='<cx:numFmt formatCode="0%" sourceLinked="0"/>'))
    return cx.chart(series, axes)


vis = '<cx:visibility seriesName="{s}" categoryName="0" value="1"/>'
CHARTEX_CASES = [
    ("column labels outEnd, value only", cx.column(series=cx.column_series(
        labels=f'<cx:dataLabels pos="outEnd">{vis.format(s=0)}</cx:dataLabels>'))),
    ("column labels outEnd, series name and value", cx.column(series=cx.column_series(
        labels=f'<cx:dataLabels pos="outEnd">{vis.format(s=1)}</cx:dataLabels>'))),
    ("legend right, overlay 0", cx.column(legend='<cx:legend pos="r" align="ctr" overlay="0"/>')),
    ("legend right, overlay 1", cx.column(legend='<cx:legend pos="r" align="ctr" overlay="1"/>')),
    ("pareto, ownerIdx 0", pareto(0)),
    ("pareto, no ownerIdx", pareto(None)),
]
base = zipfile.ZipFile(cx.BASE)
style, colors = base.read(cx.STYLE), base.read(cx.COLORS)


def chartex_deck(name, cases):
    slides = []
    for n, (_, part) in enumerate(cases, start=1):
        rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                             ("rId10", cx.CHARTEX_REL, f"../charts/chartEx{n}.xml"))
        chart_rels = relationships(("rId2", cx.STYLE_REL, f"style{n}.xml"), ("rId3", cx.COLORS_REL, f"colors{n}.xml"))
        parts = {
            f"ppt/charts/chartEx{n}.xml": (cx.CHARTEX_TYPE, part.encode()),
            f"ppt/charts/style{n}.xml": (cx.STYLE_TYPE, style),
            f"ppt/charts/colors{n}.xml": (cx.COLORS_TYPE, colors),
            f"ppt/charts/_rels/chartEx{n}.xml.rels": (cx.RELS_TYPE, chart_rels.encode()),
        }
        slides.append(Slide(cx.frame(n), rels, parts=parts))
    write_deck(cx.BASE, os.path.join(OUT, name + ".pptx"), slides)
    CASES[name] = [d for d, _ in cases]


# A Pareto line stopped PowerPoint at a dialog about embedded content when it shared a deck
# with the other cases, so each such case is a deck of its own.
chartex_deck("g0-chartex", CHARTEX_CASES[:4])
chartex_deck("g0-pareto-owner", CHARTEX_CASES[4:5])
chartex_deck("g0-pareto-unowned", CHARTEX_CASES[5:6])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
