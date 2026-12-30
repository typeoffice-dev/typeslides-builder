"""Writes the deck that tells how PowerPoint draws the 3-D scene, the background and the outline of a whole SmartArt.

Usage: python3 -I make_decks.py <out-dir>

One SmartArt a slide, each with a data model, a layout, a quick style and colours of its own written here from ECMA-376
Part 1 21.4: five rectangles of five colours and a line, which the layout places by constraints. The decks hold no
drawing part, which PowerPoint makes anew whenever it opens a deck: the copy it saves holds the drawings it drew.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from pptx_deck import HEAD, SOLID, A, Deck, R  # noqa: E402

DGM = "http://schemas.openxmlformats.org/drawingml/2006/diagram"
TYPE = "application/vnd.openxmlformats-officedocument.drawingml.diagram{}+xml"
URN = "urn:typeslides.dev/smartart-scenes/{}/{}"

# Where the frame stands: neither its centre nor that of its shapes is the slide's.
FRAME = (900000, 500000, 6000000, 4500000)
# The style label and the colour of each of the five nodes, and those of the line.
NODES = (("node0", "C00000"), ("lnNode1", "00A000"), ("vennNode1", "4472C4"), ("alignNode1", "808080"),
         ("node1", "FFC000"))
LINE = ("parChTrans1D1", "7030A0")
# Two arrangements of the five nodes and the line: over the whole frame, and in its upper left corner.
SPREAD = (((200000, 200000), (4600000, 200000), (2400000, 1850000), (200000, 3500000), (4600000, 3500000)),
          (1200000, 800000), (1400000, 1000000, 1000000, 850000))
CORNER = (((100000, 100000), (1500000, 100000), (800000, 900000), (100000, 1700000), (1500000, 1700000)),
          (1000000, 600000), (600000, 700000, 200000, 200000))
# The nodes of the corner with the line reaching past them.
REACHING = (*CORNER[:2], (600000, 700000, 5000000, 3400000))

FRONT = '<a:camera prst="orthographicFront"/>'
UPRIGHT = '<a:camera prst="orthographicFront"><a:rot lat="0" lon="0" rev="5400000"/></a:camera>'
HALF = '<a:camera prst="orthographicFront" zoom="50000"/>'
LEFT = '<a:camera prst="perspectiveLeft" zoom="91000"/>'
RELAXED = '<a:camera prst="perspectiveRelaxed"><a:rot lat="19149996" lon="20104178" rev="1577324"/></a:camera>'
OFF_AXIS = '<a:camera prst="isometricOffAxis1Right"/>'
OFF_AXIS_HALF = '<a:camera prst="isometricOffAxis1Right" zoom="50000"/>'
THREE = '<a:lightRig rig="threePt" dir="t"/>'
TURNED_LIGHT = '<a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="20640000"/></a:lightRig>'
SAME_LIGHT = '<a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="0"/></a:lightRig>'
SOFT = '<a:lightRig rig="soft" dir="t"/>'
BACKDROP = ('<a:backdrop><a:anchor x="0" y="0" z="-210000"/><a:norm dx="0" dy="0" dz="914400"/>'
            '<a:up dx="0" dy="914400" dz="0"/></a:backdrop>')

FLAT = "<dgm:sp3d/>"
INSET = ('<dgm:sp3d extrusionH="50600" prstMaterial="plastic"><a:bevelT w="101600" h="80600" prst="relaxedInset"/>'
         "</dgm:sp3d>")
SLANT = ('<dgm:sp3d extrusionH="152250" prstMaterial="matte"><a:bevelT w="165100" prst="coolSlant"/></dgm:sp3d>')
DEEP = '<dgm:sp3d extrusionH="400000"/>'
SHADOW = ('<a:effectLst><a:outerShdw blurRad="0" dist="150000" dir="2700000" algn="ctr" rotWithShape="0">'
          '<a:srgbClr val="FF00FF"/></a:outerShdw></a:effectLst>')
YELLOW = '<a:solidFill><a:srgbClr val="FFF2A8"/></a:solidFill>'
RED_LINE = '<a:ln w="57150"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln>'


def scene(camera, light=THREE, more=""):
    return f"<dgm:scene3d>{camera}{light}{more}</dgm:scene3d>"


# One slide each: the scene of the whole diagram, the arrangement, and what differs from `case`'s defaults.
def case(whole, arrangement=SPREAD, solid=FLAT, own=scene(FRONT), shadows=False, words=False, behind="", outline="",
         turned=0):
    return dict(whole=whole, arrangement=arrangement, solid=solid, own=own, shadows=shadows, words=words,
                behind=behind, outline=outline, turned=turned)


CASES = {
    "front": case(scene(FRONT)),
    "upright": case(scene(UPRIGHT)),
    "upright in the corner": case(scene(UPRIGHT), CORNER),
    "half in the corner": case(scene(HALF), CORNER),
    "half, words": case(scene(HALF), words=True),
    "left in the corner": case(scene(LEFT, TURNED_LIGHT), CORNER),
    "left, solids": case(scene(LEFT, TURNED_LIGHT), solid=INSET),
    "relaxed in the corner, solids": case(scene(RELAXED, SOFT), CORNER, SLANT),
    "off axis, deep": case(scene(OFF_AXIS), solid=DEEP),
    "front, solids": case(scene(FRONT), solid=INSET),
    "front, own scenes": case(scene(FRONT), solid=DEEP, own=scene(OFF_AXIS)),
    "off axis, own scenes": case(scene(OFF_AXIS), solid=DEEP, own=scene(RELAXED, SOFT)),
    "off axis, words, deep": case(scene(OFF_AXIS), solid=DEEP, words=True),
    "relaxed, shadows and backdrop": case(scene(RELAXED, SOFT, BACKDROP), solid=SLANT, shadows=True),
    "front, shadows": case(scene(FRONT), shadows=True),
    "front, background": case(scene(FRONT), behind=YELLOW, outline=RED_LINE),
    "off axis, background": case(scene(OFF_AXIS), solid=DEEP, behind=YELLOW, outline=RED_LINE),
    "front, background with a shadow": case(scene(FRONT), behind=YELLOW + SHADOW, outline=RED_LINE),
    "front, outline with a shadow": case(scene(FRONT), outline=RED_LINE + SHADOW),
    "front, background, outline with a shadow": case(scene(FRONT), behind=YELLOW, outline=RED_LINE + SHADOW),
    "front, shadow without an outline": case(scene(FRONT), outline=SHADOW),
    "front, shadow without a background": case(scene(FRONT), behind=SHADOW),
    "off axis, outline with a shadow": case(scene(OFF_AXIS), solid=DEEP, outline=RED_LINE + SHADOW),
    "half in the corner, the last node turned": case(scene(HALF), CORNER, turned=90),
    "half in the corner, a line past the nodes": case(scene(HALF), REACHING),
    "left, words and solids": case(scene(LEFT, TURNED_LIGHT), solid=INSET, words=True),
    "upright, words": case(scene(UPRIGHT), words=True),
    "off axis at half size, words": case(scene(OFF_AXIS_HALF), solid=DEEP, words=True),
    "front in a soft light, solids": case(scene(FRONT, SOFT), solid=INSET),
    "front in a soft light, own scenes": case(scene(FRONT, SOFT), solid=DEEP, own=scene(OFF_AXIS)),
    "front in a turned light, solids": case(scene(FRONT, TURNED_LIGHT), solid=INSET),
    "front in a light turned by nothing, solids": case(scene(FRONT, SAME_LIGHT), solid=INSET),
}


def definition(tag, number, body):
    """A definition part named after its slide, in PowerPoint's own category of lists."""
    group = {"layoutDef": "list", "styleDef": "simple", "colorsDef": "accent1"}[tag]
    return (f'{HEAD}<dgm:{tag} xmlns:dgm="{DGM}" xmlns:a="{A}" xmlns:r="{R}" uniqueId="{URN.format(tag, number)}">'
            f'<dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="{group}" pri="100"/></dgm:catLst>'
            f"{body}</dgm:{tag}>")


