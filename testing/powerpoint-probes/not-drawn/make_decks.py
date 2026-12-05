"""Writes the probe decks for the schema rows the coverage render column lists as not drawn
(`testing/coverage/coverage.md`): each deck asks what PowerPoint draws for one group of rows.

Usage: python3 -I make_decks.py <out dir> [--stopping]
Writes <out dir>/<deck>.pptx and <out dir>/cases.json, what each slide of each deck states.
`same-bubble-3d`, at which PowerPoint 16.114 stops at a repair prompt (its group-level
`c:bubble3D`), is written only with `--stopping`.

- `autonum`: one slide per `a:ST_TextAutonumberScheme` token, a text box of paragraphs each
  starting its own list at the number its text names (`startAt`), so the PDF's text is the
  label PowerPoint gives that number.
- `same-*`: slide 1 is the case without the row, every later slide the same with the row stated;
  a slide that matches slide 1 pixel for pixel draws nothing for the row.
- `lines`, `catax`, `hlink`, `pattern`: cases read from the colours and boxes they draw.
"""

import json
import os
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the fixture the decks are written over: a 720 x 405 pt slide, one empty
# layout, a master stating no placeholder, Calibri, hlink 0563C1.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
STOPPING = "--stopping" in sys.argv[2:]

LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
LINK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
EMU = 12700
CASES = {}

SCHEMES = [
    "alphaLcParenBoth", "alphaUcParenBoth", "alphaLcParenR", "alphaUcParenR", "alphaLcPeriod",
    "alphaUcPeriod", "arabicParenBoth", "arabicParenR", "arabicPeriod", "arabicPlain",
    "romanLcParenBoth", "romanUcParenBoth", "romanLcParenR", "romanUcParenR", "romanLcPeriod",
    "romanUcPeriod", "circleNumDbPlain", "circleNumWdBlackPlain", "circleNumWdWhitePlain",
    "arabicDbPeriod", "arabicDbPlain", "ea1ChsPeriod", "ea1ChsPlain", "ea1ChtPeriod", "ea1ChtPlain",
    "ea1JpnChsDbPeriod", "ea1JpnKorPlain", "ea1JpnKorPeriod", "arabic1Minus", "arabic2Minus",
    "hebrew2Minus", "thaiAlphaPeriod", "thaiAlphaParenR", "thaiAlphaParenBoth", "thaiNumPeriod",
    "thaiNumParenR", "thaiNumParenBoth", "hindiAlphaPeriod", "hindiNumPeriod", "hindiNumParenR",
    "hindiAlpha1Period",
]
NUMBERS = [1, 2, 3, 4, 9, 10, 11, 12, 19, 20, 21, 26, 27, 28, 40, 50, 99, 100, 101, 1000]


def slide(tree, bg=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/>"
        f"</p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def xfrm(x, y, w, h, tag="a:xfrm"):
    return f'<{tag}><a:off x="{x * EMU}" y="{y * EMU}"/><a:ext cx="{w * EMU}" cy="{h * EMU}"/></{tag}>'


def text_box(sid, box, paras, body='wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"', sp_pr=""):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Box {sid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{sp_pr}</p:spPr>'
        f"<p:txBody><a:bodyPr {body}><a:noAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"
    )


def layout_rels(*extra):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *extra)


def deck(name, slides, cases, replace=None):
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides, replace)
    CASES[name] = cases


# ── autonum ──────────────────────────────────────────────────────────────────────────────────
def autonum_slide(scheme):
    paras = "".join(
        f'<a:p><a:pPr marL="685800" indent="-685800"><a:buFont typeface="+mj-lt"/>'
        f'<a:buAutoNum type="{scheme}" startAt="{n}"/></a:pPr>'
        f'<a:r><a:rPr lang="en-US" sz="1000"/><a:t>n{n}</a:t></a:r></a:p>'
        for n in NUMBERS
    )
    return Slide(slide(text_box(2, (36, 18, 640, 380), paras)), layout_rels())


deck("autonum", [autonum_slide(s) for s in SCHEMES], [{"scheme": s, "numbers": NUMBERS} for s in SCHEMES])


# ── charts ───────────────────────────────────────────────────────────────────────────────────
C_NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
CATEGORIES = ["Q1", "Q2", "Q3", "Q4", "Q5"]
VALUES = [[18, 30, 12, 26, 20], [8, 14, 22, 6, 12]]
COLOURS = ["FF0000", "0000FF"]


