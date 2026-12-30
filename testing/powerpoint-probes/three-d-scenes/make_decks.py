"""Writes the 3D probe decks into <out-dir>, each split into parts of at most 100 slides
(<deck>/<deck>-NN.pptx with <deck>-NN.json naming each slide's case).

One shape per slide on a 10 x 7.5 in slide, every shape on white:

- ident: every rig on a warmMatte disc and a legacyPlastic disc, every material under threePt
  and legacyNormal1, every legacy and oblique camera on an extruded rectangle. A disc is a
  #808080 3 in ellipse carrying a 0.6 in circle bevel; the rectangle is #808080, 3 x 2 in, with a
  0.5 in extrusion in #C00000.
- lights: every legacy rig with every current material, legacyPlastic and legacyMetal, and every
  current rig with legacyPlastic and legacyMetal, on a #808080 and a #4472C4 disc; four legacy
  rigs turned to r, b and tl.
- rigrot: threePt, harsh and legacyHarsh3 discs under twenty `a:lightRig/a:rot`, three of them
  under t and r. rigrot2: every rig on a warmMatte disc under six rotations and none, and threePt,
  soft and legacyNormal2 with metal and plastic.
- cams: every legacy camera on the extruded rectangle 0.25, 0.5 and 1 in deep, and 0.5 in deep on
  a 2 x 1.5 in rectangle at (0.5, 0.5) in and a 3 x 2.5 in one at (6, 4.5) in; obliqueTopRight,
  obliqueTop and orthographicFront beside them.
- backdisc: the lights deck's pairs and six current pairs on discs carrying a 0.6 in circle
  `a:bevelB`, seen from `lon` 180.
- back-cur, back-leg: a #4472C4 2 in square with a 6 pt extrusion seen from behind from 25 views
  (`lat` 0, 20, -20, 45, -45 by `lon` 130, 155, 180, 205, 230), for every current (back-cur) or
  legacy (back-leg) rig with every current material, legacyPlastic and legacyMetal.
- wire: legacyWireframe on a #4472C4 rectangle plain, extruded under oblique, isometric,
  perspective, legacy oblique and turned cameras, bevelled and contoured, on a triangle and an
  ellipse. wire2: legacyWireframe under obliqueTopRight with a red 6 pt line, with text, and with
  a gradient fill.
- translucent, tdiscs, sheets, depths, domes: what shows through clear, powder and
  translucentPowder, their opacity on discs and squares of no depth, the colour a depth switches,
  and discs domed by a circle bevel as wide as their radius (each function says what it holds).
- zdepth, zdepth2, tback, tbackall, tclip, tpersp, tbackflat, tbevdepth, tbevcams: faces of no depth in every material, translucent faces
  seen from behind, and translucent bevels under perspective and from behind (each function says
  what it holds).

Usage: python3 -I make_decks.py <out-dir> [--decks <deck>,<deck>...] [--materials <material>,...]

With --materials a deck holds only the cases of the materials named.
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
BEVEL = 548640
PART = 100

LEGACY_RIGS = [f"legacy{k}{i}" for k in ("Flat", "Normal", "Harsh") for i in (1, 2, 3, 4)]
RIGS = ["threePt", "balanced", "soft", "harsh", "flood", "contrasting", "morning", "sunrise",
        "sunset", "chilly", "freezing", "flat", "twoPt", "glow", "brightRoom"]
MATERIALS = ["matte", "plastic", "metal", "warmMatte", "translucentPowder", "powder", "dkEdge",
             "softEdge", "clear", "flat", "softmetal"]
LEGACY_MATERIALS = ["legacyPlastic", "legacyMetal"]
ALL_MATERIALS = ["legacyMatte", "legacyPlastic", "legacyMetal", "legacyWireframe"] + MATERIALS
SIDES = ["TopLeft", "Top", "TopRight", "Left", "Front", "Right", "BottomLeft", "Bottom",
         "BottomRight"]
LEGACY_CAMERAS = [f"legacyOblique{s}" for s in SIDES] + [f"legacyPerspective{s}" for s in SIDES]
OBLIQUE = ["obliqueTopLeft", "obliqueTop", "obliqueTopRight", "obliqueLeft", "obliqueRight",
           "obliqueBottomLeft", "obliqueBottom", "obliqueBottomRight"]
BACK_VIEWS = [(lat, lon) for lat in (0, 20, -20, 45, -45) for lon in (130, 155, 180, 205, 230)]


def angle(degrees):
    return str(round(degrees % 360 * 60000))


def rot(lat, lon, rev):
    return f'lat="{angle(lat)}" lon="{angle(lon)}" rev="{angle(rev)}"'


def scene(camera="orthographicFront", rig="threePt", direction="t", cam_rot=None, rig_rot=None):
    cr = f"<a:rot {rot(*cam_rot)}/>" if cam_rot else ""
    rr = f"<a:rot {rot(*rig_rot)}/>" if rig_rot else ""
    return (f'<a:scene3d><a:camera prst="{camera}">{cr}</a:camera>'
            f'<a:lightRig rig="{rig}" dir="{direction}">{rr}</a:lightRig></a:scene3d>')


def sp3d(material="warmMatte", bevel=0, bottom=0, extrusion=0, colour=None, contour=0):
    attrs = f'prstMaterial="{material}"'
    attrs += f' extrusionH="{extrusion}"' if extrusion else ""
    attrs += f' contourW="{contour}"' if contour else ""
    inner = f'<a:bevelT w="{bevel}" h="{bevel}"/>' if bevel else ""
    inner += f'<a:bevelB w="{bottom}" h="{bottom}"/>' if bottom else ""
    inner += f'<a:extrusionClr><a:srgbClr val="{colour}"/></a:extrusionClr>' if colour else ""
    return f"<a:sp3d {attrs}>{inner}</a:sp3d>"


def shape(name, box, geom, fill, three_d, line="<a:ln><a:noFill/></a:ln>", text=""):
    x, y, w, h = (round(v * IN) for v in box)
    run = (f'<a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="0000FF"/>'
           f'</a:solidFill></a:rPr><a:t>{text}</a:t></a:r>' if text else "")
    return (f'<p:sp {NS}><p:nvSpPr><p:cNvPr id="2" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
            f'<a:prstGeom prst="{geom}"><a:avLst/></a:prstGeom>{fill}{line}{three_d}</p:spPr>'
            f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/>{run}'
            f'<a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp>')


def solid(hex6):
    return f'<a:solidFill><a:srgbClr val="{hex6}"/></a:solidFill>'


def disc(name, fill="808080", material="warmMatte", bottom=False, **scene_args):
    s3 = sp3d(material, bottom=BEVEL) if bottom else sp3d(material, bevel=BEVEL)
    return dict(name=name, fill=fill, material=material, **scene_args,
                xml=shape(name, (3, 2, 3, 3), "ellipse", solid(fill), scene(**scene_args) + s3))


def block(name, camera, depth=0.5, box=(3, 2.5, 3, 2)):
    return dict(name=name, camera=camera, depth=depth, box=list(box),
                xml=shape(name, box, "rect", solid("808080"),
                          scene(camera=camera) + sp3d(extrusion=round(depth * IN), colour="C00000")))


def ident():
    out = []
    for r in LEGACY_RIGS + RIGS:
        for m in ("warmMatte", "legacyPlastic"):
            out.append(disc(f"rig/{r}/{m}", material=m, rig=r))
    for m in ALL_MATERIALS:
        for r in ("threePt", "legacyNormal1"):
            out.append(disc(f"mat/{m}/{r}", material=m, rig=r))
    for c in LEGACY_CAMERAS + ["orthographicFront"] + OBLIQUE:
        out.append(block(f"cam/{c}", c))
    return out


def light_pairs():
    return ([(r, m) for r in LEGACY_RIGS for m in MATERIALS + LEGACY_MATERIALS]
            + [(r, m) for r in RIGS for m in LEGACY_MATERIALS])


def lights():
    out = [disc(f"{r}/{m}/{f}", fill=f, material=m, rig=r)
           for r, m in light_pairs() for f in ("808080", "4472C4")]
    for r in ("legacyFlat2", "legacyNormal2", "legacyHarsh3", "legacyNormal1"):
        for d in ("r", "b", "tl"):
            out.append(disc(f"dir/{r}/{d}", rig=r, direction=d))
    return out


def rigrot():
    rots = [(15, 0, 0), (30, 0, 0), (60, 0, 0), (90, 0, 0), (-30, 0, 0), (0, 15, 0), (0, 30, 0),
            (0, 60, 0), (0, 90, 0), (0, -30, 0), (0, 0, 30), (0, 0, 90), (0, 0, 200), (30, 30, 0),
            (30, 0, 45), (0, 30, 45), (20, 40, 60), (45, 300, 120), (10, 200, 0), (300, 0, 0)]
    out = []
    for r in ("threePt", "harsh", "legacyHarsh3"):
        for turn in rots:
            dirs = ("t", "r") if turn in ((30, 0, 0), (0, 30, 0), (20, 40, 60)) else ("t",)
            for d in dirs:
                out.append(disc(f"{r}/{','.join(map(str, turn))}/{d}", rig=r, direction=d,
                                rig_rot=list(turn)))
    return out


def rigrot2():
    rots = [None, (15, 0, 0), (0, 30, 0), (0, 0, 90), (30, 30, 0), (20, 40, 60), (-30, 0, 45)]
    out = []
    for r in LEGACY_RIGS + RIGS:
        mats = ("warmMatte", "metal", "plastic") if r in ("threePt", "soft", "legacyNormal2") else ("warmMatte",)
        for m in mats:
            for turn in rots:
                label = ",".join(map(str, turn or (0, 0, 0)))
                out.append(disc(f"{r}/{m}/{label}", material=m, rig=r,
                                rig_rot=list(turn) if turn else None))
    return out


def cams():
    out = []
    for c in LEGACY_CAMERAS:
        for depth in (0.25, 0.5, 1.0):
            out.append(block(f"{c}/{depth}/(3, 2.5, 3, 2)", c, depth))
        for box in ((0.5, 0.5, 2, 1.5), (6, 4.5, 3, 2.5)):
            out.append(block(f"{c}/0.5/{box}", c, 0.5, box))
    for c in ("obliqueTopRight", "obliqueTop", "orthographicFront"):
        out.append(block(f"{c}/0.5/(3, 2.5, 3, 2)", c))
    return out


def backdisc():
    extra = [("threePt", "warmMatte"), ("soft", "matte"), ("harsh", "metal"), ("flat", "plastic"),
             ("sunset", "warmMatte"), ("balanced", "clear")]
    return [disc(f"{r}/{m}/{f}", fill=f, material=m, rig=r, bottom=True, cam_rot=[0, 180, 0])
            for r, m in light_pairs() + extra for f in ("808080", "4472C4")]


def back(rigs):
    out = []
    for r in rigs:
        for m in MATERIALS + LEGACY_MATERIALS:
            for lat, lon in BACK_VIEWS:
                name = f"{r}/{m}/{lat},{lon}"
                three_d = scene(rig=r, cam_rot=(lat, lon, 0)) + sp3d(m, extrusion=76200)
                out.append(dict(name=name, rig=r, material=m, view=[lat, lon],
                                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid("4472C4"), three_d)))
    return out


def wire():
    w = "legacyWireframe"
    cases = [
        ("rect-plain", "rect", (3, 2.5, 3, 2), {}, dict()),
        ("rect-ext-oblique", "rect", (3, 2.5, 3, 2), dict(camera="obliqueTopRight"), dict(extrusion=457200, colour="C00000")),
        ("rect-ext-iso", "rect", (3, 2.5, 3, 2), dict(camera="isometricTopUp"), dict(extrusion=457200)),
        ("rect-ext-persp", "rect", (3, 2.5, 3, 2), dict(camera="perspectiveLeft"), dict(extrusion=457200)),
        ("rect-bevel", "rect", (3, 2.5, 3, 2), {}, dict(bevel=254000)),
        ("rect-ext-legacyoblique", "rect", (3, 2.5, 3, 2), dict(camera="legacyObliqueTopRight"), dict(extrusion=457200)),
        ("rect-contour", "rect", (3, 2.5, 3, 2), {}, dict(contour=38100)),
        ("tri-ext-oblique", "triangle", (3, 2.5, 3, 2), dict(camera="obliqueBottomLeft"), dict(extrusion=228600)),
        ("ellipse-ext-iso", "ellipse", (3, 2, 3, 3), dict(camera="isometricLeftDown"), dict(extrusion=228600)),
        ("rect-back", "rect", (3, 2.5, 3, 2), dict(cam_rot=(0, 150, 0)), dict(extrusion=228600)),
    ]
    return [dict(name=n, xml=shape(n, box, g, solid("4472C4"), scene(**sc) + sp3d(w, **s3)))
            for n, g, box, sc, s3 in cases]


def wire2():
    w = sp3d("legacyWireframe", extrusion=228600)
    sc = scene(camera="obliqueTopRight")
    box = (3, 2.5, 3, 2)
    gradient = ('<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>'
                '<a:gs pos="100000"><a:srgbClr val="00FF00"/></a:gs></a:gsLst><a:lin ang="0"/></a:gradFill>')
    red = '<a:ln w="76200"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>'
    return [dict(name="line-red", xml=shape("line-red", box, "rect", solid("4472C4"), sc + w, red)),
            dict(name="text", xml=shape("text", box, "rect", solid("4472C4"), sc + w, text="Ab")),
            dict(name="gradient", xml=shape("gradient", box, "rect", gradient, sc + w))]


SIDE_CAMERAS = (OBLIQUE + [c for c in LEGACY_CAMERAS if c.startswith("legacyOblique") and c != "legacyObliqueFront"])
SIDE_TURNS = [(0, 30, 0), (0, 330, 0), (20, 0, 0), (340, 0, 0), (20, 30, 0)]
SIDE_RIGS = ["threePt", "harsh", "flat", "soft", "balanced", "contrasting", "legacyNormal1", "legacyHarsh3",
             "sunrise"]
SIDE_MATERIALS = ["warmMatte", "matte", "metal", "plastic"]
FILLS = ("808080", "4472C4")


def solid_block(name, camera, fill, rig="threePt", material="warmMatte", direction="t", cam_rot=None,
                geom="rect", box=(3, 2.5, 3, 2), depth=0.5):
    three_d = (scene(camera=camera, rig=rig, direction=direction, cam_rot=cam_rot)
               + sp3d(material, extrusion=round(depth * IN), colour=fill))
    return dict(name=name, camera=camera, cam_rot=list(cam_rot) if cam_rot else None, rig=rig,
                material=material, direction=direction, fill=fill, geom=geom, box=list(box),
                depth=depth, xml=shape(name, box, geom, solid(fill), three_d))


def sides():
    out = []
    cams = [(c, None) for c in SIDE_CAMERAS] + [("orthographicFront", t) for t in SIDE_TURNS] + [
        ("isometricTopUp", None)]
    for camera, turn in cams:
        label = camera + ("" if turn is None else "/" + ",".join(map(str, turn)))
        for r in SIDE_RIGS:
            for m in SIDE_MATERIALS:
                for f in FILLS:
                    out.append(solid_block(f"{label}/{r}/{m}/{f}", camera, f, r, m, cam_rot=turn))
    for camera in ("obliqueTopLeft", "legacyObliqueBottomRight"):
        for d in ("tl", "l", "bl", "b", "br", "r", "tr"):
            for f in FILLS:
                out.append(solid_block(f"dir/{camera}/{d}/{f}", camera, f, direction=d))
    for camera in ("obliqueTopLeft", "legacyObliqueBottom"):
        for r in ("threePt", "harsh"):
            for f in FILLS:
                out.append(solid_block(f"octagon/{camera}/{r}/{f}", camera, f, r, geom="octagon",
                                       box=(3, 2, 3, 3)))
    return out


def wire3():
    w = "legacyWireframe"
    out = []
    bevels = [("bevel", dict(bevel=254000)), ("bevel-both", dict(bevel=254000, bottom=254000))]
    for cam, turn in (("isometricTopUp", None), ("obliqueTopRight", None), ("perspectiveLeft", None),
                      ("orthographicFront", (20, 30, 0))):
        for label, s3 in bevels:
            name = f"{label}/{cam}"
            out.append(dict(name=name, xml=shape(name, (3, 2.5, 3, 2), "rect", solid("4472C4"),
                                                 scene(camera=cam, cam_rot=turn) + sp3d(w, **s3))))
    curves = [("ellipse", (4, 3, 1, 1)), ("ellipse", (3, 2, 3, 3)), ("ellipse", (1.5, 0.5, 6, 6)),
              ("ellipse", (3, 2.5, 4, 2)), ("roundRect", (3, 2.5, 3, 2)), ("triangle", (3, 2.5, 3, 2)),
              ("hexagon", (3, 2.5, 3, 2)), ("wave", (3, 2.5, 3, 2)), ("donut", (3, 2, 3, 3)),
              ("can", (3, 2, 3, 3))]
    for geom, box in curves:
        for cam in ("isometricLeftDown", "obliqueTopRight"):
            name = f"curve/{geom}/{box}/{cam}"
            out.append(dict(name=name, xml=shape(name, box, geom, solid("4472C4"),
                                                 scene(camera=cam) + sp3d(w, extrusion=228600))))
    name = "curve/ellipse/bevel/isometricLeftDown"
    out.append(dict(name=name, xml=shape(name, (3, 2, 3, 3), "ellipse", solid("4472C4"),
                                         scene(camera="isometricLeftDown") + sp3d(w, bevel=254000))))
    return out


ROT_RIGS = ["threePt", "harsh", "soft", "legacyHarsh3"]
RIG_TURNS = [None, (30, 0, 0), (0, 30, 0), (20, 40, 60)]
FRONT_VIEWS = [(lat, lon) for lat in (0, 20, -20, 45, -45) for lon in (0, 25, -25, 50, -50)]


def square(name, rig, cam_rot, rig_rot, material="warmMatte", fill="4472C4", extra=None):
    three_d = scene(rig=rig, cam_rot=cam_rot, rig_rot=rig_rot) + sp3d(material, extrusion=76200)
    return dict(name=name, rig=rig, material=material, fill=fill,
                view=list(cam_rot[:2]), rig_rot=list(rig_rot) if rig_rot else None, **(extra or {}),
                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(fill), three_d))


def turned():
    """A turned rig seen from turned cameras: squares from the front and back views, discs from
    three cameras."""
    out = []
    for r in ROT_RIGS:
        for turn in RIG_TURNS:
            label = ",".join(map(str, turn or (0, 0, 0)))
            for lat, lon in FRONT_VIEWS + BACK_VIEWS:
                out.append(square(f"square/{r}/{label}/{lat},{lon}", r, (lat, lon, 0), turn))
            for cam in ((0, 30, 0), (20, 0, 0), (20, 330, 0)):
                out.append(disc(f"disc/{r}/{label}/{','.join(map(str, cam))}", rig=r, cam_rot=list(cam),
                                rig_rot=list(turn) if turn else None))
    return out


def harsh1():
    """legacyHarsh1 / metal from behind: the 25 back views on the grey and the blue square."""
    out = []
    for f in FILLS:
        for lat, lon in BACK_VIEWS:
            out.append(square(f"legacyHarsh1/metal/{f}/{lat},{lon}", "legacyHarsh1", (lat, lon, 0), None,
                              "metal", f))
    for m in ("metal", "warmMatte", "plastic"):
        for r in ("legacyHarsh1", "legacyHarsh2", "harsh"):
            for f in FILLS:
                out.append(disc(f"backdisc/{r}/{m}/{f}", fill=f, material=m, rig=r, bottom=True,
                                cam_rot=[0, 180, 0]))
    return out


def rigrot3():
    rots = [None, (15, 0, 0), (0, 30, 0), (0, 0, 90), (30, 30, 0), (20, 40, 60), (-30, 0, 45)]
    out = []
    for r in ("threePt", "flat", "sunset"):
        for m in MATERIALS:
            for turn in rots:
                label = ",".join(map(str, turn or (0, 0, 0)))
                for f in FILLS:
                    out.append(disc(f"{r}/{m}/{label}/{f}", fill=f, material=m, rig=r,
                                    rig_rot=list(turn) if turn else None))
    return out


CYLINDER_VIEWS = [("orthographicFront", (40, 0, 0)), ("orthographicFront", (320, 0, 0)),
                  ("orthographicFront", (0, 40, 0)), ("orthographicFront", (0, 320, 0)),
                  ("obliqueTopLeft", None), ("obliqueBottomRight", None), ("legacyObliqueTopRight", None),
                  ("legacyObliqueBottomLeft", None)]


def cylinder_pairs():
    return [(r, m) for r in RIGS + LEGACY_RIGS for m in MATERIALS + LEGACY_MATERIALS]


def cylinder(pairs):
    """A 2.5 in disc extruded 1 in, its sides every direction in the face's plane, seen from
    four turned and four oblique cameras."""
    out = []
    for r, m in pairs:
        for camera, turn in CYLINDER_VIEWS:
            label = camera + ("" if turn is None else "/" + ",".join(map(str, turn)))
            for f in FILLS:
                out.append(solid_block(f"{r}/{m}/{label}/{f}", camera, f, r, m, cam_rot=turn,
                                       geom="ellipse", box=(3.75, 2.5, 2.5, 2.5), depth=1.0))
    return out


def fronts():
    """A #4472C4 square seen from 25 views in front, for every material under threePt, flat and
    sunset: what a light row's glance row is fitted to."""
    out = []
    for r in ("threePt", "flat", "sunset"):
        for m in MATERIALS:
            for lat, lon in FRONT_VIEWS:
                out.append(square(f"{r}/{m}/{lat},{lon}", r, (lat, lon, 0), None, m))
    return out


