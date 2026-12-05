"""Usage: python3 compare.py <a.json> <b.json> [...]
Exits 1 and lists every deck and stage whose hash differs between the files."""
import json
import sys

runs = {path: json.load(open(path)) for path in sys.argv[1:]}
names = list(runs)
first = runs[names[0]]
bad = 0
for deck in sorted(set().union(*runs.values())):
    for stage in sorted(set().union(*(r.get(deck, {}) for r in runs.values()))):
        values = {n: runs[n].get(deck, {}).get(stage) for n in names}
        if len(set(values.values())) > 1:
            bad += 1
            print(f"{deck} {stage}: " + ", ".join(f"{n}={v}" for n, v in values.items()))
print(f"{len(first)} deck(s), {bad} difference(s) across {len(names)} run(s)")
sys.exit(1 if bad else 0)
