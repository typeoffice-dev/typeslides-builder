"""Writes the packages the open check's detection is proven on.

Usage: python3 make-broken.py <clean.pptx> <out-dir>

Each is a copy of the clean deck with one defect the schema does not catch. The expected
result of each is written to `<out-dir>/expected.tsv` (file name, tab, result), which
`prove.sh` compares with what the open check reports:

- `duplicate-slide-id.pptx` (REPAIR): the presentation's second slide takes the first one's id.
- `missing-part.pptx` (REPAIR): the first slide's layout relationship names a part the package lacks.
- `duplicate-shape-id.pptx` (ok): the first slide's last shape takes the id of the shape before
  it. PowerPoint for macOS 16.113 opens this without a prompt, so it is kept as a pin on that
  behaviour rather than as a repair case.
"""

import re
import sys
import zipfile
from pathlib import Path

PRESENTATION = "ppt/presentation.xml"
SLIDE = "ppt/slides/slide1.xml"
SLIDE_RELS = "ppt/slides/_rels/slide1.xml.rels"
LAYOUT_TYPE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
MISSING_PART = "ppt/slideLayouts/missingLayout.xml"
MISSING_TARGET = "../slideLayouts/missingLayout.xml"


def duplicate_slide_id(parts):
    xml = parts[PRESENTATION].decode("utf-8")
    ids = list(re.finditer(r'<p:sldId id="(\d+)"', xml))
    if len(ids) < 2:
        raise SystemExit(f"{PRESENTATION} lists fewer than two slides, so no slide id can be duplicated")
    first, second = ids[0], ids[1]
    xml = xml[: second.start(1)] + first.group(1) + xml[second.end(1) :]
    parts[PRESENTATION] = xml.encode("utf-8")
    return f"slide id {second.group(1)} became {first.group(1)}"


def missing_part(parts):
    rels = parts[SLIDE_RELS].decode("utf-8")
    pattern = re.compile(r'(<Relationship [^>]*Type="' + re.escape(LAYOUT_TYPE) + r'"[^>]*Target=")([^"]+)(")')
    found = pattern.search(rels)
    if found is None:
        raise SystemExit(f"{SLIDE_RELS} has no slide layout relationship")
    if MISSING_PART in parts:
        raise SystemExit(f"the package already holds {MISSING_PART}, the part meant to be missing")
    rels = rels[: found.start(2)] + MISSING_TARGET + rels[found.end(2) :]
    parts[SLIDE_RELS] = rels.encode("utf-8")
    return f"layout target {found.group(2)} became {MISSING_TARGET}"


def duplicate_shape_id(parts):
    xml = parts[SLIDE].decode("utf-8")
    ids = list(re.finditer(r'<p:cNvPr id="(\d+)"', xml))
    # The first cNvPr is the shape tree's own group; two shapes are needed after it.
    if len(ids) < 3:
        raise SystemExit(f"{SLIDE} has fewer than two shapes, so no shape id can be duplicated")
    previous, last = ids[-2], ids[-1]
    xml = xml[: last.start(1)] + previous.group(1) + xml[last.end(1) :]
    parts[SLIDE] = xml.encode("utf-8")
    return f"shape id {last.group(1)} became {previous.group(1)}"


CASES = [
    ("duplicate-slide-id.pptx", duplicate_slide_id, "REPAIR"),
    ("missing-part.pptx", missing_part, "REPAIR"),
    ("duplicate-shape-id.pptx", duplicate_shape_id, "ok"),
]


def write(path, names, parts):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for name in names:
            out.writestr(name, parts[name])


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: make-broken.py <clean.pptx> <out-dir>")
    clean, out_dir = Path(sys.argv[1]), Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(clean) as package:
        # The original entry order is kept, so [Content_Types].xml stays where it was.
        names = package.namelist()
        original = {name: package.read(name) for name in names}
    expected = []
    for file_name, defect, result in CASES:
        parts = dict(original)
        what = defect(parts)
        write(out_dir / file_name, names, parts)
        expected.append(f"{file_name}\t{result}\n")
        print(f"{out_dir / file_name}: {what}")
    (out_dir / "expected.tsv").write_text("".join(expected), encoding="utf-8")


if __name__ == "__main__":
    main()
