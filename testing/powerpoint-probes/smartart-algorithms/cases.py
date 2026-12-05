"""The cases of the SmartArt algorithm probe: a layout definition written for one algorithm or
parameter, a data tree and a frame each.

Every definition is written here from ECMA-376 Part 1 §21.4 for the probe; none is a copy of
a definition PowerPoint ships. Each case is one slide.
"""

FRAMES = {
    "base": (8128000, 5418667),
    "wide": (10000000, 2500000),
    "tall": (3500000, 6000000),
}

WORDS = ["Plan", "Build", "Check", "Ship", "Learn", "Measure", "Adjust", "Grow", "Rest"]


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def params(**kw):
    return "".join(f'<dgm:param type="{k}" val="{v}"/>' for k, v in kw.items())


def alg(kind, **kw):
    return f'<dgm:alg type="{kind}">{params(**kw)}</dgm:alg>' if kw else f'<dgm:alg type="{kind}"/>'


def constr(kind, **kw):
    attrs = "".join(f' {k.replace("_", "")}="{v}"' for k, v in kw.items())
    return f'<dgm:constr type="{kind}"{attrs}/>'


def margins(fact=0.3):
    return "".join(constr(k, refType="primFontSz", fact=fact) for k in ("tMarg", "bMarg", "lMarg", "rMarg"))


def text_node(name, shape, label="node1", pres='axis="desOrSelf" ptType="node"', extra_params="",
              constraints="", min_font=5, bullets=True, shape_attrs=""):
    var = '<dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>' if bullets else ""
    return (
        f'<dgm:layoutNode name="{name}" styleLbl="{label}">{var}'
        f'<dgm:alg type="tx">{extra_params}</dgm:alg>'
        f'<dgm:shape type="{shape}"{shape_attrs} r:blip=""><dgm:adjLst/></dgm:shape>'
        f"<dgm:presOf {pres}/>"
        f"<dgm:constrLst>{margins()}{constraints}</dgm:constrLst>"
        f'<dgm:ruleLst><dgm:rule type="primFontSz" val="{min_font}" fact="NaN" max="NaN"/></dgm:ruleLst>'
        "</dgm:layoutNode>"
    )


def plain_node(name, shape="", label="", algo="sp", pres="", constraints=""):
    lbl = f' styleLbl="{label}"' if label else ""
    typ = f' type="{shape}"' if shape else ""
    return (
        f'<dgm:layoutNode name="{name}"{lbl}>{alg(algo)}'
        f'<dgm:shape{typ} r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf {pres}/>'
        f"<dgm:constrLst>{constraints}</dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>"
    )


def layout_def(uid, root):
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<dgm:layoutDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" '
        'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        f'uniqueId="urn:typeslides.dev/smartart-probe/{uid}">'
        '<dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="list" pri="100"/></dgm:catLst>'
        f"{root}</dgm:layoutDef>"
    )


def diagram(name, algorithm, constraints, body, var='<dgm:varLst><dgm:dir/><dgm:resizeHandles val="exact"/></dgm:varLst>'):
    return (
        f'<dgm:layoutNode name="{name}">{var}{algorithm}'
        '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/>'
        f"<dgm:constrLst>{constraints}</dgm:constrLst><dgm:ruleLst/>{body}</dgm:layoutNode>"
    )


# ---- snake and lin variants -------------------------------------------------------------

def snake_def(**p):
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("w", **{"for": "ch"}, forName="space", refType="w", refFor="ch", refForName="node", fact="0.1")
        + constr("sp", refType="w", refFor="ch", refForName="space")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    body = (
        '<dgm:forEach name="nodes" axis="ch" ptType="node">'
        + text_node("node", "rect")
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">'
        + plain_node("space")
        + "</dgm:forEach></dgm:forEach>"
    )
    return diagram("diagram", alg("snake", **p), cons, body)


def lin_def(arrow=True, **p):
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("w", **{"for": "ch"}, forName="arrow", refType="w", refFor="ch", refForName="node", fact="0.25")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    between = (
        '<dgm:layoutNode name="arrow" styleLbl="sibTrans2D1"><dgm:alg type="tx"/>'
        '<dgm:shape type="rightArrow" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
        '<dgm:constrLst><dgm:constr type="h" refType="w" fact="1.2"/></dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>'
    )
    body = (
        '<dgm:forEach name="nodes" axis="ch" ptType="node">'
        + text_node("node", "roundRect")
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">'
        + between
        + "</dgm:forEach></dgm:forEach>"
    )
    return diagram("diagram", alg("lin", **p), cons, body)


# ---- connectors -------------------------------------------------------------------------

def conn_lin_def(dim="2D", **p):
    """A row of nodes with a `conn` between each two."""
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("w", **{"for": "ch"}, forName="link", refType="w", refFor="ch", refForName="node", fact="0.4")
        + constr("h", **{"for": "ch"}, forName="link", refType="h", refFor="ch", refForName="node", fact="0.35")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    link = (
        f'<dgm:layoutNode name="link" styleLbl="sibTrans2D1">{alg("conn", dim=dim, **p)}'
        '<dgm:shape type="conn" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
        '<dgm:constrLst><dgm:constr type="begPad" refType="connDist" fact="0.1"/>'
        '<dgm:constr type="endPad" refType="connDist" fact="0.1"/></dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>'
    )
    body = (
        '<dgm:forEach name="nodes" axis="ch" ptType="node">'
        + text_node("node", "rect")
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">'
        + link
        + "</dgm:forEach></dgm:forEach>"
    )
    return diagram("diagram", alg("lin"), cons, body)


def conn_cycle_def(dim="2D", **p):
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w", fact="0.2")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("w", **{"for": "ch"}, forName="link", refType="w", refFor="ch", refForName="node", fact="0.3")
        + constr("h", **{"for": "ch"}, forName="link", refType="h", refFor="ch", refForName="node", fact="0.4")
        + constr("sibSp", refType="w", refFor="ch", refForName="node", fact="0.3")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    link = (
        f'<dgm:layoutNode name="link" styleLbl="sibTrans2D1">{alg("conn", dim=dim, **p)}'
        '<dgm:shape type="conn" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
        '<dgm:constrLst><dgm:constr type="begPad" refType="connDist" fact="0.25"/>'
        '<dgm:constr type="endPad" refType="connDist" fact="0.22"/></dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>'
    )
    body = (
        '<dgm:forEach name="nodes" axis="ch" ptType="node">'
        + text_node("node", "roundRect")
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">'
        + link
        + "</dgm:forEach></dgm:forEach>"
    )
    return diagram("diagram", alg("cycle", stAng="0", spanAng="360"), cons, body)


# ---- cycle variants ---------------------------------------------------------------------

def cycle_def(centre=False, **p):
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w", fact="0.25")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node")
        + constr("w", **{"for": "ch"}, forName="hub", refType="w", fact="0.3")
        + constr("h", **{"for": "ch"}, forName="hub", refType="w", refFor="ch", refForName="hub")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    if centre:
        body = (
            '<dgm:forEach name="first" axis="ch" ptType="node" cnt="1">'
            + text_node("hub", "ellipse")
            + "</dgm:forEach>"
            + '<dgm:forEach name="rest" axis="ch" ptType="node" st="2">'
            + text_node("node", "ellipse")
            + "</dgm:forEach>"
        )
        p.setdefault("ctrShpMap", "fNode")
    else:
        body = '<dgm:forEach name="nodes" axis="ch" ptType="node">' + text_node("node", "ellipse") + "</dgm:forEach>"
    return diagram("diagram", alg("cycle", **p), cons, body)


# ---- pyramid ----------------------------------------------------------------------------

