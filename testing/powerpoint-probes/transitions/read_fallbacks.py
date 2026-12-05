"""Reads what PowerPoint saved for each case of the fallback probe (README.md, "Fallbacks") into
fallbacks.json: per case, the transition given, and the alternate content or bare transition
the saved slide holds, without the namespace declarations PowerPoint makes on its elements.

Usage: python3 -I read_fallbacks.py <work-dir> <fallbacks.json> [<saved-dir>]
"""

import json
import os
import re
import sys
import zipfile

# Every namespace declaration, the default one included: PowerPoint writes `xmlns=""` on an
# `mc:Fallback` it read, where no default namespace is in scope.
DECL = re.compile(r' xmlns(?::[A-Za-z0-9]+)?="[^"]*"')


def strip(xml):
    return DECL.sub("", xml)


def reading(slide):
    slide = strip(slide)
    block = re.search(r"<mc:AlternateContent[^>]*>(?:(?!</mc:AlternateContent>).)*?<p:transition.*?</mc:AlternateContent>", slide, re.S)
    if block:
        choice = re.search(r"<mc:Choice([^>]*)>(.*?)</mc:Choice>", block.group(0), re.S)
        fallback = re.search(r"<mc:Fallback>(.*?)</mc:Fallback>", block.group(0), re.S)
        return {
            "requires": re.search(r'Requires="([^"]+)"', choice.group(1)).group(1),
            "choice": strip(choice.group(2)),
            "fallback": strip(fallback.group(1)) if fallback else None,
        }
    bare = re.search(r"<p:transition\b[^>]*/>|<p:transition\b.*?</p:transition>", slide, re.S)
    return {"bare": strip(bare.group(0)) if bare else None}


def main(work, out, saved=None):
    saved = saved or os.path.join(work, "saved")
    index = json.load(open(os.path.join(work, "fallback-cases.json")))
    readings = {}
    for deck, items in index.items():
        path = os.path.join(saved, f"fallback-{deck}.pptx")
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            for name, _, _ in items:
                readings[name] = {"saved": False}
            continue
        with zipfile.ZipFile(path) as z:
            for i, (name, requires, given) in enumerate(items):
                slide = z.read(f"ppt/slides/slide{i + 1}.xml").decode("utf-8")
                assert f">{name}<" in slide, (deck, i, name)
                readings[name] = {"given": strip(given), **reading(slide)}
    with open(out, "w") as f:
        json.dump(readings, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
