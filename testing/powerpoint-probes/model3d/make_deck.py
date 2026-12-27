"""Writes the 3D model probe deck <out-dir>/model3d/model3d-00.pptx (and a .json naming each
slide's case): one `am3d:model3d` frame per 10 x 7.5 in slide, its model a box written by
glb.py, its fallback picture and `am3d:raster` a flat magenta PNG so that a slide drawn from the
stored picture shows at once.

With --vrt, writes the VRT case instead: <out-dir>/deck.pptx and <out-dir>/slides.tsv, the
cases VRT_CASES names (lights of every kind, the environment, turns, a texture, both viewports),
each model at the frame's centre (`am3d:spPr` offset 0).

With --rows, writes a deck a group of rows, <out-dir>/rows-<group>.pptx, and rows.json: on the first
slide of each a model without the row, on the others the same model stating it (row_groups).

Usage: python3 -I make_deck.py <out-dir>
       python3 -I make_deck.py --rows <out-dir>
       python3 -I make_deck.py --vrt testing/vrt/cases/model3d
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from lxml import etree  # noqa: E402
from pptx import Presentation  # noqa: E402
from pptx.opc.package import Part  # noqa: E402
from pptx.opc.packuri import PackURI  # noqa: E402
from pptx.util import Emu  # noqa: E402

import glb  # noqa: E402

A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
AM3D = "http://schemas.microsoft.com/office/drawing/2017/model3d"
A3DANIM = "http://schemas.microsoft.com/office/drawing/2018/animation/model3d"
AANIM = "http://schemas.microsoft.com/office/drawing/2018/animation"
REL_MODEL = "http://schemas.microsoft.com/office/2017/06/relationships/model3d"
REL_LINK = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
IN = 914400

DEFAULT_LIGHTS = (
    '<am3d:ambientLight><am3d:clr><a:scrgbClr r="50000" g="50000" b="50000"/></am3d:clr>'
    '<am3d:illuminance n="500000" d="1000000"/></am3d:ambientLight>'
    '<am3d:ptLight rad="0"><am3d:clr><a:scrgbClr r="100000" g="75000" b="50000"/></am3d:clr>'
    '<am3d:intensity n="9765625" d="1000000"/><am3d:pos x="21959998" y="70920001" z="16344003"/></am3d:ptLight>'
    '<am3d:ptLight rad="0"><am3d:clr><a:scrgbClr r="40000" g="60000" b="95000"/></am3d:clr>'
    '<am3d:intensity n="12250000" d="1000000"/><am3d:pos x="-37964106" y="51130435" z="57631972"/></am3d:ptLight>'
    '<am3d:ptLight rad="0"><am3d:clr><a:scrgbClr r="86837" g="72700" b="100000"/></am3d:clr>'
    '<am3d:intensity n="3125000" d="1000000"/><am3d:pos x="-37739122" y="58056624" z="-34769649"/></am3d:ptLight>')

AMBIENT_ONLY = ('<am3d:ambientLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>'
                '<am3d:illuminance n="1000000" d="1000000"/></am3d:ambientLight>')

DIRECTIONAL = ('<am3d:ambientLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>'
               '<am3d:illuminance n="0" d="1000000"/></am3d:ambientLight>'
               '<am3d:dirLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>'
               '<am3d:illuminance n="1000000" d="1000000"/><am3d:pos x="0" y="0" z="36000000"/>'
               '<am3d:lookAt x="0" y="0" z="0"/></am3d:dirLight>')


def ratio(tag, v):
    return f'<am3d:{tag} n="{round(v * 1000000)}" d="1000000"/>'


def model_xml(rid, box, camera, trans, lights, viewport, ext="", source="", raster=("Office3DRenderer", "16.0.8326")):
    x, y, w, h = (round(v * IN) for v in box)
    return (f'<am3d:model3d xmlns:am3d="{AM3D}" xmlns:a="{A}" xmlns:r="{R}" r:embed="{rid}">'
            f'<am3d:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
            f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr>{camera}{trans}{source}'
            f'<am3d:raster rName="{raster[0]}" rVer="{raster[1]}"><am3d:blip r:embed="{{RASTER}}"/></am3d:raster>'
            f'{ext}{viewport}{lights}</am3d:model3d>')


def camera(z=57591637, fov=2700000, ortho=None, pos=None):
    px, py, pz = pos or (0, 0, z)
    proj = f'<am3d:orthographic><am3d:sz n="{ortho}" d="1000000"/></am3d:orthographic>' if ortho else \
        f'<am3d:perspective fov="{fov}"/>'
    return (f'<am3d:camera><am3d:pos x="{px}" y="{py}" z="{pz}"/><am3d:up dx="0" dy="36000000" dz="0"/>'
            f'<am3d:lookAt x="0" y="0" z="0"/>{proj}</am3d:camera>')


def trans(mpu=1.0, pre=(0, 0, 0), scale=(1, 1, 1), rot=(0, 0, 0), post=(0, 0, 0)):
    return (f'<am3d:trans>{ratio("meterPerModelUnit", mpu)}'
            f'<am3d:preTrans dx="{pre[0]}" dy="{pre[1]}" dz="{pre[2]}"/>'
            f'<am3d:scale><am3d:sx n="{round(scale[0] * 1000000)}" d="1000000"/>'
            f'<am3d:sy n="{round(scale[1] * 1000000)}" d="1000000"/>'
            f'<am3d:sz n="{round(scale[2] * 1000000)}" d="1000000"/></am3d:scale>'
            f'<am3d:rot ax="{rot[0] * 60000}" ay="{rot[1] * 60000}" az="{rot[2] * 60000}"/>'
            f'<am3d:postTrans dx="{post[0]}" dy="{post[1]}" dz="{post[2]}"/></am3d:trans>')


def objvp(size):
    return f'<am3d:objViewport viewportSz="{size}"/>'


WINVP = '<am3d:winViewport/>'

RED = [(0.8, 0.1, 0.1, 1.0)]
SIX = [(0.9, 0.1, 0.1, 1), (0.1, 0.7, 0.1, 1), (0.1, 0.2, 0.9, 1), (0.9, 0.8, 0.1, 1),
       (0.6, 0.1, 0.8, 1), (0.1, 0.8, 0.8, 1)]


def cases():
    box = (3, 1.75, 4, 4)
    vp = objvp(3657600)
    tilt = (20, 30, 0)
    out = [
        dict(name="red-default", model=dict(colours=RED), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-default", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-front", model=dict(colours=SIX), camera=camera(), trans=trans(),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-ambient", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=AMBIENT_ONLY, viewport=vp),
        dict(name="six-directional", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DIRECTIONAL, viewport=vp),
        dict(name="six-ortho", model=dict(colours=SIX), camera=camera(ortho=1000000), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-fov20", model=dict(colours=SIX), camera=camera(fov=1200000), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-near", model=dict(colours=SIX), camera=camera(z=30000000), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-mpu2", model=dict(colours=SIX), camera=camera(), trans=trans(mpu=2.0, rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-scale", model=dict(colours=SIX), camera=camera(),
             trans=trans(scale=(1.5, 0.5, 1), rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-pre", model=dict(colours=SIX), camera=camera(),
             trans=trans(pre=(300000, 0, 0), rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-post", model=dict(colours=SIX), camera=camera(),
             trans=trans(post=(10000000, 0, 0), rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="six-vp-half", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=objvp(1828800)),
        dict(name="six-winvp", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=WINVP),
        dict(name="six-wide", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp, box=(1, 2.25, 8, 3)),
        dict(name="red-metal", model=dict(colours=RED, metallic=1.0, roughness=0.3), camera=camera(),
             trans=trans(rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="tex", model=dict(texture=True, colours=[(1, 1, 1, 1)]), camera=camera(),
             trans=trans(rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="flat-box", model=dict(colours=SIX, size=(2, 0.5, 1)), camera=camera(),
             trans=trans(rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="spin-poster0", model=dict(colours=SIX, spin=(4.0, "y"), spin_from=1), camera=camera(),
             trans=trans(rot=(20, 0, 0)), lights=AMBIENT_ONLY, viewport=vp, anim=(0, 4000, 0)),
        dict(name="spin-poster50", model=dict(colours=SIX, spin=(4.0, "y"), spin_from=1), camera=camera(),
             trans=trans(rot=(20, 0, 0)), lights=AMBIENT_ONLY, viewport=vp, anim=(0, 4000, 50000)),
        dict(name="spin-noposter", model=dict(colours=SIX, spin=(4.0, "y"), spin_from=1), camera=camera(),
             trans=trans(rot=(20, 0, 0)), lights=AMBIENT_ONLY, viewport=vp, anim=(0, 4000, None)),
        dict(name="spin-noext", model=dict(colours=SIX, spin=(4.0, "y"), spin_from=1), camera=camera(),
             trans=trans(rot=(20, 0, 0)), lights=AMBIENT_ONLY, viewport=vp),
    ]
    for c in out:
        c.setdefault("box", box)
    return out


def magenta_png():
    return glb._png(4, 4, [[255, 0, 255] * 4] * 4)


# The extension URIs PowerPoint 16.114 writes in `am3d:extLst` (a model inserted from its online
# library and saved).
EMBED_ANIM_URI = "{9A65AA19-BECB-4387-8358-8AD5134E1D82}"
POSTER_FRAME_URI = "{E9DE012E-A134-456F-84FE-255F9AAD75C6}"


def anim_ext(anim):
    """`anim` is (animId, length in ms, poster frame or None for no posterFrame)."""
    if anim is None:
        return ""
    anim_id, length, frame = anim
    poster = "" if frame is None else (
        f'<a:ext uri="{POSTER_FRAME_URI}"><a3danim:posterFrame xmlns:a3danim="{A3DANIM}" animId="{anim_id}"'
        + ("" if frame == 0 else f' frame="{frame}"') + '/></a:ext>')
    return (f'<am3d:extLst><a:ext uri="{EMBED_ANIM_URI}"><a3danim:embedAnim xmlns:a3danim="{A3DANIM}" '
            f'animId="{anim_id}"><a3danim:animPr length="{length}" count="indefinite"/></a3danim:embedAnim>'
            f'</a:ext>{poster}</am3d:extLst>')


def frame_xml(sid, name, box, model):
    x, y, w, h = (round(v * IN) for v in box)
    return (f'<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice xmlns:am3d="{AM3D}" Requires="am3d">'
            f'<p:graphicFrame xmlns:p="{P}" xmlns:a="{A}"><p:nvGraphicFramePr><p:cNvPr id="{sid}" name="{name}"/>'
            f'<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1" noChangeAspect="1"/></p:cNvGraphicFramePr>'
            f'<p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm>'
            f'<a:graphic><a:graphicData uri="{AM3D}">{model}</a:graphicData></a:graphic></p:graphicFrame>'
            f'</mc:Choice><mc:Fallback><p:pic xmlns:p="{P}" xmlns:a="{A}" xmlns:r="{R}"><p:nvPicPr>'
            f'<p:cNvPr id="{sid}" name="{name}"/><p:cNvPicPr><a:picLocks noGrp="1" noRot="1" noChangeAspect="1" '
            f'noMove="1" noResize="1" noEditPoints="1" noAdjustHandles="1" noChangeArrowheads="1" '
            f'noChangeShapeType="1" noCrop="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill>'
            f'<a:blip r:embed="{{RASTER}}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>'
            f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect">'
            f'<a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>')


M = 36000000
AMBIENT_OFF = ('<am3d:ambientLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>'
               '<am3d:illuminance n="0" d="1000000"/></am3d:ambientLight>')


LOOK = '<am3d:lookAt x="0" y="0" z="0"/>'


def point_light(intensity, pos, rad=0):
    return (AMBIENT_OFF + f'<am3d:ptLight rad="{rad}"><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/>'
            f'</am3d:clr>{ratio("intensity", intensity)}<am3d:pos x="{pos[0]}" y="{pos[1]}" z="{pos[2]}"/>'
            '</am3d:ptLight>')


def spot_light(angle, pos, rad=0):
    return (AMBIENT_OFF + f'<am3d:spotLight rad="{rad}" spotAng="{angle * 60000}"><am3d:clr><a:scrgbClr r="100000" '
            f'g="100000" b="100000"/></am3d:clr>{ratio("intensity", 1)}<am3d:pos x="{pos[0]}" y="{pos[1]}" '
            f'z="{pos[2]}"/><am3d:lookAt x="0" y="0" z="0"/></am3d:spotLight>')


def dir_light(angular=None, turn=0):
    """A directional light of the angular size `angular`, from the viewer's side `turn` degrees round to the right."""
    stated = "" if angular is None else f' angularRad="{angular}"'
    at = [round(36000000 * f(math.radians(turn))) for f in (math.sin, math.cos)]
    return (DIRECTIONAL.replace("<am3d:dirLight>", f"<am3d:dirLight{stated}>")
            .replace('x="0" y="0" z="36000000"', f'x="{at[0]}" y="0" z="{at[1]}"'))


