"""Writes the brush probe decks (README.md) over a deck holding one content part (`base`, the
ink keep probe's `typeslides-written.pptx`): its first slide's part holds traces that each exercise one
InkML brush property or channel, over a blue rectangle.

    python3 -I brushes.py <base.pptx> <out-dir> <name>...
"""
import os
import sys
import zipfile

BASE = None
NS = 'xmlns:inkml="http://www.w3.org/2003/InkML"'
EMU = 360


def brush(bid, props):
    body = "".join(
        f'<inkml:brushProperty name="{k}" value="{v}"{" units=\"cm\"" if k in ("width", "height") else ""}/>'
        for k, v in props
    )
    return f'<inkml:brush xml:id="{bid}">{body}</inkml:brush>'


def context(cid, channels):
    fmt = "".join(
        f'<inkml:channel name="{n}" type="integer" min="{lo}" max="{hi}"{" units=\"" + u + "\"" if u else ""}/>'
        for n, lo, hi, u in channels
    )
    props = (
        '<inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/>'
        '<inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/>'
    )
    extra = "".join(
        f'<inkml:channelProperty channel="{n}" name="resolution" value="{r}" units="{u}"/>'
        for n, _, _, u2 in channels
        for r, u in [RES.get(n, (None, None))]
        if r
    )
    return (
        f'<inkml:context xml:id="{cid}"><inkml:inkSource xml:id="src{cid}"><inkml:traceFormat>{fmt}'
        f"</inkml:traceFormat><inkml:channelProperties>{props}{extra}</inkml:channelProperties>"
        "</inkml:inkSource></inkml:context>"
    )


RES = {"OTx": ("57.29578", "1/deg"), "OTy": ("57.29578", "1/deg"), "W": ("1000", "1/cm")}
XY = [("X", "-2.14748E9", "2.14748E9", "cm"), ("Y", "-2.14748E9", "2.14748E9", "cm")]
F = [("F", "0", "32767", "dev")]


def line(x0, x1, y, n=2):
    return [(round(x0 + (x1 - x0) * i / (n - 1)), y) for i in range(n)]


def zigzag(x0, x1, y, amp, n):
    return [(round(x0 + (x1 - x0) * i / (n - 1)), y + (amp if i % 2 else -amp)) for i in range(n)]


def trace(ctx, br, pts, extra=None):
    vals = []
    for i, (x, y) in enumerate(pts):
        e = extra(i, len(pts)) if extra else []
        vals.append(" ".join(str(v) for v in (x, y, *e)))
    return f'<inkml:trace contextRef="#{ctx}" brushRef="#{br}">{",".join(vals)}</inkml:trace>'


def deck_a():
    pen = [("width", "0.1"), ("height", "0.1"), ("color", "#000000")]
    yellow = [("width", "0.08819"), ("height", "0.35278"), ("color", "#FFFF00"), ("tip", "rectangle")]
    brushes = [
        brush("pen", pen),
        brush("penIgnore", pen + [("ignorePressure", "1")]),
        brush("rect", [("width", "0.1"), ("height", "0.5"), ("color", "#000000"), ("tip", "rectangle")]),
        brush("ellipse", [("width", "0.1"), ("height", "0.5"), ("color", "#000000"), ("tip", "ellipse")]),
        brush("fit", pen + [("fitToCurve", "1")]),
        brush("copy", yellow + [("rasterOp", "copyPen")]),
        brush("mask", yellow + [("rasterOp", "maskPen")]),
        brush("copyT", yellow + [("rasterOp", "copyPen"), ("transparency", "128")]),
        brush("maskT", yellow + [("rasterOp", "maskPen"), ("transparency", "128")]),
        brush("pencil", [("width", "0.2"), ("height", "0.2"), ("color", "#0000FF"), ("inkEffects", "pencil")]),
        brush("galaxy", [("width", "0.3"), ("height", "0.3"), ("color", "#FF0000"), ("inkEffects", "galaxy")]),
        brush("rainbow", [("width", "0.3"), ("height", "0.3"), ("color", "#FF0000"), ("inkEffects", "rainbow")]),
        brush("gold", [("width", "0.3"), ("height", "0.3"), ("color", "#FF0000"), ("inkEffects", "gold")]),
    ]
    contexts = [context("cF", XY + F), context("cXY", XY)]
    full = lambda i, n: [32767]
    t = []
    t.append(trace("cF", "pen", line(2000, 14000, 2000), full))
    t.append(trace("cF", "pen", line(2000, 14000, 3500), lambda i, n: [16383]))
    t.append(trace("cF", "pen", line(2000, 14000, 5000), lambda i, n: [4096]))
    t.append(trace("cF", "pen", line(2000, 14000, 6500, 25), lambda i, n: [round(32767 * i / (n - 1))]))
    t.append(trace("cF", "penIgnore", line(2000, 14000, 8000, 25), lambda i, n: [round(32767 * i / (n - 1))]))
    t.append(trace("cXY", "pen", line(2000, 14000, 9500)))
    t.append(trace("cXY", "rect", zigzag(2000, 14000, 11000, 400, 7)))
    t.append(trace("cXY", "ellipse", zigzag(2000, 14000, 12800, 400, 7)))
    t.append(trace("cXY", "fit", zigzag(2000, 14000, 14600, 600, 7)))
    t.append(trace("cXY", "pen", zigzag(2000, 14000, 16400, 600, 7)))
    for i, b in enumerate(["copy", "mask", "copyT", "maskT", "pencil", "galaxy", "rainbow", "gold"]):
        t.append(trace("cXY", b, line(18000, 30000, 2000 + i * 1800, 13)))
    return contexts, brushes, t


