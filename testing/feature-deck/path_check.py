#!/usr/bin/env python3
"""Find repository paths named in code, tests, documents and scripts that do not resolve.

    python3 testing/feature-deck/path_check.py [FILE ...]

Run from anywhere inside the repository. Without FILE the script reads every tracked file of the
kinds below; with FILE it reads those files only. It prints `file:line: path` for every path that
resolves nowhere and exits 1 when it printed one.

Read: source and scripts (.rs .py .ts .tsx .js .mjs .sh .cs .applescript) and Markdown (.md), outside
the folders in SKIPPED_FOLDERS. Data files (.json .tsv .txt), which record runs, are not read.

A repository path is a token whose first folder is a top-level folder of the repository, ending in
one of EXTENSIONS or starting with `testing/`; in Markdown, a token starting with `./` or `../` and
ending in one of EXTENSIONS is one too, read from the file's folder. A string escape (`\t`, `\n`)
ends a token. Skipped: a token next to a placeholder (`<`, `*`, `{`, `$`, `...`), a path under one of
OUTPUT_FOLDERS (builds and runs write them), a path in another repository written
`owner/repository:path`, and a path matching a pattern of `path_check.allow` beside this script (one
glob per line, `#` comments: the made-up paths a test feeds the code it tests).

A path resolves when the file or folder exists, or when a commit the same file names by its full
40-digit SHA holds it, so a deck since deleted can be named where the file says which commit holds it.
"""

import re
import subprocess
from fnmatch import fnmatch
import sys
from pathlib import Path

EXTENSIONS = (".pptx", ".emf", ".png", ".tsv", ".json", ".py")
READ_SUFFIXES = (".rs", ".py", ".ts", ".tsx", ".js", ".mjs", ".sh", ".cs", ".applescript", ".md")
# Third-party trees kept as they were published.
SKIPPED_FOLDERS = ("vendor/",)
# Folders builds and runs write into; nothing in them is tracked.
OUTPUT_FOLDERS = ("target/", "node_modules/")
TOKEN = re.compile(r"[A-Za-z0-9_.@+\-/]+")
SHA = re.compile(r"\b[0-9a-f]{40}\b")
ESCAPE = re.compile(r"\\[tnr]")
OTHER_REPOSITORY = re.compile(r"[A-Za-z0-9_.\-]+/[A-Za-z0-9_.\-]+:$")
PLACEHOLDER = ("<", ">", "*", "{", "}", "$", "...", "…")
HERE = Path(__file__).resolve().parent


def git(*args, cwd):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout


def candidates(line, top_level, markdown):
    """The tokens of `line` that name a repository path, trailing punctuation and `:line` cut off."""
    line = ESCAPE.sub(" ", line)
    for match in TOKEN.finditer(line):
        start, end = match.span()
        before, after = line[:start], line[end:]
        if before.endswith(PLACEHOLDER) or after.startswith(PLACEHOLDER):
            continue
        if OTHER_REPOSITORY.search(before):
            continue
        token = match.group(0).rstrip(".,;:-")
        if "/" not in token or token.startswith(("/", "@")) or before.endswith("://"):
            continue
        relative = token.startswith(("./", "../"))
        if relative:
            if not (markdown and token.endswith(EXTENSIONS)):
                continue
        elif token.split("/", 1)[0] not in top_level:
            continue
        elif not (token.endswith(EXTENSIONS) or token.startswith("testing/")):
            continue
        if token.removeprefix("./").startswith(OUTPUT_FOLDERS) or "/target/" in token:
            continue
        yield token


class Resolver:
    def __init__(self, root):
        self.root = root
        self.commit_trees = {}

    def tree(self, sha):
        if sha not in self.commit_trees:
            try:
                self.commit_trees[sha] = git("ls-tree", "-r", "--name-only", sha, cwd=self.root).splitlines()
            except subprocess.CalledProcessError:
                self.commit_trees[sha] = []
        return self.commit_trees[sha]

    def resolves(self, token, file, shas):
        bare = token.rstrip("/")
        if token.startswith(("./", "../")):
            path = (self.root / Path(file).parent / bare).resolve()
        else:
            path = self.root / bare
        if path.exists():
            return True
        try:
            relative = str(path.resolve().relative_to(self.root.resolve()))
        except ValueError:
            return False
        return any(any(p == relative or p.startswith(relative + "/") for p in self.tree(sha)) for sha in shas)


def allowed_patterns():
    path = HERE / "path_check.allow"
    if not path.exists():
        return []
    return [line.strip() for line in path.read_text().splitlines() if line.strip() and not line.startswith("#")]


def files_to_read(root, given):
    if given:
        return [str(Path(f).resolve().relative_to(root.resolve())) for f in given]
    return [
        p for p in git("ls-files", cwd=root).splitlines()
        if p.endswith(READ_SUFFIXES) and not p.startswith(SKIPPED_FOLDERS)
    ]


def main():
    root = Path(git("rev-parse", "--show-toplevel", cwd=Path.cwd()).strip())
    resolver = Resolver(root)
    top_level = {p.split("/", 1)[0] for p in git("ls-files", cwd=root).splitlines() if "/" in p}
    allowed = allowed_patterns()
    findings = []
    files = files_to_read(root, sys.argv[1:])
    for file in files:
        try:
            text = (root / file).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError):
            continue
        shas = set(SHA.findall(text))
        for number, line in enumerate(text.splitlines(), 1):
            for token in candidates(line, top_level, file.endswith(".md")):
                if any(fnmatch(token, pattern) for pattern in allowed):
                    continue
                if not resolver.resolves(token, file, shas):
                    findings.append(f"{file}:{number}: {token}")
    for finding in findings:
        print(finding)
    print(f"path_check: {len(files)} files read, {len(findings)} paths that resolve nowhere")
    sys.exit(1 if findings else 0)


if __name__ == "__main__":
    main()
