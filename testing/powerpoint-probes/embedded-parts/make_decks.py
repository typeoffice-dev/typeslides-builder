"""Writes the decks of effects on a part of an embedded chart (`p:oleChartEl`) and of a legacy diagram
(`p:subSp`), README.md: the chart is the Microsoft Graph object of a corpus deck with its own picture,
the diagram a VML group of a circle and three nodes. Each effect is a click step of its own, which the
movie export spreads over the slide, and each slide carries the clock dial of ../time-dials/dials.py.

Usage: python3 -I make_decks.py <out-dir>
Writes ole-chart.pptx, ole-chart-list.pptx (the same effects with the build list `p:bldOleChart`),
legacy-diagram.pptx and legacy-diagram-part.pptx, each with its JSON plan.
"""

import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, "..", "time-dials"), os.path.join(HERE, "..")]

from dials import Case, Tree, write  # noqa: E402
from probe_deck import IMAGE_REL, xfrm  # noqa: E402

GRAPH_DECK = os.path.join(HERE, "..", "..", "corpus", "decks", "tika", "testMSChart-govdocs-428996.pptx")
OLE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject"
OLE_TYPE = "application/vnd.openxmlformats-officedocument.oleObject"
VML_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing"
VML_TYPE = "application/vnd.openxmlformats-officedocument.vmlDrawing"
COMPATIBILITY = "http://schemas.openxmlformats.org/drawingml/2006/compatibility"
FRAME = 30
CHART_BOX = (20, 20, 660, 400)
# The parts an effect names, by the way the chart is built, in the order it brings them in.
BUILDS = {
    "series": [("gridLegend", 0), ("series", 0), ("series", 1), ("series", 2)],
    "category": [("gridLegend", 0), ("category", 0), ("category", 1), ("category", 2)],
    "seriesEl": [("gridLegend", 0), ("ptInSeries", 0), ("ptInSeries", 1), ("ptInSeries", 2)],
    "categoryEl": [("gridLegend", 0), ("ptInCategory", 0), ("ptInCategory", 1), ("ptInCategory", 2)],
}


def fade(tree, target, group=0):
    """An entrance fade of 500 ms on `target` (a `p:spTgt`)."""
    shown = (
        f'<p:set><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
        f"<p:tgtEl>{target}</p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>"
        '<p:to><p:strVal val="visible"/></p:to></p:set>'
    )
    faded = (
        f'<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{tree.id()}" dur="500"/>'
        f"<p:tgtEl>{target}</p:tgtEl></p:cBhvr></p:animEffect>"
    )
    return tree.effect(shown + faded, attrs=f' grpId="{group}"', node_type="clickEffect", preset=(10, "entr", 0))


def steps(tree, targets):
    return tree.main([tree.click([tree.group([fade(tree, target)])]) for target in targets])


def ole_frame(vml_id):
    body = (
        f'<p:oleObj{{spid}} name="Chart" r:id="rIdOle" imgW="6096000" imgH="4067175" progId="MSGraph.Chart.8">'
        '<p:embed followColorScheme="full"/>{picture}</p:oleObj>'
    )
    picture = (
        '<p:pic><p:nvPicPr><p:cNvPr id="0" name="Object"/><p:cNvPicPr><a:picLocks noChangeAspect="1" noChangeArrowheads="1"/>'
        '</p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPreview"/><a:srcRect/><a:stretch><a:fillRect/>'
        f'</a:stretch></p:blipFill><p:spPr bwMode="auto">{xfrm(*CHART_BOX)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        "<a:noFill/></p:spPr></p:pic>"
    )
    choice = body.format(spid=f' spid="{vml_id}"', picture="")
    fallback = body.format(spid="", picture=picture)
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{FRAME}" name="Object 1"/><p:cNvGraphicFramePr>'
        '<a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*CHART_BOX, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole">'
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        f'<mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v">{choice}</mc:Choice><mc:Fallback>{fallback}'
        "</mc:Fallback></mc:AlternateContent></a:graphicData></a:graphic></p:graphicFrame>"
    )


def chart_case(number, name, timing):
    """A slide showing the embedded chart, its VML drawing and embedded part numbered `number`."""
    deck = zipfile.ZipFile(GRAPH_DECK)
    vml_id = f"_x0000_s{1025 + 1024 * number}"
    vml = deck.read("ppt/drawings/vmlDrawing1.vml").decode().replace("_x0000_s6149", vml_id).replace(
        'data="6"', f'data="{number + 1}"')
    vml_rels = deck.read("ppt/drawings/_rels/vmlDrawing1.vml.rels")
    n = number + 1
    return Case(
        name, timing, dials=(), shapes=ole_frame(vml_id),
        rels=(("rIdVml", VML_REL, f"../drawings/vmlDrawing{n}.vml"), ("rIdOle", OLE_REL, f"../embeddings/oleObject{n}.bin"),
              ("rIdPreview", IMAGE_REL, "../media/image1.emf")),
        media={"image1.emf": deck.read("ppt/media/image1.emf")},
        parts={f"ppt/embeddings/oleObject{n}.bin": (OLE_TYPE, deck.read("ppt/embeddings/oleObject1.bin")),
               f"ppt/drawings/vmlDrawing{n}.vml": (VML_TYPE, vml.encode())},
    ), {f"ppt/drawings/_rels/vmlDrawing{n}.vml.rels": vml_rels}


