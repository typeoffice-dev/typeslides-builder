"""Write the SmartArt drawing probe's deck folders: one per layout TypeSlides writes.

    python3 -I make_decks.py <out-dir> [drawing|cycle|cycle-boundary]

Each folder `<out-dir>/<layout>/deck.tsx` is a deck authored through the `SmartArt`
component, one slide per case: 1, 2, 3, 4, 5 and 7 items, each without and with two sub-items
per item, in three graphic frames (PowerPoint's default 4:3-ish frame, a wide one and a
tall one). The theme's fonts are Calibri, which PowerPoint for macOS carries and the app font
set matches by metrics (Carlito), so the node text PowerPoint fits can be measured the
same way. `cases.json` beside the folders lists every case: layout, slide, frame and items.

The `cycle` set is `cycle` diagrams only, in frames chosen to show how a cycle that shrinks its
nodes settles its node size and radius: the frame's height swept in small steps for 2 and 3
items in a wide frame, its width swept for 2 items, coarse height sweeps for 2, 3, 4 and 7
items, and counts up to 16 in the three frames, which make the width bind in the tall one. The `cycle-boundary` set sweeps the frame in finer
steps across the heights where a node size the shrinking tries first stops fitting (2, 3 and 4
items), the height for 3 items in 50 EMU steps, and the tall frame's width for 12 items.
"""
import json
import os
import sys

LAYOUTS = ["list", "process", "cycle"]
COUNTS = [1, 2, 3, 4, 5, 7]
WORDS = ["Plan", "Build", "Check", "Ship", "Learn", "Measure", "Adjust"]
# The graphic frames the diagrams are drawn in, in EMU.
FRAMES = {
    "base": {"x": 762000, "y": 762000, "cx": 8128000, "cy": 5418667},
    "wide": {"x": 762000, "y": 762000, "cx": 10000000, "cy": 2500000},
    "tall": {"x": 762000, "y": 762000, "cx": 3500000, "cy": 6000000},
}

MASTER = """import { Layout, Master, Theme } from "@typeslides/components";

const phClr = { schemeClr: { val: "phClr" as const } };

export function ProbeMaster() {
  return (
    <Master id="probe">
      <Theme
        name="Probe"
        themeElements={{
          clrScheme: {
            name: "Probe",
            dk1: { srgbClr: { val: "000000" } }, lt1: { srgbClr: { val: "FFFFFF" } }, dk2: { srgbClr: { val: "44546A" } }, lt2: { srgbClr: { val: "E7E6E6" } },
            accent1: { srgbClr: { val: "4472C4" } }, accent2: { srgbClr: { val: "ED7D31" } }, accent3: { srgbClr: { val: "A5A5A5" } },
            accent4: { srgbClr: { val: "FFC000" } }, accent5: { srgbClr: { val: "5B9BD5" } }, accent6: { srgbClr: { val: "70AD47" } },
            hlink: { srgbClr: { val: "0563C1" } }, folHlink: { srgbClr: { val: "954F72" } },
          },
          fontScheme: {
            name: "Probe",
            majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
            minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
          },
          fmtScheme: {
            name: "Probe",
            fillStyleLst: { solidFill: [phClr, phClr, phClr] },
            lnStyleLst: {
              ln: [
                { w: "0.5pt", solidFill: phClr },
                { w: "1pt", solidFill: phClr },
                { w: "1.5pt", solidFill: phClr },
              ],
            },
            effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
            bgFillStyleLst: { solidFill: [phClr, phClr, phClr] },
          },
        }}
      />
      <Layout id="blank" name="Blank" type="blank" />
    </Master>
  );
}
"""


def items(count, subs):
    out = []
    for word in WORDS[:count]:
        if subs:
            out.append({"text": word, "items": [f"{word} one", f"{word} two"]})
        else:
            out.append(word)
    return out


def cases():
    for layout in LAYOUTS:
        slide = 0
        for name, frame in FRAMES.items():
            for count in COUNTS:
                for subs in [False, True]:
                    slide += 1
                    yield {
                        "layout": layout,
                        "slide": slide,
                        "key": f"{layout}-{name}-{count}{'-sub' if subs else ''}",
                        "frame": frame,
                        "items": items(count, subs),
                    }