WIDE_VIEWS = [(lat, lon) for lat in (-45, -30, -15, 0, 15, 30, 45) for lon in (-60, -40, -20, 0, 20, 40, 60)]
OFF_AXIS = ["isometricOffAxis1Left", "isometricOffAxis1Right", "isometricOffAxis2Left", "isometricOffAxis2Right",
            "isometricOffAxis3Bottom", "isometricOffAxis4Bottom"]


def fronts2():
    """The squares of `fronts` from a wider grid of views and the off-axis isometric presets, and
    a 12 pt circle bevel under threePt: the instruments the earlier rows were read on."""
    out = []
    for r in ("threePt", "flat", "sunset"):
        for m in MATERIALS:
            for lat, lon in WIDE_VIEWS:
                if (lat, lon) in FRONT_VIEWS:
                    continue
                out.append(square(f"{r}/{m}/{lat},{lon}", r, (lat, lon, 0), None, m))
            for cam in OFF_AXIS:
                three_d = scene(camera=cam, rig=r) + sp3d(m, extrusion=76200)
                out.append(dict(name=f"{r}/{m}/{cam}", rig=r, material=m, camera=cam,
                                xml=shape(f"{r}/{m}/{cam}", (3.5, 2.5, 2, 2), "rect", solid("4472C4"), three_d)))
    for m in ("warmMatte", "matte", "plastic"):
        three_d = scene() + f'<a:sp3d prstMaterial="{m}"><a:bevelT w="152400" h="152400"/></a:sp3d>'
        out.append(dict(name=f"bevel12/{m}", material=m, xml=shape(f"bevel12/{m}", (3, 2.5, 3, 2), "rect", solid("808080"), three_d)))
    return out


