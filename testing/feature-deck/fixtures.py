"""The fixtures the feature deck's slides were lifted from, read from the commit that holds them.

The fixtures were deleted once the deck's slides carried their checks; FIXTURES_COMMIT is the last
commit holding them. compare.py and lift.py read a deck path missing from the work tree from it.
"""

import subprocess
from pathlib import Path

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
HERE = Path(__file__).resolve().parent


def deck_file(path, work):
    """`path` when it exists; otherwise the deck at that repository path as FIXTURES_COMMIT holds
    it, written under `work`."""
    if Path(path).exists():
        return path
    out = Path(work) / "fixtures" / FIXTURES_COMMIT[:12] / path
    if not out.exists():
        data = subprocess.run(
            ["git", "-C", str(HERE), "show", f"{FIXTURES_COMMIT}:{path}"], check=True, capture_output=True
        ).stdout
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
    return str(out)
