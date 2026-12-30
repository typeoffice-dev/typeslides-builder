"""The cases `scope`, `held` and `order`: from which theme and which placeholder a style reference is taken."""

import re

from pptx_deck import (LAYOUT_C, MASTER_C, MASTER_MAP, SLIDE_C, SOLID, STRETCH, Deck, background, colours, fonts,
                       formats, placeholder, rectangle, style_refs, words)

SIX = ("CC0000", "00AA00", "0000CC", "FFDD66", "AA00AA", "00AAAA")
TWO_FACES = fonts("M", "Georgia", major="Courier New")
DASH = '<a:prstDash val="dash"/>'


def line(width, more=""):
    return f'<a:ln w="{width}">{SOLID}{more}</a:ln>'


def shadow_style(colour):
    return ('<a:effectStyle><a:effectLst><a:outerShdw blurRad="0" dist="76200" dir="2700000" algn="tl" '
            f'rotWithShape="0"><a:schemeClr val="{colour}"/></a:outerShdw></a:effectLst></a:effectStyle>')


# A format scheme whose three lines and effect styles tell which index was taken.
SHAPED = (f'<a:fmtScheme name="M"><a:fillStyleLst>{SOLID * 3}</a:fillStyleLst><a:lnStyleLst>{line(6350)}'
          f'{line(38100, DASH)}{line(57150)}</a:lnStyleLst>'
          f'<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle>{shadow_style("phClr") * 2}'
          f'</a:effectStyleLst><a:bgFillStyleLst>{SOLID * 3}</a:bgFillStyleLst></a:fmtScheme>')

STYLE_1 = style_refs(2, 1, 2, "major", ("accent1", "accent4", "accent3", "accent5"))
STYLE_2 = style_refs(1, 1, 0, "minor", ("accent6", "accent2", "accent3", "accent1"))
STYLE_NONE = style_refs(0, 0, 0, "minor", ("accent1", "accent1", "accent1", "tx1"))
STYLE_PICTURE = style_refs(3, 2, 2, "minor", ("accent1", "accent4", "accent3", "tx1"))
YELLOW = '<a:solidFill><a:srgbClr val="FFFFBB"/></a:solidFill>'
GREY_LINE = '<a:ln w="25400"><a:solidFill><a:srgbClr val="888888"/></a:solidFill></a:ln>'
RED_SHADOW = ('<a:effectLst><a:outerShdw blurRad="0" dist="152400" dir="5400000" algn="t" rotWithShape="0">'
              '<a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst>')


def styled(ident, name, x, y, idx):
    """A shape of its own whose fill is the theme's `idx`th."""
    refs = style_refs(1, idx, 0)
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{rectangle(x, y, 1100000, 1000000)}</p:spPr>{refs}{words(name, 1000)}')


def held(ident, idx, x=None, y=None):
    """The start of a body placeholder; on a layout `x` and `y` say where it stands."""
    props = "" if x is None else rectangle(x, y, 1100000, 1000000)
    return placeholder(ident, f"held {idx}", idx, props)


def filled_by(idx):
    return style_refs(1, idx, 0, colour=("accent1", "accent4", "accent1", "tx1"))


def held_words():
    return words("held", 1000)


def layout_shapes():
    """Two shapes of the layout's own, and placeholders styled by the theme's second and third fill."""
    return (styled(50, "layout 1", 200000, 1900000, 1) + styled(51, "layout 2", 1500000, 1900000, 2)
            + styled(52, "layout 3", 2800000, 1900000, 3)
            + held(53, 21, 200000, 3200000) + filled_by(2) + held_words()
            + held(54, 22, 1500000, 3200000) + filled_by(3) + held_words())


def own_shapes(said):
    return (styled(2, said, 200000, 600000, 1) + styled(3, "own 2", 1500000, 600000, 2)
            + styled(4, "own 3", 2800000, 600000, 3) + held(5, 21) + held_words() + held(6, 22) + held_words())


