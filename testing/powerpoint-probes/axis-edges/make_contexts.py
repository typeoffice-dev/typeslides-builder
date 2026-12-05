"""Writes the outline-context probe: the T12c outline rules read in the places a slide's own
shapes are not, a chart's user shapes (`c:userShapes`) and a diagram's drawing (`dsp:drawing`),
beside the same shapes on the slide.

Usage: python3 -I make_contexts.py <feature deck dir> <out dir>
Writes <out dir>/deck.tsx, the deck `typeslides export <out dir>` builds beside copies of the feature deck's
theme.ts, check.tsx and masters/, and <out dir>/contexts.json (every probe shape in pixels at
96 dpi). The diagram is the one the feature deck's `drawing/diagram-cache` slide draws, its
parts as PowerPoint saved them, lifted from sections/drawing/diagram-cache.tsx.

The slide is 1280 by 720 pixels at 96 dpi; PowerPoint saves a picture at 330 dpi.
- slide 1: one chart frame of the slide's size, white, its plot in the bottom-right corner, its
  user shapes the probe rows: a straight connector 2.9 degrees off the axis dashed and solid, a
  flat straight connector, ellipses at 2 pt and at 2.55 device pixels, a rectangle at 2.55
  device pixels and a right arrow at 2 pt. Its picture starts at the slide's corner, on the
  slide's pixel grid.
- slide 2: one group of the slide's size with a white rectangle, the same rows as slide 1 as the
  slide's own shapes at the same places, and rows of flat curved connectors at 6.875 and 2
  device pixels and of a straight connector 2.9 degrees off the vertical.
- slide 3: the diagram, its frame on a 12 pt boundary (55 device pixels).
- slide 4: one group of the slide's size with a white rectangle and the diagram's shapes as the
  slide's own shapes at the places the diagram draws them, without their text.
Each row holds ten copies, the n-th moved by n tenths of a pixel on both axes.
"""

import json
import os
import sys

EMU_PER_PX = 9525
DEVICE_PER_PX = 330 / 96
SLIDE = (12192000, 6858000)
PHASES = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]
# The diagram's frame: on a 12 pt boundary, so a picture of it starts on a device pixel.
DIAGRAM_AT = (4 * 152400, 2 * 152400)
# Where the diagram's frame stands on the feature deck's slide, replaced by DIAGRAM_AT.
FEATURE_DIAGRAM_OFF = "off: { x: 571500, y: 3181350 }"


def emu(px):
    return round(px * EMU_PER_PX)


def device(n):
    """A line width in EMU that is `n` device pixels in a 330 dpi picture."""
    return round(n / DEVICE_PER_PX * EMU_PER_PX)


# (kind, preset, line width EMU, dash, box w, box h in px, row pitch in px)
SHARED_ROWS = [
    ("cxn-slope-dash", "straightConnector1", 28575, "dash", 100, 5, 40),
    ("cxn-slope", "straightConnector1", 12700, None, 100, 5, 40),
    ("cxn-flat", "straightConnector1", 12700, None, 100, 0, 30),
    ("ellipse-2pt", "ellipse", 25400, None, 48, 48, 62),
    ("ellipse-d255", "ellipse", device(2.55), None, 48, 48, 62),
    ("rect-d255", "rect", device(2.55), None, 60, 24, 40),
    ("arrow-2pt", "rightArrow", 25400, None, 61, 73, 90),
]
SLIDE_ROWS = [
    ("curved-flat-19050", "curvedConnector3", 19050, None, 100, 0, 30),
    ("curved-flat-d2", "curvedConnector3", device(2.0), None, 100, 0, 30),
    ("cxn-steep", "straightConnector1", 12700, None, 5, 100, 110),
]
CONNECTORS = {"straightConnector1", "curvedConnector3"}


def placed(rows, top, slide_no):
    """Every copy of every row: (row entry, box in EMU)."""
    out, y = [], top
    for row, (kind, prst, width, dash, w, h, pitch) in enumerate(rows):
        for col, phase in enumerate(PHASES):
            x = 30 + col * 120 + phase
            box = (emu(x), emu(y + phase), emu(w), emu(h))
            entry = {"slide": slide_no, "kind": kind, "preset": prst, "row": row, "phase": phase,
                     "line": width, "dash": dash, "x": box[0] / EMU_PER_PX, "y": box[1] / EMU_PER_PX,
                     "w": box[2] / EMU_PER_PX, "h": box[3] / EMU_PER_PX}
            out.append((entry, box))
        y += pitch
    return out, y


