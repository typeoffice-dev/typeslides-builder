"""The animation display probe deck: one slide of shapes with effects of every kind the display has
rules for, over latin-bullets.pptx's masters. Usage: make_deck.py <out.pptx>"""
import os, sys
B = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, B)
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm

BASE = os.path.join(B, "..", "corpus", "decks", "generated", "latin-bullets.pptx")

def sp(i, name, x, y, w, h, extra="", rot=0, hidden=False, text=None):
    r = f' rot="{rot * 60000}"' if rot else ""
    hid = ' hidden="1"' if hidden else ""
    body = f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{text}</a:t></a:r></a:p></p:txBody>' if text else ""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"{hid}/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'<a:xfrm{r}><a:off x="{round(x*12700)}" y="{round(y*12700)}"/><a:ext cx="{round(w*12700)}" cy="{round(h*12700)}"/></a:xfrm>'
            f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="9DC3E6"/></a:solidFill></p:spPr>{body}</p:sp>')

def grp(i, name, x, y, w, h, inner):
    e = 12700
    return (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
            f'<a:xfrm><a:off x="{x*e}" y="{y*e}"/><a:ext cx="{w*e}" cy="{h*e}"/><a:chOff x="{x*e}" y="{y*e}"/><a:chExt cx="{w*e}" cy="{h*e}"/></a:xfrm></p:grpSpPr>{inner}</p:grpSp>')

ids = iter(range(100, 1000))

def beh_visible(spid):
    return (f'<p:set><p:cBhvr><p:cTn id="{next(ids)}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
            f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>'
            f'<p:to><p:strVal val="{{v}}"/></p:to></p:set>')

def effect(spid, kind, cls):
    """An appear/disappear (entr/exit) or a spin (emph) effect; kind clickEffect|withEffect|afterEffect."""
    if cls == "emph":
        inner = (f'<p:animRot by="21600000"><p:cBhvr><p:cTn id="{next(ids)}" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'
                 f'<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>')
        preset = 8
    else:
        v = "visible" if cls == "entr" else "hidden"
        inner = beh_visible(spid).replace("{v}", v)
        preset = 1
    return (f'<p:par><p:cTn id="{next(ids)}" presetID="{preset}" presetClass="{cls}" presetSubtype="0" fill="hold" nodeType="{kind}">'
            f'<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par>')

def click(effects):
    """One click step: effects is a list of [(spid, kind, cls), ...] groups; each group is a start group."""
    groups = ""
    for g in effects:
        groups += (f'<p:par><p:cTn id="{next(ids)}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
                   + "".join(effect(*e) for e in g) + '</p:childTnLst></p:cTn></p:par>')
    return (f'<p:par><p:cTn id="{next(ids)}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>')

shapes = [
    sp(2, "Rect A", 60, 60, 160, 70, text="A click entrance"),
    sp(3, "Rect B rotated", 300, 60, 160, 70, rot=30, text="B rotated 30"),
    grp(4, "Group C", 520, 50, 200, 100, sp(5, "Inner C1", 520, 50, 90, 100, text="C1") + sp(6, "Inner C2", 630, 50, 90, 100, text="C2")),
    sp(7, "Edge D", 0, 200, 120, 60, text="D at the left edge"),
    sp(8, "Two E", 160, 200, 140, 60, text="E two effects"),
    sp(9, "Exit only F", 340, 200, 140, 60, text="F exit only"),
    sp(10, "Emph only G", 520, 200, 140, 60, text="G emphasis only"),
    sp(11, "With H", 60, 320, 140, 60, text="H with previous"),
    sp(12, "After I", 220, 320, 140, 60, text="I after previous"),
    sp(13, "Hidden J", 400, 320, 140, 60, hidden=True, text="J hidden"),
    sp(14, "Tiny K", 600, 320, 1, 1, text=None),
    sp(15, "Top edge L", 600, 0, 120, 50, text="L top edge"),
]
steps = (
    click([[(2, "clickEffect", "entr")]])                                   # 1: A
    + click([[(3, "clickEffect", "entr")], [(5, "withEffect", "entr")]])  # 2: B, C1 (with)
    + click([[(7, "clickEffect", "entr")], [(8, "withEffect", "entr")]])  # 3: D, E with
    + click([[(8, "clickEffect", "exit")]])                                # 4: E exit (second effect on E)
    + click([[(9, "clickEffect", "exit")]])                                # 5: F exit only
    + click([[(10, "clickEffect", "emph")]])                               # 6: G emphasis only
    + click([[(11, "clickEffect", "entr")], [(12, "afterEffect", "entr")]])  # 7: H click, I after
    + click([[(13, "clickEffect", "entr")]])                               # 8: J hidden
    + click([[(14, "clickEffect", "entr")], [(15, "withEffect", "entr")]]) # 9: K tiny, L with
)
timing = ('<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
          '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
          + steps +
          '</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
          '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
          '</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>')
xml = slide_xml("".join(shapes)).replace("</p:sld>", timing + "</p:sld>")
slide = Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))
if len(sys.argv) > 2 and sys.argv[2] == "step0":
    shapes0 = [sp(2, "S one", 60, 60, 200, 80, text="S1 starts with the slide"), sp(3, "S two", 60, 200, 200, 80, text="S2 on click"), sp(4, "S three", 60, 340, 200, 80, text="S3 with S1")]
    def auto(effects):
        groups = ""
        for g in effects:
            groups += (f'<p:par><p:cTn id="{next(ids)}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
                       + "".join(effect(*e) for e in g) + '</p:childTnLst></p:cTn></p:par>')
        return (f'<p:par><p:cTn id="{next(ids)}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>')
    steps0 = auto([[(2, "afterEffect", "entr")], [(4, "withEffect", "entr")]]) + click([[(3, "clickEffect", "entr")]])
    timing0 = timing.split("<p:childTnLst>")[0]
    t0 = ('<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
          '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>' + steps0 +
          '</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
          '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
          '</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>')
    xml = slide_xml("".join(shapes0)).replace("</p:sld>", t0 + "</p:sld>")
    slide = Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))
write_deck(BASE, sys.argv[1], [slide])
