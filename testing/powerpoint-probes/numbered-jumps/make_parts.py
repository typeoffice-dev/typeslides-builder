"""Writes a deck for each kind of part with a link in it that names what the package does not hold: a slide jump without its
relationship (`jump-<part>`) and a link to a custom show the presentation does not have (`show-<part>`); and one deck each of the
other actions with an empty relationship ID (`actions-empty`) and without one (`actions-none`).

python3 -I make_parts.py <out-dir>
"""

import sys
import zipfile
from pathlib import Path

DECKS = Path(__file__).resolve().parents[2] / "corpus/decks"
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
NOTED = "shapecrawler/autoshape-case012.pptx"
ORGANISED = "tika/testPPT_diagramData.pptx"

# The start tag each link goes into, by part. A SmartArt says its words twice, in its data and in its drawing.
PARTS = {
    "slide": (NOTED, {"ppt/slides/slide1.xml": '<p:cNvPr id="2" name="Shape 1"/>'}),
    "layout": (NOTED, {"ppt/slideLayouts/slideLayout1.xml": '<p:cNvPr id="2" name="Holder 2"/>'}),
    "master": (NOTED, {"ppt/slideMasters/slideMaster1.xml": '<p:cNvPr id="4" name="Holder 4"/>'}),
    "notes-master": (NOTED, {"ppt/notesMasters/notesMaster1.xml": '<p:cNvPr id="1" name=""/>'}),
    "handout-master": (NOTED, {"ppt/handoutMasters/handoutMaster1.xml": '<p:cNvPr id="2" name="Header Placeholder 1"/>'}),
    "smartart": (ORGANISED, {"ppt/diagrams/data1.xml": '<a:rPr lang="en-US" dirty="0"/>',
                             "ppt/diagrams/drawing1.xml": '<a:rPr lang="en-US" sz="3100" kern="1200" dirty="0"/>'}),
    "notes": (NOTED, {"ppt/notesSlides/notesSlide1.xml": '<p:cNvPr id="2" name="Notes Placeholder"/>'}),
    "comment": ("powerpoint/comments-modern.pptx", {"ppt/comments/modernComment_100_8AE19DDF.xml": "<a:r>"}),
    "chart-title": ("shapecrawler/005-chart.pptx", {"ppt/charts/chart1.xml": '<a:rPr lang="ru-RU" dirty="0">'}),
    "extended-chart-title": ("first-product/chartex-waterfall.pptx", {"ppt/charts/chartEx-waterfall-plain.xml": "<cx:chart>"}),
    "chart-shape": ("shapecrawler/021.pptx", {"ppt/drawings/drawing1.xml": '<cdr:cNvPr id="2" name="TextBox 1"/>'}),
}
LINKS = {"jump": "ppaction://hlinksldjump", "show": "ppaction://customshow?id=7&amp;return=true"}
ACTIONS = ("hlinkfile", "hlinkpres?slideindex=1&amp;slidetitle=", "program", "ole?verb=0", "macro?name=M", "media", "noaction")


def link(action, ident=' r:id=""', element="a:hlinkClick"):
    return f'<{element} xmlns:a="{A}" xmlns:r="{R}"{ident} action="{action}"/>'


def linked(xml, tag, new):
    """`xml` with `new` in the first element of the start tag `tag`: the only child of an empty one, the last of one with
    children, the properties of a run that states none, and those of the title an extended chart gets."""
    before, after = xml.split(tag, 1)
    if tag == "<a:r>":
        return f"{before}<a:r><a:rPr>{new}</a:rPr>{after}"
    if tag == "<cx:chart>":
        run = f'<a:r><a:rPr lang="en-US">{new}</a:rPr><a:t>title</a:t></a:r>'
        return (f'{before}{tag}<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>title</cx:v></cx:txData></cx:tx>'
                f"<cx:txPr><a:bodyPr/><a:lstStyle/><a:p>{run}</a:p></cx:txPr></cx:title>{after}")
    name = tag[1:].rstrip("/>").split()[0]
    if tag.endswith("/>"):
        return f"{before}{tag[:-2]}>{new}</{name}>{after}"
    inside, after = after.split(f"</{name}>", 1)
    return f"{before}{tag}{inside}{new}</{name}>{after}"


def changed(out, name, deck, changes):
    """The corpus deck `deck` with each part of `changes` passed through its function."""
    left = dict(changes)
    with zipfile.ZipFile(DECKS / deck) as source, zipfile.ZipFile(out / f"{name}.pptx", "w", zipfile.ZIP_DEFLATED) as target:
        for entry in source.namelist():
            data = source.read(entry)
            if entry in left:
                data = left.pop(entry)(data.decode()).encode()
            target.writestr(entry, data)
    assert not left, left
    print(name)


def shapes(ident):
    """A shape for each action, on its own properties, and one for each on its words."""
    out = []
    for n, action in enumerate(ACTIONS):
        for m, kind in enumerate(("shape", "run")):
            new = link(f"ppaction://{action}", ident)
            on = {kind: new}
            said = f'{kind} {action.split("?")[0]}'
            out.append(
                f'<p:sp><p:nvSpPr><p:cNvPr id="{100 + 10 * n + m}" name="{said}">{on.get("shape", "")}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>'
                f'<a:off x="{300000 + 3000000 * m}" y="{200000 + 500000 * n}"/><a:ext cx="2800000" cy="400000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
                f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1200">{on.get("run", "")}</a:rPr><a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')
    return "".join(out)


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for part, (deck, tags) in PARTS.items():
        for kind, action in LINKS.items():
            changed(out, f"{kind}-{part}", deck, {name: lambda xml, tag=tag: linked(xml, tag, link(action)) for name, tag in tags.items()})
    slide = PARTS["slide"][1]
    changed(out, "jump-hover", NOTED, {name: lambda xml, tag=tag: linked(xml, tag, link(LINKS["jump"], element="a:hlinkHover")) for name, tag in slide.items()})
    for name, ident in (("actions-empty", ' r:id=""'), ("actions-none", "")):
        changed(out, name, NOTED, {part: lambda xml, ident=ident: xml.replace("</p:spTree>", shapes(ident) + "</p:spTree>", 1) for part in slide})


main()
