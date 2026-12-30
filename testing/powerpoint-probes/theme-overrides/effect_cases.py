"""The cases `depth`, `apart` and `lines`: 3-D formats and lines that a shape takes from several places."""

from pptx_deck import (MASTER_C, SOLID, LINES, Deck, background, colours, fonts, formats, placeholder, rectangle,
                       style_refs, words)

BEVEL = '<a:sp3d><a:bevelT w="127000" h="63500"/></a:sp3d>'
SCENE = '<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>'
TURNED = '<a:scene3d><a:camera prst="isometricOffAxis1Right"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>'
SHADOW = ('<a:effectLst><a:outerShdw blurRad="0" dist="100000" dir="2700000" algn="ctr" rotWithShape="0">'
          '<a:srgbClr val="FF00FF"/></a:outerShdw></a:effectLst>')
COLOURED = ('<a:sp3d extrusionH="381000" contourW="50800"><a:extrusionClr><a:schemeClr val="phClr"/></a:extrusionClr>'
            '<a:contourClr><a:schemeClr val="phClr"/></a:contourClr></a:sp3d>')


def grid(i):
    return 300000 + (i % 5) * 1700000, 300000 + (i // 5) * 1300000


def at(i):
    """The `i`th of the places five to a row."""
    return rectangle(*grid(i), 1300000, 900000)


def shape(i, said, more="", refs=""):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{10 + i}" name="{said}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f"<p:spPr>{at(i)}{more}</p:spPr>{refs}{words(said)}")


def held(i, said, more="", refs="", placed=False):
    """The `i`th body placeholder; a `placed` one, on a layout, says where it stands."""
    props = (at(i) if placed else "") + more
    return placeholder(40 + i, said, 100 + i, props) + refs + words(said)


def themed_deck(effect_styles=None, lines=None):
    """A deck whose master theme has the effect styles and lines given, and three plain fills."""
    deck = Deck()
    theme = formats("M", second=SOLID, third=SOLID)
    for plain, given in (("<a:effectStyle><a:effectLst/></a:effectStyle>" * 3, effect_styles), (LINES, lines)):
        if given:
            theme = theme.replace(plain, given)
            assert given in theme
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), theme)
    deck.master("", background(1001, "bg1"))
    return deck


def refs_of(effect, colour="accent1"):
    return style_refs(1, 1, effect, colour=("accent1", "accent2", colour, "tx1"))


def depth(out):
    """The 3-D format of a theme's effect style, beside what a shape states itself."""
    deck = themed_deck(effect_styles=("<a:effectStyle><a:effectLst/></a:effectStyle>"
                                      f"<a:effectStyle>{SHADOW}</a:effectStyle>"
                                      f"<a:effectStyle>{SHADOW}{SCENE}{BEVEL}</a:effectStyle>"))
    own = [
        ("ref 0", "", refs_of(0)), ("ref 2", "", refs_of(2)), ("ref 3", "", refs_of(3)),
        ("own empty effects", "<a:effectLst/>", refs_of(3)), ("own scene", TURNED, refs_of(3)),
        ("own solid", '<a:sp3d><a:bevelT w="254000" h="25400" prst="angle"/></a:sp3d>', refs_of(3)),
        ("own empty solid", "<a:sp3d/>", refs_of(3)),
        ("own scene, no ref", TURNED, refs_of(0)),
        ("own solid, no ref", BEVEL, refs_of(0)),
        ("own depth in empty scene", SCENE + '<a:sp3d extrusionH="254000"/>', refs_of(3)),
        ("no fill, ref 3", "<a:noFill/>", style_refs(0, 0, 3)),
    ]
    picture_shape = ('<p:pic><p:nvPicPr><p:cNvPr id="30" name="picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
                     '<p:blipFill><a:blip r:embed="rId7"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
                     f"<p:spPr>{at(11)}</p:spPr>{refs_of(3)}</p:pic>")
    x, y = grid(12)
    connector = ('<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="31" name="line"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
                 f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="1300000" cy="900000"/></a:xfrm>'
                 '<a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="127000"/></p:spPr>'
                 f"{style_refs(1, 0, 3)}</p:cxnSp>")
    deck.slide(7, "".join(shape(i, *case) for i, case in enumerate(own)) + picture_shape + connector,
               more=[("rId7", "image", "../media/other.png", "")])
    # What a placeholder takes of its layout's.
    above = [("", refs_of(3))] * 5 + [(SCENE + BEVEL, refs_of(0))] * 4
    deck.layout(2, "".join(held(i, "layout", placed=True, more=more, refs=refs)
                           for i, (more, refs) in enumerate(above)))
    extruded = '<a:sp3d extrusionH="254000"/>'
    below = [("nothing", "", ""), ("ref 0", "", refs_of(0)), ("own empty effects", "<a:effectLst/>", ""),
             ("own scene", TURNED, ""), ("own solid", extruded, ""), ("nothing, spPr", "", ""),
             ("ref 0, spPr", "", refs_of(0)), ("own scene, spPr", TURNED, ""), ("own solid, spPr", extruded, "")]
    deck.slide(2, "".join(held(i, *case) for i, case in enumerate(below)))
    deck.save(out, "depth")


