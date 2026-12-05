"""Write the SmartArt algorithm probe's deck folder and its case list.

    python3 -I make_decks.py <out-dir> [all|bisect|fitm|fitw|fitv|fitu|fitx|fitx2|ruw|rdes]

`<out-dir>/algorithms/deck.tsx` holds one slide per case of `cases.py`, each a `SmartArt`
in the case's graphic frame; `rewrite.py` then swaps each exported diagram's data model,
layout definition and color definition for the case's own and drops its drawing, so
PowerPoint lays the diagram out from the definition alone. `cases.json` lists every case.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "smartart-drawing"))

from cases import all_cases, consts_cases, bisect2_cases, bisect3_cases, bisect_cases, builtin_cases, fit_cases, fitm_cases, fitx_cases, fitx2_cases, fitu_cases, fitv_cases, rdes_cases, ruw_cases, fitw_cases, grow2_cases, grow_cases  # noqa: E402
from make_decks import MASTER  # noqa: E402  (the smartart-drawing probe's master)


def slide_tsx(case):
    cx, cy = case["frame"]
    frame = f"{{{{ x: \"762000emu\", y: \"762000emu\", width: \"{cx}emu\", height: \"{cy}emu\" }}}}"
    return (
        f'    <Slide layout="blank" key="{case["key"]}">\n'
        f'      <SmartArt key="d" frame={frame} layout="list" items={{["x"]}} />\n'
        f"    </Slide>\n"
    )


if __name__ == "__main__":
    out = sys.argv[1]
    cases = {"all": all_cases, "bisect": bisect_cases, "bisect2": bisect2_cases, "bisect3": bisect3_cases, "builtin": builtin_cases, "grow": grow_cases, "grow2": grow2_cases, "fit": fit_cases, "fitm": fitm_cases, "fitx": fitx_cases, "fitx2": fitx2_cases, "fitw": fitw_cases, "fitv": fitv_cases, "fitu": fitu_cases, "ruw": ruw_cases, "rdes": rdes_cases, "consts": consts_cases}[sys.argv[2] if len(sys.argv) > 2 else "all"]()
    folder = os.path.join(out, "algorithms")
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "master.tsx"), "w") as fh:
        fh.write(MASTER)
    body = "".join(slide_tsx(c) for c in cases)
    with open(os.path.join(folder, "deck.tsx"), "w") as fh:
        fh.write(
            'import { Presentation, Slide, SmartArt } from "@typeslides/components";\n'
            'import { ProbeMaster } from "./master";\n\n'
            "export default (\n"
            '  <Presentation slideSize={{ width: \"12192000emu\", height: \"6858000emu\" }}>\n'
            "    <ProbeMaster />\n"
            f"{body}"
            "  </Presentation>\n"
            ");\n"
        )
    with open(os.path.join(out, "cases.json"), "w") as fh:
        json.dump(cases, fh, ensure_ascii=False, indent=1)
