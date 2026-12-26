"""Writes reflections.pptx, reflected-text.pptx, reflected-effects.pptx, grouped-effects.pptx,
reflections-away.pptx and cases.json into <out-dir>:
what a reflection is turned over about and what its fade is laid over.

One element a slide, black on white, on a 720 x 405 pt slide. The fade of a reflection runs from
`stA` at `stPos` to `endA` at `endPos` of a box; each slide tells one candidate for that box from
the others (the shape's box, what is painted in it, its words, its outline). reflections.pptx has
the boxes; reflected-text.pptx has faces, sizes and lines of words, pictures, lines and groups, and
the reflections runs of text state themselves; reflected-effects.pptx has the element's other
effects, flips, groups and the directions, scales and shears of a run's reflection. cases.json holds for each slide of a deck its name,
the box and the reflection's attributes.

Usage: python3 -I make_deck.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
E = 12700
BOX = (60, 30, 600, 150)
BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
NONE = "<a:noFill/>"
NO_LINE = "<a:ln><a:noFill/></a:ln>"
# Words whose stems cross the whole cap height.
WORDS = "HHHHHH"


def reflection(**stated):
    given = {"stA": 80000, "endA": 0, "endPos": 100000, "dir": 5400000, "sy": -100000, "algn": "bl", "rotWithShape": 0}
    given.update(stated)
    order = ("blurRad", "stA", "stPos", "endA", "endPos", "dist", "dir", "fadeDir", "sx", "sy", "kx", "ky", "algn", "rotWithShape")
    return given, "<a:reflection " + " ".join(f'{k}="{given[k]}"' for k in order if k in given) + "/>"


def off(box, rot=0, flip=""):
    x, y, w, h = (round(v * E) for v in box)
    turn = f' rot="{round(rot * 60000)}"' if rot else ""
    turn += f' flip{flip}="1"' if flip else ""
    return f'<a:xfrm{turn}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'


def run(text, size, effects="", face="Arial", stated=""):
    listed = f"<a:effectLst>{effects}</a:effectLst>" if effects else ""
    return (
        f'<a:r><a:rPr lang="en-US" sz="{size * 100}" b="1"{stated}>{BLACK}{listed}<a:latin typeface="{face}"/>'
        f'<a:ea typeface="{face}"/></a:rPr><a:t>{text}</a:t></a:r>'
    )


def body(lines, size, anchor, run_effects="", face="Arial", algn="l", wrap="square", spacing=""):
    """A text body with no insets, a paragraph for each of `lines`: a text at `size`, or its runs."""
    paragraphs = "".join(
        f'<a:p><a:pPr algn="{algn}">{spacing}</a:pPr>'
        + ("".join(line) if isinstance(line, list) else run(line, size, run_effects, face))
        + "</a:p>"
        for line in lines
    )
    return (
        f'<p:txBody><a:bodyPr wrap="{wrap}" lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"><a:noAutofit/>'
        f"</a:bodyPr><a:lstStyle/>{paragraphs}</p:txBody>"
    )


def rect(preset="rect"):
    return f'<a:prstGeom prst="{preset}"><a:avLst/></a:prstGeom>'


def band(top, bottom):
    """A path across the box from `top` to `bottom`, in hundredths of its height."""
    points = ((0, top), (100, top), (100, bottom), (0, bottom))
    moves = "".join(
        f'<a:{"moveTo" if i == 0 else "lnTo"}><a:pt x="{x}" y="{y}"/></a:{"moveTo" if i == 0 else "lnTo"}>'
        for i, (x, y) in enumerate(points)
    )
    return (
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
        f'<a:pathLst><a:path w="100" h="100">{moves}<a:close/></a:path></a:pathLst></a:custGeom>'
    )


def shape(box=BOX, geometry=None, fill=NONE, line=NO_LINE, effects="", text="", rot=0, ident=2, flip=""):
    listed = f"<a:effectLst>{effects}</a:effectLst>" if effects else ""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="shape {ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f"<p:spPr>{off(box, rot, flip)}{geometry or rect()}{fill}{line}{listed}</p:spPr>{text}</p:sp>"
    )


def group(box, effects, children, scale=1):
    x, y, w, h = (round(v * E) for v in box)
    listed = f"<a:effectLst>{effects}</a:effectLst>" if effects else ""
    return (
        '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="20" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
        f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w // scale}" cy="{h // scale}"/></a:xfrm>'
        f"{listed}</p:grpSpPr>{''.join(children)}</p:grpSp>"
    )


def outline(width):
    return f'<a:ln w="{round(width * E)}">{BLACK}<a:miter lim="800000"/></a:ln>'


def cases():
    out = []

    def case(name, tree, given, box=BOX, **more):
        out.append((name, tree, {"box": box, "reflection": given, **more}))

    def one(name, given=None, box=BOX, more=None, **parts):
        stated, xml = reflection(**(given or {}))
        case(name, shape(box=box, effects=xml, **parts), stated, box, **(more or {}))

    one("filled", fill=BLACK)
    for anchor in ("t", "ctr", "b"):
        one(f"words at {anchor}", text=body([WORDS], 40, anchor))
    one("words in three lines", text=body([WORDS] * 3, 40, "t"))
    one("small words at t", text=body([WORDS], 14, "t"))
    # Words past the box: the copy is moved down, clear of the words themselves.
    low = (60, 20, 600, 60)
    moved = {"dist": 130 * E}
    one("words below the box", moved, low, text=body([WORDS] * 3, 40, "t"))
    one("words above the box", {"dist": 60 * E}, (60, 110, 600, 60), text=body([WORDS] * 3, 40, "b"))
    one("filled, words below the box", moved, low, fill=BLACK, text=body([WORDS] * 3, 40, "t"))
    one("lower half filled", geometry=band(50, 100), fill=BLACK)
    one("upper half filled", geometry=band(0, 50), fill=BLACK)
    one("path past the box", {"dist": 100 * E}, (60, 40, 600, 80), geometry=band(-25, 150), fill=BLACK)
    one("outline of 24 pt", line=outline(24))
    one("filled, outline of 24 pt", fill=BLACK, line=outline(24))
    one("lower half with an outline of 24 pt", geometry=band(50, 100), line=outline(24))
    steps = {"stA": 90000, "stPos": 20000, "endA": 30000, "endPos": 70000}
    one("filled, from 20 to 70", steps, fill=BLACK)
    one("three lines, from 20 to 70", steps, text=body([WORDS] * 3, 40, "t"))
    one("half opaque fill", fill='<a:solidFill><a:srgbClr val="000000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>')
    one("filled, half as high", {"sy": -50000}, fill=BLACK)
    one("three lines, half as high", {"sy": -50000}, text=body([WORDS] * 3, 40, "t"))
    one("filled, blur of 20 pt", {"blurRad": 20 * E}, fill=BLACK)
    one("three lines, blur of 4 pt", {"blurRad": 4 * E}, text=body([WORDS] * 3, 40, "t"))
    for degrees in (0, 180, 45):
        one(f"filled, fade along {degrees}", {"fadeDir": degrees * 60000}, fill=BLACK)
        one(f"words, fade along {degrees}", {"fadeDir": degrees * 60000}, text=body(["HHHHHHHHHHHHH"], 60, "ctr"))
    tall = (240, 20, 240, 120)
    for kept in (0, 1):
        for name, parts in (("filled", {"fill": BLACK}), ("words", {"text": body(["HHHHH"], 40, "t")})):
            one(f"{name}, turned by 20, rotWithShape {kept}", {"rotWithShape": kept, "dist": 40 * E}, tall, rot=20, **parts)
    stated, xml = reflection()
    child = shape(box=(60, 60, 300, 60), fill=BLACK, ident=3)
    case("a group, a child in its middle", group(BOX, xml, [child]), stated)
    words = shape(box=BOX, text=body([WORDS], 40, "t"), ident=3)
    case("a group of words", group(BOX, xml, [words]), stated)
    # The reflection a run states itself.
    for name, lines, size in (("run", [WORDS], 60), ("runs in two lines", [WORDS] * 2, 60), ("small run", [WORDS], 20)):
        given, own = reflection()
        case(f"{name} of its own", shape(text=body(lines, size, "t", own)), given, size=size)
    given, own = reflection(stA=60000, endPos=50000, dist=10 * E)
    case("run of its own, to 50, 10 pt away", shape(text=body([WORDS], 60, "t", own)), given, size=60)
    given, own = reflection()
    tint = '<a:solidFill><a:srgbClr val="FFE0A0"/></a:solidFill>'
    case("run of its own in a filled shape", shape(fill=tint, text=body([WORDS], 60, "t", own)), given, size=60)
    return out


def picture(effects, line=""):
    x, y, w, h = (round(v * E) for v in BOX)
    return (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>'
        '<a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>{rect()}{line}'
        f"<a:effectLst>{effects}</a:effectLst></p:spPr></p:pic>"
    )


def connector(effects, width):
    x, y, w, h = (round(v * E) for v in BOX)
    return (
        '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="2" name="line"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>{rect("line")}{outline(width)}'
        f"<a:effectLst>{effects}</a:effectLst></p:spPr></p:cxnSp>"
    )


def text_cases():
    out = []

    def one(name, given=None, box=BOX, effects="", **parts):
        stated, xml = reflection(**(given or {}))
        out.append((name, shape(box=box, effects=effects + xml, **parts), {"box": box, "reflection": stated}))

    def tree(name, made, given=None, box=BOX):
        stated, xml = reflection(**(given or {}))
        out.append((name, made(xml), {"box": box, "reflection": stated}))

    low = (60, 30, 600, 100)
    for face, words in (("Calibri", WORDS), ("Times New Roman", WORDS), ("Malgun Gothic", "\ud55c\uae00\ud55c\uae00")):
        for anchor in ("t", "b"):
            one(f"{face} at {anchor}", box=low, text=body([words], 40, anchor, face=face))
    one("letters under the line", box=low, text=body(["gypqjg"], 40, "b"))
    one("large and small in a line", box=low, text=body([[run("HH", 40), run("HH", 20)]], 40, "b"))
    one("a large line over a small one", box=low, text=body([[run("HH", 40)], [run("HH", 20)]], 40, "b"))
    one("a small line over a large one", box=low, text=body([[run("HH", 20)], [run("HH", 40)]], 40, "t"))
    narrow = (300, 30, 120, 100)
    for algn in ("l", "ctr", "r"):
        one(f"wider than its box, {algn}", box=narrow, text=body([WORDS], 40, "t", algn=algn, wrap="none"))
    double = '<a:lnSpc><a:spcPct val="200000"/></a:lnSpc>'
    one("lines of twice the height", box=low, text=body(["HHH", "HHH"], 30, "b", spacing=double))
    one("words and an empty line", box=low, text=body(["HHH", []], 40, "t"))
    one("words in a path not painted", box=low, geometry=band(50, 100), text=body(["HHH"], 20, "ctr"))
    one("words and an outline of 1 pt", box=low, line=outline(1), text=body(["HHH"], 40, "ctr"))
    one("words in a turned box", {"dist": 40 * E}, (240, 40, 240, 80), rot=90, text=body(["HHH"], 40, "t"))
    for algn in ("tl", "t", "ctr", "br"):
        one(f"lower half filled, algn {algn}", {"algn": algn, "sy": -50000}, low, geometry=band(50, 100), fill=BLACK)
    tree("a picture", picture)
    tree("a picture with an outline of 24 pt", lambda xml: picture(xml, outline(24)))
    tree("a line of 12 pt", lambda xml: connector(xml, 12))
    outlined = shape(box=(60, 60, 200, 60), fill=BLACK, line=outline(24), ident=3)
    plain = shape(box=(300, 40, 200, 40), fill=BLACK, ident=4)
    tree("a group of an outlined child and another", lambda xml: group(BOX, xml, [outlined, plain]))
    glow = '<a:glow rad="254000"><a:srgbClr val="000000"/></a:glow>'
    shadow = '<a:outerShdw dist="254000" dir="0" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"/></a:outerShdw>'
    one("filled, with a glow", box=low, fill=BLACK, effects=glow)
    one("filled, with a shadow", box=low, fill=BLACK, effects=shadow)
    # A scaled shadow, turned about a point of its shape's box as a reflection is.
    scaled = '<a:outerShdw sx="100000" sy="-100000" algn="bl" rotWithShape="0"><a:srgbClr val="808080"/></a:outerShdw>'
    for name, parts in (
        ("lower half filled", {"geometry": band(50, 100), "fill": BLACK}),
        ("upper half filled", {"geometry": band(0, 50), "fill": BLACK}),
        ("filled, outline of 24 pt", {"fill": BLACK, "line": outline(24)}),
        ("words at b", {"text": body([WORDS], 40, "b")}),
    ):
        out.append((f"a shadow turned over, {name}", shape(box=low, effects=scaled, **parts), {"box": low, "reflection": {}}))

    def own(name, runs, size, anchor="t"):
        lines = runs if isinstance(runs[0], list) else [runs]
        out.append((name, shape(text=body(lines, size, anchor)), {"box": BOX, "reflection": {}, "size": size}))

    for away in (0.5, 4, 8, 20):
        own(f"a run, {away:g} pt away", [run(WORDS, 60, reflection(dist=round(away * E))[1])], 60)
    for size in (20, 40):
        own(f"a run of {size} pt, 8 pt away", [run(WORDS, size, reflection(dist=8 * E)[1])], size)
    for away in (0, 8):
        effect = reflection(dist=away * E)[1]
        own(f"Calibri, {away} pt away", [run(WORDS, 60, effect, "Calibri")], 60)
        own(f"Malgun Gothic, {away} pt away", [run("\ud55c\uae00\ud55c\uae00", 60, effect, "Malgun Gothic")], 60)
        own(f"letters under the line, {away} pt away", [run("Hgypqj", 60, effect)], 60)
        own(f"two sizes in a line, {away} pt away", [run("HHH", 60, effect), run("HHH", 30, effect)], 60)
    effect = reflection()[1]
    own("one run of three", [run("HH", 60), run("HH", 60, effect), run("HH", 60)], 60)
    own("a run half as high", [run(WORDS, 60, reflection(sy=-50000)[1])], 60)
    own("a run half as high, 8 pt away", [run(WORDS, 60, reflection(sy=-50000, dist=8 * E)[1])], 60)
    own("a run to 50", [run(WORDS, 60, reflection(endPos=50000)[1])], 60)
    own("a run, blur of 5 pt", [run(WORDS, 60, reflection(blurRad=5 * E)[1])], 60)
    own("a run, algn ctr", [run(WORDS, 60, reflection(algn="ctr", dist=20 * E)[1])], 60)
    own("a run of two lines", [run(WORDS * 3, 60, effect)], 60)
    return out


def effect_cases():
    out = []
    low = (60, 40, 600, 80)
    glow = '<a:glow rad="{}"><a:srgbClr val="000000"/></a:glow>'

    def cast(dist, dir, blur=0, more=""):
        return (
            f'<a:outerShdw blurRad="{blur * E}" dist="{dist * E}" dir="{dir * 60000}" {more} rotWithShape="0">'
            '<a:srgbClr val="000000"/></a:outerShdw>'
        )

    def add(name, tree, box=low, **more):
        out.append((name, tree, {"box": box, "reflection": {}, **more}))

    def one(name, given=None, effects="", after="", box=low, **parts):
        xml = reflection(**(given or {}))[1]
        add(name, shape(box=box, effects=effects + xml + after, **parts), box)

    # The element's other effects.
    one("filled, shadow 20 pt down", effects=cast(20, 90), fill=BLACK)
    one("filled, shadow 20 pt down, blur of 20 pt", effects=cast(20, 90, 20), fill=BLACK)
    one("filled, shadow 20 pt up", effects=cast(20, 270), fill=BLACK)
    one("filled, glow of 10 pt, shadow 20 pt down", effects=glow.format(10 * E) + cast(20, 90), fill=BLACK)
    one("filled, soft edge of 10 pt", after=f'<a:softEdge rad="{10 * E}"/>', fill=BLACK)
    one("words, glow of 10 pt", effects=glow.format(10 * E), text=body([WORDS], 40, "ctr"))
    one("words, shadow 20 pt down", effects=cast(20, 90), text=body([WORDS], 40, "ctr"))
    turned_over = shape(box=low, effects=cast(20, 90, 0, 'sy="-100000" algn="bl"'), text=body([WORDS], 40, "b"))
    add("a shadow of words turned over, 20 pt down", turned_over)
    # Flips: does what turns with the shape flip with it?
    for name, turns, parts in (
        ("upper half filled", 0, {"geometry": band(0, 50), "fill": BLACK}),
        ("upper half filled", 1, {"geometry": band(0, 50), "fill": BLACK}),
        ("words at t", 0, {"text": body([WORDS], 40, "t")}),
        ("words at t", 1, {"text": body([WORDS], 40, "t")}),
    ):
        one(f"flipped down, {name}, rotWithShape {turns}", {"rotWithShape": turns}, flip="V", box=(60, 140, 600, 80), **parts)
    for turns in (0, 1):
        shadow = cast(40, 0).replace('rotWithShape="0"', f'rotWithShape="{turns}"').replace("000000", "808080")
        add(f"flipped across, shadow 40 pt right, rotWithShape {turns}", shape(box=(200, 40, 200, 80), fill=BLACK, effects=shadow, flip="H"))
    # Groups.
    given = reflection()[1]
    small = {"box": (100, 60, 200, 40), "fill": BLACK, "ident": 3}
    add("group, a child with its own shadow", group(low, given, [shape(effects=cast(20, 90), **small)]))
    add("group, a child with its own reflection", group(low, given, [shape(effects=reflection(dist=60 * E)[1], **small)]))
    add("group, a larger child not painted", group(low, given, [shape(box=(80, 50, 400, 100), ident=4), shape(**small)]))
    add("group of words", group(low, given, [shape(box=(100, 50, 400, 60), text=body([WORDS], 40, "b"), ident=4)]))
    add("group at twice the size, outline of 12 pt", group((60, 40, 400, 120), given, [shape(box=(80, 50, 100, 30), fill=BLACK, line=outline(12), ident=3)], 2))
    add("group in a group, the outer reflected", group(low, given, [group(low, "", [shape(**small)])]))
    add("group in a group, both reflected", group(low, given, [group(low, reflection(dist=60 * E)[1], [shape(**small)])]))
    add("group, a shadow turned over", group(low, cast(0, 90, 0, 'sy="-100000" algn="bl"').replace("000000", "808080"), [shape(**small), shape(box=(400, 50, 100, 30), fill=BLACK, ident=4)]))
    add("group, 60 pt away", group(low, reflection(dist=60 * E)[1], [shape(**small)]))

    # A run's own.
    def own(name, runs, size=60, anchor="t", **parts):
        lines = runs if isinstance(runs[0], list) else [runs]
        text = body(lines, size, anchor, algn=parts.pop("algn", "l"), spacing=parts.pop("spacing", ""))
        for old, new in parts.pop("written", ()):
            text = text.replace(old, new)
        add(name, shape(box=BOX, text=text, **parts), BOX, size=size)

    def reflected(text=WORDS, size=60, more="", stated="", **given):
        return run(text, size, more + reflection(**given)[1], stated=stated)

    for dir in (0, 45, 180, 270):
        own(f"a run, 8 pt away along {dir}", [reflected(dist=8 * E, dir=dir * 60000)])
    for algn in ("bl", "b", "br", "tl", "ctr"):
        own(f"a run half as wide, algn {algn}", [reflected(sx=50000, algn=algn)])
    own("a run half as high, algn tl", [reflected(sy=-50000, algn="tl")])
    own("a run leaning by 20 degrees", [reflected(kx=20 * 60000)])
    own("a run, fade along 0", [reflected(fadeDir=0)])
    own("a run, from 20 to 70", [reflected(stPos=20000, endPos=70000, stA=90000, endA=30000)])
    own("a run with a glow of 10 pt", [reflected(more=glow.format(10 * E))])
    own("a run with a shadow 10 pt down", [reflected(more=cast(10, 90))])
    own("a run underlined", [reflected(stated=' u="sng"')])
    own("a run raised", [run("HH", 60), reflected("HH", stated=' baseline="30000"')])
    own("a run centred", [reflected()], algn="ctr")
    own("runs at twice the height", [[reflected("HHH", 40)], [reflected("HHH", 40)]], 40, spacing='<a:lnSpc><a:spcPct val="200000"/></a:lnSpc>')
    own("a small run before a large one", [reflected("HHH", 30), run("HHH", 60)])
    own("a small run before a large one, 8 pt away", [reflected("HHH", 30, dist=8 * E), run("HHH", 60)])
    own("a run in a body turned by 90", [reflected("HH", 40)], 40, written=[('wrap="square"', 'vert="vert" wrap="square"')])
    for turns in (0, 1):
        own(f"a run in a shape turned by 20, rotWithShape {turns}", [reflected(size=40, rotWithShape=turns)], 40, rot=20)
    own("a run in a reflected shape", [reflected(size=40)], 40, effects=reflection()[1])
    return out


def group_cases():
    """Effects of a group whose children touch or lie over one another, and scaled shadows of words."""
    out = []
    whole = (60, 40, 600, 200)

    def add(name, tree):
        out.append((name, tree, {"box": whole, "reflection": {}}))

    def fill(colour):
        return f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>'

    def shadow(colour, dist, dir, more="", turns=0):
        return (
            f'<a:outerShdw blurRad="0" dist="{dist * E}" dir="{dir * 60000}" {more} rotWithShape="{turns}">'
            f'<a:srgbClr val="{colour}"/></a:outerShdw>'
        )

    def glow(colour, radius):
        return f'<a:glow rad="{radius * E}"><a:srgbClr val="{colour}"/></a:glow>'

    def two(effects, gap=0, first="", second=""):
        """A red child and a blue one drawn after it, `gap` points to its right."""
        return group(whole, effects, [
            shape(box=(100, 80, 200, 80), fill=fill("FF0000"), effects=first, ident=3),
            shape(box=(300 + gap, 80, 200, 80), fill=fill("0000FF"), effects=second, ident=4),
        ])

    add("a shadow 40 pt to the left", two(shadow("808080", 40, 180)))
    add("a shadow 40 pt to the right", two(shadow("808080", 40, 0)))
    add("a glow of 20 pt, 10 pt apart", two(glow("00C000", 20), 10))
    add("a soft edge of 20 pt", two(f'<a:softEdge rad="{20 * E}"/>'))
    add("an inner shadow 20 pt", two(f'<a:innerShdw blurRad="0" dist="{20 * E}" dir="0"><a:srgbClr val="808080"/></a:innerShdw>'))
    add("a shadow, a child with a glow", two(shadow("808080", 60, 90), 60, glow("00C000", 20)))
    add("a shadow, a child with a shadow", two(shadow("808080", 60, 90), 60, shadow("00C000", 30, 90)))
    inner = two(shadow("00C000", 30, 90))
    add("a group in a group, both with a shadow", group(whole, shadow("808080", 60, 90), [inner]))
    for turns in (0, 1):
        turned = two(shadow("808080", 60, 90, turns=turns)).replace("<a:xfrm>", '<a:xfrm rot="1800000">', 1)
        add(f"turned by 30, a shadow, rotWithShape {turns}", turned)
        turned = two(reflection(rotWithShape=turns)[1]).replace("<a:xfrm>", '<a:xfrm rot="1800000">', 1)
        add(f"turned by 30, a reflection, rotWithShape {turns}", turned)
    oval = shape(box=(200, 100, 200, 40), geometry=rect("ellipse"), fill=BLACK, rot=45, ident=3)
    add("an ellipse turned by 45, a reflection", group(whole, reflection()[1], [oval]))
    add("a shadow and a glow", two(glow("00C000", 20) + shadow("808080", 60, 90), 60))
    add("a child half transparent, a shadow", two(shadow("808080", 20, 90)).replace('<a:srgbClr val="0000FF"/>', '<a:srgbClr val="0000FF"><a:alpha val="50000"/></a:srgbClr>'))
    # Which of two effects lies over the other: a red shape on its grey shadow and its reflection.
    for name, more in (("moved", ""), ("half as wide", 'sx="50000" algn="b"')):
        effects = shadow("808080", 40, 90, more) + reflection()[1]
        add(f"a shadow {name} and a reflection", shape(box=(100, 80, 200, 80), fill=fill("FF0000"), effects=effects))
    # Words of a shape without a fill whose shadow is scaled or leans.
    words = body([WORDS], 40, "b")
    for name, more in (
        ("half as high", 'sy="50000" algn="bl"'),
        ("half as wide again", 'sx="150000" algn="bl"'),
        ("leaning by 20 degrees", 'kx="1200000" algn="bl"'),
        ("turned over", 'sy="-100000" algn="bl"'),
    ):
        cast = shadow("808080", 60, 90, more)
        add(f"words, a shadow {name}", shape(box=(60, 40, 600, 80), effects=cast, text=words))
        add(f"words in an outline, a shadow {name}", shape(box=(60, 40, 600, 80), line=outline(2), effects=cast, text=words))
    add("filled, words, a shadow half as high", shape(box=(60, 40, 600, 80), fill=fill("FF0000"), effects=shadow("808080", 60, 90, 'sy="50000" algn="bl"'), text=words))
    # A run's reflection fading across the slide, and one of a highlighted run.
    def own(name, text, size, highlight="", **given):
        made = body([[run(text, size, reflection(**given)[1])]], size, "t")
        if highlight:
            made = made.replace('<a:latin', f'<a:highlight><a:srgbClr val="{highlight}"/></a:highlight><a:latin', 1)
        add(name, shape(box=(60, 40, 600, 200), text=made))

    for text, size, along in (("HHH", 60, 0), (WORDS, 40, 0), (WORDS, 60, 45), (WORDS, 60, 180), (WORDS, 60, 270)):
        own(f"a run of {len(text)} letters of {size} pt, fade along {along}", text, size, fadeDir=along * 60000)
    own("a run highlighted", WORDS, 60, "FFC000")
    return out


def away_cases():
    """Reflections at a distance, in every direction, and what a run's effects do to its lines and highlight."""
    out = []
    box = (260, 150, 200, 60)

    def one(name, effects="", after="", rot=0, line=NO_LINE, fill=BLACK, text="", **given):
        stated, xml = reflection(**{"dist": 80 * E, **given})
        out.append((name, shape(box=box, fill=fill, line=line, effects=effects + xml + after, text=text, rot=rot), {"box": box, "reflection": stated}))

    one("40 pt down", dist=40 * E)
    one("80 pt down")
    for along in (0, 45, 180, 270):
        one(f"80 pt along {along}", dir=along * 60000)
    one("40 pt along 270", dist=40 * E, dir=270 * 60000)
    for along in (90, 0, 180):
        one(f"80 pt along {along}, fade along 0", dir=along * 60000, fadeDir=0)
    one("80 pt down, fade along 270", fadeDir=270 * 60000)
    one("80 pt down, half as high", sy=-50000)
    one("80 pt down, half as high, algn tl", sy=-50000, algn="tl")
    one("80 pt down, not turned over", sy=100000)
    one("80 pt along 0, not turned over, fade along 0", sy=100000, dir=0, fadeDir=0)
    one("80 pt down, half as wide", sx=50000, algn="b")
    one("80 pt down, from 20 to 70", stA=90000, stPos=20000, endA=30000, endPos=70000)
    for turns in (0, 1):
        one(f"80 pt down, turned by 20, rotWithShape {turns}", rot=20, rotWithShape=turns)
    one("80 pt down, blur of 10 pt", blurRad=10 * E)
    one("80 pt down, words", fill=NONE, text=body([WORDS[:3]], 40, "ctr"))
    one("80 pt down, outline of 24 pt", line=outline(24))
    one("80 pt down, glow of 10 pt", effects=f'<a:glow rad="{10 * E}"><a:srgbClr val="000000"/></a:glow>')
    for algn in ("tl", "ctr"):
        one(f"80 pt down, algn {algn}", algn=algn)

    def own(name, effects="", stated="", highlight=""):
        made = body([[run(WORDS, 60, effects, stated=stated)]], 60, "t")
        if highlight:
            made = made.replace("<a:latin", f'<a:highlight><a:srgbClr val="{highlight}"/></a:highlight><a:latin', 1)
        out.append((name, shape(box=BOX, text=made), {"box": BOX, "reflection": {}, "size": 60}))

    cast = f'<a:outerShdw blurRad="0" dist="{10 * E}" dir="5400000" rotWithShape="0"><a:srgbClr val="FF0000"/></a:outerShdw>'
    glow = f'<a:glow rad="{10 * E}"><a:srgbClr val="00C000"/></a:glow>'
    for name, effects in (("", ""), (", a shadow", cast), (", a glow", glow), (", a reflection 8 pt away", reflection(dist=8 * E)[1])):
        own(f"a run underlined{name}", effects, ' u="sng"')
        own(f"a run highlighted{name}", effects, highlight="FFC000")
    own("a run struck through, a reflection", reflection()[1], ' strike="sngStrike"')
    return out


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    layout = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    plain = relationships(layout)
    pictured = relationships(layout, ("rId2", IMAGE_REL, "../media/black.png"))
    black = {"black.png": png(8, 2, lambda x, y: (0, 0, 0))}
    decks = {"reflections": cases(), "reflected-text": text_cases(), "reflected-effects": effect_cases(), "grouped-effects": group_cases(), "reflections-away": away_cases()}
    for deck, made in decks.items():
        slides = [
            Slide(slide_xml(tree), pictured, black) if "r:embed" in tree else Slide(slide_xml(tree), plain)
            for _, tree, _ in made
        ]
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{deck}.pptx"), slides)
        print(deck, len(made), "slides")
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(
            {
                deck: [{"slide": i + 1, "name": name, **facts} for i, (name, _, facts) in enumerate(made)]
                for deck, made in decks.items()
            },
            f,
            indent=1,
        )


if __name__ == "__main__":
    main()
