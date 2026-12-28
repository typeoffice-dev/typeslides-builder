"""Writes the decks whose layouts, or whose master, animate a body placeholder paragraph by paragraph
(README.md): one layout per way of stating it, each with a slide of three paragraphs of the first level
and a slide of six paragraphs of three levels, against the five template paragraphs of the layout.

A paragraph is one line of 40 pt, so the mean colour of its band says when it appears. Nothing is
recorded: the movie shares the time a slide has left evenly among its click steps, so the times also
tell how many steps the slide has.

Usage: python3 -I make_deck.py <out.pptx> (layouts|builds|master)
`layouts` holds the ways a layout states its effects on a text, `builds` the other values of its build
(`p:bldP`), node types and placeholders, `master` a master that animates the text of every layout.
Beside the deck a JSON file names the slides, their backgrounds and the bands (../time-dials/read.py).
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, "..", "time-dials"), os.path.join(HERE, "..")]

from dials import BASE, NS, Tree, background, solid  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

LAYOUT_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"
MASTER_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster"
BODY = (60, 30, 700, 360)
TITLE = (60, 440, 700, 60)
LINE_PT = 40
# The placeholders' shape ids in the layouts and the master, and in the slides.
BODY_ID, TITLE_ID, SLIDE_BODY, SLIDE_TITLE = 2, 3, 12, 13
# The levels of each slide's paragraphs.
FLAT, NESTED = [0, 0, 0], [0, 1, 1, 0, 2, 0]
SLIDE_MS = 6000
CLICK, WITH, AFTER = "clickEffect", "withEffect", "afterEffect"
ALL, FIRST, SECOND = [CLICK] * 5, [CLICK] + [WITH] * 4, [CLICK] * 2 + [WITH] * 3
# How long the effects of the kind `fade` last.
FADE_MS = 500


def target(spid, paragraph=None):
    text = "" if paragraph is None else f'<p:txEl><p:pRg st="{paragraph}" end="{paragraph}"/></p:txEl>'
    return f'<p:tgtEl><p:spTgt spid="{spid}">{text}</p:spTgt></p:tgtEl>' if text else f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'


def appear(node, where):
    """「나타내기」 as a behaviour: the visibility set at once."""
    return (
        f'<p:set><p:cBhvr><p:cTn{node} dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{where}'
        "<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>"
        '<p:to><p:strVal val="visible"/></p:to></p:set>'
    )


def coloured(node, where):
    """「글꼴 색」 as a behaviour: the text turned black at once."""
    return (
        f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn{node} dur="1" fill="hold"/>{where}'
        "<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst></p:cBhvr>"
        '<p:to><a:srgbClr val="000000"/></p:to></p:animClr>'
    )


def faded(node, where, transition="in"):
    """「밝기 변화」 as a behaviour: the text faded in, or out, over FADE_MS."""
    return (
        f'<p:animEffect transition="{transition}" filter="fade"><p:cBhvr><p:cTn{node} dur="{FADE_MS}"/>{where}</p:cBhvr></p:animEffect>'
    )


def fade_in(node, where):
    return appear("", where) + faded(node, where)


def fade_out(node, where):
    hidden = appear("", where).replace('delay="0"', f'delay="{FADE_MS - 1}"').replace('"visible"', '"hidden"')
    return faded(node, where, "out") + hidden


KINDS = {
    "appear": (1, "entr", appear), "colour": (3, "emph", coloured), "fade": (10, "entr", fade_in), "leave": (10, "exit", fade_out),
}


def effects(tree, spid, nodes, kind="appear", paragraphs=True):
    """The click steps of the effects on the shape `spid`: one per paragraph, each of its node type in
    `nodes`, or one on the whole shape. An after effect starts a group of its own in its step."""
    number, preset, behaviour = KINDS[kind]
    lasts = FADE_MS if kind in ("fade", "leave") else 0
    # Each step's groups, a group its effects.
    steps = []
    for i, node_type in enumerate(nodes):
        where = target(spid, i if paragraphs else None)
        effect = tree.container(
            behaviour(f' id="{tree.id()}"', where),
            attrs=f' presetID="{number}" presetClass="{preset}" presetSubtype="0"',
            fill="hold",
        ).replace(' fill="hold">', f' fill="hold" grpId="0" nodeType="{node_type}">', 1)
        if node_type == CLICK or not steps:
            steps.append([[]])
        elif node_type == AFTER:
            steps[-1].append([])
        steps[-1][-1].append(effect)
    return [
        tree.container(
            "".join(tree.container("".join(group), begin=str(lasts * i)) for i, group in enumerate(step)), begin="indefinite",
        ) for step in steps
    ]


def templates(spid, nodes, kind="appear", delays=None):
    """The `p:tmplLst` of the levels `nodes` names a node type for."""
    number, preset, behaviour = KINDS[kind]
    out = ""
    for i, node_type in enumerate(nodes):
        delay = delays[i] if delays else 0
        out += (
            f'<p:tmpl lvl="{i + 1}"><p:tnLst><p:par><p:cTn presetID="{number}" presetClass="{preset}" presetSubtype="0" '
            f'fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst>'
            f"{behaviour('', target(spid))}</p:childTnLst></p:cTn></p:par></p:tnLst></p:tmpl>"
        )
    return f"<p:tmplLst>{out}</p:tmplLst>"


def timing(tree, steps, builds):
    return tree.timing(tree.main(steps), builds=f"<p:bldLst>{builds}</p:bldLst>" if builds else "", clocked=False)


def built(inner="", build="p", attrs="", spid=BODY_ID):
    """The build of the text of `spid`, of the attributes `attrs` beside its kind and its templates
    `inner`."""
    head = f'<p:bldP spid="{spid}" grpId="0" build="{build}"{attrs}'
    return f"{head}>{inner}</p:bldP>" if inner else f"{head}/>"


def by_paragraph(nodes, listed=None, kind="appear", delays=None, build="p", attrs=""):
    """The body animated paragraph by paragraph, its levels' templates `listed` (the same node types
    unless given, none for an empty list), its build of the kind `build` (none for an empty one)."""
    tree = Tree()
    listed = nodes if listed is None else listed
    inner = templates(BODY_ID, listed, kind, delays) if listed else ""
    return timing(tree, effects(tree, BODY_ID, nodes, kind), built(inner, build, attrs) if build else "")


def whole():
    tree = Tree()
    return timing(tree, effects(tree, BODY_ID, [CLICK], paragraphs=False), f'<p:bldP spid="{BODY_ID}" grpId="0"/>')


def with_title():
    tree = Tree()
    steps = effects(tree, TITLE_ID, [CLICK], paragraphs=False) + effects(tree, BODY_ID, FIRST)
    return timing(tree, steps, f'<p:bldP spid="{TITLE_ID}" grpId="0"/>' + built(templates(BODY_ID, FIRST)))


def before_title(node_type):
    """The body by its first level, then the title, on a click of its own or with or after the last
    paragraph."""
    tree = Tree()
    steps = effects(tree, BODY_ID, FIRST, "fade")
    title = effects(tree, TITLE_ID, [node_type], "fade", paragraphs=False)[0]
    if node_type == CLICK:
        steps.append(title)
    else:
        group = title.split("<p:childTnLst>", 1)[1].rsplit("</p:childTnLst>", 1)[0]
        if node_type == AFTER:
            group = group.replace('<p:cond delay="0"/>', f'<p:cond delay="{FADE_MS}"/>', 1)
        head, tail = steps[-1].rsplit("</p:childTnLst>", 1)
        steps[-1] = f"{head}{group}</p:childTnLst>{tail}"
    listed = built(templates(BODY_ID, FIRST, "fade")) + f'<p:bldP spid="{TITLE_ID}" grpId="0"/>'
    return timing(tree, steps, listed)


# The layouts by name, in the order of their slides.
LAYOUTS = {
    "first-level": by_paragraph(FIRST),
    "second-level": by_paragraph(SECOND),
    "all-levels": by_paragraph(ALL),
    "whole": whole(),
    "no-templates": by_paragraph(ALL, []),
    "no-build": by_paragraph(ALL, [], build=""),
    "templates-differ": by_paragraph(ALL, [CLICK, WITH, WITH, WITH, WITH], delays=(0, 300, 600, 900, 1200)),
    "colour": by_paragraph(ALL, kind="colour"),
    "with-title": with_title(),
    "two-paragraphs": by_paragraph([CLICK, CLICK]),
    "none": "",
}
BUILDS = {
    "second-by-level": by_paragraph(ALL, [], attrs=' bldLvl="2"'),
    "fifth-by-level": by_paragraph(ALL, [], attrs=' bldLvl="5"'),
    "level-beside-templates": by_paragraph(FIRST, attrs=' bldLvl="3"'),
    "reversed": by_paragraph(FIRST, attrs=' rev="1"'),
    "reversed-all": by_paragraph(ALL, attrs=' rev="1"'),
    "reversed-by-level": by_paragraph(ALL, [], attrs=' rev="1"'),
    "at-once": by_paragraph(FIRST, [], build="allAtOnce"),
    "at-once-templates": by_paragraph(ALL, build="allAtOnce"),
    "whole-build": by_paragraph(ALL, build="whole"),
    "custom": by_paragraph(ALL, [], build="cust"),
    "custom-templates": by_paragraph(FIRST, build="cust"),
    "after": by_paragraph([CLICK] + [AFTER] * 4, kind="fade"),
    "after-only": by_paragraph([AFTER] * 5, kind="fade"),
    "with-only": by_paragraph([WITH] * 5, kind="fade", delays=(200, 400, 600, 800, 1000)),
    "leave": by_paragraph(FIRST, kind="leave"),
    "timed": by_paragraph(FIRST, attrs=' advAuto="800"'),
    "title-click": before_title(CLICK),
    "title-with": before_title(WITH),
    "title-after": before_title(AFTER),
}


def paragraphs(levels, text="MMMMMMMM"):
    """A paragraph of each level, an empty one for `None`."""
    return "".join(
        '<a:p><a:endParaRPr lang="en-US"/></a:p>' if level is None
        else f'<a:p><a:pPr lvl="{level}"/><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>' for level in levels
    )


def title_text(text):
    return f'<a:p><a:pPr algn="l"/><a:r><a:rPr lang="en-US" sz="2800" b="1">{solid("FFFFFF")}</a:rPr><a:t>{text}</a:t></a:r></a:p>'


def placeholder(spid, name, kind, box, body, style=""):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr>'
        f"<p:ph {kind}/></p:nvPr></p:nvSpPr><p:spPr>{xfrm(*box) if box else ''}</p:spPr>"
        f'<p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>{style}{body}</p:txBody></p:sp>'
    )


def level_style():
    """Every level the same: 28 pt white letters on lines of LINE_PT, no bullet, no indent."""
    return "<a:lstStyle>" + "".join(
        f'<a:lvl{n}pPr marL="0" indent="0"><a:lnSpc><a:spcPts val="{LINE_PT * 100}"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef>'
        f'<a:buNone/><a:defRPr sz="2800" b="1">{solid("FFFFFF")}</a:defRPr></a:lvl{n}pPr>' for n in range(1, 6)
    ) + "</a:lstStyle>"


def template_shapes():
    return placeholder(BODY_ID, "Body", 'type="body" idx="1"', BODY, paragraphs(range(5), "level"), level_style()) + placeholder(
        TITLE_ID, "Title", 'type="title"', TITLE, title_text("title"))


def layout(name, timed):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sldLayout {NS} preserve="1" userDrawn="1"><p:cSld name="{name}"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>'
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{template_shapes()}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{timed}</p:sldLayout>"
    )


def slide(rgb, tree, timed="", attrs=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}{attrs}><p:cSld><p:bg><p:bgPr>{solid(rgb)}<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr>"
        f'<p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
        f'<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr><p:transition advClick="0" advTm="{SLIDE_MS}"/>{timed}</p:sld>'
    )


def layout_files(layouts, master_timing):
    """The base deck's layout, the probe's `layouts` beside it, and the master listing them all, with
    the timing `master_timing`."""
    zin = zipfile.ZipFile(BASE)
    ids = rels = ""
    parts = {"ppt/slideLayouts/slideLayout1.xml": (LAYOUT_TYPE, zin.read("ppt/slideLayouts/slideLayout1.xml"))}
    extra = {"ppt/slideLayouts/_rels/slideLayout1.xml.rels": zin.read("ppt/slideLayouts/_rels/slideLayout1.xml.rels")}
    for i, (name, timed) in enumerate(layouts.items()):
        ids += f'<p:sldLayoutId id="{2147483650 + i}" r:id="rIdLayout{i + 2}"/>'
        rels += f'<Relationship Id="rIdLayout{i + 2}" Type="{LAYOUT_REL}" Target="../slideLayouts/slideLayout{i + 2}.xml"/>'
        parts[f"ppt/slideLayouts/slideLayout{i + 2}.xml"] = (LAYOUT_TYPE, layout(name, timed).encode())
        extra[f"ppt/slideLayouts/_rels/slideLayout{i + 2}.xml.rels"] = relationships(
            ("rId1", MASTER_REL, "../slideMasters/slideMaster1.xml")).encode()
    master = zin.read("ppt/slideMasters/slideMaster1.xml").decode()
    listed = "</p:sldLayoutIdLst>"
    master = master.replace(listed, ids + listed + master_timing).replace("</p:spTree>", template_shapes() + "</p:spTree>", 1)
    master_rels = zin.read("ppt/slideMasters/_rels/slideMaster1.xml.rels").decode().replace(
        "</Relationships>", rels + "</Relationships>")
    replace = {"ppt/slideMasters/slideMaster1.xml": master.encode(),
               "ppt/slideMasters/_rels/slideMaster1.xml.rels": master_rels.encode()}
    return parts, extra, replace


def empty_effects(marked, together=False):
    """A click step on the body and one on the title, or one step of both. `marked` states the first
    effect as PowerPoint 16.114 writes one added to an empty placeholder: `nodePh`, and an end at its
    own beginning."""
    tree = Tree()
    body, title = (effects(tree, spid, [CLICK], paragraphs=False)[0] for spid in (SLIDE_BODY, SLIDE_TITLE))
    if marked:
        node = body.split(' presetID="1"')[0].rsplit('id="', 1)[1].rstrip('"')
        own = f'<p:endCondLst><p:cond evt="begin" delay="0"><p:tn val="{node}"/></p:cond></p:endCondLst>'
        head, tail = body.split(' nodeType="clickEffect">', 1)
        tail = tail.replace("</p:stCondLst>", f"</p:stCondLst>{own}", 1)
        body = f'{head} nodeType="clickEffect" nodePh="1">{tail}'
    steps = [body, title]
    if together:
        inner = title.split("<p:childTnLst>", 2)[2].rsplit("</p:childTnLst>", 2)[0].replace(CLICK, WITH)
        head, tail = body.rsplit("</p:childTnLst>", 2)[0], "</p:childTnLst>" + body.rsplit("</p:childTnLst>", 2)[1]
        steps = [head + inner + tail + "</p:childTnLst>" + body.rsplit("</p:childTnLst>", 1)[1]]
    listed = f'<p:bldP spid="{SLIDE_BODY}" grpId="0"/><p:bldP spid="{SLIDE_TITLE}" grpId="0"/>'
    return timing(tree, steps, listed)


def main(path, mode):
    layouts = {"layouts": LAYOUTS, "builds": BUILDS, "master": {"none": "", "own-too": by_paragraph(ALL)}}[mode]
    numbers = {name: i + 2 for i, name in enumerate(layouts)}
    parts, extra, replace = layout_files(layouts, by_paragraph(FIRST) if mode == "master" else "")
    slides, plan = [], []

    def add(name, layout_name, levels, timed="", attrs=""):
        rgb = background(len(slides))
        rels = relationships(("rId1", LAYOUT_REL, f"../slideLayouts/slideLayout{numbers[layout_name]}.xml"))
        text = paragraphs(levels) if levels else '<a:p><a:endParaRPr lang="en-US"/></a:p>'
        tree = placeholder(SLIDE_BODY, "Body", 'type="body" idx="1"', None, text)
        tree += placeholder(SLIDE_TITLE, "Title", 'type="title"', None, title_text("MMMMMMMM"))
        slides.append(Slide(slide(rgb, tree, timed, attrs), rels, parts=parts if not slides else {}))
        bands = {f"paragraph {i}": (BODY[0], BODY[1] + LINE_PT * i, 200, LINE_PT) for i in range(len(levels) or 1)}
        bands["title"] = (TITLE[0], TITLE[1], 200, 40)
        plan.append({"name": name, "background": rgb, "dials": [], "samples": bands, "length_ms": SLIDE_MS})

    for name in layouts:
        add(f"{name}-flat", name, FLAT)
        add(f"{name}-nested", name, NESTED)
    if mode == "builds":
        # Empty paragraphs between the others, and effects marked as an empty placeholder's.
        add("gaps", "level-beside-templates", [0, None, 1, 0, None, 0])
        for name, levels, together in (("filled-marked", FLAT, False), ("empty-together", [], True), ("filled-together", FLAT, True)):
            add(name, "level-beside-templates", levels, empty_effects(True, together), ' showMasterPhAnim="0"')
    else:
        first = next(iter(layouts))
        add("empty", first, [])
        add("placeholders-off", first, NESTED, attrs=' showMasterPhAnim="0"')
    if mode == "layouts":
        add("empty-marked", "none", [], empty_effects(True))
        add("empty-plain", "none", [], empty_effects(False))
        # The slide's own effects on the paragraphs its layout animates.
        tree = Tree()
        own = timing(tree, effects(tree, SLIDE_BODY, [CLICK] * 3), f'<p:bldP spid="{SLIDE_BODY}" grpId="0" build="p"/>')
        add("own-beside-layout", "all-levels", FLAT, own)
    write_deck(BASE, path, slides, replace=replace, extra=extra)
    with open(os.path.splitext(path)[0] + ".json", "w", encoding="utf-8") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
