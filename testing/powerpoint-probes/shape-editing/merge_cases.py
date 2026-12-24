"""What a merge keeps of its shapes beyond their outlines: the words, the look, the name, the place
in the stack, the animation, and what becomes of a picture, a placeholder and a turned shape.

    python3 -I merge_cases.py decks <deck dir>
    python3 -I merge_cases.py drive <deck dir> <shot dir> <tools dir> [case...]
    python3 -I merge_cases.py read <deck dir>/merge-cases-saved.pptx <out.xml>

`decks` writes `merge-cases.pptx`, one slide per entry of CASES; `drive` selects each slide's shapes
in the order its case names them, presses 도형 서식 › 도형 병합 › its operation in PowerPoint and saves a
copy; `read` writes each slide's shapes and timing. `drive` brings PowerPoint to the front under
its lock (guarded.py).
"""

import os
import re
import sys
import zipfile
from dataclasses import dataclass, field

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
from drive import MERGE_WORDS, Stop, menu_items, press  # noqa: E402
from guarded import opened, run_guarded, select, show_shape_tab  # noqa: E402
from make_screen_decks import BASE, FIXTURES_COMMIT, e, markers, prst, solid  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck  # noqa: E402

DECK = "merge-cases"
NO_LINE = "<a:ln><a:noFill/></a:ln>"
BLUE, ORANGE, GREEN = solid("4472C4"), solid("ED7D31"), solid("70AD47")
A = (2, 2, 3, 2.5)
B = (4, 3, 3, 2.5)


def words(text, size=2400, color="FFFFFF", body='lIns="182880" anchor="t"'):
    """A body of one paragraph whose insets, anchor, alignment and run formats are its own."""
    return (
        f'<p:txBody><a:bodyPr {body}/><a:lstStyle/><a:p><a:pPr algn="r"/><a:r>'
        f'<a:rPr lang="en-US" sz="{size}" b="1">{solid(color)}</a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>'
    )


def shape(sid, name, box, geometry, fill, *, line=NO_LINE, text="", rot=0, attrs="", click="", nv="", style="", effects="", tx=False):
    turn = f' rot="{rot * 60000}"' if rot else ""
    x, y, w, h = box
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"{attrs}>{click}</p:cNvPr>'
        f'<p:cNvSpPr{" txBox=\"1\"" if tx else ""}/><p:nvPr>{nv}</p:nvPr></p:nvSpPr>'
        f'<p:spPr><a:xfrm{turn}><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        f"{prst(geometry)}{fill}{line}{effects}</p:spPr>{style}{text}</p:sp>"
    )


def rect(sid=2, name="A", box=A, fill=BLUE, **kw):
    return shape(sid, name, box, "rect", fill, **kw)


def ellipse(sid=3, name="B", box=B, fill=ORANGE, **kw):
    return shape(sid, name, box, "ellipse", fill, **kw)


def picture(sid, name, box):
    x, y, w, h = box
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="{name}" descr="a coded picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        '<p:blipFill><a:blip r:embed="rIdPicture"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>{prst("rect")}</p:spPr></p:pic>'
    )


STYLE = (
    '<p:style><a:lnRef idx="2"><a:schemeClr val="accent6"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent6"/></a:fillRef>'
    '<a:effectRef idx="0"><a:schemeClr val="accent6"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>'
)
DASHED = '<a:ln w="38100"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:prstDash val="dash"/></a:ln>'
SHADOW = '<a:effectLst><a:outerShdw blurRad="50800" dist="38100" dir="2700000"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:outerShdw></a:effectLst>'
# An entrance (appear on a click) of the shape 2.
APPEAR = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
    '<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>'
    '<p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
    '<p:par><p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" grpId="0" nodeType="clickEffect">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst>'
    "<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>"
    "</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>"
    '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
    '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
    '</p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="2" grpId="0" animBg="1"/></p:bldLst></p:timing>'
)


@dataclass
class Case:
    """One slide: its shapes, the names selected in order (none for a marquee dragged round A and
    B), the operation, the slide's timing, and where a shape is clicked when not at its PLACES."""

    name: str
    tree: str
    picks: tuple
    op: str
    timing: str = ""
    places: dict = field(default_factory=dict)


# Where each shape is clicked, beside the shapes over it and its words.
PLACES = {"A": (2.3, 4.2), "B": (6.3, 4.6), "C": (3.8, 5.8)}
ON_THE_LETTERS = {"B": (4.4, 3.3, "words")}