def deck_b():
    pen = [("width", "0.1"), ("height", "0.1"), ("color", "#000000")]
    brushes = [brush("pen", pen)]
    tilt = XY + [("OTx", "-90", "90", "deg"), ("OTy", "-90", "90", "deg")]
    wide = XY + [("W", "0", "1000", "cm")]
    contexts = [context("cT", tilt), context("cW", wide)]
    t = [
        trace("cT", "pen", line(2000, 14000, 3000, 13), lambda i, n: [0, 0]),
        trace("cT", "pen", line(2000, 14000, 5000, 13), lambda i, n: [60, 0]),
        trace("cT", "pen", line(2000, 14000, 7000, 13), lambda i, n: [0, 60]),
        trace("cW", "pen", line(2000, 14000, 10000, 13), lambda i, n: [round(1000 * i / (n - 1))]),
    ]
    return contexts, brushes, t


def bbox(traces_pts):
    xs = [p[0] for pts in traces_pts for p in pts]
    ys = [p[1] for pts in traces_pts for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


def write(dst, contexts, brushes, traces):
    import re

    ink = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<inkml:ink {NS}><inkml:definitions>{"".join(contexts)}{"".join(brushes)}</inkml:definitions>'
        f'{"".join(traces)}</inkml:ink>'
    )
    pts = []
    for tr in traces:
        body = re.search(r">([^<]*)</inkml:trace>", tr).group(1)
        pts.append([tuple(int(v) for v in p.split()[:2]) for p in body.split(",")])
    x0, y0, x1, y1 = bbox(pts)
    zin = zipfile.ZipFile(BASE)
    out = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    rect = (
        '<p:sp><p:nvSpPr><p:cNvPr id="9" name="Blue"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{17000 * EMU}" y="{1000 * EMU}"/><a:ext cx="{14000 * EMU}" cy="{9000 * EMU}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
    )
    for info in zin.infolist():
        data = zin.read(info.filename)
        if info.filename == "ppt/ink/ink1.xml":
            data = ink.encode()
        elif info.filename == "ppt/slides/slide1.xml":
            s = data.decode()
            s = s.replace("<mc:AlternateContent", rect + "<mc:AlternateContent", 1)
            s = re.sub(r'x="2540160" y="2540160"', f'x="{x0 * EMU}" y="{y0 * EMU}"', s)
            s = re.sub(r'cx="7620120" cy="1270080"', f'cx="{(x1 - x0) * EMU}" cy="{(y1 - y0) * EMU}"', s)
            s = s.replace("Ink probe slide 1", os.path.basename(dst))
            data = s.encode()
        out.writestr(info, data)
    out.close()


