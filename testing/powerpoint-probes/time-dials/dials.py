"""Slides of dials for reading the clock of a timing tree's nodes in PowerPoint's movie.

A dial is a bar, white at one end and black at the other, that an effect turns at a steady rate, so
its angle in a frame is the time its node has played. One dial of every slide, the clock, is turned
by a trigger sequence of its own which a recorded click starts CLOCK_AT ms into the slide: it gives
each frame's time on the slide, and it shows that PowerPoint kept the slide's timing at all, since it
drops the whole `p:timing` of a slide whose tree it does not accept.

What happens during a slide is recorded in its event list (`p14:showEvtLst`, [MS-PPTX] 2.3.1.26),
which the movie export replays: next clicks, clicks on the buttons at the foot of the slide, media
events.

    tree = Tree()
    main = tree.main([tree.click([tree.group([tree.effect(tree.turn(A))])], auto=True)])
    write([Case("name", tree.timing(main), events=[("onNext", 2500, 2)])], path)
"""

import json
import os
import sys
from dataclasses import dataclass, field

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
    'xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"'
)
# The dials' shape ids by their cell: three beside the clock, then a row of four below.
A, B, C, D, E, F, G = 2, 3, 4, 5, 6, 7, 8
CLOCK = 9
CELL = (200, 180)
COLUMNS = (20, 250, 480, 710)
CELLS = {
    A: (COLUMNS[0], 20), B: (COLUMNS[1], 20), C: (COLUMNS[2], 20), CLOCK: (COLUMNS[3], 20),
    D: (COLUMNS[0], 210), E: (COLUMNS[1], 210), F: (COLUMNS[2], 210), G: (COLUMNS[3], 210),
}
BAR = (170, 40)
# The buttons a recorded click names, along the foot of the slide.
BUTTONS = {20: (300, 440, 60, 40), 21: (400, 440, 60, 40), 22: (500, 440, 60, 40), 23: (600, 440, 60, 40)}
# The clock starts this long into the slide and turns CLOCK_TURN degrees in CLOCK_MS.
CLOCK_AT, CLOCK_TURN, CLOCK_MS = 100, 300, 6000
SLIDE_MS = 7000
# What a dial turns by unless a case says otherwise.
TURN, TURN_MS = 300, 6000
NEXT = '<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>'
PREV = '<p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>'
EVENTS_URI = "{E180D4A7-C9FB-4DFB-919C-405C955672EB}"


def shape_target(spid):
    return f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'


def on_shape(evt, spid, delay=0):
    """A condition on the event `evt` of the shape `spid`."""
    return f'<p:cond evt="{evt}" delay="{delay}">{shape_target(spid)}</p:cond>'


def on_node(evt, node, delay=0):
    """A condition on the event `evt` of the time node `node`."""
    return f'<p:cond evt="{evt}" delay="{delay}"><p:tn val="{node}"/></p:cond>'


def ends(*conds):
    return f"<p:endCondLst>{''.join(conds)}</p:endCondLst>"


