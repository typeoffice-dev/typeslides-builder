"""Writes the playback VRT deck (README.md, 「Against PowerPoint's movie」): slides over
latin-bullets.pptx's masters, each with its own flat background so a movie frame names its slide
by one pixel, and solid shapes without text. The effects are the library's presets (`Animate`,
as testing/powerpoint-probes/effects measured PowerPoint writing them) and the first-order
emphasis and motion-path effects; the transitions are ECMA-376's two-dimensional ones.

Every slide advances by itself (`advTm`) and every click step is separated from the next event by
still frames, so the reference tool finds each step and transition as one run of changing frames.

Usage: python3 -I make_deck.py <out.pptx> [--filters | --shapes | --shapes-b | --shaped | --p14 |
--p14-options | --presets | --presets-mirrored | --random | --builds | --measures | --morph | --morph-pictures |
--show | --triggers | --pointer | --opening | --colours | --units | --iterated | --directions |
--conditions | --motion | --moves | --exits | --trees | --copies | --graphics | --diagrams <authored.pptx> | --chartex | --layouts | --timings | --cuts]; also writes
<out without .pptx>.json, the slides with their backgrounds, the length of each click step, the
transition into each slide and its length, which `testing/reference playback` reads. `--filters` writes the playback-filters deck instead: the
dissolve and random bars filters entering and leaving large and small boxes, the slides joined by
the dissolve and random bars transitions. `--builds` writes the playback-builds deck: effects on
paragraphs of a shape's text (`p:txEl`, `p:pRg`). `--measures` writes the playback-transitions
deck: the transitions drawn in three dimensions or with shadows, between slides of boxes.
`--morph` writes the playback-morph deck: pairs of slides, the second entered by a morph by object,
word or letter, the first by a cut. `--morph-pictures` writes the playback-morph-pictures deck: the
same with pictures, their places, crops, images, opacity and frames, and shapes filled with a picture.
`--show` writes the playback-show deck, which testing/powerpoint-probes/slideshow drives as a slide
show: a click step and a trigger sequence clicked after it, then a still slide. `--pointer` writes
the deck testing/powerpoint-probes/slideshow/pointer.py drives: trigger sequences started by the
pointer moving onto a shape, off one and by a double click on one. `--opening` writes the
playback-opening deck: a first slide entered by a fade, which the movie plays from black, then a
slide without a transition. `--colours` writes the playback-colours deck: fill, line and font
colour changes through RGB and HSL and the colour and format emphasis presets. `--units` writes the
playback-units deck: effects played word by word and letter by letter (`p:iterate`). `--iterated`
writes the playback-iterated deck: a motion path by word with accel and decel, a font colour by
word removed when the effect ends, and format effects by letter. `--directions` writes the
playback-directions deck: colour changes either way round the hue circle and in RGB.
`--conditions` writes the playback-conditions deck: an effect ended by the next click, one
ended with its first child, and the `image` filter. `--motion` writes the playback-motion deck: a
motion path turned about a centre, in a fixed edit mode and from the slide's origin, and text
grown with and without `zoomContents`. `--moves` writes the playback-moves deck: motion paths one
after the other on one shape, exits by movement and by size as PowerPoint writes them, after a path,
an entrance and a growth, and growths and turns that follow one another. `--exits` writes the playback-exits deck without its
effects, which testing/powerpoint-probes/effects/exits.applescript has PowerPoint add: two exits of
its own on each slide. `--shapes` and `--shapes-b` write the shaped filter decks,
`--shaped`, `--p14`, `--p14-options`, `--presets` and `--random` the shaped, PowerPoint 2010, preset
and random transition decks, `--presets-mirrored` the presets with `invX`, `invY` or both. `--trees` writes the
timing-tree deck (after effects, end conditions, p:endSync, a time filter), `--graphics`, `--diagrams` and `--chartex` the chart, SmartArt and extended chart
build decks, `--layouts` the layout and master timing deck. `--timings` writes the
playback-timings deck: click steps PowerPoint replays at the times a slide's TIMING tag records,
each slide's `recorded_ms` and its own `length_ms` (its `advTm`) in the JSON. `--cuts` writes the
playback-cuts deck: a cut, a cut through black, and slides over a layout that states a transition,
without one of their own and with one that names none. `--copies` writes the playback-copies deck: lists
built by paragraph in shapes whose shadow or reflection draws the words a second time.
"""

import json
import os
import re
import sys
import zipfile
from xml.etree import ElementTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "powerpoint-probes"))

from probe_deck import (  # noqa: E402
    IMAGE_REL,
    LAYOUT_REL,
    Slide,
    png,
    relationships,
    with_layouts,
    write_deck,
    xfrm,
)

sys.path.insert(0, HERE)
from chart_parts import chart_part  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
    'xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"'
)

# Every step lasts this long, and the slide's time leaves this much still time before each click
# and after the last one (testing/powerpoint-probes/playback: the movie splits the slide's time
# less the steps' durations evenly over those gaps).
STEP_MS = 1000
GAP_MS = 400
TRANSITION_MS = 1000

# Boxes in points on the 960 x 540 pt slide.
LEFT = (120, 170, 200, 200)
MIDDLE = (380, 170, 200, 200)
RIGHT = (640, 170, 200, 200)


def background(index):
    """A flat background no other slide shares: each channel one of three levels 80 apart, so a
    pixel names its slide within any compression error below 40. Dark grey and light grey are
    left out: every other one has a channel at least 127 levels from the black box and from the
    white one, so a fade of either changes the frame by more than the movie's noise each frame."""
    levels = (0x30, 0x80, 0xD0)
    colours = [
        (r, g, b)
        for r in levels
        for g in levels
        for b in levels
        if (r, g, b) not in ((0x30, 0x30, 0x30), (0xD0, 0xD0, 0xD0))
    ]
    r, g, b = colours[(index * 7 + 4) % len(colours)]
    return f"{r:02X}{g:02X}{b:02X}"


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def rect(spid, name, box, rgb):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def slide(tree, rgb, transition, timing=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg(rgb)}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>"
    )


def transition(steps, body, gap=GAP_MS):
    """A transition of TRANSITION_MS into the slide, which then stays for its steps (their
    durations in ms) and the gaps of `gap` ms around them."""
    adv = sum(steps) + (len(steps) + 1) * gap
    if not body:
        return f'<p:transition advClick="0" advTm="{adv}"/>'
    return (
        f'<p:transition spd="slow" advClick="0" advTm="{adv}" p14:dur="{TRANSITION_MS}">{body}'
        "</p:transition>"
    )


def transition_name(body):
    """The transition `body` states: its element and its options, `blinds(dir=horz)`, by which the
    reference tool finds how much of its length it shows (`testing/reference/transition-spans.json`)."""
    element = ElementTree.fromstring(f"<x {NS}>{body}</x>")[0]
    options = ",".join(f"{name}={value}" for name, value in sorted(element.attrib.items()))
    name = element.tag.split("}")[1]
    return f"{name}({options})" if options else name


class Ids:
    """Time node ids in document order from 3 (the root is 1 and the main sequence 2)."""

    def __init__(self):
        self.n = 2

    def __call__(self):
        self.n += 1
        return self.n


class Chart:
    """A part of the chart in graphic frame `spid` (`p:graphicEl`/`a:chart`): the series and
    category indices and the build step PowerPoint writes for it."""

    def __init__(self, spid, series, category, step):
        self.spid, self.series, self.category, self.step = spid, series, category, step


def target(spid):
    """The target of a behaviour: a shape by its id, `(id, first, last)` for the paragraphs
    `first` to `last` of its text (`p:txEl`, `p:pRg`), a part of a chart (`Chart`) or an element
    of a diagram (`Diagram`)."""
    if isinstance(spid, Diagram):
        return diagram_target(spid)
    if isinstance(spid, Chart):
        return (
            f'<p:tgtEl><p:spTgt spid="{spid.spid}"><p:graphicEl><a:chart seriesIdx="{spid.series}" '
            f'categoryIdx="{spid.category}" bldStep="{spid.step}"/></p:graphicEl></p:spTgt></p:tgtEl>'
        )
    if isinstance(spid, tuple):
        shape, first, last = spid
        return (
            f'<p:tgtEl><p:spTgt spid="{shape}"><p:txEl><p:pRg st="{first}" end="{last}"/></p:txEl>'
            "</p:spTgt></p:tgtEl>"
        )
    return f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'


def visibility(ids, spid, value, delay=0):
    return (
        f'<p:set><p:cBhvr><p:cTn id="{ids()}" dur="1" fill="hold"><p:stCondLst><p:cond delay="{delay}"/>'
        f"</p:stCondLst></p:cTn>{target(spid)}<p:attrNameLst><p:attrName>style.visibility</p:attrName>"
        f'</p:attrNameLst></p:cBhvr><p:to><p:strVal val="{value}"/></p:to></p:set>'
    )


def filter_effect(ids, spid, transition, filt, dur=STEP_MS):
    return (
        f'<p:animEffect transition="{transition}" filter="{filt}"><p:cBhvr><p:cTn id="{ids()}" dur="{dur}"/>'
        f"{target(spid)}</p:cBhvr></p:animEffect>"
    )


def anim(ids, spid, attr, start, end, additive):
    add = ' additive="base"' if additive else ""
    return (
        f'<p:anim calcmode="lin" valueType="num"><p:cBhvr{add}><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>'
        f"{target(spid)}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>"
        f'<p:tav tm="0"><p:val>{start}</p:val></p:tav><p:tav tm="100000"><p:val>{end}</p:val></p:tav>'
        "</p:tavLst></p:anim>"
    )


def sv(v):
    return f'<p:strVal val="{v}"/>'


# The library's presets (crates/typeslides-registry/src/library/animate.rs) and the first-order
# emphasis and motion-path effects: (presetID, class, subtype, behaviours, effect attributes).
def appear(ids, spid):
    return 1, "entr", 0, visibility(ids, spid, "visible"), ""


def fade(ids, spid):
    return 10, "entr", 0, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", "fade"), ""


# A chart or diagram part appears at once: a fade of a small part on a near background changes
# the movie's frames by less than the reference tool's still threshold, which then reads still
# states inside the fade. The step is the 1 ms of the appear's visibility.
CHART_STEP_MS = 1


def fly_in(side):
    edge = {"left": ("0-#ppt_w/2", "#ppt_y", 8), "bottom": ("#ppt_x", "1+#ppt_h/2", 4)}[side]

    def effect(ids, spid):
        x, y, subtype = edge
        return 2, "entr", subtype, (
            visibility(ids, spid, "visible")
            + anim(ids, spid, "ppt_x", sv(x), sv("#ppt_x"), True)
            + anim(ids, spid, "ppt_y", sv(y), sv("#ppt_y"), True)
        ), ""

    return effect


def wipe_from_left(ids, spid):
    return 22, "entr", 8, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", "wipe(left)"), ""


def wipe_from_top(ids, spid):
    return 22, "entr", 1, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", "wipe(down)"), ""


def split(ids, spid):
    return 16, "entr", 21, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", "barn(inVertical)"), ""


def zoom(ids, spid):
    zero = '<p:fltVal val="0"/>'
    return 23, "entr", 16, (
        visibility(ids, spid, "visible")
        + anim(ids, spid, "ppt_w", zero, sv("#ppt_w"), False)
        + anim(ids, spid, "ppt_h", zero, sv("#ppt_h"), False)
    ), ""


def float_in(ids, spid):
    return 42, "entr", 0, (
        visibility(ids, spid, "visible")
        + filter_effect(ids, spid, "in", "fade")
        + anim(ids, spid, "ppt_x", sv("#ppt_x"), sv("#ppt_x"), False)
        + anim(ids, spid, "ppt_y", sv("#ppt_y+.1"), sv("#ppt_y"), False)
    ), ""


def fade_out(ids, spid):
    return 10, "exit", 0, filter_effect(ids, spid, "out", "fade") + visibility(ids, spid, "hidden", STEP_MS - 1), ""


def spin(ids, spid):
    return 8, "emph", 0, (
        f'<p:animRot by="21600000"><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}'
        "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
    ), ""


def half_spin(ids, spid):
    """Spin by half a turn: the paragraph ends upside down, a state the movie tells from its
    start (a whole turn ends where it began, and the reference tool merges the two)."""
    return 8, "emph", 0, (
        f'<p:animRot by="10800000"><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}'
        "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
    ), ""


def grow(ids, spid):
    return 6, "emph", 0, (
        f'<p:animScale><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}</p:cBhvr>'
        '<p:by x="150000" y="150000"/></p:animScale>'
    ), ""


def transparency(ids, spid):
    return 9, "emph", 0, (
        f'<p:set><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}<p:attrNameLst>'
        '<p:attrName>style.opacity</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="0.5"/></p:to></p:set>'
    ), ""


def line_right(ids, spid):
    return 42, "path", 0, (
        f'<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative" ptsTypes="AA">'
        f'<p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}<p:attrNameLst>'
        "<p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
    ), ' accel="50000" decel="50000"'


def dissolve_in(ids, spid):
    return 9, "entr", 0, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", "dissolve"), ""


def dissolve_out(ids, spid):
    return 9, "exit", 0, filter_effect(ids, spid, "out", "dissolve") + visibility(ids, spid, "hidden", STEP_MS - 1), ""


def random_bars_in(horizontal):
    filt, subtype = ("randombar(horizontal)", 10) if horizontal else ("randombar(vertical)", 5)

    def effect(ids, spid):
        return 14, "entr", subtype, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", filt), ""

    return effect


def timing(clicks):
    """A main sequence of clicks; each click is a list of start groups, each group a list of
    `(effect, spid, node type)` started together, a group after the first starting when the one
    before it ends. A shape whose paragraphs are targeted is built by paragraph (`p:bldP`)."""
    ids = Ids()
    body = ""
    for click in clicks:
        click_id = ids()
        groups = ""
        for g, group in enumerate(click):
            group_id = ids()
            effects = ""
            for make, spid, node_type in group:
                effect_id = ids()
                # An effect playing its target's text unit by unit adds its `p:iterate`.
                preset, cls, subtype, behaviours, extra, *iterate = make(ids, spid)
                effects += (
                    f'<p:par><p:cTn id="{effect_id}" presetID="{preset}" presetClass="{cls}" '
                    f'presetSubtype="{subtype}"{extra}{"" if " fill=" in extra else " fill=\"hold\""}'
                    f'{group_of(spid)} nodeType="{node_type}"><p:stCondLst>'
                    f'<p:cond delay="0"/></p:stCondLst>{"".join(iterate)}<p:childTnLst>{behaviours}</p:childTnLst>'
                    "</p:cTn></p:par>"
                )
            groups += (
                f'<p:par><p:cTn id="{group_id}" fill="hold"><p:stCondLst><p:cond delay="{g * STEP_MS}"/>'
                f"</p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par>"
            )
        body += (
            f'<p:par><p:cTn id="{click_id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/>'
            f"</p:stCondLst><p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>"
        )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" '
        f'nodeType="mainSeq"><p:childTnLst>{body}</p:childTnLst></p:cTn><p:prevCondLst><p:cond '
        'evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst>'
        '<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
        f"</p:childTnLst></p:cTn></p:par></p:tnLst>{builds(clicks)}</p:timing>"
    )


def group_of(spid):
    """The build group of an effect on a shape's paragraphs."""
    return ' grpId="0"' if isinstance(spid, tuple) else ""


def builds(clicks):
    """The build list naming each shape whose paragraphs the clicks target."""
    shapes = sorted({spid[0] for c in clicks for g in c for _, spid, _ in g if isinstance(spid, tuple)})
    if not shapes:
        return ""
    return "<p:bldLst>" + "".join(f'<p:bldP spid="{s}" grpId="0" build="p"/>' for s in shapes) + "</p:bldLst>"