def pyra_def(accent=False, ratio="0.33", **p):
    """Levels of a pyramid: per point an unnamed composite holding the level shape (`sp`),
    its text (`tx`, no geometry) and, with accents, the accent background and text, which
    the pyramid algorithm finds by the names its parameters give."""
    p = {"linDir": "fromB", "txDir": "fromT", "pyraAcctPos": "aft", "pyraAcctTxMar": "step",
         "pyraAcctBkgdNode": "acctBkgd", "pyraAcctTxNode": "acctTx", "pyraLvlNode": "level", **p}
    d = {"for": "des"}
    f = {"for": "ch"}
    cons = (constr("primFontSz", **d, forName="levelTx", op="equ")
            + constr("secFontSz", **d, forName="acctTx", op="equ")
            + constr("pyraAcctRatio", val=ratio if accent else "0"))
    place = ""
    for name in ("acctBkgd", "acctTx", "level"):
        for k in ("ctrX", "ctrY", "w", "h"):
            place += constr(k, **f, forName=name, val="1")
    for k in ("ctrX", "ctrY", "w", "h"):
        place += constr(k, **f, forName="levelTx", refType=k, refFor="ch", refForName="level",
                        fact="0.7" if k == "w" else "1")
    # The accent nodes are declared always (a parameter naming a node the definition lacks
    # makes PowerPoint refuse it) and made only for a point with children.
    acc = (
        '<dgm:layoutNode name="acctBkgd" styleLbl="alignAcc1"><dgm:alg type="sp"/>'
        '<dgm:shape type="nonIsoscelesTrapezoid" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="des" ptType="node"/><dgm:constrLst/><dgm:ruleLst/></dgm:layoutNode>'
        '<dgm:layoutNode name="acctTx" styleLbl="alignAcc1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"><dgm:param type="stBulletLvl" val="1"/></dgm:alg>'
        '<dgm:shape type="nonIsoscelesTrapezoid" hideGeom="1" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="des" ptType="node"/><dgm:constrLst>'
        + constr("secFontSz", val="65") + constr("primFontSz", refType="secFontSz")
        + "".join(constr(k, refType="secFontSz", fact="0.3") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
        + '</dgm:constrLst><dgm:ruleLst><dgm:rule type="secFontSz" val="5" fact="NaN" max="NaN"/></dgm:ruleLst></dgm:layoutNode>'
    )
    acc = ('<dgm:choose name="hasKids"><dgm:if name="kids" axis="ch" ptType="node" func="cnt" op="gte" val="1">'
           f"{acc}</dgm:if><dgm:else name=\"noKids\"/></dgm:choose>")
    level = (
        '<dgm:layoutNode name="level"><dgm:alg type="sp"/>'
        '<dgm:shape type="trapezoid" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
        + "<dgm:constrLst>" + constr("h", val="500") + constr("w", val="1") + "</dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>"
        + '<dgm:layoutNode name="levelTx" styleLbl="revTx"><dgm:alg type="tx"/>'
        '<dgm:shape type="rect" hideGeom="1" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
        "<dgm:constrLst>" + constr("primFontSz", val="65") + margins() + "</dgm:constrLst>"
        '<dgm:ruleLst><dgm:rule type="primFontSz" val="5" fact="NaN" max="NaN"/></dgm:ruleLst></dgm:layoutNode>'
    )
    body = (
        '<dgm:forEach name="levels" axis="ch" ptType="node"><dgm:layoutNode name="item">'
        '<dgm:alg type="composite"><dgm:param type="horzAlign" val="none"/></dgm:alg>'
        '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/>'
        f"<dgm:constrLst>{place}</dgm:constrLst><dgm:ruleLst/>{acc}{level}</dgm:layoutNode></dgm:forEach>"
    )
    return diagram("diagram", alg("pyra", **p), cons, body)


# ---- composite --------------------------------------------------------------------------

def composite_def(variant):
    """Three children placed by their own l, t, w, h, ctrX, r and b constraints."""
    f = {"for": "ch"}
    cons = constr("primFontSz", **f, forName="a", op="equ", val="65")
    cons += constr("primFontSz", **f, forName="b", op="equ", val="65")
    if variant == "plain":
        cons += constr("l", **f, forName="a", refType="w", fact="0") + constr("t", **f, forName="a", refType="h", fact="0")
        cons += constr("w", **f, forName="a", refType="w", fact="0.5") + constr("h", **f, forName="a", refType="h", fact="0.4")
        cons += constr("ctrX", **f, forName="b", refType="w", fact="0.6") + constr("t", **f, forName="b", refType="h", fact="0.5")
        cons += constr("w", **f, forName="b", refType="w", fact="0.3") + constr("h", **f, forName="b", refType="w", refFor="ch", refForName="b")
        cons += constr("r", **f, forName="c", refType="w") + constr("b", **f, forName="c", refType="h")
        cons += constr("w", **f, forName="c", refType="w", fact="0.2") + constr("h", **f, forName="c", refType="h", fact="0.2")
        algo = alg("composite")
    elif variant == "overflow":
        # b's right edge passes the box: it is pushed back to end at the edge.
        cons += constr("l", **f, forName="a", refType="w", fact="0.1") + constr("t", **f, forName="a", refType="h", fact="0.1")
        cons += constr("w", **f, forName="a", refType="w", fact="0.5") + constr("h", **f, forName="a", refType="h", fact="0.5")
        cons += constr("l", **f, forName="b", refType="w", fact="0.8") + constr("t", **f, forName="b", refType="h", fact="0.3")
        cons += constr("w", **f, forName="b", refType="w", fact="0.4") + constr("h", **f, forName="b", refType="h", fact="0.4")
        cons += constr("ctrX", **f, forName="c", refType="w", fact="0.5") + constr("ctrY", **f, forName="c", refType="h", fact="0.5")
        cons += constr("w", **f, forName="c", val="20") + constr("h", **f, forName="c", val="10")
        algo = alg("composite")
    else:
        # Fixed sizes in mm larger than the frame, with an aspect ratio.
        cons += constr("l", **f, forName="a", val="0") + constr("t", **f, forName="a", val="0")
        cons += constr("w", **f, forName="a", val="200") + constr("h", **f, forName="a", val="100")
        cons += constr("l", **f, forName="b", val="150") + constr("t", **f, forName="b", val="80")
        cons += constr("w", **f, forName="b", val="150") + constr("h", **f, forName="b", val="80")
        cons += constr("l", **f, forName="c", val="20") + constr("t", **f, forName="c", val="120")
        cons += constr("w", **f, forName="c", val="40") + constr("h", **f, forName="c", val="40")
        algo = alg("composite", ar="1.5" if variant == "ar" else "0")
    body = (
        '<dgm:forEach name="fa" axis="ch" ptType="node" cnt="1">' + text_node("a", "rect") + "</dgm:forEach>"
        + '<dgm:forEach name="fb" axis="ch" ptType="node" st="2" cnt="1">' + text_node("b", "ellipse") + "</dgm:forEach>"
        + plain_node("c", "roundRect", "bgShp")
    )
    return diagram("diagram", algo, cons, body)


# ---- hierarchy --------------------------------------------------------------------------

def hier_def(root_align="tCtrCh", kids=None, conn=True, rout="bend"):
    """An organisation chart: hierRoot per point, its children in a hierChild, connectors."""
    kids = kids or {}
    d = {"for": "des"}
    # Layout node names are unique in a definition (PowerPoint refuses a repeated name), so the
    # first level's nodes end in 1 and the repeated branch's in 2.
    cons = constr("sibSp", **d, forName="top", refType="w", refFor="des", refForName="box1", fact="0.15")
    for k in ("1", "2"):
        cons += (
            constr("w", **d, forName=f"box{k}", refType="w", fact="0.2")
            + constr("h", **d, forName=f"box{k}", refType="w", refFor="des", refForName="box1", fact="0.5")
            + constr("sp", **d, forName=f"root{k}", refType="h", refFor="des", refForName="box1", fact="0.5")
            + constr("sibSp", **d, forName=f"kids{k}", refType="w", refFor="des", refForName="box1", fact="0.15")
            + constr("secSibSp", **d, forName=f"kids{k}", refType="w", refFor="des", refForName="box1", fact="0.2")
            + constr("primFontSz", **d, forName=f"box{k}", op="equ", val="65")
        )
    connector = ""
    if conn:
        connector = (
            '<dgm:forEach name="up" axis="precedSib" ptType="parTrans" st="-1" cnt="1">'
            f'<dgm:layoutNode name="line" styleLbl="parChTrans1D2">{alg("conn", dim="1D", endSty="noArr", connRout=rout, begPts="bCtr", endPts="tCtr")}'
            '<dgm:shape type="conn" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/>'
            '<dgm:constrLst><dgm:constr type="begPad"/><dgm:constr type="endPad"/></dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>'
            "</dgm:forEach>"
        )
    def root_node(inside, k):
        return (
            f'<dgm:layoutNode name="root{k}">{alg("hierRoot", hierAlign=root_align)}'
            '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
            + text_node(f"box{k}", "rect", pres='axis="self"', bullets=False)
            + f'<dgm:layoutNode name="kids{k}">{alg("hierChild", **kids)}'
            '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
            f"{inside}</dgm:layoutNode></dgm:layoutNode>"
        )

    # The child branch repeats itself through `ref` at every level below the first.
    child_each = (
        '<dgm:forEach name="childEach" axis="ch" ptType="node">'
        + connector
        + root_node('<dgm:forEach name="recurse" ref="childEach"/>', "2")
        + "</dgm:forEach>"
    )
    body = (
        '<dgm:layoutNode name="top"><dgm:alg type="hierChild"/>'
        '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        f'<dgm:forEach name="topEach" axis="ch" ptType="node">{root_node(child_each, "1")}</dgm:forEach>'
        "</dgm:layoutNode>"
    )
    return diagram("diagram", alg("composite"), cons
                   + constr("l", **{"for": "ch"}, forName="top", val="0")
                   + constr("t", **{"for": "ch"}, forName="top", val="0")
                   + constr("w", **{"for": "ch"}, forName="top", refType="w")
                   + constr("h", **{"for": "ch"}, forName="top", refType="h"), body)


# ---- text -------------------------------------------------------------------------------

def text_def(**p):
    cons = (
        constr("w", **{"for": "ch"}, forName="node", refType="w")
        + constr("h", **{"for": "ch"}, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("w", **{"for": "ch"}, forName="space", refType="w", refFor="ch", refForName="node", fact="0.1")
        + constr("sp", refType="w", refFor="ch", refForName="space")
        + constr("primFontSz", **{"for": "ch"}, forName="node", op="equ", val="65")
    )
    body = (
        '<dgm:forEach name="nodes" axis="ch" ptType="node">'
        + text_node("node", "rect", extra_params=params(**p))
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">'
        + plain_node("space")
        + "</dgm:forEach></dgm:forEach>"
    )
    return diagram("diagram", alg("snake", grDir="tL", flowDir="row", contDir="sameDir", off="ctr"), cons, body)


# ---- choose / if ------------------------------------------------------------------------

def choose_def():
    """The node shape picked by the point count and by each node's position."""
    f = {"for": "ch"}
    cons = ""
    for name in ("odd", "even", "tri"):
        cons += (constr("w", **f, forName=name, refType="w")
                 + constr("h", **f, forName=name, refType="w", refFor="ch", refForName=name, fact="0.6")
                 + constr("primFontSz", **f, forName=name, op="equ", val="65"))
    for name in ("space", "space2"):
        cons += constr("w", **f, forName=name, refType="w", refFor="ch", refForName="odd", fact="0.1")
    cons += constr("sp", refType="w", refFor="ch", refForName="space")
    node = (
        '<dgm:choose name="pick"><dgm:if name="isOdd" axis="self" ptType="node" func="posOdd" op="equ" val="1">'
        + text_node("odd", "ellipse")
        + '</dgm:if><dgm:else name="isEven">'
        + text_node("even", "rect")
        + "</dgm:else></dgm:choose>"
    )
    body = (
        '<dgm:choose name="many"><dgm:if name="few" axis="ch" ptType="node" func="cnt" op="lte" val="3">'
        '<dgm:forEach name="nodes" axis="ch" ptType="node">' + node
        + '<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">' + plain_node("space")
        + "</dgm:forEach></dgm:forEach>"
        '</dgm:if><dgm:else name="lots">'
        '<dgm:forEach name="nodes2" axis="ch" ptType="node" step="2">' + text_node("tri", "triangle")
        + '<dgm:forEach name="between2" axis="followSib" ptType="sibTrans" cnt="1">' + plain_node("space2")
        + "</dgm:forEach></dgm:forEach>"
        "</dgm:else></dgm:choose>"
    )
    return diagram("diagram", alg("snake", grDir="tL", flowDir="row", contDir="sameDir", off="ctr"), cons, body)


# ---- colours ----------------------------------------------------------------------------

def colors_def(uid, meth, colours, hue="cw"):
    fills = "".join(f'<a:schemeClr val="{c}"/>' for c in colours)
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<dgm:colorsDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" '
        'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        f'uniqueId="urn:typeslides.dev/smartart-probe/colors/{uid}">'
        '<dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="accent1" pri="11200"/></dgm:catLst>'
        '<dgm:styleLbl name="node1">'
        f'<dgm:fillClrLst meth="{meth}" hueDir="{hue}">{fills}</dgm:fillClrLst>'
        '<dgm:linClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:linClrLst>'
        '<dgm:effectClrLst/><dgm:txLinClrLst/>'
        '<dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst><dgm:txEffectClrLst/>'
        "</dgm:styleLbl>"
        '<dgm:styleLbl name="sibTrans2D1"><dgm:fillClrLst meth="repeat"><a:schemeClr val="accent1"><a:tint val="60000"/></a:schemeClr></dgm:fillClrLst>'
        '<dgm:linClrLst meth="repeat"><a:schemeClr val="accent1"><a:tint val="60000"/></a:schemeClr></dgm:linClrLst>'
        '<dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst><dgm:txEffectClrLst/></dgm:styleLbl>'
        "</dgm:colorsDef>"
    )


# ---- the case list ----------------------------------------------------------------------

def items(n, subs=0, depth_words=None):
    out = []
    for w in WORDS[:n]:
        out.append({"text": w, "items": [{"text": f"{w} {k + 1}", "items": []} for k in range(subs)]})
    return out


def tree(spec):
    """A tree from nested tuples: (text, [children]) or text; `*` marks an assistant."""
    if isinstance(spec, str):
        spec = (spec, [])
    text, kids = spec
    asst = text.startswith("*")
    return {"text": text.lstrip("*"), "asst": asst, "items": [tree(k) for k in kids]}


ORG_SMALL = [("Lead", ["Ann", "Bob", "Cy"])]
ORG_DEEP = [("Lead", [("Ann", ["Al", "Ash"]), ("Bob", ["Bea", "Ben", "Bo"]), "Cy"])]
ORG_ASST = [("Lead", ["*Help", "Ann", "Bob"])]


def all_cases():
    cases = []

    def add(key, layout, data, frame="base", colors=None):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES[frame], "colors": colors})

    # snake parameters
    for n in (3, 5, 7):
        add(f"snake-bal-{n}", snake_def(bkpt="bal"), items(n))
        add(f"snake-fixed2-{n}", snake_def(bkpt="fixed", bkPtFixedVal="2"), items(n))
        add(f"snake-tR-{n}", snake_def(grDir="tR"), items(n))
        add(f"snake-bL-rev-{n}", snake_def(grDir="bL", contDir="revDir"), items(n))
        add(f"snake-col-{n}", snake_def(flowDir="col"), items(n), "tall")
        add(f"snake-offdefault-{n}", snake_def(), items(n))
        add(f"snake-off-{n}", snake_def(off="off"), items(n))
    # lin parameters
    for n in (2, 4):
        add(f"lin-fromR-{n}", lin_def(linDir="fromR"), items(n))
        add(f"lin-fromT-{n}", lin_def(linDir="fromT"), items(n), "tall")
        add(f"lin-2D-{n}", lin_def(fallback="2D"), items(n), "wide")
        add(f"lin-valign-b-{n}", lin_def(nodeVertAlign="b"), items(n))
    # cycle parameters
    for n in (3, 5, 8):
        add(f"cycle-st45-{n}", cycle_def(stAng="45", spanAng="360"), items(n))
        add(f"cycle-half-{n}", cycle_def(stAng="-90", spanAng="180"), items(n))
        add(f"cycle-ccw-{n}", cycle_def(stAng="0", spanAng="-360"), items(n))
        add(f"cycle-centre-{n}", cycle_def(centre=True, stAng="0", spanAng="360"), items(n + 1))
        add(f"cycle-rot-{n}", cycle_def(stAng="0", spanAng="360", rotPath="alongPath"), items(n))
    # connectors
    for n in (2, 3, 5):
        add(f"conn-lin-2D-{n}", conn_lin_def("2D"), items(n), "wide")
        add(f"conn-lin-1D-arr-{n}", conn_lin_def("1D", endSty="arr", begSty="noArr"), items(n), "wide")
        add(f"conn-lin-1D-both-{n}", conn_lin_def("1D", endSty="arr", begSty="arr"), items(n), "wide")
        add(f"conn-cycle-2D-{n + 1}", conn_cycle_def("2D"), items(n + 1))
        add(f"conn-cycle-1D-curve-{n + 1}", conn_cycle_def("1D", connRout="curve"), items(n + 1))
    # pyramid
    for n in (2, 3, 5):
        add(f"pyra-{n}", pyra_def(), items(n))
        add(f"pyra-fromT-{n}", pyra_def(linDir="fromT"), items(n))
        add(f"pyra-acct-bef-{n}", pyra_def(accent=True, pyraAcctPos="bef"), items(n, subs=1))
        add(f"pyra-acct-aft-{n}", pyra_def(accent=True), items(n, subs=1))
        add(f"pyra-acct-stack-{n}", pyra_def(accent=True, pyraAcctTxMar="stack"), items(n, subs=1))
    # composite
    for v in ("plain", "overflow", "fixed", "ar"):
        for fr in ("base", "wide"):
            add(f"composite-{v}-{fr}", composite_def(v), items(2), fr)
    # hierarchy
    for org, name in ((ORG_SMALL, "small"), (ORG_DEEP, "deep"), (ORG_ASST, "asst")):
        data = [tree(t) for t in org]
        add(f"hier-{name}-tCtrCh", hier_def("tCtrCh"), data)
        add(f"hier-{name}-tL", hier_def("tL"), data)
        add(f"hier-{name}-tR", hier_def("tR"), data)
        add(f"hier-{name}-tCtrDes", hier_def("tCtrDes"), data)
        add(f"hier-{name}-lCtrCh", hier_def("lCtrCh", kids={"linDir": "fromT"}), data)
        add(f"hier-{name}-hang", hier_def("tL", kids={"linDir": "fromT", "secLinDir": "fromL"}), data)
        add(f"hier-{name}-bT", hier_def("bCtrCh", kids={"linDir": "fromL", "chAlign": "b"}), data)
        add(f"hier-{name}-stra", hier_def("tCtrCh", rout="stra"), data)
        add(f"hier-{name}-curve", hier_def("tCtrCh", rout="curve"), data)
        add(f"hier-{name}-noconn", hier_def("tCtrCh", conn=False), data, "wide")
    add("hier-two-roots", hier_def("tCtrCh"), [tree(("A", ["A1", "A2"])), tree(("B", ["B1"]))])
    # text parameters
    for key, p in (
        ("top", {"txAnchorVert": "t"}),
        ("bottom", {"txAnchorVert": "b"}),
        ("left", {"parTxLTRAlign": "l"}),
        ("right", {"parTxLTRAlign": "r"}),
        ("chleft", {"shpTxLTRAlignCh": "r"}),
        ("bullet1", {"stBulletLvl": "1"}),
        ("lnsp", {"lnSpPar": "120", "lnSpCh": "70", "lnSpAfParP": "10", "lnSpAfChP": "40"}),
    ):
        add(f"text-{key}-3", text_def(**p), items(3))
        add(f"text-{key}-3-sub", text_def(**p), items(3, subs=2))
    # choose and forEach filters
    for n in (2, 3, 5, 6):
        add(f"choose-{n}", choose_def(), items(n))
    # colours
    for meth in ("repeat", "cycle", "span"):
        for n in (2, 4, 7):
            add(f"colors-{meth}-3c-{n}", snake_def(), items(n),
                colors=(meth, ["accent1", "accent2", "accent3"], "cw"))
        add(f"colors-{meth}-2c-5", snake_def(), items(5), colors=(meth, ["accent1", "accent4"], "cw"))
        add(f"colors-{meth}-1c-5", snake_def(), items(5), colors=(meth, ["accent2"], "cw"))
    add("colors-span-ccw-5", snake_def(), items(5), colors=("span", ["accent1", "accent4"], "ccw"))
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