def str_cache(values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<c:strRef><c:f>Sheet1!$A$2:$A${len(values) + 1}</c:f><c:strCache><c:ptCount val="{len(values)}"/>{pts}</c:strCache></c:strRef>'


def num_cache(values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return (f'<c:numRef><c:f>Sheet1!$B$2:$B${len(values) + 1}</c:f><c:numCache><c:formatCode>General</c:formatCode>'
            f'<c:ptCount val="{len(values)}"/>{pts}</c:numCache></c:numRef>')


def cat_ax(extra="", labels=None, pos="b", deleted=False):
    lbl = extra if extra else '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
    return (
        f'<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="{int(deleted)}"/>'
        f'<c:axPos val="{pos}"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>'
        '<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1400"><a:solidFill><a:srgbClr val="00A000"/></a:solidFill>'
        '</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
        f'<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/>{lbl}<c:noMultiLvlLbl val="0"/></c:catAx>'
    )


def val_ax(pos="l"):
    return (
        '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling>'
        f'<c:delete val="1"/><c:axPos val="{pos}"/><c:numFmt formatCode="General" sourceLinked="1"/>'
        '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
    )


def chart_space(plot, extra_chart=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>{extra_chart}<c:plotArea><c:layout/>'
        f'{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    ).encode()


def line_plot(group_marker=None, group_smooth=None, ser_marker=None, ser_smooth=None):
    """A line chart of two series in red and blue, 3 pt wide. `group_*` is the `c:lineChart`'s
    own `c:marker` / `c:smooth` (left out when None), `ser_*` each series' (`ser_marker` a symbol)."""
    sers = ""
    for i, (rgb, values) in enumerate(zip(COLOURS, VALUES)):
        marker = f'<c:marker><c:symbol val="{ser_marker}"/><c:size val="9"/></c:marker>' if ser_marker else ""
        smooth = f'<c:smooth val="{int(ser_smooth)}"/>' if ser_smooth is not None else ""
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/>'
            f'<c:spPr><a:ln w="38100" cap="rnd"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:round/></a:ln></c:spPr>'
            f'{marker}<c:cat>{str_cache(CATEGORIES)}</c:cat><c:val>{num_cache(values)}</c:val>{smooth}</c:ser>'
        )
    gm = f'<c:marker val="{int(group_marker)}"/>' if group_marker is not None else ""
    gs = f'<c:smooth val="{int(group_smooth)}"/>' if group_smooth is not None else ""
    return (f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}{gm}{gs}'
            f'<c:axId val="1"/><c:axId val="2"/></c:lineChart>{cat_ax(deleted=True)}{val_ax()}')


def bar_plot(cat_extra="", cat_pos="b", val_pos="l", categories=None, bar_dir="col"):
    sers = ""
    for i, (rgb, values) in enumerate(zip(COLOURS, VALUES)):
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="0"/><c:cat>{str_cache(categories or CATEGORIES)}</c:cat><c:val>{num_cache(values)}</c:val></c:ser>'
        )
    return (f'<c:barChart><c:barDir val="{bar_dir}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
            f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
            f'{cat_ax(cat_extra, pos=cat_pos)}{val_ax(val_pos)}')


def chart_slides(parts):
    """One chart slide per chart part, the frame 36 pt in, 648 x 333 pt."""
    slides = []
    for i, part in enumerate(parts):
        frame = (
            '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
            '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
            '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
            "</a:graphicData></a:graphic></p:graphicFrame>"
        )
        slides.append(Slide(slide(frame), layout_rels(("rId2", CHART_REL, f"../charts/chart{i + 1}.xml")),
                            parts={f"ppt/charts/chart{i + 1}.xml": (CHART_TYPE, part)}))
    return slides


LINE_CASES = [
    {},
    {"group_marker": 1},
    {"group_marker": 0},
    {"group_smooth": 1},
    {"group_smooth": 0},
    {"group_smooth": 1, "ser_smooth": 0},
    {"group_smooth": 0, "ser_smooth": 1},
    {"ser_smooth": 0},
    {"group_marker": 0, "ser_marker": "circle"},
    {"group_marker": 1, "ser_marker": "none"},
    {"group_marker": 0, "group_smooth": 0, "ser_smooth": 0},
]
deck("lines", chart_slides([chart_space(line_plot(**c)) for c in LINE_CASES]), LINE_CASES)

LONG = ["Alpha one", "Beta", "Gamma three lines here", "D", "Epsilon five"]
CATAX_CASES = [
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'},
    {"cat_extra": '<c:lblAlgn val="l"/><c:lblOffset val="100"/>'},
    {"cat_extra": '<c:lblAlgn val="r"/><c:lblOffset val="100"/>'},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="0"/>'},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="500"/>'},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="1000"/>'},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/>', "long": True},
    {"cat_extra": '<c:lblAlgn val="l"/><c:lblOffset val="100"/>', "long": True},
    {"cat_extra": '<c:lblAlgn val="r"/><c:lblOffset val="100"/>', "long": True},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/>', "cat_pos": "t"},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/>', "val_pos": "r"},
    {"cat_extra": '<c:lblAlgn val="l"/><c:lblOffset val="100"/>', "bar_dir": "bar", "cat_pos": "l", "val_pos": "b"},
    {"cat_extra": '<c:lblAlgn val="r"/><c:lblOffset val="100"/>', "bar_dir": "bar", "cat_pos": "l", "val_pos": "b"},
    {"cat_extra": '<c:lblAlgn val="ctr"/><c:lblOffset val="500"/>', "bar_dir": "bar", "cat_pos": "l", "val_pos": "b"},
]
deck("catax", chart_slides([
    chart_space(bar_plot(c["cat_extra"], c.get("cat_pos", "b"), c.get("val_pos", "l"),
                         LONG if c.get("long") else None, c.get("bar_dir", "col")))
    for c in CATAX_CASES]), CATAX_CASES)


