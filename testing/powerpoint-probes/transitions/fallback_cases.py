"""The cases of the fallback probe (README.md, "Fallbacks"): every p14, p15 and p159 transition
kind with every value of each of its attributes, and the attributes of `p:transition` itself on
one transition of each namespace, a sweep of `p14:dur`, and standard transitions with and without
`p14:dur`.

Each case is `(name, requires, transition)`, `transition` the whole `p:transition` element,
bare, with no alternate content, the extension's namespace declared on the element.
"""

import itertools
import re

NAMESPACES = {
    "p14": "http://schemas.microsoft.com/office/powerpoint/2010/main",
    "p15": "http://schemas.microsoft.com/office/powerpoint/2012/main",
    "p159": "http://schemas.microsoft.com/office/powerpoint/2015/09/main",
}

SIDE = ["l", "u", "r", "d"]
LEFT_RIGHT = ["l", "r"]
IN_OUT = ["in", "out"]
ORIENT = ["horz", "vert"]
FLAG = [None, "1"]

# Each p14 kind and its attributes, each with the values measured (None leaves it out).
P14 = [
    ("flash", {}),
    ("honeycomb", {}),
    ("vortex", {"dir": SIDE}),
    ("switch", {"dir": LEFT_RIGHT}),
    ("flip", {"dir": LEFT_RIGHT}),
    ("ferris", {"dir": LEFT_RIGHT}),
    ("gallery", {"dir": LEFT_RIGHT}),
    ("conveyor", {"dir": LEFT_RIGHT}),
    ("ripple", {"dir": ["center", "lu", "ru", "ld", "rd"]}),
    ("glitter", {"dir": SIDE, "pattern": ["diamond", "hexagon"]}),
    ("prism", {"dir": SIDE, "isContent": FLAG, "isInverted": FLAG}),
    ("doors", {"dir": ORIENT}),
    ("window", {"dir": ORIENT}),
    ("shred", {"pattern": ["strip", "rectangle"], "dir": IN_OUT}),
    ("flythrough", {"dir": IN_OUT, "hasBounce": FLAG}),
    ("warp", {"dir": IN_OUT}),
    ("pan", {"dir": SIDE}),
    ("reveal", {"thruBlk": FLAG, "dir": LEFT_RIGHT}),
    ("wheelReverse", {"spokes": ["1", "2", "3", "4", "5", "8", "12"]}),
]

# p15:prstTrans: `prst` is a string in the schema; these are the presets PowerPoint's
# transition gallery offers, one unknown name and the attribute left out.
PRESETS = [
    "fallOver", "drape", "curtains", "wind", "prestige", "fracture", "crush", "peelOff",
    "pageCurlDouble", "pageCurlSingle", "airplane", "origami",
]
P15 = [("prstTrans", {"prst": PRESETS, "invX": FLAG, "invY": FLAG})]
P15_EXTRA = [
    ("prstTrans-unknown", '<p15:prstTrans prst="unknownPreset"/>'),
    ("prstTrans-bare", "<p15:prstTrans/>"),
]

# Standard transitions, with p14:dur (the one p14 attribute of p:transition) and without it.
STANDARD = [
    ("none", ""),
    ("fade", "<p:fade/>"),
    ("fade-thruBlk", '<p:fade thruBlk="1"/>'),
    ("push-u", '<p:push dir="u"/>'),
    ("wipe", "<p:wipe/>"),
    ("cut", "<p:cut/>"),
    ("wheel-8", '<p:wheel spokes="8"/>'),
    ("split", '<p:split orient="vert" dir="in"/>'),
]

P159 = [("morph", {"option": ["byObject", "byWord", "byChar"]})]

# The attributes and child of p:transition, on one transition of each namespace.
TRANSITION_ATTRS = [
    ("none", ""),
    ("spd-fast", ' spd="fast"'),
    ("spd-med", ' spd="med"'),
    ("spd-slow", ' spd="slow"'),
    ("dur-500", ' p14:dur="500"'),
    ("dur-1000", ' p14:dur="1000"'),
    ("dur-2000", ' p14:dur="2000"'),
    ("dur-5000", ' p14:dur="5000"'),
    ("fast-dur-3000", ' spd="fast" p14:dur="3000"'),
    ("advClick-0", ' advClick="0"'),
    ("advTm-3000", ' advTm="3000"'),
    ("all", ' spd="med" p14:dur="800" advClick="0" advTm="2500"'),
]
SOUND = "<p:sndAc><p:endSnd/></p:sndAc>"
ATTR_KINDS = [
    ("p14", "<p14:vortex dir=\"u\"/>"),
    ("p15", '<p15:prstTrans prst="curtains"/>'),
    ("p159", '<p159:morph option="byWord"/>'),
]


# p14:dur from 0 to 3000 ms with no spd, on one p14 transition and one standard transition: how
# PowerPoint sets spd from the duration.
DURATIONS = list(range(0, 1500, 25)) + [1500, 1750, 2000, 3000]


