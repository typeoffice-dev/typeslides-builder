"""Which schema rows the model's readers carry to the drawing stack.

The model's readers (`reader_roots` in `render.json`: the resolve layer, the chart and extended
chart readers, geometry, ink) turn schema values into values of their own, and the drawing stack
names those, not the schema. A row is drawn when the drawing stack names it, or when a reader puts
it into a value the drawing stack uses; a row a reader names and nothing carries on is read, not
drawn.

The readers' own items are marked in the same scratch copy as the schema: every field of a struct
and every function of a reader file gets `#[deprecated(note = "n|<file>:<line>|<name>")]`, so the
compiler reports each use of them with its place. The places then make a graph:

- a **region** is where a reader produces something: the initializer of a struct field in a struct
  literal (`gap_depth: percent(c.gap_depth)`), owned by that field, or the body of a function,
  owned by the function. The innermost region holds a use. The bodies of trait implementations and
  trait default methods, which no name reaches, and code in no region are always live;
- an item is **live** when the drawing stack names it, or when a live region uses it;
- a schema row is drawn when the drawing stack names it or a live region uses it.

A field written in a struct literal is not a use of it: writing `ChartData { gap_depth: .. }`
makes the region, and only a reading makes the field live. A schema field a reader writes (a
default, a value built for a later stage) is no use of its row either.
"""
import json
import os
import re

ITEM_NOTE = re.compile(r": n\|([^|]+)\|(\w+)$")

STRUCT = re.compile(r"\bstruct\s+(\w+)\s*(?:<[^{;()]*>)?\s*(?:where[^{;]*)?\{")
FIELD = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:(?!:)")
FN = re.compile(r"\bfn\s+(\w+)")


def mask(text):
    """`text` with every comment, string and character literal blanked to spaces, lengths kept,
    so brackets can be matched on it."""
    out = list(text)
    i, n = 0, len(text)

    def blank(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c == "r" and re.match(r'r#*"', text[i:i + 8]) and not (i and (text[i - 1].isalnum() or text[i - 1] == "_")):
            hashes = re.match(r'r(#*)"', text[i:]).group(1)
            end = text.find('"' + hashes, i + len(hashes) + 2)
            j = n if end < 0 else end + 1 + len(hashes)
            blank(i, j)
            i = j
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i, j + 1)
            i = j + 1
        elif c == "'":
            m = re.match(r"'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'", text[i:i + 12])
            if m:
                blank(i, i + m.end())
                i += m.end()
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


def closing(masked, start):
    """The offset of the bracket that closes the one at `start`."""
    depth = 0
    for k in range(start, len(masked)):
        if masked[k] in "([{":
            depth += 1
        elif masked[k] in ")]}":
            depth -= 1
            if depth == 0:
                return k
    return len(masked)


def opener(masked, at):
    """The offset of the innermost `{` enclosing offset `at`, or -1."""
    depth = 0
    for k in range(at - 1, -1, -1):
        if masked[k] in ")]}":
            depth += 1
        elif masked[k] in "([{":
            if depth == 0:
                return k if masked[k] == "{" else opener(masked, k)
            depth -= 1
    return -1


def head(masked, brace):
    """The text of the item a `{` opens: back to the end of the item before it."""
    k = brace - 1
    while k >= 0 and masked[k] not in ";{}":
        k -= 1
    return masked[k + 1:brace]


def body(masked, at):
    """The `{` and `}` of the body of the function whose name ends at `at`; None without one."""
    depth = 0
    for k in range(at, len(masked)):
        ch = masked[k]
        if ch in "([<" and not (ch == "<" and masked[k - 1] == "-"):
            depth += 1
        elif ch in ")]>" and not (ch == ">" and masked[k - 1] == "-"):
            depth -= 1
        elif ch == ";" and depth <= 0:
            return None
        elif ch == "{" and depth <= 0:
            return k, closing(masked, k)
    return None


def in_macro_rules(masked, at):
    k = opener(masked, at)
    while k >= 0:
        if re.search(r"macro_rules!\s*\w+\s*$", head(masked, k)):
            return True
        k = opener(masked, k)
    return False


def fn_kind(masked, at):
    """`marked` for a function a name can reach, `live` for one inside a trait or a trait impl."""
    k = opener(masked, at)
    while k >= 0:
        h = head(masked, k)
        if re.search(r"\bimpl\b.*\bfor\b", h, re.S) or re.search(r"\btrait\s+\w+", h):
            return "live"
        if re.search(r"\b(impl|mod)\b", h):
            return "marked"
        k = opener(masked, k)
    return "marked"


def mark_reader(text, rel):
    """`text` of the reader file `rel` with its struct fields and reachable functions marked."""
    masked = mask(text)
    inserts = {}
    for m in STRUCT.finditer(masked):
        brace = m.end() - 1
        end = closing(masked, brace)
        if in_macro_rules(masked, brace):
            continue
        pos = masked.find("\n", brace) + 1
        while 0 < pos < end:
            line_end = masked.find("\n", pos)
            line = masked[pos:line_end]
            f = FIELD.match(line)
            if f and opener(masked, pos + len(f.group(1))) == brace:
                number = text.count("\n", 0, pos) + 1
                inserts[pos] = f'{f.group(1)}#[deprecated(note = "n|{rel}:{number}|{f.group(2)}")]\n'
            pos = line_end + 1
    for m in FN.finditer(masked):
        if in_macro_rules(masked, m.start()) or fn_kind(masked, m.start()) != "marked":
            continue
        if body(masked, m.end()) is None:
            continue
        pos = masked.rfind("\n", 0, m.start()) + 1
        indent = re.match(r"\s*", masked[pos:]).group(0)
        number = text.count("\n", 0, pos) + 1
        inserts[pos] = f'{indent}#[deprecated(note = "n|{rel}:{number}|{m.group(1)}")]\n'
    out, last = [], 0
    for pos in sorted(inserts):
        out += [text[last:pos], inserts[pos]]
        last = pos
    return "".join(out + [text[last:]])