# The boxes of a chart's text parts filled and outlined: title, legend, axis title, display
# units label, trendline label; each in its own colour so its box reads back from the PNG.
def filled(rgb, line="000000"):
    return (f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'
            f'<a:ln w="25400"><a:solidFill><a:srgbClr val="{line}"/></a:solidFill></a:ln></c:spPr>')


def rich(text, size=1800):
    return (f'<c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr>'
            f'<a:r><a:rPr lang="en-US" sz="{size}"/><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx>')


def boxes_part(legend_pos="r", units=False, trend=False):
    title = f'<c:title>{rich("Chart title")}<c:overlay val="0"/>{filled("00FF00")}</c:title><c:autoTitleDeleted val="0"/>'
    sers = ""
    for i, (rgb, values) in enumerate(zip(COLOURS, VALUES)):
        tl = ('<c:trendline><c:spPr><a:ln w="19050"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>'
              '<c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="1"/>'
              f'<c:trendlineLbl><c:numFmt formatCode="General" sourceLinked="0"/>{filled("FF00FF")}</c:trendlineLbl></c:trendline>'
              if trend and i == 0 else "")
        scale = 1000 if units else 1
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>S{i + 1}</c:v></c:tx>'
            f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/>{tl}'
            f'<c:cat>{str_cache(CATEGORIES)}</c:cat><c:val>{num_cache([v * scale for v in values])}</c:val></c:ser>'
        )
    disp = ('<c:dispUnits><c:builtInUnit val="thousands"/><c:dispUnitsLbl><c:layout/>'
            f'{filled("FFFF00")}</c:dispUnitsLbl></c:dispUnits>' if units else "")
    val = (
        '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
        '<c:delete val="0"/><c:axPos val="l"/>'
        f'<c:title>{rich("Axis title", 1400)}<c:overlay val="0"/>{filled("00FFFF")}</c:title>'
        '<c:numFmt formatCode="General" sourceLinked="1"/>'
        '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        f'<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/>{disp}</c:valAx>'
    )
    plot = (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
            f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{cat_ax()}{val}')
    legend = f'<c:legend><c:legendPos val="{legend_pos}"/><c:overlay val="0"/>{filled("FFA500")}</c:legend>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/><c:chart>{title}<c:plotArea><c:layout/>'
        f'{plot}</c:plotArea>{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    ).encode()


BOX_CASES = [{"legend_pos": "r"}, {"legend_pos": "b"}, {"legend_pos": "t", "units": True}, {"legend_pos": "l", "trend": True}]
deck("boxes", chart_slides([boxes_part(**c) for c in BOX_CASES]), BOX_CASES)


# ── placeholders: sz, orient and hasCustomPrompt change nothing drawn ──────────────────────
PH_LAYOUT = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    f'<p:sldLayout {NS} preserve="1"><p:cSld name="DEFAULT"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>'
    "<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"
    '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Body"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
    '<p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>'
    f'<p:spPr>{xfrm(72, 72, 400, 200)}<a:solidFill><a:srgbClr val="FFE0E0"/></a:solidFill></p:spPr>'
    '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Layout prompt</a:t></a:r></a:p></p:txBody></p:sp>'
    "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
).encode()


def ph_slide(attrs, xfrm_on_slide=False, idx=1, text="Body words"):
    sp_pr = xfrm(72, 300, 300, 80) if xfrm_on_slide else ""
    body = f'<a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>' if text else '<a:p><a:endParaRPr lang="en-US"/></a:p>'
    sp = (
        f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Body"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        f'<p:nvPr><p:ph type="body" idx="{idx}"{attrs}/></p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>'
        f"<p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp>"
    )
    return Slide(slide(sp), layout_rels())


PH_CASES = [
    {"attrs": ""},
    {"attrs": ' sz="half"'},
    {"attrs": ' sz="quarter"'},
    {"attrs": ' sz="full"'},
    {"attrs": ' orient="vert"'},
    {"attrs": ' orient="horz"'},
    {"attrs": ' sz="quarter" orient="vert" hasCustomPrompt="1"'},
]
PH_ALONE = [{"attrs": "", "idx": 7, "slide_xfrm": True}, {"attrs": ' sz="half" orient="vert"', "idx": 7, "slide_xfrm": True}]
PH_EMPTY = [{"attrs": "", "empty": True}, {"attrs": ' hasCustomPrompt="1"', "empty": True}]
deck("same-placeholder", [ph_slide(c["attrs"]) for c in PH_CASES], PH_CASES, {"ppt/slideLayouts/slideLayout1.xml": PH_LAYOUT})
deck("same-placeholder-alone", [ph_slide(c["attrs"], True, 7) for c in PH_ALONE], PH_ALONE)
deck("same-placeholder-empty", [ph_slide(c["attrs"], text=None) for c in PH_EMPTY], PH_EMPTY,
     {"ppt/slideLayouts/slideLayout1.xml": PH_LAYOUT})