def data_model(number, nodes, behind, outline):
    """A document point and `nodes` nodes under it, with the background and the outline of the whole."""
    def ident(kind, index):
        return f"{{{kind:08d}-0000-4000-8000-{index:012d}}}"

    empty = '<dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></dgm:t>'
    points = [f'<dgm:pt modelId="{ident(1, 0)}" type="doc"><dgm:prSet loTypeId="{URN.format("layoutDef", number)}" '
              f'loCatId="list" qsTypeId="{URN.format("styleDef", number)}" qsCatId="simple" '
              f'csTypeId="{URN.format("colorsDef", number)}" csCatId="accent1"/><dgm:spPr/>{empty}</dgm:pt>']
    links = []
    for index in range(1, nodes + 1):
        node, link, parent, sibling = (ident(kind, index) for kind in (2, 3, 4, 5))
        points.append(f'<dgm:pt modelId="{node}"><dgm:prSet/><dgm:spPr/><dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r>'
                      f'<a:rPr lang="en-US"/><a:t>node {index}</a:t></a:r></a:p></dgm:t></dgm:pt>')
        points += [f'<dgm:pt modelId="{point}" type="{kind}" cxnId="{link}"><dgm:prSet/><dgm:spPr/>{empty}</dgm:pt>'
                   for point, kind in ((parent, "parTrans"), (sibling, "sibTrans"))]
        links.append(f'<dgm:cxn modelId="{link}" srcId="{ident(1, 0)}" destId="{node}" srcOrd="{index - 1}" '
                     f'destOrd="0" parTransId="{parent}" sibTransId="{sibling}"/>')
    return (f'{HEAD}<dgm:dataModel xmlns:dgm="{DGM}" xmlns:a="{A}"><dgm:ptLst>{"".join(points)}</dgm:ptLst>'
            f'<dgm:cxnLst>{"".join(links)}</dgm:cxnLst><dgm:bg>{behind}</dgm:bg><dgm:whole>{outline}</dgm:whole>'
            "</dgm:dataModel>")