def group(ident, scene, down, inner):
    return (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{ident}" name="group {ident}"/><p:cNvGrpSpPr/><p:nvPr/>'
            f'</p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="300000" y="{300000 + down}"/>'
            '<a:ext cx="8100000" cy="2200000"/><a:chOff x="300000" y="300000"/><a:chExt cx="8100000" cy="2200000"/>'
            f"</a:xfrm>{scene}</p:grpSpPr>{inner}</p:grpSp>")


def apart(out):
    """Effect styles that state one half of a 3-D format each, or both with the reference's colour."""
    deck = themed_deck(effect_styles=(f"<a:effectStyle><a:effectLst/>{SCENE}{BEVEL}</a:effectStyle>"
                                      f"<a:effectStyle><a:effectLst/>{TURNED}</a:effectStyle>"
                                      f"<a:effectStyle>{SHADOW}{TURNED}{COLOURED}</a:effectStyle>"))
    own_green = refs_of(3).replace('<a:effectRef idx="3"><a:schemeClr val="accent1"/>',
                                   '<a:effectRef idx="3"><a:srgbClr val="00AA00"/>')
    cases = [("ref 1", "", refs_of(1)), ("ref 2", "", refs_of(2)), ("ref 3, accent1", "", refs_of(3)),
             ("ref 3, own green", "", own_green), ("own solid, ref 2", BEVEL, refs_of(2)),
             ("own depth, ref 1", '<a:sp3d extrusionH="381000"/>', refs_of(1)),
             ("own scene, ref 1", TURNED, refs_of(1)), ("own scene, ref 3", SCENE, refs_of(3)),
             ("ref 3, no line", "<a:ln><a:noFill/></a:ln>", refs_of(3)), ("no fill, ref 1", "<a:noFill/>", refs_of(1))]
    deck.slide(7, "".join(shape(i, *case) for i, case in enumerate(cases)))
    # What a placeholder's own style hides of its layout's: rows of layout placeholders whose styles are 1, 2 and 3.
    rows = [("nothing", "", ""), ("ref 0", "", refs_of(0)), ("ref 1", "", refs_of(1)), ("ref 2", "", refs_of(2)),
            ("ref 3", "", refs_of(3))]
    deck.layout(2, "".join(held(5 * row + i, "layout", placed=True, refs=refs_of(row + 1))
                           for row in range(3) for i in range(5)))
    deck.slide(2, "".join(held(5 * row + i, f"{row + 1}: {said}", more, refs)
                          for row in range(3) for i, (said, more, refs) in enumerate(rows)))
    # The same shapes in a group with a scene of its own, and in one without.
    turned = "".join(shape(i, *case) for i, case in enumerate(cases))
    plain = "".join(shape(20 + i, *case).replace(at(20 + i), at(i)) for i, case in enumerate(cases))
    deck.slide(7, group(90, TURNED, 0, turned) + group(91, "", 3000000, plain))
    deck.save(out, "apart")


def lines(out):
    """A line that states a fill and no width, above and beside style references."""
    wide = "".join(f'<a:ln w="{width}">{SOLID}</a:ln>' for width in (12700, 50800, 101600))
    deck = themed_deck(lines=wide)
    blue = '<a:ln><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln>'
    dash = '<a:ln><a:prstDash val="dash"/></a:ln>'
    wider = '<a:ln w="25400"/>'

    def of_line(idx):
        return style_refs(idx, 1, 0)

    cases = [("ref 0, blue", blue, of_line(0)), ("blue alone", blue, ""), ("nothing", "", ""),
             ("ref 0", "", of_line(0)), ("ref 1, blue", blue, of_line(1)), ("dash alone", dash, ""),
             ("ref 0, dash", dash, of_line(0)), ("none", "<a:ln><a:noFill/></a:ln>", ""),
             ("width alone", wider, ""), ("ref 0, width", wider, of_line(0))]
    deck.layout(2, "".join(held(i, "layout", placed=True, refs=of_line(3)) for i in range(len(cases))))
    dotted = ('<a:ln w="101600" cap="rnd"><a:solidFill><a:srgbClr val="00AA00"/></a:solidFill>'
              '<a:prstDash val="sysDot"/></a:ln>')
    deck.layout(3, "".join(held(i, "layout", more=dotted, placed=True, refs=of_line(1)) for i in range(len(cases))))
    for layout in (2, 3):
        deck.slide(layout, "".join(held(i, *case) for i, case in enumerate(cases)))
    deck.slide(7, "".join(shape(i, *case) for i, case in enumerate(cases)))
    deck.save(out, "lines")
