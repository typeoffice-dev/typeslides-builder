"""Turn read_places.applescript's output into readings.json: for each case, its box, and every
line and every character PowerPoint lays out, each with its offset (1-based, as PowerPoint
counts it), its length and its bounds in points from the box's top left corner.

    python3 -I read.py <cases.json> <raw.txt> <readings.json>
"""
import json
import sys


def bounds(fields, box):
    left, top, width, height = (float(v) for v in fields)
    return {
        "left": round(left - box[0], 2),
        "top": round(top - box[1], 2),
        "width": round(width, 2),
        "height": round(height, 2),
    }


def main(cases_path, raw_path, out_path):
    cases = {c["case"]: c for c in json.load(open(cases_path, encoding="utf-8"))}
    readings = []
    current = None
    for line in open(raw_path, encoding="utf-8").read().splitlines():
        if not line.strip():
            continue
        fields = line.split("\t")
        if fields[0] == "S":
            box = [float(v) for v in fields[2:6]]
            current = {"case": fields[1], "box": [round(v, 2) for v in box], "lines": [], "chars": []}
            current.update({k: cases[fields[1]][k] for k in ("body", "algn", "paragraphs")})
            readings.append(current)
            continue
        kind, offset, length = fields[0], int(fields[1]), int(fields[2])
        entry = {"offset": offset, "length": length, **bounds(fields[3:7], current["box"])}
        if kind == "L":
            current["lines"].append(entry)
        else:
            entry["char"] = chr(int(fields[7]))
            current["chars"].append(entry)
    readings.sort(key=lambda r: list(cases).index(r["case"]))
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(json.dumps(readings, ensure_ascii=False, indent=1) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3])
