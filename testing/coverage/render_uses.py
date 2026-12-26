"""Finds the schema rows the drawing stack draws and the ones the model's readers read, using
the compiler's own name resolution.

Usage: python3 render_uses.py <render.json> <bindings.json> <out.json> [--work <dir>]

A row is drawn when the code of the drawing stack (the source roots `render.json` lists as
`drawn_roots`) reads, matches or builds the model field or enum variant that holds it, or when a
reader of the model (`reader_roots`) puts it into a value the drawing stack uses
(`reader_links.py`). A row a reader names that reaches no drawing code is read, not drawn. The
compiler decides which field a name means, so `a:CT_TextBodyProperties@vert` and
`a:CT_TableCellProperties@vert` are told apart even though both are Rust fields named `vert`.

The method: a scratch copy of the workspace has every bound field of the model's schema
types, every variant of its choice enums and every variant of its token enums marked
`#[deprecated(note = "<row>")]`, and every struct field and function of the reader files
marked with its place. `cargo check` of the drawing stack's packages then reports each use of
a marked item as a `deprecated` warning, with the note and the use's source span. Uses in files
outside the roots (the model's writers, the PPTX codec, the registry) are ignored. The copy is
built in `--work` (default `target/render-uses` under the repository); the repository is not
touched.

The marks cover every row `bindings.json` holds and no other: the run fails when the two
differ, so a model source this script does not understand cannot hide rows. The drawn roots may
not lie inside the model crate, whose code is the readers': a reader counted as drawing would
count every row it reads drawn.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib

import reader_links

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# A configured path under this prefix is a path of the TypeCORE checkout the workspace resolves;
# the marked copy holds that checkout's crates under the same prefix.
TYPECORE = "typecore/"


def typecore_root(repo=ROOT):
    """The TypeCORE checkout the workspace at `repo` builds with (`testing/typecore_checkout.py`)."""
    return typecore_checkout.root(repo)


def source_path(repo, path):
    """`path` of render.json as a file of the workspace at `repo` or of its TypeCORE checkout."""
    if path.startswith(TYPECORE):
        return os.path.join(typecore_root(repo), path[len(TYPECORE):])
    return os.path.join(repo, path)

# Items whose uses are reported are the ones marked with a note of one of these shapes:
#   f|<ct>|<xml>|<kind>   a struct field of the type <ct> holding the attribute or child <xml>
#   v|<module>::<enum>|<xml>   a variant of a choice enum, holding the child <xml>
#   t|<st>|<token>        a variant of a token enum, holding the token
NOTE = re.compile(r": ([fvt])\|(.*)$")

OOXML_ATTR = re.compile(r"^\s*#\[ooxml\((.*)\)\]\s*$")
STRUCT = re.compile(r"^pub struct (\w+)")
ENUM = re.compile(r"^pub enum (\w+)")
FIELD = re.compile(r"^(\s+)pub (\w+): (.+),\s*$")
VARIANT = re.compile(r"^(\s+)(\w+)\b")
TOKEN_ENUM = re.compile(r'(typecore_ooxml::token_enum!\(\s*\w+\s*,\s*)("[^"]*")(\s*,\s*\{)(.*?)(\}\s*\);)', re.S)
TOKEN_VARIANT = re.compile(r'(\w+)(\s*=>\s*)("(?:[^"\\]|\\.)*")')


def rust_literal(text):
    """`text` as a Rust string literal."""
    return json.dumps(text, ensure_ascii=False)


def attr_of(attrs, name):
    """The string an `#[ooxml(...)]` attribute list gives `name`, or None."""
    m = re.search(rf'(?:^|,)\s*{name}\s*=\s*"([^"]*)"', attrs)
    return m.group(1) if m else None


def enum_of(type_text, module):
    """The (module, enum) a choice field's Rust type names."""
    inner = re.sub(r"\b(?:Vec|Option|Box)<", "", type_text).replace(">", "").strip()
    parts = [p for p in inner.split("::") if p]
    return (parts[-2] if len(parts) > 1 else module, parts[-1])


class Tagged:
    """What marking the schema sources found: the rows, and the owners of each choice enum."""

    def __init__(self):
        self.rows = set()
        self.owners = {}