def step_ms(click_groups):
    """How long a click step plays: its start groups one after another, each as long as its
    longest effect (appear sets the visibility for 1 ms, every other effect lasts STEP_MS)."""
    return sum(max(1 if make is appear else STEP_MS for make, _, _ in group) for group in click_groups)


def click(*effects):
    """One click step whose effects start together, the first on the click."""
    return [[(e, s, "clickEffect" if i == 0 else "withEffect") for i, (e, s) in enumerate(effects)]]


def click_then(first, second):
    """One click step of two effects, the second after the first."""
    return [[(first[0], first[1], "clickEffect")], [(second[0], second[1], "afterEffect")]]


# Effect slides: (name, shapes, clicks, transition into the slide). Shapes are (spid, box, colour).
EFFECTS = [
    ("appear-fade", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")],
     [click((appear, 2)), click((fade, 3))], ""),
    ("fly-in", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")],
     [click((fly_in("left"), 2), (fly_in("bottom"), 3))], '<p:push dir="u"/>'),
    ("wipe-split", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")],
     [click((wipe_from_left, 2), (split, 3))], "<p:fade/>"),
    ("zoom-float-in", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")],
     [click_then((zoom, 2), (float_in, 3))], '<p:wipe dir="r"/>'),
    ("fade-out-spin", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")],
     [click((fade_out, 2), (spin, 3))], '<p:cover dir="l"/>'),
    ("grow-transparency-path", [(2, LEFT, "FFFFFF"), (3, MIDDLE, "000000"), (4, (120, 400, 120, 100), "FFFFFF")],
     [click((grow, 2), (transparency, 3), (line_right, 4))], '<p:pull dir="r"/>'),
]

# Transition slides: (name, transition body). Each shows one box, alternating sides.
TRANSITIONS = [
    ("split", '<p:split orient="horz" dir="out"/>'),
    ("zoom", '<p:zoom dir="in"/>'),
    ("circle", "<p:circle/>"),
    ("diamond", "<p:diamond/>"),
    ("plus", "<p:plus/>"),
    ("wedge", "<p:wedge/>"),
    ("wheel", '<p:wheel spokes="4"/>'),
    ("strips", '<p:strips dir="ru"/>'),
    ("blinds", '<p:blinds dir="horz"/>'),
    ("checker", '<p:checker dir="horz"/>'),
    ("comb", '<p:comb dir="horz"/>'),
    ("random-bar", '<p:randomBar dir="vert"/>'),
    ("newsflash", "<p:newsflash/>"),
    ("dissolve", "<p:dissolve/>"),
    ("cut", '<p:cut thruBlk="0"/>'),
    ("fade-through-black", '<p:fade thruBlk="1"/>'),
    ("push-left", '<p:push dir="l"/>'),
    ("wipe-up", '<p:wipe dir="u"/>'),
    ("cover-corner", '<p:cover dir="rd"/>'),
]


# A filter step changes most of the frame, and the movie settles over about half a second after
# it, so the filter slides keep a longer gap for the reference tool to find each still state.
FILTER_GAP_MS = 1000

# Filter slides: (name, box, effect, transition into the slide). Each shows one box, white and
# black in turn so a transition between two boxes changes most of the frame: large ones so the
# reference tool sees each step start within a frame, and a small one.
LARGE = (80, 60, 800, 420)
FILTERS = [
    ("dissolve-in", LARGE, dissolve_in, ""),
    ("dissolve-out", LARGE, dissolve_out, "<p:dissolve/>"),
    ("randombar-horizontal-in", LARGE, random_bars_in(True), '<p:randomBar dir="horz"/>'),
    ("randombar-vertical-in", LARGE, random_bars_in(False), '<p:randomBar dir="vert"/>'),
    ("dissolve-small-in", MIDDLE, dissolve_in, "<p:dissolve/>"),
]


def opening_slides():
    """The playback-opening deck: a first slide entered by a fade, which the show plays from
    black at its start, with a box faded in on a click; then a slide without a transition."""
    clicks = [click((fade, 2))]
    steps = [step_ms(c) for c in clicks]
    first = slide(rect(2, "box", LEFT, "FFFFFF"), background(0),
                  transition(steps, "<p:fade/>"), timing(clicks))
    last = slide(rect(2, "box", RIGHT, "000000"), background(1), transition([], ""))
    return [
        ("opening-fade", background(0), steps, TRANSITION_MS, first),
        ("after", background(1), [], None, last),
    ]
def shaped(filt, exit=False):
    """An entrance (or exit) by the filter `filt` alone: the shaped reveals of `p:animEffect`."""

    def effect(ids, spid):
        if exit:
            return 0, "exit", 0, (
                filter_effect(ids, spid, "out", filt) + visibility(ids, spid, "hidden", STEP_MS - 1)
            ), ""
        return 0, "entr", 0, visibility(ids, spid, "visible") + filter_effect(ids, spid, "in", filt), ""

    return effect


def image_opacity(ids, spid):
    """The `image` filter with a property list, held: what the property list does alone."""
    return 9, "emph", 0, (
        f'<p:animEffect transition="in" filter="image" prLst="opacity: 0.5"><p:cBhvr>'
        f'<p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}</p:cBhvr></p:animEffect>'
    ), ""


# Shaped filter slides: (name, effect). Each shows the large box, white and black in turn.
SHAPES = [
    (f.replace("(", "-").replace(")", "").replace(" ", ""), shaped(f))
    for f in [
        "box(in)", "box(out)", "circle(in)", "circle(out)", "diamond(in)", "diamond(out)",
        "plus(in)", "plus(out)", "wedge", "wheel(1)", "wheel(2)", "wheel(3)", "wheel(4)",
        "wheel(8)", "wheel(6)", "wheel(16)", "strips(downLeft)", "strips(upRight)",
        "strips(downRight)", "strips(upLeft)", "blinds(horizontal)", "blinds(vertical)",
        "checkerboard(across)", "checkerboard(down)", "slide(fromTop)", "slide(fromLeft)",
        "slide(fromBottom)", "slide(fromRight)", "wipe(right)", "wipe(up)",
    ]
] + [
    ("box-in-out", shaped("box(in)", exit=True)),
    ("wheel-4-out", shaped("wheel(4)", exit=True)),
    ("image-opacity", image_opacity),
]


def shape_slides(part):
    """The shaped filter slides of half `part` (0 or 1) of SHAPES: the backgrounds tell at most
    25 slides apart, so the list is played as two decks."""
    half = (len(SHAPES) + 1) // 2
    out = []
    for name, effect in SHAPES[part * half:(part + 1) * half]:
        rgb = background(len(out))
        colour = "FFFFFF" if len(out) % 2 == 0 else "000000"
        tree = rect(2, "box", LARGE, colour)
        if effect is image_opacity:
            # The image filter changes nothing, so a small box appearing with it marks the
            # step for the reference tool.
            tree += rect(3, "mark", (900, 480, 40, 40), colour)
            clicks = [click((effect, 2), (appear, 3))]
        else:
            clicks = [click((effect, 2))]
        steps = [step_ms(c) for c in clicks]
        xml = slide(tree, rgb, transition(steps, "", FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, None, xml))
    return out


def filter_slides():
    out = []
    for name, box, effect, body in FILTERS:
        clicks = [click((effect, 2))]
        rgb = background(len(out))
        steps = [step_ms(c) for c in clicks]
        colour = "FFFFFF" if len(out) % 2 == 0 else "000000"
        xml = slide(rect(2, "box", box, colour), rgb, transition(steps, body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, TRANSITION_MS if body else None, xml))
    return out


def slides():
    out = []
    for name, shapes, clicks, body in EFFECTS:
        tree = "".join(rect(spid, f"box {spid}", box, rgb) for spid, box, rgb in shapes)
        rgb = background(len(out))
        steps = [step_ms(c) for c in clicks]
        xml = slide(tree, rgb, transition(steps, body), timing(clicks))
        out.append((name, rgb, steps, TRANSITION_MS if body else None, xml))
    for i, (name, body) in enumerate(TRANSITIONS):
        box = LEFT if i % 2 == 0 else RIGHT
        tree = rect(2, "box", box, "FFFFFF" if i % 2 == 0 else "000000")
        rgb = background(len(out))
        # A cut shows the slide at once, whatever the length the transition states.
        length = 0 if body.startswith("<p:cut") else TRANSITION_MS
        out.append((name, rgb, [], length, slide(tree, rgb, transition([], body))))
    return out


def text_box(spid, box, paragraphs, rgb, align="l", fill=None):
    """A shape holding `paragraphs`, each its own paragraph in bold 54 pt Calibri of colour
    `rgb`, aligned `align`, the box filled with `fill` or unfilled."""
    paint = f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>' if fill else "<a:noFill/>"
    body = "".join(
        f'<a:p><a:pPr algn="{align}"/><a:r><a:rPr lang="en-US" sz="5400" b="1"><a:solidFill>'
        f'<a:srgbClr val="{rgb}"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
        for text in paragraphs
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="text {spid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{paint}<a:ln><a:noFill/></a:ln></p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t">'
        f"<a:noAutofit/></a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>"
    )


def ink(rgb):
    """Text that stands out on the background `rgb`: black on a light one, white on a dark one."""
    level = sum(int(rgb[i:i + 2], 16) for i in (0, 2, 4)) / 3
    return "000000" if level > 0x90 else "FFFFFF"


TEXT_BOX = (120, 60, 720, 420)
WORDS = ["Alpha", "Bravo charlie delta", "Echo"]

# Paragraph build slides: (name, paragraphs, alignment, box fill, clicks). Each click plays an
# effect on one paragraph or a range of them of shape 2.
BUILDS = [
    ("paragraph-fade", WORDS, "l", "7F7F7F",
     [click((fade, (2, i, i))) for i in range(3)]),
    ("paragraph-wipe", WORDS[:2], "l", None,
     [click((wipe_from_left, (2, i, i))) for i in range(2)]),
    ("paragraph-zoom", WORDS[:2], "ctr", None,
     [click((zoom, (2, i, i))) for i in range(2)]),
    ("paragraph-fly-in", WORDS[:2], "r", None,
     [click((fly_in("bottom"), (2, i, i))) for i in range(2)]),
    ("paragraph-grow", WORDS, "l", None,
     [click((grow, (2, 1, 1)))]),
    ("paragraph-spin", WORDS, "l", None,
     [click((half_spin, (2, 1, 1)))]),
    # The box a paragraph's formulas read (#ppt_h) against how many paragraphs the body holds,
    # and the paragraph's height under a wipe down.
    ("paragraph-fly-in-alone", WORDS[:1], "l", None,
     [click((fly_in("bottom"), (2, 0, 0)))]),
    ("paragraph-fly-in-of-four", WORDS + ["Foxtrot"], "l", None,
     [click((fly_in("bottom"), (2, 0, 0)))]),
    ("paragraph-wipe-down", WORDS, "l", None,
     [click((wipe_from_top, (2, 1, 1)))]),
    ("paragraph-zoom-left", WORDS, "l", None,
     [click((zoom, (2, 1, 1)))]),
]


def build_slides():
    out = []
    for name, words, align, fill, clicks in BUILDS:
        rgb = background(len(out))
        tree = text_box(2, TEXT_BOX, words, ink(rgb), align, fill)
        steps = [step_ms(c) for c in clicks]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition(steps, body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, TRANSITION_MS if body else None, xml))
    # The movie ends soon after the last slide's last step: a still slide after it keeps that
    # step's end in the movie.
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


SHADOW = (
    '<a:outerShdw blurRad="0" dist="190500" dir="2700000" algn="tl" rotWithShape="0">'
    '<a:srgbClr val="C00000"/></a:outerShdw>'
)
REFLECTION = (
    '<a:reflection stA="80000" endA="0" endPos="100000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>'
)
# (name, box fill, effect, box, clicks): two paragraphs, one a click, in a shape its effect draws again.
COPIES = [
    ("shadow-of-words", None, SHADOW, TEXT_BOX, [click((fade, (2, i, i))) for i in range(2)]),
    ("shadow-of-shape", "7F7F7F", SHADOW, TEXT_BOX, [click((fade, (2, i, i))) for i in range(2)]),
    ("reflection", None, REFLECTION, (120, 60, 720, 210),
     [click((fly_in("left"), (2, 0, 0))), click((fly_in("bottom"), (2, 1, 1)))]),
]