# ---- which definitions PowerPoint accepts -------------------------------------------------

def bisect_cases():
    """Small variants that separate the parts of a definition PowerPoint refuses (it lays the
    diagram out with its default layout instead)."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    f = {"for": "ch"}
    simple_cons = constr("primFontSz", **f, forName="level", op="equ", val="65")
    lvl = lambda shape="rect", extra="": (
        f'<dgm:forEach name="levels" axis="ch" ptType="node">'
        f'{text_node("level", shape, pres='axis="self"', bullets=False)}{extra}</dgm:forEach>')
    add("b-pyra-min", diagram("diagram", alg("pyra"), simple_cons, lvl()), items(3))
    add("b-pyra-lvlparam", diagram("diagram", alg("pyra", pyraLvlNode="level"), simple_cons, lvl()), items(3))
    add("b-pyra-dirs", diagram("diagram", alg("pyra", linDir="fromT", txDir="fromT"), simple_cons, lvl()), items(3))
    add("b-pyra-trap", diagram("diagram", alg("pyra"), simple_cons, lvl("trapezoid")), items(3))
    add("b-pyra-hcons", diagram("diagram", alg("pyra"), simple_cons + constr("h", **f, forName="level", refType="h", fact="1"), lvl()), items(3))
    add("b-pyra-acct-nohide", diagram("diagram", alg("pyra", pyraLvlNode="level", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"),
        simple_cons + constr("pyraAcctRatio", val="0.33"),
        lvl(extra=plain_node("acctBkgd", "rect", "alignAcc1") + text_node("acctTx", "rect", pres='axis="des" ptType="node"'))), items(3, subs=1))
    add("b-pyra-acct-hide", diagram("diagram", alg("pyra", pyraLvlNode="level", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"),
        simple_cons + constr("pyraAcctRatio", val="0.33"),
        lvl(extra=plain_node("acctBkgd", "rect", "alignAcc1") + text_node("acctTx", "rect", pres='axis="des" ptType="node"', shape_attrs=' hideGeom="1"'))), items(3, subs=1))
    # choose
    node = text_node("node", "rect")
    sn = lambda body: diagram("diagram", alg("snake"),
        constr("w", **f, forName="node", refType="w") + constr("h", **f, forName="node", refType="w", refFor="ch", refForName="node", fact="0.6")
        + constr("primFontSz", **f, forName="node", op="equ", val="65"), body)
    add("b-choose-plain", sn('<dgm:forEach name="nodes" axis="ch" ptType="node">' + node + "</dgm:forEach>"), items(3))
    add("b-choose-cnt", sn('<dgm:choose name="c"><dgm:if name="i" axis="ch" ptType="node" func="cnt" op="lte" val="3">'
        '<dgm:forEach name="nodes" axis="ch" ptType="node">' + node + '</dgm:forEach></dgm:if><dgm:else name="e">'
        '<dgm:forEach name="nodes2" axis="ch" ptType="node">' + text_node("node2", "ellipse") + "</dgm:forEach></dgm:else></dgm:choose>"), items(3))
    add("b-choose-cnt-samename", sn('<dgm:choose name="c"><dgm:if name="i" axis="ch" ptType="node" func="cnt" op="lte" val="3">'
        '<dgm:forEach name="nodes" axis="ch" ptType="node">' + node + '</dgm:forEach></dgm:if><dgm:else name="e">'
        '<dgm:forEach name="nodes2" axis="ch" ptType="node">' + text_node("node", "ellipse") + "</dgm:forEach></dgm:else></dgm:choose>"), items(3))
    add("b-choose-pos", sn('<dgm:forEach name="nodes" axis="ch" ptType="node"><dgm:choose name="c">'
        '<dgm:if name="i" axis="self" func="posOdd" op="equ" val="1">' + node + '</dgm:if><dgm:else name="e">'
        + text_node("node2", "ellipse") + "</dgm:else></dgm:choose></dgm:forEach>"), items(3))
    add("b-step2", sn('<dgm:forEach name="nodes" axis="ch" ptType="node" step="2">' + node + "</dgm:forEach>"), items(5))
    # hierarchy
    box = text_node("box", "rect", pres='axis="self"', bullets=False)
    hc = constr("w", **{"for": "des"}, forName="box", refType="w", fact="0.2") + constr("h", **{"for": "des"}, forName="box", refType="w", fact="0.1") \
        + constr("primFontSz", **{"for": "des"}, forName="box", op="equ", val="65")
    add("b-hier-flat", diagram("diagram", alg("hierChild"), hc, '<dgm:forEach name="r" axis="ch" ptType="node">' + box + "</dgm:forEach>"), items(3))
    add("b-hier-root", diagram("diagram", alg("hierChild"), hc,
        '<dgm:forEach name="r" axis="ch" ptType="node"><dgm:layoutNode name="root"><dgm:alg type="hierRoot"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        + box + '<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        '<dgm:forEach name="k" axis="ch" ptType="node">' + text_node("kbox", "rect", pres='axis="self"', bullets=False)
        + "</dgm:forEach></dgm:layoutNode></dgm:layoutNode></dgm:forEach>"), [tree(t) for t in ORG_SMALL])
    add("b-hier-ref", diagram("diagram", alg("hierChild"), hc,
        '<dgm:forEach name="r" axis="ch" ptType="node"><dgm:layoutNode name="root"><dgm:alg type="hierRoot"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        + box + '<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        '<dgm:forEach name="k" ref="r"/></dgm:layoutNode></dgm:layoutNode></dgm:forEach>'), [tree(t) for t in ORG_DEEP])
    add("b-hier-conn", diagram("diagram", alg("hierChild"), hc,
        '<dgm:forEach name="r" axis="ch" ptType="node"><dgm:layoutNode name="root"><dgm:alg type="hierRoot"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        + box + '<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>'
        '<dgm:forEach name="k" axis="ch" ptType="node"><dgm:forEach name="up" axis="precedSib" ptType="parTrans" st="-1" cnt="1">'
        f'<dgm:layoutNode name="line">{alg("conn", dim="1D", endSty="noArr", connRout="bend", begPts="bCtr", endPts="tCtr")}'
        '<dgm:shape type="conn" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/><dgm:constrLst/><dgm:ruleLst/></dgm:layoutNode></dgm:forEach>'
        + text_node("kbox", "rect", pres='axis="self"', bullets=False)
        + "</dgm:forEach></dgm:layoutNode></dgm:layoutNode></dgm:forEach>"), [tree(t) for t in ORG_SMALL])
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def bisect2_cases():
    """Where the pyramid's named level and accent nodes sit."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    f = {"for": "ch"}
    d = {"for": "des"}
    cons = constr("primFontSz", **d, forName="level", op="equ", val="65") + constr("pyraAcctRatio", val="0.33")
    level = text_node("level", "trapezoid", pres='axis="self"', bullets=False)
    back = plain_node("acctBkgd", "rect", "alignAcc1")
    acct = text_node("acctTx", "rect", pres='axis="des" ptType="node"', shape_attrs=' hideGeom="1"')
    names = dict(pyraLvlNode="level", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx")

    def wrap(inner, kind="composite"):
        return (f'<dgm:layoutNode name="item"><dgm:alg type="{kind}"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape>'
                f'<dgm:presOf/><dgm:constrLst/><dgm:ruleLst/>{inner}</dgm:layoutNode>')

    each = lambda inner: f'<dgm:forEach name="levels" axis="ch" ptType="node">{inner}</dgm:forEach>'
    add("c-wrap-all", diagram("diagram", alg("pyra", **names), cons, each(wrap(level + back + acct))), items(3, subs=1))
    add("c-wrap-lvl", diagram("diagram", alg("pyra", pyraLvlNode="level"), cons, each(wrap(level))), items(3))
    add("c-wrap-item", diagram("diagram", alg("pyra", pyraLvlNode="item"), cons, each(wrap(level))), items(3))
    add("c-wrap-item-all", diagram("diagram", alg("pyra", pyraLvlNode="item", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"),
        cons, each(wrap(level) + back + acct)), items(3, subs=1))
    add("c-direct-bk-tx", diagram("diagram", alg("pyra", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"),
        cons, each(level + back + acct)), items(3, subs=1))
    add("c-direct-lvl-only-names", diagram("diagram", alg("pyra", **names), cons, each(level)), items(3))
    add("c-tx-level", diagram("diagram", alg("pyra", pyraLvlNode="level"), cons, each(text_node("level", "trapezoid", bullets=False))), items(3))
    add("c-noacct-ratio", diagram("diagram", alg("pyra"), cons, each(level)), items(3))
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def bisect3_cases():
    """The pyramid's named nodes declared before the algorithm that names them."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    d = {"for": "des"}
    cons = constr("primFontSz", **d, forName="level", op="equ", val="65") + constr("pyraAcctRatio", val="0.33")
    level = text_node("level", "trapezoid", pres='axis="self"', bullets=False)
    back = plain_node("acctBkgd", "rect", "alignAcc1")
    acct = text_node("acctTx", "rect", pres='axis="des" ptType="node"', shape_attrs=' hideGeom="1"')

    def pyr(algorithm, inner):
        return (
            '<dgm:layoutNode name="diagram"><dgm:varLst><dgm:dir/><dgm:resizeHandles val="exact"/></dgm:varLst>'
            f'<dgm:forEach name="levels" axis="ch" ptType="node">{inner}</dgm:forEach>{algorithm}'
            '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/>'
            f"<dgm:constrLst>{cons}</dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>"
        )

    add("e-late-lvl", pyr(alg("pyra", pyraLvlNode="level"), level), items(3))
    add("e-late-all", pyr(alg("pyra", pyraLvlNode="level", pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"),
                          level + back + acct), items(3, subs=1))
    add("e-late-all-aft", pyr(alg("pyra", pyraAcctPos="aft", pyraAcctTxMar="stack", pyraLvlNode="level",
                                  pyraAcctBkgdNode="acctBkgd", pyraAcctTxNode="acctTx"), level + back + acct), items(3, subs=1))
    add("e-early-pos", pyr(alg("pyra", pyraAcctPos="aft", pyraAcctTxMar="stack"), level), items(3))
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def grow_def(font, margin=None, bullets=True, shape="rect", height=None):
    """A text node that grows to its text (`rule type="h" val="INF"`) in a flow of one, at a
    font size and margins the constraints give; `margin` is a factor of the font size, or 0."""
    f = {"for": "ch"}
    cons = (
        constr("w", **f, forName="node", refType="w")
        + constr("primFontSz", **f, forName="node", val=str(font))
        + constr("secFontSz", **f, forName="node", val=str(font))
        + (constr("h", **f, forName="node", val=str(height)) if height else "")
    )
    fact = "0" if margin is None else str(margin)
    marg = "".join(constr(k, refType="primFontSz", fact=fact) for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    if margin is None:
        marg = "".join(constr(k, val="0") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    param = params(stBulletLvl="1") if bullets else ""
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        f'<dgm:alg type="tx">{param}</dgm:alg>'
        f'<dgm:shape type="{shape}" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/>'
        f"<dgm:constrLst>{marg}</dgm:constrLst>"
        '<dgm:ruleLst><dgm:rule type="h" val="INF" fact="NaN" max="NaN"/></dgm:ruleLst>'
        "</dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromT"), cons, body)


def grow_cases():
    """Text nodes that grow to their text: the height PowerPoint gives a node of `k`
    paragraphs at one size, with and without margins, and of one paragraph that wraps."""
    cases = []

    def add(key, layout, data, frame="base"):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES[frame], "colors": None})

    for font in (10, 12, 14, 20, 24, 31):
        for k in (1, 2, 3, 4, 6, 8):
            data = [tree(("Plan", [f"Plan {i}" for i in range(1, k)]))]
            add(f"grow-{font}-{k}", grow_def(font), data)
            add(f"grow-m-{font}-{k}", grow_def(font, margin=0.3), data)
    long_text = "Measure Adjust Grow Rest Learn Build Check Ship Plan Measure Adjust Grow"
    for font in (12, 14, 20, 24):
        add(f"grow-wrap-{font}", grow_def(font), [tree((long_text, []))], "tall")
        add(f"grow-wrap-two-{font}", grow_def(font), [tree((long_text, [long_text]))], "tall")
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def grow2_cases():
    """Text nodes that start shorter than their text, so that every one grows: the height
    PowerPoint gives a node of `k` paragraphs at one size from a starting height."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    for font in (12, 20):
        for start in (10, 25):
            for k in range(1, 13):
                data = [tree(("Plan", [f"Plan {i}" for i in range(1, k)]))]
                add(f"grow2-{font}-{start}-{k}", grow_def(font, height=start), data)
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fit_def(height, bullets=True, own=False, margins=False, width=None, shares=None, same=False):
    """A text node of a given height whose font steps down from 65 pt to fit its text (its own
    `primFontSz` rule): `own` shows the point and its descendants, otherwise only the
    descendants; `bullets` starts the bullets at the first level shown; `margins` gives the
    node a left margin of half its font size and a right margin that refers to the left one,
    whose saved value shows the font size the fit ended at before it was rounded."""
    f = {"for": "ch"}
    wide = constr("w", **f, forName="node", refType="w") if width is None else constr("w", **f, forName="node", val=str(width))
    cons = (
        wide
        + constr("h", **f, forName="node", val=str(height))
        + constr("primFontSz", **f, forName="node", val="65")
    )
    marg = "".join(constr(k, val="0") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    if shares:
        marg = "".join(
            constr(k, refType="primFontSz", fact=str(v)) for k, v in zip(("lMarg", "tMarg", "rMarg", "bMarg"), shares)
        )
    elif margins:
        marg = (
            constr("tMarg", val="0")
            + constr("bMarg", val="0")
            + constr("lMarg", refType="primFontSz", fact="0.5")
            + constr("rMarg", refType="lMarg")
        )
    param = params(stBulletLvl="1") if bullets else ""
    pres = 'axis="desOrSelf" ptType="node"' if own else 'axis="des" ptType="node"'
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        f'<dgm:alg type="tx">{param}</dgm:alg>'
        '<dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape>'
        f"<dgm:presOf {pres}/>"
        f"<dgm:constrLst>{marg}</dgm:constrLst>"
        '<dgm:ruleLst><dgm:rule type="primFontSz" val="5" fact="NaN" max="NaN"/></dgm:ruleLst>'
        "</dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromT"), cons, body)


def fit_cases():
    """The font size PowerPoint steps a text node down to, by the node's height and the
    number of paragraphs: the line height and the spaces it sets for bullets and plain text."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    for k in (1, 2, 3, 4):
        data = [tree(("Plan", [f"Plan {i}" for i in range(1, k + 1)]))]
        for height in range(10, 52, 2):
            add(f"fit-b{k}-{height}", fit_def(height, bullets=True), data)
            add(f"fit-o{k}-{height}", fit_def(height, bullets=False, own=True), data)
    org = [tree(("Lead", [("Ann", ["Al", "Ash"]), ("Bob", ["Bea", "Ben"]), "Cy"]))]
    two = [tree(("Lead", [("Ann", ["Al", "Ash"])]))]
    for height in range(10, 62, 2):
        add(f"fit-org-b-{height}", fit_def(height, bullets=True), org)
        add(f"fit-org-o-{height}", fit_def(height, bullets=False, own=True), org)
        add(f"fit-two-b-{height}", fit_def(height, bullets=True), two)
        add(f"fit-two-o-{height}", fit_def(height, bullets=False, own=True), two)
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fitm_cases():
    """The fit cases with margins that follow the font size (`fit_def(margins=True)`): the
    right margin saved with each node is half the font size the fit ended at, unrounded."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    for k in (1, 2, 3, 4):
        data = [tree(("Plan", [f"Plan {i}" for i in range(1, k + 1)]))]
        for height in range(12, 52, 3):
            add(f"fitm-b{k}-{height}", fit_def(height, bullets=True, margins=True), data)
            add(f"fitm-o{k}-{height}", fit_def(height, bullets=False, own=True, margins=True), data)
    org = [tree(("Lead", [("Ann", ["Al", "Ash"]), ("Bob", ["Bea", "Ben"]), "Cy"]))]
    for height in range(12, 62, 4):
        add(f"fitm-org-b-{height}", fit_def(height, bullets=True, margins=True), org)
        add(f"fitm-org-o-{height}", fit_def(height, bullets=False, own=True, margins=True), org)
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fitw_cases():
    """Bulleted paragraphs in boxes of a given width and height, the margins following the
    font size (0.2, 0.05, 0.1 and 0.05 of it): the font a box ends at where the width is just
    enough for a word beside the bullet's indent, or not."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    for k in (2, 3):
        data = [tree(("Plan", [f"Plan {i}" for i in range(1, k + 1)]))]
        for height in (20, 24, 28, 32):
            for width in range(18, 46, 2):
                add(
                    f"fitw-{k}-{height}-{width}",
                    fit_def(height, bullets=True, width=width, shares=(0.2, 0.05, 0.1, 0.05)),
                    data,
                )
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fitv_cases():
    """The font a box of a given width ends at where the width alone decides it: two bulleted
    paragraphs of a long word and a digit in a box so tall that the height never binds, the
    width stepped by a tenth of a millimetre, so that the width at which a word fits beside the
    bullet's indent shows."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    data = [tree(("Check", ["Check 1", "Check 2"]))]
    for width in range(190, 330, 2):
        mm = width / 10
        add(
            f"fitv-{width}",
            fit_def(70, bullets=True, width=mm, shares=(0.2, 0.05, 0.1, 0.05)),
            data,
        )
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fitu_cases():
    """The `fitv` cases with a constraint `secFontSz` that refers to `primFontSz`."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    data = [tree(("Check", ["Check 1", "Check 2"]))]
    for width in range(190, 330, 2):
        add(
            f"fitu-{width}",
            fit_def(70, bullets=True, width=width / 10, shares=(0.2, 0.05, 0.1, 0.05), same=True),
            data,
        )
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def ruw_def(rules, user_w, share=0.1, wval=None):
    """A text node whose width is a share of a width its parent pushes to it (`userW`), with
    the node's own rules as given: `rules` is a list of (type, attribute, value)."""
    f = {"for": "ch"}
    cons = (
        constr("userW", **f, forName="node", val=str(user_w))
        + constr("h", **f, forName="node", val="33")
        + constr("primFontSz", **f, forName="node", val="65")
    )
    width = constr("w", val=str(wval)) if wval is not None else constr("w", refType="userW", fact=str(share))
    margs = (
        constr("lMarg", refType="primFontSz", fact="0.3")
        + constr("rMarg", refType="primFontSz", fact="0.3")
        + constr("tMarg", val="0")
        + constr("bMarg", val="0")
    )
    rl = "".join(f'<dgm:rule type="{t}" {a}="{v}"/>' for t, a, v in rules)
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"/><dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/>'
        f"<dgm:constrLst>{constr('userW')}{width}{margs}</dgm:constrLst>"
        f"<dgm:ruleLst>{rl}</dgm:ruleLst></dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromT", horzAlign="l"), cons, body)


