"""The cases of this probe. A page is a list of cases, laid in rows over the slide; a case is its name,
the kind of element (`pic`, `sp`, `cxn` or `group`) and what `drawing.Drawer` draws it with."""

from math import radians, tan

from drawing import (BOX, NO_LINE, blip, gradient, guide, line, pattern, polygon, scene, solid, solid_format, style)

TURNED = scene("isometricOffAxis1Right")
BEVEL = (190500, 95250)
THIN = (63500, 25400)
DEPTH = 381000
SHADOW = ('<a:effectLst><a:outerShdw blurRad="0" dist="152400" dir="2700000" algn="tl" rotWithShape="0">'
          '<a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>')
GLOW = '<a:effectLst><a:glow rad="101600"><a:srgbClr val="FFC000"><a:alpha val="60000"/></a:srgbClr></a:glow></a:effectLst>'
INNER = ('<a:effectLst><a:innerShdw blurRad="0" dist="101600" dir="2700000"><a:srgbClr val="000000"><a:alpha val="60000"/>'
         "</a:srgbClr></a:innerShdw></a:effectLst>")
SOFT = '<a:effectLst><a:softEdge rad="63500"/></a:effectLst>'
REFLECTED = ('<a:effectLst><a:reflection blurRad="0" stA="60000" endA="0" endPos="60000" dist="50800" dir="5400000" '
             'sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>')
LOW = (60, 40, 200, 90)


def pair(name, fill=None, **k):
    """A picture, and a shape filled with the same picture."""
    fill = fill or {}
    shape = {"ln": NO_LINE, **k}
    return [(f"{name}, picture", "pic", dict(fill=blip(tag="p:blipFill", **fill), **k)),
            (f"{name}, shape", "sp", dict(fill=blip(**fill), **shape))]


def picture(name, fill=None, **k):
    return [(name, "pic", dict(fill=blip(tag="p:blipFill", **(fill or {})), **k))]


def shape(name, **k):
    return [(name, "sp", k)]


def connector(name, ln, **k):
    return [(name, "cxn", dict(ln=ln, **k))]