def discs():
    """Every rig with every current material, legacyPlastic and legacyMetal on a #808080 and a
    #4472C4 disc, unturned: the faces the material rows are fitted on."""
    return [disc(f"{r}/{m}/{f}", fill=f, material=m, rig=r)
            for r, m in cylinder_pairs() for f in FILLS]


TRANSLUCENT = ["clear", "powder", "translucentPowder"]
THROUGH_VIEWS = [("orthographicFront", (40, 0, 0)), ("obliqueTopLeft", None)]


def translucent():
    """What shows through the translucent materials: a 2.5 in disc extruded 1 in with a #808080
    face and a #FF0000 or #0000FF extrusion, under threePt, flat and sunset from two cameras (the
    face's change between the two colours is the weight of the surfaces behind it), with matte
    beside them; and a #808080 square with no depth turned by (20, 30, 0), which has nothing
    behind it."""
    out = []
    for r in ("threePt", "flat", "sunset"):
        for m in TRANSLUCENT + ["matte"]:
            if m == "matte" and r != "threePt":
                continue
            for camera, turn in THROUGH_VIEWS:
                label = camera + ("" if turn is None else "/" + ",".join(map(str, turn)))
                for c in ("FF0000", "0000FF"):
                    box = (3.75, 2.5, 2.5, 2.5)
                    three_d = (scene(camera=camera, rig=r, cam_rot=turn)
                               + sp3d(m, extrusion=IN, colour=c))
                    name = f"cyl/{r}/{m}/{label}/{c}"
                    out.append(dict(name=name, rig=r, material=m, camera=camera,
                                    cam_rot=list(turn) if turn else None, extrusion_colour=c,
                                    fill="808080", geom="ellipse", box=list(box), depth=1.0,
                                    xml=shape(name, box, "ellipse", solid("808080"), three_d)))
            name = f"flat/{r}/{m}"
            three_d = scene(rig=r, cam_rot=(20, 30, 0)) + sp3d(m)
            out.append(dict(name=name, rig=r, material=m, view=[20, 30], fill="808080",
                            xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid("808080"), three_d)))
    return out


