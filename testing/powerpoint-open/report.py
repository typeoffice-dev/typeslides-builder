"""Writes and reads the PowerPoint check reports.

Usage:
  python3 report.py write <results.tsv> <report.json> --tool <name> [--root <dir>] [--inputs <a,b,...>]
  python3 report.py header [--inputs <a,b,...>]
  python3 report.py status <report.json>
  python3 report.py expected <deck>...

`write` turns the runner's results (one deck per line: path, SHA-256, result, detail, tab
separated) into `report.json`, recording PowerPoint's build, macOS, the commit the decks were
made from and whether the work tree had changes under the inputs. A deck the corpus data
(`testing/corpus/sources.json`, `powerpoint_repairs`) records as one PowerPoint asks to repair
as it is counts as `EXPECTED_REPAIR` when it asks again. `status` prints `current`,
or `stale: <reason>` and exits 1, for a report whose decks were not made from what the
inputs hold at `HEAD`. `expected` prints, as a JSON object, the reason the corpus data gives for
each named deck it expects PowerPoint to repair, the round trip's written copy of one included;
`testing/reference` classifies its comparisons by it. The format is described in README.md; `testing/reference` writes the
same keys.
"""

import argparse
import json
import plistlib
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

POWERPOINT_PLIST = Path("/Applications/Microsoft PowerPoint.app/Contents/Info.plist")
DEFAULT_INPUTS = [
    "crates",
    "packages",
    "testing/corpus/decks",
    "testing/consistency/decks",
    "testing/decks",
    "testing/feature-deck",
    "testing/roundtrip",
]
RESULTS = ["ok", "REPAIR", "TIMEOUT", "ERROR"]
EXPECTED_REPAIR = "EXPECTED_REPAIR"
CORPUS = "testing/corpus"


def git(repo, *args):
    done = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True, check=True)
    return done.stdout


def powerpoint_build():
    with POWERPOINT_PLIST.open("rb") as handle:
        info = plistlib.load(handle)
    return {"version": info["CFBundleShortVersionString"], "build": info["CFBundleVersion"]}


def macos():
    version = subprocess.run(["sw_vers", "-productVersion"], capture_output=True, text=True, check=True)
    build = subprocess.run(["sw_vers", "-buildVersion"], capture_output=True, text=True, check=True)
    return {"version": version.stdout.strip(), "build": build.stdout.strip()}


def read_results(path, root):
    decks = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        fields = line.split("\t")
        if len(fields) != 4:
            raise SystemExit(f"{path}: a results line needs 4 tab-separated fields: {line!r}")
        deck, sha256, result, detail = fields
        if result not in RESULTS:
            raise SystemExit(f"{path}: unknown result {result!r} for {deck}")
        if root is not None:
            resolved = Path(deck).resolve()
            if resolved.is_relative_to(root):
                deck = resolved.relative_to(root).as_posix()
        decks.append({"path": deck, "sha256": sha256, "result": result, "detail": detail})
    return decks


def expected_repairs(sources):
    """The corpus decks PowerPoint asks to repair as they are, by path under the repository,
    each with the reason `sources.json` gives."""
    return {
        f"{CORPUS}/decks/{name}/{deck}": reason
        for name, source in sources["sources"].items()
        for deck, reason in source.get("powerpoint_repairs", {}).items()
    }


def expectation(path, repairs):
    """Why the deck at `path` is expected to need repair, or None: `path` is a corpus deck
    `repairs` names, or the package the round trip wrote for one (named by the deck's path
    with each `/` as `__`)."""
    for deck, reason in repairs.items():
        if path == deck or path.endswith("/" + deck) or Path(path).name == deck.replace("/", "__"):
            return reason
    return None


def classify(decks, repairs):
    """Counts a repair `repairs` expects as `EXPECTED_REPAIR` and records the reason on every
    deck it names; returns the decks so named that opened without asking."""
    opened = []
    for deck in decks:
        reason = expectation(deck["path"], repairs)
        if reason is None:
            continue
        deck["expected_repair"] = reason
        if deck["result"] == "REPAIR":
            deck["result"] = EXPECTED_REPAIR
        elif deck["result"] == "ok":
            opened.append(deck["path"])
    return opened