def copy_slides():
    out = []
    for name, fill, effect, box, clicks in COPIES:
        rgb = background(len(out))
        tree = text_box(2, box, WORDS[:2], ink(rgb), "l", fill).replace(
            "</p:spPr>", f"<a:effectLst>{effect}</a:effectLst></p:spPr>")
        steps = [step_ms(c) for c in clicks]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition(steps, body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


# Measured transitions: (name, transition body). Each slide shows a grid of boxes, so the
# geometry of the outgoing and the incoming slide can be read off a frame.
MEASURES = [
    ("blinds-horizontal", '<p:blinds dir="horz"/>'),
    ("blinds-vertical", '<p:blinds dir="vert"/>'),
    ("checker-horizontal", '<p:checker dir="horz"/>'),
    ("checker-vertical", '<p:checker dir="vert"/>'),
    ("zoom-in", '<p:zoom dir="in"/>'),
    ("zoom-out", '<p:zoom dir="out"/>'),
    ("cover-left", '<p:cover dir="l"/>'),
    ("cover-down-right", '<p:cover dir="rd"/>'),
    ("pull-right", '<p:pull dir="r"/>'),
    ("pull-up", '<p:pull dir="u"/>'),
]


# Shaped transitions: (name, transition body), measured between slides of boxes.
SHAPED = [
    ("cover-up", '<p:cover dir="u"/>'),
    ("cover-up-right", '<p:cover dir="ru"/>'),
    ("pull-down-left", '<p:pull dir="ld"/>'),
    ("split-horizontal-out", '<p:split orient="horz" dir="out"/>'),
    ("split-vertical-in", '<p:split orient="vert" dir="in"/>'),
    ("circle", "<p:circle/>"),
    ("diamond", "<p:diamond/>"),
    ("plus", "<p:plus/>"),
    ("wedge", "<p:wedge/>"),
    ("wheel-1", '<p:wheel spokes="1"/>'),
    ("wheel-3", '<p:wheel spokes="3"/>'),
    ("wheel-8", '<p:wheel spokes="8"/>'),
    ("strips-left-up", '<p:strips dir="lu"/>'),
    ("strips-right-down", '<p:strips dir="rd"/>'),
    ("comb-horizontal", '<p:comb dir="horz"/>'),
    ("comb-vertical", '<p:comb dir="vert"/>'),
    ("newsflash", "<p:newsflash/>"),
    ("random-1", "<p:random/>"),
    ("random-2", "<p:random/>"),
    ("random-3", "<p:random/>"),
    ("random-4", "<p:random/>"),
]

# The p14 transitions of PowerPoint 2010 with their default options, each read through
# mc:AlternateContent as PowerPoint writes it.
P14 = [
    ("vortex", '<p14:vortex dir="r"/>'),
    ("switch", '<p14:switch dir="r"/>'),
    ("flip", '<p14:flip dir="r"/>'),
    ("ripple", '<p14:ripple dir="center"/>'),
    ("honeycomb", "<p14:honeycomb/>"),
    ("prism", '<p14:prism dir="l"/>'),
    ("doors", '<p14:doors dir="vert"/>'),
    ("window", '<p14:window dir="vert"/>'),
    ("ferris", '<p14:ferris dir="l"/>'),
    ("gallery", '<p14:gallery dir="l"/>'),
    ("conveyor", '<p14:conveyor dir="l"/>'),
    ("pan", '<p14:pan dir="d"/>'),
    ("glitter", '<p14:glitter dir="l" pattern="diamond"/>'),
    ("warp", '<p14:warp dir="in"/>'),
    ("flythrough", '<p14:flythrough dir="in"/>'),
    ("flash", "<p14:flash/>"),
    ("shred", '<p14:shred pattern="strip" dir="in"/>'),
    ("reveal", '<p14:reveal thruBlk="0" dir="l"/>'),
    ("wheel-reverse", '<p14:wheelReverse spokes="1"/>'),
]

# Their other options, as many as `background` tells apart.
P14_OPTIONS = [
    ("vortex-l", '<p14:vortex dir="l"/>'),
    ("vortex-u", '<p14:vortex dir="u"/>'),
    ("vortex-d", '<p14:vortex dir="d"/>'),
    ("switch-l", '<p14:switch dir="l"/>'),
    ("flip-l", '<p14:flip dir="l"/>'),
    ("ripple-ld", '<p14:ripple dir="ld"/>'),
    ("ripple-ru", '<p14:ripple dir="ru"/>'),
    ("prism-r", '<p14:prism dir="r"/>'),
    ("prism-u", '<p14:prism dir="u"/>'),
    ("prism-content-l", '<p14:prism dir="l" isContent="1"/>'),
    ("prism-inverted-l", '<p14:prism dir="l" isInverted="1"/>'),
    ("prism-both-u", '<p14:prism dir="u" isContent="1" isInverted="1"/>'),
    ("doors-horz", '<p14:doors dir="horz"/>'),
    ("window-horz", '<p14:window dir="horz"/>'),
    ("ferris-r", '<p14:ferris dir="r"/>'),
    ("gallery-r", '<p14:gallery dir="r"/>'),
    ("conveyor-r", '<p14:conveyor dir="r"/>'),
    ("pan-l", '<p14:pan dir="l"/>'),
    ("glitter-r", '<p14:glitter dir="r" pattern="diamond"/>'),
    ("glitter-u", '<p14:glitter dir="u" pattern="diamond"/>'),
    ("glitter-hexagon-l", '<p14:glitter dir="l" pattern="hexagon"/>'),
    ("glitter-hexagon-u", '<p14:glitter dir="u" pattern="hexagon"/>'),
    ("warp-out", '<p14:warp dir="out"/>'),
    ("flythrough-bounce-out", '<p14:flythrough dir="out" hasBounce="1"/>'),
]

# The p15:prstTrans presets of PowerPoint 2013.
PRESETS = [
    (name, f'<p15:prstTrans prst="{name}"/>')
    for name in [
        "fallOver", "drape", "curtains", "wind", "prestige", "fracture", "crush", "peelOff",
        "pageCurlDouble", "pageCurlSingle", "airplane", "origami",
    ]
]
# Each of them once with invX, invY or both, in a way that differs from the preset's own motion.
INVERTED = {"x": ' invX="1"', "y": ' invY="1"', "xy": ' invX="1" invY="1"'}
PRESETS_MIRRORED = [
    (f"{name}-{axes}", f'<p15:prstTrans prst="{name}"{INVERTED[axes]}/>')
    for name, axes in [
        ("fallOver", "y"), ("drape", "xy"), ("curtains", "y"), ("wind", "xy"), ("prestige", "x"),
        ("fracture", "y"), ("crush", "xy"), ("peelOff", "x"), ("pageCurlDouble", "x"),
        ("pageCurlSingle", "x"), ("airplane", "xy"), ("origami", "y"),
    ]
]


def alternate(body, requires):
    """`body`'s transition as PowerPoint writes one of a later version: inside
    mc:AlternateContent, a fade for readers that do not know `requires`."""
    adv = FILTER_GAP_MS
    return (
        f'<mc:AlternateContent><mc:Choice Requires="{requires}"><p:transition spd="slow" advClick="0" '
        f'advTm="{adv}" p14:dur="{TRANSITION_MS}">{body}</p:transition></mc:Choice><mc:Fallback>'
        f'<p:transition spd="slow" advClick="0" advTm="{adv}"><p:fade/></p:transition></mc:Fallback>'
        "</mc:AlternateContent>"
    )


def transition_slides(cases, requires=None):
    """A slide of boxes, then one slide for each transition of `cases` into it."""
    out = []
    for name, body in [("start", "")] + cases:
        rgb = background(len(out))
        if body and requires:
            into = alternate(body, requires)
        else:
            into = transition([], body, FILTER_GAP_MS)
        xml = slide(grid(ink(rgb)), rgb, into)
        out.append((name, rgb, [], TRANSITION_MS if body else None, xml))
    return out


# What the layout under the slides of CUTS states: a push, and the time its slide stays.
ABOVE = '<p:push dir="u"/>'
# (name, the transition the slide states, or None for a slide that states none, over that layout)
CUTS = [
    ("start", "", False),
    ("cut", "<p:cut/>", False),
    ("cut-through-black", '<p:cut thruBlk="1"/>', False),
    ("layouts-push", None, True),
    ("bare-over-layout", "", True),
    ("end", "", False),
]


def cut_slides():
    """The slides of CUTS: a cut takes no time, and a slide that states no transition takes its
    layout's."""
    out = []
    for name, body, _ in CUTS:
        rgb = background(len(out))
        into = "" if body is None else transition([], body, FILTER_GAP_MS)
        lasting = body is None or "thruBlk" in body
        out.append((name, rgb, [], TRANSITION_MS if lasting else None, slide(grid(ink(rgb)), rgb, into)))
    return out


def layout_above():
    """The layout that states ABOVE, holding no shape."""
    return (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<p:sldLayout {NS} preserve="1" userDrawn="1">'
        '<p:cSld name="Pushed"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        "<p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>"
        f"{transition([], ABOVE, FILTER_GAP_MS)}</p:sldLayout>"
    )


def grid(rgb):
    """Nine boxes of colour `rgb` in three rows and three columns."""
    return "".join(
        rect(2 + 3 * r + c, f"box {r} {c}", (90 + 330 * c, 60 + 170 * r, 120, 80), rgb)
        for r in range(3)
        for c in range(3)
    )


def measure_slides():
    out = []
    for name, body in [("start", "")] + MEASURES:
        rgb = background(len(out))
        xml = slide(grid(ink(rgb)), rgb, transition([], body, FILTER_GAP_MS))
        out.append((name, rgb, [], TRANSITION_MS if body else None, xml))
    return out


# Morph slides: pairs of slides, the second entered by a morph of MORPH_MS (option as given), the
# first by a cut, so each morph starts from a still slide of its own. Each shape is
# `(spid, name, box, geometry, fill, line, rotation, text)`: `geometry` a preset name or a list of
# points in the box (a custom geometry), `line` `(width in pt, colour)` or None, `text` a string
# of bold 54 pt Calibri or None.
MORPH_MS = 2000


def morph_transition(option):
    """The morph by `option` (byObject, byWord, byChar)."""
    return f'<p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="{option}"/>'


def morph_shape(spid, name, box, geometry="rect", fill="FFFFFF", line=None, rot=0, text=None, adj=None):
    x, y, w, h = box
    e = 12700
    turn = f' rot="{rot * 60000}"' if rot else ""
    transform = xfrm(x, y, w, h).replace("<a:xfrm>", f"<a:xfrm{turn}>", 1)
    if isinstance(geometry, list):
        cw, ch = round(w * e), round(h * e)
        pts = "".join(
            f'<a:{"moveTo" if i == 0 else "lnTo"}><a:pt x="{round(px * cw)}" y="{round(py * ch)}"/></a:{"moveTo" if i == 0 else "lnTo"}>'
            for i, (px, py) in enumerate(geometry)
        )
        geom = (
            '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
            f'<a:pathLst><a:path w="{cw}" h="{ch}">{pts}<a:close/></a:path></a:pathLst></a:custGeom>'
        )
    else:
        av = f'<a:gd name="adj" fmla="val {adj}"/>' if adj is not None else ""
        geom = f'<a:prstGeom prst="{geometry}"><a:avLst>{av}</a:avLst></a:prstGeom>'
    paint = f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>' if fill else "<a:noFill/>"
    ln = (
        f'<a:ln w="{line[0] * e}"><a:solidFill><a:srgbClr val="{line[1]}"/></a:solidFill></a:ln>'
        if line else "<a:ln><a:noFill/></a:ln>"
    )
    body = ""
    tx = ""
    if text is not None:
        tx = ' txBox="1"'
        body = (
            '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/>'
            '</a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="5400" b="1"><a:solidFill>'
            f'<a:srgbClr val="{text[1]}"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>{text[0]}</a:t>'
            "</a:r></a:p></p:txBody>"
        )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr{tx}/><p:nvPr/></p:nvSpPr>'
        f"<p:spPr>{transform}{geom}{paint}{ln}</p:spPr>{body}</p:sp>"
    )


TRIANGLE = [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]

# (name, option, outgoing shapes, incoming shapes), each shape the keyword arguments of
# morph_shape.
MORPHS = [
    # Position, size, rotation and fill colour of `!!` pairs; a plain name in both slides; a shape
    # only in the outgoing slide and one only in the incoming slide.
    ("morph-frame", "byObject",
     [dict(spid=2, name="!!move", box=(40, 40, 80, 80)),
      dict(spid=3, name="!!grow", box=(40, 170, 80, 80)),
      dict(spid=4, name="!!turn", box=(600, 200, 200, 60), rot=0),
      dict(spid=5, name="!!colour", box=(40, 400, 100, 100), fill="FF0000"),
      dict(spid=6, name="gone", box=(300, 400, 100, 100), fill="000000"),
      dict(spid=7, name="box same", box=(620, 400, 100, 100))],
     [dict(spid=2, name="!!move", box=(840, 40, 80, 80)),
      dict(spid=3, name="!!grow", box=(200, 150, 240, 160)),
      dict(spid=4, name="!!turn", box=(600, 200, 200, 60), rot=300),
      dict(spid=5, name="!!colour", box=(40, 400, 100, 100), fill="0000FF"),
      dict(spid=8, name="new", box=(450, 400, 100, 100)),
      dict(spid=7, name="box same", box=(800, 400, 100, 100))]),
    # Geometry: a rectangle into an ellipse, an adjust value, a line colour, a preset into a
    # custom geometry.
    ("morph-geometry", "byObject",
     [dict(spid=2, name="!!shape", box=(40, 40, 160, 120)),
      dict(spid=3, name="!!adj", box=(260, 40, 160, 120), geometry="roundRect", adj=0),
      dict(spid=4, name="!!line", box=(480, 40, 160, 120), fill=None, line=(12, "FFFFFF")),
      dict(spid=5, name="!!custom", box=(700, 40, 160, 120), geometry="star5")],
     [dict(spid=2, name="!!shape", box=(40, 40, 160, 120), geometry="ellipse"),
      dict(spid=3, name="!!adj", box=(260, 40, 160, 120), geometry="roundRect", adj=50000),
      dict(spid=4, name="!!line", box=(480, 40, 160, 120), fill=None, line=(12, "000000")),
      dict(spid=5, name="!!custom", box=(700, 40, 160, 120), geometry=TRIANGLE)]),
    # Pairs without `!!` names: two ellipses of other names, two text boxes of one text.
    ("morph-content", "byObject",
     [dict(spid=6, name="Oval A", box=(40, 300, 100, 100), geometry="ellipse"),
      dict(spid=9, name="text A", box=(420, 300, 200, 80), fill=None, text=("Hello", None))],
     [dict(spid=7, name="Oval B", box=(240, 300, 100, 100), geometry="ellipse"),
      dict(spid=8, name="text B", box=(640, 400, 200, 80), fill=None, text=("Hello", None))]),
    # Which of two unnamed shapes of one kind pairs with which: a white and a black box whose
    # colours cross over (order and nearness pair them one way, colour the other); two white boxes
    # whose order crosses over (order pairs them one way, nearness the other); and a lone triangle
    # and a lone heart, shapes of kinds the other slide lacks.
    ("morph-order", "byObject",
     [dict(spid=2, name="a", box=(100, 40, 100, 100)),
      dict(spid=3, name="b", box=(700, 40, 100, 100), fill="000000"),
      dict(spid=4, name="c", box=(100, 200, 100, 100)),
      dict(spid=5, name="d", box=(700, 200, 100, 100)),
      dict(spid=6, name="e", box=(100, 380, 120, 120), geometry="triangle")],
     [dict(spid=7, name="f", box=(150, 40, 100, 100), fill="000000"),
      dict(spid=8, name="g", box=(650, 40, 100, 100)),
      dict(spid=9, name="h", box=(650, 200, 100, 100)),
      dict(spid=10, name="i", box=(150, 200, 100, 100)),
      dict(spid=11, name="j", box=(700, 380, 120, 120), geometry="heart")]),
    # Words and letters of a text: the words of a text box reordered, by word; the letters, by
    # letter; the words again by object.
    ("morph-words", "byWord",
     [dict(spid=2, name="!!words", box=(60, 100, 840, 100), fill=None, text=("Alpha Bravo Charlie", None))],
     [dict(spid=2, name="!!words", box=(60, 300, 840, 100), fill=None, text=("Charlie Alpha", None))]),
    ("morph-letters", "byChar",
     [dict(spid=2, name="!!letters", box=(60, 100, 840, 100), fill=None, text=("STAR", None))],
     [dict(spid=2, name="!!letters", box=(60, 300, 840, 100), fill=None, text=("RATS", None))]),
    ("morph-object-text", "byObject",
     [dict(spid=2, name="!!object", box=(60, 100, 840, 100), fill=None, text=("Alpha Bravo", None))],
     [dict(spid=2, name="!!object", box=(60, 300, 840, 100), fill=None, text=("Bravo Alpha", None))]),
]


def morph_tree(shapes, rgb):
    out = ""
    for s in shapes:
        s = dict(s)
        if s.get("text"):
            s["text"] = (s["text"][0], ink(rgb))
        if s.get("line") and s["line"][1] == "FFFFFF":
            s["line"] = (s["line"][0], ink(rgb))
        out += morph_shape(**s)
    return out


def morph_slides():
    return paired_slides(MORPHS)


def paired_slides(morphs):
    """The two slides of each of `morphs`, `(name, option, outgoing, incoming)`, and a closing slide;
    outgoing and incoming are lists of `morph_shape`'s arguments or shape trees."""
    out = []

    def tree(shapes, rgb):
        return shapes if isinstance(shapes, str) else morph_tree(shapes, rgb)

    for name, option, before, after in morphs:
        rgb = background(len(out))
        cut = "<p:cut/>" if out else ""
        out.append((f"{name}-from", rgb, [], 0 if out else None,
                    slide(tree(before, rgb), rgb, transition([], cut, FILTER_GAP_MS))))
        rgb = background(len(out))
        adv = 2 * FILTER_GAP_MS
        body = (
            f'<p:transition spd="slow" advClick="0" advTm="{adv}" p14:dur="{MORPH_MS}">'
            f"{morph_transition(option)}</p:transition>"
        )
        out.append((name, rgb, [], MORPH_MS, slide(tree(after, rgb), rgb, body)))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


# Morphs of pictures: pairs of slides as in MORPHS, each shape a `morph_picture`, a `morph_filled`
# shape or a `morph_shape`. Each image is 240 by 160 px of four quarters inside a white rim, so a
# frame reads which part of it stands where and how the images mix.
IMAGES = {
    "one.png": ((0xE0, 0x20, 0x20), (0xF0, 0xD0, 0x20), (0x20, 0xA0, 0x40), (0x20, 0x40, 0xE0)),
    "two.png": ((0x20, 0xD0, 0xE0), (0xD0, 0x20, 0xD0), (0xF0, 0x80, 0x10), (0x10, 0x10, 0x10)),
}


def quarters(colours):
    """A 240 by 160 px picture: the four `colours` in its quarters, inside a white rim of 10 px."""
    def pixel(x, y):
        if not (10 <= x < 230 and 10 <= y < 150):
            return (255, 255, 255)
        return colours[(y >= 80) * 2 + (x >= 120)]

    return png(240, 160, pixel)