def frame(cx, cy):
    return {"x": 762000, "y": 762000, "cx": cx, "cy": cy}


def cycle_cases():
    letters = [chr(ord("A") + i) for i in range(16)]
    sweeps = []
    for cy in range(2490000, 2510001, 250):
        sweeps.append((f"h2-{cy}", frame(10000000, cy), 2))
    for cy in range(2490000, 2510001, 500):
        sweeps.append((f"h3-{cy}", frame(10000000, cy), 3))
    for cx in range(9980000, 10020001, 1000):
        sweeps.append((f"w2-{cx}", frame(cx, 2500000), 2))
    for count in [2, 3, 4, 7]:
        for cy in range(1000000, 4500001, 250000):
            sweeps.append((f"c{count}-{cy}", frame(10000000, cy), count))
    for name, f in FRAMES.items():
        for count in [6, 8, 9, 10, 12, 16]:
            sweeps.append((f"{name}-{count}", f, count))
    for slide, (key, f, count) in enumerate(sweeps, start=1):
        yield {
            "layout": "cycle",
            "slide": slide,
            "key": f"cycle-{key}",
            "frame": f,
            "items": letters[:count],
        }


def cycle_boundary_cases():
    letters = [chr(ord("A") + i) for i in range(16)]
    sweeps = []
    for cy in range(2507900, 2508351, 10):
        sweeps.append((f"b2-{cy}", frame(10000000, cy), 2))
    for cy in range(2005000, 2008001, 100):
        sweeps.append((f"b2w8-{cy}", frame(8000000, cy), 2))
    for cy in range(2325000, 2345001, 500):
        sweeps.append((f"b3-{cy}", frame(10000000, cy), 3))
    for cy in range(3010000, 3035001, 500):
        sweeps.append((f"b4-{cy}", frame(10000000, cy), 4))
    for cy in range(2499000, 2501001, 50):
        sweeps.append((f"f3-{cy}", frame(10000000, cy), 3))
    for count in [10, 11, 12, 13, 14]:
        sweeps.append((f"tall-{count}", FRAMES["tall"], count))
    for cx in range(3400000, 3600001, 20000):
        sweeps.append((f"t12-{cx}", frame(cx, 6000000), 12))
    for slide, (key, f, count) in enumerate(sweeps, start=1):
        yield {
            "layout": "cycle",
            "slide": slide,
            "key": f"cycle-{key}",
            "frame": f,
            "items": letters[:count],
        }


def slide_tsx(case):
    f = case["frame"]
    frame = f'{{{{ x: {f["x"]}, y: {f["y"]}, width: {f["cx"]}, height: {f["cy"]} }}}}'
    return (
        f'    <Slide layout="blank" key="{case["key"]}">\n'
        f'      <SmartArt key="d" frame={frame} layout="{case["layout"]}"\n'
        f'        items={{{json.dumps(case["items"], ensure_ascii=False)}}} />\n'
        f"    </Slide>\n"
    )


def deck_tsx(layout, slides):
    body = "".join(slide_tsx(c) for c in slides)
    return (
        'import { Presentation, Slide, SmartArt } from "@typeslides/components";\n'
        'import { ProbeMaster } from "./master";\n\n'
        "export default (\n"
        '  <Presentation slideSize={{ width: 12192000, height: 6858000 }}>\n'
        "    <ProbeMaster />\n"
        f"{body}"
        "  </Presentation>\n"
        ");\n"
    )


if __name__ == "__main__":
    out = sys.argv[1]
    case_set = sys.argv[2] if len(sys.argv) > 2 else "drawing"
    sets = {"drawing": cases, "cycle": cycle_cases, "cycle-boundary": cycle_boundary_cases}
    all_cases = list(sets[case_set]())
    for layout in sorted({c["layout"] for c in all_cases}):
        folder = os.path.join(out, layout)
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "master.tsx"), "w") as fh:
            fh.write(MASTER)
        with open(os.path.join(folder, "deck.tsx"), "w") as fh:
            fh.write(deck_tsx(layout, [c for c in all_cases if c["layout"] == layout]))
    with open(os.path.join(out, "cases.json"), "w") as fh:
        json.dump(all_cases, fh, ensure_ascii=False, indent=1)