def cdr_line(width, dash):
    ln = {"solidFill": {"srgbClr": {"val": "000000"}}, "w": width}
    if dash:
        ln["prstDash"] = {"val": dash}
    return ln


def fraction(v, of):
    return repr(v / of)


def cdr_anchor(n, entry, box):
    """A relative anchor whose markers are the box's corners as fractions of the slide-sized
    chart frame."""
    x, y, w, h = box
    sp_pr = {"ln": cdr_line(entry["line"], entry["dash"]),
             "prstGeom": {"avLst": True, "prst": entry["preset"]},
             "xfrm": {"ext": {"cx": w, "cy": h}, "off": {"x": 0, "y": 0}}}
    if entry["preset"] in CONNECTORS:
        obj = {"cxnSp": {"macro": "", "nvCxnSpPr": {"cNvCxnSpPr": True, "cNvPr": {"id": n, "name": f"c{n}"}},
                         "spPr": sp_pr}}
    else:
        sp_pr["noFill"] = True
        obj = {"sp": {"macro": "", "nvSpPr": {"cNvPr": {"id": n, "name": f"s{n}"}, "cNvSpPr": True},
                      "spPr": sp_pr, "textlink": ""}}
    anchor = {"from": {"x": fraction(x, SLIDE[0]), "y": fraction(y, SLIDE[1])},
              "to": {"x": fraction(x + w, SLIDE[0]), "y": fraction(y + h, SLIDE[1])}, **obj}
    return {"relSizeAnchor": anchor}


def slide_shape(n, entry, box):
    x, y, w, h = box
    line = {"width": entry["line"], "color": "#000000"}
    if entry["dash"]:
        line["dash"] = entry["dash"]
    frame = json.dumps({"x": x, "y": y, "width": w, "height": h})
    if entry["preset"] in CONNECTORS:
        return f'<Connector key="c{n}" frame={{{frame}}} geometry="{entry["preset"]}" line={{{json.dumps(line)}}} />'
    return (f'<Shape key="s{n}" frame={{{frame}}} geometry="{entry["preset"]}" fill="none" '
            f'line={{{json.dumps(line)}}} />')


PAGE = (f'<Shape key="page" frame={{{{ x: 0, y: 0, width: {SLIDE[0]}, height: {SLIDE[1]} }}}} '
        'geometry="rect" fill="#FFFFFF" line="none" />')
GROUP_FRAME = f"{{{{ x: 0, y: 0, width: {SLIDE[0]}, height: {SLIDE[1]} }}}}"

CHART = {
    "autoTitleDeleted": {"val": True},
    "plotArea": {
        "layout": {"manualLayout": {"layoutTarget": {"val": "inner"}, "xMode": {"val": "edge"},
                                    "yMode": {"val": "edge"}, "x": {"val": 0.9}, "y": {"val": 0.9},
                                    "w": {"val": 0.08}, "h": {"val": 0.08}}},
        "barChart": [{
            "axId": [{"val": 111111111}, {"val": 222222222}], "barDir": {"val": "col"},
            "gapWidth": {"val": 150}, "grouping": {"val": "clustered"}, "varyColors": {"val": False},
            "ser": [{"idx": {"val": 0}, "order": {"val": 0},
                     "spPr": {"solidFill": {"srgbClr": {"val": "4472C4"}}},
                     "cat": {"strRef": {"f": "Sheet1!$A$2:$A$3", "strCache": {
                         "pt": [{"idx": 0, "v": "A"}, {"idx": 1, "v": "B"}], "ptCount": {"val": 2}}}},
                     "val": {"numRef": {"f": "Sheet1!$B$2:$B$3", "numCache": {
                         "formatCode": "General", "pt": [{"idx": 0, "v": "1"}, {"idx": 1, "v": "2"}],
                         "ptCount": {"val": 2}}}}}],
        }],
        "choice2": [
            {"catAx": {"axId": {"val": 111111111}, "axPos": {"val": "b"}, "crossAx": {"val": 222222222},
                       "delete": {"val": True}, "scaling": {"orientation": {"val": "minMax"}}}},
            {"valAx": {"axId": {"val": 222222222}, "axPos": {"val": "l"}, "crossAx": {"val": 111111111},
                       "delete": {"val": True}, "scaling": {"orientation": {"val": "minMax"}}}},
        ],
    },
    "plotVisOnly": {"val": True},
}
CHART_SP_PR = {"solidFill": {"srgbClr": {"val": "FFFFFF"}}, "ln": {"noFill": True}}