def row_groups():
    """The base model and the same one stating one more row, a group a deck: a light's size, a light of
    no known kind, where the model came from, and who drew its stored picture. A directional light
    stating no size has a deck of its own, which PowerPoint asks to repair."""
    at = (M, M, 2 * M)
    point = point_light(6, at)
    groups = {
        "point": [dict(name=f"point rad {r} m", lights=point_light(6, at, round(r * M))) for r in (0, 0.1, 1)],
        "spot": [dict(name=f"spot rad {r} m", lights=spot_light(40, at, round(r * M))) for r in (0, 0.1, 1)],
        "directional": [dict(name="directional, no angularRad", lights=dir_light())],
        "directional-sizes": [dict(name=f"directional angularRad {a / 60000:g} degrees, roughness {r}", roughness=r,
                                   lights=dir_light(a))
                              for r, angles in ((0.2, (0, 1, 60, 600, 6000, 30000, 60000, 300000, 1200000, 2700000,
                                                       3600000, 5400000)), (0.5, (0, 1, 60000, 2700000)))
                              for a in angles],
        "directional-turns": [dict(name=f"directional {turn} degrees round, roughness {r}, metallic {m}", roughness=r,
                                   metallic=m, lights=dir_light(0, turn))
                              for m, rough, turns in ((0, (0.2, 0.5, 1), (45, 90, 120, 150)),
                                                      (1, (0.3, 0.6), (0, 60, 120)))
                              for r in rough for turn in turns],
        "unknown-light": [dict(name="point", lights=point),
                          dict(name="point and unkLight", lights=point + "<am3d:unkLight/>")],
        "source": [dict(name="point", lights=point), dict(name="point, attrSrcUrl", lights=point, source=True)],
        "raster": [dict(name="point", lights=point),
                   dict(name="point, raster of another renderer", lights=point, raster=("Another", "1.0"))],
    }
    for c in (c for group in groups.values() for c in group):
        c.update(model=dict(sphere=True, colour=(0.5, 0.5, 0.5, 1), roughness=c.pop("roughness", 0.2),
                            metallic=float(c.pop("metallic", 0)), rings=48, segments=96),
                 camera=camera(pos=(0, 0, 2 * M), ortho=1100000), trans=trans(), viewport=objvp(3657600),
                 box=(3, 1.75, 4, 4))
    groups["metal"] = metal()
    groups["several-lights"] = several_lights()
    groups["light-kinds"] = light_kinds()
    return groups