# ── hyperlink colour ──────────────────────────────────────────────────────────────────────────
def link_para(own, hlink_clr):
    fill = f'<a:solidFill><a:srgbClr val="{own}"/></a:solidFill>' if own else ""
    ext = (
        '<a:extLst><a:ext uri="{A12FA001-AC4F-418D-AE19-62706E023703}">'
        f'<ahyp:hlinkClr xmlns:ahyp="http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor" val="{hlink_clr}"/>'
        "</a:ext></a:extLst>"
    ) if hlink_clr else ""
    return (f'<a:p><a:r><a:rPr lang="en-US" sz="4000">{fill}<a:hlinkClick r:id="rId2">{ext}</a:hlinkClick></a:rPr>'
            '<a:t>Linked words here</a:t></a:r></a:p>')


HLINK_CASES = [
    {"own": None, "hlink_clr": None},
    {"own": "FF0000", "hlink_clr": None},
    {"own": "FF0000", "hlink_clr": "tx"},
    {"own": "FF0000", "hlink_clr": "hlink"},
    {"own": None, "hlink_clr": "tx"},
]
deck("hlink", [
    Slide(slide(text_box(2, (36, 36, 640, 80), link_para(c["own"], c["hlink_clr"]))),
          layout_rels(("rId2", LINK_REL, "https://example.com/")).replace(
              f'Target="https://example.com/"/>', 'Target="https://example.com/" TargetMode="External"/>'))
    for c in HLINK_CASES], HLINK_CASES)


# ── a pattern fill with a colour missing, wherever a fill is painted ─────────────────────────
def patt(fg, bg, prst="lgCheck"):
    f = f'<a:fgClr><a:srgbClr val="{fg}"/></a:fgClr>' if fg else ""
    b = f'<a:bgClr><a:srgbClr val="{bg}"/></a:bgClr>' if bg else ""
    return f'<a:pattFill prst="{prst}">{f}{b}</a:pattFill>'


PATTERNS = [("FF0000", "0000FF"), (None, "0000FF"), ("FF0000", None), (None, None)]


def table(cell_fill="", tbl_fill=""):
    cell = (f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></a:txBody>'
            f'<a:tcPr>{cell_fill}</a:tcPr></a:tc>')
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(360, 36, 300, 160, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
        f'<a:tbl><a:tblPr>{tbl_fill}</a:tblPr><a:tblGrid><a:gridCol w="{150 * EMU}"/><a:gridCol w="{150 * EMU}"/></a:tblGrid>'
        f'<a:tr h="{80 * EMU}">{cell}{cell}</a:tr><a:tr h="{80 * EMU}">{cell}{cell}</a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>'
    )


def outlined_box(fill):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="4" name="Line"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(36, 236, 300, 140)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>'
        f'<a:ln w="{24 * EMU}">{fill}</a:ln></p:spPr></p:sp>'
    )


PATTERN_CASES = []
pattern_slides = []
for fg, bg in PATTERNS:
    p = patt(fg, bg)
    # The background, a table's cells, a table's own fill (cells unfilled), a shape's outline.
    pattern_slides.append(Slide(slide(table(cell_fill=p) + outlined_box(p), bg=f"<p:bg><p:bgPr>{p}<a:effectLst/></p:bgPr></p:bg>"),
                                layout_rels()))
    PATTERN_CASES.append({"fg": fg, "bg": bg, "where": "background, table cells, outline"})
    pattern_slides.append(Slide(slide(table(tbl_fill=p)), layout_rels()))
    PATTERN_CASES.append({"fg": fg, "bg": bg, "where": "table fill"})
deck("pattern", pattern_slides, PATTERN_CASES)

# ── autonum, the alphabets in full and large numbers ────────────────────────────────────────
ALPHABETS = ["alphaLcPeriod", "arabic1Minus", "arabic2Minus", "hebrew2Minus", "thaiAlphaPeriod",
             "hindiAlphaPeriod", "hindiAlpha1Period", "circleNumWdWhitePlain"]
LARGE = [150, 200, 219, 220, 221, 250, 300, 400, 500, 600, 700, 779, 780, 781, 782, 783, 784, 785,
         786, 800, 900, 999, 1000, 1500, 1559, 1560, 1561, 2000, 5000, 32767]
EA = ["ea1ChsPeriod", "ea1ChtPeriod", "ea1JpnChsDbPeriod", "ea1JpnKorPeriod", "arabicDbPeriod", "thaiNumPeriod",
      "hindiNumPeriod", "romanUcPeriod", "alphaUcPeriod", "circleNumDbPlain"]
EA_NUMBERS = [100, 101, 110, 111, 119, 120, 200, 999, 1000, 1001, 1010, 1100, 3999, 4000, 4999, 5000, 10000, 32767]