def sheets():
    """A #4472C4 2 in square with no depth seen from the 25 front views, for clear, powder and
    translucentPowder under threePt, flat and sunset: one surface seen at one angle."""
    out = []
    for r in ("threePt", "flat", "sunset"):
        for m in TRANSLUCENT:
            for lat, lon in FRONT_VIEWS:
                name = f"{r}/{m}/{lat},{lon}"
                three_d = scene(rig=r, cam_rot=(lat, lon, 0)) + sp3d(m)
                out.append(dict(name=name, rig=r, material=m, fill="4472C4", view=[lat, lon],
                                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid("4472C4"), three_d)))
    return out



def tdiscs():
    """Every rig with clear, translucentPowder and powder on a #4472C4 disc: a single surface at
    every point, its colour and its coverage against its normal."""
    return [disc(f"{r}/{m}/4472C4", fill="4472C4", material=m, rig=r)
            for r in RIGS + LEGACY_RIGS for m in TRANSLUCENT]



def depths():
    """A #808080 2 in square extruded 0, 1, 3, 6, 18 and 72 pt, seen straight on and from (20, 30),
    in clear, powder, translucentPowder and matte under threePt: what the depth behind a face adds
    to it."""
    out = []
    for m in TRANSLUCENT + ["matte"]:
        for pt in (0, 1, 3, 6, 18, 72):
            for view in ((0, 0), (20, 30)):
                name = f"{m}/{pt}/{view[0]},{view[1]}"
                three_d = scene(cam_rot=(*view, 0)) + sp3d(m, extrusion=pt * 12700)
                out.append(dict(name=name, material=m, depth_pt=pt, view=list(view), fill="808080",
                                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid("808080"), three_d)))
    return out



