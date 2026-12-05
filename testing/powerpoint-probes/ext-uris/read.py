"""Reads what PowerPoint kept of each ext-uris deck on its save.

Usage: python3 -I read.py <decks dir> <saved dir> <readings.json>
Per deck: whether the saved part still holds the element, the extension URIs it stands under
there, and the extension URIs of the saved `ppt/presentation.xml` with the element each holds.
"""

import json
import os
import re
import sys
import zipfile

decks, saved, out = sys.argv[1:4]
cases = json.load(open(os.path.join(decks, "cases.json")))
readings = {}
EXT = re.compile(r'<(?:\w+:)?ext uri="(\{[^"]+\})"[^>]*>(.*?)</(?:\w+:)?ext>', re.S)


def first_element(body):
    m = re.search(r"<([\w]+:[\w]+)", body)
    return m.group(1) if m else ""


for name, case in sorted(cases.items()):
    path = os.path.join(saved, f"{name}.pptx")
    if not os.path.exists(path) or os.path.getsize(path) == 0:
        readings[name] = {"saved": False}
        continue
    z = zipfile.ZipFile(path)
    part = z.read(case["part"]).decode()
    local = case["element"].split(":")[1]
    under = [uri for uri, body in EXT.findall(part) if re.search(rf"<\w+:{local}\b", body)]
    presentation = z.read("ppt/presentation.xml").decode()
    readings[name] = {
        "saved": True,
        "element": case["element"],
        "written_under": case["uri"],
        "kept": bool(re.search(rf"<\w+:{local}\b", part)),
        "kept_under": under,
        "presentation_extensions": [[uri, first_element(body)] for uri, body in EXT.findall(presentation)],
    }
json.dump(readings, open(out, "w"), indent=1, ensure_ascii=False)
for name, r in readings.items():
    print(name, {k: v for k, v in r.items() if k != "presentation_extensions"})