def layout(number, arrangement, words, turned):
    """A composite whose children stand where `arrangement` says, the last turned by `turned` degrees; with `words`
    each holds a node's text at 18 pt."""
    places, (width, height), line = arrangement
    boxes = [("line", line)] + [(f"box{index}", (x, y, width, height)) for index, (x, y) in enumerate(places, 1)]
    placed = "".join(
        f'<dgm:constr type="{side}" for="ch" forName="{name}" refType="{of}" fact="{value / whole:.9f}"/>'
        for name, box in boxes
        for side, of, value, whole in zip("ltwh", "whwh", box, (FRAME[2], FRAME[3], FRAME[2], FRAME[3])))

    def child(name, shape, label, index=None):
        text = words and index is not None
        shown = f'<dgm:presOf axis="ch" ptType="node" st="{index}" cnt="1"/>' if text else "<dgm:presOf/>"
        size = '<dgm:constr type="primFontSz" val="18"/>' if text else ""
        turn = f' rot="{turned}"' if turned and index == len(NODES) else ""
        return (f'<dgm:layoutNode name="{name}" styleLbl="{label}"><dgm:alg type="{"tx" if text else "sp"}"/>'
                f'<dgm:shape{turn} type="{shape}" r:blip=""><dgm:adjLst/></dgm:shape>{shown}'
                f"<dgm:constrLst>{size}</dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>")

    children = child("line", "line", LINE[0]) + "".join(
        child(f"box{index}", "rect", label, index) for index, (label, _) in enumerate(NODES, 1))
    return definition("layoutDef", number, (
        '<dgm:layoutNode name="diagram"><dgm:varLst><dgm:resizeHandles val="exact"/></dgm:varLst>'
        '<dgm:alg type="composite"><dgm:param type="horzAlign" val="none"/><dgm:param type="vertAlign" val="none"/>'
        '</dgm:alg><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/>'
        f"<dgm:constrLst>{placed}</dgm:constrLst><dgm:ruleLst/>{children}</dgm:layoutNode>"))


