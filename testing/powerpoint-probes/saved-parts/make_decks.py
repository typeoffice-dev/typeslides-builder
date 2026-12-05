"""Writes the decks of the saved-parts probe into <work-dir>, each a corpus deck with one
change, and lists them in <work-dir>/cases.json.

Usage: python3 make_decks.py <work-dir>

- mods: chartex-offset.pptx with modifier lists on its first chart style part: on
  cs:chartArea and cs:plotArea (style entries), and ignoreCSTransforms on the first
  cs:lnRef, cs:fillRef and cs:fontRef (style and font references).
- ink: ink.pptx unchanged: a content part in mc:Choice Requires="p14".
- treemap: chartex-treemap.pptx unchanged: extended chart frames whose mc:Fallback is empty.
- regionmap: chartex-treemap.pptx with its first chart's layoutId made regionMap.
"""
import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product")


def rewrite(src, dst, part, edit):
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename == part:
                text = data.decode("utf-8")
                changed = edit(text)
                if changed == text:
                    sys.exit(f"{part}: the edit changed nothing")
                data = changed.encode("utf-8")
            zout.writestr(info, data)


def mods(text):
    entries = "allowNoFillOverride allowNoLineOverride"
    for entry in ("cs:chartArea", "cs:plotArea"):
        text = text.replace(f"<{entry}>", f'<{entry} mods="{entries}">', 1)
    for ref in ("cs:lnRef", "cs:fillRef", "cs:fontRef"):
        text = re.sub(rf"<{ref} (idx=\"[^\"]*\")", rf'<{ref} \1 mods="ignoreCSTransforms"', text, count=1)
    return text


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rewrite(os.path.join(CORPUS, "chartex-offset.pptx"), os.path.join(out, "mods.pptx"),
            "ppt/charts/style-offset-1.xml", mods)
    rewrite(os.path.join(CORPUS, "ink.pptx"), os.path.join(out, "ink.pptx"), None, lambda t: t)
    rewrite(os.path.join(CORPUS, "chartex-treemap.pptx"), os.path.join(out, "treemap.pptx"), None, lambda t: t)
    rewrite(os.path.join(CORPUS, "chartex-treemap.pptx"), os.path.join(out, "regionmap.pptx"),
            "ppt/charts/chartEx-treemap-flat.xml", lambda t: t.replace('layoutId="treemap"', 'layoutId="regionMap"', 1))
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(["mods", "ink", "treemap", "regionmap"], f)


if __name__ == "__main__":
    main()