def numbered_boxes(scheme, numbers, per_box=25, size=800):
    boxes = ""
    for b in range(0, len(numbers), per_box):
        paras = "".join(
            f'<a:p><a:pPr marL="457200" indent="-457200"><a:buFont typeface="+mj-lt"/>'
            f'<a:buAutoNum type="{scheme}" startAt="{n}"/></a:pPr>'
            f'<a:r><a:rPr lang="en-US" sz="{size}"/><a:t>n{n}</a:t></a:r></a:p>'
            for n in numbers[b:b + per_box]
        )
        k = b // per_box
        boxes += text_box(2 + k, (18 + 175 * k, 12, 170, 390), paras)
    return Slide(slide(boxes), layout_rels())


AUTONUM2 = ([{"scheme": s, "numbers": list(range(1, 101))} for s in ALPHABETS]
            + [{"scheme": s, "numbers": LARGE} for s in ALPHABETS]
            + [{"scheme": s, "numbers": EA_NUMBERS} for s in EA])
deck("autonum2", [numbered_boxes(c["scheme"], c["numbers"]) for c in AUTONUM2], AUTONUM2)


# ── the gap between the category axis and its labels ─────────────────────────────────────────
def offset_part(size, offset, bar=False):
    extra = f'<c:lblAlgn val="ctr"/><c:lblOffset val="{offset}"/>'
    part = chart_space(bar_plot(extra, "l" if bar else "b", "b" if bar else "l", None, "bar" if bar else "col"))
    return part.replace(b'<a:defRPr sz="1400">', f'<a:defRPr sz="{size * 100}">'.encode())


OFFSET_CASES = [{"size": z, "offset": o} for z in (10, 24) for o in (0, 50, 100, 200, 500, 1000)] + [
    {"size": 14, "offset": o, "bar": True} for o in (0, 100, 1000)]
deck("lbloffset", chart_slides([offset_part(**c) for c in OFFSET_CASES]), OFFSET_CASES)


# ── hyperlinks: a stated underline, a link without a target, a mouse-over link ───────────────
HLINK2_CASES = [
    {"r_pr": 'lang="en-US" sz="4000"', "link": '<a:hlinkClick r:id="rId2"/>'},
    {"r_pr": 'lang="en-US" sz="4000" u="none"', "link": '<a:hlinkClick r:id="rId2"/>'},
    {"r_pr": 'lang="en-US" sz="4000" u="dbl"', "link": '<a:hlinkClick r:id="rId2"/>'},
    {"r_pr": 'lang="en-US" sz="4000"', "link": '<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>'},
    {"r_pr": 'lang="en-US" sz="4000"', "link": '<a:hlinkMouseOver r:id="rId2"/>'},
    {"r_pr": 'lang="en-US" sz="4000"', "link": '<a:hlinkClick r:id="rId2" highlightClick="1"/>'},
]
deck("hlink2", [
    Slide(slide(text_box(2, (36, 36, 640, 80), f'<a:p><a:r><a:rPr {c["r_pr"]}>{c["link"]}</a:rPr><a:t>Linked words here</a:t></a:r></a:p>')),
          layout_rels(("rId2", LINK_REL, "https://example.com/")).replace(
              'Target="https://example.com/"/>', 'Target="https://example.com/" TargetMode="External"/>'))
    for c in HLINK2_CASES], HLINK2_CASES)


# ── rows that may draw nothing: slide 1 without the row, each later slide with it ───────────
def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)  # noqa: E731
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def custom_shape(ah=""):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Custom"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(100, 60, 300, 200)}<a:custGeom><a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst>'
        f'<a:gdLst/>{ah}<a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
        '<a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="50" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>'
        '<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></p:spPr></p:sp>'
    )


AH = ('<a:ahLst><a:ahXY gdRefX="adj" minX="0" maxX="50000"><a:pos x="0" y="0"/></a:ahXY>'
      '<a:ahPolar gdRefAng="adj" minAng="0" maxAng="21600000"><a:pos x="50" y="50"/></a:ahPolar></a:ahLst>')


def words(latin, paras_extra="", lst=""):
    return text_box(2, (36, 36, 640, 300),
                    f'<a:p>{paras_extra}<a:r><a:rPr lang="en-US" sz="3200"><a:latin {latin}/></a:rPr>'
                    '<a:t>Words in a face</a:t></a:r></a:p>').replace("<a:lstStyle/>", lst or "<a:lstStyle/>")


def field(p_pr=""):
    return text_box(2, (36, 36, 640, 300),
                    f'<a:p><a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="probe"><a:rPr lang="en-US" sz="3200"/>{p_pr}'
                    '<a:t>Field words</a:t></a:fld></a:p>')


def tiled(dpi=""):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Tiled"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(36, 36, 400, 300)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:blipFill{dpi}><a:blip r:embed="rId3"/><a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/></a:blipFill></p:spPr></p:sp>'
    )


def bg(effects):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="E0F0FF"/></a:solidFill>{effects}</p:bgPr></p:bg>'