def ruw_cases():
    """What a rule on a width does to a text node that starts narrower than its text needs."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    fs = ("primFontSz", "val", "5")
    variants = {
        "wf1-fs": ([("w", "fact", "1"), fs], {}),
        "fs": ([fs], {}),
        "wf1": ([("w", "fact", "1")], {}),
        "wf05-fs": ([("w", "fact", "0.5"), fs], {}),
        "wf2-fs": ([("w", "fact", "2"), fs], {}),
        "fs-wf1": ([fs, ("w", "fact", "1")], {}),
        "wf1-fs-s3": ([("w", "fact", "1"), fs], {"share": 0.3}),
        "wf1-fs-v4": ([("w", "fact", "1"), fs], {"wval": 4}),
        "wf08-fs": ([("w", "fact", "0.8"), fs], {}),
    }
    data = [tree(("Plan", ["Plan 1", "Plan 2"]))]
    for user_w in (40, 25):
        for name, (rules, kw) in variants.items():
            add(f"ruw-{name}-{user_w}", ruw_def(rules, user_w, **kw), data)
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def fitx_def(width_mm, margin=None, shape="rect"):
    """One word in a box `width_mm` wide and 70 mm tall, its font stepping down from 65 pt to
    its rule's 5 pt: the font it ends at shows whether the word fits the box at a size, and
    the box's width is set to the 36000th of a millimetre (one EMU). `margin` sets the left
    and right margins as a share of the font size; without it there are none."""
    f = {"for": "ch"}
    cons = (
        constr("w", **f, forName="node", val=f"{width_mm:.6f}")
        + constr("h", **f, forName="node", val="70")
        + constr("primFontSz", **f, forName="node", val="65")
    )
    marg = "".join(constr(k, val="0") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    if margin is not None:
        marg = (
            constr("tMarg", val="0")
            + constr("bMarg", val="0")
            + constr("lMarg", refType="primFontSz", fact=str(margin))
            + constr("rMarg", refType="primFontSz", fact=str(margin))
        )
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"/>'
        f'<dgm:shape type="{shape}" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/>'
        f"<dgm:constrLst>{marg}</dgm:constrLst>"
        '<dgm:ruleLst><dgm:rule type="primFontSz" val="5" fact="NaN" max="NaN"/></dgm:ruleLst>'
        "</dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromT"), cons, body)


# Carlito's advances (the same as Calibri's) of the probe's words, in font units of 2048.
FITX_WORDS = {"Check": 4984}


def over_def(variant):
    """A text node in a flow whose text fits at no size its rules allow, in the variants that
    separate where PowerPoint's last scale of 1023/1024 enters (`over-*`)."""
    f = {"for": "ch"}
    rules = {
        "norule": "",
        "fromL": "",
        "two": "",
        "nested": "",
        "w2": '<dgm:rule type="w" fact="1"/><dgm:rule type="w" fact="1.5"/>',
        "hf": '<dgm:rule type="h" fact="1.5"/>',
        "wh": '<dgm:rule type="w" fact="1"/><dgm:rule type="h" fact="1.5"/>',
    }[variant]
    marg = "".join(constr(k, val="0") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    width = constr("w", refType="userW", fact="0.1") if variant in ("w2", "wh") else ""
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"/><dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/>'
        f"<dgm:constrLst>{constr('userW')}{width}{marg}</dgm:constrLst>"
        f"<dgm:ruleLst>{rules}</dgm:ruleLst></dgm:layoutNode>"
    )
    lin_dir = "fromL" if variant == "fromL" else "fromT"
    size = constr("primFontSz", **f, forName="node", val="40")
    if variant == "fromL":
        cons = constr("w", **f, forName="node", val="20") + constr("h", **f, forName="node", refType="h") + size
    elif variant in ("w2", "wh"):
        cons = constr("userW", **f, forName="node", val="40") + constr("h", **f, forName="node", val="33") + size
    elif variant == "two":
        cons = (constr("w", **f, forName="node", refType="w") + constr("h", **f, forName="node", val="40") + size)
    elif variant == "nested":
        cons = constr("w", **f, forName="comp", refType="w") + constr("h", **f, forName="comp", val="40")
        inner = (
            constr("w", **f, forName="node", refType="w") + constr("h", **f, forName="node", refType="h")
            + constr("l", **f, forName="node", val="0") + constr("t", **f, forName="node", val="0")
            + size
        )
        comp = (
            '<dgm:layoutNode name="comp"><dgm:alg type="composite"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape>'
            f"<dgm:presOf/><dgm:constrLst>{inner}</dgm:constrLst><dgm:ruleLst/>{node}</dgm:layoutNode>"
        )
        body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{comp}</dgm:forEach>'
        return diagram("diagram", alg("lin", linDir=lin_dir), cons, body)
    else:
        cons = constr("w", **f, forName="node", refType="w") + constr("h", **f, forName="node", val="40") + size
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir=lin_dir), cons, body)


