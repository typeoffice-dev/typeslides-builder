"""Writes the probe shape or picture of every slide of the decks PowerPoint saved (run.sh --save) into
saved/<deck>-<slide>.xml, the `p:sp` or `p:pic` element alone with the namespaces it uses declared on it, so
the generator's tests in typeslides-model read PowerPoint's sketched paths as PowerPoint wrote
them.

Usage: python3 -I extract_saved.py <saved dir> <deck>...
"""

import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)


def main():
    saved, decks = sys.argv[1], sys.argv[2:]
    out = os.path.join(HERE, "saved")
    os.makedirs(out, exist_ok=True)
    for deck in decks:
        with zipfile.ZipFile(os.path.join(saved, deck + ".pptx")) as z:
            names = sorted(
                (n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)),
                key=lambda n: int(re.search(r"\d+", n.rsplit("/", 1)[1]).group()),
            )
            for name in names:
                xml = z.read(name).decode()
                shapes = re.findall(r"<p:(?:sp|pic)>.*?</p:(?:sp|pic)>", xml, re.S)
                probe = next((s for s in shapes if 'name="Probe"' in s), None)
                if probe is None or "lineSketchStyleProps" not in probe:
                    continue
                n = re.search(r"\d+", name.rsplit("/", 1)[1]).group()
                with open(os.path.join(out, f"{deck}-{n}.xml"), "w") as f:
                    tag = probe[1:probe.index(">")]
                    f.write(probe.replace(f"<{tag}>", f"<{tag} {NS}>", 1) + "\n")


if __name__ == "__main__":
    main()