def scope_start():
    """A deck whose master theme and master fill with pictures, and the makers of a slide's and a layout's override."""
    deck = Deck()
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), formats("M"), pictured="master")
    deck.master(styled(60, "master 1", 200000, 4500000, 1) + styled(61, "master 2", 1500000, 4500000, 2)
                + styled(62, "master 3", 2800000, 4500000, 3), background(1002))

    def slide_override():
        return deck.over(colours("S", SLIDE_C), fonts("S", "Courier New"), formats("S"), pictured="slide")

    def layout_override():
        return deck.over(colours("L", LAYOUT_C), fonts("L", "Impact"), formats("L"), pictured="layout")

    return deck, slide_override, layout_override


def scope_layouts(deck, third, fifth):
    """Layouts 2 to 5; 3 and 5 take the overrides `third` and `fifth`."""
    deck.layout(2, layout_shapes())
    deck.layout(3, layout_shapes(), over=third)
    deck.layout(4, layout_shapes(), bg=background(1003))
    deck.layout(5, layout_shapes(), bg=background(1003), over=fifth)


def scope(out):
    deck, slide_override, layout_override = scope_start()
    third = layout_override()
    fifth = layout_override()
    scope_layouts(deck, third, fifth)
    deck.slide(3, own_shapes("1 L and S"), over=slide_override())
    deck.slide(3, own_shapes("2 L, S colours"), over=deck.over(colours("S", SLIDE_C)))
    deck.slide(2, own_shapes("3 bg own S"), bg=background(1003), over=slide_override())
    deck.slide(4, own_shapes("4 bg layout, S"), over=slide_override())
    deck.slide(5, own_shapes("5 bg layout L, S"), over=slide_override())
    deck.slide(2, own_shapes("6 S, master map"), over=slide_override(), own_map=MASTER_MAP)
    deck.save(out, "scope")


def shared_scope_deck():
    """Slides with and without overrides, several of them related to one override part; `lost` starts from it."""
    deck, slide_override, layout_override = scope_start()
    full = slide_override()
    only_colours = deck.over(colours("S", SLIDE_C))
    only_formats = deck.over(formats("S"), pictured="slide")
    third = layout_override()
    fifth = layout_override()
    scope_layouts(deck, third, fifth)
    deck.slide(2, own_shapes("1 none"))
    deck.slide(2, own_shapes("2 S full"), over=full)
    deck.slide(2, own_shapes("3 S colours"), over=only_colours)
    deck.slide(2, own_shapes("4 S formats"), over=only_formats)
    deck.slide(3, own_shapes("5 L"))
    deck.slide(3, own_shapes("6 L and S"), over=full)
    deck.slide(2, own_shapes("7 bg own"), bg=background(1003))
    deck.slide(2, own_shapes("8 bg own S"), bg=background(1003), over=full)
    deck.slide(4, own_shapes("9 bg layout"))
    deck.slide(4, own_shapes("10 bg layout, S"), over=full)
    deck.slide(5, own_shapes("11 bg layout L"))
    deck.slide(5, own_shapes("12 bg layout L, S"), over=full)
    deck.slide(2, own_shapes("13 S, master map"), over=full, own_map=MASTER_MAP)
    # The same relationship ID in the layout and in the slide, each with a picture of its own.
    named = rectangle(200000, 3200000, 1100000, 1000000) + STRETCH.format(rid="rId7")
    deck.layout(6, placeholder(53, "held 21", 21, named) + held_words(),
                more=[("rId7", "image", "../media/layout.png", "")])
    deck.slide(6, held(5, 21) + held_words(), more=[("rId7", "image", "../media/other.png", "")])
    return deck


def said(text, list_style=""):
    return words(text, 1200, list_style)