def single(name):
    """One deck per property over the plain pen PowerPoint writes itself."""
    pen = [("width", "0.1"), ("height", "0.1"), ("color", "#000000")]
    yellow = [("width", "0.08819"), ("height", "0.35278"), ("color", "#FFFF00"), ("tip", "rectangle")]
    xy = [context("cXY", XY)]
    plain = trace("cXY", "pen", line(2000, 14000, 2000))
    if name == "pressure":
        ctx = [context("cF", XY + F)]
        brushes = [brush("pen", pen), brush("penIgnore", pen + [("ignorePressure", "1")])]
        ramp = lambda i, n: [round(32767 * i / (n - 1))]
        t = [
            trace("cF", "pen", line(2000, 14000, 2000), lambda i, n: [32767]),
            trace("cF", "pen", line(2000, 14000, 3500), lambda i, n: [16383]),
            trace("cF", "pen", line(2000, 14000, 5000), lambda i, n: [4096]),
            trace("cF", "pen", line(2000, 14000, 6500, 25), ramp),
            trace("cF", "penIgnore", line(2000, 14000, 8000, 25), ramp),
        ]
        return ctx, brushes, t
    if name == "tips":
        brushes = [
            brush("pen", pen),
            brush("rect", [("width", "0.1"), ("height", "0.5"), ("color", "#000000"), ("tip", "rectangle")]),
            brush("ellipse", [("width", "0.1"), ("height", "0.5"), ("color", "#000000"), ("tip", "ellipse")]),
        ]
        return xy, brushes, [plain, trace("cXY", "rect", zigzag(2000, 14000, 5000, 400, 7)),
                             trace("cXY", "ellipse", zigzag(2000, 14000, 8000, 400, 7))]
    if name == "fit":
        brushes = [brush("pen", pen), brush("fit", pen + [("fitToCurve", "1")])]
        return xy, brushes, [trace("cXY", "fit", zigzag(2000, 14000, 4000, 600, 7)),
                             trace("cXY", "pen", zigzag(2000, 14000, 8000, 600, 7))]
    if name in ("tipaxes", "tipaxes-hl", "tipaxes-t", "tipaxes-f"):
        props = lambda w, h, tip, c="#000000": [("width", w), ("height", h), ("color", c), ("tip", tip)]
        brushes = [
            brush("ew", props("0.1", "0.5", "ellipse")),
            brush("eh", props("0.5", "0.1", "ellipse")),
            brush("rw", props("0.1", "0.5", "rectangle")),
            brush("e2", props("0.3", "0.3", "ellipse")),
        ]
        t = [
            trace("cXY", "ew", line(2000, 14000, 2000, 13)),
            trace("cXY", "ew", [(3000, 4000 + i * 500) for i in range(13)]),
            trace("cXY", "eh", line(6000, 14000, 4000, 13)),
            trace("cXY", "eh", [(7000, 6000 + i * 500) for i in range(13)]),
            trace("cXY", "rw", line(9000, 14000, 8000, 13)),
            trace("cXY", "rw", [(11000, 9500 + i * 400) for i in range(13)]),
            trace("cXY", "e2", line(2000, 6000, 12000, 13)),
        ]
        if name == "tipaxes-t":
            brushes.append(brush("tr", [("width", "0.2"), ("height", "0.2"), ("color", "#FF0000"), ("transparency", "128")]))
            t.append(trace("cXY", "tr", line(2000, 14000, 14000, 13)))
        if name == "tipaxes-f":
            full = lambda i, n: [32767]
            ctx = [context("cF", XY + F)]
            return ctx, brushes, [trace("cF", b, pts, full) for b, pts in zip(
                ["ew", "ew", "eh", "eh", "rw", "rw", "e2"],
                [line(2000, 14000, 2000, 13), [(3000, 4000 + i * 500) for i in range(13)],
                 line(6000, 14000, 4000, 13), [(7000, 6000 + i * 500) for i in range(13)],
                 line(9000, 14000, 8000, 13), [(11000, 9500 + i * 400) for i in range(13)],
                 line(2000, 6000, 12000, 13)])]
        if name == "tipaxes-hl":
            brushes.append(brush("hl", [("width", "0.08819"), ("height", "0.35278"), ("color", "#FFFF00"),
                                         ("tip", "rectangle"), ("rasterOp", "maskPen")]))
            t.append(trace("cXY", "hl", line(2000, 14000, 14000, 13)))
        return xy, brushes, t
    if name == "fit2":
        import math
        fitp = pen + [("fitToCurve", "1")]
        brushes = [brush("fit", fitp)]
        seed = [12345]
        def noise(a):
            seed[0] = (seed[0] * 1103515245 + 12345) & 0x7FFFFFFF
            return (seed[0] / 0x7FFFFFFF - 0.5) * 2 * a
        sine = [(2000 + i * 300, round(3000 + 800 * math.sin(i * 0.35) + noise(80))) for i in range(40)]
        ell = [(2000 + i * 400, 7000) for i in range(10)] + [(5600, 7000 + i * 400) for i in range(1, 10)]
        circ = [(round(5000 + 1500 * math.cos(2 * math.pi * i / 24)), round(12000 + 1500 * math.sin(2 * math.pi * i / 24))) for i in range(25)]
        sparse = [(9000, 6000), (10000, 7200), (11500, 6500), (13000, 8000)]
        saw = [(9000 + i * 150, round(10000 + (500 if (i // 2) % 2 else -500) + noise(60))) for i in range(30)]
        return xy, brushes, [trace("cXY", "fit", p) for p in (sine, ell, circ, sparse, saw)]
    if name == "raster":
        brushes = [
            brush("copy", yellow + [("rasterOp", "copyPen")]),
            brush("mask", yellow + [("rasterOp", "maskPen")]),
            brush("copyT", yellow + [("rasterOp", "copyPen"), ("transparency", "128")]),
            brush("maskT", yellow + [("rasterOp", "maskPen"), ("transparency", "128")]),
        ]
        return xy, brushes, [trace("cXY", b, line(18000, 30000, 2000 + i * 1800, 13))
                             for i, b in enumerate(["copy", "mask", "copyT", "maskT"])]
    if name in ("pen-hl", "hl-pen", "pen-t", "t-pen"):
        kinds = {
            "pen": [("width", "0.2"), ("height", "0.2"), ("color", "#000000")],
            "hl": [("width", "0.08819"), ("height", "0.35278"), ("color", "#FFFF00"), ("tip", "rectangle"), ("rasterOp", "maskPen")],
            "t": [("width", "0.2"), ("height", "0.2"), ("color", "#FF0000"), ("transparency", "200")],
        }
        order = name.split("-")
        brushes = [brush(k, kinds[k]) for k in order]
        return xy, brushes, [trace("cXY", k, line(18000, 30000, 3000 + i * 2000, 13)) for i, k in enumerate(order)]
    if name == "alpha":
        cases = [
            ("y-rect-big", [("width", "0.1"), ("height", "0.5"), ("color", "#FFFF00"), ("tip", "rectangle")]),
            ("k-rect-hl", [("width", "0.08819"), ("height", "0.35278"), ("color", "#000000"), ("tip", "rectangle")]),
            ("y-round", [("width", "0.2"), ("height", "0.2"), ("color", "#FFFF00")]),
            ("r-rect-hl", [("width", "0.08819"), ("height", "0.35278"), ("color", "#FF0000"), ("tip", "rectangle")]),
            ("y-round-hl", [("width", "0.35278"), ("height", "0.35278"), ("color", "#FFFF00")]),
            ("y-ell-hl", [("width", "0.08819"), ("height", "0.35278"), ("color", "#FFFF00"), ("tip", "ellipse")]),
            ("r-rect-hl-mask", [("width", "0.08819"), ("height", "0.35278"), ("color", "#FF0000"), ("tip", "rectangle"), ("rasterOp", "maskPen")]),
            ("k-round-t", [("width", "0.2"), ("height", "0.2"), ("color", "#000000"), ("transparency", "128")]),
        ]
        brushes = [brush(n, props) for n, props in cases]
        return xy, brushes, [trace("cXY", n, line(18000, 30000, 1600 + i * 1100, 13)) for i, (n, _) in enumerate(cases)]
    if name in ("tilt", "wchan"):
        tilt = XY + [("OTx", "-90", "90", "deg"), ("OTy", "-90", "90", "deg")]
        wide = XY + [("W", "0", "1000", "cm")]
        if name == "tilt":
            return [context("cT", tilt)], [brush("pen", pen)], [
                trace("cT", "pen", line(2000, 14000, 4000, 13), lambda i, n: [0, 0]),
                trace("cT", "pen", line(2000, 14000, 6000, 13), lambda i, n: [60, 0]),
                trace("cT", "pen", line(2000, 14000, 8000, 13), lambda i, n: [0, 60]),
            ]
        return [context("cW", wide)], [brush("pen", pen)], [
            trace("cW", "pen", line(2000, 14000, 5000, 13), lambda i, n: [round(1000 * i / (n - 1))]),
        ]
    effect = {"pencil": "pencil", "galaxy": "galaxy", "rainbow": "rainbow", "gold": "gold"}[name]
    brushes = [brush("pen", pen), brush("fx", [("width", "0.3"), ("height", "0.3"), ("color", "#FF0000"),
                                               ("inkEffects", effect)])]
    return xy, brushes, [plain, trace("cXY", "fx", line(2000, 14000, 5000, 13))]


if __name__ == "__main__":
    BASE = sys.argv[1]
    d = sys.argv[2]
    os.makedirs(d, exist_ok=True)
    for name in sys.argv[3:]:
        if name in ("a", "b"):
            write(os.path.join(d, f"brush-{name}.pptx"), *(deck_a() if name == "a" else deck_b()))
        else:
            write(os.path.join(d, f"b-{name}.pptx"), *single(name))