def regions(text):
    """The function bodies of `text` (marked as `mark_reader` wrote it): (start, end, owner), the
    owner an item note or `live`."""
    masked = mask(text)
    out = []
    for m in FN.finditer(masked):
        if in_macro_rules(masked, m.start()):
            continue
        span = body(masked, m.end())
        if span is None:
            continue
        line_start = masked.rfind("\n", 0, m.start()) + 1
        before = text[text.rfind("\n", 0, line_start - 1) + 1:line_start]
        note = re.search(r'#\[deprecated\(note = "n\|([^"]+)"\)\]', before)
        owner = note.group(1) if note and note.group(1).endswith("|" + m.group(1)) else "live"
        out.append((span[0], span[1], owner))
    return out


def construction(masked, at):
    """The initializer of the struct literal field whose name starts at `at`, as (start, end);
    `None` when the name is read there, not written. The compiler's span of a written field covers
    the name and its value, so the name's end is found here."""
    end = at
    while end < len(masked) and (masked[end].isalnum() or masked[end] == "_"):
        end += 1
    k = at - 1
    while k >= 0 and masked[k].isspace():
        k -= 1
    if k < 0 or masked[k] not in "{,":
        return None
    j = end
    while j < len(masked) and masked[j].isspace():
        j += 1
    if masked.startswith(":", j) and not masked.startswith("::", j):
        depth = 0
        for e in range(j + 1, len(masked)):
            ch = masked[e]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                if depth == 0:
                    return (j + 1, e)
                depth -= 1
            elif ch == "," and depth == 0:
                return (j + 1, e)
        return (j + 1, len(masked))
    return None


class Use:
    """One deprecated use the compiler reported: its file, its offset and length in bytes, and the
    note of what it names."""

    def __init__(self, file, start, end, note):
        self.file, self.start, self.end, self.note = file, start, end, note


def outer_span(span):
    """The span of the code a use was written in: the call site of a macro expansion. None for
    code a derive wrote."""
    while span.get("expansion"):
        expansion = span["expansion"]
        if expansion.get("macro_decl_name", "").startswith("#[derive"):
            return None
        span = expansion["span"]
    return span


def uses(lines, note_pattern):
    """Every deprecated use in `lines` (cargo's JSON) whose note `note_pattern` reads."""
    out = []
    for line in lines:
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") != "compiler-message":
            continue
        message = message["message"]
        if (message.get("code") or {}).get("code") != "deprecated":
            continue
        first = message["message"].split("\n")[0]
        m = note_pattern.search(first) or ITEM_NOTE.search(first)
        spans = [s for s in message["spans"] if s["is_primary"]]
        if not (m and spans):
            continue
        span = outer_span(spans[0])
        if span is None:
            continue
        note = first[first.index(": ") + 2:] if m.re is ITEM_NOTE else m.group(1) + "|" + m.group(2)
        out.append(Use(span["file_name"], span.get("byte_start", 0), span.get("byte_end", 0), note))
    return out


def under(file, roots):
    files = {r for r in roots if r.endswith(".rs")}
    prefixes = tuple(r.rstrip("/") + "/" for r in roots if r not in files)
    return file in files or file.startswith(prefixes)


def live_notes(all_uses, top, drawn_roots, reader_roots):
    """The notes the drawing stack reaches: named in its roots, or used by a live region of a
    reader. Returns (drawn schema notes, schema notes the readers name)."""
    drawn = {u.note for u in all_uses if under(u.file, drawn_roots)}
    reader_uses = [u for u in all_uses if under(u.file, reader_roots)]
    read = {u.note for u in reader_uses if not u.note.startswith("n|")}
    by_file = {}
    for u in reader_uses:
        by_file.setdefault(u.file, []).append(u)
    edges = {}
    for file, file_uses in by_file.items():
        with open(os.path.join(top, file), "rb") as f:
            raw = f.read()
        text = raw.decode("utf-8")
        # Spans count bytes; the masks and regions count characters.
        to_char = _byte_to_char(raw)
        masked = mask(text)
        spans = regions(text)
        written = []
        for u in file_uses:
            if u.note.startswith(("n|", "f|")):
                init = construction(masked, to_char(u.start))
                if init is not None:
                    # A reader's own field written owns what makes it; a schema field written
                    # (a default, a value built for a later stage) carries nothing to the drawing.
                    if u.note.startswith("n|"):
                        written.append((init[0], init[1], u.note[2:]))
                    u.note = None
        spans += written
        for u in file_uses:
            if u.note is None:
                continue
            at = to_char(u.start)
            inside = [s for s in spans if s[0] <= at < s[1]]
            owner = min(inside, key=lambda s: s[1] - s[0])[2] if inside else "live"
            edges.setdefault(owner, set()).add(u.note)
    live = {n[2:] for n in drawn if n.startswith("n|")}
    work = ["live"] + sorted(live)
    reached = set(drawn)
    seen = set()
    while work:
        owner = work.pop()
        if owner in seen:
            continue
        seen.add(owner)
        for note in edges.get(owner, ()):
            reached.add(note)
            if note.startswith("n|"):
                work.append(note[2:])
    return {n for n in reached if not n.startswith("n|")}, read


def _byte_to_char(raw):
    if raw.isascii():
        return lambda b: b
    cut = [0]
    for ch in raw.decode("utf-8"):
        cut.append(cut[-1] + len(ch.encode("utf-8")))
    index = {b: i for i, b in enumerate(cut)}
    return lambda b: index[b]
