#!/usr/bin/env python3
"""Lists every external dependency of the TypeSlides and TypeCORE repositories and compares each with its
latest stable release on crates.io or npm.

Usage: dependency-audit.py <report.json> [<repository dir>...]
The repositories default to this checkout and its siblings typeslides-viewer and
typeslides-editor where they exist. Prints the dependencies behind a breaking release.

A crate under a repository's vendor/ is a fork: its own version is compared with the latest
release of the crate it forks (`package.metadata.fork-of`, or its package name), and its
dependencies are listed like any other. A repository's scripts/dependency-audit.toml names, under
[held.<name>], each requirement that cannot move (`version`) with the requirement of another
dependency that holds it (`reason`); a held requirement is printed with that reason and not counted
as behind, and the dependency's other requirements are judged as usual.
"""
import json, pathlib, re, sys, time, tomllib, urllib.request

HERE = pathlib.Path(__file__).resolve().parent.parent
DEFAULT = [HERE] + [HERE.parent / n for n in ("typeslides-viewer", "typeslides-editor")]
REPOS = [pathlib.Path(p).resolve() for p in sys.argv[2:]] or [p for p in DEFAULT if p.is_dir()]
UA = {"User-Agent": "typeslides-dependency-audit"}
SKIP = re.compile(r"^typeslides|^typecore|^ooxml-|^cambria|^emf-core$|^formulary")

def held():
    out = {}
    for repo in REPOS:
        p = repo / "scripts" / "dependency-audit.toml"
        if p.is_file():
            for name, entry in tomllib.loads(p.read_text()).get("held", {}).items():
                out[name] = (entry["version"], entry["reason"])
    return out

def reqs():
    out = {}
    for repo in REPOS:
        for p in repo.rglob("Cargo.toml"):
            if "/target/" in str(p) or "/node_modules/" in str(p):
                continue
            t = tomllib.loads(p.read_text())
            if "/vendor/" in str(p):
                pkg = t.get("package", {})
                name = pkg.get("metadata", {}).get("fork-of", pkg.get("name"))
                if name and pkg.get("version"):
                    out.setdefault(("cargo", name), set()).add(
                        ("=" + pkg["version"], f"{repo.name}:{p.relative_to(repo)} (fork)"))
            tables = [t.get("workspace", {}).get("dependencies", {})]
            for k in ("dependencies", "dev-dependencies", "build-dependencies"):
                tables.append(t.get(k, {}))
            for tgt in t.get("target", {}).values():
                for k in ("dependencies", "dev-dependencies"):
                    tables.append(tgt.get(k, {}))
            for table in tables:
                for name, spec in table.items():
                    if isinstance(spec, dict):
                        if spec.get("workspace") or "path" in spec or "git" in spec:
                            continue
                        name = spec.get("package", name)
                        ver = spec.get("version")
                    else:
                        ver = spec
                    if not ver or SKIP.search(name):
                        continue
                    out.setdefault(("cargo", name), set()).add((ver, f"{repo.name}:{p.relative_to(repo)}"))
        for p in repo.rglob("package.json"):
            # .vscode-test holds the VS Code download the extension's tests run in.
            if "node_modules" in str(p) or "/target/" in str(p) or "/.vscode-test/" in str(p):
                continue
            t = json.loads(p.read_text())
            for k in ("dependencies", "devDependencies", "peerDependencies"):
                for name, ver in t.get(k, {}).items():
                    if ver.startswith(("workspace:", "file:", "link:")) or name.startswith("@typeslides/"):
                        continue
                    out.setdefault(("npm", name), set()).add((ver, f"{repo.name}:{p.relative_to(repo)}"))
    return out

def latest(kind, name):
    url = (f"https://crates.io/api/v1/crates/{name}" if kind == "cargo"
           else f"https://registry.npmjs.org/{name}/latest")
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=20) as r:
            d = json.load(r)
    except OSError as e:
        return f"error {e}"
    if kind == "cargo":
        return d["crate"]["max_stable_version"]
    return d.get("version", "?")

def behind(req, new):
    nums = lambda v: [int(x) for x in re.findall(r"\d+", v)[:3]] + [0, 0, 0]
    r, n = nums(req.lstrip("^~=<> ")), nums(new)
    # A fork (`=x.y.z`) is behind any later release of the crate it forks.
    if req.startswith("="):
        return r != n
    # A caret requirement admits the latest unless the leftmost non-zero part moved.
    if r[0] != n[0]:
        return True
    if r[0] == 0 and r[1] != n[1]:
        return True
    if r[0] == 0 and r[1] == 0 and r[2] != n[2]:
        return True
    return False

HELD = held()
rows = []
for (kind, name), uses in sorted(reqs().items()):
    new = latest(kind, name)
    time.sleep(0.25 if kind == "cargo" else 0.05)
    vers = sorted({v for v, _ in uses})
    judged = [v for v in vers if HELD.get(name, (None,))[0] != v]
    flag = any(behind(v, new) for v in judged) if not new.startswith("error") else None
    if flag is False and len(judged) < len(vers) and behind(HELD[name][0], new):
        flag = "held"
    rows.append((kind, name, vers, new, flag, sorted({w for _, w in uses})))
json.dump(rows, open(sys.argv[1], "w"), indent=1, default=list)
behind_count = held_count = 0
for kind, name, vers, new, flag, where in rows:
    if flag:
        line = f"{kind:5} {name:28} {','.join(vers):22} -> {new:12} {where[0]}{' +%d' % (len(where)-1) if len(where)>1 else ''}"
        if flag == "held":
            held_count += 1
            print(f"HELD   {line}\n       {HELD[name][0]}: {HELD[name][1]}")
        else:
            behind_count += 1
            print(f"BEHIND {line}")
print(f"{len(rows)} dependencies, {behind_count} behind a breaking release, {held_count} held, {sum(1 for r in rows if r[4] is None)} lookup errors")