def diagram_module(feature_deck):
    """contexts-diagram.tsx: the feature deck's diagram as a component at a given place, and its
    drawing's shape tree."""
    with open(os.path.join(feature_deck, "sections", "drawing", "diagram-cache.tsx")) as f:
        lines = f.read().split("\n")
    imports = [ln for ln in lines if ln.startswith("import ") and "primitives/diagram" in ln]
    start = next(i for i, ln in enumerate(lines) if ln.lstrip().startswith("<Diagram "))
    end = next(i for i, ln in enumerate(lines) if ln.strip() == "</Diagram>")
    block = lines[start:end + 1]
    if FEATURE_DIAGRAM_OFF not in block[0]:
        raise SystemExit("the feature deck's diagram frame moved; update FEATURE_DIAGRAM_OFF")
    block[0] = block[0].replace(FEATURE_DIAGRAM_OFF, "off: { x, y }", 1)
    drawing = next(ln.strip() for ln in block if ln.lstrip().startswith("<DspDrawing spTree={"))
    tree = drawing[len("<DspDrawing spTree={"):-len("} />")]
    return "\n".join(imports + [
        "",
        "export const ProbeDiagram = ({ x, y }: { x: number; y: number }) => (",
        *block,
        ");",
        "",
        f"export const spTree: any = {tree};",
        "",
    ])


def deck(shared, chart_slide, slide_rows):
    anchors = [cdr_anchor(100 + i, e, b) for i, (e, b) in enumerate(chart_slide)]
    twins = [slide_shape(300 + i, e, b) for i, (e, b) in enumerate(shared + slide_rows)]
    dx, dy = DIAGRAM_AT
    return f"""// The outline-context probe deck, written by make_contexts.py; see its docstring.
import {{ Connector, Group, Presentation, Shape, Slide }} from "@typeslides/components";
import {{ CdrDrawing, Chart }} from "@typeslides/components/primitives/chart";
import {{ FeatureMaster }} from "./masters/feature";
import {{ defaultTextStyle }} from "./theme";
import {{ ProbeDiagram, spTree }} from "./contexts-diagram";

const twin = (s: any, i: number) => {{
  const {{ xfrm, ...spPr }} = s.spPr;
  return (
    <Shape
      key={{`twin-${{i}}`}}
      frame={{{{ x: xfrm.off.x + {dx}, y: xfrm.off.y + {dy}, width: xfrm.ext.cx, height: xfrm.ext.cy }}}}
      spPr={{spPr}}
      style={{s.style}}
    />
  );
}};

export default (
  <Presentation slideSize={{{{ width: "{SLIDE[0]}emu", height: "{SLIDE[1]}emu" }}}} defaultTextStyle={{defaultTextStyle}}>
    <FeatureMaster />
    <Slide key="chart" layout="check">
      <Chart name="Probe chart" frame={GROUP_FRAME} spPr={{{json.dumps(CHART_SP_PR)}}} chart={{{json.dumps(CHART)}}} workbook={{false}}>
        <CdrDrawing choice={{{json.dumps(anchors)}}} />
      </Chart>
    </Slide>
    <Slide key="twins" layout="check">
      <Group name="probe" frame={GROUP_FRAME}>
        {PAGE}
        {chr(10).join("        " + t for t in twins).lstrip()}
      </Group>
    </Slide>
    <Slide key="diagram" layout="check">
      <ProbeDiagram x={{{dx}}} y={{{dy}}} />
    </Slide>
    <Slide key="diagram-twins" layout="check">
      <Group name="probe" frame={GROUP_FRAME}>
        {PAGE}
        {{spTree.sp.map(twin)}}
      </Group>
    </Slide>
  </Presentation>
);
"""


def main(feature_deck, out):
    shared, bottom = placed(SHARED_ROWS, 20, 1)
    slide_rows, _ = placed(SLIDE_ROWS, bottom, 2)
    twins_shared = [({**e, "slide": 2}, b) for e, b in shared]
    with open(os.path.join(out, "deck.tsx"), "w") as f:
        f.write(deck(twins_shared, shared, slide_rows))
    with open(os.path.join(out, "contexts-diagram.tsx"), "w") as f:
        f.write(diagram_module(feature_deck))
    # Bare numbers are EMU as in the imported sections; the theme is authored as in the deck.
    os.makedirs(os.path.join(out, ".typeslides"), exist_ok=True)
    with open(os.path.join(out, ".typeslides", "config.json"), "w") as f:
        json.dump({"profiles": {"imported": ["**"], "authored": ["theme.ts"]}}, f)
    entries = [e for e, _ in shared + twins_shared + slide_rows]
    with open(os.path.join(out, "contexts.json"), "w") as f:
        json.dump({"diagram_at": [v / EMU_PER_PX for v in DIAGRAM_AT], "rows": entries}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