def metal():
    """The red metal of the case `metal` as a sphere and as its box, under its lights, those without the
    ambient one, and the ambient one alone."""
    ambient, points = DEFAULT_LIGHTS.split("</am3d:ambientLight>", 1)
    ambient += "</am3d:ambientLight>"
    dark = ambient.replace('n="500000"', 'n="0"')
    out = []
    for lit, lights in (("all lights", DEFAULT_LIGHTS), ("no ambient light", dark + points), ("ambient light alone", ambient)):
        out.append(dict(name=f"metal sphere, {lit}", lights=lights, camera=camera(pos=(0, 0, 2 * M), ortho=1100000), trans=trans(),
                        model=dict(sphere=True, colour=RED[0], roughness=0.3, metallic=1.0, rings=48, segments=96)))
        out.append(dict(name=f"metal box, {lit}", lights=lights, camera=camera(), trans=trans(rot=(20, 30, 0)),
                        model=dict(colours=RED, metallic=1.0, roughness=0.3)))
    for c in out:
        c.update(viewport=objvp(3657600), box=(3, 1.75, 4, 4))
    return out


def several_lights():
    """Which of several point lights light a sphere and a box: the three every model is given, by the
    camera, their order, how many there are, and the third one's place, strength and company."""
    dark, points = DEFAULT_LIGHTS.replace('n="500000"', 'n="0"', 1).split("</am3d:ambientLight>", 1)
    dark += "</am3d:ambientLight>"
    one, two, three = (f"{light}</am3d:ptLight>" for light in points.split("</am3d:ptLight>")[:3])
    level = camera(pos=(0, 0, 2 * M), ortho=1100000)
    ahead = three.replace('z="-34769649"', 'z="34769649"')
    strong = three.replace('n="3125000"', 'n="12500000"')
    fourth = point_light(3, (M, -2 * M, M)).removeprefix(AMBIENT_OFF)
    sphere = dict(sphere=True, colour=RED[0], roughness=0.3, metallic=1.0, rings=48, segments=96)
    box = dict(colours=RED, metallic=1.0, roughness=0.3)
    tilt = trans(rot=(20, 30, 0))
    plain = dict(sphere, metallic=0.0)
    out = [dict(name=name, model=model, camera=seen, trans=turned, lights=dark + lights)
           for name, model, seen, turned, lights in (
               ("sphere, three lights", sphere, level, trans(), one + two + three),
               ("sphere, three lights, perspective", sphere, camera(), trans(), one + two + three),
               ("box, three lights, orthographic", box, level, tilt, one + two + three),
               ("sphere, the third alone", sphere, level, trans(), three),
               ("sphere, the third first", sphere, level, trans(), three + one + two),
               ("sphere, the third in the middle", sphere, level, trans(), one + three + two),
               ("sphere, the first and the third", sphere, level, trans(), one + three),
               ("sphere, the third ahead", sphere, level, trans(), one + two + ahead),
               ("sphere, the third four times as strong", sphere, level, trans(), one + two + strong),
               ("sphere, four lights", sphere, level, trans(), one + two + three + fourth),
               ("sphere, a fourth ahead for the third", sphere, level, trans(), one + two + fourth),
               ("dielectric sphere, three lights", plain, level, trans(), one + two + three),
               ("box, the third alone", box, camera(), tilt, three),
               ("box, the first two", box, camera(), tilt, one + two))]
    for c in out:
        c.update(viewport=objvp(3657600), box=(3, 1.75, 4, 4))
    return out


