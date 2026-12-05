"""Joins the schema rows with the model's binding rows and the schema instance round
trip's per-row record, and writes coverage.md.

Usage: python3 join.py <rows.json> <bindings.json> <read-write.json> <render-uses.json> <coverage.md> [--check]

A row is bound when a binding names the same owner, the same XML name and the same
kind, and it has a component when the registry names the prop a deck writes it with.
It is read when an instance held it and the model read it into a typed field, and
written when it was also written back with no difference (`instances --rows` in
testing/roundtrip). A row missing any of the four is unsupported, unless
`no-instance.json` names it: those rows no schema-valid presentation instance can hold,
each entry (a namespace, an owner or one row) with its reason, are listed apart and not
counted as unsupported. An entry that names no row, a row that is supported or a row an
instance held is an error: a row an instance read is not one no instance can hold, so a
row missing only its component stays unsupported.

The render column is the drawing stack's (`render_uses.py`): a row is drawn when the record
`render-uses.json` lists it under `drawn`, and read when it lists it under `read` alone (a reader of
the model names it, and no drawing code uses what the reader made of it). It is not one of the four
columns that make a row supported.
A row the renderer does not draw is exempt when `render-allowlist.json` names it (a namespace,
an owner or one row, each with its reason) and otherwise listed as not drawn. An entry excuses
the rows it names that nothing draws; one that names no row, or only rows the renderer draws, is
an error, and so is a record that names a row no binding holds.

With --check the table is built in memory and compared with the committed file; the run
fails when they differ or when the unbound, component-less, unsupported, no-instance,
exempt or not-drawn count grew.
"""
import collections
import fnmatch
import json
import os
import re
import sys

KINDS = ("Child", "Attribute", "Token")
COLUMNS = ("bound", "component", "read", "write")
NO_INSTANCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "no-instance.json")
RENDER_ALLOWLIST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "render-allowlist.json")


def load(path):
    with open(path) as f:
        return json.load(f)


def any_of(value):
    return value if isinstance(value, list) else [value]


TESTS = {
    "namespace": lambda row, want: row[0].split(":")[0] == want,
    "owner": lambda row, want: fnmatch.fnmatchcase(row[0], want),
    "xml": lambda row, want: fnmatch.fnmatchcase(row[1], want),
    "kind": lambda row, want: row[2] == want,
}


def matches(entry, row):
    """Whether an entry of `no-instance.json` or `render-allowlist.json` names `row`.

    An entry is one row (`row`), or every row that fits all of its fields: `namespace`, `owner`,
    `xml` and `kind`, each a name or a list of names; `owner` and `xml` may use `*` and `?`."""
    if "row" in entry:
        return row == tuple(entry["row"])
    fields = [k for k in TESTS if k in entry]
    if not fields:
        raise ValueError(f"entry names nothing: {json.dumps(entry)}")
    return all(any(TESTS[k](row, want) for want in any_of(entry[k])) for k in fields)


def no_instance(entries, rows, what="no-instance"):
    """Each row the entries name, with the first entry naming it. Fails on an entry naming no row."""
    out = {}
    for e in entries:
        named = [r for r in rows if matches(e, r)]
        if not named:
            raise ValueError(f"{what} entry names no row: {json.dumps(e)}")
        for r in named:
            out.setdefault(r, e)
    return out


