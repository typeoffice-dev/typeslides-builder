"""Writes the decks of the chartex simple-forms probe into <work-dir> and lists them in
<work-dir>/cases.json.

Usage: python3 make_decks.py <work-dir>

- histogram-val, pareto-val: chartex-histogram.pptx and chartex-pareto.pptx unchanged, whose
  cx:binSize, cx:binCount and cx:axisId state their value in a val attribute.
- treemap-val: chartex-treemap.pptx unchanged, whose data labels hold cx:separator as text.
- binSize-text, binCount-text (from the histogram deck), axisId-text (from the Pareto deck):
  the deck with that one element rewritten to state its value as element text, the form the
  published schema gives it, and every other element left as it was.
"""
import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product")
TEXT_CASES = {"binSize": "histogram", "binCount": "histogram", "axisId": "pareto"}


def rewrite(src, dst, edit):
    changed_any = False
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename.startswith("ppt/charts/chartEx") and edit is not None:
                text = data.decode("utf-8")
                changed = edit(text)
                changed_any |= changed != text
                data = changed.encode("utf-8")
            zout.writestr(info, data)
    if edit is not None and not changed_any:
        sys.exit(f"{src}: the edit changed nothing")


def to_text(element):
    pattern = re.compile(rf'<cx:{element} val="([^"]*)"/>')
    return lambda text: pattern.sub(rf"<cx:{element}>\1</cx:{element}>", text)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    cases = []
    for deck in ("histogram", "pareto", "treemap"):
        rewrite(os.path.join(CORPUS, f"chartex-{deck}.pptx"), os.path.join(out, f"{deck}-val.pptx"), None)
        cases.append(f"{deck}-val")
    for element, deck in TEXT_CASES.items():
        rewrite(os.path.join(CORPUS, f"chartex-{deck}.pptx"), os.path.join(out, f"{element}-text.pptx"),
                to_text(element))
        cases.append(f"{element}-text")
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(cases, f)


if __name__ == "__main__":
    main()
