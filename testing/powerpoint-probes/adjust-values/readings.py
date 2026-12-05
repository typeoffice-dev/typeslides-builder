"""Turns the open check's report into readings.json: PowerPoint's build and, for each case,
whether PowerPoint opened the deck as written (ok) or asked to repair it (REPAIR).

Usage: python3 -I readings.py <report.json> <readings.json>
"""

import json
import sys


def main():
    report = json.load(open(sys.argv[1]))
    out = sys.argv[2]
    build = report["powerpoint"]
    cases = {}
    for deck in report["decks"]:
        case = deck["path"].rsplit("/", 1)[-1].removesuffix(".pptx")
        cases[case] = deck["result"]
    readings = {"powerpoint": build, "macos": report["macos"], "cases": dict(sorted(cases.items()))}
    with open(out, "w") as f:
        json.dump(readings, f, indent=1)
        f.write("\n")
    for case, result in readings["cases"].items():
        print(f"{result}\t{case}")


if __name__ == "__main__":
    main()