def light_kinds():
    """Which of three or four lights of mixed kinds light a sphere: a red one from the upper right, a green
    one from the upper left, a blue one from below and a yellow one from the right, in this order."""
    places = ((M, M, 2 * M), (-M, M, 2 * M), (0, -M, 2 * M), (2 * M, 0, M))
    colours = ("100000 0 0", "0 100000 0", "0 0 100000", "100000 100000 0")
    shapes = {"point": ('<am3d:ptLight rad="0"{on}>', ratio("intensity", 6), "", "</am3d:ptLight>"),
              "spot": ('<am3d:spotLight rad="0" spotAng="7200000"{on}>', ratio("intensity", 6), LOOK, "</am3d:spotLight>"),
              "directional": ('<am3d:dirLight angularRad="0"{on}>', ratio("illuminance", 1), LOOK, "</am3d:dirLight>")}
    out = []
    for kinds in (("directional",) * 3, ("spot",) * 3, ("point", "directional", "spot"), ("directional", "point", "point"),
                  ("spot", "directional", "point"), ("point", "point", "directional", "directional"),
                  ("point", "point", "spot", "directional"), ("point off", "point", "point"),
                  ("point", "point off", "point", "point"), ("point dark", "point", "point"),
                  ("unknown", "point", "point", "point")):
        lights = ""
        for kind, place, colour in zip(kinds, places, colours):
            if kind == "unknown":
                lights += "<am3d:unkLight/>"
                continue
            shape, _, state = kind.partition(" ")
            head, strength, look, tail = shapes[shape]
            red, green, blue = colour.split()
            lights += (head.format(on=' enabled="0"' if state == "off" else "")
                       + f'<am3d:clr><a:scrgbClr r="{red}" g="{green}" b="{blue}"/></am3d:clr>'
                       + (ratio("intensity", 0) if state == "dark" else strength)
                       + f'<am3d:pos x="{place[0]}" y="{place[1]}" z="{place[2]}"/>{look}{tail}')
        out.append(dict(name=", ".join(kinds), lights=AMBIENT_OFF + lights, camera=camera(pos=(0, 0, 2 * M), ortho=1100000),
                        trans=trans(), viewport=objvp(3657600), box=(3, 1.75, 4, 4),
                        model=dict(sphere=True, colour=(0.5, 0.5, 0.5, 1), roughness=0.5, metallic=0.0, rings=48, segments=96)))
    return out