def fitx_cases():
    """Where a word fits a box: one word at a size, in boxes from 400 EMU narrower to 300 EMU
    wider than its advances add up to, 10 EMU apart (`fitx-<word>-<pt>-<offset>`); and text
    that fits at no size in flows that separate where the last scale of 1023/1024 enters
    (`over-<variant>`)."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    for word, units in FITX_WORDS.items():
        for pt in (17, 23, 41):
            exact = units * pt * 12700 / 2048
            for offset in range(-400, 301, 10):
                emu = exact + offset
                add(f"fitx-{word}-{pt}-{offset}", fitx_def(emu / 36000), [tree((word, []))])
    long_text = [tree(("Plan Build Check Ship Learn Measure Adjust Grow Rest", [f"Plan {i}" for i in range(1, 9)]))]
    for variant in ("norule", "fromL", "w2", "hf", "wh", "nested"):
        add(f"over-{variant}", over_def(variant), long_text)
    add("over-two", over_def("two"), long_text + [tree(("Ship", []))])
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


# Carlito's advances of the second probe word, in font units of 2048.
FITX2_WORDS = {"Check": 4984, "Measure": 7361}

# The share of an ellipse's width its text rectangle takes (cos 45 degrees).
ELLIPSE_TEXT = 0.7071067811865476


def capped_grow_def():
    """A heading 10 mm tall that grows to its text (`rule h INF`) but is held to 0.4 of its
    width by its own constraint, with far more text than the cap holds."""
    f = {"for": "ch"}
    cons = (
        constr("w", **f, forName="node", refType="w")
        + constr("h", **f, forName="node", val="10")
    )
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"/><dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/><dgm:constrLst>'
        + constr("h", op="lte", refType="w", fact="0.4")
        + constr("primFontSz", val="20")
        + constr("tMarg", val="0")
        + constr("bMarg", val="0")
        + '</dgm:constrLst><dgm:ruleLst><dgm:rule type="h" val="INF" fact="NaN" max="NaN"/></dgm:ruleLst>'
        "</dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromT"), cons, body)


def ruled_pair_def(lin_dir):
    """Two text nodes of one definition with a rule `w` of `fact` 1 on a width that is 0.1 of
    a 40 mm `userW`: the first holds text that fits at no size, the second one that fits."""
    f = {"for": "ch"}
    marg = "".join(constr(k, val="0") for k in ("tMarg", "bMarg", "lMarg", "rMarg"))
    node = (
        '<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst>'
        '<dgm:alg type="tx"/><dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape>'
        '<dgm:presOf axis="desOrSelf" ptType="node"/>'
        f"<dgm:constrLst>{constr('userW')}{constr('w', refType='userW', fact='0.1')}{marg}</dgm:constrLst>"
        '<dgm:ruleLst><dgm:rule type="w" fact="1"/></dgm:ruleLst></dgm:layoutNode>'
    )
    cons = (
        constr("userW", **f, forName="node", val="40")
        + constr("h", **f, forName="node", val="33")
        + constr("primFontSz", **f, forName="node", val="40")
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{node}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir=lin_dir), cons, body)


def fitx2_cases():
    """The second round of `fitx`: "Check" at 19 pt in a box without margins, with margins of
    0.3 of the font size, and in an ellipse without and with them, the room the text has
    running from 160 EMU less to 60 EMU more than the word's advances, 10 EMU apart
    (`fitx2-<shape>-<word>-<pt>-<offset>`); "Measure" at 17, 23 and 41 pt in a box without
    margins; a node whose rule on its width finds nowhere its text fits beside one whose text
    fits, in flows from the top and from the left (`over-pair-<dir>`); and a growing heading
    held by its own constraint below what its text needs (`over-capped`)."""
    cases = []

    def add(key, layout, data):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES["base"], "colors": None})

    check = FITX2_WORDS["Check"] * 19 * 12700 / 2048
    for name, margin, shape in (("box", None, "rect"), ("boxm", 0.3, "rect"),
                                ("ell", None, "ellipse"), ("ellm", 0.3, "ellipse")):
        for offset in range(-160, 61, 10):
            room = check + offset + (2 * 0.3 * 19 * 12700 if margin else 0)
            width = room / ELLIPSE_TEXT if shape == "ellipse" else room
            add(f"fitx2-{name}-Check-19-{offset}", fitx_def(width / 36000, margin, shape),
                [tree(("Check", []))])
    for pt in (17, 23, 41):
        exact = FITX2_WORDS["Measure"] * pt * 12700 / 2048
        for offset in range(-160, 61, 10):
            add(f"fitx2-box-Measure-{pt}-{offset}", fitx_def((exact + offset) / 36000),
                [tree(("Measure", []))])
    long_text = tree(("Plan Build Check Ship Learn Measure Adjust Grow Rest", [f"Plan {i}" for i in range(1, 9)]))
    for lin_dir in ("fromT", "fromL"):
        add(f"over-pair-{lin_dir}", ruled_pair_def(lin_dir), [long_text, tree(("A", []))])
    add("over-capped", capped_grow_def(), [tree(("Plan", [f"Plan {i}" for i in range(1, 41)]))])
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def rdes_def(variant):
    """Descendant lengths read from a child's width, under a row the shared search scales: the
    row holds `comp` nodes as wide as the row, so that they shrink to fit; each holds a column
    (`inner`, a `lin` from the top) of a space and a box whose heights the row's list writes for
    all descendants (`for="des"`) as a share of the comp's width or height."""
    f = {"for": "ch"}
    d = {"for": "des"}
    ref = "w" if variant == "w" else "h"
    cons = (
        constr("w", **f, forName="comp", refType="w")
        + constr("h", **f, forName="comp", refType="h")
        + constr("h", **d, forName="vsp", refType=ref, refFor="ch", refForName="comp", fact="0.5")
        + constr("h", **d, forName="box", refType=ref, refFor="ch", refForName="comp", fact="0.2")
    )
    inner = (
        '<dgm:layoutNode name="inner"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg>'
        '<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst>'
        + constr("w", **f, forName="vsp", refType="w")
        + constr("w", **f, forName="box", refType="w")
        + "</dgm:constrLst><dgm:ruleLst/>"
        '<dgm:layoutNode name="vsp"><dgm:alg type="sp"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape>'
        "<dgm:presOf/><dgm:constrLst/><dgm:ruleLst/></dgm:layoutNode>"
        '<dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="sp"/>'
        '<dgm:shape type="rect" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/>'
        "<dgm:constrLst/><dgm:ruleLst/></dgm:layoutNode></dgm:layoutNode>"
    )
    comp = (
        '<dgm:layoutNode name="comp"><dgm:alg type="composite"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape>'
        "<dgm:presOf/><dgm:constrLst>"
        + constr("w", **f, forName="inner", refType="w")
        + constr("h", **f, forName="inner", refType="h")
        + constr("l", **f, forName="inner", val="0")
        + constr("t", **f, forName="inner", val="0")
        + "</dgm:constrLst><dgm:ruleLst/>"
        + inner
        + "</dgm:layoutNode>"
    )
    body = f'<dgm:forEach name="nodes" axis="ch" ptType="node">{comp}</dgm:forEach>'
    return diagram("diagram", alg("lin", linDir="fromL"), cons, body)