def blip_fill(tag, image, crop, alpha):
    """A picture fill of `image`, cropped by `crop` (left, top, right, bottom in percent) and
    `alpha` percent opaque."""
    rel = f"rIdImage{sorted(IMAGES).index(image)}"
    opacity = f'<a:alphaModFix amt="{alpha * 1000}"/>' if alpha is not None else ""
    left, top, right, bottom = (round(c * 1000) for c in crop)
    source = f'<a:srcRect l="{left}" t="{top}" r="{right}" b="{bottom}"/>' if any(crop) else ""
    return (
        f'<{tag}><a:blip r:embed="{rel}">{opacity}</a:blip>{source}<a:stretch><a:fillRect/></a:stretch></{tag}>'
    )


def turned(box, rot):
    """The transform of `box` turned by `rot` degrees."""
    return xfrm(*box).replace("<a:xfrm>", f'<a:xfrm rot="{rot * 60000}">', 1) if rot else xfrm(*box)


def outlined(line):
    """The line `(width in pt, colour)`, or none stated."""
    return (
        f'<a:ln w="{line[0] * 12700}"><a:solidFill><a:srgbClr val="{line[1]}"/></a:solidFill></a:ln>' if line else ""
    )


def morph_picture(spid, name, box, image, crop=(0, 0, 0, 0), geometry="rect", rot=0, line=None, alpha=None):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'{blip_fill("p:blipFill", image, crop, alpha)}<p:spPr>{turned(box, rot)}'
        f'<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{outlined(line)}</p:spPr></p:pic>'
    )


def morph_filled(spid, name, box, image, crop=(0, 0, 0, 0), geometry="rect", rot=0, line=None, alpha=None):
    """A shape filled with a picture."""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{turned(box, rot)}<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>'
        f'{blip_fill("a:blipFill", image, crop, alpha)}{outlined(line) or "<a:ln><a:noFill/></a:ln>"}</p:spPr></p:sp>'
    )


# (name, outgoing shapes, incoming shapes), each `(maker, its keyword arguments)`.
PICTURE_MORPHS = [
    # Pictures only their image pairs, two that swap places; and one of a name in both slides that
    # moves, grows and turns.
    ("morph-pictures", [
        (morph_picture, dict(spid=2, name="Picture 2", box=(60, 40, 180, 120), image="one.png")),
        (morph_picture, dict(spid=3, name="Picture 3", box=(700, 40, 180, 120), image="two.png")),
        (morph_picture, dict(spid=4, name="!!turn", box=(60, 300, 180, 120), image="one.png")),
    ], [
        (morph_picture, dict(spid=5, name="Picture 5", box=(60, 40, 180, 120), image="two.png")),
        (morph_picture, dict(spid=6, name="Picture 6", box=(700, 40, 180, 120), image="one.png")),
        (morph_picture, dict(spid=4, name="!!turn", box=(540, 250, 300, 200), image="one.png", rot=40)),
    ]),
    # The crop: into the upper left quarter in one place, out of it while the box grows, and
    # across the image.
    ("morph-crops", [
        (morph_picture, dict(spid=2, name="!!in", box=(60, 40, 240, 160), image="one.png")),
        (morph_picture, dict(spid=3, name="!!out", box=(400, 40, 120, 80), image="one.png", crop=(0, 0, 50, 50))),
        (morph_picture, dict(spid=4, name="!!across", box=(60, 300, 240, 160), image="two.png",
                             crop=(0, 25, 50, 25))),
    ], [
        (morph_picture, dict(spid=2, name="!!in", box=(60, 40, 240, 160), image="one.png", crop=(0, 0, 50, 50))),
        (morph_picture, dict(spid=3, name="!!out", box=(400, 40, 480, 320), image="one.png")),
        (morph_picture, dict(spid=4, name="!!across", box=(60, 300, 240, 160), image="two.png",
                             crop=(50, 25, 0, 25))),
    ]),
    # One image into another in one place; a picture into a shape and a shape into a picture; the
    # opacity of a picture.
    ("morph-images", [
        (morph_picture, dict(spid=2, name="!!image", box=(60, 40, 240, 160), image="one.png")),
        (morph_picture, dict(spid=3, name="!!shape", box=(400, 40, 180, 120), image="one.png")),
        (morph_shape, dict(spid=4, name="!!picture", box=(700, 40, 180, 120), fill="C04010")),
        (morph_picture, dict(spid=5, name="!!clear", box=(60, 300, 240, 160), image="two.png")),
    ], [
        (morph_picture, dict(spid=2, name="!!image", box=(60, 40, 240, 160), image="two.png")),
        (morph_shape, dict(spid=3, name="!!shape", box=(400, 40, 180, 120), fill="1060C0")),
        (morph_picture, dict(spid=4, name="!!picture", box=(700, 40, 180, 120), image="two.png")),
        (morph_picture, dict(spid=5, name="!!clear", box=(500, 300, 240, 160), image="two.png", alpha=40)),
    ]),
    # The frame around a picture: its geometry, its line; and shapes filled with a picture, one
    # moved, one whose image changes.
    ("morph-frames", [
        (morph_picture, dict(spid=2, name="!!round", box=(60, 40, 240, 160), image="one.png")),
        (morph_picture, dict(spid=3, name="!!line", box=(400, 40, 180, 120), image="two.png", line=(4, "FFFFFF"))),
        (morph_filled, dict(spid=4, name="!!filled", box=(60, 300, 180, 120), image="one.png")),
        (morph_filled, dict(spid=5, name="!!refilled", box=(700, 40, 180, 120), image="one.png")),
    ], [
        (morph_picture, dict(spid=2, name="!!round", box=(60, 40, 240, 160), image="one.png", geometry="ellipse")),
        (morph_picture, dict(spid=3, name="!!line", box=(400, 40, 180, 120), image="two.png", line=(12, "000000"))),
        (morph_filled, dict(spid=4, name="!!filled", box=(500, 280, 300, 200), image="one.png")),
        (morph_filled, dict(spid=5, name="!!refilled", box=(700, 40, 180, 120), image="two.png")),
    ]),
]


def morph_picture_slides():
    """The slides of PICTURE_MORPHS, the relationships they share and the media those name."""
    names = sorted(IMAGES)
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
        *((f"rIdImage{i}", IMAGE_REL, f"../media/{name}") for i, name in enumerate(names)),
    )
    cases = paired_slides([
        (name, "byObject", *("".join(make(**args) for make, args in shapes) for shapes in (before, after)))
        for name, before, after in PICTURE_MORPHS
    ])
    return cases, rels, {name: quarters(IMAGES[name]) for name in names}


# The trigger slide of the slide-show deck: box 2 fades in on the first click, box 3 is the
# trigger, and a click on it turns box 4, twice as wide as it is tall, by a quarter turn.
TRIGGER = (420, 400, 120, 80)
TURNED = (600, 210, 240, 120)


def turn(ids, spid, degrees, ms):
    """A turn of shape `spid` by `degrees` over `ms`, steady (an emphasis spin's behaviour)."""
    return (
        f'<p:animRot by="{round(degrees * 60000)}"><p:cBhvr><p:cTn id="{ids()}" dur="{ms}" fill="hold"/>'
        f"{target(spid)}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
    )


def trigger_sequence(ids, shape, clicks):
    """A trigger sequence on a click on `shape`, one click per entry of `clicks` (each its effect's
    behaviours), as PowerPoint writes it."""
    seq_id = ids()
    body = ""
    for behaviours in clicks:
        par_id, group_id, effect_id = ids(), ids(), ids()
        body += (
            f'<p:par><p:cTn id="{par_id}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
            f'<p:childTnLst><p:par><p:cTn id="{group_id}" fill="hold"><p:stCondLst><p:cond delay="0"/>'
            f'</p:stCondLst><p:childTnLst><p:par><p:cTn id="{effect_id}" presetID="8" presetClass="emph" '
            'presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
            f"<p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"
            "</p:childTnLst></p:cTn></p:par>"
        )
    return (
        f'<p:seq concurrent="1" nextAc="seek"><p:cTn id="{seq_id}" restart="whenNotActive" fill="hold" '
        'evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0">'
        f'{target(shape)}</p:cond></p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync>'
        f"<p:childTnLst>{body}</p:childTnLst></p:cTn><p:nextCondLst><p:cond evt=\"onClick\" delay=\"0\">"
        f"{target(shape)}</p:cond></p:nextCondLst></p:seq>"
    )


def with_triggers(main, sequences):
    """The timing tree `main` (from `timing`) with the trigger `sequences` beside its main sequence."""
    return main.replace("</p:seq></p:childTnLst>", "</p:seq>" + sequences + "</p:childTnLst>", 1)


def trigger_timing():
    """A main sequence of one click (fade box 2 in) and a trigger sequence on box 3 of one click
    (box 4 turns by a quarter turn), as PowerPoint writes them."""
    main = timing([click((fade, 2))])
    ids = Ids()
    ids.n = 200
    return with_triggers(main, trigger_sequence(ids, 3, [turn(ids, 4, 90, STEP_MS)]))


def show_slides():
    """The slide-show deck: the trigger slide, then a still slide the show moves on to."""
    rgb = background(0)
    tree = rect(2, "box 2", LEFT, "FFFFFF") + rect(3, "trigger", TRIGGER, "000000") + rect(4, "box 4", TURNED, "000000")
    first = slide(tree, rgb, "", trigger_timing())
    rgb2 = background(1)
    second = slide(rect(2, "box", MIDDLE, "FFFFFF"), rgb2, "")
    press = {"do": "click", "shape": list(TRIGGER), "spid": "3"}
    script = [
        {"do": "shot"},
        {"do": "right"},
        {"do": "wait", "s": 2.5},
        {"do": "shot"},
        press,
        {"do": "wait", "s": 4.0},
        {"do": "shot"},
        # A second click past the sequence's last click.
        press,
        {"do": "wait", "s": 4.0},
        {"do": "shot"},
    ]
    return [
        ("trigger", rgb, [step_ms(click((fade, 2)))], None, first, script),
        ("after", rgb2, [], None, second),
    ]


# The triggers deck: on each slide a trigger shape (TRIGGER) whose clicks turn box 4 and a main
# click step that turns box 2, each turn 60 degrees over TURN_MS at a steady rate, so a picture
# taken while they turn tells from the boxes' angles which of two rules PowerPoint follows.
TURN_MS = 4000
TURN_DEG = 60
TURN_LEFT = (130, 150, 240, 120)
TURN_RIGHT = (590, 150, 240, 120)


def trigger_slides():
    """The triggers deck: a trigger clicked again while it plays, with a click left and with none,
    a trigger clicked while the main step plays, and the main step started while a trigger plays."""
    press = {"do": "click", "shape": list(TRIGGER), "spid": "3"}
    one = lambda ids: [turn(ids, 4, TURN_DEG, TURN_MS)]
    two = lambda ids: [turn(ids, 4, TURN_DEG, TURN_MS), turn(ids, 4, TURN_DEG, TURN_MS)]

    def tree():
        return (
            rect(2, "main box", TURN_LEFT, "000000")
            + rect(3, "trigger", TRIGGER, "FFFFFF")
            + rect(4, "trigger box", TURN_RIGHT, "000000")
        )

    def timing_of(clicks_of, main):
        ids = Ids()
        ids.n = 200
        base = timing([click((lambda i, s: (8, "emph", 0, turn(i, s, TURN_DEG, TURN_MS), ""), 2))]) if main else (
            '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
            "<p:childTnLst></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
        )
        seq = trigger_sequence(ids, 3, clicks_of(ids))
        if main:
            return with_triggers(base, seq)
        return base.replace("<p:childTnLst></p:childTnLst>", f"<p:childTnLst>{seq}</p:childTnLst>")

    # Each script waits one second between its two inputs and takes a picture one second after
    # the second, while both turns run, and another once everything has settled.
    def script(first, second):
        wait = {"do": "wait", "s": 1.0}
        return [first, wait, second, wait, {"do": "shot"}, {"do": "wait", "s": 6.0}, {"do": "shot"}]

    right = {"do": "right"}
    cases = [
        # A trigger of two clicks clicked twice while its first click plays.
        ("trigger-again-next", two, False, script(press, press)),
        # A trigger of one click clicked again while it plays.
        ("trigger-again-last", one, False, script(press, press)),
        # A trigger clicked while the main click step plays.
        ("trigger-over-main", one, True, script(right, press)),
        # The main click step started while a trigger plays.
        ("main-over-trigger", one, True, script(press, right)),
    ]
    out = []
    for name, clicks_of, main, script in cases:
        rgb = background(len(out))
        steps = [TURN_MS] if main else []
        out.append((name, rgb, steps, None, slide(tree(), rgb, "", timing_of(clicks_of, main)), script))
    return out


# The pointer slide of the slide-show deck: three trigger shapes in the top row whose sequences
# start on the pointer moving onto the first (onMouseOver), off the second (onMouseOut) and on a
# double click on the third (onDblClick); each turns the black box below it by a quarter turn.
POINTER_SOURCES = [(120, 80, 160, 120), (400, 80, 160, 120), (680, 80, 160, 120)]
POINTER_TURNED = [(110, 330, 180, 90), (390, 330, 180, 90), (670, 330, 180, 90)]
POINTER_EVENTS = ["onMouseOver", "onMouseOut", "onDblClick"]


def pointer_timing():
    """Three trigger sequences of one effect each, a quarter turn of a box, started by the pointer
    events of POINTER_EVENTS on the boxes above them."""
    seqs = ""
    n = 10
    for k, evt in enumerate(POINTER_EVENTS):
        source, turned = 2 + k, 5 + k
        ids = [n + i for i in range(5)]
        n += 10
        behaviours = (
            f'<p:animRot by="5400000"><p:cBhvr><p:cTn id="{ids[4]}" dur="{STEP_MS}" fill="hold"/>{target(turned)}'
            "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
        )
        cond = f'<p:cond evt="{evt}" delay="0">{target(source)}</p:cond>'
        seqs += (
            f'<p:seq concurrent="1" nextAc="seek"><p:cTn id="{ids[0]}" restart="whenNotActive" fill="hold" '
            f'evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{cond}</p:stCondLst>'
            '<p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync>'
            f'<p:childTnLst><p:par><p:cTn id="{ids[1]}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
            f'<p:childTnLst><p:par><p:cTn id="{ids[2]}" fill="hold"><p:stCondLst><p:cond delay="0"/>'
            f'</p:stCondLst><p:childTnLst><p:par><p:cTn id="{ids[3]}" presetID="8" presetClass="emph" '
            'presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
            f"<p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"
            "</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>"
            f"<p:nextCondLst>{cond}</p:nextCondLst></p:seq>"
        )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        f"<p:childTnLst>{seqs}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )


def pointer_slides():
    """The pointer deck: the pointer slide, then a still slide a click moves the show on to."""
    rgb = background(0)
    tree = "".join(rect(2 + k, f"source {k}", b, "FFFFFF") for k, b in enumerate(POINTER_SOURCES))
    tree += "".join(rect(5 + k, f"turned {k}", b, "000000") for k, b in enumerate(POINTER_TURNED))
    rgb2 = background(1)
    return [
        ("pointer", rgb, [], None, slide(tree, rgb, "", pointer_timing())),
        ("after", rgb2, [], None, slide(rect(2, "box", MIDDLE, "FFFFFF"), rgb2, "")),
    ]
# Colour and text format effects (`--colours`): PowerPoint 16.114's own emphasis presets as its
# `add effect` writes them (testing/powerpoint-probes/animation-xml), lasting STEP_MS, and fill
# colour changes between two colours far apart in hue, through RGB and through HSL either way.
def target_colour(rgb):
    return f'<a:srgbClr val="{rgb}"/>'


