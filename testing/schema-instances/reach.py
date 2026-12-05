"""Every row an instance of an element can show, in the generator's terms."""
from lxml import etree

from schemas import HOST_GROUPS, XS


def reachable(g, decl):
    """Every row an instance of `decl` can show: attributes, children, choice options and
    simple values of every complex type reachable from it, in the generator's terms."""
    rows = set()
    seen = set()
    todo = [decl]
    while todo:
        el = todo.pop()
        name, d = g.element_decl(el) if el.get("ref") or el.get("name") else (None, el)
        kind, t = g.type_of(d)
        if kind == "simple":
            rows |= g.value_targets(name, t)
            continue
        key = g.key(t)
        if key in seen:
            continue
        seen.add(key)
        rows.add(("type", key))
        for a in g.attributes(t):
            if a.get("use") == "prohibited":
                continue
            aname, adecl = g.attr_name(a)
            rows.add(("attr", key, aname))
            rows |= g.value_targets((key, aname), g.attr_value_type(t, aname, adecl))
        sc = g.simple_content(t)
        if sc is not None:
            rows |= g.value_targets((key, "#text"), sc)
            continue

        def walk(p):
            tag = p.tag[len(XS):]
            if tag == "element":
                cname, cdecl = g.element_decl(p)
                ckind, ct = g.type_of(cdecl)
                if ckind == "complex" and g.requires_any(ct):
                    return
                rows.add(("child", key, cname))
                todo.append(p)
            elif tag == "group":
                ref = g.s.resolve(p, p.get("ref"))
                if ref in HOST_GROUPS:
                    host = HOST_GROUPS[ref]
                    if host is not None:
                        hname, _ = g.element_decl(g.s.host[host])
                        rows.add(("child", key, hname))
                        todo.append(g.s.host[host])
                    return
                for q in g.s.tables["group"][ref]:
                    walk(q)
            elif tag == "any":
                if key[3] == "CT_GraphicalObjectData":
                    for qname in g.graphic_data:
                        decl = g.s.global_element(qname)
                        rows.add(("child", key, g.element_decl(decl)[0]))
                        todo.append(decl)
            elif tag in ("sequence", "all"):
                for q in p:
                    walk(q)
            elif tag == "choice":
                options = [q for q in p if q.tag in (XS + "sequence", XS + "choice", XS + "group", XS + "element")]
                for i, q in enumerate(options):
                    rows.add(("option", g.key(p), i))
                    walk(q)

        for p in g.particles(t):
            walk(p)
        for row, host_decl in g.hosts.rows(g, t):
            rows.add(row)
            todo.append(host_decl)
    return rows


def used_uris(node):
    """Every namespace an element or attribute name in the tree is in."""
    out = set()
    for n in node.iter():
        out.add(etree.QName(n).namespace or "")
        for a in n.attrib:
            out.add(etree.QName(a).namespace or "")
    return out