def pictures():
    front = scene() + solid_format(bevel=BEVEL)
    rings, clear = {"picture": "rings"}, {"picture": "clear"}
    thick = line(57150)
    yield (pair("bevel", three_d=front) + pair("bevel, rings", rings, three_d=front)
           + pair("bevel, line 1 pt", three_d=front, ln=line(12700)) + pair("bevel, line 4.5 pt, rings", rings, three_d=front, ln=thick)
           + pair("bevel, ellipse", three_d=front, geom="ellipse")
           + pair("bevel, ellipse, line 4.5 pt, rings", rings, three_d=front, geom="ellipse", ln=thick))
    yield ([c for hex6 in ("808080", "C00000", "FFFFFF", "000000") for c in shape(f"bevel, {hex6}", fill=solid(hex6), three_d=front)]
           + pair("bevel, clear", clear, three_d=front) + picture("bevel, clear, fill behind", clear, three_d=front, behind=solid("FFC000"))
           + picture("bevel, half clear", {"effects": '<a:alphaModFix amt="50000"/>'}, three_d=front)
           + picture("bevel, grey", {"effects": "<a:grayscl/>"}, three_d=front)
           + picture("bevel, duotone", {"effects": '<a:duotone><a:srgbClr val="1F3864"/><a:srgbClr val="FFE699"/></a:duotone>'}, three_d=front)
           + picture("bevel, clear, line 4.5 pt", clear, three_d=front, ln=thick)
           + picture("bevel, clear, line 4.5 pt, fill behind", clear, three_d=front, ln=thick, behind=solid("FFC000")))
    cropped = {"picture": "rings", "crop": 'l="20000" t="10000" r="15000" b="30000"'}
    shrunk = {"picture": "rings", "crop": 'l="-20000" t="-10000" r="-15000" b="-30000"'}
    margins = {"picture": "rings", "place": '<a:stretch><a:fillRect l="20000" t="10000" r="15000" b="30000"/></a:stretch>'}
    tiled = {"place": '<a:tile tx="0" ty="0" sx="25000" sy="25000" flip="none" algn="tl"/>'}
    yield (pair("bevel, cropped", cropped, three_d=front) + picture("bevel, crop past the picture", shrunk, three_d=front)
           + picture("bevel, crop past the picture, fill behind", shrunk, three_d=front, behind=solid("FFC000"))
           + pair("bevel, margins", margins, three_d=front) + pair("bevel, tiled", tiled, three_d=front)
           + pair("bevel, turned 30, mirrored", three_d=front, rot=30, flips=' flipH="1"')
           + picture("bevel, mirrored", three_d=front, flips=' flipH="1"')
           + picture("bevel, rounded, line 4.5 pt", three_d=front, geom="roundRect", ln=thick))
    deep = TURNED + solid_format(depth=DEPTH)
    raised = TURNED + solid_format(depth=DEPTH, bevel=BEVEL)
    yield (pair("turned, deep", three_d=deep) + pair("turned, deep, line 4.5 pt", three_d=deep, ln=thick)
           + pair("turned, deep, bevel", three_d=raised) + pair("turned, bevel, rings", rings, three_d=TURNED + solid_format(bevel=BEVEL))
           + picture("turned, deep, side colour", three_d=TURNED + solid_format(depth=DEPTH, side="FFC000"))
           + picture("turned, deep, bevel, ellipse, line 4.5 pt", three_d=raised, geom="ellipse", ln=thick)
           + picture("turned, deep, clear, fill behind", clear, three_d=raised, behind=solid("FFC000"))
           + picture("turned, deep, clear", clear, three_d=raised))
    relaxed, facing = scene("perspectiveRelaxed"), scene("perspectiveContrastingRightFacing")
    heroic = scene("perspectiveHeroicExtremeLeftFacing")
    yield (pair("perspectiveRelaxed alone", three_d=relaxed) + pair("perspectiveContrastingRightFacing, deep", three_d=facing + solid_format(depth=DEPTH))
           + pair("perspectiveRelaxed, deep, bevel, rings", rings, three_d=relaxed + solid_format(depth=DEPTH, bevel=BEVEL))
           + pair("perspectiveHeroicExtremeLeftFacing, contour", three_d=heroic + solid_format(contour=25400))
           + pair("isometricTopUp alone, line 4.5 pt", three_d=scene("isometricTopUp"), ln=thick)
           + pair("straight on alone, line 4.5 pt", three_d=scene(), ln=thick))
    yield ([c for m in ("metal", "clear", "softEdge", "flat", "dkEdge", "plastic")
            for c in picture(f"bevel, {m}", three_d=scene() + solid_format(bevel=BEVEL, material=m))]
           + shape("bevel, metal, shape", fill=blip(), three_d=scene() + solid_format(bevel=BEVEL, material="metal"))
           + picture("bevel, harsh rig turned", three_d=scene(rig="harsh", turn=(0, 0, 90)) + solid_format(bevel=BEVEL))
           + picture("shadow, bevel", three_d=front, effects=SHADOW) + pair("shadow, turned, deep", three_d=deep, effects=SHADOW)
           + picture("glow, bevel", three_d=front, effects=GLOW))
    yield (pair("reflected, bevel", three_d=front, effects=REFLECTED, box=LOW) + pair("reflected, turned, deep", three_d=deep, effects=REFLECTED, box=LOW)
           + pair("soft edges, bevel", three_d=front, effects=SOFT) + pair("inner shadow, bevel", three_d=front, effects=INNER)
           + pair("effect style", styled=style(3)) + pair("effect style, own effects", styled=style(3), effects=SHADOW))
    top = scene("isometricTopUp")
    left, right = (30, 60, 120, 110), (170, 60, 120, 110)

    def grouped(name, how, **k):
        children = [c for box, make in ((left, picture), (right, lambda n, **o: shape(n, fill=blip(), **o)))
                    for c in make(f"{name} {box[0]}", three_d=how, box=box)]
        return [(name, "group", dict(children=children, box=(30, 60, 260, 110), **{"three_d": top, **k}))]
    yield (grouped("group, deep", solid_format(depth=DEPTH // 2)) + grouped("group, flat children", "")
           + grouped("group, bevel", solid_format(bevel=THIN)) + grouped("group mirrored, deep", solid_format(depth=DEPTH // 2), flips=' flipH="1"')
           + grouped("group turned, deep", solid_format(depth=DEPTH // 2), rot=20)
           + grouped("group, own scenes", scene() + solid_format(depth=DEPTH // 2))
           + shape("bevel, gradient", fill=gradient(), three_d=front) + shape("bevel, gradient from the centre", fill=gradient(path=True), three_d=front)
           + shape("bevel, pattern", fill=pattern(), three_d=front)
           + shape("turned, deep, bevel, gradient", fill=gradient(), three_d=raised)
           + shape("turned, deep, bevel, gradient from the centre", fill=gradient(path=True), three_d=raised)
           + shape("turned, deep, bevel, pattern", fill=pattern(), three_d=raised))
    # The formats PowerPoint's picture styles are made of.
    pale = solid("FFFFFF", '<a:shade val="85000"/>')
    corner = [guide("adj", v) for v in (4167, 11111, 16667)]

    def framed(width, colour, cap="sq"):
        return line(width, solid(colour), f' cap="{cap}"', '<a:miter lim="800000"/>')
    near = scene("perspectiveFront", fov=5400000, turn=(0, 0, 35))
    yield (picture("matte frame", behind=pale, ln=framed(88900, "FFFFFF"),
                   three_d=scene(rig="twoPt", turn=(0, 0, 120)) + solid_format(bevel=(25400, 19050)), effects=SHADOW)
           + picture("metal frame", ln=framed(190500, "C8C6BD"), three_d=near + solid_format(depth=25400, bevel=(304800, 152400, "hardEdge"), side="000000"))
           + picture("metal frame, rounded", geom="roundRect", guides=corner[1], ln=framed(190500, "C8C6BD", "rnd"),
                     three_d=near + solid_format(depth=25400, bevel=(304800, 152400, "hardEdge"), side="FFFFFF"))
           + picture("metal frame, oval", geom="ellipse", ln=framed(190500, "C8C6BD", "rnd"),
                     three_d=near + solid_format(depth=25400, bevel=(304800, 152400, "hardEdge"), side="FFFFFF"))
           + picture("bevelled rectangle", geom="roundRect", guides=corner[0], behind=solid("FFFFFF"), ln=framed(76200, "EAEAEA"),
                     three_d=scene(turn=(0, 0, 45)) + solid_format(bevel=(76200, 38100), contour=6350, edge="C0C0C0"))
           + picture("bevelled perspective", geom="roundRect", guides=corner[2],
                     three_d=scene("perspectiveContrastingRightFacing", rig="twoPt", rot=(10, 325, 0), fov=2700000)
                     + solid_format(bevel=(101600, 101600), contour=6350, material="matte", edge="969696"))
           + picture("relaxed perspective", behind=pale, ln=framed(88900, "FFFFFF"),
                     three_d=scene("perspectiveRelaxed", rot=(330, 0, 0)) + solid_format(bevel=(25400, 19050)), effects=SHADOW)
           + picture("turned frame", ln=framed(88900, "FFFFFF"), three_d=scene(rig="twoPt", rot=(0, 0, 6), turn=(0, 0, 120))
                     + solid_format(bevel=(25400, 19050), contour=12700, edge="969696"), effects=SHADOW)
           + picture("bevelled oval", geom="ellipse", ln=framed(63500, "333333", "rnd"),
                     three_d=scene(rig="contrasting", turn=(0, 0, 50)) + solid_format(bevel=(95250, 31750), contour=7620, edge="333333"))
           + picture("relaxed metal", three_d=scene("perspectiveRelaxedModerately", fov=6000000) + solid_format(depth=127000, bevel=THIN, material="metal"))
           + picture("deep, back bevel", three_d=TURNED + solid_format(depth=DEPTH, back=BEVEL))
           + picture("seen from behind", three_d=scene(rot=(0, 160, 0)) + solid_format(depth=DEPTH // 2, bevel=BEVEL)))


def lines():
    front = scene() + solid_format(bevel=THIN)
    wide = scene() + solid_format(bevel=BEVEL)
    slant = (60, 60, 200, 110)
    on = {"three_d": front, "box": slant}
    flat, upright = (60, 115, 200, 0), (160, 50, 0, 140)
    yield ([c for w in (12700, 38100, 76200, 190500, 381000) for c in connector(f"line {w}", line(w), **on)]
           + [c for w in (76200, 190500) for c in shape(f"line {w}, shape", fill="", geom="line", ln=line(w), **on)]
           + connector("line 190500, wide bevel", line(190500), three_d=wide, box=slant)
           + connector("round cap", line(190500, attrs=' cap="rnd"'), **on) + connector("square cap", line(190500, attrs=' cap="sq"'), **on)
           + connector("level", line(190500), three_d=front, box=flat) + connector("upright", line(190500), three_d=front, box=upright))

    def bent(name, geom="bentConnector3", width=190500, inner="", attrs="", **k):
        return connector(name, line(width, attrs=attrs, inner=inner), geom=geom, **{**on, **k})
    yield (bent("elbow") + bent("elbow, mitre", inner='<a:miter lim="800000"/>') + bent("elbow, cut", inner="<a:bevel/>")
           + bent("elbow, round", inner="<a:round/>") + bent("elbow, thin", width=38100)
           + bent("curve", "curvedConnector3") + bent("curve, thin", "curvedConnector3", 38100)
           + shape("elbow, shape", fill="", geom="bentConnector3", ln=line(190500), **on)
           + bent("one elbow", "bentConnector2") + bent("elbow, mirrored", flips=' flipV="1"')
           + bent("elbow, turned", rot=90, box=(105, 20, 110, 200)) + bent("double line", "line", 190500, attrs=' cmpd="dbl"'))

    def ended(name, width, tail, head="", geom="line", **k):
        ends = f'<a:headEnd type="{head}"/>' if head else ""
        return connector(name, line(width, inner=f'{ends}<a:tailEnd type="{tail}"/>'), geom=geom, **{**on, **k})

    def dashed(name, dash, cap="", **k):
        cap = f' cap="{cap}"' if cap else ""
        return connector(name, line(114300, attrs=cap, inner=f'<a:prstDash val="{dash}"/>'), **{**on, **k})
    yield (ended("triangle", 76200, "triangle") + ended("triangles, thick", 190500, "triangle", "triangle")
           + ended("stealth", 114300, "stealth") + ended("oval", 114300, "oval", "oval") + ended("diamond", 114300, "diamond")
           + ended("open arrow", 114300, "arrow") + ended("elbow, triangle", 76200, "triangle", geom="bentConnector3")
           + ended("curve, triangle", 76200, "triangle", geom="curvedConnector3")
           + dashed("dash", "dash") + dashed("sysDot", "sysDot") + dashed("lgDashDot", "lgDashDot") + dashed("dash, round cap", "dash", "rnd"))
    deep = {"three_d": TURNED + solid_format(depth=DEPTH, bevel=THIN), "box": slant}
    bare = {"three_d": TURNED + solid_format(depth=DEPTH), "box": slant}
    yield (connector("turned, line 76200", line(76200), **deep) + connector("turned, line 190500", line(190500), **deep)
           + connector("turned, elbow", line(114300), geom="bentConnector3", **deep) + connector("turned, curve", line(114300), geom="curvedConnector3", **deep)
           + ended("turned, triangle", 114300, "triangle", **deep) + dashed("turned, dash", "dash", **deep)
           + connector("turned, level", line(190500), three_d=deep["three_d"], box=flat)
           + shape("turned, line 190500, shape", fill="", geom="line", ln=line(190500), **deep)
           + connector("turned, side colour", line(190500), three_d=TURNED + solid_format(depth=DEPTH, side="4472C4"), box=slant)
           + connector("turned, contour", line(190500), three_d=TURNED + solid_format(depth=DEPTH, contour=25400, side="4472C4", edge="00B050"), box=slant)
           + connector("turned, no bevel, elbow", line(114300), geom="bentConnector3", **bare) + connector("turned alone", line(190500), three_d=TURNED, box=slant))
    yield (connector("perspective, deep", line(190500), three_d=scene("perspectiveContrastingRightFacing") + solid_format(depth=DEPTH, bevel=THIN), box=slant)
           + connector("gradient", line(190500, gradient()), **on) + connector("pattern", line(190500, pattern()), **on)
           + connector("half clear", line(190500, solid("C00000", '<a:alpha val="50000"/>')), **on)
           + connector("shadow", line(114300), effects=SHADOW, **on) + connector("turned, shadow", line(114300), effects=SHADOW, **deep)
           + connector("effect style", line(114300), styled=style(3), box=slant)
           + connector("metal", line(190500), three_d=scene() + solid_format(bevel=THIN, material="metal"), box=slant)
           + connector("glow", line(114300), effects=GLOW, **on) + connector("format without a scene", line(190500), three_d=solid_format(bevel=THIN), box=slant)
           + [("group", "group", dict(children=connector("group, line", line(114300), three_d=solid_format(depth=DEPTH // 2, bevel=THIN), box=slant),
                                      three_d=scene("isometricTopUp"), box=slant))]
           + connector("turned, half clear", line(190500, solid("C00000", '<a:alpha val="50000"/>')), **deep))


def contours():
    grey = {"fill": solid("808080")}

    def edged(name, contour, camera=TURNED, geom="rect", depth=DEPTH, more=None, **k):
        format_ = {"depth": depth, "side": "4472C4" if depth else None, "contour": contour, **(more or {})}
        return shape(name, geom=geom, three_d=camera + solid_format(**format_), **{**grey, **k})
    yield ([c for w in (0, 12700, 25400, 50800, 101600) for c in edged(f"contour {w}", w)]
           + [c for w in (25400, 50800) for c in edged(f"no depth, contour {w}", w, depth=0)]
           + [c for w in (0, 25400, 50800) for c in edged(f"ellipse, contour {w}", w, geom="ellipse")]
           + edged("triangle", 25400, geom="triangle") + edged("rounded", 25400, geom="roundRect"))
    yield [c for g in ("star5", "corner", "donut", "frame", "hexagon", "plus") for w in (0, 25400) for c in edged(f"{g}, contour {w}", w, geom=g)]
    top, both = {"bevel": BEVEL}, {"bevel": BEVEL, "back": BEVEL}
    yield ([c for w in (0, 25400, 50800) for c in edged(f"bevel, contour {w}", w, more=top)]
           + edged("back bevel", 25400, more={"back": BEVEL}) + edged("both bevels", 25400, more=both)
           + edged("bevel, no depth", 25400, depth=0, more=top)
           + [c for w in (0, 25400) for c in edged(f"ellipse, bevel, contour {w}", w, geom="ellipse", more=top)]
           + edged("line 4.5 pt, bevel", 25400, more={**top, "edge": "00B050"}, ln=line(57150)) + edged("line 4.5 pt", 25400, more={"edge": "00B050"}, ln=line(57150))
           + edged("line alone", 25400, more={"edge": "00B050"}, ln=line(114300), fill="<a:noFill/>")
           + picture("picture, bevel", three_d=TURNED + solid_format(depth=DEPTH, side="4472C4", contour=25400, bevel=BEVEL)))
    cameras = [("obliqueTopRight", None), ("perspectiveFront", None), ("perspectiveContrastingRightFacing", None), ("perspectiveRelaxed", None),
               ("isometricTopUp", None), ("isometricLeftDown", None), ("orthographicFront", (20, 30, 0)), ("orthographicFront", (0, 5, 0)),
               ("legacyObliqueTopRight", None), ("legacyPerspectiveTopRight", None), ("orthographicFront", (0, 150, 0)), ("orthographicFront", None)]
    yield [c for camera, rot in cameras for c in edged(f"{camera} {rot or ''}".strip(), 25400, camera=scene(camera, rot=rot))]
    plain = {"edge": "808080"}

    def half(cases):
        """The same with a contour half clear."""
        return [(n, kind, {**k, "three_d": k["three_d"].replace('<a:srgbClr val="FF0000"/></a:contourClr>',
                                                                '<a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:contourClr>')}) for n, kind, k in cases]
    yield (edged("grey contour", 50800, more=plain) + edged("grey contour, harsh", 50800, camera=scene("isometricOffAxis1Right", rig="harsh"), more=plain)
           + edged("grey contour, sunset", 50800, camera=scene("isometricOffAxis1Right", rig="sunset"), more=plain)
           + half(edged("half clear contour", 50800)) + edged("metal", 50800, more={"material": "metal", **plain})
           + edged("clear", 25400, more={"material": "clear"}) + edged("straight on, no depth", 50800, camera=scene(), depth=0)
           + edged("straight on, bevel", 50800, camera=scene(), more=top) + edged("straight on, ellipse", 50800, camera=scene(), geom="ellipse")
           + edged("straight on, grey contour", 50800, camera=scene(), more=plain) + half(edged("straight on, half clear contour", 50800, camera=scene()))
           + edged("shadow", 25400, effects=SHADOW))


LARGE = (640, 360)
ROOM = (120, 50, 400, 260)


def bevels():
    yield [c for p in PRESETS for c in shape(p, three_d=TURNED + solid_format(bevel=(*BEVEL, p)))]
    big = (381000, 190500)
    kinds = ("rect", "roundRect", "ellipse", "triangle")
    yield LARGE, [c for g in kinds for c in shape(g, geom=g, box=ROOM, three_d=TURNED + solid_format(bevel=big))]
    turns = [scene("perspectiveRelaxed"), scene("isometricTopUp"), scene(rot=(20, 30, 0)), scene(rot=(0, 55, 0))]
    names = ("perspectiveRelaxed", "isometricTopUp", "20, 30", "0, 55")
    yield LARGE, [c for n, t in zip(names, turns) for c in shape(n, box=ROOM, three_d=t + solid_format(bevel=big))]
    blue = solid("4472C4")
    yield LARGE, [c for g in kinds for c in shape(f"{g}, line 9 pt", geom=g, box=ROOM, fill=blue, ln=line(114300), three_d=TURNED + solid_format(bevel=big))]
    yield LARGE, [c for g in kinds for c in shape(f"{g}, line 9 pt, straight on", geom=g, box=ROOM, fill=blue, ln=line(114300), three_d=scene() + solid_format(bevel=big))]
    steep = (254000, 254000)
    yield (LARGE, shape("steep", box=ROOM, three_d=TURNED + solid_format(bevel=steep, depth=DEPTH)) + shape("steep, ellipse, metal", geom="ellipse", box=ROOM, three_d=TURNED + solid_format(bevel=steep, material="metal"))
           + shape("star", geom="star5", box=ROOM, three_d=TURNED + solid_format(bevel=(127000, 127000), depth=DEPTH))
           + picture("picture", {"picture": "rings"}, box=ROOM, three_d=TURNED + solid_format(bevel=big)))


PRESETS = ["circle", "relaxedInset", "cross", "angle", "softRound", "convex", "coolSlant", "divot", "riblet", "hardEdge", "artDeco", "slope"]
# The angles by which the outline of `ramps` turns, each once inward and once outward.
RAMPS = (5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 75)


def ramps():
    """A block whose upper edge climbs and falls by each angle of `RAMPS`, level between them."""
    points, x, y, way = [(0, 60)], 60, 60, -1
    for k, angle in enumerate(RAMPS):
        run = min(40, 40 / tan(radians(angle)))
        points.append((x, y))
        x, y, way = x + run, y + way * run * tan(radians(angle)), -way
        points.append((x, y))
        x += 45
    return polygon([*points, (1000, points[-1][1]), (1000, 140), (0, 140)], (1000, 140))


def edges():
    thick, deep = 304800, 952500
    room = (200, 90, 240, 160)

    def edged(name, rot=None, geom="rect", depth=0, contour=thick, more=None, camera="orthographicFront", box=room, **k):
        look = solid_format(**{"depth": depth, "side": "4472C4" if depth else None, "contour": contour, **(more or {})})
        return shape(name, geom=geom, box=box, fill=solid("808080"), three_d=scene(camera, rot=rot) + look, **k)
    yield LARGE, [c for lon in (0, 30, 60, 90) for c in edged(f"no depth, 0 {lon}", (0, lon, 0))]
    yield LARGE, [c for rot in ((0, 90, 0), (0, 45, 0), (20, 30, 0), (45, 45, 0)) for c in edged("deep, {} {}".format(*rot), rot, depth=deep)]
    yield LARGE, (edged("triangle", geom="triangle") + edged("triangle, deep, 20 30", (20, 30, 0), "triangle", deep)
                  + edged("ellipse, deep, 20 30", (20, 30, 0), "ellipse", deep) + edged("rounded, deep, 0 45", (0, 45, 0), "roundRect", deep))
    slope = {"bevel": (381000, 381000, "angle")}
    yield LARGE, (edged("bevel, deep, 0 90", (0, 90, 0), depth=deep, more=slope) + edged("bevel, deep, 20 30", (20, 30, 0), depth=deep, more=slope)
                  + edged("plus, deep, 20 30", (20, 30, 0), "plus", deep, 101600) + edged("clear, deep, 20 30", (20, 30, 0), depth=deep, contour=101600, more={"material": "clear"}))
    wide = (140, 110, 1000, 140)
    yield (1280, 360), [c for w in (12700, 50800) for c in edged(f"ramps, {w}", (50, 0, 0), ramps(), deep // 2, w, box=wide)]


def profiles():
    """Each preset 60 px wide and high over columns of colour, seen from 20 degrees to the side."""
    look = {"picture": "columns"}
    yield from ((LARGE, [c for p in PRESETS[k:k + 4] for c in shape(p, box=(200, 90, 240, 160), fill=blip(**look),
                                                                     three_d=scene(rig="flat", rot=(0, 20, 0)) + solid_format(bevel=(571500, 571500, p), material="flat"))])
                for k in range(0, 12, 4))


def flats():
    clear, thick, slant = {"picture": "clear"}, line(57150), (60, 60, 200, 110)
    amber = solid("FFC000")
    dashed = line(57150, inner='<a:prstDash val="dash"/>')
    ended = line(114300, inner='<a:prstDash val="dash"/><a:tailEnd type="triangle"/>')
    top = scene("isometricTopUp")
    yield (picture("flat, clear, fill behind", clear, behind=amber) + picture("flat, clear, line, fill behind", clear, behind=amber, ln=thick)
           + picture("flat, crop past the picture, fill behind", {"picture": "rings", "crop": 'l="-20000" t="-10000" r="-15000" b="-30000"'}, behind=amber)
           + pair("turned alone, soft edges", three_d=top, effects=SOFT)
           + picture("turned alone, clear, fill behind", clear, three_d=top, behind=amber)
           + picture("turned, lifted, line", three_d=top + solid_format(z=127000), ln=thick) + picture("turned, metal, line", three_d=top + solid_format(material="metal"), ln=thick)
           + picture("turned, contour, line", three_d=top + solid_format(contour=25400, edge="00B050"), ln=thick)
           + pair("turned alone, dashed line", three_d=top, ln=dashed) + picture("bevel, dashed line", three_d=scene() + solid_format(bevel=BEVEL), ln=dashed))
    inside = line(114300, attrs=' algn="in"')
    yield (connector("turned alone, dash, triangle", ended, three_d=top, box=slant) + connector("turned, bevel, dash, triangle", ended, three_d=top + solid_format(bevel=THIN), box=slant)
           + pair("turned alone, inner line", three_d=top, ln=inside) + pair("bevel, inner line", three_d=scene() + solid_format(bevel=BEVEL), ln=inside)
           + connector("turned alone, soft edges", line(190500), three_d=top, effects=SOFT, box=slant)
           + connector("turned, bevel, soft edges", line(190500), three_d=top + solid_format(bevel=THIN), effects=SOFT, box=slant)
           + connector("turned, bevel, reflected", line(190500), three_d=TURNED + solid_format(bevel=THIN, depth=DEPTH), effects=REFLECTED, box=LOW)
           + connector("turned, bevel, double line", line(190500, attrs=' cmpd="dbl"'), three_d=TURNED + solid_format(bevel=THIN, depth=DEPTH), box=slant)
           + shape("turned, bevel, double line around", ln=line(190500, attrs=' cmpd="dbl"'), three_d=TURNED + solid_format(bevel=THIN, depth=DEPTH))
           + connector("turned, bevel, thin and thick", line(190500, attrs=' cmpd="thinThick"'), three_d=TURNED + solid_format(bevel=THIN, depth=DEPTH), box=slant))
    # Shapes whose outline is open, alone or beside the area they fill, and pictures that stay upright.
    look = {"three_d": TURNED + solid_format(bevel=THIN, depth=DEPTH // 2)}
    half = [guide("adj1", 10800000), guide("adj2", 1800000)]
    upright = {"picture": "blocks", "attrs": ' rotWithShape="0"'}
    yield (shape("arc", geom="arc", guides="".join(half), fill="<a:noFill/>", ln=line(114300), **look)
           + shape("arc, filled", geom="arc", guides="".join(half), fill=solid("4472C4"), ln=line(114300), **look)
           + shape("bracket", geom="leftBracket", fill="<a:noFill/>", ln=line(114300), box=(110, 50, 60, 140), **look)
           + shape("bracket, filled", geom="leftBracket", fill=solid("4472C4"), ln=line(114300), box=(110, 50, 60, 140), **look)
           + shape("brackets, filled", geom="bracketPair", fill=solid("4472C4"), ln=line(114300), **look)
           + shape("arc, filled, no line", geom="arc", guides="".join(half), fill=solid("4472C4"), **look)
           + pair("bevel, turned 30, upright picture", upright, three_d=scene() + solid_format(bevel=BEVEL), rot=30)
           + picture("turned, deep, half clear", {"effects": '<a:alphaModFix amt="50000"/>'}, three_d=TURNED + solid_format(bevel=BEVEL, depth=DEPTH))
           + shape("turned, deep, gradient line", fill=solid("4472C4"), ln=line(190500, gradient()), three_d=TURNED + solid_format(bevel=THIN, depth=DEPTH))
           + connector("turned, deep, triangle", line(114300, inner='<a:tailEnd type="triangle"/>'), three_d=TURNED + solid_format(depth=DEPTH, side="4472C4"), box=slant)
           + connector("turned, contour, triangle", line(114300, inner='<a:tailEnd type="triangle"/>'), three_d=TURNED + solid_format(depth=DEPTH, side="4472C4", contour=25400, edge="00B050"), box=slant))


DECKS = {"pictures": pictures, "lines": lines, "contours": contours, "bevels": bevels, "edges": edges, "profiles": profiles, "flats": flats}
__all__ = ["BOX", "DECKS"]