# (label, attributes of p:transition, child): durations alone, with spd, with a p:fade child,
# with advClick or advTm, and the same without a duration.
NO_CHILD = (
    [(f"dur{ms}", f' p14:dur="{ms}"', "") for ms in (300, 500, 700, 750, 1000, 2000)]
    + [
        ("dur300-fast", ' spd="fast" p14:dur="300"', ""),
        ("dur700-med", ' spd="med" p14:dur="700"', ""),
        ("dur2000-slow", ' spd="slow" p14:dur="2000"', ""),
        ("dur2000-med", ' spd="med" p14:dur="2000"', ""),
        ("dur2000-advClick0", ' p14:dur="2000" advClick="0"', ""),
        ("dur2000-advTm3000", ' p14:dur="2000" advTm="3000"', ""),
        ("dur2000-sound", ' p14:dur="2000"', "<p:sndAc><p:endSnd/></p:sndAc>"),
    ]
    + [(f"dur{ms}-fade", f' p14:dur="{ms}"', "<p:fade/>") for ms in (300, 500, 700, 750, 1000, 2000)]
    + [
        ("empty", "", ""),
        ("slow", ' spd="slow"', ""),
        ("advClick0", ' advClick="0"', ""),
        ("advTm3000", ' advTm="3000"', ""),
    ]
)


# More durations alone, to find where PowerPoint stops keeping a transition with no child.
NO_CHILD_DURATIONS = [525, 725, 775, 900, 975, 1001, 1025, 1100, 1250, 1500, 1975, 1999, 2001, 2025, 3000, 10000]


def element(prefix, kind, attrs):
    body = "".join(f' {k}="{v}"' for k, v in attrs if v is not None)
    return f"<{prefix}:{kind}{body}/>"


def expand(prefix, kinds):
    for kind, attrs in kinds:
        names = list(attrs)
        for values in itertools.product(*(attrs[n] for n in names)):
            pairs = list(zip(names, values))
            label = "-".join([kind] + [f"{n}{v}" for n, v in pairs if v is not None])
            yield label, prefix, element(prefix, kind, pairs)


def transition(requires, child, attrs=' spd="slow" p14:dur="1250"', sound=""):
    decls = f' xmlns:p14="{NAMESPACES["p14"]}"'
    if requires != "p14":
        decls += f' xmlns:{requires}="{NAMESPACES[requires]}"'
    return f"<p:transition{decls}{attrs}>{child}{sound}</p:transition>"


def cases():
    """Every case, grouped into the decks it is written in."""
    decks = {"p14": [], "p15": [], "morph": [], "attrs-p14": [], "attrs-p15": [], "attrs-p159": [], "standard": []}
    for label, prefix, child in expand("p14", P14):
        decks["p14"].append((label, prefix, transition(prefix, child)))
    for label, prefix, child in expand("p15", P15):
        decks["p15"].append((label, prefix, transition(prefix, child)))
    for label, prefix, child in expand("p159", P159):
        decks["morph"].append((label, prefix, transition(prefix, child)))
    # One deck each, since PowerPoint asks to repair a deck holding either.
    for label, child in P15_EXTRA:
        decks[label] = [(label, "p15", transition("p15", child))]
    for requires, child in ATTR_KINDS:
        for label, attrs in TRANSITION_ATTRS:
            decks[f"attrs-{requires}"].append((f"{requires}-{label}", requires, transition(requires, child, attrs)))
        decks[f"attrs-{requires}"].append((f"{requires}-sound", requires, transition(requires, child, ' spd="slow"', SOUND)))
    decks["durations"] = []
    for ms in DURATIONS:
        decks["durations"].append((f"dur-vortex-{ms}", "p14", transition("p14", '<p14:vortex dir="u"/>', f' p14:dur="{ms}"')))
        decks["durations"].append((f"dur-push-{ms}", "p14", transition("p14", '<p:push dir="u"/>', f' p14:dur="{ms}"')))
    # A transition with no child: one thing varied at a time, to settle which PowerPoint keeps.
    decks["no-child"] = []
    for label, attrs, child in NO_CHILD:
        decks["no-child"].append((f"nochild-{label}", "p14", transition("p14", child, attrs)))
    decks["no-child-durations"] = [
        (f"nochild-dur{ms}", "p14", transition("p14", "", f' p14:dur="{ms}"'))
        for ms in NO_CHILD_DURATIONS
    ]
    for label, child in STANDARD:
        for attrs in ['', ' spd="med"', ' spd="med" p14:dur="700"', ' p14:dur="2000"', ' spd="fast" advTm="1500" p14:dur="300"']:
            name = "standard-" + "-".join([label] + re.findall(r'"([^"]+)"', attrs))
            decks["standard"].append((name, "p14", transition("p14", child, attrs)))
    return decks
