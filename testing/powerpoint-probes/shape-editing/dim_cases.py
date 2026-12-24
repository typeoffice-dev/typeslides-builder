"""Which selections 도형 서식 › 「도형 병합」 and 「도형 편집」 › 「점 편집」 are offered for in PowerPoint:

    python3 -I dim_cases.py decks <deck dir>
    python3 -I dim_cases.py drive <deck dir> <shot dir> <tools dir> [one|several]

`decks` writes `dim-cases.pptx`, one slide of every kind of element; `drive` selects each entry of
SELECTIONS (those of one element or of several alone when named) and prints how the two commands
stand (offered, dimmed or not shown). It changes nothing on the slide. `drive` brings PowerPoint to
the front under its lock (guarded.py).
"""

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
from drive import Stop, dump, press  # noqa: E402
from guarded import opened, run_guarded, select, show_shape_tab  # noqa: E402
from make_screen_decks import BASE, FIXTURES_COMMIT, e, markers, solid  # noqa: E402
from merge_cases import ellipse, picture, rect, shape, words  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck  # noqa: E402

DECK = "dim-cases"
GREY = solid("A5A5A5")
LINE = '<a:ln w="25400"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'


def xfrm(box, tag="a:xfrm"):
    x, y, w, h = box
    return f'<{tag}><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></{tag}>'


def connector(sid, name, box):
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr>{xfrm(box)}<a:prstGeom prst="line"><a:avLst/></a:prstGeom>{LINE}</p:spPr></p:cxnSp>'
    )


def group(sid, name, box, inner):
    frame = xfrm(box)[:-len("</a:xfrm>")]
    x, y, w, h = box
    child = f'<a:chOff x="{e(x)}" y="{e(y)}"/><a:chExt cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
    return f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{frame}{child}</p:grpSpPr>{inner}</p:grpSp>'


def table(sid, name, box):
    _, _, w, h = box
    cell = '<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>cell</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>'
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{sid}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(box, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/>'
        f'<a:tblGrid><a:gridCol w="{e(w)}"/></a:tblGrid><a:tr h="{e(h)}">{cell}</a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>'
    )


def locked(sid, name, box, flag):
    return rect(sid, name, box, GREY).replace("<p:cNvSpPr/>", f'<p:cNvSpPr><a:spLocks {flag}="1"/></p:cNvSpPr>')


def custom(sid, name, box, closed, fill):
    """A custom geometry: a triangle, closed or left open."""
    x, y, w, h = box
    path = (
        f'<a:path w="{e(w)}" h="{e(h)}"><a:moveTo><a:pt x="0" y="{e(h)}"/></a:moveTo><a:lnTo><a:pt x="{e(w / 2)}" y="0"/></a:lnTo>'
        f'<a:lnTo><a:pt x="{e(w)}" y="{e(h)}"/></a:lnTo>{"<a:close/>" if closed else ""}</a:path>'
    )
    geometry = f'<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst>{path}</a:pathLst></a:custGeom>'
    made = shape(sid, name, box, "rect", fill, line=LINE)
    start, end = made.index("<a:prstGeom"), made.index("</a:prstGeom>") + len("</a:prstGeom>")
    return made[:start] + geometry + made[end:]


