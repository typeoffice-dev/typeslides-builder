"""A deck rewritten through unzip: Python 3.15's zipfile refuses the `[Content_Types].xml` entry of
the decks `typeslides export` and PowerPoint 16.114 write ("overlapped entries"), which unzip reads."""

import io
import os
import subprocess
import tempfile
import zipfile


def rezipped(path):
    """The deck at `path` as an in-memory zip zipfile reads, entries in the same order."""
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["unzip", "-q", path, "-d", tmp], check=True)
        names = subprocess.run(["zipinfo", "-1", path], capture_output=True, text=True, check=True).stdout.split("\n")
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
            for name in names:
                if name and not name.endswith("/"):
                    zout.write(os.path.join(tmp, name), name)
    buf.seek(0)
    return buf