def animclr(ids, spid, attr, space, way="cw", to=None, by=None, text=False):
    """A `p:animClr` of `attr` through `space`, to the colour `to` (an `a:srgbClr`) or by the
    HSL offsets `by` (hue in 60000ths of a degree, saturation and lightness in 100000ths)."""
    override = ' override="childStyle"' if text else ""
    value = f"<p:to>{to}</p:to>" if to else '<p:by><p:hsl h="{}" s="{}" l="{}"/></p:by>'.format(*by)
    direction = f' dir="{way}"' if way else ""
    return (
        f'<p:animClr clrSpc="{space}"{direction}><p:cBhvr{override}><p:cTn id="{ids()}" dur="{STEP_MS}" '
        f'fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr>'
        f"{value}</p:animClr>"
    )


def set_value(ids, spid, attr, value, text=False, dur=STEP_MS):
    """A `p:set` of `attr` to `value` (a `p:strVal` or `p:clrVal`) held after its `dur`."""
    override = ' override="childStyle"' if text else ""
    return (
        f'<p:set><p:cBhvr{override}><p:cTn id="{ids()}" dur="{dur}" fill="hold"/>{target(spid)}'
        f"<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:to>{value}</p:to></p:set>"
    )


def fill_colour(space, way, to):
    """「채우기 색」 (presetID 1) to `to` through `space`, the fill made solid and shown."""

    def effect(ids, spid):
        return 1, "emph", 2, (
            animclr(ids, spid, "fillcolor", space, way, to=target_colour(to))
            + set_value(ids, spid, "fill.type", sv("solid"))
            + set_value(ids, spid, "fill.on", sv("true"))
        ), ""

    return effect


def font_colour(to):
    """「글꼴 색」 (presetID 3)."""

    def effect(ids, spid):
        return 3, "emph", 2, animclr(ids, spid, "style.color", "rgb", to=target_colour(to), text=True), ""

    return effect


def line_colour(to):
    """「선 색」 (presetID 7), the line shown."""

    def effect(ids, spid):
        return 7, "emph", 2, (
            animclr(ids, spid, "stroke.color", "rgb", to=target_colour(to))
            + set_value(ids, spid, "stroke.on", sv("true"))
        ), ""

    return effect


def hsl_by(preset, by):
    """「보색」 (21), 「보색 2」 (22), 「대비 색」 (23), 「어둡게」 (24), 「밝게」 (30), 「채도 낮추기」 (25):
    the text, the fill and the line offset by `by` in HSL, the fill made solid."""

    def effect(ids, spid):
        return preset, "emph", 0, (
            animclr(ids, spid, "style.color", "hsl", by=by, text=True)
            + animclr(ids, spid, "fillcolor", "hsl", by=by)
            + animclr(ids, spid, "stroke.color", "hsl", by=by)
            + set_value(ids, spid, "fill.type", sv("solid"))
        ), ""

    return effect


def bold_flash(ids, spid):
    """「굵게 깜박이기」 (presetID 10): bold from half the play to six tenths of it."""
    keys = "".join(
        f'<p:tav tm="{tm}"><p:val>{sv(v)}</p:val></p:tav>'
        for tm, v in ((0, "normal"), (50000, "bold"), (60000, "normal"), (100000, "normal"))
    )
    return 10, "emph", 0, (
        f'<p:anim calcmode="discrete" valueType="str"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" '
        f'dur="{STEP_MS}" fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.fontWeight</p:attrName>'
        f"</p:attrNameLst></p:cBhvr><p:tavLst>{keys}</p:tavLst></p:anim>"
    ), ""


def font_size(ids, spid):
    """「글꼴 크기」 (presetID 4): the text's size to 1.5 times its own."""
    return 4, "emph", 2, (
        f'<p:anim to="1.5" calcmode="lin" valueType="num"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" '
        f'dur="{STEP_MS}" fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.fontSize</p:attrName>'
        "</p:attrNameLst></p:cBhvr></p:anim>"
    ), ""


def style_emphasis(ids, spid):
    """「스타일 강조」 (presetID 31): the text coloured, italic, bold and underlined at once."""
    return 31, "emph", 0, (
        set_value(ids, spid, "style.color", f"<p:clrVal>{target_colour('FFFF00')}</p:clrVal>", True)
        + set_value(ids, spid, "style.fontStyle", sv("italic"), True)
        + set_value(ids, spid, "style.fontWeight", sv("bold"))
        + set_value(ids, spid, "style.textDecorationUnderline", sv("true"))
    ), ""


# The offsets PowerPoint 16.114 writes for each preset (testing/powerpoint-probes/animation-xml).
COMPLEMENTARY = (7200000, 0, 0)
COMPLEMENTARY_2 = (-7200000, 0, 0)
CONTRASTING = (10842353, 0, 0)
DARKEN = (0, -12549, -25098)
LIGHTEN = (0, 12549, 25098)
DESATURATE = (0, -70588, 0)


def colour_shape(spid, box, fill, line, text, rgb):
    """A rectangle filled `fill` (or unfilled for None), outlined 12 pt `line` (or none), holding
    `text` in bold 66 pt Calibri of colour `rgb`."""
    paint = f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>' if fill else "<a:noFill/>"
    stroke = (
        f'<a:ln w="152400"><a:solidFill><a:srgbClr val="{line}"/></a:solidFill></a:ln>'
        if line
        else "<a:ln><a:noFill/></a:ln>"
    )
    body = (
        f'<a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="6600" b="0"><a:solidFill><a:srgbClr val="{rgb}"/>'
        f'</a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
        if text
        else '<a:p><a:endParaRPr lang="en-US"/></a:p>'
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="shape {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{paint}{stroke}</p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" anchor="ctr"><a:noAutofit/></a:bodyPr><a:lstStyle/>'
        f"{body}</p:txBody></p:sp>"
    )


COLOUR_BOX = (180, 120, 600, 300)
# A small box fading in over the whole step beside an effect whose value changes at a moment, so
# the reference tool reads the step's start from the fade's first change.
MARKER_BOX = (40, 440, 60, 60)
# Colour slides: (name, (fill, line, text, text colour), effect, whether a marker fades in beside
# it). The hue turns leave the text out: saturated text on a saturated fill keeps the movie's
# compression noise above the reference tool's still threshold.
COLOURS = [
    ("fill-rgb", ("0000FF", None, None, None), fill_colour("rgb", "cw", "FFFF00"), False),
    ("fill-hsl-cw", ("0000FF", None, None, None), fill_colour("hsl", "cw", "FFFF00"), False),
    ("fill-hsl-ccw", ("0000FF", None, None, None), fill_colour("hsl", "ccw", "FFFF00"), False),
    ("fill-hsl-grey", ("C00000", None, None, None), fill_colour("hsl", "cw", "A6A6A6"), False),
    ("fill-unfilled", (None, "000000", None, None), fill_colour("rgb", "cw", "FFFF00"), False),
    ("font-colour", (None, None, "Alpha 가나", "0000FF"), font_colour("FFFF00"), False),
    ("line-colour", (None, "0000FF", None, None), line_colour("FFFF00"), False),
    ("complementary", ("4472C4", "C00000", None, None), hsl_by(21, COMPLEMENTARY), False),
    ("complementary-2", ("4472C4", "C00000", None, None), hsl_by(22, COMPLEMENTARY_2), False),
    ("contrasting", ("4472C4", "C00000", None, None), hsl_by(23, CONTRASTING), False),
    ("darken", ("4472C4", "70AD47", "Alpha 가나", "FFC000"), hsl_by(24, DARKEN), False),
    ("lighten", ("4472C4", "70AD47", "Alpha 가나", "C00000"), hsl_by(30, LIGHTEN), False),
    ("desaturate", ("4472C4", "70AD47", "Alpha 가나", "FFC000"), hsl_by(25, DESATURATE), False),
    ("bold-flash", (None, None, "Alpha 가나", "000000"), bold_flash, True),
    ("font-size", (None, None, "Alpha 가나", "000000"), font_size, False),
    ("style-emphasis", (None, None, "Alpha 가나", "000000"), style_emphasis, True),
]


def fill_by(by, way):
    """The fill offset by `by` in HSL, turning `way` (`None` states no `dir`)."""

    def effect(ids, spid):
        return 21, "emph", 0, (
            animclr(ids, spid, "fillcolor", "hsl", way, by=by)
            + set_value(ids, spid, "fill.type", sv("solid"))
        ), ""

    return effect


# Colour direction slides (`--directions`): how `dir` and the sign of a hue offset turn the hue,
# how `dir="ccw"` plays an RGB change, and a change between two colours of one hue, which
# turns a whole turn. Each fill starts red so the hue a frame shows names the way it turns.
DIRECTIONS = [
    ("rgb-ccw", ("0000FF", None, None, None), fill_colour("rgb", "ccw", "FFFF00"), False),
    ("by-plus-ccw", ("FF0000", None, None, None), fill_by(COMPLEMENTARY, "ccw"), False),
    ("by-minus-unstated", ("FF0000", None, None, None), fill_by(COMPLEMENTARY_2, None), False),
    ("same-hue-cw", ("FF0000", None, None, None), fill_colour("hsl", "cw", "800000"), False),
    ("same-hue-ccw", ("FF0000", None, None, None), fill_colour("hsl", "ccw", "800000"), False),
]


def direction_slides():
    return colour_slides(DIRECTIONS)