SHADOW = '<a:outerShdw blurRad="0" dist="101600" dir="2700000" algn="tl"><a:srgbClr val="FF0000"/></a:outerShdw>'
TILE = png(16, 16, (200, 40, 40))
SAME = {
    "same-adjust-handles": [Slide(slide(custom_shape()), layout_rels()), Slide(slide(custom_shape(AH)), layout_rels())],
    "same-font-hints": [Slide(slide(words('typeface="Calibri"')), layout_rels()),
                        Slide(slide(words('typeface="Calibri" panose="020F0502020204030204" pitchFamily="34" charset="0"')), layout_rels()),
                        Slide(slide(words('typeface="Calibri" pitchFamily="18" charset="-128"')), layout_rels())],
    "same-missing-face-hints": [Slide(slide(words('typeface="No Such Face Probe"')), layout_rels()),
                                Slide(slide(words('typeface="No Such Face Probe" pitchFamily="18"')), layout_rels()),
                                Slide(slide(words('typeface="No Such Face Probe" pitchFamily="34"')), layout_rels()),
                                Slide(slide(words('typeface="No Such Face Probe" pitchFamily="49" panose="02070309020205020404"')), layout_rels())],
    "same-field-ppr": [Slide(slide(field()), layout_rels()), Slide(slide(field('<a:pPr algn="r"/>')), layout_rels())],
    "same-default-paragraph": [Slide(slide(words('typeface="Calibri"')), layout_rels()),
                               Slide(slide(words('typeface="Calibri"', lst='<a:lstStyle><a:defPPr algn="ctr"><a:defRPr sz="1000"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:defRPr></a:defPPr></a:lstStyle>')), layout_rels())],
    "same-background-effects": [Slide(slide("", bg("")), layout_rels()),
                                Slide(slide("", bg(f"<a:effectLst>{SHADOW}</a:effectLst>")), layout_rels()),
                                Slide(slide("", bg(f'<a:effectDag><a:cont type="sib">{SHADOW}</a:cont></a:effectDag>')), layout_rels())],
    "same-blip-dpi": [Slide(slide(tiled()), layout_rels(("rId3", IMAGE_REL, "../media/tile.png")), media={"tile.png": TILE}),
                      Slide(slide(tiled(' dpi="72"')), layout_rels(("rId3", IMAGE_REL, "../media/tile.png")), media={"tile.png": TILE}),
                      Slide(slide(tiled(' dpi="300"')), layout_rels(("rId3", IMAGE_REL, "../media/tile.png")), media={"tile.png": TILE})],
}
for name, slides in SAME.items():
    deck(name, slides, [{"slide": i + 1} for i in range(len(slides))])


# Chart rows that may draw nothing, over a bar chart with labels shown.
def chart_with(ser_extra="", chart_extra="", space_extra="", values=None, f="Sheet1!$B$2:$B$6",
               pts_extra=None, count=None, before_plot="", invert=False, bubble=False):
    sers = ""
    for i, (rgb, vals) in enumerate(zip(COLOURS, values or VALUES)):
        n = count or len(vals)
        pts = "".join(f'<c:pt idx="{k}"{(pts_extra or {}).get(k, "")}><c:v>{v}</c:v></c:pt>' for k, v in enumerate(vals))
        num = (f'<c:numRef><c:f>{f}</c:f><c:numCache><c:formatCode>General</c:formatCode>'
               f'<c:ptCount val="{n}"/>{pts}</c:numCache></c:numRef>')
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="{int(invert)}"/>'
            '<c:dLbls><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:showLegendKey val="0"/><c:showVal val="1"/>'
            '<c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>'
            f'<c:cat>{str_cache(CATEGORIES)}</c:cat><c:val>{num}</c:val>{ser_extra}</c:ser>'
        )
    plot = (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
            f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{cat_ax()}{val_ax()}')
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/>{before_plot}<c:chart><c:autoTitleDeleted val="1"/>{chart_extra}<c:plotArea><c:layout/>'
        f'{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f'<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{space_extra}</c:chartSpace>'
    ).encode()


PIVOT = ('<c:pivotFmts><c:pivotFmt><c:idx val="0"/><c:spPr><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></c:spPr>'
         '<c:marker><c:symbol val="none"/></c:marker></c:pivotFmt></c:pivotFmts>')
SAME_CHARTS = {
    "same-chart-formula": [chart_with(), chart_with(f="Other!$Z$9:$Z$13")],
    "same-chart-pivot-formats": [chart_with(), chart_with(chart_extra=PIVOT)],
    "same-chart-visible-only": [chart_with(), chart_with().replace(b'<c:plotVisOnly val="1"/>', b'<c:plotVisOnly val="0"/>')],
    "same-chart-auto-axis": [chart_with(), chart_with().replace(b'<c:auto val="1"/>', b'<c:auto val="0"/>')],
    "same-chart-point-count": [chart_with(), chart_with(count=7)],
    "same-chart-point-format": [chart_with(), chart_with(pts_extra={1: ' formatCode="0.00%"'})],
}
for name, parts in SAME_CHARTS.items():
    deck(name, chart_slides(parts), [{"slide": i + 1} for i in range(len(parts))])


