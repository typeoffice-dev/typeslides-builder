"""Writes the sketched-outline probe decks into <out dir>.

Every slide holds one shape in the box (3, 2.5)-(7, 5) in, filled blue (4472C4) under a 2 pt red
(C00000) outline, beside the two magenta markers of the shape-editing decks. The outline carries
`ask:lineSketchStyleProps` (extension `{C807C97D-BFC1-408E-A445-0C87EB9F89A2}`) as PowerPoint
16.114 writes it when a sketch style is picked: the shape's own preset geometry, a seed and the
sketch type, while `spPr` holds the sketched path as a custom geometry of two paths, the outline
alone (`fill="none"`) and the fill alone (`stroke="0"`). SKETCHED_RECT is the path PowerPoint wrote
for a 4 by 2.5 in rectangle under `lineSketchScribble` and seed 1219033472.

  sk-draw.pptx   one case per slide, CASES in order
  sk-text.pptx   the words "Words here" left and top in a sketched shape whose extension stores an
                 ellipse, beside the same words in a plain ellipse and a plain rectangle, and in a
                 preset rectangle whose extension stores an ellipse
  sk-line.pptx   a straight line stored in the extension: a connector and a shape with the preset
                 line in spPr, a shape with the pentagon in spPr; no fill
  sk-vrt.pptx    the VRT case's deck before PowerPoint saves it (testing/vrt/cases/sketched-outlines):
                 a rectangle under the curved style, an ellipse holding words under the freehand
                 style, a triangle under the scribble style, an unfilled arc under the scribble
                 style, a picture under the freehand style storing a rounded rectangle, a text box
                 with no fill sized to its words under the curved style, each with the pentagon in
                 spPr, which PowerPoint's save replaces with the sketched path
  sk-matrix.pptx one sketched shape per slide over the pentagon, for PowerPoint's save to replace:
                 MATRIX_GEOMETRIES x MATRIX_BOXES x MATRIX_SEEDS x the three styles, filled
  sk-open.pptx   one sketched shape per slide over the pentagon, OPEN_CASES in order: a filled arc and
                 can, stored custom paths whose w and h do not divide the box or that hold a quadratic
                 or a three-quarter arc or an almost vertical side, a box 5000 EMU tall, a shape with
                 no fill element under a style's fill reference 0 and 1, adjusted presets
  sk-presets.pptx  every preset of ../path-validity/preset-names.txt sketched over the pentagon, the
                 styles in turn, filled
  sk-seed.pptx   a rectangle sketched over the pentagon whose sketch states no seed
  sk-picture.pptx a picture in the box under a plain 2 pt red line, for picking a style on screen
  sk-ph.pptx     a title placeholder stating no geometry (its master's title is a rectangle) under a
                 plain 2 pt red line, for picking a style on screen; sk-ph-ellipse.pptx the same
                 with the master's title an ellipse
  sk-cust.pptx   stored custom paths a preset's definition would hold otherwise: two quarter arcs
                 one after the other, a subpath closed before its last line, and three arcs of a
                 sixth of a turn one after the other
  sk-guide.pptx  stored custom paths whose vertices stand on multiply-divide guides: `*/ 207 w 5888`
                 and `*/ 161 h 736`, exactly a half unit past a whole one multiplied first (x·w/z)
                 and just under it divided first (x·(w/z)), then `*/ 169 w 9984` and
                 `*/ 119 h 544`, the same half multiplied first and just over it divided first; a
                 path at the box's own size, a path of no size
  sk-box.pptx    one element per slide over the pentagon, for PowerPoint's save to replace, BOX_CASES in
                 order: text boxes holding words sized to them (spAutoFit) with no fill, with no fill
                 element and no style, and filled; the speech bubbles the Callout component writes,
                 square and rounded, filled
  sk-kinds.pptx  one element per slide in the box under a plain 2 pt red line, for a sketch style
                 picked on screen, KINDS in order: text boxes with no fill and filled, each sized to
                 its words (spAutoFit), placeholders stating no geometry (body, centred title,
                 subtitle, date, footer, slide number), the speech-bubble preset the Callout
                 component writes, and a filled rectangle with no line (`a:ln` holding `a:noFill`)
  sk-ui.pptx     plain 2 pt red lines for a sketch style picked on screen: a straight connector
                 across (3, 3.75)-(7, 3.75) in, an elbow connector in the box, a shape whose
                 preset is a line across the same place, then in the box a shape whose preset is a
                 line, one whose preset is an arc and one of an open custom path

Usage: python3 -I make_decks.py <out dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "shape-editing"))
from make_screen_decks import BASE, FIXTURES_COMMIT, deck, markers, prst, solid, sp, xfrm  # noqa: E402

sys.path.insert(0, os.path.join(HERE, ".."))
from probe_deck import (  # noqa: E402
    IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck,
)

BOX = (3.0, 2.5, 4.0, 2.5)
W, H = 3657600, 2286000
URI = "{C807C97D-BFC1-408E-A445-0C87EB9F89A2}"
ASK = "http://schemas.microsoft.com/office/drawing/2018/sketchyshapes"
SEED = 1219033472

# The two paths PowerPoint 16.114 wrote for the rectangle above (scribble, seed 1219033472): a
# move to the first point, then cubic Beziers of three points each, then a close.
OUTLINE = (
    "0,0 128399,-63070 461234,14648 595666,0 730098,-14648 953651,64972 1154757,0 1355863,-64972 "
    "1475708,8250 1677271,0 1878834,-8250 2081277,20924 2199785,0 2318293,-20924 2628735,7844 "
    "2795451,0 2962167,-7844 3285499,62348 3657600,0 3663513,114062 3628518,323666 3657600,502920 "
    "3686682,682174 3609421,876635 3657600,1097280 3705779,1317925 3637953,1481531 3657600,1600200 "
    "3677247,1718869 3583523,2077749 3657600,2286000 3445396,2335513 3424362,2261223 3208238,2286000 "
    "2992114,2310777 2900409,2226544 2612571,2286000 2324733,2345456 2352371,2255207 2126633,2286000 "
    "1900895,2316793 1817034,2262772 1530967,2286000 1244900,2309228 1213702,2267756 1081605,2286000 "
    "949508,2304244 782186,2242635 668818,2286000 555450,2329365 169506,2282462 0,2286000 "
    "-68964,2029212 66239,1813006 0,1691640 -66239,1570274 41491,1377848 0,1188720 -41491,999592 "
    "69149,803944 0,571500 -69149,339056 35201,151328 0,0"
)
FILL = (
    "0,0 240053,-53960 258559,6888 485938,0 713317,-6888 738351,28058 898725,0 1059099,-28058 "
    "1339606,21621 1494391,0 1649176,-21621 1755286,18615 1980329,0 2205372,-18615 2249324,27766 "
    "2466267,0 2683210,-27766 2808909,18673 3061934,0 3314959,-18673 3415914,25478 3657600,0 "
    "3708835,147744 3605385,357951 3657600,617220 3709815,876489 3634934,1017649 3657600,1143000 "
    "3680266,1268351 3640972,1428957 3657600,1668780 3674228,1908603 3642916,2126568 3657600,2286000 "
    "3447252,2301017 3210941,2230911 3098510,2286000 2986079,2341089 2658840,2215518 2502843,2286000 "
    "2346846,2356482 2141754,2275510 1907177,2286000 1672600,2296490 1596275,2250813 1457815,2286000 "
    "1319355,2321187 1105550,2259559 935301,2286000 765052,2312441 342357,2179174 0,2286000 "
    "-9450,2052122 20376,1886412 0,1714500 -20376,1542588 18498,1447897 0,1188720 -18498,929543 "
    "10616,915527 0,662940 -10616,410353 23031,271249 0,0"
)


def path(points, attrs):
    pts = [p.split(",") for p in points.split()]
    body = f'<a:moveTo><a:pt x="{pts[0][0]}" y="{pts[0][1]}"/></a:moveTo>'
    for i in range(1, len(pts), 3):
        body += "<a:cubicBezTo>" + "".join(f'<a:pt x="{x}" y="{y}"/>' for x, y in pts[i:i + 3]) + "</a:cubicBezTo>"
    return f'<a:path w="{W}" h="{H}" {attrs} extrusionOk="0">{body}<a:close/></a:path>'


def cust(paths, rect='<a:rect l="l" t="t" r="r" b="b"/>'):
    return f"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>{rect}<a:pathLst>{''.join(paths)}</a:pathLst></a:custGeom>"


SKETCHED = cust([path(OUTLINE, 'fill="none"'), path(FILL, 'stroke="0"')])
STROKE_ONLY = cust([path(OUTLINE, 'fill="none"')])
FILL_ONLY = cust([path(FILL, 'stroke="0"')])
# A plain custom geometry of one path, filled and stroked: a pentagon in the box.
PENTAGON = cust([
    f'<a:path w="{W}" h="{H}"><a:moveTo><a:pt x="{W // 2}" y="0"/></a:moveTo>'
    f'<a:lnTo><a:pt x="{W}" y="{H * 2 // 5}"/></a:lnTo><a:lnTo><a:pt x="{W * 4 // 5}" y="{H}"/></a:lnTo>'
    f'<a:lnTo><a:pt x="{W // 5}" y="{H}"/></a:lnTo><a:lnTo><a:pt x="0" y="{H * 2 // 5}"/></a:lnTo>'
    "<a:close/></a:path>"
])


# An open custom path: a zigzag of three straight runs across the box, not closed.
OPEN = cust([
    f'<a:path w="{W}" h="{H}"><a:moveTo><a:pt x="0" y="{H}"/></a:moveTo>'
    f'<a:lnTo><a:pt x="{W // 3}" y="0"/></a:lnTo><a:lnTo><a:pt x="{W * 2 // 3}" y="{H}"/></a:lnTo>'
    f'<a:lnTo><a:pt x="{W}" y="0"/></a:lnTo></a:path>'
])


def line(stored, kind="lineSketchScribble", seed=SEED):
    stored = stored or ""
    return (
        '<a:ln w="25400"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:extLst>'
        f'<a:ext uri="{URI}"><ask:lineSketchStyleProps xmlns:ask="{ASK}" sd="{seed}">{stored}'
        f"<ask:type><ask:{kind}/></ask:type></ask:lineSketchStyleProps></a:ext></a:extLst></a:ln>"
    )


PLAIN_LINE = '<a:ln w="25400"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln>'

# (name, spPr geometry, outline)
CASES = [
    ("sketched", SKETCHED, line(prst("rect"))),
    ("sketched-stored-triangle", SKETCHED, line(prst("triangle"))),
    ("pentagon-stored-rect", PENTAGON, line(prst("rect"))),
    ("sketched-nothing-stored", SKETCHED, line(None)),
    ("sketched-type-none", SKETCHED, line(prst("rect"), "lineSketchNone")),
    ("stroke-path-only", STROKE_ONLY, line(prst("rect"))),
    ("fill-path-only", FILL_ONLY, line(prst("rect"))),
    ("sketched-no-extension", SKETCHED, PLAIN_LINE),
    ("sketched-curved-other-seed", SKETCHED, line(prst("rect"), "lineSketchCurved", 7)),
    ("ellipse-stored-preset-rect", prst("rect"), line(prst("ellipse"))),
    ("pentagon-nothing-stored", PENTAGON, line(None)),
    ("pentagon-stored-rect-curved", PENTAGON, line(prst("rect"), "lineSketchCurved")),
    ("pentagon-stored-rect-freehand", PENTAGON, line(prst("rect"), "lineSketchFreehand")),
    ("pentagon-stored-ellipse", PENTAGON, line(prst("ellipse"))),
    ("pentagon-stored-line", PENTAGON, line(prst("line"))),
]


MATRIX_GEOMETRIES = ["rect", "ellipse", "triangle"]
# (x, y, w, h) in inches.
MATRIX_BOXES = [BOX, (4.0, 1.5, 1.5, 4.5)]
MATRIX_SEEDS = [SEED, 5]
STYLES = ["lineSketchCurved", "lineSketchFreehand", "lineSketchScribble"]


def matrix():
    return [
        (geometry, box, seed, style)
        for geometry in MATRIX_GEOMETRIES
        for box in MATRIX_BOXES
        for seed in MATRIX_SEEDS
        for style in STYLES
    ]


def custom_path(w, h, body, attrs=""):
    return (
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/>'
        f'<a:pathLst><a:path w="{w}" h="{h}"{attrs}>{body}</a:path></a:pathLst></a:custGeom>'
    )


def pt(x, y):
    return f'<a:pt x="{x}" y="{y}"/>'


# A stored custom geometry in path units that do not divide the box (21600 by 21600): a diamond.
DIAMOND_21600 = custom_path(21600, 21600, (
    f"<a:moveTo>{pt(10800, 0)}</a:moveTo><a:lnTo>{pt(21600, 10800)}</a:lnTo>"
    f"<a:lnTo>{pt(10800, 21600)}</a:lnTo><a:lnTo>{pt(0, 10800)}</a:lnTo><a:close/>"
))
# A quadratic Bezier hump closed by a straight base.
QUAD = custom_path(1000, 1000, (
    f"<a:moveTo>{pt(0, 1000)}</a:moveTo><a:quadBezTo>{pt(500, -600)}{pt(1000, 1000)}</a:quadBezTo><a:close/>"
))
# Three quarters of an ellipse from its top, then a line to the centre and closed.
ARC270 = custom_path(1000, 1000, (
    f'<a:moveTo>{pt(500, 0)}</a:moveTo><a:arcTo wR="500" hR="500" stAng="16200000" swAng="16200000"/>'
    f"<a:lnTo>{pt(500, 500)}</a:lnTo><a:close/>"
))
# A closed quadrilateral whose left side leans by one unit.
LEAN = custom_path(1000, 1000, (
    f"<a:moveTo>{pt(0, 0)}</a:moveTo><a:lnTo>{pt(1000, 0)}</a:lnTo><a:lnTo>{pt(1000, 1000)}</a:lnTo>"
    f"<a:lnTo>{pt(1, 1000)}</a:lnTo><a:close/>"
))


def adjusted(name, *guides):
    avs = "".join(f'<a:gd name="{n}" fmla="val {v}"/>' for n, v in guides)
    return f'<a:prstGeom prst="{name}"><a:avLst>{avs}</a:avLst></a:prstGeom>'


STYLE_REF = (
    '<p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="{idx}">'
    '<a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>'
    '<a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>'
)

# (name, box, stored geometry, fill, style, seed, p:style fill reference or None)
OPEN_CASES = [
    ("arc-filled", BOX, prst("arc"), solid("4472C4"), "lineSketchScribble", SEED, None),
    ("can-filled", BOX, prst("can"), solid("4472C4"), "lineSketchFreehand", SEED, None),
    ("diamond-21600", BOX, DIAMOND_21600, solid("4472C4"), "lineSketchScribble", SEED, None),
    ("quad", BOX, QUAD, solid("4472C4"), "lineSketchFreehand", SEED, None),
    ("arc-270", BOX, ARC270, solid("4472C4"), "lineSketchScribble", SEED, None),
    ("lean", BOX, LEAN, solid("4472C4"), "lineSketchScribble", SEED, None),
    ("thin-box", (3.0, 3.0, 4.0, 5000 / 914400), prst("rect"), solid("4472C4"), "lineSketchScribble", SEED, None),
    ("style-fill-0", BOX, prst("rect"), "", "lineSketchScribble", SEED, 0),
    ("style-fill-1", BOX, prst("rect"), "", "lineSketchScribble", SEED, 1),
    ("round-rect-adjusted", BOX, adjusted("roundRect", ("adj", 30000)), solid("4472C4"), "lineSketchFreehand", SEED, None),
    ("star5", BOX, prst("star5"), solid("4472C4"), "lineSketchScribble", SEED, None),
    ("right-arrow", BOX, prst("rightArrow"), solid("4472C4"), "lineSketchCurved", 5, None),
    ("cloud", BOX, prst("cloud"), solid("4472C4"), "lineSketchFreehand", 5, None),
    ("wave", BOX, prst("wave"), solid("4472C4"), "lineSketchScribble", 5, None),
]


def words(text):
    return (
        '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>'
        f'<a:lstStyle/><a:p><a:pPr algn="l"/><a:r><a:rPr lang="en-US" sz="2000"><a:solidFill><a:srgbClr val="000000"/>'
        f"</a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>"
    )


def body(paragraph, auto="<a:spAutoFit/>", attrs=' wrap="square"'):
    return f"<p:txBody><a:bodyPr{attrs}>{auto}</a:bodyPr><a:lstStyle/><a:p>{paragraph}</a:p></p:txBody>"


def run_text(text):
    return f'<a:r><a:rPr lang="en-US" sz="2400"/><a:t>{text}</a:t></a:r>'


def field(kind, shown):
    return f'<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="{kind}"><a:rPr lang="en-US"/><a:t>{shown}</a:t></a:fld>'


def text_box(fill, text):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Probe"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*BOX)}{prst("rect")}{fill}{PLAIN_LINE}</p:spPr>{body(run_text(text))}</p:sp>'
    )


def placeholder(ph, paragraph):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Probe"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        f'<p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{xfrm(*BOX)}{PLAIN_LINE}</p:spPr>'
        f'{body(paragraph, "", "")}</p:sp>'
    )


# (name, slide layout, element): the base deck's layout 1 is the title slide (centred title,
# subtitle), layout 2 title and content (title, body, date, footer, slide number).
KINDS = [
    ("text-box", 2, text_box("<a:noFill/>", "Text box")),
    ("text-box-filled", 2, text_box(solid("FFE699"), "Filled text box")),
    ("body", 2, placeholder('<p:ph idx="1"/>', run_text("Body"))),
    ("centred-title", 1, placeholder('<p:ph type="ctrTitle"/>', run_text("Centred title"))),
    ("subtitle", 1, placeholder('<p:ph type="subTitle" idx="1"/>', run_text("Subtitle"))),
    ("date", 2, placeholder('<p:ph type="dt" sz="half" idx="10"/>', field("datetime1", "11/18/2026"))),
    ("footer", 2, placeholder('<p:ph type="ftr" sz="quarter" idx="11"/>', run_text("Footer"))),
    ("slide-number", 2, placeholder('<p:ph type="sldNum" sz="quarter" idx="12"/>', field("slidenum", "1"))),
    ("callout", 2, sp(2, "Probe", BOX, adjusted("wedgeRectCallout", ("adj1", 0), ("adj2", 75000)),
                      solid("FFFFFF"), PLAIN_LINE, body(run_text("Callout"), "", ' anchor="ctr"'))),
    ("no-line", 2, sp(2, "Probe", BOX, prst("rect"), solid("4472C4"))),
]


def stored_text_box(fill, outline, text):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Probe"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*BOX)}{PENTAGON}{fill}{outline}</p:spPr>{body(run_text(text))}</p:sp>'
    )


SQUARE_BUBBLE = adjusted("wedgeRectCallout", ("adj1", 0), ("adj2", 75000))
ROUND_BUBBLE = adjusted("wedgeRoundRectCallout", ("adj1", -20000), ("adj2", 75000), ("adj3", 16667))

# (name, element) over the pentagon, for PowerPoint's save to replace with the sketched path.
BOX_CASES = [
    ("text-box", stored_text_box("<a:noFill/>", line(prst("rect"), "lineSketchCurved"), "Text box")),
    ("text-box-no-fill-element", stored_text_box("", line(prst("rect"), "lineSketchCurved"), "Text box")),
    ("text-box-filled", stored_text_box(solid("FFE699"), line(prst("rect"), "lineSketchCurved"), "Filled text box")),
    ("callout", sp(2, "Probe", BOX, PENTAGON, solid("FFFFFF"), line(SQUARE_BUBBLE, "lineSketchFreehand"),
                   body(run_text("Callout"), "", ' anchor="ctr"'))),
    ("callout-rounded", sp(2, "Probe", BOX, PENTAGON, solid("FFFFFF"), line(ROUND_BUBBLE, "lineSketchScribble", 5),
                           body(run_text("Callout"), "", ' anchor="ctr"'))),
]


def kinds_deck(out):
    slides = [
        Slide(slide_xml(markers() + element),
              relationships(("rId1", LAYOUT_REL, f"../slideLayouts/slideLayout{layout}.xml")), {})
        for _, layout, element in KINDS
    ]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "sk-kinds.pptx"), slides)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    deck(out, "sk-draw", [sp(2, "Probe", BOX, geometry, solid("4472C4"), outline) for _, geometry, outline in CASES])
    deck(out, "sk-matrix", [
        sp(2, "Probe", box, PENTAGON, solid("4472C4"), line(prst(geometry), style, seed))
        for geometry, box, seed, style in matrix()
    ])
    with open(os.path.join(HERE, "..", "path-validity", "preset-names.txt")) as f:
        presets = [n.strip() for n in f if n.strip()]
    deck(out, "sk-presets", [
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(prst(name), STYLES[i % 3]))
        for i, name in enumerate(presets)
    ])
    unseeded = sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(prst("rect"))).replace(f' sd="{SEED}"', "")
    deck(out, "sk-seed", [unseeded])
    quarters = custom_path(1000, 1000, (
        f'<a:moveTo>{pt(500, 0)}</a:moveTo><a:arcTo wR="500" hR="500" stAng="16200000" swAng="5400000"/>'
        f'<a:arcTo wR="500" hR="500" stAng="0" swAng="5400000"/><a:lnTo>{pt(0, 500)}</a:lnTo><a:close/>'
    ))
    early_close = custom_path(1000, 1000, (
        f"<a:moveTo>{pt(0, 0)}</a:moveTo><a:lnTo>{pt(1000, 0)}</a:lnTo><a:lnTo>{pt(1000, 1000)}</a:lnTo><a:close/>"
        f"<a:moveTo>{pt(300, 200)}</a:moveTo><a:close/><a:lnTo>{pt(300, 800)}</a:lnTo>"
    ))
    thirds = custom_path(1000, 1000, (
        f'<a:moveTo>{pt(500, 0)}</a:moveTo><a:arcTo wR="500" hR="500" stAng="16200000" swAng="3600000"/>'
        '<a:arcTo wR="500" hR="500" stAng="19800000" swAng="3600000"/>'
        f'<a:arcTo wR="500" hR="500" stAng="1800000" swAng="3600000"/><a:lnTo>{pt(500, 500)}</a:lnTo><a:close/>'
    ))
    deck(out, "sk-cust", [
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(quarters, "lineSketchScribble")),
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(early_close, "lineSketchFreehand")),
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(thirds, "lineSketchCurved")),
    ])
    def guided(size):
        return (
            '<a:custGeom><a:avLst/><a:gdLst><a:gd name="gx" fmla="*/ 207 w 5888"/>'
            '<a:gd name="gy" fmla="*/ 161 h 736"/><a:gd name="hx" fmla="*/ 169 w 9984"/>'
            '<a:gd name="hy" fmla="*/ 119 h 544"/></a:gdLst><a:ahLst/><a:cxnLst/>'
            f'<a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path{size}><a:moveTo>{pt(0, 0)}</a:moveTo>'
            f'<a:lnTo>{pt(W, 0)}</a:lnTo><a:lnTo>{pt(W, H)}</a:lnTo><a:lnTo>{pt("gx", "gy")}</a:lnTo>'
            f'<a:lnTo>{pt("hx", "hy")}</a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>'
        )

    deck(out, "sk-guide", [
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(guided(f' w="{W}" h="{H}"'), "lineSketchCurved")),
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(guided(""), "lineSketchScribble")),
    ])
    open_shapes = []
    for _, box, stored, fill, style, seed, ref in OPEN_CASES:
        shape = sp(2, "Probe", box, PENTAGON, fill, line(stored, style, seed))
        if ref is not None:
            shape = shape.replace("</p:spPr>", "</p:spPr>" + STYLE_REF.replace("{idx}", str(ref)))
        open_shapes.append(shape)
    deck(out, "sk-open", open_shapes)
    text = words("Words here")
    yellow = solid("FFE699")
    deck(out, "sk-text", [
        sp(2, "Probe", BOX, SKETCHED, yellow, line(prst("ellipse")), text),
        sp(2, "Probe", BOX, prst("ellipse"), yellow, PLAIN_LINE, text),
        sp(2, "Probe", BOX, prst("rect"), yellow, PLAIN_LINE, text),
        sp(2, "Probe", BOX, prst("rect"), yellow, line(prst("ellipse")), text),
    ])
    connector = (
        '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="2" name="Probe"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr>{xfrm(*BOX)}{prst("line")}<a:noFill/>{line(prst("line"))}</p:spPr></p:cxnSp>'
    )
    deck(out, "sk-line", [
        connector,
        sp(2, "Probe", BOX, prst("line"), "<a:noFill/>", line(prst("line"))),
        sp(2, "Probe", BOX, PENTAGON, "<a:noFill/>", line(prst("line"))),
    ])

    words_ellipse = words("Words in a sketched ellipse").replace('lIns="0" tIns="0" rIns="0" bIns="0" ', "")
    picture_rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"),
        ("rIdPicture", IMAGE_REL, "../media/probe.png"),
    )
    picture_media = {"probe.png": png(200, 125, lambda x, y: (255 * x // 199, 128, 255 * y // 124))}

    def picture(geometry, outline):
        return (
            '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Probe"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            '<p:blipFill><a:blip r:embed="rIdPicture"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{xfrm(*BOX)}{geometry}{outline}</p:spPr></p:pic>'
        )

    deck(out, "sk-vrt", [
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(prst("rect"), "lineSketchCurved")),
        sp(2, "Probe", BOX, PENTAGON, solid("FFE699"), line(prst("ellipse"), "lineSketchFreehand"), words_ellipse),
        sp(2, "Probe", BOX, PENTAGON, solid("4472C4"), line(prst("triangle"), "lineSketchScribble", 5)),
        sp(2, "Probe", BOX, PENTAGON, "<a:noFill/>", line(prst("arc"), "lineSketchScribble")),
        picture(PENTAGON, line(prst("roundRect"), "lineSketchFreehand")),
        stored_text_box("<a:noFill/>", line(prst("rect"), "lineSketchCurved"), "Words in a sketched text box"),
    ], picture_rels, picture_media)

    def cxn(geometry, box):
        return (
            '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="2" name="Probe"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
            f'<p:spPr>{xfrm(*box)}{prst(geometry)}<a:noFill/>{PLAIN_LINE}</p:spPr></p:cxnSp>'
        )

    across = (3.0, 3.75, 4.0, 0.0)
    deck(out, "sk-ui", [
        cxn("straightConnector1", across),
        cxn("bentConnector3", BOX),
        sp(2, "Probe", across, prst("line"), "<a:noFill/>", PLAIN_LINE),
        sp(2, "Probe", BOX, prst("line"), "<a:noFill/>", PLAIN_LINE),
        sp(2, "Probe", BOX, prst("arc"), "<a:noFill/>", PLAIN_LINE),
        sp(2, "Probe", BOX, OPEN, "<a:noFill/>", PLAIN_LINE),
    ])
    title = (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Probe"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        '<p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>'
        f'<p:spPr>{xfrm(*BOX)}{PLAIN_LINE}</p:spPr>'
        '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>'
    )
    title_rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout2.xml"))
    base = deck_at(FIXTURES_COMMIT, BASE)
    write_deck(base, os.path.join(out, "sk-ph.pptx"), [Slide(slide_xml(markers() + title), title_rels, {})])
    import zipfile
    master = zipfile.ZipFile(deck_at(FIXTURES_COMMIT, BASE)).read("ppt/slideMasters/slideMaster1.xml").decode()
    first_rect = master.index('<a:prstGeom prst="rect">', master.index('type="title"'))
    ellipse_master = master[:first_rect] + '<a:prstGeom prst="ellipse">' + master[first_rect + len('<a:prstGeom prst="rect">'):]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "sk-ph-ellipse.pptx"),
               [Slide(slide_xml(markers() + title), title_rels, {})],
               replace={"ppt/slideMasters/slideMaster1.xml": ellipse_master.encode()})
    deck(out, "sk-picture", [picture(prst("rect"), PLAIN_LINE)], picture_rels, picture_media)
    kinds_deck(out)
    deck(out, "sk-box", [element for _, element in BOX_CASES])


if __name__ == "__main__":
    main()
