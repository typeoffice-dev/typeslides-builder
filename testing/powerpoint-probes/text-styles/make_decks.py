"""Writes the decks that tell which text style the words of shapes, table cells, titles, bodies, notes pages,
SmartArts and locked canvases take.

Usage: python3 -I make_decks.py <out-dir> [<case>...]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from cell_cases import breaks, cell, styled  # noqa: E402
from frame_cases import canvas, diagram  # noqa: E402
from notes_cases import notes, notes_stated  # noqa: E402
from shape_cases import other  # noqa: E402
from title_cases import titles, words  # noqa: E402

CASES = {
    "other": other,
    "cell": cell,
    "styled": styled,
    "breaks": breaks,
    "words": words,
    "titles": titles,
    "notes": notes,
    "notes-stated": notes_stated,
    "diagram": diagram,
    "canvas": canvas,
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