# ── batch 3: chart colour map override, category formula, bubble 3D, inverted fills ─────────
def accent_bars(space_extra=""):
    part = chart_with(space_extra=space_extra)
    return (part.replace(b'<a:srgbClr val="FF0000"/>', b'<a:schemeClr val="accent1"/>')
            .replace(b'<a:srgbClr val="0000FF"/>', b'<a:schemeClr val="accent2"/>'))


SWAP_MAP = ('<c:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent3" accent2="accent4" '
            'accent3="accent5" accent4="accent6" accent5="accent1" accent6="accent2" hlink="hlink" folHlink="folHlink"/>')
INVERT = ('<c:extLst><c:ext uri="{6F2FDCE9-48DA-4B69-8628-5D25D57E0C8C}" xmlns:c14="http://schemas.microsoft.com/office/drawing/2007/8/2/chart">'
          '<c14:invertSolidFillFmt><c14:spPr xmlns:c14="http://schemas.microsoft.com/office/drawing/2007/8/2/chart">'
          '<a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></c14:spPr></c14:invertSolidFillFmt></c:ext></c:extLst>')
NEGATIVE = [[18, -12, 12, 26, -8], [8, 14, -22, 6, 12]]


def with_clr_map(part, mapping):
    # c:clrMapOvr follows c:roundedCorners (and c:date1904, c:lang) in the chart space.
    return part.replace(b'<c:roundedCorners val="0"/>', b'<c:roundedCorners val="0"/>' + mapping.encode())


def invert_part(ext):
    part = chart_with(values=NEGATIVE, invert=True)
    if ext:
        part = part.replace(b'</c:val>', b'</c:val>' + ext.encode())
    return part


SAME_CHARTS3 = {
    "same-chart-category-formula": [chart_with(), chart_with().replace(b"Sheet1!$A$2:$A$6", b"Other!$Q$1:$Q$5")],
    "same-chart-invert-format": [invert_part(""), invert_part(INVERT)],
}
SAME_CHARTS3["same-chart-colour-map"] = [accent_bars(), with_clr_map(accent_bars(), SWAP_MAP)]
for name, parts in SAME_CHARTS3.items():
    deck(name, chart_slides(parts), [{"slide": i + 1} for i in range(len(parts))])


def bubble_part(group_3d=None, ser_3d=None):
    sers = ""
    for i, (rgb, vals) in enumerate(zip(COLOURS, VALUES)):
        b3 = f'<c:bubble3D val="{int(ser_3d)}"/>' if ser_3d is not None else ""
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="0"/><c:xVal>{num_cache([1, 2, 3, 4, 5])}</c:xVal><c:yVal>{num_cache(vals)}</c:yVal>'
            f'<c:bubbleSize>{num_cache([3, 5, 2, 4, 6])}</c:bubbleSize>{b3}</c:ser>'
        )
    g3 = f'<c:bubble3D val="{int(group_3d)}"/>' if group_3d is not None else ""
    plot = (f'<c:bubbleChart><c:varyColors val="0"/>{sers}{g3}<c:bubbleScale val="100"/><c:showNegBubbles val="0"/>'
            '<c:axId val="1"/><c:axId val="2"/></c:bubbleChart>'
            '<c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/>'
            '<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>' + val_ax())
    return chart_space(plot)


BUBBLE_CASES = [{}, {"group_3d": 1}, {"group_3d": 0}, {"ser_3d": 1}]
if STOPPING:
    deck("same-bubble-3d", chart_slides([bubble_part(**c) for c in BUBBLE_CASES]), BUBBLE_CASES)


# ── batch 4: picture effects, a background effect DAG over a coloured master, deck-wide rtl ──
RED = png(32, 32, (220, 30, 30))
BLUE = png(32, 32, (30, 30, 220))
IMG_PROPS = ('<a:extLst><a:ext uri="{{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}}">'
             '<a14:imgProps xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">'
             '<a14:imgLayer r:embed="rId4"><a14:imgEffect>{effect}</a14:imgEffect></a14:imgLayer>'
             '</a14:imgProps></a:ext></a:extLst>')


