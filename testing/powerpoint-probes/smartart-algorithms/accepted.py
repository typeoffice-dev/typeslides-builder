"""Print, for each case of a saved probe deck, whether PowerPoint kept the case's layout
definition or replaced it with its default layout.

    python3 -I accepted.py <cases.json> <saved.pptx>
"""
import json
import re
import sys
import zipfile

cases_path, saved = sys.argv[1:3]
z = zipfile.ZipFile(saved)
for c in json.load(open(cases_path)):
    rels = z.read(f"ppt/slides/_rels/slide{c['slide']}.xml.rels").decode()
    layout = re.search(r'Target="../diagrams/(layout\d+\.xml)"', rels).group(1)
    # PowerPoint numbers a definition whose id another part already carries (`<id>#1`).
    uid = re.search(r'uniqueId="([^"]*)"', z.read(f"ppt/diagrams/{layout}").decode()).group(1).split("#")[0]
    kept = uid == c["uid"] if c.get("uid") else uid.endswith(c["key"])
    print(c["key"], "kept" if kept else f"replaced by {uid}")