def domes():
    """Ellipses 0.5, 1 and 3 in across domed by a circle bevel as wide and as high as their radius,
    under threePt in warmMatte, as a chart's 3D bubble is drawn, and the 3 in one in clear."""
    out = []
    for size, m in ((0.5, "warmMatte"), (1, "warmMatte"), (3, "warmMatte"), (3, "clear")):
        r = round(size / 2 * IN)
        name = f"dome/{size}/{m}"
        three_d = scene() + f'<a:sp3d prstMaterial="{m}"><a:bevelT w="{r}" h="{r}"/></a:sp3d>'
        out.append(dict(name=name, size=size, material=m, fill="4472C4",
                        xml=shape(name, (5 - size / 2, 3.75 - size / 2, size, size), "ellipse", solid("4472C4"), three_d)))
    return out


ZERO_MATERIALS = MATERIALS + ["legacyMatte"] + LEGACY_MATERIALS
ZERO_VIEWS = [(0, 0), (20, 30), (-25, -40), (45, 0), (0, 60)]


def zdepth():
    """A #808080 and a #4472C4 2 in square with no depth at all and with a 6 pt extrusion, in every
    material: under threePt from five views (the extruded one from the first three), and under flat,
    sunset and harsh straight on: what a face with nothing behind it is lit as."""
    out = []
    for m in ZERO_MATERIALS:
        for f in ("808080", "4472C4"):
            for k, view in enumerate(ZERO_VIEWS):
                for pt in (0, 6):
                    if pt and k >= 3:
                        continue
                    name = f"threePt/{m}/{f}/{pt}/{view[0]},{view[1]}"
                    three_d = scene(cam_rot=(*view, 0)) + sp3d(m, extrusion=pt * 12700)
                    out.append(dict(name=name, rig="threePt", material=m, fill=f, depth_pt=pt,
                                    view=list(view),
                                    xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(f), three_d)))
            for r in ("flat", "sunset", "harsh"):
                for pt in (0, 6):
                    name = f"{r}/{m}/{f}/{pt}/0,0"
                    three_d = scene(rig=r) + sp3d(m, extrusion=pt * 12700)
                    out.append(dict(name=name, rig=r, material=m, fill=f, depth_pt=pt, view=[0, 0],
                                    xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(f), three_d)))
    return out