def mark_schema(text, module, tagged):
    """`text` of one schema source with every bound field and choice variant marked."""
    out = []
    attrs = []
    ct = None
    mode = None
    enum = None
    for line in text.split("\n"):
        m = OOXML_ATTR.match(line)
        if m:
            attrs.append(m.group(1))
            out.append(line)
            continue
        if mode is None:
            if STRUCT.match(line):
                ct = next((attr_of(a, "ct") for a in attrs if attr_of(a, "ct")), None)
                mode = "struct" if ct else None
                attrs = []
            elif ENUM.match(line):
                if any(a.split(",")[0].strip() == "choice" for a in attrs):
                    mode, enum = "enum", (module, ENUM.match(line).group(1))
                attrs = []
            out.append(line)
            continue
        if line.startswith("}"):
            mode, ct, enum, attrs = None, None, None, []
            out.append(line)
            continue
        if mode == "struct":
            f = FIELD.match(line)
            if f:
                indent, _, type_text = f.group(1), f.group(2), f.group(3)
                for a in attrs:
                    head = a.split(",")[0].strip()
                    if head == "choice":
                        tagged.owners.setdefault(enum_of(type_text, module), []).append(ct)
                    for kind, key in (("Attribute", "attr"), ("Child", "child")):
                        xml = attr_of(a, key)
                        if xml is not None and head.startswith(key):
                            tagged.rows.add((ct, xml, kind))
                            out.append(f'{indent}#[deprecated(note = {rust_literal(f"f|{ct}|{xml}|{kind}")})]')
                attrs = []
        else:
            v = VARIANT.match(line)
            if v and attrs:
                xml = next((attr_of(a, "child") for a in attrs if attr_of(a, "child")), None)
                if xml is not None:
                    tagged.rows.add((enum, xml))
                    out.append(f'{v.group(1)}#[deprecated(note = {rust_literal(f"v|{enum[0]}::{enum[1]}|{xml}")})]')
                attrs = []
        out.append(line)
    return "\n".join(out)


def mark_tokens(text, tagged):
    """`text` with every variant of every `token_enum!` invocation marked with its token."""
    def invocation(m):
        st = json.loads(m.group(2))

        def variant(v):
            token = json.loads(v.group(3))
            tagged.rows.add((st, token, "Token"))
            return f"#[deprecated(note = {rust_literal(f't|{st}|{token}')})] {v.group(1)}{v.group(2)}{v.group(3)}"

        return m.group(1) + m.group(2) + m.group(3) + TOKEN_VARIANT.sub(variant, m.group(4)) + m.group(5)

    return TOKEN_ENUM.sub(invocation, text)


MACRO_ARM = "$($variant:ident => $token:literal),+"
MACRO_BODY = "pub enum $name { $($variant,)+ Unknown(String) }"


def accept_marks(macro_source):
    """The `token_enum!` macro changed to pass an attribute on a variant through to the enum."""
    for needle in (MACRO_ARM, MACRO_BODY):
        if macro_source.count(needle) != 1:
            raise ValueError(f"token_enum! no longer reads `{needle}` once; update render_uses.py")
    return macro_source.replace(MACRO_ARM, "$($(#[$mark:meta])* $variant:ident => $token:literal),+").replace(
        MACRO_BODY, "pub enum $name { $($(#[$mark])* $variant,)+ Unknown(String) }")


def schema_files(schema_dir):
    for base, _, names in os.walk(schema_dir):
        for name in sorted(names):
            if name.endswith(".rs"):
                path = os.path.join(base, name)
                rel = os.path.relpath(path, schema_dir).split(os.sep)
                module = rel[0][:-3] if len(rel) == 1 else rel[0]
                yield path, module


def build_overlay(repo, work, config, tagged):
    """A copy of the workspace under `work/repo` with the schema and the token macro marked."""
    top = os.path.join(work, "repo")
    shutil.rmtree(top, ignore_errors=True)
    os.makedirs(top)
    for entry in sorted(os.listdir(repo)):
        if entry in (".git", "target", "node_modules", ".cargo"):
            continue
        src = os.path.join(repo, entry)
        dst = os.path.join(top, entry)
        if entry in ("crates", "apps") or os.path.isfile(src):
            if os.path.isdir(src):
                shutil.copytree(src, dst, symlinks=True, ignore=shutil.ignore_patterns("target"))
            else:
                shutil.copy2(src, dst)
        else:
            os.symlink(src, dst)
    copy_typecore(repo, top)
    for schema_dir in (os.path.join(top, d) for d in config["schema_dirs"]):
        for path, module in schema_files(schema_dir):
            with open(path, encoding="utf-8") as f:
                text = f.read()
            text = mark_tokens(mark_schema(text, module, tagged), tagged)
            if path == os.path.join(schema_dir, "mod.rs"):
                # The model's own code in the schema modules (the derives' expansions) uses every
                # item. The attribute goes after the module's documentation, before any item.
                text = re.sub(r"^(?!//!|$)", "#![allow(deprecated)]\n\n", text, count=1, flags=re.M)
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
    for path in reader_files(top, config["reader_roots"]):
        with open(path, encoding="utf-8") as f:
            text = f.read()
        with open(path, "w", encoding="utf-8") as f:
            f.write(reader_links.mark_reader(text, os.path.relpath(path, top)))
    macro_path = os.path.join(top, config["token_macro_file"])
    with open(macro_path, encoding="utf-8") as f:
        macro = f.read()
    with open(macro_path, "w", encoding="utf-8") as f:
        f.write(accept_marks(macro))
    return top