def rdes_cases():
    """How a length the row writes for its descendants follows the search that scales the row."""
    cases = []
    for variant in ("w", "h"):
        for n in (2, 4):
            data = items(n)
            cases.append({"key": f"rdes-{variant}-{n}", "layout": rdes_def(variant), "data": data,
                          "frame": FRAMES["base"], "colors": None})
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def builtin_cases():
    """Every layout definition in the folder `TYPESLIDES_SMARTART_LAYOUTS` names (a copy of the
    layouts an installed PowerPoint carries, kept outside the repository), each with a list
    of items and sub-items and with an organisation tree. Local measurement only: the
    definitions are read at run time and never written into the repository."""
    import os
    import re

    folder = os.environ["TYPESLIDES_SMARTART_LAYOUTS"]
    data_sets = {
        "list": items(4, subs=2),
        "org": [tree(t) for t in [("Lead", ["*Help", ("Ann", ["Al", "Ash"]), ("Bob", ["Bea", "Ben"]), "Cy"])]],
    }
    cases = []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".glo"):
            continue
        text = open(os.path.join(folder, name), encoding="utf-8-sig").read()
        uid = re.search(r'uniqueId="([^"]*)"', text).group(1)
        for data_name, data in data_sets.items():
            cases.append({"key": f"{name[:-4]}-{data_name}", "layout": text, "uid": uid, "data": data,
                          "frame": FRAMES["base"], "colors": None})
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases


def consts_cases():
    """Cases that bracket three constants of the layout engine.

    - `growcap-<start>-<lines>`: a text node `start` mm tall that must grow to `lines` lines of
      31 pt text (about 13.1 mm a line), whose doublings of `start` fall either side of 3556 mm.
    - `arc-<span>-<n>-<frame>`: `n` nodes on a partial cycle of `span` degrees from 0, in each
      frame, so the radius the arc's search starts from is read for one, two and three nodes.
    - `ring-<route>-<beg>-<end>-<n>`: a ring of `n` nodes whose two-dimensional connectors take
      the route `curve` or `longCurve` with an arrow head at the start, the end, both or neither.
    """
    cases = []

    def add(key, layout, data, frame="base"):
        cases.append({"key": key, "layout": layout, "data": data, "frame": FRAMES[frame], "colors": None})

    for start in (885, 890, 1770, 1780):
        for lines in (200, 320):
            data = [tree(("Plan", [f"Plan {i}" for i in range(1, lines)]))]
            add(f"growcap-{start}-{lines}", grow_def(31, height=start), data)
    for span in (90, 180, 270, -120):
        for n in (1, 2, 3):
            for frame in ("base", "wide", "tall"):
                add(f"arc-{span}-{n}-{frame}", cycle_def(stAng="0", spanAng=str(span)), items(n), frame)
    for route in ("curve", "longCurve"):
        for beg, end in (("arr", "noArr"), ("noArr", "arr"), ("arr", "arr"), ("noArr", "noArr")):
            for n in (3, 5):
                add(f"ring-{route}-{beg}-{end}-{n}",
                    conn_cycle_def("2D", connRout=route, begSty=beg, endSty=end), items(n))
    for i, c in enumerate(cases, start=1):
        c["slide"] = i
    return cases