STEEP_MATERIALS = ["metal", "softEdge", "dkEdge", "translucentPowder", "clear", "powder", "legacyMetal",
                   "warmMatte", "plastic", "softmetal"]
STEEP_VIEWS = [(45, 0), (0, 60), (-45, 0), (0, -60), (30, 45), (60, 0)]


def zdepth2():
    """The zdepth squares of the materials whose rows hold an edge or a sharp lobe, with no depth
    and with a 6 pt extrusion: under threePt from six steep views, and under harsh, soft and
    balanced from (30, 45): whether a face with nothing behind it keeps them."""
    out = []
    for m in STEEP_MATERIALS:
        for f in ("808080", "4472C4"):
            cases = [("threePt", v) for v in STEEP_VIEWS] + [(r, (30, 45)) for r in ("harsh", "soft", "balanced")]
            for r, view in cases:
                for pt in (0, 6):
                    name = f"{r}/{m}/{f}/{pt}/{view[0]},{view[1]}"
                    three_d = scene(rig=r, cam_rot=(*view, 0)) + sp3d(m, extrusion=pt * 12700)
                    out.append(dict(name=name, rig=r, material=m, fill=f, depth_pt=pt, view=list(view),
                                    xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(f), three_d)))
    return out


TBACK_VIEWS =[(0, 180), (20, 180), (-20, 180), (0, 155), (0, 205), (45, 130), (-45, 230),
               (20, 205), (0, 130)]