BOTH = rect(text=words("First")) + ellipse(text=words("Second", color="000000"))
CUT = words("CUT", size=8000, color="7030A0", body='wrap="none" anchor="ctr"')
BOX = shape(3, "B", (2.4, 2.6, 3.2, 1.4), "rect", "<a:noFill/>", text=CUT, tx=True)
CASES = [
    *(Case(f"text-both-{op}", BOTH, ("A", "B"), op) for op in ("union", "combine", "fragment", "intersect", "subtract")),
    Case("text-second-union", rect() + ellipse(text=words("Second", color="000000")), ("A", "B"), "union"),
    Case("letters-subtract", rect() + BOX, ("A", "B"), "subtract", places=ON_THE_LETTERS),
    Case("letters-union", rect() + BOX, ("A", "B"), "union", places=ON_THE_LETTERS),
    Case("letters-first-intersect", rect() + BOX, ("B", "A"), "intersect", places=ON_THE_LETTERS),
    Case("stack-union", rect() + rect(4, "C", (3.5, 2.5, 1.5, 3.5), GREEN) + ellipse(), ("B", "A"), "union"),
    Case("stack-top-union", rect() + ellipse() + rect(4, "C", (3.5, 2.5, 1.5, 3.5), GREEN), ("A", "B"), "union"),
    Case("marquee-union", rect() + ellipse(), (), "union"),
    Case("turned-union", rect(rot=30) + ellipse(), ("A", "B"), "union", places={"A": (3.0, 3.25)}),
    Case("picture-first-intersect", picture(2, "A", A) + ellipse(), ("A", "B"), "intersect"),
    Case("picture-second-intersect", rect() + picture(3, "B", B), ("A", "B"), "intersect"),
    Case("picture-first-union", picture(2, "A", A) + ellipse(), ("A", "B"), "union"),
    Case(
        "styled-union",
        rect(line=DASHED, style=STYLE, effects=SHADOW, attrs=' descr="alternative words" title="titled"', click='<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>')
        + ellipse(),
        ("A", "B"),
        "union",
    ),
    Case("animated-union", rect() + ellipse(), ("A", "B"), "union", APPEAR),
    Case("placeholder-union", rect(nv='<p:ph idx="1"/>', text=words("Body words")) + ellipse(), ("A", "B"), "union"),
    Case("three-fragment", rect() + ellipse() + rect(4, "C", (3.2, 2.6, 2.6, 1.2), GREEN), ("A", "B", "C"), "fragment", places={"C": (4.5, 2.8)}),
    Case("apart-union", rect() + ellipse(box=(6, 3, 2, 2)), ("A", "B"), "union"),
    Case("apart-intersect", rect() + ellipse(box=(6, 3, 2, 2)), ("A", "B"), "intersect"),
]


def write_decks(out):
    image = png(400, 400, lambda x, y: (255 * x // 399, 255 * y // 399, 0))
    slides = []
    for case in CASES:
        # A slide with a placeholder stands on a layout that has it.
        layout = 2 if "<p:ph " in case.tree else 7
        rels = relationships(
            ("rId1", LAYOUT_REL, f"../slideLayouts/slideLayout{layout}.xml"),
            ("rIdPicture", IMAGE_REL, "../media/coded.png"),
        )
        xml = slide_xml(markers() + case.tree).replace("</p:sld>", case.timing + "</p:sld>")
        slides.append(Slide(xml, rels, {"coded.png": image}))
    os.makedirs(out, exist_ok=True)
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{DECK}.pptx"), slides)


def one(run, m, n, case):
    run.go(DECK, n)
    run.deselect(m)
    if case.picks:
        select(run, m, [(PLACES | case.places)[p] for p in case.picks])
    else:
        run.mouse("drag", *m.pt(1.2, 1.4), *m.pt(7.8, 6.2), 12)
    show_shape_tab("도형 병합")
    press("도형 병합")
    items = menu_items()
    pick = next((r for r in items if MERGE_WORDS[case.op] in (r[1] + r[2])), None)
    if pick is None:
        run.escape()
        return {"case": case.name, "items": [r[1] or r[2] for r in items]}
    press(pick[1] or pick[2], pick[0])
    run.shot(m, f"merge-{case.name}")
    return {"case": case.name, "merged": True}


def drive_cases(run, wanted):
    m = opened(run, DECK)
    for n, case in enumerate(CASES, start=1):
        if wanted and case.name not in wanted:
            continue
        try:
            run.emit("merge-case", slide=n, **one(run, m, n, case))
        except (Stop, RuntimeError) as error:
            run.emit("merge-case", slide=n, case=case.name, error=str(error))
            run.shot(m, f"failed-{case.name}")
    run.deselect(m)
    copy = run.save_copy(DECK, f"{DECK}-saved")
    run.emit("saved", copy=copy)
    run.close(copy)


def read_saved(deck, out):
    """Every slide's shape tree, the markers and the group's own properties left out, and timing."""
    parts = []
    with zipfile.ZipFile(deck) as z:
        for n, case in enumerate(CASES, start=1):
            xml = z.read(f"ppt/slides/slide{n}.xml").decode()
            shapes = [s for s in re.findall(r"<p:(?:sp|pic)>.*?</p:(?:sp|pic)>", xml, re.S) if not re.search(r'name="Mark(TL|BR)"', s)]
            timing = re.findall(r"<p:timing>.*?</p:timing>|<p:timing/>", xml, re.S)
            parts.append(f"<!-- {case.name} -->\n" + "\n".join(shapes + timing))
    with open(out, "w") as f:
        f.write("\n".join(parts) + "\n")


def main():
    what, *args = sys.argv[1:]
    if what == "decks":
        write_decks(args[0])
    elif what == "read":
        read_saved(*args)
    elif what == "drive":
        run_guarded(args[:3], lambda run: drive_cases(run, args[3:]))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