def build(rows_path, bindings_path, read_write_path, render_path, entries=None, allowlist=None):
    rows = {tuple(r) for r in load(rows_path)}
    apart = no_instance(load(NO_INSTANCE) if entries is None else entries, rows)
    bindings = load(bindings_path)
    record = {tuple(r[:3]): (r[3], r[4]) for r in load(read_write_path)}
    has = {
        "bound": {tuple(b[:3]) for b in bindings},
        "component": {tuple(b[:3]) for b in bindings if b[4]},
        "read": {k for k, (read, _) in record.items() if read},
        "write": {k for k, (_, write) in record.items() if write},
    }
    record_of_render = load(render_path)
    drawn = {tuple(r) for r in record_of_render["drawn"]}
    read_only = {tuple(r) for r in record_of_render["read"]} - drawn
    stale = sorted((drawn | read_only) - has["bound"])
    if stale:
        raise ValueError(f"the render record names {len(stale)} rows no binding holds, so it is stale; first {stale[0]}")
    counted = rows - set(apart)
    entries_of_render = load(RENDER_ALLOWLIST) if allowlist is None else allowlist
    exempt = no_instance(entries_of_render, counted, "render allowlist")
    for e in entries_of_render:
        if all(r in drawn for r in counted if matches(e, r)):
            raise ValueError(f"render allowlist entry names only rows the renderer draws: {json.dumps(e)}")
    by_ns = collections.defaultdict(collections.Counter)
    render = collections.defaultdict(collections.Counter)
    missing = {c: [] for c in COLUMNS}
    not_drawn, not_named = [], []
    unsupported = 0
    for row in sorted(rows):
        if row in apart:
            if all(row in has[c] for c in COLUMNS):
                raise ValueError(f"no-instance entry names a supported row: {row}")
            if row in record:
                raise ValueError(f"no-instance entry names a row an instance held: {row}")
            continue
        owner, _, kind = row
        ns = owner.split(":")[0]
        by_ns[ns][kind] += 1
        for c in COLUMNS:
            if row in has[c]:
                by_ns[ns][f"{kind} {c}"] += 1
            else:
                missing[c].append(row)
        if any(row not in has[c] for c in COLUMNS):
            unsupported += 1
        render[ns]["rows"] += 1
        if row in drawn:
            render[ns]["drawn"] += 1
        elif row in exempt:
            render[ns]["exempt"] += 1
        elif kind == "Token":
            render[ns]["tokens not named"] += 1
            not_named.append(row)
        else:
            render[ns]["not drawn"] += 1
            not_drawn.append(row)
        if row not in drawn and row in read_only:
            render[ns]["read"] += 1
    wrong = [r for r in missing["write"] if r in record]
    unheld = [r for r in missing["read"] if r not in record]
    reached = {r[0].split(":")[0] for r in rows if r in record}
    count = lambda c: len(rows) - len(apart) - len(missing[c])
    n_drawn = sum(c["drawn"] for c in render.values())
    n_exempt = sum(c["exempt"] for c in render.values())
    n_read = sum(c["read"] for c in render.values())
    lines = ["# Model coverage", "",
             "Every element, attribute and enumeration row of the ECMA-376 schemas in scope and of the "
             "Open XML SDK descriptions of the extension namespaces, joined with the schema binding "
             "tables of `typecore-model` and `typeslides-model`, the component table of `typeslides-registry`, the "
             "per-row record of the schema instance round trip and the per-row record of the drawing "
             "stack. Generated by `testing/coverage/join.py`; see `docs/design/coverage.md` for the rule.", "",
             f"Rows: {len(rows)} · bound: {count('bound')} · unbound: {len(missing['bound'])} · "
             f"with a component: {count('component')} · without a component: {len(missing['component'])} · "
             f"read: {count('read')} · written back: {count('write')} · unsupported: {unsupported} · "
             f"no instance: {len(apart)} · drawn: {n_drawn} · read, not drawn: {n_read} · exempt from drawing: {n_exempt} · "
             f"not drawn: {len(not_drawn)} · tokens not named: {len(not_named)}", "",
             "An unsupported row is one missing any of model, component, read and write. A no-instance "
             "row is one no schema-valid presentation instance can hold; it is listed with its reason "
             "and counted in no column. Each cell is model / component / read / write / rows, rows "
             "without the no-instance rows. A drawn row is one the drawing stack uses, itself or through a reader of the model (see "
             "\"Drawing\"); drawing is not one of the four columns.", "",
             "| Namespace | Elements | Attributes | Tokens |", "| --- | ---: | ---: | ---: |"]
    for ns in sorted(by_ns):
        c = by_ns[ns]
        cell = lambda k: " / ".join(str(c[f"{k} {col}"]) for col in COLUMNS) + f" / {c[k]}" if c[k] else "-"
        lines.append(f"| `{ns}` | " + " | ".join(cell(k) for k in KINDS) + " |")
    lines += ["", "## Rows no presentation instance can hold", "",
              "No schema-valid presentation instance can hold these rows (`testing/coverage/no-instance.json`).", ""]
    lines += reasons(apart)
    lines += ["", "## Drawing", "",
              "A row is drawn when the code of the drawing stack names the model field, choice variant or "
              "token variant that holds it (`testing/coverage/render.json` lists the stack's source "
              "roots, `render_uses.py` finds the uses). The compiler resolves each name, so rows that "
              "share a local name are told apart. A choice variant is one item for every row whose "
              "owner uses the choice, and a token variant one for every attribute of that simple type. A "
              "name proves the stack consumes the value; the comparison with PowerPoint's render proves it "
              "draws it as PowerPoint does. An element or attribute no code names is not drawn. A token no "
              "code names is not necessarily ignored: the stack may handle it through a catch-all arm "
              "or look it up by its text (a preset shape name), neither of which the compiler reports, "
              "so such rows are counted apart as tokens not named. An exempt row is one "
              "`testing/coverage/render-allowlist.json` excuses, with its reason.", "",
              "The model's readers (the resolve layer, the chart and extended chart readers, geometry, ink: "
              "`reader_roots` in `render.json`) are not the drawing stack. A row a reader names is drawn only "
              "when the reader puts it into a value the drawing stack uses (`reader_links.py`); otherwise it "
              "is read, not drawn, and counted in the Read column as well as in Exempt or Not drawn.", "",
              "| Namespace | Rows | Drawn | Read, not drawn | Exempt | Not drawn | Tokens not named |",
              "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for ns in sorted(render):
        c = render[ns]
        lines.append(f"| `{ns}` | {c['rows']} | {c['drawn']} | {c['read']} | {c['exempt']} | {c['not drawn']} | {c['tokens not named']} |")
    lines += ["", "## Rows exempt from drawing", ""]
    lines += reasons({r: e for r, e in exempt.items() if r not in drawn})
    lines += ["", "## Rows the renderer does not draw", "",
              "No code of the drawing stack uses these elements and attributes and no allowlist entry excuses them. "
              "Read marks a row a reader of the model names.", ""]
    lines += table(not_drawn, read_only)
    lines += ["", "## Tokens no code names", "",
              "No code of the drawing stack uses these token variants and no allowlist entry excuses them. "
              "Read marks a row a reader of the model names.", ""]
    lines += table(not_named, read_only)
    lines += ["", "## Unbound rows", ""]
    lines += table(missing["bound"])
    lines += ["", "## Rows without a component", "",
              "No component can write these rows; the component round trip reports the same ones.", ""]
    lines += table(missing["component"])
    lines += ["", "## Rows read or written back wrongly", "",
              "An instance held these rows, and the model did not read them into a typed field or "
              "wrote them back with a difference.", ""]
    lines += table(wrong)
    lines += ["", "## Rows no instance reads into a typed field", "",
              "No instance held these rows where a typed field reads them. A namespace no instance "
              "reaches is counted; a namespace instances reach lists every row it misses.", ""]
    far = collections.Counter(r[0].split(":")[0] for r in unheld if r[0].split(":")[0] not in reached)
    if far:
        lines += ["| Namespace | Rows |", "| --- | ---: |"]
        lines += [f"| `{ns}` | {n} |" for ns, n in sorted(far.items())]
        lines.append("")
    near = [r for r in unheld if r[0].split(":")[0] in reached]
    lines += table(near) if near or not far else []
    totals = {"unbound": len(missing["bound"]), "without a component": len(missing["component"]),
              "unsupported": unsupported, "no instance": len(apart),
              "exempt from drawing": n_exempt, "not drawn": len(not_drawn), "tokens not named": len(not_named),
              "read, not drawn": n_read}
    return "\n".join(lines).rstrip("\n") + "\n", totals


def label(entry):
    """How a report names the rows an entry sets apart."""
    if "row" in entry:
        return f"`{entry['row'][0]}` `{entry['row'][1]}`"
    keys = [k for k in ("namespace", "owner", "xml", "kind") if k in entry]
    names = lambda k: ", ".join(f"`{v}`" for v in any_of(entry[k]))
    if keys == ["owner"]:
        return names("owner")
    return "; ".join(f"{k} {names(k)}" for k in keys)


def reasons(apart):
    """The rows an allowlist or the no-instance list sets apart, one line per entry."""
    if not apart:
        return ["None."]
    counts = collections.Counter(json.dumps(e, sort_keys=True) for e in apart.values())
    out = ["| Rows | Count | Reason |", "| --- | ---: | --- |"]
    for key in sorted(counts):
        e = json.loads(key)
        out.append(f"| {label(e)} | {counts[key]} | {e['reason']} |")
    return out


def table(rows, read=None):
    if not rows:
        return ["None."]
    if read is None:
        return ["| Owner | Name | Kind |", "| --- | --- | --- |"] + [f"| `{o}` | `{x}` | {k} |" for o, x, k in rows]
    return ["| Owner | Name | Kind | Read |", "| --- | --- | --- | --- |"] + [
        f"| `{o}` | `{x}` | {k} | {'yes' if (o, x, k) in read else '-'} |" for o, x, k in rows]


def check(text, totals, old):
    """Why the committed table `old` does not stand for `text`, or None."""
    for label, n in totals.items():
        # A label is matched whole: "not drawn" is also the end of "read, not drawn".
        m = re.search(rf"(?:^|· ){re.escape(label)}: (\d+)", old, re.M)
        if m and n > int(m.group(1)):
            return f"{label} rows grew from {m.group(1)} to {n}"
    if old != text:
        return "stale; regenerate it"
    return None


def main():
    rows_path, bindings_path, read_write_path, render_path, out = [a for a in sys.argv[1:] if not a.startswith("--")]
    try:
        text, totals = build(rows_path, bindings_path, read_write_path, render_path)
    except ValueError as e:
        sys.exit(f"{out}: {e}")
    summary = ", ".join(f"{n} {label}" for label, n in totals.items())
    if "--check" in sys.argv:
        try:
            with open(out) as f:
                old = f.read()
        except FileNotFoundError:
            sys.exit(f"{out} is missing; regenerate it")
        problem = check(text, totals, old)
        if problem:
            sys.exit(f"{out}: {problem}")
        print(f"coverage table current: {summary}")
        return
    with open(out, "w") as f:
        f.write(text)
    print(f"wrote {out}: {summary}")


if __name__ == "__main__":
    main()
