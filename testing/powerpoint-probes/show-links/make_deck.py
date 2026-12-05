"""Writes the show-links probe decks (README.md) over latin-bullets.pptx's masters.

`links.pptx`: six slides, each with its own flat background so a screenshot names its slide by one
pixel. Slide 1 holds one button per hyperlink action, slide 3 a last-slide-viewed button. Custom show
0 ("CS") plays slides 5 and 6, custom show 1 ("CS2") slide 4. The show settings name a pen colour and
a laser pointer colour.
`browse-bar.pptx` and `browse-nobar.pptx`: two slides shown browsed in a window, with and without
`showScrollbar`.

Usage: python3 -I make_deck.py <out-dir>; also writes <out-dir>/buttons.json, each button's box in
points on a 960 x 540 slide, and <out-dir>/typeslides-probe.txt, the file the file link names.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import Slide, relationships, write_deck, xfrm, LAYOUT_REL  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
HLINK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
SLIDE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
PROPS_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps"
PROPS_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"
BACKGROUNDS = ["C00000", "00A000", "0000C0", "C0C000", "00C0C0", "C000C0"]

# Slide 1's buttons: name, action, relationship target (external) or None.
BUTTONS = [
    ("cs-return", "ppaction://customshow?id=0&amp;return=true", None),
    ("cs", "ppaction://customshow?id=0", None),
    ("last", "ppaction://hlinkshowjump?jump=lastslideviewed", None),
    ("program", "ppaction://program", "file:///nonexistent/typeslides-probe-program"),
    ("macro", "ppaction://macro?name=SgProbe", None),
    ("file", "ppaction://hlinkfile", "typeslides-probe.txt"),
    ("pres", "ppaction://hlinkpres?slideindex=2&amp;slidetitle=", "typeslides-probe-other.pptx"),
    ("cs2", "ppaction://customshow?id=1&amp;return=true", None),
]


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def button(spid, name, box, action, rid):
    r_id = f' r:id="{rid}"' if rid else ' r:id=""'
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"><a:hlinkClick{r_id} action="{action}"/>'
        f'</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr>'
        '<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/>'
        f'<a:r><a:rPr lang="en-US" sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr>'
        f'<a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def label(spid, text):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="label"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(40, 440, 200, 80)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        '<p:txBody><a:bodyPr/><a:lstStyle/><a:p>'
        f'<a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr>'
        f'<a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def slide(tree, background):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg(background)}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def box(i):
    """Button i's box in points: four columns of two rows."""
    return (40 + (i % 4) * 225, 60 + (i // 4) * 150, 200, 110)


def add_parts(path, show_pr, cust_shows=""):
    """Adds the presentation properties part holding `show_pr` and, when given, the custom show
    list `cust_shows` to the deck written at `path`."""
    tmp = path + ".tmp"
    with zipfile.ZipFile(path) as zin, zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "[Content_Types].xml":
                data = data.decode().replace(
                    "</Types>", f'<Override PartName="/ppt/presProps.xml" ContentType="{PROPS_TYPE}"/></Types>'
                ).encode()
            elif item.filename == "ppt/_rels/presentation.xml.rels":
                data = data.decode().replace(
                    "</Relationships>",
                    f'<Relationship Id="rIdProps" Type="{PROPS_REL}" Target="presProps.xml"/></Relationships>',
                ).encode()
            elif item.filename == "ppt/presentation.xml" and cust_shows:
                text = data.decode()
                at = text.index("<p:notesSz")
                end = text.index("/>", at) + 2
                data = (text[:end] + cust_shows + text[end:]).encode()
            zout.writestr(item, data)
        zout.writestr(
            "ppt/presProps.xml",
            "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:presentationPr {NS} xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">'
            f"{show_pr}</p:presentationPr>",
        )
    os.replace(tmp, path)


# Slide jumps naming a slide by number, slide id (p:sldId@id, 256 + index) and custom show id:
# the form PowerPoint's action model writes for a slide of a custom show (`&sid=&cid=`). Custom
# show 0 holds slides 5 and 6 (ids 260, 261), custom show 1 slide 4 (id 259).
SIDCID = [
    ("rel", "ppaction://hlinksldjump", "slide6.xml"),
    ("rel-sidcid", "ppaction://hlinksldjump?sid=261&amp;cid=0", "slide6.xml"),
    ("rel-sid-off", "ppaction://hlinksldjump?sid=257&amp;cid=0", "slide6.xml"),
    ("rel-num-off", "ppaction://hlinksldjump?num=2", "slide6.xml"),
    ("rel-cid-other", "ppaction://hlinksldjump?sid=260&amp;cid=1", "slide5.xml"),
]
# A slide jump by number alone, with an empty r:id, as PowerPoint writes it to the clipboard: a deck
# holding it is asked to be repaired (README.md), so it has a deck of its own.
NUM_ONLY = [("num-only", "ppaction://hlinksldjump?num=4", None)]
# Slide jumps forward past a slide and back to the slide before: where back goes after each
# (drive_jumpback.py).
JUMPBACK = [
    ("to-4", "ppaction://hlinksldjump", "slide4.xml"),
    ("to-6", "ppaction://hlinksldjump", "slide6.xml"),
]


def links(out, only=None, name="links.pptx", buttons=None):
    buttons = BUTTONS if buttons is None else buttons
    rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")]
    tree = label(2, "1")
    boxes = {}
    for i, (label_, action, target) in enumerate(buttons):
        if only is not None and label_ not in only:
            continue
        rid = None
        if target:
            rid = f"rIdL{i}"
            # A target `slideN.xml` is a slide of the deck, any other an external hyperlink.
            kind = SLIDE_REL if target.startswith("slide") else HLINK_REL
            rels.append((rid, kind, target))
        tree += button(10 + i, label_, box(i), action, rid)
        boxes[label_] = [1, *box(i)]
    body = "".join(
        f'<Relationship Id="{i}" Type="{t}" Target="{target}"'
        + (' TargetMode="External"' if t == HLINK_REL else "") + "/>"
        for i, t, target in rels
    )
    own = (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f"{body}</Relationships>"
    )
    slides = [Slide(slide(tree, BACKGROUNDS[0]), own)]
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    for n in range(2, 7):
        tree = label(2, str(n))
        if n == 3:
            tree += button(10, "last", box(0), BUTTONS[2][1], None)
            boxes["last-on-3"] = [3, *box(0)]
        slides.append(Slide(slide(tree, BACKGROUNDS[n - 1]), layout))
    path = os.path.join(out, name)
    write_deck(BASE, path, slides)
    cust = (
        '<p:custShowLst>'
        '<p:custShow name="CS" id="0"><p:sldLst><p:sld r:id="rIdProbe5"/><p:sld r:id="rIdProbe6"/></p:sldLst></p:custShow>'
        '<p:custShow name="CS2" id="1"><p:sldLst><p:sld r:id="rIdProbe4"/></p:sldLst></p:custShow>'
        '</p:custShowLst>'
    )
    show = (
        '<p:showPr showNarration="1"><p:present/><p:sldAll/>'
        '<p:penClr><a:srgbClr val="00B050"/></p:penClr>'
        '<p:extLst><p:ext uri="{2FDB2607-1784-4EEB-B798-7EB5836EED8A}">'
        '<p14:showMediaCtrls val="1"/></p:ext>'
        '<p:ext uri="{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}"><p14:laserClr><a:srgbClr val="0070C0"/>'
        '</p14:laserClr></p:ext></p:extLst></p:showPr>'
    )
    add_parts(path, show, cust)
    with open(os.path.join(out, "typeslides-probe.txt"), "w") as f:
        f.write("show-links probe file\n")
    return boxes


def browse(out, bar):
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    slides = [Slide(slide(label(2, str(n)), BACKGROUNDS[n - 1]), layout) for n in (1, 2)]
    name = "browse-bar.pptx" if bar else "browse-nobar.pptx"
    path = os.path.join(out, name)
    write_deck(BASE, path, slides)
    add_parts(path, f'<p:showPr><p:browse showScrollbar="{1 if bar else 0}"/><p:sldAll/></p:showPr>')


# Laser traces of laser.pptx's first slide: (ms, x, y) in EMU; each trace's last point ends it.
TRACES = [
    [(500, 2286000, 1714500), (1500, 6096000, 3429000), (2500, 0, 0)],
    [(3000, 9906000, 5143500), (3500, 0, 0)],
]


def laser(out):
    """laser.pptx: two slides on dark grey, the first recording TRACES and moving on after 5 s."""
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    traces = "".join(
        "<p14:tracePtLst>" + "".join(f'<p14:tracePt t="{t}" x="{x}" y="{y}"/>' for t, x, y in trace)
        + "</p14:tracePtLst>"
        for trace in TRACES
    )
    first = slide("", "404040").replace(
        "</p:clrMapOvr></p:sld>",
        '</p:clrMapOvr><p:transition advClick="0" advTm="5000"/>'
        '<p:extLst><p:ext uri="{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}">'
        f'<p14:laserTraceLst xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">{traces}'
        "</p14:laserTraceLst></p:ext></p:extLst></p:sld>",
    )
    second = slide("", "202020")
    path = os.path.join(out, "laser.pptx")
    write_deck(BASE, path, [Slide(first, layout), Slide(second, layout)])
    add_parts(
        path,
        '<p:showPr useTimings="1"><p:present/><p:sldAll/><p:extLst>'
        '<p:ext uri="{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}"><p14:laserClr><a:srgbClr val="00FF00"/>'
        "</p14:laserClr></p:ext></p:extLst></p:showPr>",
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    boxes = links(out)
    boxes["sidcid"] = links(out, None, "sidcid.pptx", SIDCID)
    # One deck per form, to find a form PowerPoint asks to repair.
    for label_, _, _ in SIDCID + NUM_ONLY:
        links(out, [label_], f"sidcid-{label_}.pptx", SIDCID + NUM_ONLY)
    # One deck per button, to find a link PowerPoint cannot open a deck with.
    for label_, _, _ in BUTTONS:
        links(out, [label_], f"links-{label_}.pptx")
    boxes["jumpback"] = links(out, None, "jumpback.pptx", JUMPBACK)
    laser(out)
    browse(out, True)
    browse(out, False)
    with open(os.path.join(out, "buttons.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main()