def spot(i, more=""):
    """The `i`th of the places three to a row."""
    return rectangle(300000 + (i % 3) * 2900000, 400000 + (i // 3) * 2000000, 2500000, 1500000) + more


def held_deck():
    deck = Deck()
    deck.theme(colours("M", SIX), TWO_FACES, SHAPED)
    return deck


def held_on_layout(out):
    """What a slide's placeholder takes of the style of the layout's placeholder it pairs with."""
    deck = held_deck()
    deck.master("", background(1001, "bg1"))
    listed = ('<a:lvl1pPr><a:defRPr><a:solidFill><a:srgbClr val="888888"/></a:solidFill>'
              '<a:latin typeface="Impact"/></a:defRPr></a:lvl1pPr>')
    own_fill = '<a:solidFill><a:srgbClr val="FFFFBB"/></a:solidFill><a:ln w="12700"/>'
    above = "on the layout"
    deck.layout(2, (placeholder(50, "styled", 21, spot(0)) + STYLE_1 + said(above)
                    + placeholder(51, "styled filled", 22, spot(1, own_fill)) + STYLE_1 + said(above)
                    + placeholder(52, "styled listed", 23, spot(2)) + STYLE_1 + said(above, listed)
                    + placeholder(53, "plain", 24, spot(3)) + said(above)
                    + placeholder(54, "styled twice", 25, spot(4)) + STYLE_1 + said(above)
                    + placeholder(55, "styled title", None, spot(5), "title") + STYLE_1 + said(above)
                    + placeholder(56, "styled off", 26, spot(6)) + STYLE_1 + said(above)
                    + placeholder(57, "styled filled here", 27, spot(7)) + STYLE_1 + said(above)))
    blue_fill = '<a:solidFill><a:srgbClr val="BBFFFF"/></a:solidFill>'
    deck.slide(2, (placeholder(5, "a", 21) + said("styled above")
                   + placeholder(6, "b", 22) + said("styled, filled above")
                   + placeholder(7, "c", 23) + said("styled, listed above")
                   + placeholder(8, "d", 24) + said("no style")
                   + placeholder(9, "e", 25) + STYLE_2 + said("a style of its own")
                   + placeholder(10, "f", None, "", "title") + said("title styled above")
                   + placeholder(11, "g", 26) + STYLE_NONE + said("a style of nothing")
                   + placeholder(12, "h", 27, blue_fill) + said("filled here", listed)))
    deck.save(out, "held")


def restyle_master(deck, change):
    """Rewrites the master's shapes by `change` and gives it a background of the theme."""
    xml = deck.files["ppt/slideMasters/slideMaster1.xml"].decode()
    xml = re.sub(r"<p:sp>.*?</p:sp>", lambda match: change(match.group(0)), xml, flags=re.S)
    xml = re.sub(r"<p:bg>.*?</p:bg>", background(1001, "bg1"), xml, count=1, flags=re.S)
    deck.files["ppt/slideMasters/slideMaster1.xml"] = xml.encode()


def held_on_master(out):
    """The master's placeholders styled instead: a layout's takes the style, and a slide's through the layout's."""
    deck = held_deck()
    done = []

    def give(shape):
        if re.search(r'<p:ph type="(body|title)"', shape) and "<p:style>" not in shape:
            done.append(1)
            return shape.replace("</p:spPr>", "</p:spPr>" + STYLE_1, 1) if "</p:spPr>" in shape else shape
        return shape

    restyle_master(deck, give)
    assert len(done) == 2
    above = "on the layout"
    deck.layout(2, (placeholder(50, "plain", 21, spot(0)) + said(above)
                    + placeholder(51, "styled here", 22, spot(1)) + STYLE_2 + said(above)
                    + placeholder(52, "title", None, spot(2), "title") + said(above)))
    deck.slide(2, placeholder(5, "a", 21) + said("styled on the master")
               + placeholder(6, "b", 22) + said("styled on both")
               + placeholder(7, "c", None, "", "title") + said("title")
               + placeholder(8, "d", 40, spot(3)) + said("pairs with nothing"))
    deck.save(out, "held-master")


def held_cases(out):
    held_on_layout(out)
    held_on_master(out)


def at(i, more=""):
    """The `i`th of the places four to a row."""
    return rectangle(200000 + (i % 4) * 2200000, 300000 + (i // 4) * 1550000, 1900000, 1150000) + more


def pictured(ident, name, idx, rid, props="", refs=""):
    of = f'<p:ph type="pic" idx="{idx}"/>' if idx is not None else ""
    return (f'<p:pic><p:nvPicPr><p:cNvPr id="{ident}" name="{name}"/><p:cNvPicPr>'
            f'<a:picLocks noGrp="1" noChangeAspect="1"/></p:cNvPicPr><p:nvPr>{of}</p:nvPr></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f"<p:spPr>{props}</p:spPr>{refs}</p:pic>")


def order_on_layout(out):
    """Which of a layout's own properties, its style and a slide's style states what a placeholder shows."""
    deck = held_deck()
    deck.master("", background(1001, "bg1"))
    # The layout's placeholders: name, own properties, style.
    holds = [("filled", YELLOW + GREY_LINE, ""),
             ("styled, filled", YELLOW + '<a:ln w="12700"/>', STYLE_1),
             ("styled, emptied", "<a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst/>", STYLE_1),
             ("shadowed", YELLOW + RED_SHADOW, ""),
             ("styled", "", STYLE_1)]
    # Each case: what the slide says, the layout's placeholder it takes, its own properties, its own style.
    cases = [("filled above, style 2", 0, "", STYLE_2),
             ("styled and filled above, style 2", 1, "", STYLE_2),
             ("styled, emptied above", 2, "", ""),
             ("styled, emptied above, style 2", 2, "", STYLE_2),
             ("shadow above, effect 0", 3, "", STYLE_2),
             ("shadow above, effect 2", 3, "", STYLE_1),
             ("styled above, own width", 4, '<a:ln w="101600"/>', ""),
             ("styled above, no effect", 4, "<a:effectLst/>", ""),
             ("filled above, style of nothing", 0, "", STYLE_NONE),
             ("filled above", 0, "", ""),
             ("styled above, own no line", 4, "<a:ln><a:noFill/></a:ln>", ""),
             ("styled above, shadow of its own", 4, RED_SHADOW, "")]
    above, here = "", ""
    for i, (text, of, props, refs) in enumerate(cases):
        name, hold, hold_refs = holds[of]
        above += placeholder(50 + i, name, 60 + i, at(i, hold)) + hold_refs + said("on the layout")
        here += placeholder(5 + i, f"case {i}", 60 + i, props) + refs + said(text)
    deck.layout(2, above)
    deck.slide(2, here)
    # Pictures in styled picture placeholders, and a picture beside them that states the style itself.
    deck.layout(3, placeholder(50, "pic styled", 71, at(0), "pic") + STYLE_PICTURE + said("on the layout")
                + placeholder(51, "pic filled", 72, at(1, YELLOW + GREY_LINE + RED_SHADOW), "pic")
                + said("on the layout")
                + placeholder(52, "pic styled too", 73, at(2), "pic") + STYLE_PICTURE + said("on the layout")
                + placeholder(53, "pic plain", 74, at(3), "pic") + said("on the layout"))
    deck.slide(3, pictured(5, "a", 71, "rId9") + pictured(6, "b", 72, "rId9")
               + pictured(7, "c", 73, "rId9", refs=STYLE_2) + pictured(8, "d", 74, "rId9")
               + pictured(9, "free", None, "rId9", at(4), STYLE_PICTURE),
               more=(("rId9", "image", "../media/other.png", ""),))
    deck.save(out, "order")


def order_on_master(out):
    """The same between a master's body placeholder and a layout's, seen from a slide."""
    deck = held_deck()
    done = []

    def give(shape):
        if '<p:ph type="body"' in shape and "</p:spPr>" in shape:
            done.append(1)
            return shape.replace("</p:spPr>", "</p:spPr>" + STYLE_1, 1)
        return shape

    restyle_master(deck, give)
    assert len(done) == 1
    above = "on the layout"
    deck.layout(2, placeholder(51, "a", 21, at(1)) + said(above)
                + placeholder(52, "b", 22, at(2, YELLOW)) + said(above)
                + placeholder(53, "c", 23, at(3)) + STYLE_2 + said(above)
                + placeholder(54, "d", 24, at(4), "subTitle") + said(above)
                + placeholder(55, "e", 25, at(5), "pic") + said(above))
    deck.slide(2, placeholder(5, "a", 21) + said("styled on the master")
               + placeholder(6, "b", 22) + said("styled on the master, filled on the layout")
               + placeholder(7, "c", 23) + said("styled on both")
               + placeholder(8, "d", 24, "", "subTitle") + said("subtitle, body styled")
               + placeholder(9, "f", 25, at(6)) + said("own place"))
    deck.save(out, "order-master")


def order_cases(out):
    order_on_layout(out)
    order_on_master(out)
