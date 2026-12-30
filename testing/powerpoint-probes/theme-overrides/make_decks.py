"""Writes the decks that tell how PowerPoint draws and saves theme overrides, the pictures of themes and table styles,
and the style references that lead to them.

Usage: python3 -I make_decks.py <out-dir> [<case>...]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from chart_cases import chart_cases, over_charts  # noqa: E402
from effect_cases import apart, depth, lines  # noqa: E402
from link_lost_cases import link_cases, lost  # noqa: E402
from table_cases import tables, tiles  # noqa: E402
from theme_cases import held_cases, order_cases, scope  # noqa: E402
from title_key_cases import keys, titles  # noqa: E402
from words_cases import words, words_breaks  # noqa: E402

CASES = {
    "scope": scope,
    "held": held_cases,
    "order": order_cases,
    "chart": chart_cases,
    "table": tables,
    "depth": depth,
    "apart": apart,
    "lines": lines,
    "tiles": tiles,
    "over-charts": over_charts,
    "words": words,
    "words-breaks": words_breaks,
    "titles": titles,
    "keys": keys,
    "links": link_cases,
    "lost": lost,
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
