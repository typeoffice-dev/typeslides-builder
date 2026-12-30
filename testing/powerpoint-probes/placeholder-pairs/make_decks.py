"""Writes the decks that tell which placeholder of the layout and of the master a slide's placeholder takes after.

Usage: python3 -I make_decks.py <out-dir> [<case>...]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from bodiless_cases import bodiless  # noqa: E402
from orphan_cases import last, orphans, outlined  # noqa: E402
from pair_cases import pairs, placed  # noqa: E402

CASES = {
    "pairs": pairs,
    "placed": placed,
    "orphans": orphans,
    "last": last,
    "outlined": outlined,
    "bodiless": bodiless,
}


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    wanted = sys.argv[2:] or list(CASES)
    unknown = [name for name in wanted if name not in CASES]
    if unknown:
        sys.exit(f"unknown case: {', '.join(unknown)}; the cases are {', '.join(CASES)}")
    out.mkdir(parents=True, exist_ok=True)
    for name in wanted:
        CASES[name](out)


if __name__ == "__main__":
    main()
