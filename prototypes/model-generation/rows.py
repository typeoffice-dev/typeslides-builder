"""Lists the schema rows of a complex type's closure as JSON: [owner, xml, kind]."""
import json
import sys

from xsd import Schema, q
from xsdgen import PREFIX, DML

s = Schema(sys.argv[1])
rows, seen, todo = set(), set(), [(DML, sys.argv[2])]


def pref(key):
    return f"{PREFIX[key[0]]}:{key[1]}"


def walk(node, owner):
    for c in node.iter():
        if c.tag == q("element"):
            if c.get("ref"):
                key = s.qname(c, c.get("ref")); decl = s.elements[key][0]
                rows.add((owner, pref(key), "Child")); t = s.qname(decl, decl.get("type"))
            else:
                tns = c.getroottree().getroot().get("targetNamespace")
                rows.add((owner, f"{PREFIX[tns]}:{c.get('name')}", "Child")); t = s.qname(c, c.get("type"))
            todo.append(t)
        elif c.tag in (q("group"), q("attributeGroup")) and c.get("ref"):
            table = s.groups if c.tag == q("group") else s.agroups
            walk(table[s.qname(c, c.get("ref"))][0], owner)
        elif c.tag == q("attribute"):
            rows.add((owner, c.get("name") or c.get("ref"), "Attribute"))
            todo.append(s.qname(c, c.get("type")))
        elif c.tag in (q("extension"), q("restriction")) and c.get("base"):
            todo.append(s.qname(c, c.get("base")))


while todo:
    t = todo.pop()
    if t is None or t in seen:
        continue
    seen.add(t)
    if t in s.complex:
        walk(s.complex[t][0], pref(t))
    elif t in s.simple:
        node = s.simple[t][0]
        for e in node.iter(q("enumeration")):
            rows.add((pref(t), e.get("value"), "Token"))
        for c in node.iter():
            if c.tag == q("restriction") and c.get("base"):
                todo.append(s.qname(c, c.get("base")))
            if c.tag == q("union"):
                todo.extend(s.qname(c, m) for m in (c.get("memberTypes") or "").split())
json.dump(sorted(rows), sys.stdout, indent=0)
