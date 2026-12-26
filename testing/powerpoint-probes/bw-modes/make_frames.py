"""Writes the decks that ask what `bwMode` does on what holds no `a:spPr` of its own.

Usage: python3 -I make_frames.py <out dir>
Writes <out dir>/frames.pptx (slide 1: a column chart per mode of FRAME_MODES, slide 2: a table per
mode, the mode stated by the `p:graphicFrame`; slide 3: four charts stating no mode, whose lines and
words are coloured) and <out dir>/groups.pptx (slide 1: a group per mode of
GROUP_MODES, a row each, of four rectangles stating no mode, `auto`, `gray` and `black`; slides 2 to 4: a
picture and a slide background without `a15:backgroundPr` and with it, its `bwMode`, `bwPure` and
`bwNormal` stating `black`, in the picture's `p:cNvPicPr` and in `p:bgPr`), and frames.json, the names of
their items in order. Two squares stating `clr`, filled FF00FF, stand at MARKS on every slide: where they
stand in a capture places the rest.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "chart-3d"))

from chart_parts import cat_ax, series, space, val_ax  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
KIND = "http://schemas.openxmlformats.org/drawingml/2006"
LAYOUT = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
PICTURE = ("rId3", IMAGE_REL, "../media/quads.png")
# The slide is 720 x 405 pt.
MARKS = [(2, 2, 10, 10), (708, 393, 10, 10)]
FRAME_MODES = [None, "auto", "clr", "gray", "ltGray", "invGray", "grayWhite", "blackGray", "blackWhite", "black", "white", "hidden"]
GROUP_MODES = [None, "auto", "clr", "gray", "white", "black", "blackWhite", "hidden"]
CHILD_MODES = [None, "auto", "gray", "black"]
QUADS = png(64, 64, lambda x, y: [(220, 30, 30), (30, 180, 60), (30, 60, 220), (255, 255, 255)][(x >= 32) + 2 * (y >= 32)])
BACKGROUND_PR = ('<a:ext uri="{A998136B-4AC2-44c3-8CCF-79AB77ABDD1D}"><a15:backgroundPr '
                 'xmlns:a15="http://schemas.microsoft.com/office/drawing/2012/main" bwMode="black" bwPure="black" '
                 'bwNormal="black" targetScreenSize="1024x768"/></a:ext>')


def attr(mode):
    return f' bwMode="{mode}"' if mode else ""


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def shape(sid, box, look, mode=None, text=""):
    body = (f'<p:txBody><a:bodyPr anchor="ctr" lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r>'
            f'<a:rPr lang="en-US" sz="2000" b="1">{solid(text)}<a:latin typeface="Arial"/></a:rPr><a:t>Text</a:t></a:r></a:p>'
            "</p:txBody>") if text else ""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Item {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr{attr(mode)}>'
            f'{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{look}</p:spPr>{body}</p:sp>')


NO_LINE = "<a:ln><a:noFill/></a:ln>"
MARKED = "".join(shape(900 + i, box, solid("FF00FF") + NO_LINE, "clr") for i, box in enumerate(MARKS))


def frame(sid, box, inner, kind, mode):
    return (f'<p:graphicFrame{attr(mode)}><p:nvGraphicFramePr><p:cNvPr id="{sid}" name="Item {sid}"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData uri="{KIND}/{kind}">{inner}</a:graphicData>'
            "</a:graphic></p:graphicFrame>")


def cell(i):
    return (20 + (i % 4) * 172, 18 + (i // 4) * 126, 160, 116)


def charts():
    plot = ('<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
            f'{series(2)}<c:gapWidth val="80"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{cat_ax()}{val_ax()}')
    tree, rels, parts = MARKED, [], {}
    for i, mode in enumerate(FRAME_MODES):
        parts[f"ppt/charts/bw{i + 1}.xml"] = (CHART_TYPE, space(plot, view="", walls=""))
        rels.append((f"rId{i + 10}", CHART_REL, f"../charts/bw{i + 1}.xml"))
        inner = f'<c:chart xmlns:c="{KIND}/chart" r:id="rId{i + 10}"/>'
        tree += frame(i + 2, cell(i), inner, "chart", mode)
    return Slide(slide_xml(tree), relationships(LAYOUT, *rels), parts=parts)


def coloured_charts():
    """Lines with markers, columns outlined over a filled chart area, a pie and areas, their words coloured."""
    def ln(rgb, width=38100):
        return f'<a:ln w="{width}">{solid(rgb)}</a:ln>'

    def ser(i, look, marker=""):
        return (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr>{look}</c:spPr>{marker}<c:cat><c:strLit><c:ptCount val="3"/>'
                + "".join(f'<c:pt idx="{k}"><c:v>{name}</c:v></c:pt>' for k, name in enumerate("ABC"))
                + '</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>'
                + "".join(f'<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>' for k, v in enumerate(([3, 8, 5], [7, 4, 9])[i]))
                + "</c:numLit></c:val></c:ser>")

    def part(plot, axes=True):
        words = (f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1200" b="1">{solid("0000FF")}</a:defRPr></a:pPr>'
                 '<a:endParaRPr lang="en-US"/></a:p></c:txPr>')
        body = space(plot + (cat_ax() + val_ax() if axes else ""), view="", walls="", tx_pr=words).decode()
        return body.replace("<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:txPr>",
                            f'<c:spPr>{solid("FFF2CC")}{ln("00B050")}</c:spPr><c:txPr>').encode()

    ids = '<c:axId val="1"/><c:axId val="2"/>'
    marker = f'<c:marker><c:symbol val="diamond"/><c:size val="12"/><c:spPr>{solid("FFC000")}{ln("FF0000", 12700)}</c:spPr></c:marker>'
    plots = [
        (f'<c:lineChart><c:grouping val="standard"/>{ser(0, ln("FF0000"), marker)}{ser(1, ln("00B050"), "<c:marker><c:symbol val=\"none\"/></c:marker>")}<c:marker val="1"/>{ids}</c:lineChart>', True),
        (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{ser(0, solid("4472C4") + ln("FF0000"))}{ser(1, solid("FFC000") + ln("00B050"))}<c:gapWidth val="80"/>{ids}</c:barChart>', True),
        (f'<c:pieChart><c:varyColors val="0"/>{ser(0, solid("4472C4") + ln("FF0000"))}</c:pieChart>', False),
        (f'<c:areaChart><c:grouping val="stacked"/>{ser(0, solid("4472C4") + ln("FF0000"))}{ser(1, solid("FFC000"))}{ids}</c:areaChart>', True),
    ]
    tree, rels, parts = MARKED, [], {}
    for i, (plot, axes) in enumerate(plots):
        parts[f"ppt/charts/bw{i + 21}.xml"] = (CHART_TYPE, part(plot, axes))
        rels.append((f"rId{i + 10}", CHART_REL, f"../charts/bw{i + 21}.xml"))
        box = (20 + (i % 2) * 344, 18 + (i // 2) * 190, 332, 180)
        tree += frame(i + 2, box, f'<c:chart xmlns:c="{KIND}/chart" r:id="rId{i + 10}"/>', "chart", None)
    return Slide(slide_xml(tree), relationships(LAYOUT, *rels), parts=parts)


def tables():
    def tc(text, fill, colour):
        border = "".join(f'<a:{side} w="38100">{solid(rgb)}</a:{side}>' for side, rgb in
                         (("lnL", "FF0000"), ("lnR", "FF0000"), ("lnT", "00B050"), ("lnB", "00B050")))
        return (f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400" b="1">{solid(colour)}'
                f'<a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r></a:p></a:txBody><a:tcPr>{border}{fill}</a:tcPr></a:tc>')

    def tr(cells):
        return f'<a:tr h="{round(50 * 12700)}">{"".join(cells)}</a:tr>'

    table = ("<a:tbl><a:tblPr/><a:tblGrid>" + f'<a:gridCol w="{round(78 * 12700)}"/>' * 2 + "</a:tblGrid>"
             + tr([tc("Head", solid("4472C4"), "FFFFFF"), tc("Red", solid("CFD5EA"), "FF0000")])
             + tr([tc("Blue", "<a:noFill/>", "0000FF"), tc("Gold", solid("C00000"), "FFC000")]) + "</a:tbl>")
    tree = MARKED + "".join(frame(i + 2, cell(i), table, "table", mode) for i, mode in enumerate(FRAME_MODES))
    return Slide(slide_xml(tree), relationships(LAYOUT))


def groups():
    tree = MARKED
    for row, mode in enumerate(GROUP_MODES):
        box = (20, 18 + row * 46, 676, 36)
        inner = xfrm(*box).replace("</a:xfrm>", "") + "".join(
            f'<a:{tag} {a}="{round(box[k] * 12700)}" {b}="{round(box[k + 1] * 12700)}"/>'
            for tag, a, b, k in (("chOff", "x", "y", 0), ("chExt", "cx", "cy", 2))) + "</a:xfrm>"
        children = "".join(
            shape(100 + row * 10 + column, (20 + column * 172, box[1], 160, 36),
                  solid("ED7D31") + f'<a:ln w="50800">{solid("4472C4")}</a:ln>', child, "70AD47")
            for column, child in enumerate(CHILD_MODES))
        tree += (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{row + 2}" name="Group {row + 2}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
                 f"<p:grpSpPr{attr(mode)}>{inner}</p:grpSpPr>{children}</p:grpSp>")
    return Slide(slide_xml(tree), relationships(LAYOUT))


def background(picture_ext="", slide_ext=""):
    """A picture over a background filled 5B9BD5, each with the extension list its argument names."""
    def listed(ext):
        return f"<a:extLst>{ext}</a:extLst>" if ext else ""

    # p:bgPr takes a p:extLst.
    bg = (f'<p:bg><p:bgPr>{solid("5B9BD5")}<a:effectLst/>'
          + (f'<p:extLst>{slide_ext.replace("<a:ext ", "<p:ext ").replace("</a:ext>", "</p:ext>")}</p:extLst>' if slide_ext else "")
          + "</p:bgPr></p:bg>")
    picture = (f'<p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture 2"/><p:cNvPicPr>{listed(picture_ext)}</p:cNvPicPr><p:nvPr/></p:nvPicPr>'
               '<p:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
               f'<p:spPr>{xfrm(260, 100, 200, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')
    return Slide(slide_xml(MARKED + picture, bg=bg), relationships(LAYOUT, PICTURE), media={"quads.png": QUADS})


def main(out):
    os.makedirs(out, exist_ok=True)
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "frames.pptx"), [charts(), tables(), coloured_charts()])
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "groups.pptx"),
               [groups(), background(), background(picture_ext=BACKGROUND_PR), background(slide_ext=BACKGROUND_PR)])
    with open(os.path.join(out, "frames.json"), "w") as f:
        json.dump({"frames": [m or "none" for m in FRAME_MODES], "groups": [m or "none" for m in GROUP_MODES],
                   "children": [m or "none" for m in CHILD_MODES],
                   "backgrounds": ["none", "in the picture's cNvPicPr", "in p:bgPr"]}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