def colour_slides(cases=None):
    cases = COLOURS if cases is None else cases
    out = []
    for name, (fill, line, text, rgb), effect, marked in cases:
        background_rgb = background(len(out))
        tree = colour_shape(2, COLOUR_BOX, fill, line, text, rgb)
        if marked:
            tree += rect(3, "marker", MARKER_BOX, ink(background_rgb))
            clicks = [click((effect, 2), (fade, 3))]
        else:
            clicks = [click((effect, 2))]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, background_rgb, transition([STEP_MS], body, FILTER_GAP_MS), timing(clicks))
        out.append((name, background_rgb, [STEP_MS], TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


# Text unit effects (`--units`): effects played over a shape's text word by word or letter by
# letter (`p:iterate`), as PowerPoint 16.114's animation pane writes them when an effect is set
# to play 「단어별로」 or 「문자별로」 (testing/powerpoint-probes/animation-xml).
UNIT_MS = 600


def iterate(kind, pct=None, ms=None, backwards=False):
    """The `p:iterate` of an effect: by word (`wd`) or letter (`lt`), each unit starting `pct`
    percent of the effect's length (`p:tmPct`, in 1000ths of a percent) or `ms` (`p:tmAbs`) after
    the one before it."""
    back = ' backwards="1"' if backwards else ""
    gap = f'<p:tmPct val="{pct}"/>' if pct is not None else f'<p:tmAbs val="{ms}"/>'
    return f'<p:iterate type="{kind}"{back}>{gap}</p:iterate>'


def unit_fade(kind, pct=None, ms=None, backwards=False):
    """「페이드」 (presetID 10) played unit by unit, each unit fading in over UNIT_MS."""

    def effect(ids, spid):
        return 10, "entr", 0, (
            visibility(ids, spid, "visible")
            + f'<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{ids()}" dur="{UNIT_MS}"/>'
            f"{target(spid)}</p:cBhvr></p:animEffect>"
        ), "", iterate(kind, pct, ms, backwards)

    return effect


def unit_appear(kind, ms):
    """「나타내기」 (presetID 1) played unit by unit, `ms` apart."""

    def effect(ids, spid):
        return 1, "entr", 0, visibility(ids, spid, "visible"), "", iterate(kind, ms=ms)

    return effect


def unit_fly(kind, pct):
    """「날아오기」 from the bottom (presetID 2) played unit by unit."""

    def effect(ids, spid):
        return 2, "entr", 4, (
            visibility(ids, spid, "visible")
            + anim_for(ids, spid, "ppt_x", sv("#ppt_x"), sv("#ppt_x"))
            + anim_for(ids, spid, "ppt_y", sv("1+#ppt_h/2"), sv("#ppt_y"))
        ), "", iterate(kind, pct)

    return effect


def anim_for(ids, spid, attr, start, end):
    return (
        f'<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{ids()}" dur="{UNIT_MS}" '
        f'fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr>'
        f'<p:tavLst><p:tav tm="0"><p:val>{start}</p:val></p:tav><p:tav tm="100000"><p:val>{end}</p:val></p:tav>'
        "</p:tavLst></p:anim>"
    )


def unit_colour(kind, pct):
    """「글꼴 색」 (presetID 3) played unit by unit."""

    def effect(ids, spid):
        return 3, "emph", 2, (
            f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" dur="{UNIT_MS}" '
            f'fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst>'
            f'</p:cBhvr><p:to>{target_colour("FF0000")}</p:to></p:animClr>'
        ), "", iterate(kind, pct)

    return effect


def unit_text(spid, box, paragraphs, rgb):
    """A shape holding `paragraphs`, each `(text, language)` its own paragraph in 48 pt Calibri
    of colour `rgb`, left aligned."""
    body = "".join(
        f'<a:p><a:r><a:rPr lang="{lang}" sz="4800"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'
        f'<a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
        for text, lang in paragraphs
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="text {spid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln>'
        '</p:spPr><p:txBody><a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/>'
        f"{body}</p:txBody></p:sp>"
    )


LATIN = [("Alpha bravo, charlie-delta. Echo", "en-US")]
TWO_LATIN = [("Alpha bravo", "en-US"), ("charlie delta", "en-US")]
CJK = [("가나다 라마 바사", "ko-KR"), ("かなカナ ひらがな", "ja-JP"), ("漢字 中文 字", "zh-CN")]


def halfway(a, b):
    """The colour halfway between `a` and `b`: text whose edges change the frame by half as much,
    so the movie's compression noise on them stays under the reference tool's still threshold."""
    return "".join(f"{(int(a[i:i + 2], 16) + int(b[i:i + 2], 16)) // 2:02X}" for i in (0, 2, 4))


def words_of(text, lang):
    """How many words PowerPoint 16.114 plays `text` by (crates/typeslides-text/src/units.rs):
    in Japanese and Chinese every character but white space, elsewhere each run of letters
    (joined by a hyphen or an apostrophe between two of them) and each mark of punctuation."""
    if lang.split("-")[0] in ("ja", "zh"):
        return sum(1 for c in text if not c.isspace())
    count = 0
    previous = None
    for i, c in enumerate(text):
        if c.isspace():
            kind = None
        elif c.isalnum():
            kind = "letter"
        elif c in "-'" and previous == "letter" and i + 1 < len(text) and text[i + 1].isalnum():
            kind = "letter"
        else:
            kind = "mark"
        if kind is not None and (kind != previous or kind == "mark"):
            count += 1
        previous = kind
    return count


def units_of(paragraphs, kind):
    """How many slots an effect plays over `paragraphs` in, for the plan's step length: PowerPoint
    16.114 gives each word a slot and each break between two paragraphs one more, and each letter
    but white space one (playback-units)."""
    if kind == "wd":
        return sum(words_of(t, lang) for t, lang in paragraphs) + len(paragraphs) - 1
    return sum(len(t.replace(" ", "")) for t, _ in paragraphs)


# Text unit slides: (name, paragraphs, effect maker, kind, gap in ms between unit starts, how long
# one unit plays).
UNITS = [
    ("word-fade", LATIN, lambda: unit_fade("wd", pct=50000), "wd", UNIT_MS // 2, UNIT_MS),
    ("letter-fade", LATIN, lambda: unit_fade("lt", pct=10000), "lt", UNIT_MS // 10, UNIT_MS),
    ("letter-appear", CJK[:1] + LATIN, lambda: unit_appear("lt", 100), "lt", 100, 1),
    ("word-fade-cjk", CJK, lambda: unit_fade("wd", pct=50000), "wd", UNIT_MS // 2, UNIT_MS),
    ("letter-fade-backwards", LATIN, lambda: unit_fade("lt", pct=10000, backwards=True), "lt", UNIT_MS // 10, UNIT_MS),
    ("word-fly", TWO_LATIN, lambda: unit_fly("wd", 50000), "wd", UNIT_MS // 2, UNIT_MS),
    ("word-colour", TWO_LATIN, lambda: unit_colour("wd", 50000), "wd", UNIT_MS // 2, UNIT_MS),
]

UNIT_BOX = (80, 60, 800, 420)


def unit_slides():
    out = []
    for name, paragraphs, make, kind, gap, one in UNITS:
        rgb = background(len(out))
        tree = unit_text(2, UNIT_BOX, paragraphs, halfway(rgb, ink(rgb)))
        length = (units_of(paragraphs, kind) - 1) * gap + one
        clicks = [click((make(), 2))]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition([length], body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, [length], TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


SLD_TGT = '<p:tgtEl><p:sldTgt/></p:tgtEl>'


def main_sequence(clicks, extra=""):
    """A timing tree whose main sequence holds `clicks`, each a click step written as a list of
    `(delay, makers)` start groups; a maker takes the id counter and returns one effect's
    `p:par`. `extra` follows the time node list (a build list)."""
    ids = Ids()
    body = ""
    for click in clicks:
        click_id = ids()
        groups = ""
        for delay, makers in click:
            group_id = ids()
            effects = "".join(make(ids) for make in makers)
            groups += (
                f'<p:par><p:cTn id="{group_id}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/>'
                f"</p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par>"
            )
        body += (
            f'<p:par><p:cTn id="{click_id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/>'
            f"</p:stCondLst><p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>"
        )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" '
        f'nodeType="mainSeq"><p:childTnLst>{body}</p:childTnLst></p:cTn><p:prevCondLst><p:cond '
        f'evt="onPrev" delay="0">{SLD_TGT}</p:cond></p:prevCondLst><p:nextCondLst>'
        f'<p:cond evt="onNext" delay="0">{SLD_TGT}</p:cond></p:nextCondLst></p:seq>'
        f"</p:childTnLst></p:cTn></p:par></p:tnLst>{extra}</p:timing>"
    )


def effect(make, spid, node_type="clickEffect", attrs="", ends="", sub=None, delay=0):
    """A maker of the effect `make` makes on `spid`, starting `delay` ms into its group: its
    `p:par` with `attrs` on its time node,
    `ends` (a `p:endCondLst` or `p:endSync`) after its start conditions, and the after effect
    `sub(ids, effect id)` returns as its `p:subTnLst`."""

    def maker(ids):
        effect_id = ids()
        preset, cls, subtype, behaviours, extra = make(ids, spid)
        after = f"<p:subTnLst>{sub(ids, effect_id)}</p:subTnLst>" if sub else ""
        return (
            f'<p:par><p:cTn id="{effect_id}" presetID="{preset}" presetClass="{cls}" presetSubtype="{subtype}"'
            f'{extra}{attrs} fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst>'
            f"{ends}<p:childTnLst>{behaviours}</p:childTnLst>{after}</p:cTn></p:par>"
        )

    return maker


def hide_after(rel, spid):
    """The after effect on `spid` PowerPoint writes for 「애니메이션 후 숨기기」 (`rel="sameClick"`, at the
    effect's end) and 「다음 클릭할 때 숨기기」 (`rel="nextClick"`): a hidden visibility in the
    effect's `p:subTnLst`."""

    def sub(ids, effect_id):
        start = (
            f'<p:stCondLst><p:cond evt="end" delay="0"><p:tn val="{effect_id}"/></p:cond></p:stCondLst>'
            if rel == "sameClick"
            else ""
        )
        return (
            f'<p:set><p:cBhvr override="childStyle"><p:cTn dur="1" fill="hold" display="0" masterRel="{rel}" '
            f'afterEffect="1">{start}</p:cTn>{target(spid)}<p:attrNameLst><p:attrName>style.visibility'
            '</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="hidden"/></p:to></p:set>'
        )

    return sub


def spin_for(turn, dur):
    """A spin by `turn` degrees over `dur` ms."""

    def make(ids, spid):
        return 8, "emph", 0, (
            f'<p:animRot by="{turn * 60000}"><p:cBhvr><p:cTn id="{ids()}" dur="{dur}" fill="hold"/>{target(spid)}'
            "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
        ), ""

    return make


def two_spins(first, second):
    """Whole turns of box 2 over `first` ms and of box 3 over `second` ms, in one effect."""

    def make(ids, spid):
        turns = "".join(
            f'<p:animRot by="21600000"><p:cBhvr><p:cTn id="{ids()}" dur="{dur}" fill="hold"/>{target(box)}'
            "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
            for box, dur in ((2, first), (3, second))
        )
        return 8, "emph", 0, turns, ""

    return make


# Timing-tree slides: (name, shapes, clicks as main_sequence takes them, each click's length).
# Every click step ends in a still state the movie shows, its length the time PowerPoint is
# measured to take, and moves until it ends (the time filter slows the fly-in and keeps its length).
# A repeat until the next click is left out: it moves until the click, so its step and the next
# show no still state between them for the reference tool to find.
def tree_slides_spec():
    a, b = (2, LEFT, "FFFFFF"), (3, RIGHT, "000000")
    return [
        ("hide-after", [a, b],
         [[(0, [effect(fade, 2, sub=hide_after("sameClick", 2))])]], [1001]),
        ("hide-on-next-click", [a, b],
         [[(0, [effect(fade, 2, sub=hide_after("nextClick", 2))])], [(0, [effect(fade, 3)])]], [1000, 1000]),
        ("end-after-delay", [a, b],
         [[(0, [effect(spin_for(360, 1000), 2, "clickEffect", ' repeatCount="indefinite"',
                       '<p:endCondLst><p:cond delay="1300"/></p:endCondLst>')])]], [1300]),
        ("end-after-delay-late", [a, b],
         [[(0, [effect(spin_for(360, 1000), 2, "clickEffect", ' repeatCount="indefinite"',
                       '<p:endCondLst><p:cond delay="1300"/></p:endCondLst>', delay=500)])]], [1800]),
        ("end-sync-first", [a, b],
         [[(0, [effect(two_spins(1000, 3000), 2, ends='<p:endSync evt="end" delay="0"><p:rtn val="first"/></p:endSync>')])]],
         [1000]),
        ("time-filter", [a, b],
         [[(0, [effect(fly_in("left"), 2, attrs=' tmFilter="0,0; 0.5,0.2; 1,1"')])]], [1000]),
    ]


def tree_slides():
    out = []
    for name, shapes, clicks, lengths in tree_slides_spec():
        tree = "".join(rect(spid, f"box {spid}", box, rgb) for spid, box, rgb in shapes)
        rgb = background(len(out))
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition(lengths, body, FILTER_GAP_MS), main_sequence(clicks))
        out.append((name, rgb, lengths, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
def chart_frame(spid, box):
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{spid}" name="chart {spid}"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData '
        'uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart '
        'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/></a:graphicData></a:graphic>'
        "</p:graphicFrame>"
    )


def build_list(spid, bld, anim_bg=True):
    """The build list naming the chart in graphic frame `spid`, built `bld`."""
    return (
        f'<p:bldLst><p:bldGraphic spid="{spid}" grpId="0"><p:bldSub><a:bldChart bld="{bld}"'
        f'{"" if anim_bg else " animBg=\"0\""}/></p:bldSub></p:bldGraphic></p:bldLst>'
    )


CHART_BOX = (60, 40, 840, 460)
BG, ALL = -3, -4


def chart_clicks(parts, make=None):
    """One click per part of the chart in frame 2, each the effect `make` (a fade) on it."""
    make = make or appear
    return [[(0, [effect(make, Chart(2, s, c, step), attrs=' grpId="0"')])] for s, c, step in parts]


# Chart build slides: (name, chart kind, chart options, parts built a click each, build type,
# whether the background is built). Every click changes the frame: an area chart built by category
# and a surface chart built by series show nothing more after their first step in PowerPoint
# 16.114 (their areas stay drawn, the surface comes whole), so the reference tool would find no
# still state between those clicks; they are measured in testing/powerpoint-probes/timing-tree.
# So are a column chart without its background built, a line and a scatter chart built by series
# element, an area chart built by series and a pie of pie built by category, whose movies held a still state
# split by a frame-long redraw or a step too small for the reference tool's thumbnails, which
# then miscounts the clicks.
def graphic_slides_spec():
    def by_series(n=3):
        return [(BG, BG, "gridLegend")] + [(s, ALL, "series") for s in range(n)]

    def by_category(n=4):
        return [(BG, BG, "gridLegend")] + [(ALL, c, "category") for c in range(n)]

    def by_series_element(series=2, categories=2):
        return [(BG, BG, "gridLegend")] + [(s, c, "ptInSeries") for s in range(series) for c in range(categories)]

    def by_category_element(series=2, categories=2):
        return [(BG, BG, "gridLegend")] + [(s, c, "ptInCategory") for c in range(categories) for s in range(series)]

    small = {"series": 2, "categories": 2}
    return [
        ("bar-by-series", "bar", {}, by_series(), "series", True),
        ("bar-by-category", "bar", {}, by_category(), "category", True),
        ("bar-by-series-element", "bar", small, by_series_element(), "seriesEl", True),
        ("bar-by-category-element", "bar", small, by_category_element(), "categoryEl", True),
        ("bar-series-by-index", "bar", {"indices": [2, 0, 1]}, by_series(), "series", True),
        ("pie-by-category", "pie", {}, by_category(), "category", True),
        ("line-by-series", "line", {}, by_series(), "series", True),
        ("line-by-category", "line", {}, by_category(), "category", True),
        ("scatter-by-series", "scatter", {}, by_series(), "series", True),
        ("bubble-by-series-element", "bubble", small, by_series_element(), "seriesEl", True),
        ("radar-by-series", "radar", {}, by_series(), "series", True),
        ("stock-by-series", "stock", {}, by_series(), "series", True),
        ("stock-by-category", "stock", {}, by_category(), "category", True),
        ("doughnut-by-series", "doughnut", {"series": 2}, by_series(2), "series", True),
        ("doughnut-by-category", "doughnut", {"series": 2}, by_category(), "category", True),
        ("combo-by-series", "combo", {}, by_series(), "series", True),
        ("combo-by-category", "combo", {}, by_category(), "category", True),
    ]


def graphic_slides():
    out = []
    parts = {}
    for n, (name, kind, options, built, bld, anim_bg) in enumerate(graphic_slides_spec(), 1):
        rgb = background(len(out))
        clicks = chart_clicks(built)
        lengths = [CHART_STEP_MS] * len(clicks)
        body = "<p:fade/>" if out else ""
        xml = slide(chart_frame(2, CHART_BOX), rgb, transition(lengths, body, FILTER_GAP_MS),
                    main_sequence(clicks, build_list(2, bld, anim_bg)))
        part = f"ppt/charts/chart{n}.xml"
        parts[len(out)] = {part: (CHART_TYPE, chart_part(kind, **options).encode())}
        out.append((name, rgb, lengths, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out, parts


DIAGRAM_TYPES = {
    "data": "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml",
    "layout": "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml",
    "quickStyle": "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml",
    "colors": "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml",
    "drawing": "application/vnd.ms-office.drawingml.diagramDrawing+xml",
}
ZERO_ID = "{00000000-0000-0000-0000-000000000000}"


class Diagram:
    """An element of the diagram in graphic frame `spid` (`p:graphicEl`/`a:dgm`): the data model
    point `id`, or the diagram's background."""

    def __init__(self, spid, id=ZERO_ID, background=False):
        self.spid, self.id, self.background = spid, id, background


def diagram_target(part):
    step = ' bldStep="bg"' if part.background else ""
    return (
        f'<p:tgtEl><p:spTgt spid="{part.spid}"><p:graphicEl><a:dgm id="{part.id}"{step}/></p:graphicEl>'
        "</p:spTgt></p:tgtEl>"
    )


def diagram_nodes(data):
    """The data model's nodes as `(id, level)` in document order, level 1 under the document."""
    points = re.findall(r'<dgm:pt modelId="([^"]+)"( type="([^"]+)")?', data)
    nodes = [m for m, _, kind in points if kind in ("", "node")]
    parents = dict(
        (dest, src) for src, dest in re.findall(r'<dgm:cxn [^>]*srcId="([^"]+)" destId="([^"]+)"', data)
    )
    def level(node):
        n, at = 0, node
        while at in parents:
            at = parents[at]
            n += 1
        return n
    return [(node, level(node)) for node in nodes]


# Diagram build slides: (name, slide of the authored deck, build type, how the nodes are grouped
# into clicks): `one` a node a click, `lvlOne` a node a click level by level, `lvlAtOnce` a level
# a click.
DIAGRAMS = [
    ("list-one-by-one", 1, "one"),
    ("list-level-one-by-one", 1, "lvlOne"),
    ("list-level-at-once", 1, "lvlAtOnce"),
    ("process-one-by-one", 2, "one"),
]


def diagram_clicks(nodes, bld):
    if bld == "one":
        groups = [[n] for n, _ in nodes]
    elif bld == "lvlOne":
        groups = [[n] for lvl in sorted({l for _, l in nodes}) for n, l in nodes if l == lvl]
    else:
        groups = [[n for n, l in nodes if l == lvl] for lvl in sorted({l for _, l in nodes})]
    clicks = [[Diagram(2, background=True)]] + [[Diagram(2, n) for n in g] for g in groups]
    return [
        [(0, [effect(appear, part, "clickEffect" if i == 0 else "withEffect", attrs=' grpId="0"')
              for i, part in enumerate(click)])]
        for click in clicks
    ]


def diagram_slides(authored):
    """The diagram build slides over the diagrams of `authored` (the export of
    playback/diagrams/deck.tsx), each diagram's parts copied under its own slide's numbers."""
    zin = zipfile.ZipFile(authored)
    out, parts, rels = [], {}, {}
    for n, (name, source, bld) in enumerate(DIAGRAMS, 1):
        sld = zin.read(f"ppt/slides/slide{source}.xml").decode()
        frame = re.search(r"<p:graphicFrame>.*</p:graphicFrame>", sld, re.S).group()
        frame = re.sub(r'<p:cNvPr id="\d+"', '<p:cNvPr id="2"', frame, count=1)
        frame = frame.replace('name=""', 'name="diagram 2"', 1)
        source_rels = zin.read(f"ppt/slides/_rels/slide{source}.xml.rels").decode()
        own = {}
        for kind in DIAGRAM_TYPES:
            data = zin.read(f"ppt/diagrams/{kind}{source}.xml")
            own[f"ppt/diagrams/{kind}{n}.xml"] = (DIAGRAM_TYPES[kind], data)
        nodes = diagram_nodes(own[f"ppt/diagrams/data{n}.xml"][1].decode())
        clicks = diagram_clicks(nodes, bld)
        rgb = background(len(out))
        lengths = [CHART_STEP_MS] * len(clicks)
        body = "<p:fade/>" if out else ""
        build = f'<p:bldLst><p:bldGraphic spid="2" grpId="0"><p:bldSub><a:bldDgm bld="{bld}"/></p:bldSub></p:bldGraphic></p:bldLst>'
        xml = slide(frame, rgb, transition(lengths, body, FILTER_GAP_MS), main_sequence(clicks, build))
        xml = xml.replace("<p:sld ", '<p:sld xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" ', 1)
        parts[len(out)] = own
        # The slide keeps its diagram's relationships (renumbered to its own parts) and the
        # base deck's layout, nothing else of the authored slide.
        kept = [
            re.sub(r"(diagrams/[a-zA-Z]+)\d+\.xml", rf"\g<1>{n}.xml", r)
            for r in re.findall(r"<Relationship [^>]*/>", source_rels)
            if "/diagram" in r and "slideLayout" not in r
        ]
        layout = f'<Relationship Id="rIdLayout" Type="{LAYOUT_REL}" Target="../slideLayouts/slideLayout1.xml"/>'
        rels[len(out)] = relationships().replace("</Relationships>", layout + "".join(kept) + "</Relationships>")
        out.append((name, rgb, lengths, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out, parts, rels


LAYOUT_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"
MASTER_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster"


def title_placeholder(spid, text=None):
    """A title placeholder `spid`, holding `text` on a slide or none on a layout."""
    body = (
        f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="4400"><a:solidFill>'
        f'<a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>'
        if text else '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></p:txBody>'
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="Title {spid}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        f'<p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr>{xfrm(120, 420, 720, 80)}</p:spPr>{body}</p:sp>'
    )


def animated_layout():
    """A layout holding a box (id 10) and a title placeholder (id 11), both faded in by the
    layout's own timing on its first click."""
    tree = rect(10, "layout box", LEFT, "FFFFFF") + title_placeholder(11)
    timing = main_sequence([[(0, [effect(fade, 10), effect(fade, 11, "withEffect")])]])
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sldLayout {NS} preserve="1"><p:cSld name="animated"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>'
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{timing}</p:sldLayout>"
    )


# Layout timing slides: (name, title text or None, p:sld attributes, the slide's own clicks, the
# length of each click the movie is expected to show: the master's, the layout's, the slide's).
LAYOUT_SLIDES = [
    ("layout-box", None, "", [], [STEP_MS, STEP_MS]),
    ("layout-title", "Title", "", [], [STEP_MS, STEP_MS]),
    ("layout-title-no-master-animation", "Title", ' showMasterPhAnim="0"', [], [STEP_MS, STEP_MS]),
    ("layout-and-own", "Title", "", [[(0, [effect(fade, 3)])]], [STEP_MS, STEP_MS, STEP_MS]),
]


def layout_slides():
    """Slides on a layout that animates a box and the title placeholder, and what they add."""
    out = []
    for name, title, attrs, clicks, lengths in LAYOUT_SLIDES:
        rgb = background(len(out))
        tree = (title_placeholder(2, title) if title else "") + (rect(3, "box 3", RIGHT, "000000") if clicks else "")
        body = "<p:fade/>" if out else ""
        timing = main_sequence(clicks) if clicks else ""
        xml = slide(tree, rgb, transition(lengths, body, FILTER_GAP_MS), timing).replace("<p:sld ", f"<p:sld{attrs} ", 1)
        out.append((name, rgb, lengths, TRANSITION_MS if body else None, xml))
    # The closing slide is on the base layout, and its master's click still plays on it.
    rgb = background(len(out))
    out.append(("end", rgb, [STEP_MS], TRANSITION_MS,
                slide("", rgb, transition([STEP_MS], "<p:fade/>", FILTER_GAP_MS))))
    return out


# Iterated effects with their own timing (`--iterated`): the acceleration and the removal an
# effect's `p:cTn` states with its `p:iterate`, and text format changes played unit by unit, as
# PowerPoint 16.114 writes 「굵게 표시」, 「밑줄」 and 「색이 바뀌며 커지기」 (slowed so each unit's change
# spans frames).
def unit_path(kind, pct):
    """A line motion path to the right by a quarter of the slide, played unit by unit, the effect
    accelerating over its first half and slowing over its second (`accel`, `decel` on the effect's
    `p:cTn`, as PowerPoint writes a motion path)."""

    def effect(ids, spid):
        return 42, "path", 0, (
            f'<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative" ptsTypes="AA">'
            f'<p:cBhvr><p:cTn id="{ids()}" dur="{UNIT_MS}" fill="hold"/>{target(spid)}<p:attrNameLst>'
            "<p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
        ), ' accel="50000" decel="50000"', iterate(kind, pct)

    return effect


def unit_colour_removed(kind, pct):
    """「글꼴 색」 to red played unit by unit, the effect's `p:cTn` stating `fill="remove"`."""

    def effect(ids, spid):
        return 3, "emph", 2, (
            f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" dur="{UNIT_MS}" '
            f'fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst>'
            f'</p:cBhvr><p:to>{target_colour("FF0000")}</p:to></p:animClr>'
        ), ' fill="remove"', iterate(kind, pct)

    return effect


def unit_bold(ids, spid):
    """「굵게 표시」 (presetID 15) letter by letter, 100 ms apart."""
    return 15, "emph", 0, (
        f'<p:set><p:cBhvr override="childStyle"><p:cTn id="{ids()}" dur="indefinite"/>{target(spid)}'
        "<p:attrNameLst><p:attrName>style.fontWeight</p:attrName></p:attrNameLst></p:cBhvr>"
        f"<p:to>{sv('bold')}</p:to></p:set>"
    ), "", iterate("lt", ms=100)


def unit_underline(ids, spid):
    """「밑줄」 (presetID 18) letter by letter, 100 ms apart."""
    return 18, "emph", 0, (
        f'<p:set><p:cBhvr override="childStyle"><p:cTn id="{ids()}" dur="{UNIT_MS}" fill="hold"/>{target(spid)}'
        "<p:attrNameLst><p:attrName>style.textDecorationUnderline</p:attrName></p:attrNameLst></p:cBhvr>"
        f"<p:to>{sv('true')}</p:to></p:set>"
    ), "", iterate("lt", ms=100)


def unit_grow_colour(ids, spid):
    """「색이 바뀌며 커지기」 (presetID 28) letter by letter: red and half as large again."""
    return 28, "emph", 0, (
        f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" dur="{UNIT_MS}" '
        f'fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst>'
        f'</p:cBhvr><p:to>{target_colour("FF0000")}</p:to></p:animClr>'
        f'<p:anim to="1.5" calcmode="lin" valueType="num"><p:cBhvr override="childStyle"><p:cTn id="{ids()}" '
        f'dur="{UNIT_MS}" fill="hold"/>{target(spid)}<p:attrNameLst><p:attrName>style.fontSize</p:attrName>'
        "</p:attrNameLst></p:cBhvr></p:anim>"
    ), "", iterate("lt", pct=50000)


SHORT = [("Alpha bravo", "en-US")]
SHORT_CJK = [("Alpha 가나다", "ko-KR")]

# Iterated slides: (name, paragraphs, effect, kind, gap in ms, how long one unit's change shows in
# ms: 1 for a value set at once, which the movie shows changing at the unit's start).
ITERATED = [
    ("path-by-word", TWO_LATIN, unit_path("wd", 50000), "wd", UNIT_MS // 2, UNIT_MS),
    ("colour-removed-by-word", TWO_LATIN, unit_colour_removed("wd", 50000), "wd", UNIT_MS // 2, UNIT_MS),
    ("bold-by-letter", SHORT_CJK, unit_bold, "lt", 100, 1),
    ("underline-by-letter", SHORT_CJK, unit_underline, "lt", 100, 1),
    ("grow-colour-by-letter", SHORT, unit_grow_colour, "lt", UNIT_MS // 2, UNIT_MS),
]


def iterated_slides():
    out = []
    for name, paragraphs, make, kind, gap, one in ITERATED:
        rgb = background(len(out))
        tree = unit_text(2, UNIT_BOX, paragraphs, halfway(rgb, ink(rgb)))
        length = (units_of(paragraphs, kind) - 1) * gap + one
        clicks = [click((make, 2))]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition([length], body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, [length], TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


# The conditions deck: end conditions and the attributes PowerPoint reads and draws nothing for.
NEXT_CLICK_END = (
    '<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>'
)


def faded_until_next(ids, spid):
    """Half transparent from its click until the next click, then removed."""
    return 9, "emph", 0, (
        f'<p:set><p:cBhvr><p:cTn id="{ids()}" dur="indefinite"/>{target(spid)}<p:attrNameLst>'
        '<p:attrName>style.opacity</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="0.5"/></p:to></p:set>'
    ), ' fill="remove"', NEXT_CLICK_END


def turn_and_grow_first(ids, spid):
    """A quarter turn over half a step and a stretch to 150 % over the step, the effect ended
    with its first child (`p:endSync`, `p:rtn val="first"`): the stretch stops a third through."""
    return 6, "emph", 0, (
        f'<p:animRot by="5400000"><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS // 2}" fill="hold"/>{target(spid)}'
        "<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
        f'<p:animScale><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS * 3 // 2}" fill="hold"/>{target(spid)}</p:cBhvr>'
        '<p:by x="150000" y="150000"/></p:animScale>'
    ), "", '<p:endSync evt="end" delay="0"><p:rtn val="first"/></p:endSync>'


def appear_through_image(ids, spid):
    """Appear, with the `image` filter and its property list beside it, as PowerPoint's
    Transparency emphasis writes the filter."""
    return 1, "entr", 0, visibility(ids, spid, "visible") + (
        f'<p:animEffect filter="image" prLst="opacity: 0.5"><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}"/>'
        f"{target(spid)}</p:cBhvr></p:animEffect>"
    ), ""


def condition_slides():
    cases = [
        ("until-next", rect(2, "box 2", LEFT, "FFFFFF") + rect(3, "box 3", RIGHT, "000000"),
         [click((faded_until_next, 2)), click((fade, 3))], [1, STEP_MS]),
        ("end-first", rect(2, "box 2", MIDDLE, "FFFFFF"), [click((turn_and_grow_first, 2))], [STEP_MS // 2]),
        ("image-filter", rect(2, "box 2", MIDDLE, "FFFFFF"), [click((appear_through_image, 2))], [1]),
    ]
    out = []
    for name, tree, clicks, *lengths in cases:
        rgb = background(len(out))
        # A step whose effect ends otherwise than step_ms counts states its length.
        steps = lengths[0] if lengths else [step_ms(c) for c in clicks]
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition(steps, body, FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out


def motion(path, origin="layout", edit="relative", angle=None, centre=None):
    """A motion path `path` from `origin`, edited `edit`, turned by `angle` (60000ths of a
    degree, `rAng`) about `centre` (`p:rCtr`, thousandths of a per cent of the slide)."""

    def effect(ids, spid):
        turn = f' rAng="{angle}"' if angle is not None else ""
        rctr = f'<p:rCtr x="{centre[0]}" y="{centre[1]}"/>' if centre else ""
        return 0, "path", 0, (
            f'<p:animMotion origin="{origin}" path="{path}" pathEditMode="{edit}"{turn} ptsTypes="AA">'
            f'<p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" fill="hold"/>{target(spid)}<p:attrNameLst>'
            f"<p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr>{rctr}"
            "</p:animMotion>"
        ), ""

    return effect


def grow_contents(zoom):
    """Grow by half again, zooming the contents (`zoomContents`) or not."""

    def effect(ids, spid):
        return 6, "emph", 0, (
            f'<p:animScale zoomContents="{1 if zoom else 0}"><p:cBhvr><p:cTn id="{ids()}" dur="{STEP_MS}" '
            f'fill="hold"/>{target(spid)}</p:cBhvr><p:by x="150000" y="150000"/></p:animScale>'
        ), ""

    return effect


# Motion slides: (name, shapes as tree XML, effect). The box sits at the left middle.
MOTION_BOX = (160, 170, 200, 200)
MOTIONS = [
    ("path", motion("M 0 0 L 0.25 0 E")),
    ("path-angle-90", motion("M 0 0 L 0.25 0 E", angle=5400000, centre=(12500, 0))),
    ("path-angle-45-start", motion("M 0 0 L 0.25 0 E", angle=2700000, centre=(0, 0))),
    ("path-fixed", motion("M 0 0 L 0.25 0 E", edit="fixed")),
    ("parent-origin", motion("M 0 0 L 0.25 0 E", origin="parent")),
    ("parent-origin-middle", motion("M 0.5 0.5 L 0.75 0.5 E", origin="parent")),
    ("text-grow-plain", grow_contents(False)),
    ("text-grow-contents", grow_contents(True)),
]


def motion_slides():
    out = []
    for name, effect in MOTIONS:
        clicks = [click((effect, 2))]
        rgb = background(len(out))
        steps = [step_ms(c) for c in clicks]
        if name.startswith("text"):
            tree = text_box(2, (240, 170, 480, 200), ["Grow"], ink(rgb), "ctr", None)
        else:
            tree = rect(2, "box", MOTION_BOX, ink(rgb))
        xml = slide(tree, rgb, transition(steps, "", FILTER_GAP_MS), timing(clicks))
        out.append((name, rgb, steps, None, xml))
    return out


def leave(to_x, to_y, subtype):
    """Fly Out as PowerPoint writes it: from where the shape stands to `to_x`, `to_y`, then hidden."""

    def effect(ids, spid):
        moved = "".join(
            anim(ids, spid, attr, sv(attr), sv(to), True).replace(' fill="hold"', "")
            for attr, to in (("ppt_x", to_x), ("ppt_y", to_y))
        )
        return 2, "exit", subtype, moved + visibility(ids, spid, "hidden", STEP_MS - 1), ""

    return effect


FLY_LEFT = leave("0-ppt_w/2", "ppt_y", 8)
FLY_RIGHT = leave("1+ppt_w/2", "ppt_y", 2)
FLY_UP = leave("ppt_x", "0-ppt_h/2", 1)
FLY_DOWN = leave("ppt_x", "1+ppt_h/2", 4)


def shrink_out(ids, spid):
    """Zoom leaving as PowerPoint writes it: the size from what it is to nothing, then hidden."""
    zero = '<p:fltVal val="0"/>'
    shrunk = "".join(
        anim(ids, spid, attr, sv(attr), zero, False).replace(' fill="hold"', "") for attr in ("ppt_w", "ppt_h")
    )
    return 23, "exit", 32, shrunk + visibility(ids, spid, "hidden", STEP_MS - 1), ""


def eighth_turn(ids, spid):
    _, cls, subtype, behaviours, extra = spin(ids, spid)
    return 8, cls, subtype, behaviours.replace('by="21600000"', 'by="2700000"'), extra


# Slides of shapes that several effects move: (name, shapes, clicks).
MOVED_BOX = (90, 200, 120, 120)
ACROSS = motion("M 0 0 L 0.3 0 E")
MOVES = [
    ("two-paths", [(2, MOVED_BOX, "FFFFFF")], [click((ACROSS, 2)), click((motion("M 0 0 L 0.5 0.1 E"), 2))]),
    ("two-paths-joined", [(2, MOVED_BOX, "FFFFFF")],
     [click((ACROSS, 2)), click((motion("M 0.3 0 L 0.5 0.2 E"), 2))]),
    ("path-after-path", [(2, MOVED_BOX, "FFFFFF")], [click_then((ACROSS, 2), (motion("M 0 0 L 0.5 0.1 E"), 2))]),
    ("path-fly-out", [(2, MOVED_BOX, "FFFFFF")], [click((ACROSS, 2)), click((FLY_RIGHT, 2))]),
    ("path-fly-down", [(2, MOVED_BOX, "FFFFFF")], [click((motion("M 0 0 L 0.3 0.1 E"), 2)), click((FLY_DOWN, 2))]),
    ("fly-in-path-fly-out", [(2, MOVED_BOX, "FFFFFF")],
     [click((fly_in("left"), 2)), click((ACROSS, 2)), click((FLY_UP, 2))]),
    ("fly-out", [(2, LEFT, "FFFFFF"), (3, MIDDLE, "000000"), (4, RIGHT, "FFFFFF")],
     [click((FLY_LEFT, 2), (FLY_DOWN, 3), (FLY_UP, 4))]),
    ("zoom-out", [(2, LEFT, "FFFFFF"), (3, RIGHT, "000000")], [click((shrink_out, 2)), click((shrink_out, 3))]),
    ("grow-fly-out", [(2, MOVED_BOX, "FFFFFF")], [click((grow, 2)), click((FLY_RIGHT, 2))]),
    ("grow-zoom-out", [(2, MIDDLE, "FFFFFF")], [click((grow, 2)), click((shrink_out, 2))]),
    ("grow-twice", [(2, MIDDLE, "FFFFFF")], [click((grow, 2)), click((grow, 2))]),
    ("turn-twice", [(2, MIDDLE, "FFFFFF")], [click((eighth_turn, 2)), click((half_spin, 2))]),
]


def move_slides():
    out = []
    for name, shapes, clicks in MOVES:
        tree = "".join(rect(spid, f"box {spid}", box, rgb) for spid, box, rgb in shapes)
        rgb = background(len(out))
        steps = [step_ms(c) for c in clicks]
        out.append((name, rgb, steps, None, slide(tree, rgb, transition(steps, "", FILTER_GAP_MS), timing(clicks))))
    return out


# The effects `exits.applescript` gives the two shapes of each slide, in its order. PowerPoint keeps a
# length of its own for the first and for the shimmer, which is an emphasis and not an exit.
EXIT_MS = {"fly-left": 500, "shimmer": 500}
EXITS = [
    ("fly-left", "fly-down"), ("ascend", "descend"), ("peek", "crawl"), ("zoom", "fade-zoom"),
    ("spiral", "boomerang"), ("swivel", "faded-swivel"), ("spinner", "grow-and-turn"),
    ("pinwheel", "center-revolve"), ("credits", "ease-in"), ("light-speed", "rise-up"), ("sling", "stretch"),
    ("stretchy", "swish"), ("whip", "unfold"), ("glide", "expand"), ("flip", "fold"), ("float", "bounce"),
    ("arc-up", "zip"), ("thin-line", "shimmer"),
]


def exit_slides():
    out = []
    for pair in EXITS:
        rgb = background(len(out))
        tree = rect(2, "left box", LEFT, "FFFFFF") + rect(3, "right box", RIGHT, "000000")
        stays = transition([STEP_MS, STEP_MS], "", FILTER_GAP_MS)
        out.append(("-".join(pair), rgb, [EXIT_MS.get(name, STEP_MS) for name in pair], None, slide(tree, rgb, stays)))
    return out


def layout_parts():
    """The base deck's layout with the animated one beside it, and the master listing both and
    fading in a box of its own (id 20) on its first click."""
    zin = zipfile.ZipFile(BASE)
    master_timing = main_sequence([[(0, [effect(fade, 20)])]])
    master = zin.read("ppt/slideMasters/slideMaster1.xml").decode().replace(
        "</p:sldLayoutIdLst>", '<p:sldLayoutId id="2147483650" r:id="rIdAnimated"/></p:sldLayoutIdLst>'
    ).replace("</p:spTree>", rect(20, "master box", (640, 400, 200, 100), "000000") + "</p:spTree>", 1
    ).replace("<p:txStyles>", master_timing + "<p:txStyles>", 1)
    master_rels = zin.read("ppt/slideMasters/_rels/slideMaster1.xml.rels").decode().replace(
        "</Relationships>", f'<Relationship Id="rIdAnimated" Type="{LAYOUT_REL}" Target="../slideLayouts/slideLayout2.xml"/></Relationships>')
    layout_rels = relationships(("rId1", MASTER_REL, "../slideMasters/slideMaster1.xml"))
    parts = {
        "ppt/slideLayouts/slideLayout1.xml": (LAYOUT_TYPE, zin.read("ppt/slideLayouts/slideLayout1.xml")),
        "ppt/slideLayouts/slideLayout2.xml": (LAYOUT_TYPE, animated_layout().encode()),
    }
    extra = {
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels": zin.read("ppt/slideLayouts/_rels/slideLayout1.xml.rels"),
        "ppt/slideLayouts/_rels/slideLayout2.xml.rels": layout_rels.encode(),
    }
    replace = {"ppt/slideMasters/slideMaster1.xml": master.encode(),
               "ppt/slideMasters/_rels/slideMaster1.xml.rels": master_rels.encode()}
    return parts, extra, replace


CHARTEX_CORPUS = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product")
CHARTEX_TYPES = {
    "chartEx": "application/vnd.ms-office.chartex+xml",
    "style": "application/vnd.ms-office.chartstyle+xml",
    "colors": "application/vnd.ms-office.chartcolorstyle+xml",
}

# Extended chart build slides: (name, corpus deck, its slide, parts built a click each). An
# extended chart builds by series or by category, never by point (the message PowerPoint shows
# when a by-point build is asked of one).
CHARTEX_SLIDES = [
    ("waterfall-by-category", "chartex-waterfall.pptx", 1, [(ALL, c, "category") for c in range(5)]),
    ("funnel-by-category", "chartex-funnel.pptx", 1, [(ALL, c, "category") for c in range(4)]),
    ("histogram-by-category", "chartex-histogram.pptx", 1, [(ALL, c, "category") for c in range(4)]),
    ("pareto-by-series", "chartex-pareto.pptx", 1, [(s, ALL, "series") for s in range(2)]),
    ("box-by-series", "chartex-box.pptx", 3, [(s, ALL, "series") for s in range(2)]),
    ("box-by-category", "chartex-box.pptx", 3, [(ALL, c, "category") for c in range(2)]),
    ("treemap-by-category", "chartex-treemap.pptx", 1, [(ALL, c, "category") for c in range(4)]),
    ("sunburst-by-category", "chartex-sunburst.pptx", 1, [(ALL, c, "category") for c in range(4)]),
]


def chartex_slides():
    """Slides each showing a corpus deck's extended chart, built a part a click: the slide's
    shape tree as the deck writes it, on a background of its own."""
    out, parts, rels, extra = [], {}, {}, {}
    for name, deck, number, built in CHARTEX_SLIDES:
        zin = zipfile.ZipFile(os.path.join(CHARTEX_CORPUS, deck))
        sld = zin.read(f"ppt/slides/slide{number}.xml").decode()
        tree = re.search(r"<p:grpSpPr>.*?</p:grpSpPr>(.*)</p:spTree>", sld, re.S).group(1)
        source_rels = zin.read(f"ppt/slides/_rels/slide{number}.xml.rels").decode()
        chart = re.search(r'Target="\.\./charts/(chartEx-[^"]+)\.xml"', source_rels).group(1)
        rid = re.search(r'Id="([^"]+)"[^>]*Target="\.\./charts/' + re.escape(chart), source_rels).group(1)
        stem = chart[len("chartEx-"):]
        own = {}
        for kind, content_type in CHARTEX_TYPES.items():
            part = f"ppt/charts/{kind}-{stem}.xml"
            own[part] = (content_type, zin.read(part))
        extra[f"ppt/charts/_rels/chartEx-{stem}.xml.rels"] = zin.read(f"ppt/charts/_rels/chartEx-{stem}.xml.rels")
        clicks = chart_clicks(built)
        rgb = background(len(out))
        lengths = [CHART_STEP_MS] * len(clicks)
        body = "<p:fade/>" if out else ""
        xml = slide(tree, rgb, transition(lengths, body, FILTER_GAP_MS), main_sequence(clicks))
        xml = xml.replace("<p:sld ", '<p:sld xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" ', 1)
        parts[len(out)] = own
        rels[len(out)] = relationships(
            ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
            (rid, "http://schemas.microsoft.com/office/2014/relationships/chartEx", f"../charts/chartEx-{stem}.xml"),
        )
        out.append((name, rgb, lengths, TRANSITION_MS if body else None, xml))
    rgb = background(len(out))
    out.append(("end", rgb, [], TRANSITION_MS, slide("", rgb, transition([], "<p:fade/>", FILTER_GAP_MS))))
    return out, parts, rels, extra


TAGS_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags"
TAGS_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.tags+xml"
# The recorded click times of each --timings slide, as PowerPoint 16.114 writes them in a slide's
# TIMING tag (docs/design/playback.md 「기록한 클릭 시간」): seconds since the slide's start, then
# since the click before; with the slide's clicks, its advTm and whether it is entered by a fade.
TIMED = [
    ("timed", "|1.5|2", 2, 6000, False),
    ("timed-after-fade", "|1|1.5", 2, 5000, True),
    ("fewer-records", "|1|1.5", 3, 6000, False),
    ("more-records", "|1|1|1", 1, 5000, False),
    ("one-record-of-four", "|0.5", 4, 10000, False),
    ("one-record-of-three", "|0.5", 3, 7000, False),
]
# A fourth box below the row, for the slide of four click steps.
BELOW = (380, 400, 200, 100)


def tags_part(value):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:tagLst {NS}><p:tag name="TIMING" val="{value}"/></p:tagLst>'
    ).encode()


def timing_slides():
    """The playback-timings deck: slides whose click steps PowerPoint replays at the times their
    TIMING tag records, with as many records as steps, fewer and more, one slide entered by a fade;
    then a still slide. Returns the cases, the tag parts and the relationships of each slide."""
    cases, parts, own_rels = [], {}, {}
    boxes = (LEFT, MIDDLE, RIGHT, BELOW)
    for i, (name, value, clicks, adv, faded) in enumerate(TIMED):
        rgb = background(i)
        tree = "".join(rect(2 + k, f"box {2 + k}", boxes[k], "FFFFFF") for k in range(clicks))
        steps = [click((fade, 2 + k)) for k in range(clicks)]
        body = "<p:fade/>" if faded else ""
        if faded:
            trans = f'<p:transition spd="slow" advClick="0" advTm="{adv}" p14:dur="{TRANSITION_MS}">{body}</p:transition>'
        else:
            trans = f'<p:transition advClick="0" advTm="{adv}"/>'
        xml = slide(tree, rgb, trans, timing(steps)).replace(
            "</p:spTree></p:cSld>", '</p:spTree><p:custDataLst><p:tags r:id="rId2"/></p:custDataLst></p:cSld>')
        tag = f"ppt/tags/tag{i + 1}.xml"
        parts[i] = {tag: (TAGS_TYPE, tags_part(value))}
        own_rels[i] = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                                    ("rId2", TAGS_REL, f"../tags/tag{i + 1}.xml"))
        cases.append((name, rgb, [step_ms(c) for c in steps], TRANSITION_MS if faded else None, xml))
    rgb = background(len(TIMED))
    cases.append(("still", rgb, [], None, slide(rect(2, "box", MIDDLE, "FFFFFF"), rgb,
                                                '<p:transition advClick="0" advTm="2000"/>')))
    return cases, parts, own_rels


def recorded_ms(value):
    """The click times a TIMING value records, in ms since the slide's start."""
    out, t = [], 0.0
    for cell in value.split("|")[1:]:
        t += float(cell)
        out.append(round(t * 1000))
    return out


def main(path, mode=None, authored=None):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    parts, own_rels, media = {}, {}, {}
    layout_files = ({}, {}, {})
    if mode == "--graphics":
        cases, parts = graphic_slides()
    elif mode == "--diagrams":
        cases, parts, own_rels = diagram_slides(authored)
    elif mode == "--chartex":
        cases, parts, own_rels, chartex_extra = chartex_slides()
        layout_files = ({}, chartex_extra, {})
    elif mode == "--timings":
        cases, parts, own_rels = timing_slides()
    elif mode == "--morph-pictures":
        cases, rels, media = morph_picture_slides()
    elif mode == "--cuts":
        cases = cut_slides()
        replace, above, extra = with_layouts(BASE, {2: layout_above()})
        layout_files = (above, extra, replace)
    elif mode == "--layouts":
        cases = layout_slides()
        layout_files = layout_parts()
        animated = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout2.xml"))
    else:
        cases = {
            "--filters": filter_slides,
            "--shapes": lambda: shape_slides(0),
            "--shapes-b": lambda: shape_slides(1),
            "--shaped": lambda: transition_slides(SHAPED),
            "--p14": lambda: transition_slides(P14, "p14"),
            "--p14-options": lambda: transition_slides(P14_OPTIONS, "p14"),
            "--presets": lambda: transition_slides(PRESETS, "p15"),
            "--presets-mirrored": lambda: transition_slides(PRESETS_MIRRORED, "p15"),
            "--random": lambda: transition_slides([(f"random-{i}", "<p:random/>") for i in range(1, 25)]),
            "--builds": build_slides,
            "--measures": measure_slides,
            "--morph": morph_slides,
            "--show": show_slides,
            "--triggers": trigger_slides,
            "--pointer": pointer_slides,
            "--opening": opening_slides,
            "--colours": colour_slides,
            "--units": unit_slides,
            "--iterated": iterated_slides,
            "--directions": direction_slides,
            "--conditions": condition_slides,
            "--motion": motion_slides,
            "--moves": move_slides,
            "--exits": exit_slides,
            "--trees": tree_slides,
            "--copies": copy_slides,
        }.get(mode, slides)()
    if len({case[1] for case in cases}) != len(cases):
        raise SystemExit("two slides share a background")

    def made(i, xml):
        if mode == "--cuts":
            number = 2 if CUTS[i][2] else 1
            under = relationships(("rId1", LAYOUT_REL, f"../slideLayouts/slideLayout{number}.xml"))
            return Slide(xml, under, parts=layout_files[0] if i == 0 else {})
        if mode == "--layouts":
            # The first slide carries the layouts' parts; every slide but the closing one shows
            # the animated layout.
            return Slide(xml, animated if i < len(cases) - 1 else rels, parts=layout_files[0] if i == 0 else {})
        if i in own_rels:
            return Slide(xml, own_rels[i], parts=parts[i])
        if i not in parts:
            return Slide(xml, rels, media)
        (name,) = parts[i]
        chart_rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                                   ("rId2", CHART_REL, "../" + name.split("/", 1)[1]))
        return Slide(xml, chart_rels, parts=parts[i])

    def named(xml):
        """The transition into the slide `xml`, for its entry in the JSON; the random one and the morph,
        which shows as much as its shapes change, name none."""
        body = re.search(r"<p:transition[^>]*[^/]>(.+?)</p:transition>", xml)
        stated = body.group(1) if body else ABOVE if mode == "--cuts" and "<p:transition" not in xml else None
        name = transition_name(stated) if stated else "random"
        return {} if name.split("(")[0] in ("random", "morph") else {"transition": name}

    gap = GAP_MS if mode in (None, "--opening") else FILTER_GAP_MS

    def rest(steps, xml):
        """How long a slide stays, where its `advTm` is not its steps and the plan's gaps around them."""
        stated = re.search(r'advTm="(\d+)"', xml)
        planned = sum(steps) + (len(steps) + 1) * gap
        return {"length_ms": int(stated.group(1))} if stated and int(stated.group(1)) != planned else {}

    def starts(steps, xml):
        """When a slide's steps start: the movie leaves what they spare of its `advTm` in even gaps."""
        spare = (int(re.search(r'advTm="(\d+)"', xml).group(1)) - sum(steps)) / (len(steps) + 1)
        return {"starts": [round(spare * (i + 1) + sum(steps[:i])) for i in range(len(steps))]}

    timed = ({n: (v, adv) for n, v, _, adv, _ in TIMED} | {"still": ("", 2000)}) if mode == "--timings" else {}
    # A case is (name, background, steps, transition, slide XML[, script]).
    write_deck(BASE, path, [made(i, c[4]) for i, c in enumerate(cases)],
               replace=layout_files[2], extra=layout_files[1])
    with open(os.path.splitext(path)[0] + ".json", "w") as f:
        json.dump({
            "slides": [
                {"name": c[0], "background": c[1], "steps": c[2], "transition_ms": c[3], **named(c[4]),
                 **({"script": c[5]} if len(c) > 5 else {}),
                 **({"recorded_ms": recorded_ms(timed[c[0]][0]), "length_ms": timed[c[0]][1]}
                    if c[0] in timed else rest(c[2], c[4])),
                 # Some exits are out of the slide before their time, and some rest on their way.
                 **(starts(c[2], c[4]) if mode == "--exits" else {})}
                for c in cases
            ],
            "step_ms": STEP_MS,
            "gap_ms": gap,
            "transition_ms": TRANSITION_MS,
            # Text on a still slide of the units deck flickers by 3 levels in the movie's
            # 8 px cells, one past the reference tool's default still threshold.
            **({"still": 3} if mode in ("--units", "--iterated", "--morph-pictures") else {}),
        }, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None, sys.argv[3] if len(sys.argv) > 3 else None)
