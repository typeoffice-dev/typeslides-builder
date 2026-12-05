"""Writes the decks of the ext-uris probe: each extension element the unprobed-rows decks and
TypeCORE's undrawn-parts decks write, once under the extension URI those decks give it and once
under a URI no schema names, so what PowerPoint keeps of each on a save tells whether it reads
the element under that URI.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<case>-<named|control>.pptx and <out dir>/cases.json: per deck, the element,
the URI it stands under and the part it stands in.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, PROBES)
sys.path.insert(0, os.path.join(PROBES, "unprobed-rows"))
sys.path.insert(0, os.path.join(PROBES, "chart-3d"))

from parts import CHART_REL, CHART_TYPE, EXT, IMAGE_REL, PICTURE, layout_rels, picture, rect, solid  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

import chart_parts  # noqa: E402

# The fixture the decks are written over: a 720 x 405 pt slide, one empty layout, Calibri.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LOCKED = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
A14 = "http://schemas.microsoft.com/office/drawing/2010/main"
IS_CANVAS_URI = "{42C33886-CC25-47F2-ACA8-312CCD89CECE}"
# The control URI: a GUID no schema or product names.
CONTROL = "{5347A0E1-0000-4000-8000-00000000C0DE}"
TRIANGLE = ('<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>'
            '<a:path w="100" h="100"><a:moveTo><a:pt x="50" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo>'
            '<a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>')


def ext_under(uri, name, attrs="", inner="", tag="a"):
    """An extension list holding the element `name` of [`EXT`] under `uri`."""
    _, prefix, ns = EXT[name]
    body = f'<{prefix}:{name} xmlns:{prefix}="{ns}"{attrs}>{inner}</{prefix}:{name}>'
    return f'<{tag}:extLst><{tag}:ext uri="{uri}">{body}</{tag}:ext></{tag}:extLst>'


def sketch(uri):
    props = ext_under(uri, "lineSketchStyleProps", ' sd="1219033472"',
                      f"{TRIANGLE}<ask:type><ask:lineSketchFreehand/></ask:type>")
    line = f'<a:ln w="76200">{solid("000000")}{props}</a:ln>'
    return Slide(slide_xml(rect(2, (160, 80, 400, 245), "<a:noFill/>", line=line)), layout_rels())


def live_feed(uri):
    nv = ext_under(uri, "liveFeedProps", "", "<alf:backgroundProps><alf:Blur/></alf:backgroundProps>")
    return Slide(slide_xml(rect(2, (160, 80, 400, 245), solid("008080"), text="Shape", nv_ext=nv)), layout_rels())


def image_formula(uri):
    pic_ext = ext_under(uri, "imageFormula", ' formula="=IMAGE(&quot;https://example.com/a.png&quot;)"')
    return Slide(slide_xml(picture(2, (160, 80, 400, 250), pic_ext=pic_ext)),
                 layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png")), media={"quadrants.png": PICTURE})


def cameo(uri):
    ph_ext = ext_under(uri, "phTypeExt", "", "<p232:type><p232:cameo/></p232:type>", tag="p")
    tree = ('<p:sp><p:nvSpPr><p:cNvPr id="7" name="Placeholder"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
            f'<p:nvPr><p:ph type="pic" idx="13">{ph_ext}</p:ph></p:nvPr></p:nvSpPr><p:spPr>{xfrm(36, 200, 300, 150)}'
            f'{solid("C0E0FF")}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/>'
            '<a:t>Placeholder</a:t></a:r></a:p></p:txBody></p:sp>')
    return Slide(slide_xml(tree), layout_rels())


def canvas(uri):
    grp_ext = f'<a:extLst><a:ext uri="{uri}"><a14:isCanvas xmlns:a14="{A14}" val="1"/></a:ext></a:extLst>'
    x, y, w, h = 60, 60, 600, 280
    e = 12700
    child = ('<a:sp><a:nvSpPr><a:cNvPr id="3" name="Rectangle"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
             f'{xfrm(340, 0, 200, 100)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{solid("C0E0FF")}</a:spPr></a:sp>')
    tree = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(x, y, w, h, "p:xfrm")}<a:graphic><a:graphicData uri="{LOCKED}">'
        f'<lc:lockedCanvas xmlns:lc="{LOCKED}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr>{grp_ext}</a:cNvGrpSpPr>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w * e}" cy="{h * e}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w * e}" cy="{h * e}"/></a:xfrm></a:grpSpPr>{child}</lc:lockedCanvas></a:graphicData></a:graphic>'
        '</p:graphicFrame>'
    )
    return Slide(slide_xml(tree), layout_rels())


P15 = "http://schemas.microsoft.com/office/powerpoint/2012/main"
TRACKING_URI = "{FD5EFAAD-0ECE-453E-9831-46B23BE46B34}"


def tracking(uri):
    """The presentation's extension list holding `p15:chartTrackingRefBased` under `uri`, as the
    bytes of `ppt/presentation.xml` (a plain slide beside it)."""
    pres = zipfile.ZipFile(deck_at(FIXTURES_COMMIT, BASE)).read("ppt/presentation.xml").decode()
    ext = (f'<p:extLst><p:ext uri="{uri}"><p15:chartTrackingRefBased xmlns:p15="{P15}"/></p:ext>'
           "</p:extLst>")
    return pres.replace("</p:presentation>", ext + "</p:presentation>").encode()


# case: (element, the URI the probes give it, the slide, the part it stands in)
CASES = {
    "sketch": ("ask:lineSketchStyleProps", EXT["lineSketchStyleProps"][0], sketch),
    "live-feed": ("alf:liveFeedProps", EXT["liveFeedProps"][0], live_feed),
    "image-formula": ("aif:imageFormula", EXT["imageFormula"][0], image_formula),
    "cameo": ("p232:phTypeExt", EXT["phTypeExt"][0], cameo),
    "canvas": ("a14:isCanvas", IS_CANVAS_URI, canvas),
}


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    written = {}
    for case, (element, uri, slide) in CASES.items():
        for kind, at in (("named", uri), ("control", CONTROL)):
            name = f"{case}-{kind}"
            write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), [slide(at)])
            written[name] = {"element": element, "uri": at, "part": "ppt/slides/slide1.xml"}
    for kind, at in (("named", TRACKING_URI), ("control", CONTROL)):
        name = f"tracking-{kind}"
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"),
                   [sketch(CONTROL)], replace={"ppt/presentation.xml": tracking(at)})
        written[name] = {"element": "p15:chartTrackingRefBased", "uri": at, "part": "ppt/presentation.xml"}
    # A deck holding a chart and no presentation extension: whether PowerPoint writes the
    # tracking flag of its own accord on a save.
    frame = (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                         ("rId2", CHART_REL, "../charts/chart1.xml"))
    part = chart_parts.space(chart_parts.flat_bars())
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "tracking-chart.pptx"),
               [Slide(slide_xml(frame), rels, parts={"ppt/charts/chart1.xml": (CHART_TYPE, part)})])
    written["tracking-chart"] = {"element": "p15:chartTrackingRefBased", "uri": "", "part": "ppt/presentation.xml"}
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(written, f, indent=1)


main()