def style(number, whole, solid, own, shadows):
    """A quick style whose labels all state the scene `own` and the 3-D format `solid`."""
    black = '<a:scrgbClr r="0" g="0" b="0"/>'

    def label(name, line, fill):
        return (f'<dgm:styleLbl name="{name}">{own}{solid}<dgm:txPr/><dgm:style>'
                f'<a:lnRef idx="{line}">{black}</a:lnRef><a:fillRef idx="{fill}">{black}</a:fillRef>'
                f'<a:effectRef idx="{2 if shadows else 0}">{black}</a:effectRef>'
                '<a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style></dgm:styleLbl>')

    labels = [label(name, 0, 1) for name, _ in NODES] + [label(LINE[0], 2, 0)]
    return definition("styleDef", number, whole + "".join(labels))


def colours(number):
    def label(name, colour):
        listed = f'meth="repeat"><a:srgbClr val="{colour}"/>'
        return (f'<dgm:styleLbl name="{name}"><dgm:fillClrLst {listed}</dgm:fillClrLst><dgm:linClrLst {listed}'
                "</dgm:linClrLst><dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst/><dgm:txEffectClrLst/>"
                "</dgm:styleLbl>")

    return definition("colorsDef", number, "".join(label(*named) for named in (*NODES, LINE)))


def formats():
    """A format scheme of plain fills, whose second line is 6 pt and whose second effect style is a shadow."""
    none = "<a:effectLst/>"
    lines = "".join(f'<a:ln w="{width}">{SOLID}</a:ln>' for width in (9525, 76200, 19050))
    effects = "".join(f"<a:effectStyle>{effect}</a:effectStyle>" for effect in (none, SHADOW, none))
    return (f'<a:fmtScheme name="Scenes"><a:fillStyleLst>{SOLID * 3}</a:fillStyleLst>'
            f"<a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst>"
            f"<a:bgFillStyleLst>{SOLID * 3}</a:bgFillStyleLst></a:fmtScheme>")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    deck = Deck()
    deck.theme(formats())
    x, y, width, height = FRAME
    frame = ('<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Diagram"/><p:cNvGraphicFramePr/><p:nvPr/>'
             f'</p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></p:xfrm>'
             f'<a:graphic><a:graphicData uri="{DGM}"><dgm:relIds xmlns:dgm="{DGM}" r:dm="rId3" r:lo="rId4" '
             'r:qs="rId5" r:cs="rId6"/></a:graphicData></a:graphic></p:graphicFrame>')
    for number, told in enumerate(CASES.values(), 1):
        parts = (("rId3", "Data", "data", data_model(number, len(NODES), told["behind"], told["outline"])),
                 ("rId4", "Layout", "layout",
                  layout(number, told["arrangement"], told["words"], told["turned"])),
                 ("rId5", "Style", "quickStyle",
                  style(number, told["whole"], told["solid"], told["own"], told["shadows"])),
                 ("rId6", "Colors", "colors", colours(number)))
        entries = []
        for ident, kind, file, xml in parts:
            deck.add(f"ppt/diagrams/{file}{number}.xml", xml, TYPE.format(kind))
            related = "diagramQuickStyle" if kind == "Style" else f"diagram{kind}"
            entries.append((ident, related, f"../diagrams/{file}{number}.xml", ""))
        deck.slide(7, frame, more=entries)
    deck.save(out, "smartart-scenes")


if __name__ == "__main__":
    main()
