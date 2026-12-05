"""Writes the 3D placement probe decks into <out-dir> (<deck>/<deck>-00.pptx and a .json naming
each slide's case), one case per 10 x 7.5 in slide on white:

- zoom: a #808080 3 x 2 in rectangle extruded 0.5 in in #C00000 under five cameras with
  `a:camera@zoom` 50, 100, 150 and 200 %.
- depth: the same rectangle with `a:sp3d@z` -1, -0.5, 0.5 and 1 in, under the same cameras, and a
  rectangle of no depth with `@z` 1 in.
- group: groups carrying `a:scene3d` around two extruded rectangles, with and without the
  children's own scenes, turned, flipped and holding a child without `a:sp3d`.
- backdrop: the rectangle under scenes carrying `a:backdrop` with several anchors, normals and up
  vectors, with an outer shadow and without.
- text: text bodies carrying `a:scene3d` and `a:sp3d` (extrusion, bevel, contour, material,
  `@z`) in a shape without fill and in a filled shape carrying its own 3D, and `a:flatTx@z`.

Usage: python3 -I make_decks.py <out-dir> [--decks <deck>,<deck>...]
"""

import json
import os
import sys

from lxml import etree
from pptx import Presentation
from pptx.util import Emu

A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
NS = f'xmlns:a="{A}" xmlns:p="{P}"'
IN = 914400
CAMERAS = ["orthographicFront", "perspectiveFront", "isometricTopUp", "obliqueTopRight",
           "perspectiveContrastingRightFacing"]


def scene(camera="orthographicFront", zoom=None, fov=None, rot=None, backdrop=""):
    attrs = f' zoom="{zoom}"' if zoom is not None else ""
    attrs += f' fov="{fov}"' if fov is not None else ""
    r = (f'<a:rot lat="{rot[0] * 60000}" lon="{rot[1] * 60000}" rev="{rot[2] * 60000}"/>'
         if rot else "")
    return (f'<a:scene3d><a:camera prst="{camera}"{attrs}>{r}</a:camera>'
            f'<a:lightRig rig="threePt" dir="t"/>{backdrop}</a:scene3d>')


def sp3d(extrusion=0, z=None, bevel=0, contour=0, material="warmMatte", colour="C00000"):
    attrs = f' z="{z}"' if z is not None else ""
    attrs += f' extrusionH="{extrusion}"' if extrusion else ""
    attrs += f' contourW="{contour}"' if contour else ""
    inner = f'<a:bevelT w="{bevel}" h="{bevel}"/>' if bevel else ""
    inner += f'<a:extrusionClr><a:srgbClr val="{colour}"/></a:extrusionClr>' if extrusion else ""
    inner += '<a:contourClr><a:srgbClr val="00B050"/></a:contourClr>' if contour else ""
    return f'<a:sp3d{attrs} prstMaterial="{material}">{inner}</a:sp3d>'


def solid(hex6):
    return f'<a:solidFill><a:srgbClr val="{hex6}"/></a:solidFill>'


def shape(name, box, fill, three_d, sid=2, body_pr='<a:bodyPr anchor="ctr"/>', text="",
          effect="", flips=""):
    x, y, w, h = (round(v * IN) for v in box)
    run = (f'<a:r><a:rPr lang="en-US" sz="8000" b="1">{solid("2F5597")}<a:latin typeface="Arial"/>'
           f'</a:rPr><a:t>{text}</a:t></a:r>' if text else "")
    return (f'<p:sp {NS}><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr/>'
            f'</p:nvSpPr><p:spPr><a:xfrm{flips}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>'
            f'</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}'
            f'<a:ln><a:noFill/></a:ln>{effect}{three_d}</p:spPr><p:txBody>{body_pr}<a:lstStyle/>'
            f'<a:p><a:pPr algn="ctr"/>{run}<a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp>')


BOX = (3.5, 2.75, 3, 2)


def case(name, xml, **info):
    return dict(name=name, **info, xml=xml)