TREE = "".join(
    [
        rect(2, "A", (0.6, 1.6, 1.2, 1.0)),
        ellipse(3, "B", (2.0, 1.6, 1.2, 1.0)),
        shape(4, "Words", (3.4, 1.6, 1.6, 0.8), "rect", "<a:noFill/>", text=words("words", color="000000"), tx=True),
        shape(5, "Empty", (5.2, 1.6, 1.2, 0.8), "rect", "<a:noFill/>", tx=True, text='<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>'),
        picture(6, "Picture", (6.6, 1.6, 1.2, 1.0)),
        connector(7, "Connector", (0.6, 3.0, 1.2, 0.8)),
        group(8, "Group", (2.0, 3.0, 2.4, 1.0), rect(9, "GA", (2.0, 3.0, 1.0, 1.0)) + ellipse(10, "GB", (3.4, 3.0, 1.0, 1.0))),
        table(11, "Table", (4.8, 3.0, 1.8, 0.5)),
        shape(12, "Line", (7.0, 3.0, 1.2, 0.8), "line", "", line=LINE),
        custom(13, "Closed", (0.6, 4.4, 1.2, 1.0), True, GREY),
        custom(14, "Open", (2.0, 4.4, 1.2, 1.0), False, "<a:noFill/>"),
        locked(15, "NoGroup", (3.4, 4.4, 1.2, 1.0), "noGrp"),
        locked(16, "NoPoints", (4.8, 4.4, 1.2, 1.0), "noEditPoints"),
        locked(17, "NoMove", (6.2, 4.4, 1.2, 1.0), "noMove"),
        locked(18, "NoResize", (7.6, 4.4, 1.2, 1.0), "noResize"),
        rect(19, "Text", (0.6, 5.8, 1.2, 1.0), text=words("in")),
        rect(20, "Turned", (2.0, 5.8, 1.2, 1.0), rot=30),
        locked(21, "NoShape", (3.4, 5.8, 1.2, 1.0), "noChangeShapeType"),
        rect(22, "Holder", (4.8, 5.8, 1.6, 1.0), nv='<p:ph type="body" idx="1"/>', text=words("held")),
    ]
)
# Where each element is clicked: on its fill beside its words, else on its line or its edge.
PLACES = {
    "A": (1.2, 2.1),
    "B": (2.6, 2.1),
    "Words": (4.47, 1.87, "words"),
    "Empty": (5.8, 1.6),
    "Picture": (7.2, 2.1),
    "Connector": (1.2, 3.4),
    "Group": (2.5, 3.5),
    "Table": (5.7, 3.0),
    "Line": (7.6, 3.4),
    "Closed": (1.2, 5.1),
    "Open": (2.3, 4.9),
    "NoGroup": (4.0, 4.9),
    "NoPoints": (5.4, 4.9),
    "NoMove": (6.8, 4.9),
    "NoResize": (8.2, 4.9),
    "Text": (0.9, 6.5),
    "Turned": (2.6, 6.3),
    "NoShape": (4.0, 6.3),
    "Holder": (5.1, 6.6),
}
KINDS = list(PLACES)
SELECTIONS = [
    *((kind,) for kind in KINDS),
    *(("A", kind) for kind in KINDS[1:]),
    ("Words", "Text"),
    ("Connector", "Line"),
    ("Open", "Line"),
    ("A", "B", "Table"),
    ("A", "B", "Group"),
]


def write_decks(out):
    image = png(200, 200, lambda x, y: (255 * x // 199, 255 * y // 199, 0))
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout2.xml"), ("rIdPicture", IMAGE_REL, "../media/coded.png"))
    slide = Slide(slide_xml(markers() + TREE), rels, {"coded.png": image})
    os.makedirs(out, exist_ok=True)
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{DECK}.pptx"), [slide])


def standing(name):
    """How the control named `name` stands: offered, dimmed, or not shown."""
    rows = [r for r in dump(name) if name in (r[1], r[2])]
    if not rows:
        return "absent"
    return "dimmed" if any("dimmed" in r[3] for r in rows) else "offered"


def drive_cases(run, wanted):
    m = opened(run, DECK)
    run.go(DECK, 1)
    for names in SELECTIONS:
        if wanted not in ("", "one" if len(names) == 1 else "several"):
            continue
        run.deselect(m)
        try:
            select(run, m, [PLACES[n] for n in names])
            show_shape_tab("도형 편집")
            merge, edit, points = standing("도형 병합"), standing("도형 편집"), "absent"
            if edit == "offered":
                press("도형 편집")
                time.sleep(0.4)
                points = standing("점 편집")
                run.escape()
            run.emit("standing", selected=names, merge=merge, edit_shape=edit, edit_points=points)
        except (Stop, RuntimeError) as error:
            run.emit("standing", selected=names, error=str(error))
    run.deselect(m)


def main():
    what, *args = sys.argv[1:]
    if what == "decks":
        write_decks(args[0])
    elif what == "drive":
        run_guarded(args[:3], lambda run: drive_cases(run, args[3] if len(args) > 3 else ""))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