class Tree:
    """The time nodes of one slide, numbered as they are made: 1 is the root and 2 the main
    sequence."""

    # Whether the deck is for a slide show (../slideshow/record.py), which replays nothing recorded:
    # the clock then starts with the slide, in a group beside the main sequence, and the slides hold
    # no event list.
    shown = False

    def __init__(self):
        self.last = 2

    def id(self):
        self.last += 1
        return self.last

    def turn(self, spid, degrees=TURN, ms=TURN_MS, attrs="", fill="hold", conds="", node=None):
        """A steady turn of the dial `spid` by `degrees` over `ms`."""
        filled = f' fill="{fill}"' if fill else ""
        return (
            f'<p:animRot by="{round(degrees * 60000)}"><p:cBhvr><p:cTn id="{node or self.id()}" dur="{ms}"{attrs}{filled}>'
            f"{conds}</p:cTn>{shape_target(spid)}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr>"
            "</p:animRot>"
        )

    def container(self, children, begin="0", attrs="", fill="hold", ending="", after="", kind="par", node=None, start=None):
        """A container of `children` starting `begin` ms after its parent (or by the conditions
        `start`)."""
        conds = start or f'<p:cond delay="{begin}"/>'
        filled = f' fill="{fill}"' if fill else ""
        after = f"<p:subTnLst>{after}</p:subTnLst>" if after else ""
        return (
            f'<p:{kind}><p:cTn id="{node or self.id()}"{attrs}{filled}><p:stCondLst>{conds}</p:stCondLst>{ending}'
            f"<p:childTnLst>{children}</p:childTnLst>{after}</p:cTn></p:{kind}>"
        )

    def effect(self, behaviours, begin="0", attrs="", node_type="withEffect", preset=(8, "emph", 0), **rest):
        """An effect of `behaviours`, a spin unless `preset` says otherwise."""
        number, kind, subtype = preset
        named = f' presetID="{number}" presetClass="{kind}" presetSubtype="{subtype}"{attrs} nodeType="{node_type}"'
        return self.container(behaviours, begin, named, **rest)

    def group(self, effects, begin="0", **rest):
        return self.container("".join(effects), begin, **rest)

    def click(self, groups, auto=False, **rest):
        """A click step of the main sequence; `auto` starts it with the slide."""
        start = '<p:cond delay="indefinite"/>' + (on_node("onBegin", 2) if auto else "")
        return self.container("".join(groups), start=start, **rest)

    def main(self, clicks, attrs="", acts='concurrent="1" nextAc="seek"'):
        """The main sequence of the steps `clicks`; `acts` is what its next and previous clicks do."""
        return (
            f'<p:seq {acts}><p:cTn id="2" dur="indefinite"{attrs} nodeType="mainSeq"><p:childTnLst>'
            f"{''.join(clicks)}</p:childTnLst></p:cTn><p:prevCondLst>{PREV}</p:prevCondLst>"
            f"<p:nextCondLst>{NEXT}</p:nextCondLst></p:seq>"
        )

    def trigger(self, spid, groups, attrs="", filtered=True, clicks=None, fill="hold", restart="whenNotActive", start=None):
        """A trigger sequence a click on the shape `spid` (or the condition `start`) starts, holding
        one click step of `groups` (or the steps `clicks`), as PowerPoint writes it."""
        steps = clicks or [self.container("".join(groups))]
        bubble = ' evtFilter="cancelBubble"' if filtered else ""
        again = f' restart="{restart}"' if restart else ""
        clicked = start or on_shape("onClick", spid)
        return (
            f'<p:seq concurrent="1" nextAc="seek"><p:cTn id="{self.id()}"{again}{attrs} fill="{fill}"{bubble} '
            f'nodeType="interactiveSeq"><p:stCondLst>{clicked}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/>'
            f"</p:endSync><p:childTnLst>{''.join(steps)}</p:childTnLst></p:cTn><p:nextCondLst>{clicked}</p:nextCondLst></p:seq>"
        )

    def one(self, spid, **rest):
        """A group of one effect turning the dial `spid` as a plain turn does."""
        return self.group([self.effect(self.turn(spid, **rest))])

    def timing(self, *sequences, media="", builds="", clocked=True):
        """The slide's `p:timing`: `sequences` under the root, the clock's own (left out for a slide
        shown by hand), then the `media` nodes."""
        clock = ""
        if clocked:
            effect = self.effect(self.turn(CLOCK, CLOCK_TURN, CLOCK_MS), str(CLOCK_AT) if self.shown else "0", node_type="clickEffect")
            clock = self.group([effect])
            if not self.shown:
                clock = self.trigger(CLOCK, [clock])
        return (
            '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
            f"{''.join(sequences)}{clock}{media}</p:childTnLst></p:cTn></p:par></p:tnLst>{builds}</p:timing>"
        )


@dataclass
class Case:
    """A slide: its timing, what the event list records (`(type, ms, objId)`, a media event's type
    its element name), the dials it shows, the degrees some of them stand turned by at rest
    (`turned`), further shapes, the points whose colours are read (`samples`) and the areas whose
    drawing is followed by its middle (`marks`), and the parts the shapes need. A slide shown by hand
    records nothing (`events` None) and does not move on by itself (`length` None). `transition` is
    the element of the transition into the slide and its length in ms."""

    name: str
    timing: str
    events: list = field(default_factory=list)
    dials: tuple = (A, B, C)
    shapes: str = ""
    samples: dict = field(default_factory=dict)
    marks: dict = field(default_factory=dict)
    length: int = SLIDE_MS
    rels: tuple = ()
    media: dict = field(default_factory=dict)
    parts: dict = field(default_factory=dict)
    attrs: str = ""
    layout: str = "../slideLayouts/slideLayout1.xml"
    turned: dict = field(default_factory=dict)
    transition: tuple = ("", 0)