def package_name(folder):
    """The name the crate in `folder` states in its manifest."""
    with open(os.path.join(folder, "Cargo.toml"), "rb") as f:
        return tomllib.load(f)["package"]["name"]


def keep_apart(manifest, folder):
    """Leaves `folder` out of the workspace of `manifest`: the crates there inherit from their own."""
    with open(manifest, encoding="utf-8") as f:
        text = f.read()
    kept = [*tomllib.loads(text)["workspace"].get("exclude", []), folder]
    text = re.sub(r"^exclude = \[.*?\]\n", "", text, count=1, flags=re.M | re.S)
    text = text.replace("[workspace]\n", f"[workspace]\nexclude = {json.dumps(kept)}\n", 1)
    if tomllib.loads(text)["workspace"].get("exclude") != kept:
        raise ValueError(f"{manifest}: its workspace does not leave out {folder}")
    with open(manifest, "w", encoding="utf-8") as f:
        f.write(text)


def copy_typecore(repo, top):
    """Copies the TypeCORE checkout `repo` builds with under `top/typecore` (its crates copied, the
    rest linked) and has the copy's workspace take its crates from there."""
    source = typecore_root(repo)
    into = os.path.join(top, TYPECORE)
    os.makedirs(into)
    for entry in sorted(os.listdir(source)):
        if entry in (".git", "target", ".cargo"):
            continue
        src = os.path.join(source, entry)
        if entry == "crates":
            shutil.copytree(src, os.path.join(into, entry), symlinks=True,
                            ignore=shutil.ignore_patterns("target"))
        else:
            os.symlink(src, os.path.join(into, entry))
    patches = []
    for name in sorted(os.listdir(os.path.join(into, "crates"))):
        patches.append(f'{name} = {{ path = "{TYPECORE}crates/{name}" }}')
    patches.append(f'typecore-formulary = {{ path = "{TYPECORE}vendor/formulary" }}')
    for name in ("emf-core", "kurbo", "ttf-parser"):
        patches.append(f'{name} = {{ path = "{TYPECORE}vendor/{name}" }}')
    for folder in ("alloc-count", "ooxml-compare", "cambria-trials"):
        name = package_name(os.path.join(source, "testing", folder))
        patches.append(f'{name} = {{ path = "{TYPECORE}testing/{folder}" }}')
    keep_apart(os.path.join(top, "Cargo.toml"), TYPECORE.rstrip("/"))
    os.makedirs(os.path.join(top, ".cargo"))
    with open(os.path.join(top, ".cargo", "config.toml"), "w", encoding="utf-8") as f:
        f.write('[patch."https://github.com/typeoffice-dev/typecore"]\n' + "\n".join(patches) + "\n")


def reader_files(top, roots):
    """The source files of the reader roots in the copy `top`."""
    for root in roots:
        path = os.path.join(top, root)
        if root.endswith(".rs"):
            yield path
            continue
        for base, _, names in os.walk(path):
            for name in sorted(names):
                if name.endswith(".rs") and name != "tests.rs" and "/tests" not in base[len(path):]:
                    yield os.path.join(base, name)


def check_roots(config):
    """Fails when a drawn root lies inside a model crate (one holding a schema folder) or inside a
    reader root."""
    models = [os.path.dirname(d.rstrip("/")).rsplit("/src", 1)[0] + "/" for d in config["schema_dirs"]]
    readers = [r.rstrip("/") for r in config["reader_roots"]]
    for root in config["drawn_roots"]:
        r = root.rstrip("/")
        if any((r + "/").startswith(model) for model in models) or any(r == x or r.startswith(x + "/") or x.startswith(r + "/") for x in readers):
            raise ValueError(f"drawn root {root} holds the model's readers; list it in reader_roots")


