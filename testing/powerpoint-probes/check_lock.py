"""Fails when a script under testing/ drives PowerPoint without the shared helpers.

Every shell script that drives PowerPoint sources `lib/powerpoint.sh` and takes the lock through
`typeslides_ppt_lock` or `typeslides_ppt_locked`; every Python script imports `lib/powerpoint.py` and takes it
through `hold_lock()`, `locked()` or `run_locked()`; Rust code runs its PowerPoint work under
`lockf` (testing/reference). A script drives PowerPoint when its code (comment lines left out):

- runs osascript and names Microsoft PowerPoint, or runs an .applescript/.scpt file that does;
- opens PowerPoint with `open -a "Microsoft PowerPoint"`;
- posts events to a process with CGEventPostToPid.

AppleScript and Swift sources are run by such a script, not on their own, so they are not
checked for the lock. A script or a Swift source that posts events to whatever stands in front
(`CGEventPost`, `CGEvent.post(tap:)`, cliclick, System Events' `key code` and `keystroke`) fails wherever
it is not lib/events.swift, which asks for PowerPoint before each event. A script that only calls
another checked script (or testing/reference) needs nothing.

    python3 -I check_lock.py [<repository root>]

Prints each script that drives PowerPoint without the helper and exits 1; exits 0 when there is
none.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELPER = Path("testing/powerpoint-probes/lib")
# The helper itself and this check name the patterns as data.
EXEMPT = {
    HELPER / "powerpoint.sh",
    HELPER / "powerpoint.py",
    Path("testing/powerpoint-probes/check_lock.py"),
    Path("testing/powerpoint-probes/test_check_lock.py"),
    Path("testing/powerpoint-probes/test_powerpoint_lib.py"),
}
SUFFIXES = {".sh", ".py", ".rs"}
SKIP_DIRS = {"target", "__pycache__", "node_modules", ".git"}

APP = re.compile(r"Microsoft[ \\]+PowerPoint")
OPEN_APP = re.compile(r"\bopen\b[^\n]*?-a\s*[\"']?Microsoft[ \\]+PowerPoint")
SCRIPT_FILE = re.compile(r"([\w.-]+\.(?:applescript|scpt))\b")
SOURCES_SH = re.compile(r"^\s*(?:\.|source)\s+[\"']?\S*lib/powerpoint\.sh", re.MULTILINE)
LOCKS_SH = re.compile(r"\btypeslides_ppt_lock(?:ed)?\b")
IMPORTS_PY = re.compile(r"^\s*(?:import\s+powerpoint\b|from\s+powerpoint\s+import\b)", re.MULTILINE)
LOCKS_PY = re.compile(r"\b(?:hold_lock|locked|run_locked)\(")
POSTS = re.compile(r"CGEventPost\(|\.post\(tap:|[\"']cliclick[\"']|\bcliclick |to key code\b|\bkeystroke [\"{]")
LOCKS_RS = re.compile(r"\"lockf\"")


def code(text: str, suffix: str) -> str:
    """`text` without its comment lines."""
    mark = "//" if suffix == ".rs" else "#"
    return "\n".join(line for line in text.splitlines() if not line.lstrip().startswith(mark))


class Tree:
    """The files under `root`/testing, with the AppleScript files indexed by name."""

    def __init__(self, root: Path):
        self.root = root
        self.files: list[Path] = []
        self.swift: list[Path] = []
        self.scripts: dict[str, list[Path]] = {}
        base = root / "testing"
        for path in sorted(base.rglob("*")):
            rel = path.relative_to(root)
            if any(part in SKIP_DIRS or part.startswith(".") for part in rel.parts[:-1]):
                continue
            if not path.is_file():
                continue
            if path.suffix == ".swift":
                self.swift.append(rel)
            elif path.suffix in SUFFIXES:
                self.files.append(rel)
            elif path.suffix in (".applescript", ".scpt"):
                self.scripts.setdefault(path.name, []).append(path)

    def names_app(self, script: str, near: Path) -> bool:
        """Whether the AppleScript file `script`, as a script in folder `near` would find it,
        names PowerPoint: the one beside it or in a folder above it, else any of that name."""
        candidates = self.scripts.get(script, [])
        folder = self.root / near
        while True:
            for c in candidates:
                if c.parent == folder:
                    candidates = [c]
                    break
            else:
                if folder == self.root or folder.parent == folder:
                    break
                folder = folder.parent
                continue
            break
        for c in candidates:
            try:
                if APP.search(c.read_text(errors="replace")):
                    return True
            except OSError:
                continue
        return False


def drives(text: str, rel: Path, tree: Tree) -> str:
    """Why the script drives PowerPoint, or "" when it does not."""
    body = code(text, rel.suffix)
    if "CGEventPostToPid" in body:
        return "posts events with CGEventPostToPid"
    if OPEN_APP.search(body):
        return 'opens "Microsoft PowerPoint"'
    if "osascript" in body:
        if APP.search(body):
            return "runs osascript naming Microsoft PowerPoint"
        for script in sorted(set(SCRIPT_FILE.findall(body))):
            if tree.names_app(script, rel.parent):
                return f"runs {script}, which names Microsoft PowerPoint"
    return ""


def uses_helper(text: str, suffix: str) -> bool:
    body = code(text, suffix)
    if suffix == ".sh":
        return bool(SOURCES_SH.search(body) and LOCKS_SH.search(body))
    if suffix == ".py":
        return bool(IMPORTS_PY.search(body) and LOCKS_PY.search(body))
    return bool(LOCKS_RS.search(body))


def offenders(root: Path = ROOT) -> list[str]:
    tree = Tree(root)
    out = []
    for rel in tree.files:
        if rel in EXEMPT:
            continue
        try:
            text = (root / rel).read_text(errors="replace")
        except OSError:
            continue
        why = drives(text, rel, tree)
        if why and not uses_helper(text, rel.suffix):
            need = {
                ".sh": "source testing/powerpoint-probes/lib/powerpoint.sh and call typeslides_ppt_lock or typeslides_ppt_locked",
                ".py": "import testing/powerpoint-probes/lib/powerpoint.py and call hold_lock(), locked() or run_locked()",
                ".rs": "run it under lockf on the PowerPoint lock",
            }[rel.suffix]
            out.append(f"{rel}: {why}; {need}")
    for rel in tree.files + tree.swift:
        if rel in EXEMPT or rel == HELPER / "events.swift":
            continue
        body = code((root / rel).read_text(errors="replace"), "." + ("rs" if rel.suffix == ".swift" else rel.suffix[1:]))
        if POSTS.search(body):
            out.append(f"{rel}: posts events to whatever stands in front; post them through testing/powerpoint-probes/lib/events.swift")
    return out


def main(argv: list[str]) -> int:
    root = Path(argv[0]).resolve() if argv else ROOT
    found = offenders(root)
    for line in found:
        print(line)
    if found:
        print(f"{len(found)} script(s) drive PowerPoint without the shared helpers", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