def vrt_cases():
    vp = objvp(3657600)
    tilt = (20, 30, 0)
    grey = [(0.5, 0.5, 0.5, 1.0)]
    out = [
        dict(name="default-lights", model=dict(colours=SIX), camera=camera(), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="turns", model=dict(colours=SIX, size=(1.0, 0.5, 0.25), roughness=1.0),
             camera=camera(ortho=2000000), trans=trans(rot=(20, 30, 50)), lights=AMBIENT_ONLY, viewport=vp),
        dict(name="point-light", model=dict(colours=grey, size=(1, 1, 0.01), roughness=0.5),
             camera=camera(ortho=1500000), trans=trans(), lights=point_light(1, (0, 0, M)), viewport=vp),
        dict(name="spot-light", model=dict(colours=grey, size=(1, 1, 0.01), roughness=1.0),
             camera=camera(ortho=1500000), trans=trans(), lights=spot_light(60, (0, 0, M)), viewport=vp),
        dict(name="metal", model=dict(colours=RED, metallic=1.0, roughness=0.3), camera=camera(),
             trans=trans(rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="texture", model=dict(texture=True, colours=[(1, 1, 1, 1)]), camera=camera(),
             trans=trans(rot=tilt), lights=DEFAULT_LIGHTS, viewport=vp),
        dict(name="environment", model=dict(sphere=True, colour=(0.5, 0.5, 0.5, 1), roughness=0.75, rings=48,
                                            segments=96),
             camera=camera(pos=(0, 0, 2 * M), ortho=1100000), trans=trans(), lights=AMBIENT_ONLY, viewport=vp),
        dict(name="window-viewport", model=dict(colours=SIX), camera=camera(z=2 * M), trans=trans(rot=tilt),
             lights=DEFAULT_LIGHTS, viewport=WINVP, box=(1, 2.25, 8, 3)),
    ]
    for c in out:
        c.setdefault("box", (3, 1.75, 4, 4))
    return out


def write(cases_, out_deck, glb_dir=None, centred=False):
    prs = Presentation()
    prs.slide_width, prs.slide_height = Emu(9144000), Emu(6858000)
    png_path = f"{os.path.dirname(out_deck)}/raster.png"
    with open(png_path, "wb") as f:
        f.write(magenta_png())
    info = []
    for k, c in enumerate(cases_):
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        model = dict(c["model"])
        data = glb.sphere(**model) if model.pop("sphere", False) else glb.box(**model)
        part = Part(PackURI(f"/ppt/media/model3d{k + 1}.glb"), "model/gltf-binary", prs.part.package, data)
        rid = slide.part.relate_to(part, REL_MODEL)
        _, raster = slide.part.get_or_add_image_part(png_path)
        box = c["box"]
        sp_box = (0, 0, box[2], box[3]) if centred else box
        source = ""
        if c.get("source"):
            link = slide.part.relate_to("https://example.com/model", REL_LINK, is_external=True)
            source = f'<am3d:attrSrcUrl r:id="{link}"/>'
        model = model_xml(rid, sp_box, c["camera"], c["trans"], c["lights"], c["viewport"],
                          anim_ext(c.get("anim")), source, c.get("raster", ("Office3DRenderer", "16.0.8326")))
        xml = frame_xml(2, f"3D Model {k + 1}", box, model).replace("{RASTER}", raster)
        slide.shapes._spTree.append(etree.fromstring(xml))
        info.append({key: v for key, v in c.items() if key in ("name", "box", "anim")})
        if glb_dir:
            with open(f"{glb_dir}/model{k + 1}.glb", "wb") as f:
                f.write(data)
    prs.save(out_deck)
    os.remove(png_path)
    return info


def main():
    if sys.argv[1] == "--vrt":
        out = sys.argv[2]
        os.makedirs(out, exist_ok=True)
        info = write(vrt_cases(), f"{out}/deck.pptx", centred=True)
        with open(f"{out}/slides.tsv", "w") as f:
            f.write("section\tkey\tslide\n")
            for k, c in enumerate(info, 1):
                f.write(f"model3d\tmodel3d/{c['name']}\t{k}\n")
        return
    if sys.argv[1] == "--rows":
        out = sys.argv[2]
        os.makedirs(out, exist_ok=True)
        names = {group: [c["name"] for c in write(cases_, f"{out}/rows-{group}.pptx", centred=True)]
                 for group, cases_ in row_groups().items()}
        with open(f"{out}/rows.json", "w") as f:
            json.dump(names, f, indent=0)
        return
    out = f"{sys.argv[1]}/model3d"
    os.makedirs(out, exist_ok=True)
    info = write(cases(), f"{out}/model3d-00.pptx", glb_dir=out)
    with open(f"{out}/model3d-00.json", "w") as f:
        json.dump(info, f, indent=0)


if __name__ == "__main__":
    main()