def chart_deck(path, listed):
    """The embedded chart faded in whole, then part by part each way it is built."""
    cases, extra = [], {}
    ways = [("whole", None)] + list(BUILDS.items())
    for number, (name, parts) in enumerate(ways):
        tree = Tree()
        if parts is None:
            targets = [f'<p:spTgt spid="{FRAME}"/>']
        else:
            targets = [f'<p:spTgt spid="{FRAME}"><p:oleChartEl type="{kind}" lvl="{level}"/></p:spTgt>' for kind, level in parts]
        build = name if parts else "allAtOnce"
        builds = f'<p:bldLst><p:bldOleChart spid="{FRAME}" grpId="0" bld="{build}" animBg="1"/></p:bldLst>' if listed else ""
        case, files = chart_case(number, name, tree.timing(steps(tree, targets), builds=builds))
        cases.append(case)
        extra.update(files)
    write(cases, path, extra=extra)
    add_type(path, "emf", "image/x-emf")


def legacy_vml(first):
    """A cycle diagram: a group of a circle and three nodes, in the coordinates PowerPoint wrote its
    legacy diagrams in (1/8 pt)."""
    def oval(offset, left, top, size, rgb, attrs=""):
        return (
            f'<v:oval id="_x0000_s{first + offset}" style="position:absolute;left:{left};top:{top};width:{size};height:{size}" '
            f'fillcolor="#{rgb}" stroked="f"{attrs}/>'
        )
    return (
        '<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" '
        'xmlns:p="urn:schemas-microsoft-com:office:powerpoint">'
        f'<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="{first // 1024}"/></o:shapelayout>'
        f'<v:group id="_x0000_s{first}" style="position:absolute;left:20pt;top:20pt;width:400pt;height:400pt" '
        'coordorigin="160,160" coordsize="3200,3200"><o:diagram v:ext="edit" dgmstyle="0" dgmscalex="65536" dgmscaley="65536" '
        'dgmfontsize="12" constrainbounds="160,160,3360,3360"/>'
        + oval(1, 960, 960, 1600, "FFFFFF", ' o:dgmnodekind="1"')
        + oval(2, 1360, 200, 800, "C00000", ' o:dgmnodekind="0"') + oval(3, 300, 2200, 800, "00C000", ' o:dgmnodekind="0"')
        + oval(4, 2400, 2200, 800, "0000C0", ' o:dgmnodekind="0"')
        + "</v:group></xml>"
    )


def legacy_deck(path, parts):
    """The legacy diagram faded in whole, or (`parts`) node by node."""
    first = 1026
    frame = (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{FRAME}" name="Diagram 1"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(20, 20, 400, 400, "p:xfrm")}<a:graphic><a:graphicData uri="{COMPATIBILITY}">'
        f'<com:legacyDrawing xmlns:com="{COMPATIBILITY}" spid="_x0000_s{first}"/></a:graphicData></a:graphic></p:graphicFrame>'
    )
    tree = Tree()
    whole = f'<p:spTgt spid="{FRAME}"/>'
    targets = [f'<p:spTgt spid="{FRAME}"><p:subSp spid="_x0000_s{first + n}"/></p:spTgt>' for n in range(1, 5)] if parts else [whole]
    builds = f'<p:bldLst><p:bldDgm spid="{FRAME}" grpId="0" bld="{"cw" if parts else "whole"}"/></p:bldLst>'
    case = Case(
        "legacy-parts" if parts else "legacy-whole", tree.timing(steps(tree, targets), builds=builds),
        dials=(), shapes=frame, rels=(("rIdVml", VML_REL, "../drawings/vmlDrawing1.vml"),),
        parts={"ppt/drawings/vmlDrawing1.vml": (VML_TYPE, legacy_vml(first).encode())},
    )
    write([case], path)


def add_type(path, extension, kind):
    """Adds a default content type write_deck does not know."""
    source = zipfile.ZipFile(path)
    items = [(item, source.read(item.filename)) for item in source.infolist()]
    source.close()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for item, data in items:
            if item.filename == "[Content_Types].xml":
                data = data.decode().replace("</Types>", f'<Default Extension="{extension}" ContentType="{kind}"/></Types>').encode()
            out.writestr(item, data)


def main(out_dir):
    chart_deck(os.path.join(out_dir, "ole-chart.pptx"), False)
    chart_deck(os.path.join(out_dir, "ole-chart-list.pptx"), True)
    legacy_deck(os.path.join(out_dir, "legacy-diagram.pptx"), False)
    legacy_deck(os.path.join(out_dir, "legacy-diagram-part.pptx"), True)


if __name__ == "__main__":
    main(sys.argv[1])
