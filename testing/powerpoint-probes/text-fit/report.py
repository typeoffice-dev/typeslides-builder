"""Join the PowerPoint reading with the manifest into one table per (text, size).

    python3 -I report.py <manifest.json> <lines.txt> [readings.tsv]

With a third argument it also writes the readings the text crate's
`powerpoint_text_fit` test replays: one row per box, tab-separated.

`lines` is PowerPoint's line count; `ours` is what the wrap rule predicts: one line when
the box holds the line's width on the grid, two when it is narrower. `pp width` is
PowerPoint's width of the first line, in points, against the grid sum.
"""
import json
import sys

manifest = json.load(open(sys.argv[1]))
rows = [line.split("\t") for line in open(sys.argv[2]).read().splitlines() if line.strip()]
by_slide = {}
for row in rows:
    if len(row) != 4:
        sys.exit(f"unreadable line: {row}")
    by_slide.setdefault(int(row[0]), {})[row[1]] = (int(row[2]), float(row[3]))
mismatches = 0
readings = ["# text\tsize_pt\tline_eighths\tcx_emu\tpowerpoint_lines"]
for index, entry in enumerate(manifest, start=1):
    read = by_slide.get(index, {})
    line_pt = entry["line_eighths"] / 8
    print(f"{entry['text']!r} at {entry['size_pt']} pt: line {line_pt} pt = {entry['line_emu']} EMU")
    print("  offset   cx         lines  ours  pp width")
    for case in entry["cases"]:
        lines, width = read.get(case["name"], (None, None))
        ours = 1 if case["cx"] >= entry["line_emu"] else 2
        flag = "" if lines == ours else "  <- differs"
        mismatches += lines != ours
        readings.append(f"{entry['text']}\t{entry['size_pt']}\t{entry['line_eighths']}\t{case['cx']}\t{lines}")
        print(f"  {case['name']:>7}  {case['cx']:>9}  {lines!s:>5}  {ours:>4}  {width}{flag}")
print(f"cases differing from the rule: {mismatches}")
if len(sys.argv) > 3:
    with open(sys.argv[3], "w") as f:
        f.write("\n".join(readings) + "\n")
