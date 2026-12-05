"""Reads the copies PowerPoint saved in the chartex simple-forms probe into readings.json.

Usage: python3 read.py <work-dir> <readings.json>

For each case it records, from <work-dir>/saved/<case>.pptx, the PowerPoint build that saved
it and, per extended chart part, every cx:binSize, cx:binCount, cx:axisId and cx:separator
element as written (attributes and text) in document order with the number of cx:v elements
written with text and with attributes, and the dialog the open left
behind as cancel-dialog.applescript reported it ("none", or "cleared" for a repair prompt or an
error it cancelled). A case PowerPoint did not save is recorded as missing.
"""
import json
import os
import re
import sys
import zipfile

ELEMENTS = re.compile(r"<cx:(binSize|binCount|axisId|separator)\b[^>]*?(?:/>|>[^<]*</cx:\1>)")


def main():
    work, out = sys.argv[1], sys.argv[2]
    with open(os.path.join(work, "cases.json")) as f:
        cases = json.load(f)
    with open(os.path.join(work, "dialogs.txt")) as f:
        dialogs = dict(line.split(" ", 1) for line in f.read().splitlines() if line)
    readings = {}
    for case in cases:
        path = os.path.join(work, "saved", f"{case}.pptx")
        dialog = dialogs.get(case, "not run").strip()
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            readings[case] = {"dialog": dialog, "saved": "missing"}
            continue
        with zipfile.ZipFile(path) as z:
            app = z.read("docProps/app.xml").decode("utf-8")
            build = re.search(r"<Application>([^<]*)</Application>.*?<AppVersion>([^<]*)</AppVersion>", app, re.S)
            parts = {}
            for name in sorted(z.namelist()):
                if re.match(r"ppt/charts/chartEx[^/]*\.xml$", name):
                    text = z.read(name).decode("utf-8")
                    parts[name] = {
                        "elements": [m.group(0) for m in ELEMENTS.finditer(text)],
                        "v_text": len(re.findall(r"<cx:v>", text)),
                        "v_attributed": len(re.findall(r"<cx:v\s[^>]*>", text)),
                    }
        readings[case] = {"dialog": dialog, "application": build.groups() if build else None, "parts": parts}
    with open(out, "w") as f:
        json.dump(readings, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