def picture(effect=None):
    ext = IMG_PROPS.format(effect=effect) if effect else ""
    pic = (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rId3">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(100, 60, 300, 240)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )
    return Slide(slide(pic), layout_rels(("rId3", IMAGE_REL, "../media/red.png"), ("rId4", IMAGE_REL, "../media/blue.png")),
                 media={"red.png": RED, "blue.png": BLUE})


EFFECTS = [None, "<a14:artisticBlur/>", '<a14:brightnessContrast bright="50000" contrast="-20000"/>',
           '<a14:saturation sat="0"/>', '<a14:backgroundRemoval t="10000" b="90000" l="10000" r="90000"/>']
deck("same-picture-effects", [picture(e) for e in EFFECTS], [{"effect": e} for e in EFFECTS])

YELLOW_MASTER_BG = '<p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def yellow_master():
    import zipfile as _z
    master = _z.ZipFile(deck_at(FIXTURES_COMMIT, BASE)).read("ppt/slideMasters/slideMaster1.xml").decode()
    return master.replace('<p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>', YELLOW_MASTER_BG).encode()


DAG = f'<a:effectDag><a:cont type="sib">{SHADOW}</a:cont></a:effectDag>'
DAG_EMPTY = '<a:effectDag/>'
deck("same-background-dag", [Slide(slide(""), layout_rels()),
                             Slide(slide("", bg(DAG)), layout_rels()),
                             Slide(slide("", bg(DAG_EMPTY)), layout_rels()),
                             Slide(slide("", bg("<a:effectLst/>")), layout_rels())],
     [{"bg": None}, {"bg": "effectDag sib shadow"}, {"bg": "empty effectDag"}, {"bg": "empty effectLst"}],
     {"ppt/slideMasters/slideMaster1.xml": yellow_master()})


def rtl_presentation():
    import zipfile as _z
    pres = _z.ZipFile(deck_at(FIXTURES_COMMIT, BASE)).read("ppt/presentation.xml").decode()
    return pres.replace('autoCompressPictures="0"', 'autoCompressPictures="0" rtl="1"').encode()


RTL_TEXT = text_box(2, (36, 36, 640, 300), '<a:p><a:r><a:rPr lang="en-US" sz="3200"/><a:t>Words, then more words.</a:t></a:r></a:p>'
                    '<a:p><a:pPr marL="342900" indent="-342900"><a:buAutoNum type="arabicPeriod"/></a:pPr>'
                    '<a:r><a:rPr lang="en-US" sz="3200"/><a:t>Numbered</a:t></a:r></a:p>')
deck("pair-rtl-a", [Slide(slide(RTL_TEXT), layout_rels())], [{"rtl": False}])
deck("pair-rtl-b", [Slide(slide(RTL_TEXT), layout_rels())], [{"rtl": True}],
     {"ppt/presentation.xml": rtl_presentation()})


# A table's own effects over filled cells.
CELL_FILL = '<a:solidFill><a:srgbClr val="C0E0FF"/></a:solidFill>'
deck("same-table-effects", [
    Slide(slide(table(cell_fill=CELL_FILL)), layout_rels()),
    Slide(slide(table(cell_fill=CELL_FILL, tbl_fill=f"<a:effectLst>{SHADOW}</a:effectLst>")), layout_rels()),
    Slide(slide(table(cell_fill=CELL_FILL, tbl_fill=f'<a:effectDag><a:cont type="sib">{SHADOW}</a:cont></a:effectDag>')), layout_rels()),
], [{"tblPr": None}, {"tblPr": "effectLst outer shadow"}, {"tblPr": "effectDag outer shadow"}])


# ── batch 5: effect containers on shapes, a group's effects, a linked SVG ───────────────────
def filled_shape(effects="", sid=2, box=(100, 60, 300, 200)):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Shape {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>{effects}</p:spPr></p:sp>'
    )


SHAPE_DAG = [
    "",
    "<a:effectDag/>",
    f'<a:effectDag><a:cont type="sib">{SHADOW}</a:cont></a:effectDag>',
    f'<a:effectDag><a:cont type="tree">{SHADOW}</a:cont></a:effectDag>',
    f"<a:effectLst>{SHADOW}</a:effectLst>",
]
deck("same-shape-dag", [Slide(slide(filled_shape(e)), layout_rels()) for e in SHAPE_DAG],
     [{"effects": e} for e in SHAPE_DAG])


def group(effects):
    return (
        '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="10" name="Group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f'<p:grpSpPr><a:xfrm><a:off x="{100 * EMU}" y="{60 * EMU}"/><a:ext cx="{400 * EMU}" cy="{240 * EMU}"/>'
        f'<a:chOff x="{100 * EMU}" y="{60 * EMU}"/><a:chExt cx="{400 * EMU}" cy="{240 * EMU}"/></a:xfrm>{effects}</p:grpSpPr>'
        + filled_shape("", 11, (100, 60, 160, 120)) + filled_shape("", 12, (340, 180, 160, 120)) + "</p:grpSp>"
    )


GROUP_FX = ["", f"<a:effectLst>{SHADOW}</a:effectLst>", f'<a:effectDag><a:cont type="sib">{SHADOW}</a:cont></a:effectDag>']
deck("same-group-effects", [Slide(slide(group(e)), layout_rels()) for e in GROUP_FX], [{"effects": e} for e in GROUP_FX])


def svg_picture(link):
    ext = ('<a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}">'
           '<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:link="rId5"/>'
           '</a:ext></a:extLst>') if link else ""
    pic = (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rId3">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(100, 60, 300, 240)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )
    rels = layout_rels(("rId3", IMAGE_REL, "../media/red.png"), ("rId5", IMAGE_REL, "file:///nonexistent/probe.svg"))
    rels = rels.replace('Target="file:///nonexistent/probe.svg"/>', 'Target="file:///nonexistent/probe.svg" TargetMode="External"/>')
    return Slide(slide(pic), rels, media={"red.png": RED})


deck("same-linked-svg", [svg_picture(False), svg_picture(True)], [{"link": False}, {"link": True}])


with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