def tback():
    """A #4472C4 and a #808080 2 in square with a 6 pt extrusion seen from behind from nine views, in
    clear and translucentPowder under six rigs; and the backdisc disc in both under three: the
    opacity of a back face and the colour under it."""
    out = []
    for r in ("threePt", "flat", "soft", "sunset", "harsh", "legacyFlat1"):
        for m in ("clear", "translucentPowder"):
            for f in ("4472C4", "808080"):
                for lat, lon in TBACK_VIEWS:
                    name = f"sq/{r}/{m}/{f}/{lat},{lon}"
                    three_d = scene(rig=r, cam_rot=(lat, lon, 0)) + sp3d(m, extrusion=76200)
                    out.append(dict(name=name, rig=r, material=m, fill=f, view=[lat, lon],
                                    xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(f), three_d)))
    for r in ("threePt", "flat", "balanced"):
        for m in ("clear", "translucentPowder"):
            for f in ("808080", "4472C4"):
                out.append(disc(f"disc/{r}/{m}/{f}", fill=f, material=m, rig=r, bottom=True,
                                cam_rot=[0, 180, 0]))
    return out


def tbackall():
    """Every rig with clear and translucentPowder: the backdisc disc on #808080 and #4472C4 and the
    back-cur square from its 25 back views, which the back rows of the two are fitted on under
    their opacity."""
    out = []
    for r in RIGS + LEGACY_RIGS:
        for m in ("clear", "translucentPowder"):
            for f in ("808080", "4472C4"):
                out.append(disc(f"disc/{r}/{m}/{f}", fill=f, material=m, rig=r, bottom=True,
                                cam_rot=[0, 180, 0]))
            for lat, lon in BACK_VIEWS:
                name = f"sq/{r}/{m}/{lat},{lon}"
                three_d = scene(rig=r, cam_rot=(lat, lon, 0)) + sp3d(m, extrusion=76200)
                out.append(dict(name=name, rig=r, material=m, view=[lat, lon],
                                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid("4472C4"), three_d)))
    return out