def background(index):
    """The flat background of slide `index`: no two of a deck alike, and each of a middle
    lightness, so a dial's two halves stand out alike."""
    steps = (0x40, 0x68, 0x90, 0xB8)
    r, b = steps[index % 4], steps[index // 4 % 4]
    g = 0x70 + 8 * (index // 16)
    return f"{r:02X}{g:02X}{b:02X}"


def box(spid, name, rect, fill):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*rect)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}<a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def dial(spid, turned=0):
    x, y = CELLS[spid]
    halves = "".join(
        f'<a:gs pos="{pos}"><a:srgbClr val="{rgb}"/></a:gs>'
        for pos, rgb in ((0, "000000"), (50000, "000000"), (50000, "FFFFFF"), (100000, "FFFFFF"))
    )
    fill = f'<a:gradFill rotWithShape="1"><a:gsLst>{halves}</a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'
    rect = (x + (CELL[0] - BAR[0]) / 2, y + (CELL[1] - BAR[1]) / 2, *BAR)
    drawn = box(spid, "clock" if spid == CLOCK else f"dial {spid}", rect, fill)
    return drawn.replace("<a:xfrm>", f'<a:xfrm rot="{round(turned * 60000)}">') if turned else drawn


def event_list(events):
    """The slide's event list, in order of time."""
    records = ""
    for kind, ms, target in sorted(events, key=lambda e: e[1]):
        if kind.endswith("Evt"):
            records += f'<p14:{kind} time="{ms}" objId="{target}"/>'
        else:
            records += f'<p14:triggerEvt type="{kind}" time="{ms}" objId="{target}"/>'
    return f'<p:ext uri="{EVENTS_URI}"><p14:showEvtLst>{records}</p14:showEvtLst></p:ext>'


def moving_on(case):
    """The slide's `p:transition`: the transition into it, in `mc:AlternateContent` for one of a later
    version, and how long it stays."""
    if case.length is None:
        return ""
    body, ms = case.transition
    stays = f'advClick="0" advTm="{case.length}"'
    if not body:
        return f"<p:transition {stays}/>"
    whole = f'<p:transition spd="slow" {stays} p14:dur="{ms}">{body}</p:transition>'
    later = [prefix for prefix in ("p14", "p15") if body.startswith(f"<{prefix}:")]
    if not later:
        return whole
    return (
        f'<mc:AlternateContent><mc:Choice Requires="{later[0]}">{whole}</mc:Choice><mc:Fallback>'
        f'<p:transition spd="slow" {stays}><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>'
    )


def slide_part(case, rgb):
    shapes = "".join(dial(spid, case.turned.get(spid, 0)) for spid in (*case.dials, CLOCK))
    shapes += "".join(box(spid, f"button {spid}", rect, solid("303030")) for spid, rect in BUTTONS.items())
    recorded = case.events is not None and not Tree.shown
    events = event_list([("onClick", CLOCK_AT, CLOCK), *case.events]) if recorded else ""
    listed = f"<p:extLst>{events}</p:extLst>" if events else ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}{case.attrs}><p:cSld><p:bg><p:bgPr>{solid(rgb)}<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr>"
        f'<p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}{case.shapes}</p:spTree>'
        "</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>"
        f"{moving_on(case)}{case.timing}{listed}</p:sld>"
    )


def write(cases, path, replace=None, extra=None):
    """Writes the deck of `cases` to `path`, a still slide closing it, and beside it a JSON file
    naming each slide, its background, its dials and its length."""
    names = [c.name for c in cases]
    if len(set(names)) != len(names):
        raise SystemExit("two cases share a name")
    slides = [
        Slide(
            slide_part(case, background(i)),
            relationships(("rId1", LAYOUT_REL, case.layout), *case.rels),
            dict(case.media),
            dict(case.parts),
        )
        for i, case in enumerate(cases)
    ]
    closing = background(len(cases))
    slides.append(
        Slide(
            "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f"<p:sld {NS}><p:cSld><p:bg><p:bgPr>{solid(closing)}<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr>"
            '<p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>'
            '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr><p:transition advClick="0" advTm="1000"/></p:sld>',
            relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")),
        )
    )
    write_deck(BASE, path, slides, replace=replace, extra=extra)
    plan = [
        {
            "name": c.name, "background": background(i), "dials": list(c.dials), "samples": c.samples, "marks": c.marks,
            "length_ms": c.length,
        }
        for i, c in enumerate(cases)
    ]
    plan.append({"name": "end", "background": closing, "dials": [], "samples": {}, "marks": {}, "length_ms": 1000})
    with open(os.path.splitext(path)[0] + ".json", "w", encoding="utf-8") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")