def expected(paths):
    """The reason for each of `paths` the corpus data expects PowerPoint to repair."""
    top = Path(git(Path(__file__).resolve().parent, "rev-parse", "--show-toplevel").strip())
    sources = json.loads((top / CORPUS / "sources.json").read_text(encoding="utf-8"))
    repairs = expected_repairs(sources)
    reasons = {path: expectation(path, repairs) for path in paths}
    return {path: reason for path, reason in reasons.items() if reason is not None}


def header(inputs_arg):
    """The keys every report starts with: what drew it and what the decks were made from."""
    top = Path(git(Path(__file__).resolve().parent, "rev-parse", "--show-toplevel").strip())
    inputs = inputs_arg.split(",") if inputs_arg else DEFAULT_INPUTS
    return {
        "powerpoint": powerpoint_build(),
        "macos": macos(),
        "commit": git(top, "rev-parse", "HEAD").strip(),
        "dirty": git(top, "status", "--porcelain", "--", *inputs).strip() != "",
        "inputs": inputs,
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }


def write(args):
    root = Path(args.root).resolve() if args.root else None
    decks = read_results(args.results, root)
    top = Path(git(Path(__file__).resolve().parent, "rev-parse", "--show-toplevel").strip())
    sources = json.loads((top / CORPUS / "sources.json").read_text(encoding="utf-8"))
    for path in classify(decks, expected_repairs(sources)):
        print(f"{path}: the corpus data expects a repair, and PowerPoint opened it", file=sys.stderr)
    counts = {result: sum(1 for d in decks if d["result"] == result) for result in [*RESULTS, EXPECTED_REPAIR]}
    report = {"tool": args.tool, **header(args.inputs), "counts": counts, "decks": decks}
    Path(args.report).write_text(json.dumps(report, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(" ".join(f"{k}={v}" for k, v in counts.items()))


def staleness(report, head, changed):
    """Why the report is stale, or None when it is current.

    `head` is the current commit and `changed` the input paths that differ between the
    report's commit and `head`.
    """
    if report.get("dirty"):
        return f"the decks were made from a work tree with changes under {', '.join(report['inputs'])}"
    if report["commit"] == head:
        return None
    if changed:
        shown = ", ".join(changed[:5]) + (f" and {len(changed) - 5} more" if len(changed) > 5 else "")
        return f"made at {report['commit'][:12]}; {shown} changed since"
    return None


def status(args):
    report = json.loads(Path(args.report).read_text(encoding="utf-8"))
    top = Path(git(Path(args.report).resolve().parent, "rev-parse", "--show-toplevel").strip())
    head = git(top, "rev-parse", "HEAD").strip()
    try:
        changed = git(top, "diff", "--name-only", report["commit"], head, "--", *report["inputs"]).split()
    except subprocess.CalledProcessError:
        print(f"stale: commit {report['commit']} is not in this repository")
        return 1
    reason = staleness(report, head, changed)
    if reason is None:
        print(f"current: {report['tool']} on PowerPoint {report['powerpoint']['version']} at {report['commit'][:12]}")
        return 0
    print(f"stale: {reason}")
    return 1


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    w = commands.add_parser("write")
    w.add_argument("results")
    w.add_argument("report")
    w.add_argument("--tool", required=True)
    w.add_argument("--root")
    w.add_argument("--inputs")
    h = commands.add_parser("header")
    h.add_argument("--inputs")
    s = commands.add_parser("status")
    s.add_argument("report")
    e = commands.add_parser("expected")
    e.add_argument("decks", nargs="*")
    args = parser.parse_args()
    if args.command == "write":
        write(args)
        return 0
    if args.command == "header":
        print(json.dumps(header(args.inputs), ensure_ascii=False))
        return 0
    if args.command == "expected":
        print(json.dumps(expected(args.decks), ensure_ascii=False))
        return 0
    return status(args)


if __name__ == "__main__":
    sys.exit(main())
