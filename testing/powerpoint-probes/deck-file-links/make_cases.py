"""Writes the decks of the deck-file-links probe from a package the exporter wrote with one
hyperlink to a file of the deck (`hyperlink="linked.pptx"`).

Usage: python3 -I make_cases.py <exported.pptx> <out-dir>
       python3 -I make_cases.py --fill <deck> <folder>   (run.sh, for whole.pptx)

- `part.pptx`: the package as exported (the link relates to a part holding the file).
- `relative.pptx`: the link an external relationship to `linked.pptx` beside the deck, the part
  taken out.
- `whole.pptx`: the link an external relationship to the whole `file:///` path of `linked.pptx`
  beside the deck in PowerPoint's job folder (`JOB_FOLDER` is written as a placeholder that
  run.sh fills).
- `linked.pptx`: the presentation the links name, the exported package itself.
"""

import re
import shutil
import sys
import zipfile
from pathlib import Path

HYPERLINK = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"


def rewrite(src: Path, dst: Path, target: str) -> None:
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        parts = {i.filename for i in zin.infolist()}
        dropped = [p for p in parts if p.startswith("ppt/media/") and p.endswith(".pptx")]
        for info in zin.infolist():
            if info.filename in dropped:
                continue
            data = zin.read(info.filename)
            if info.filename.endswith(".rels"):
                text = data.decode("utf-8")
                text = re.sub(
                    r'<Relationship ([^>]*?)Type="%s" Target="\.\./media/[^"]+\.pptx"/>' % re.escape(HYPERLINK),
                    lambda m: '<Relationship %sType="%s" Target="%s" TargetMode="External"/>'
                    % (m.group(1), HYPERLINK, target),
                    text,
                )
                data = text.encode("utf-8")
            if info.filename == "[Content_Types].xml":
                text = data.decode("utf-8")
                for p in dropped:
                    text = text.replace('<Override PartName="/%s" ContentType="' % p, "<!--")
                text = re.sub(r"<!--[^>]*/>", "", text)
                text = re.sub(r'<Default Extension="pptx" [^>]*/>', "", text)
                data = text.encode("utf-8")
            zout.writestr(info, data)


def fill(deck: Path, folder: str) -> None:
    """Writes `folder` for `JOB_FOLDER` in the relationships of `deck`, in place."""
    tmp = deck.with_suffix(".tmp")
    with zipfile.ZipFile(deck) as zin, zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename.endswith(".rels"):
                data = data.replace(b"JOB_FOLDER", folder.encode("utf-8"))
            zout.writestr(info, data)
    tmp.replace(deck)


def main() -> int:
    if sys.argv[1] == "--fill":
        fill(Path(sys.argv[2]), sys.argv[3])
        return 0
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    shutil.copy(src, out / "part.pptx")
    shutil.copy(src, out / "linked.pptx")
    rewrite(src, out / "relative.pptx", "linked.pptx")
    rewrite(src, out / "whole.pptx", "file://JOB_FOLDER/linked.pptx")
    return 0


if __name__ == "__main__":
    sys.exit(main())