def tpersp():
    """A #808080 2 in square with a #FF0000 extrusion 0.5 in deep, and the tclip rectangle's 20 pt
    bevel alone, in clear, translucentPowder and matte under threePt, through an orthographic and
    a perspective camera turned alike: what a perspective camera changes in the translucent
    sides."""
    out = []
    for m in ("clear", "translucentPowder", "matte"):
        for camera, turn in (("orthographicFront", (20, 30, 0)), ("perspectiveFront", (20, 30, 0)),
                             ("orthographicFront", (0, 45, 0)), ("perspectiveFront", (0, 45, 0))):
            label = f"{camera}/{turn[0]},{turn[1]}"
            name = f"ext/{m}/{label}"
            three_d = scene(camera=camera, cam_rot=turn) + sp3d(m, extrusion=IN // 2, colour="FF0000")
            out.append(dict(name=name, material=m, camera=camera, view=list(turn[:2]), fill="808080",
                            xml=shape(name, (4, 2.75, 2, 2), "rect", solid("808080"), three_d)))
            name = f"bevel/{m}/{label}"
            three_d = (scene(camera=camera, cam_rot=turn)
                       + f'<a:sp3d prstMaterial="{m}"><a:bevelT w="254000" h="254000"/></a:sp3d>')
            out.append(dict(name=name, material=m, camera=camera, view=list(turn[:2]), fill="4472C4",
                            xml=shape(name, (3.5, 2.75, 3, 2), "rect", solid("4472C4"), three_d)))
    return out


def tbackflat():
    """flat / translucentPowder seen from behind on a #4472C4 and a #808080 2 in square with a 6 pt
    extrusion from a 9 by 9 grid of views (lat -60 to 60, lon 120 to 240, 15 degrees apart), and the
    backdisc disc in both: the shape of that pair's back lobe."""
    out = []
    for f in ("4472C4", "808080"):
        for lat in range(-60, 61, 15):
            for lon in range(120, 241, 15):
                name = f"sq/{f}/{lat},{lon}"
                three_d = scene(rig="flat", cam_rot=(lat, lon, 0)) + sp3d("translucentPowder", extrusion=76200)
                out.append(dict(name=name, rig="flat", material="translucentPowder", fill=f, view=[lat, lon],
                                xml=shape(name, (3.5, 2.5, 2, 2), "rect", solid(f), three_d)))
        out.append(disc(f"disc/{f}", fill=f, material="translucentPowder", rig="flat", bottom=True,
                        cam_rot=[0, 180, 0]))
    return out


def tbevdepth():
    """A #808080 2 in matte square with an 18 pt extrusion, a 20 pt top or bottom bevel, both or
    neither, seen from (0, 45) and from behind at (0, 225): how far back a bevel puts the back face
    and whether a bevel alone draws a wall."""
    out = []
    parts = {"ext": (228600, ""), "ext+top": (228600, '<a:bevelT w="254000" h="254000"/>'),
             "ext+bottom": (228600, '<a:bevelB w="254000" h="254000"/>'),
             "top": (0, '<a:bevelT w="254000" h="254000"/>'), "bottom": (0, '<a:bevelB w="254000" h="254000"/>'),
             "ext+both": (228600, '<a:bevelT w="254000" h="254000"/><a:bevelB w="254000" h="254000"/>')}
    for view in ((0, 45), (0, 225), (35, 0)):
        for label, (ext, bevel) in parts.items():
            name = f"{label}/{view[0]},{view[1]}"
            ext_attr = f' extrusionH="{ext}"' if ext else ""
            three_d = (scene(cam_rot=(*view, 0))
                       + f'<a:sp3d prstMaterial="matte"{ext_attr}>{bevel}</a:sp3d>')
            out.append(dict(name=name, part=label, view=list(view), fill="808080",
                            xml=shape(name, (4, 2.75, 2, 2), "rect", solid("808080"), three_d)))
    return out


def tbevcams():
    """The tbevdepth square (matte #808080, 2 in, an 18 pt extrusion and a 20 pt top or bottom bevel,
    both or neither) through two oblique, a legacy oblique and two legacy perspective cameras: whether
    those cameras draw a bevel in depth."""
    out = []
    parts = {"none": (0, ""), "ext": (228600, ""), "ext+top": (228600, '<a:bevelT w="254000" h="254000"/>'),
             "ext+bottom": (228600, '<a:bevelB w="254000" h="254000"/>'),
             "top": (0, '<a:bevelT w="254000" h="254000"/>'),
             "ext+both": (228600, '<a:bevelT w="254000" h="254000"/><a:bevelB w="254000" h="254000"/>')}
    for camera in ("obliqueTopLeft", "obliqueBottomRight", "legacyObliqueTopRight",
                   "legacyPerspectiveTopLeft", "legacyPerspectiveBottomRight"):
        for label, (ext, bevel) in parts.items():
            name = f"{label}/{camera}"
            ext_attr = f' extrusionH="{ext}"' if ext else ""
            three_d = scene(camera=camera) + f'<a:sp3d prstMaterial="matte"{ext_attr}>{bevel}</a:sp3d>'
            out.append(dict(name=name, part=label, camera=camera, fill="808080",
                            xml=shape(name, (4, 2.75, 2, 2), "rect", solid("808080"), three_d)))
    return out


def tclip():
    """A #4472C4 3 by 2 in rectangle carrying a 20 pt bevel in clear and translucentPowder, under a
    perspective camera turned by (20, 30) and, with the bevel at its bottom, seen from (15, 200):
    where a projected face meets its translucent bevel."""
    out = []
    for m in ("clear", "translucentPowder"):
        for label, camera, turn, bevel in (("persp", "perspectiveFront", (20, 30, 0), "T"),
                                           ("back", "orthographicFront", (15, 200, 0), "B")):
            name = f"{label}/{m}"
            three_d = (scene(camera=camera, cam_rot=turn)
                       + f'<a:sp3d prstMaterial="{m}"><a:bevel{bevel} w="254000" h="254000"/></a:sp3d>')
            out.append(dict(name=name, material=m, camera=camera, view=list(turn[:2]), fill="4472C4",
                            xml=shape(name, (3.5, 2.75, 3, 2), "rect", solid("4472C4"), three_d)))
    return out


DECKS = {
    "zdepth": zdepth, "zdepth2": zdepth2, "tback": tback, "tbackall": tbackall, "tclip": tclip, "tpersp": tpersp, "tbackflat": tbackflat, "tbevdepth": tbevdepth, "tbevcams": tbevcams,
    "ident": ident, "lights": lights, "rigrot": rigrot, "rigrot2": rigrot2, "cams": cams,
    "backdisc": backdisc, "back-cur": lambda: back(RIGS), "back-leg": lambda: back(LEGACY_RIGS),
    "wire": wire, "wire2": wire2, "sides": sides, "wire3": wire3, "turned": turned, "harsh1": harsh1,
    "rigrot3": rigrot3, "discs": discs, "fronts": fronts, "fronts2": fronts2, "cylinder": lambda: cylinder(cylinder_pairs()),
    "translucent": translucent, "sheets": sheets, "tdiscs": tdiscs, "depths": depths, "domes": domes,
    "cylinder-pilot": lambda: cylinder([("threePt", "warmMatte"), ("threePt", "metal"), ("soft", "plastic")]),
}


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
    materials = sys.argv[sys.argv.index("--materials") + 1].split(",") if "--materials" in sys.argv else None
    for deck in chosen:
        make = DECKS[deck]
        cases = [case for case in make() if materials is None or case["material"] in materials]
        os.makedirs(f"{out}/{deck}", exist_ok=True)
        for k in range(0, len(cases), PART):
            write(f"{out}/{deck}/{deck}-{k // PART:02d}.pptx", cases[k:k + PART])


if __name__ == "__main__":
    main()
