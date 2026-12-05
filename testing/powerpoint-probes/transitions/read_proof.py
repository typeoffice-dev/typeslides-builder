"""Compares the transitions of a deck TypeSlides wrote with PowerPoint's save of it (README.md,
"Fallbacks"): each slide's by its first text, each layout's and master's by part name, the
alternate content or bare transition as a whole, without namespace declarations.

Usage: python3 -I read_proof.py <written.pptx> <saved.pptx> <proof.json>
"""

import json
import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from read_fallbacks import strip  # noqa: E402

BLOCK = re.compile(
    r"<mc:AlternateContent[^>]*>(?:(?!</mc:AlternateContent>).)*?<p:transition.*?</mc:AlternateContent>"
    r"|<p:transition\b[^>]*/>|<p:transition\b.*?</p:transition>",
    re.S,
)


def transitions(path):
    out = {}
    with zipfile.ZipFile(path) as z:
        for name in z.namelist():
            if not re.match(r"ppt/(slides/slide|slideLayouts/slideLayout|slideMasters/slideMaster)\d+\.xml$", name):
                continue
            xml = z.read(name).decode("utf-8")
            block = BLOCK.search(xml)
            if not block:
                continue
            if name.startswith("ppt/slides/"):
                text = re.search(r"<a:t>(.*?)</a:t>", xml)
                key = "slide " + (text.group(1) if text else name)
            else:
                key = name
            out[key] = strip(block.group(0))
    return out


def main(written, saved, out):
    given, back = transitions(written), transitions(saved)
    differ = {k: {"written": v, "saved": back.get(k)} for k, v in given.items() if back.get(k) != v}
    result = {"compared": len(given), "same": len(given) - len(differ), "differ": differ}
    with open(out, "w") as f:
        json.dump(result, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print(f"compared {result['compared']}, same {result['same']}, differ {len(differ)}")


if __name__ == "__main__":
    main(*sys.argv[1:])
