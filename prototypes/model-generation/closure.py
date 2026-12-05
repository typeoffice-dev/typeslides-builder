"""Counts the complex types, element rows, attribute rows and enumeration rows reachable from a type."""
import sys
from xsd import Schema, q, XS

s = Schema(sys.argv[1])
start = (("http://schemas.openxmlformats.org/drawingml/2006/main"), sys.argv[2])
cts, sts, elem_rows, attr_rows, enum_rows = set(), set(), set(), set(), set()
todo = [start]


def walk_particles(node, owner, tns):
    for c in node.iter():
        if c.tag == q("element"):
            name = c.get("name") or s.qname(c, c.get("ref"))[1]
            elem_rows.add((owner, name))
            t = s.qname(c, c.get("type"))
            if t: todo.append(t)
        elif c.tag == q("group") and c.get("ref"):
            g = s.groups.get(s.qname(c, c.get("ref")))
            if g: walk_particles(g[0], owner, g[1])
        elif c.tag == q("attributeGroup") and c.get("ref"):
            g = s.agroups.get(s.qname(c, c.get("ref")))
            if g: walk_particles(g[0], owner, g[1])
        elif c.tag == q("attribute"):
            name = c.get("name") or c.get("ref")
            attr_rows.add((owner, name))
            t = s.qname(c, c.get("type"))
            if t: todo.append(t)
        elif c.tag in (q("extension"), q("restriction")) and c.get("base"):
            todo.append(s.qname(c, c.get("base")))


while todo:
    t = todo.pop()
    if t in s.complex and t not in cts:
        cts.add(t)
        node, tns = s.complex[t]
        walk_particles(node, t[1], tns)
    elif t in s.simple and t not in sts:
        sts.add(t)
        node, _ = s.simple[t]
        for e in node.iter(q("enumeration")):
            enum_rows.add((t[1], e.get("value")))
        for c in node.iter():
            if c.tag == q("restriction") and c.get("base"):
                todo.append(s.qname(c, c.get("base")))
            if c.tag == q("union"):
                for m in (c.get("memberTypes") or "").split():
                    todo.append(s.qname(c, m))
print(f"complex types {len(cts)} · simple types {len(sts)} · element rows {len(elem_rows)} · attribute rows {len(attr_rows)} · enumeration rows {len(enum_rows)}")