def used_notes(lines, roots):
    """The notes of the marked schema items the messages in `lines` (cargo's JSON) report, from
    files under `roots`.

    A root naming a `.rs` file counts that file alone; any other root counts every file under it.
    """
    return {u.note for u in reader_links.uses(lines, NOTE)
            if reader_links.under(u.file, roots) and not u.note.startswith("n|")}


def rows_of(notes, tagged):
    """The row keys the notes stand for; a choice variant stands for its row under every owner of the enum."""
    rows = set()
    for note in notes:
        kind, rest = note.split("|", 1)
        if kind == "f":
            ct, xml, row_kind = rest.split("|", 2)
            rows.add((ct, xml, row_kind))
        elif kind == "t":
            st, token = rest.split("|", 1)
            rows.add((st, token, "Token"))
        else:
            enum, xml = rest.split("|", 1)
            module, name = enum.split("::")
            for ct in tagged.owners.get((module, name), []):
                rows.add((ct, xml, "Child"))
    return rows


def expand_variants(tagged):
    """The row keys marking produced, a choice variant expanded to every owner of its enum."""
    rows = set()
    for key in tagged.rows:
        if len(key) == 3:
            rows.add(key)
        else:
            (module, name), xml = key
            rows.update((ct, xml, "Child") for ct in tagged.owners.get((module, name), []))
    return rows


def bound_rows(bindings_path):
    with open(bindings_path) as f:
        return {tuple(b[:3]) for b in json.load(f)}


def run(config, repo, work, bindings_path):
    """The rows drawn and the rows the readers read, each sorted."""
    check_roots(config)
    tagged = Tagged()
    top = build_overlay(repo, work, config, tagged)
    marked = expand_variants(tagged)
    bound = bound_rows(bindings_path)
    if marked != bound:
        extra, missing = sorted(marked - bound), sorted(bound - marked)
        raise ValueError(
            f"the marks and bindings.json disagree: {len(extra)} marked rows no binding holds "
            f"(first {extra[:3]}), {len(missing)} bound rows not marked (first {missing[:3]})")
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(work, "target"), RUSTFLAGS="-W deprecated")
    command = ["cargo", "check", "--message-format=json"]
    for package in config["packages"]:
        command += ["-p", package]
    child = subprocess.Popen(command, cwd=top, env=env, stdout=subprocess.PIPE, text=True)
    roots = config["drawn_roots"] + config["reader_roots"]
    # One pass over the stream: cargo's JSON is large and only the marked uses matter.
    found = [u for u in reader_links.uses(child.stdout, NOTE) if reader_links.under(u.file, roots)]
    if child.wait() != 0:
        raise RuntimeError(f"{' '.join(command)} failed in {top}")
    drawn, read = reader_links.live_notes(found, top, config["drawn_roots"], config["reader_roots"])
    return sorted(rows_of(drawn, tagged)), sorted(rows_of(read, tagged))


def main():
    parser = argparse.ArgumentParser(description="Finds the schema rows the drawing stack names.")
    parser.add_argument("config", help="render.json: the packages to check and the source roots that count")
    parser.add_argument("bindings", help="bindings.json, from testing/coverage's dump")
    parser.add_argument("out", help="where the rows go, as a JSON list of [owner, xml, kind]")
    parser.add_argument("--work", default=os.path.join(ROOT, "target", "render-uses"),
                        help="the scratch directory the marked copy is built in")
    args = parser.parse_args()
    with open(args.config) as f:
        config = json.load(f)
    try:
        drawn, read = run(config, ROOT, os.path.abspath(args.work), args.bindings)
    except (ValueError, RuntimeError) as e:
        sys.exit(f"render_uses: {e}")
    with open(args.out, "w") as f:
        f.write(record(drawn, read))
    print(f"wrote {args.out}: {len(drawn)} rows drawn, {len(read)} rows the readers read")


def record(drawn, read):
    """The committed record: the rows drawn and the rows the readers read, one row a line."""
    rows = lambda rs: ",\n".join("    " + json.dumps(r) for r in rs)
    return '{\n  "drawn": [\n' + rows(drawn) + '\n  ],\n  "read": [\n' + rows(read) + '\n  ]\n}\n'


if __name__ == "__main__":
    main()
