#!/usr/bin/env python3
"""Check MIGRATION.tsv against the deck: every old case is carried, every deck slide is named.

    python3 testing/feature-deck/migration_check.py [--migration PATH] [--slides PATH]
                                                   [--outline PATH] [--results DIR]

Run from the repository root. The script reads MIGRATION.tsv, slides.tsv (written by build.py),
OUTLINE.md and section-results/*.tsv next to it, and exits 1 listing every finding:

- a move row names one target per fixture slide it lists (`1,2,3` or `all (N)`): targets are
  separated by `,`, and `;` joins the targets of one fixture slide;
- each target resolves: a slide key in slides.tsv, a variant deck `variants/<name>` (or its full
  path) with its built `.pptx`, or a path on disk for a kept deck;
- each fixture slide of a move row is carried: at least one of its targets has a row in
  section-results whose `old` is `<fixture>:<n>` (variants.tsv for a variant deck);
- a keep row names a target that exists on disk;
- no row is written twice (a merge that repeats one row in place of others loses those rows);
- each slide of slides.tsv is a target of some row, or its `Absorbs` cell in OUTLINE.md is
  `new coverage`.
"""

import argparse
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ALL = re.compile(r"^all \((\d+)\)$")


def table(path):
    """The rows of a tab-separated file as dicts, skipping `#` comment lines before the header."""
    lines = [line for line in path.read_text().splitlines() if line and not line.startswith("#")]
    header = lines[0].split("\t")
    return [dict(zip(header, line.split("\t"))) for line in lines[1:]]


def fixture_slides(cell):
    """The fixture slide numbers a row lists, or None for `-`."""
    if cell == "-":
        return None
    match = ALL.match(cell)
    if match:
        return list(range(1, int(match.group(1)) + 1))
    return [int(n) for n in cell.split(",")]


def variant_dir(target):
    """The variant deck folder a target names, `variants/<name>` or `testing/feature-deck/variants/<name>`."""
    name = target.removeprefix("testing/feature-deck/")
    if not name.startswith("variants/"):
        return None
    folder = HERE / name
    return folder if (folder / f"{folder.name}.pptx").exists() else None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--migration", default=str(HERE / "MIGRATION.tsv"))
    parser.add_argument("--slides", default=str(HERE / "slides.tsv"))
    parser.add_argument("--outline", default=str(HERE / "OUTLINE.md"))
    parser.add_argument("--results", default=str(HERE / "section-results"))
    args = parser.parse_args()

    keys = {row["key"] for row in table(Path(args.slides))}
    compared = {}  # (key, old) pairs from the section results
    for path in sorted(Path(args.results).glob("*.tsv")):
        for row in table(path):
            compared.setdefault(row["key"], set()).add(row["old"])
    new_coverage = set()
    for line in Path(args.outline).read_text().splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) >= 4 and re.fullmatch(r"`[^`]+/[^`]+`", cells[0]) and cells[3] == "new coverage":
            new_coverage.add(cells[0].strip("`"))

    findings = []
    named = set()
    rows = table(Path(args.migration))
    seen = set()
    for row in rows:
        line = tuple(row.values())
        if line in seen:
            findings.append(f"{row['old_case']} {row['old_fixture']}: the row is written twice")
        seen.add(line)
    for row in rows:
        case, fixture, decision, target = row["old_case"], row["old_fixture"], row["decision"], row["target"]
        if decision == "keep":
            if not (Path(target).exists() or variant_dir(target)):
                findings.append(f"{case}: kept target {target} does not exist")
            continue
        if decision != "move":
            findings.append(f"{case}: decision {decision!r} is neither move nor keep")
            continue
        numbers = fixture_slides(row["slides"])
        per_slide = target.split(",")
        if numbers is None or len(numbers) != len(per_slide):
            findings.append(f"{case}: {row['slides']!r} lists {len(numbers or [])} fixture slides, the target names {len(per_slide)}")
            named.update(one for targets in per_slide for one in targets.split(";") if one in keys)
            continue
        for number, targets in zip(numbers, per_slide):
            old = f"{fixture}:{number}"
            carried = False
            for one in targets.split(";"):
                if one in keys:
                    named.add(one)
                    carried |= old in compared.get(one, set())
                elif variant_dir(one):
                    carried |= old in compared.get(f"variants/{variant_dir(one).name}", set())
                elif Path(one).exists():
                    carried = True
                else:
                    findings.append(f"{case}: slide {number} target {one} is no deck slide, variant or path")
            if not carried:
                findings.append(f"{case}: {old} is compared on none of its targets {targets} (no section-results row with that old slide)")

    for key in sorted(keys - named - new_coverage):
        findings.append(f"{key}: no MIGRATION row names it and OUTLINE does not mark it new coverage")

    for finding in findings:
        print(finding)
    print(f"migration_check: {len(findings)} findings, {len(named)} deck slides named, {len(new_coverage)} new coverage")
    sys.exit(1 if findings else 0)


if __name__ == "__main__":
    main()
