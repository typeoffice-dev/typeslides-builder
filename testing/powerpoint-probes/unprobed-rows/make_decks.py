"""Writes the decks of the unprobed-rows probe: what PowerPoint draws for the schema rows the
coverage render column lists as not drawn and no earlier probe asked about (plan 03 T16g).

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/cases.json, what each slide of each deck states.

- `same-*`: slide 1 is the case without the rows, every later slide the same with one row stated;
  a slide that matches slide 1 pixel for pixel draws nothing for its row.
- `sketch`: a rectangle's outline under `ask:lineSketchStyleProps` of each sketch type, seed and
  stored geometry.
- `charts`, `bubble-3d`, `chartex`: cases read from what they draw (`chart_decks.py`).
- `effects`: a table style's `a:tblBg` effects, a table's own fill and effects over the style's,
  the fill effect of an effect container, a group's effects over a shape's, a patterned outline at
  two offsets, and Hebrew list numbers in a left-to-right and a right-to-left paragraph.
- `pair-tracking-a`, `-b`: one chart slide in a presentation without and with
  `p15:chartTrackingRefBased`.
- `ole`, `controls`: an OLE object frame and an ActiveX control with their preview pictures and
  each attribute stated; `ole-link` an OLE object linked to a missing file.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import chart_decks  # noqa: E402
from parts import (  # noqa: E402
    ACTIVEX_TYPE, CHART_REL, CHART_TYPE, CONTROL_REL, IMAGE_REL, OLE_REL, OLE_TYPE, PICTURE, ext, group,
    layout_rels, picture, rect, solid,
)
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# The fixture the decks are written over: a 720 x 405 pt slide, one empty layout, a master stating
# no placeholder, Calibri, theme effect style 3 an outer shadow.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
CORPUS = os.path.join(HERE, "..", "..", "corpus", "decks")
OUT = sys.argv[1]
CASES = {}

def deck(name, slides, cases, replace=None, base=None):
    base = base or deck_at(FIXTURES_COMMIT, BASE)
    write_deck(base, os.path.join(OUT, name + ".pptx"), slides, replace)
    CASES[name] = cases


# ── same-extensions ──────────────────────────────────────────────────────────────────────────
def extensions_slide(pic_ext="", pic_nv="", grp_ext="", shape_nv="", ph_ext=""):
    tree = (
        picture(2, (36, 36, 160, 100), pic_ext=pic_ext, nv_ext=pic_nv)
        + group(3, (240, 36, 200, 100), rect(4, (240, 36, 90, 100), solid("FF8000"))
                + rect(5, (350, 36, 90, 100), solid("8000C0")), grp_ext)
        + rect(6, (480, 36, 200, 100), solid("008080"), text="Shape", nv_ext=shape_nv)
        + '<p:sp><p:nvSpPr><p:cNvPr id="7" name="Placeholder"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        f'<p:nvPr><p:ph type="pic" idx="13">{ph_ext}</p:ph></p:nvPr></p:nvSpPr><p:spPr>{xfrm(36, 200, 300, 150)}'
        f'{solid("C0E0FF")}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/>'
        '<a:t>Placeholder</a:t></a:r></a:p></p:txBody></p:sp>'
    )
    return Slide(slide_xml(tree), layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png")),
                 media={"quadrants.png": PICTURE})


SIGNATURE = (' isSignatureLine="1" id="{9C2A1E10-0000-4000-8000-000000000001}" provId="{00000000-0000-0000-0000-000000000000}"'
             ' signingInstructionsSet="1" allowComments="1" showSignDate="1" suggestedSigner="A Signer"'
             ' suggestedSigner2="Title" suggestedSignerEmail="signer@example.com" signingInstructions="Sign here"'
             ' addlXml="&lt;x/&gt;" sigProvUrl="https://example.com/"')
EXTENSION_CASES = [
    ("base", {}),
    ("picture a15:signatureLine, every attribute", {"pic_ext": ext("signatureLine", SIGNATURE)}),
    ("picture a15:objectPr", {"pic_ext": ext("objectPr", ' objectId="{1A2B3C4D-0000-4000-8000-000000000001}" isActiveX="1" linkType="EMF"')}),
    ("picture cNvPr a15:backgroundPr targetScreenSize 1024x768", {"pic_nv": ext("backgroundPr", ' targetScreenSize="1024x768"')}),
    ("picture cNvPr a15:backgroundPr targetScreenSize 544x376", {"pic_nv": ext("backgroundPr", ' targetScreenSize="544x376"')}),
    ("group a15:nonVisualGroupProps isLegacyGroup 1", {"grp_ext": ext("nonVisualGroupProps", ' isLegacyGroup="1"')}),
    ("picture cNvPicPr aif:imageFormula", {"pic_ext": ext("imageFormula", ' formula="=IMAGE(&quot;https://example.com/a.png&quot;)"')}),
    ("picture cNvPr aif:imageFormula", {"pic_nv": ext("imageFormula", ' formula="=IMAGE(&quot;https://example.com/a.png&quot;)"')}),
    ("shape cNvPr alf:liveFeedProps with a blurred background",
     {"shape_nv": ext("liveFeedProps", "", '<alf:backgroundProps><alf:Blur/></alf:backgroundProps>')}),
    ("shape cNvPr alf:liveFeedProps with a removed background",
     {"shape_nv": ext("liveFeedProps", "", '<alf:backgroundProps><alf:Removed/></alf:backgroundProps>')}),
    ("placeholder p232:phTypeExt cameo", {"ph_ext": ext("phTypeExt", "", "<p232:type><p232:cameo/></p232:type>", tag="p")}),
    ("placeholder p232:phTypeExt unknown", {"ph_ext": ext("phTypeExt", "", "<p232:type><p232:unknown/></p232:type>", tag="p")}),
]
deck("same-extensions", [extensions_slide(**kw) for _, kw in EXTENSION_CASES], [d for d, _ in EXTENSION_CASES])
# The same cases split by the element carrying them, each deck beside the base slide, so a deck
# PowerPoint asks to repair names its rows.
for part, picked in [("signature", [1]), ("object", [2]), ("background", [3, 4]), ("legacy-group", [5]),
                     ("formulas", [6, 7]), ("live-feed", [8, 9]), ("cameo", [10, 11])]:
    chosen = [EXTENSION_CASES[0]] + [EXTENSION_CASES[i] for i in picked]
    deck(f"same-ext-{part}", [extensions_slide(**kw) for _, kw in chosen], [d for d, _ in chosen])


# a15:backgroundPr where else it may stand: a picture's cNvPicPr, a shape's cNvPr, a slide background.
BG_PR = ext("backgroundPr", ' targetScreenSize="1024x768"')
deck("same-bgpr-picture", [extensions_slide(), extensions_slide(pic_ext=BG_PR)], ["base", "picture cNvPicPr a15:backgroundPr"])
deck("same-bgpr-shape", [extensions_slide(), extensions_slide(shape_nv=BG_PR)], ["base", "shape cNvPr a15:backgroundPr"])
BG = '<p:bg><p:bgPr>{fill}<a:effectLst/>{ext}</p:bgPr></p:bg>'
deck("same-bgpr-background", [
    Slide(slide_xml("", bg=BG.format(fill=solid("E0F0FF"), ext=e)), layout_rels())
    for e in ("", ext("backgroundPr", ' targetScreenSize="1024x768"', tag="p"))],
    ["blue background", "blue background, p:bgPr a15:backgroundPr"])


# ── sketch ───────────────────────────────────────────────────────────────────────────────────
def sketch_props(kind, seed="1219033472", geometry=""):
    seed_attr = f' sd="{seed}"' if seed else ""
    return ext("lineSketchStyleProps", seed_attr, f"{geometry}<ask:type><ask:lineSketch{kind}/></ask:type>")


TRIANGLE = ('<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>'
            '<a:path w="100" h="100"><a:moveTo><a:pt x="50" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo>'
            '<a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>')
ELLIPSE = '<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>'


def sketch_slide(props, box=(160, 80, 400, 245)):
    line = f'<a:ln w="76200">{solid("000000")}{props}</a:ln>'
    return Slide(slide_xml(rect(2, box, "<a:noFill/>", line=line)), layout_rels())


SKETCH_CASES = [
    ("plain outline", ""),
    ("freehand, seed", sketch_props("Freehand")),
    ("freehand, seed, a triangle stored inside", sketch_props("Freehand", geometry=TRIANGLE)),
    ("freehand, seed, an ellipse preset stored inside", sketch_props("Freehand", geometry=ELLIPSE)),
    ("curved, seed", sketch_props("Curved")),
    ("scribble, seed", sketch_props("Scribble")),
    ("none, seed", sketch_props("None")),
    ("freehand, another seed", sketch_props("Freehand", "77")),
    ("freehand, no seed", sketch_props("Freehand", None)),
]
sketch_slides = [sketch_slide(p) for _, p in SKETCH_CASES]
SKETCH2_CASES = [
    ("filled, plain outline", "", solid("FFC000")),
    ("filled, freehand, a triangle stored inside", sketch_props("Freehand", geometry=TRIANGLE), solid("FFC000")),
    ("filled, freehand, nothing stored inside", sketch_props("Freehand"), solid("FFC000")),
    ("unfilled, none, a triangle stored inside", sketch_props("None", geometry=TRIANGLE), "<a:noFill/>"),
    ("unfilled, curved, an ellipse preset stored inside", sketch_props("Curved", geometry=ELLIPSE), "<a:noFill/>"),
    ("unfilled, freehand, a triangle stored inside, dashed", sketch_props("Freehand", geometry=TRIANGLE), "<a:noFill/>"),
]
deck("sketch2", [Slide(slide_xml(rect(2, (160, 80, 400, 245), fill, line=(
    f'<a:ln w="76200">{solid("000000")}{"<a:prstDash val=\"dash\"/>" if "dashed" in d else ""}{p}</a:ln>'))), layout_rels())
    for d, p, fill in SKETCH2_CASES], [d for d, _, _ in SKETCH2_CASES])
sketch_slides.append(sketch_slide(sketch_props("Freehand"), (40, 40, 400, 245)))
deck("sketch", sketch_slides, [d for d, _ in SKETCH_CASES] + ["freehand, seed, the shape moved 120 pt left and 40 pt up"])


# ── bubble-match: the dome a full circle bevel makes of an ellipse, under every rig and material ──
RIGS = ["threePt", "balanced", "soft", "harsh", "flood", "contrasting", "morning", "sunrise", "sunset", "chilly",
        "freezing", "flat", "twoPt", "glow", "brightRoom"] + [f"legacy{k}{n}" for k in ("Flat", "Normal", "Harsh") for n in range(1, 5)]
MATERIALS = ["warmMatte", "matte", "plastic", "metal", "dkEdge", "softEdge", "flat", "softmetal", "powder",
             "translucentPowder", "clear", "legacyMatte", "legacyPlastic", "legacyMetal"]
DOME = 75.84
MATCH = [(rig, material) for rig in RIGS for material in MATERIALS]


def dome(sid, x, y, rig, material):
    r = round(DOME / 2 * 12700)
    return rect(sid, (x, y, DOME, DOME), solid("4472C4"), geom='<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>',
                effects=(f'<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="{rig}" dir="t"/></a:scene3d>'
                         f'<a:sp3d prstMaterial="{material}"><a:bevelT w="{r}" h="{r}" prst="circle"/></a:sp3d>'))


match_slides = []
for start in range(0, len(MATCH), 32):
    tree = "".join(dome(2 + k, 8 + (k % 8) * 89, 8 + (k // 8) * 99, rig, material)
                   for k, (rig, material) in enumerate(MATCH[start:start + 32]))
    match_slides.append(Slide(slide_xml(tree), layout_rels()))
deck("bubble-match", match_slides, [[f"{rig} {material}" for rig, material in MATCH[s:s + 32]] for s in range(0, len(MATCH), 32)])


# ── charts ───────────────────────────────────────────────────────────────────────────────────
def chart_slides(parts, presentation=None):
    slides = []
    for i, part in enumerate(parts):
        frame = (
            '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(36, 36, 648, 333, "p:xfrm")}'
            '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
            '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
            "</a:graphicData></a:graphic></p:graphicFrame>"
        )
        slides.append(Slide(slide_xml(frame), layout_rels(("rId2", CHART_REL, f"../charts/chart{i + 1}.xml")),
                            parts={f"ppt/charts/chart{i + 1}.xml": (CHART_TYPE, part)}))
    return slides


for name, build in [("charts", chart_decks.deck_charts), ("same-chart-ext", chart_decks.deck_chart_ext),
                    ("bubble-3d", chart_decks.deck_bubble_3d)]:
    cases = build()
    deck(name, chart_slides([p for _, p in cases]), [d for d, _ in cases])
# The chart-space flags one deck each beside the base chart, so a deck PowerPoint asks to repair
# names its flag.
EXT_CASES = chart_decks.deck_chart_ext()
for k, part in enumerate(["sketch", "literal", "pivot16", "pivot"], start=1):
    chosen = [EXT_CASES[0], EXT_CASES[k]]
    deck(f"same-chart-{part}", chart_slides([p for _, p in chosen]), [d for d, _ in chosen])
# `c16:literalDataChart` and `c16:pivotOptions16` under one candidate URI per deck: PowerPoint asked
# to repair each under all of them at once.
for u, uri in enumerate(chart_decks.CANDIDATE_URIS):
    for k, part in [(2, "literal"), (3, "pivot16")]:
        one = chart_decks.deck_chart_ext(uris=[uri])
        deck(f"same-chart-{part}-u{u}", chart_slides([one[0][1], one[k][1]]), [one[0][0], f"{one[k][0]} under {uri}"])

PRES_PR = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    '<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:extLst>'
    '<p:ext uri="{FD5EFAAD-0ECE-453E-9831-46B23BE46B34}"><p15:chartTrackingRefBased '
    'xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" val="{val}"/></p:ext></p:extLst>'
    "</p:presentationPr>"
)
tracking = chart_decks.deck_charts()[5][1]
deck("pair-tracking-a", chart_slides([tracking]), ["columns, presentation without p15:chartTrackingRefBased"])
deck("pair-tracking-b", chart_slides([tracking]), ["columns, presentation with p15:chartTrackingRefBased 1"],
     {"ppt/presProps.xml": PRES_PR.replace("{val}", "1").encode()})


# ── effects ──────────────────────────────────────────────────────────────────────────────────
STYLE_IDS = {name: "{%08X-0000-4000-8000-0000000000%02d}" % (0x5A000000 + i, i)
             for i, name in enumerate(["plain", "list", "ref", "dag"], start=1)}
SHADOW = '<a:outerShdw dist="{d}" dir="{a}" algn="tl" rotWithShape="0"><a:srgbClr val="{c}"/></a:outerShdw>'


def shadow(colour="0000FF", dist_pt=12, dir_deg=45):
    return SHADOW.format(d=dist_pt * 12700, a=dir_deg * 60000, c=colour)


def table_style(name, effect):
    return (f'<a:tblStyle styleId="{STYLE_IDS[name]}" styleName="Probe {name}"><a:tblBg><a:fill>{solid("FFFF00")}'
            f'</a:fill>{effect}</a:tblBg><a:wholeTbl><a:tcTxStyle><a:fontRef idx="minor"/><a:srgbClr val="000000"/>'
            '</a:tcTxStyle><a:tcStyle><a:tcBdr/></a:tcStyle></a:wholeTbl></a:tblStyle>')


TABLE_STYLES = (
    "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
    f'<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{STYLE_IDS["plain"]}">'
    + table_style("plain", "")
    + table_style("list", f"<a:effect><a:effectLst>{shadow()}</a:effectLst></a:effect>")
    + table_style("ref", '<a:effectRef idx="3"><a:srgbClr val="FF0000"/></a:effectRef>')
    + table_style("dag", f"<a:effect><a:effectDag>{shadow()}</a:effectDag></a:effect>")
    + "</a:tblStyleLst>"
).encode()


def table(style, tbl_pr=""):
    cell = '<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></a:txBody><a:tcPr/></a:tc>'
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(120, 80, 300, 160, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
        f'<a:tbl><a:tblPr>{tbl_pr}<a:tableStyleId>{STYLE_IDS[style]}</a:tableStyleId></a:tblPr>'
        f'<a:tblGrid><a:gridCol w="{150 * 12700}"/><a:gridCol w="{150 * 12700}"/></a:tblGrid>'
        f'<a:tr h="{80 * 12700}">{cell}{cell}</a:tr><a:tr h="{80 * 12700}">{cell}{cell}</a:tr></a:tbl>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )


def dag_shape(dag, sid=2, box=(120, 80, 300, 160)):
    return rect(sid, box, solid("0000FF"), effects=dag)


GRAD = ('<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"/>'
        '</a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>')
PATT = '<a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>'


def patterned_outline(sid, x):
    line = f'<a:ln w="{16 * 12700}"><a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="000000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill></a:ln>'
    return rect(sid, (x, 80, 200, 150), "<a:noFill/>", line=line) + rect(sid + 10, (x + 40, 260, 120, 100), PATT)


def hebrew_box(sid, box, rtl):
    paras = "".join(
        f'<a:p><a:pPr marL="685800" indent="-685800"{" rtl=\"1\" algn=\"r\"" if rtl else ""}><a:buFont typeface="+mj-lt"/>'
        f'<a:buAutoNum type="hebrew2Minus" startAt="{n}"/></a:pPr><a:r><a:rPr lang="en-US" sz="2400"/><a:t>n{n}</a:t></a:r></a:p>'
        for n in (1, 23, 45, 400)
    )
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="List {sid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
            '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"><a:noAutofit/></a:bodyPr>'
            f"<a:lstStyle/>{paras}</p:txBody></p:sp>")


EFFECT_CASES = [
    ("table style tblBg yellow fill", table("plain")),
    ("table style tblBg fill and an effectLst outer shadow", table("list")),
    ("table style tblBg fill and effectRef 3 in red", table("ref")),
    ("table style tblBg fill and an effectDag outer shadow", table("dag")),
    ("table style tblBg yellow fill, table's own green fill", table("plain", solid("00FF00"))),
    ("table style tblBg shadow, table's own red effectLst shadow at 135 degrees",
     table("list", f"<a:effectLst>{shadow('FF0000', 12, 135)}</a:effectLst>")),
    ("blue shape, effectDag fill red", dag_shape(f'<a:effectDag><a:fill>{solid("FF0000")}</a:fill></a:effectDag>')),
    ("blue shape, effectDag tree: outer shadow then fill red",
     dag_shape(f'<a:effectDag type="tree">{shadow("000000", 20, 45)}<a:fill>{solid("FF0000")}</a:fill></a:effectDag>')),
    ("blue shape, effectDag fill gradient", dag_shape(f"<a:effectDag><a:fill>{GRAD}</a:fill></a:effectDag>")),
    ("blue shape, effectDag fill noFill", dag_shape("<a:effectDag><a:fill><a:noFill/></a:fill></a:effectDag>")),
    ("blue shape, effectDag fill pattern", dag_shape(f"<a:effectDag><a:fill>{PATT}</a:fill></a:effectDag>")),
    ("blue shape in a yellow-filled group, effectDag fill grpFill",
     group(3, (120, 80, 300, 160), dag_shape("<a:effectDag><a:fill><a:grpFill/></a:fill></a:effectDag>"),
           sp_pr=solid("FFFF00"))),
    ("blue shape, effectDag fill picture",
     dag_shape('<a:effectDag><a:fill><a:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch>'
               "</a:blipFill></a:fill></a:effectDag>")),
    ("group with a red outer shadow at 0 degrees over a shape with its own blue one at 90 degrees and one without",
     group(3, (120, 80, 400, 160),
           rect(4, (120, 80, 150, 160), solid("00C000"), effects=f"<a:effectLst>{shadow('0000FF', 15, 90)}</a:effectLst>")
           + rect(5, (370, 80, 150, 160), solid("00C000")),
           sp_pr=f"<a:effectLst>{shadow('FF0000', 15, 0)}</a:effectLst>")),
    ("patterned outline and pattern fill at x 36 and x 400.75",
     patterned_outline(2, 36) + patterned_outline(3, 400.75)),
    ("Hebrew numbers in a left-to-right and a right-to-left paragraph",
     hebrew_box(2, (36, 36, 300, 300), False) + hebrew_box(3, (384, 36, 300, 300), True)),
]
deck("effects", [Slide(slide_xml(tree), layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png")),
                       media={"quadrants.png": PICTURE}) for _, tree in EFFECT_CASES],
     [d for d, _ in EFFECT_CASES], {"ppt/tableStyles.xml": TABLE_STYLES})


# ── chartex ──────────────────────────────────────────────────────────────────────────────────
def chartex_deck():
    cx = chart_decks.chartex_module()
    base = zipfile.ZipFile(cx.BASE)
    style, colors = base.read(cx.STYLE), base.read(cx.COLORS)
    slides, cases = [], []
    for n, (description, part, (w, h)) in enumerate(chart_decks.deck_chartex(), start=1):
        frame = cx.frame(n).replace('cx="11277600" cy="5943600"', f'cx="{w * 12700}" cy="{h * 12700}"')
        rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                             ("rId10", cx.CHARTEX_REL, f"../charts/chartEx{n}.xml"))
        chart_rels = relationships(("rId2", cx.STYLE_REL, f"style{n}.xml"), ("rId3", cx.COLORS_REL, f"colors{n}.xml"))
        parts = {
            f"ppt/charts/chartEx{n}.xml": (cx.CHARTEX_TYPE, part.encode()),
            f"ppt/charts/style{n}.xml": (cx.STYLE_TYPE, style),
            f"ppt/charts/colors{n}.xml": (cx.COLORS_TYPE, colors),
            f"ppt/charts/_rels/chartEx{n}.xml.rels": (cx.RELS_TYPE, chart_rels.encode()),
        }
        slides.append(Slide(frame, rels, parts=parts))
        cases.append(description)
    write_deck(cx.BASE, os.path.join(OUT, "chartex.pptx"), slides)
    CASES["chartex"] = cases


chartex_deck()


# ── OLE objects and controls ─────────────────────────────────────────────────────────────────
# A compound-file OLE object from the corpus (a think-cell slide object, MPL-2.0 like its deck).
OLE_BIN = zipfile.ZipFile(os.path.join(CORPUS, "libreoffice", "tablescale.pptx")).read("ppt/embeddings/oleObject1.bin")


def ole_frame(attrs=' name="Object" progId="TCLayout.ActiveDocument.1" imgW="1828800" imgH="1143000"',
              inner="<p:embed/>"):
    preview = picture(3, (120, 80, 320, 200)).replace("<p:pic>", "<p:pic>", 1)
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Object 1"/><p:cNvGraphicFramePr>'
        '<a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(120, 80, 320, 200, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole">'
        f'<p:oleObj r:id="rId3"{attrs}>{inner}{preview}</p:oleObj></a:graphicData></a:graphic></p:graphicFrame>'
    )


PACKAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package"
XLSX_TYPE = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"


def ole_slide(tree, target="../embeddings/oleObject1.bin", external=False, package=False):
    if package:
        target = "../embeddings/Microsoft_Excel_Worksheet1.xlsx"
    rels = layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png"), ("rId3", PACKAGE_REL if package else OLE_REL, target))
    parts = {}
    if external:
        rels = rels.replace(f'Target="{target}"/>', f'Target="{target}" TargetMode="External"/>')
    elif package:
        parts["ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx"] = (XLSX_TYPE, chart_decks.chartex_module().workbook())
    else:
        parts["ppt/embeddings/oleObject1.bin"] = (OLE_TYPE, OLE_BIN)
    return Slide(slide_xml(tree), rels, media={"quadrants.png": PICTURE}, parts=parts)


OLE_CASES = [
    ("embedded object with its preview", ole_frame()),
    ("showAsIcon 1", ole_frame(' name="Object" progId="TCLayout.ActiveDocument.1" imgW="1828800" imgH="1143000" showAsIcon="1"')),
    ("imgW and imgH doubled", ole_frame(' name="Object" progId="TCLayout.ActiveDocument.1" imgW="3657600" imgH="2286000"')),
    ("another name, spid and progId", ole_frame(' spid="_x0000_s2049" name="Other" progId="Excel.Sheet.12" imgW="1828800" imgH="1143000"')),
    ("embed followColorScheme full", ole_frame(inner='<p:embed followColorScheme="full"/>')),
    ("embed followColorScheme textAndBackground", ole_frame(inner='<p:embed followColorScheme="textAndBackground"/>')),
    ("embed followColorScheme none", ole_frame(inner='<p:embed followColorScheme="none"/>')),
    ("no r:id, no progId, no imgW", ole_frame(' name="Object"').replace(' r:id="rId3"', "")),
]
deck("ole", [ole_slide(t) for _, t in OLE_CASES], [d for d, _ in OLE_CASES])
deck("ole-embedded", [ole_slide(t) for _, t in OLE_CASES[:7]], [d for d, _ in OLE_CASES[:7]])
PACKAGE_ATTRS = ' name="Worksheet" progId="Excel.Sheet.12" imgW="1828800" imgH="1143000"'
PACKAGE_CASES = [
    ("embedded workbook with its preview", ole_frame(PACKAGE_ATTRS)),
    ("showAsIcon 1", ole_frame(PACKAGE_ATTRS + ' showAsIcon="1"')),
    ("imgW and imgH doubled", ole_frame(PACKAGE_ATTRS.replace("1828800", "3657600").replace("1143000", "2286000"))),
    ("another name", ole_frame(PACKAGE_ATTRS.replace("Worksheet", "Other"))),
    ("embed followColorScheme full", ole_frame(PACKAGE_ATTRS, '<p:embed followColorScheme="full"/>')),
    ("embed followColorScheme textAndBackground", ole_frame(PACKAGE_ATTRS, '<p:embed followColorScheme="textAndBackground"/>')),
    ("embed followColorScheme none", ole_frame(PACKAGE_ATTRS, '<p:embed followColorScheme="none"/>')),
    ("progId Word.Document.12", ole_frame(PACKAGE_ATTRS.replace("Excel.Sheet.12", "Word.Document.12"))),
    ("no progId, no name, no imgW and imgH", ole_frame("")),
]
deck("ole-package", [ole_slide(t, package=True) for _, t in PACKAGE_CASES], [d for d, _ in PACKAGE_CASES])
deck("ole-package-one", [ole_slide(PACKAGE_CASES[0][1], package=True)], [PACKAGE_CASES[0][0]])
deck("ole-package-spid", [ole_slide(PACKAGE_CASES[0][1], package=True),
                          ole_slide(ole_frame(PACKAGE_ATTRS + ' spid="_x0000_s2049"'), package=True)],
     [PACKAGE_CASES[0][0], "spid naming no legacy drawing shape"])
deck("ole-no-rid", [ole_slide(OLE_CASES[0][1]), ole_slide(OLE_CASES[7][1])], [OLE_CASES[0][0], OLE_CASES[7][0]])
deck("ole-link", [ole_slide(ole_frame(inner='<p:link updateAutomatic="1"/>'), "file:///nonexistent/probe.xlsx", True),
                  ole_slide(ole_frame(inner='<p:link updateAutomatic="0"/>'), "file:///nonexistent/probe.xlsx", True)],
     ["linked object to a missing file, updateAutomatic 1", "the same, updateAutomatic 0"])

ACTIVEX = (
    "<?xml version='1.0' encoding='UTF-8' standalone='no'?>\n"
    '<ax:ocx ax:classid="{8BD21D10-EC42-11CE-9E0D-00AA006002F3}" ax:persistence="persistPropertyBag" '
    'xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
    '<ax:ocxPr ax:name="Caption" ax:value="Probe"/></ax:ocx>'
).encode()


def control_slide(attrs):
    pic = picture(3, (120, 80, 320, 200))
    controls = f'<p:controls><p:control{attrs}>{pic}</p:control></p:controls>' if attrs is not None else ""
    xml = slide_xml("").replace("</p:spTree>", f"</p:spTree>{controls}")
    if attrs is None:
        xml = slide_xml(pic)
    rels = layout_rels(("rId2", IMAGE_REL, "../media/quadrants.png"), ("rId4", CONTROL_REL, "../activeX/activeX1.xml"))
    return Slide(xml, rels, media={"quadrants.png": PICTURE},
                 parts={"ppt/activeX/activeX1.xml": (ACTIVEX_TYPE, ACTIVEX)})


CONTROL_CASES = [
    ("the preview picture alone in the shape tree", None),
    ("control with its preview", ' spid="_x0000_s1025" name="TextBox1" r:id="rId4" imgW="4064000" imgH="2540000"'),
    ("control, showAsIcon 1 and imgW, imgH halved",
     ' spid="_x0000_s1025" name="TextBox1" r:id="rId4" imgW="2032000" imgH="1270000" showAsIcon="1"'),
    ("control, another name and spid", ' spid="_x0000_s3000" name="Other" r:id="rId4" imgW="4064000" imgH="2540000"'),
]
deck("controls", [control_slide(a) for _, a in CONTROL_CASES], [d for d, _ in CONTROL_CASES])
deck("controls-nospid", [control_slide(None), control_slide(' name="TextBox1" r:id="rId4" imgW="4064000" imgH="2540000"'),
                         control_slide(' name="TextBox1" r:id="rId4" imgW="2032000" imgH="1270000" showAsIcon="1"'),
                         control_slide(' name="Other" r:id="rId4" imgW="4064000" imgH="2540000"')],
     ["the preview picture alone in the shape tree", "control with its preview, no spid",
      "control, showAsIcon 1 and imgW, imgH halved", "control, another name"])
deck("controls-only", [control_slide(a) for _, a in CONTROL_CASES[1:]], [d for d, _ in CONTROL_CASES[1:]])
deck("controls-picture", [control_slide(None)], [CONTROL_CASES[0][0]])

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