def zoom():
    out = []
    for cam in CAMERAS:
        for z in (50000, 100000, 150000, 200000):
            out.append(case(f"zoom-{cam}-{z // 1000}", shape("r", BOX, solid("808080"),
                       scene(cam, zoom=z) + sp3d(extrusion=IN // 2)), camera=cam, zoom=z))
    return out


def depth():
    out = []
    for cam in CAMERAS:
        for z in (-IN, -IN // 2, IN // 2, IN):
            out.append(case(f"z-{cam}-{z}", shape("r", BOX, solid("808080"),
                       scene(cam) + sp3d(extrusion=IN // 2, z=z)), camera=cam, z=z))
    for cam in ("perspectiveFront", "isometricTopUp"):
        out.append(case(f"z-flat-{cam}", shape("r", BOX, solid("808080"),
                   scene(cam) + sp3d(z=IN)), camera=cam, z=IN))
    return out


def group(name, children, gscene, rot=0, flips=""):
    kids = "".join(children)
    r = f' rot="{rot * 60000}"' if rot else ""
    return case(name, f'<p:grpSp {NS}><p:nvGrpSpPr><p:cNvPr id="10" name="g"/><p:cNvGrpSpPr/>'
                f'<p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm{r}{flips}><a:off x="{2 * IN}" y="{2 * IN}"/>'
                f'<a:ext cx="{6 * IN}" cy="{3 * IN}"/><a:chOff x="{2 * IN}" y="{2 * IN}"/>'
                f'<a:chExt cx="{6 * IN}" cy="{3 * IN}"/></a:xfrm>{gscene}</p:grpSpPr>{kids}</p:grpSp>')


def groups():
    left, right = (2, 2.5, 2.5, 2), (5.5, 2.5, 2.5, 2)
    out = []
    for cam in ("perspectiveFront", "isometricTopUp", "obliqueTopRight"):
        plain = [shape("a", left, solid("808080"), sp3d(extrusion=IN // 2), 2),
                 shape("b", right, solid("4472C4"), sp3d(extrusion=IN // 4), 3)]
        out.append(group(f"group-{cam}", plain, scene(cam)))
        own = [shape("a", left, solid("808080"), scene("orthographicFront") + sp3d(extrusion=IN // 2), 2),
               shape("b", right, solid("4472C4"), sp3d(extrusion=IN // 4), 3)]
        out.append(group(f"group-own-{cam}", own, scene(cam)))
        bare = [shape("a", left, solid("808080"), "", 2),
                shape("b", right, solid("4472C4"), sp3d(extrusion=IN // 4), 3)]
        out.append(group(f"group-bare-{cam}", bare, scene(cam)))
        out.append(group(f"group-rot-{cam}", plain, scene(cam), rot=20))
        out.append(group(f"group-flip-{cam}", plain, scene(cam), flips=' flipH="1"'))
    turned = [shape("a", left, solid("808080"), sp3d(extrusion=IN // 2), 2),
              shape("b", right, solid("4472C4"), sp3d(extrusion=IN // 4), 3)]
    out.append(group("group-turned", turned, scene("orthographicFront", rot=(20, 30, 0))))
    out.append(group("group-zoom", turned, scene("perspectiveFront", zoom=150000)))
    return out


def backdrop_xml(anchor, norm, up):
    return (f'<a:backdrop><a:anchor x="{anchor[0]}" y="{anchor[1]}" z="{anchor[2]}"/>'
            f'<a:norm dx="{norm[0]}" dy="{norm[1]}" dz="{norm[2]}"/>'
            f'<a:up dx="{up[0]}" dy="{up[1]}" dz="{up[2]}"/></a:backdrop>')


SHADOW = ('<a:effectLst><a:outerShdw blurRad="0" dist="381000" dir="2700000" algn="ctr" '
          'rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr>'
          '</a:outerShdw></a:effectLst>')


def backdrops():
    out = []
    planes = [((0, 0, 0), (0, 0, 76200), (0, 76200, 0)),
              ((0, 0, -IN), (0, 0, 76200), (0, 76200, 0)),
              ((0, 0, 0), (0, 76200, 0), (0, 0, -76200)),
              ((0, 0, 0), (76200, 0, 0), (0, 76200, 0)),
              ((IN, IN, 0), (0, 0, 76200), (76200, 0, 0))]
    for cam in ("perspectiveFront", "isometricTopUp", "orthographicFront"):
        for k, (an, no, up) in enumerate(planes):
            for shadow in (False, True):
                out.append(case(f"backdrop-{cam}-{k}-{int(shadow)}",
                                shape("r", BOX, solid("808080"),
                                      scene(cam, backdrop=backdrop_xml(an, no, up)) + sp3d(extrusion=IN // 2),
                                      effect=SHADOW if shadow else ""),
                                camera=cam, plane=k, shadow=shadow))
        out.append(case(f"backdrop-{cam}-none-1", shape("r", BOX, solid("808080"),
                   scene(cam) + sp3d(extrusion=IN // 2), effect=SHADOW), camera=cam, plane=None, shadow=True))
    return out


def text_body(s3, flat=None):
    flat_xml = f'<a:flatTx z="{flat}"/>' if flat is not None else ""
    return f'<a:bodyPr wrap="none" anchor="ctr">{s3}{flat_xml}</a:bodyPr>'


def texts():
    out = []
    box = (1.5, 2.25, 7, 3)
    for cam in CAMERAS:
        for label, s in (("ext", sp3d(extrusion=IN // 4, colour="7F7F7F")),
                         ("bev", sp3d(bevel=50800)),
                         ("both", sp3d(extrusion=IN // 4, bevel=25400, contour=12700, colour="7F7F7F")),
                         ("metal", sp3d(extrusion=IN // 8, material="metal", colour="7F7F7F")),
                         ("z", sp3d(extrusion=IN // 8, z=IN // 2, colour="7F7F7F"))):
            out.append(case(f"text-{cam}-{label}", shape("t", box, "<a:noFill/>", "",
                            body_pr=text_body(scene(cam) + s), text="Abg"), camera=cam, variant=label))
    for cam in ("perspectiveFront", "isometricTopUp"):
        out.append(case(f"text-filled-{cam}", shape("t", box, solid("D9D9D9"),
                        scene("orthographicFront") + sp3d(extrusion=IN // 4),
                        body_pr=text_body(scene(cam) + sp3d(extrusion=IN // 4, colour="7F7F7F")),
                        text="Abg"), camera=cam, variant="filled"))
        out.append(case(f"text-shape3d-{cam}", shape("t", box, solid("D9D9D9"),
                        scene(cam) + sp3d(extrusion=IN // 4), text="Abg"),
                        camera=cam, variant="shape3d"))
        out.append(case(f"text-flat-{cam}", shape("t", box, solid("D9D9D9"),
                        scene(cam) + sp3d(extrusion=IN // 4), body_pr=text_body("", flat=IN // 2),
                        text="Abg"), camera=cam, variant="flat"))
    return out


def turns():
    out = []
    for cam in ("perspectiveFront", "isometricTopUp", "obliqueTopRight"):
        for rot, flips in ((30, ""), (90, ""), (0, ' flipH="1"'), (0, ' flipV="1"'), (30, ' flipH="1"')):
            r = f' rot="{rot * 60000}"' if rot else ""
            out.append(case(f"turn-{cam}-{rot}{flips.strip()[:6]}",
                            shape("r", BOX, solid("808080"), scene(cam) + sp3d(extrusion=IN // 2),
                                  flips=r + flips), camera=cam, rot=rot, flips=flips))
    return out


def shadows():
    out = []
    for cam in ("perspectiveFront", "isometricTopUp", "orthographicFront"):
        for depth in (0, IN // 4, IN):
            out.append(case(f"shadow-{cam}-d{depth}", shape("r", BOX, solid("808080"),
                       scene(cam) + sp3d(extrusion=depth), effect=SHADOW), camera=cam, depth=depth))
        for k, (an, no, up) in enumerate([((0, 0, -IN), (0, 0, 76200), (0, 76200, 0)),
                                           ((IN, 0, 0), (0, 0, 76200), (0, 76200, 0)),
                                           ((0, IN, 0), (0, 0, 76200), (0, 76200, 0)),
                                           ((0, 0, 0), (0, 0, 76200), (76200, 0, 0)),
                                           ((0, 0, 0), (0, 0, 76200), (-76200, 0, 0)),
                                           ((0, 0, 0), (0, 0, 76200), (0, -76200, 0)),
                                           ((0, 0, 0), (0, 0, -76200), (0, 76200, 0)),
                                           ((0, 0, 0), (0, 76200, 76200), (0, 76200, 0))]):
            out.append(case(f"shadow-{cam}-b{k}", shape("r", BOX, solid("808080"),
                       scene(cam, backdrop=backdrop_xml(an, no, up)) + sp3d(extrusion=IN // 2),
                       effect=SHADOW), camera=cam, plane=k))
    return out


def flats():
    out = []
    box = (1.5, 2.25, 7, 3)
    for cam in ("isometricTopUp", "perspectiveFront", "obliqueTopRight"):
        for z in (0, IN, -IN, 2 * IN):
            for depth in (0, IN // 2):
                out.append(case(f"flat-{cam}-z{z}-d{depth}", shape("t", box, solid("D9D9D9"),
                                scene(cam) + sp3d(extrusion=depth), body_pr=text_body("", flat=z),
                                text="Abg"), camera=cam, z=z, depth=depth))
        out.append(case(f"flat-{cam}-none", shape("t", box, solid("D9D9D9"),
                        scene(cam) + sp3d(extrusion=IN // 2), text="Abg"), camera=cam))
    return out


def cust(name, ok_inner, cam, depth=IN // 2, fill="808080"):
    x, y, w, h = (round(v * IN) for v in BOX)
    inner = "" if ok_inner is None else f' extrusionOk="{ok_inner}"'
    geom = (f'<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
            f'<a:pathLst><a:path w="{w}" h="{h}"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
            f'<a:lnTo><a:pt x="{w}" y="0"/></a:lnTo><a:lnTo><a:pt x="{w}" y="{h}"/></a:lnTo>'
            f'<a:lnTo><a:pt x="0" y="{h}"/></a:lnTo><a:close/></a:path>'
            f'<a:path w="{w}" h="{h}"{inner} fill="darken"><a:moveTo><a:pt x="{w // 4}" y="{h // 4}"/></a:moveTo>'
            f'<a:lnTo><a:pt x="{w * 3 // 4}" y="{h // 4}"/></a:lnTo><a:lnTo><a:pt x="{w * 3 // 4}" y="{h * 3 // 4}"/></a:lnTo>'
            f'<a:close/></a:path></a:pathLst></a:custGeom>')
    xml = shape(name, BOX, solid(fill), scene(cam) + sp3d(extrusion=depth))
    xml = xml.replace('<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>', geom)
    return case(name, xml, camera=cam, ok=ok_inner)


def extrusion_ok():
    out = []
    for cam in ("isometricTopUp", "obliqueTopRight", "perspectiveContrastingRightFacing"):
        for ok in (None, "1", "0"):
            out.append(cust(f"extok-{cam}-{ok}", ok, cam))
    return out


DECKS = {"extok": extrusion_ok, "flat": flats, "turn": turns, "shadow": shadows, "zoom": zoom, "depth": depth, "group": groups, "backdrop": backdrops, "text": texts}


def write(path, cases):
    prs = Presentation()
    prs.slide_width, prs.slide_height = Emu(9144000), Emu(6858000)
    for c in cases:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        slide.shapes._spTree.append(etree.fromstring(c["xml"]))
    prs.save(path)
    with open(path[:-5] + ".json", "w") as f:
        json.dump([{k: v for k, v in c.items() if k != "xml"} for c in cases], f, indent=0)


def main():
    out = sys.argv[1]
    chosen = sys.argv[sys.argv.index("--decks") + 1].split(",") if "--decks" in sys.argv else list(DECKS)
    for deck in chosen:
        os.makedirs(f"{out}/{deck}", exist_ok=True)
        write(f"{out}/{deck}/{deck}-00.pptx", DECKS[deck]())


if __name__ == "__main__":
    main()
