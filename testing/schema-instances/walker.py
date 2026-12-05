"""Generates instances of a schema element by walking its declarations."""
import os
import re
import sys

from schemas import HOST_GROUPS, XS
from values import BUILTIN, PATTERN_SAMPLES, XSD_NS, canonical, INTEGER_TYPES

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

# Below this depth an element takes only what its type requires, so recursive types end.
DEPTH = 14
# The global elements `a:graphicData` holds through its `xsd:any`: what a graphic
# frame shows. Each is generated there, so its types are read in place.
GRAPHIC_DATA = ["a:tbl", "pic:pic", "c:chart", "dgm:relIds", "lc:lockedCanvas", "p:oleObj",
                "dgm:colorsDefHdr", "dgm:colorsDefHdrLst", "dgm:layoutDefHdr", "dgm:layoutDefHdrLst",
                "dgm:styleDefHdr", "dgm:styleDefHdrLst"]

# The registry's tables of attributes that name a shape by its number: the shared rows
# (TypeCORE's typecore-registry) and the presentation's own (typeslides-registry), which
# `Registry::shape_references` reads together.
REFERENCE_TABLES = [
    (typecore_checkout.path("crates", "typecore-registry", "src", "write", "names.rs"), "SHAPE_REFERENCES"),
    (os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "typeslides-registry",
                  "src", "references.rs"), "PRESENTATION_SHAPE_REFERENCES"),
]


def shape_references(tables=None):
    """(complex type, attribute) of every shape reference, read from each table's constant."""
    out = set()
    for path, name in tables or REFERENCE_TABLES:
        with open(path, encoding="utf-8") as f:
            m = re.search(rf"pub const {name}: &\[\(&str, &str\)\] =\s*&\[(.*?)\];", f.read(), re.S)
        if m is None:
            sys.exit(f"{path} declares no {name}")
        rows = set(re.findall(r'\("([^"]+)",\s*"([^"]+)"\)', m.group(1)))
        if not rows:
            sys.exit(f"{path}: {name} holds no row")
        out |= rows
    return out


class Generator:
    def __init__(self, s, hosts):
        self.s = s
        self.hosts = hosts
        self.graphic_data = GRAPHIC_DATA + [h.split("/")[1] for h in hosts.graphic_data]
        # (element name, type) of every element being written, outermost first.
        self.path = []
        # Set while an `mc:Fallback` is written: every element takes only what it requires.
        self.minimal = False
        self.counters = {}
        self.covered = set()
        self.ids = 0
        self.expanded = set()
        # (element, attribute or None for text, value) the expected copy writes instead.
        self.expect = []
        # (element, holder element name) of each element placed from its holder's local
        # declaration, which the instance validates in that holder.
        self.held = []
        self.references = shape_references()

    @staticmethod
    def key(node):
        """A stable name for a schema node: lxml proxies do not keep their id()."""
        return (node.getroottree().docinfo.URL, node.sourceline, node.tag, node.get("name"))

    def requires_any(self, ct):
        """Whether a complex type's content needs an xsd:any, which carries no schema row."""
        def walk(p):
            if self.min_occurs(p) == 0:
                return False
            if p.tag == XS + "any":
                return True
            if p.tag in (XS + "sequence", XS + "all"):
                return any(walk(q) for q in p)
            return False
        return any(walk(p) for holder in self.content_holders(ct) for p in holder)

    def pick(self, key, options):
        n = self.counters.get(key, 0)
        self.counters[key] = n + 1
        return options[n % len(options)]

    # simple values ---------------------------------------------------------------

    def values(self, st):
        """Every value a simple type should be tried with, for (uri, local) or an inline node."""
        if isinstance(st, tuple):
            uri, local = st
            if uri == XSD_NS:
                return BUILTIN.get(local, ["x"])
            node = self.s.tables["simpleType"].get(st)
            if node is None:
                return ["x"]
        else:
            node = st
        restriction = node.find(XS + "restriction")
        if restriction is not None:
            enums = [e.get("value") for e in restriction.findall(XS + "enumeration")]
            if enums:
                return enums
            base = restriction.get("base")
            if base:
                base_values = self.values(self.s.resolve(restriction, base))
            else:
                base_values = self.values(restriction.find(XS + "simpleType"))
            patterns = [p.get("value") for p in restriction.findall(XS + "pattern")]
            if patterns:
                fit = [v for v in base_values + PATTERN_SAMPLES if all(re.fullmatch(p, v) for p in patterns)]
                return fit[:1] or ["x"]
            facet = {f.tag[len(XS):]: f.get("value") for f in restriction if f.tag.startswith(XS)}
            if "length" in facet:
                n = int(facet["length"])
                if base and base.endswith("hexBinary"):
                    return ["00" * n]
                return ["x" * n]
            if "minInclusive" in facet:
                return [facet["minInclusive"]]
            if "maxInclusive" in facet:
                return [facet["maxInclusive"]]
            if "minExclusive" in facet:
                return [str(int(float(facet["minExclusive"])) + 1)]
            if "maxExclusive" in facet:
                return [str(int(float(facet["maxExclusive"])) - 1)]
            if "minLength" in facet and base_values and len(base_values[0]) < int(facet["minLength"]):
                return ["x" * int(facet["minLength"])]
            return base_values
        union = node.find(XS + "union")
        if union is not None:
            out = []
            for m in (union.get("memberTypes") or "").split():
                out += self.values(self.s.resolve(union, m))
            for inline in union.findall(XS + "simpleType"):
                out += self.values(inline)
            return out or ["x"]
        lst = node.find(XS + "list")
        if lst is not None:
            item = lst.get("itemType")
            return self.values(self.s.resolve(lst, item)) if item else self.values(lst.find(XS + "simpleType"))
        return ["x"]

    def named_types(self, st):
        """The named simple types a value of `st` is drawn from: `st` itself, or the members
        of its union."""
        node = self.s.tables["simpleType"].get(st) if isinstance(st, tuple) else st
        if node is None:
            return []
        union = node.find(XS + "union")
        if union is None:
            return [st] if isinstance(st, tuple) else []
        out = []
        for m in (union.get("memberTypes") or "").split():
            out += self.named_types(self.s.resolve(union, m))
        for inline in union.findall(XS + "simpleType"):
            out += self.named_types(inline)
        return out

    def value(self, key, st):
        vals = self.values(st)
        v = self.pick(("value", key), vals)
        self.covered.add(("value", key, v))
        for named in self.named_types(st):
            self.covered.add(("token", named, v))
        if isinstance(st, tuple) and st[1] == "ID":
            self.ids += 1
            return f"id{self.ids}"
        return v

    @staticmethod
    def type_name(st):
        """The local name of a simple type, or of an inline type's base."""
        if isinstance(st, tuple):
            return st[1]
        restriction = st.find(XS + "restriction")
        return (restriction.get("base") or "").rpartition(":")[2] if restriction is not None else ""

    def kinds(self, st, seen=None):
        """The lexical forms a simple type's members take: `boolean`, `percent` (a pattern
        ending in `%`) and `measure` (a universal measure pattern)."""
        seen = seen or set()
        if isinstance(st, tuple):
            if st[0] == XSD_NS:
                if st[1] == "boolean":
                    return {"boolean"}
                if st[1] in INTEGER_TYPES:
                    return {"other", "integer"}
                return {"other"}
            if st in seen:
                return set()
            seen.add(st)
            node = self.s.tables["simpleType"].get(st)
            if node is None:
                return set()
        else:
            node = st
        out = set()
        restriction = node.find(XS + "restriction")
        if restriction is not None:
            if restriction.find(XS + "enumeration") is not None:
                out.add("other")
            for pattern in restriction.findall(XS + "pattern"):
                value = pattern.get("value")
                if value.endswith("%") or value.endswith("%)"):
                    out.add("percent")
                if "(mm|cm|in|pt|pc|pi)" in value:
                    out.add("measure")
            if restriction.get("base"):
                out |= self.kinds(self.s.resolve(restriction, restriction.get("base")), seen)
        union = node.find(XS + "union")
        if union is not None:
            for m in (union.get("memberTypes") or "").split():
                out |= self.kinds(self.s.resolve(union, m), seen)
            for inline in union.findall(XS + "simpleType"):
                out |= self.kinds(inline, seen)
        return out

    def put(self, node, attr, key, st):
        """Writes a value of type `st` and records its canonical form."""
        v = self.value(key, st)
        if attr is None:
            node.text = v
        else:
            node.set(attr, v)
        if self.synthetic(st):
            # The model gives an extension value no unit: only a boolean changes form.
            c = canonical("boolean", {"boolean"}, v) if self.kinds(st) == {"boolean"} else v
        else:
            c = canonical(self.type_name(st), self.kinds(st), v)
        if c != v:
            self.expect.append((node, attr, c))

    def synthetic(self, st):
        if isinstance(st, tuple):
            node = self.s.tables["simpleType"].get(st)
            return node is not None and self.s.is_synthetic(node)
        return self.s.is_synthetic(st)

    def value_targets(self, key, st):
        return {("value", key, v) for v in self.values(st)}

    # complex content -------------------------------------------------------------

    def type_of(self, el):
        """(kind, node) of an element declaration's type: ("complex", ct), ("simple", st) or None."""
        t = el.get("type")
        if t:
            ref = self.s.resolve(el, t)
            if ref in self.s.tables["complexType"]:
                return ("complex", self.s.tables["complexType"][ref])
            return ("simple", ref)
        inline = el.find(XS + "complexType")
        if inline is not None:
            return ("complex", inline)
        inline = el.find(XS + "simpleType")
        if inline is not None:
            return ("simple", inline)
        return ("simple", (XSD_NS, "string"))

    def attributes(self, ct):
        """Every attribute declaration of a complex type, its base types included."""
        out = []
        for holder in self.content_holders(ct):
            out += self.attrs_in(holder)
        return out

    def attrs_in(self, holder):
        out = []
        for a in holder:
            if a.tag == XS + "attribute":
                out.append(a)
            elif a.tag == XS + "attributeGroup":
                g = self.s.tables["attributeGroup"].get(self.s.resolve(a, a.get("ref")))
                if g is not None:
                    out += self.attrs_in(g)
        return out

    def content_holders(self, ct):
        """The nodes holding a complex type's particle and attributes, base first."""
        for wrap in ("complexContent", "simpleContent"):
            c = ct.find(XS + wrap)
            if c is not None:
                d = c.find(XS + "extension")
                if d is None:
                    d = c.find(XS + "restriction")
                base = self.s.resolve(d, d.get("base"))
                holders = []
                if d.tag == XS + "extension" and base in self.s.tables["complexType"]:
                    holders += self.content_holders(self.s.tables["complexType"][base])
                return holders + [d]
        return [ct]

    def simple_content(self, ct):
        c = ct.find(XS + "simpleContent")
        if c is None:
            return None
        d = c.find(XS + "extension")
        if d is None:
            d = c.find(XS + "restriction")
        base = self.s.resolve(d, d.get("base"))
        if base in self.s.tables["complexType"]:
            return self.simple_content(self.s.tables["complexType"][base])
        return base

    def particles(self, ct):
        out = []
        for holder in self.content_holders(ct):
            for p in holder:
                if p.tag in (XS + "sequence", XS + "choice", XS + "group", XS + "all", XS + "element", XS + "any"):
                    out.append(p)
        return out

    def attr_name(self, a):
        if a.get("ref"):
            uri, local = self.s.resolve(a, a.get("ref"))
            decl = self.s.tables["attribute"].get((uri, local))
            return ("{%s}%s" % (uri, local) if uri else local), decl
        tns = self.s.tns(a)
        qualified = a.get("form") == "qualified" or (a.get("form") is None and self.s.attr_qualified.get(tns))
        return ("{%s}%s" % (tns, a.get("name")) if qualified else a.get("name")), a

    def attr_value_type(self, t, aname, decl):
        """The simple type an attribute of the complex type `t` takes its value from. A shape
        reference whose type takes text (`a:ST_ShapeID` is a token) takes a shape number: the
        model reads a reference that is not a number as a shape's key, and keeps a number no
        shape states as written."""
        st = self.attr_type(decl)
        if (self.s.ct_name(t), aname) in self.references and not all(v.isdigit() for v in self.values(st)):
            return (XSD_NS, "unsignedInt")
        return st

    def attr_type(self, decl):
        if decl is None:
            return (XSD_NS, "string")
        if decl.get("type"):
            return self.s.resolve(decl, decl.get("type"))
        inline = decl.find(XS + "simpleType")
        return inline if inline is not None else (XSD_NS, "string")

    def element_decl(self, el):
        """(qualified name, declaration) of a particle element."""
        if el.get("ref"):
            ref = self.s.resolve(el, el.get("ref"))
            return "{%s}%s" % ref, self.s.tables["element"][ref]
        return "{%s}%s" % (self.s.tns(el), el.get("name")), el

    @staticmethod
    def min_occurs(p):
        return int(p.get("minOccurs", "1"))

    # generation ------------------------------------------------------------------

    def element(self, el, depth, stack):
        name, decl = self.element_decl(el)
        node = self.s.make(name)
        kind, t = self.type_of(decl)
        if kind == "simple":
            self.put(node, None, name, t)
            return node
        key = self.key(t)
        self.covered.add(("type", key))
        for a in self.attributes(t):
            if a.get("use") == "prohibited":
                continue
            aname, adecl = self.attr_name(a)
            self.covered.add(("attr", key, aname))
            self.put(node, aname, (key, aname), self.attr_value_type(t, aname, adecl))
        sc = self.simple_content(t)
        if sc is not None:
            self.put(node, None, (key, "#text"), sc)
            return node
        # A type is written in full once per instance; later occurrences take only what
        # the type requires, so an instance grows with the schema, not with its nesting.
        shallow = self.minimal or depth >= DEPTH or key in self.expanded
        self.expanded.add(key)
        self.path.append((name, t))
        for p in self.particles(t):
            for child in self.particle(p, depth, stack + [key], shallow, required=True):
                node.append(child)
        if not shallow:
            for item, anchor in self.hosts.direct(self, t):
                if anchor == ("append",):
                    self.covered.add(("host", self.s.ct_name(t), item, None))
                    node.append(self.hosts.wrap(self, item, stack + [key]))
            for item in self.hosts.retyped(self, name, t):
                self.covered.add(("host", self.s.ct_name(t), item, None))
                node.append(self.hosts.wrap(self, item, stack + [key]))
        self.path.pop()
        return node

    def particle(self, p, depth, stack, shallow, required, repeat=False):
        if shallow and (self.min_occurs(p) == 0 or not required):
            return []
        out = []
        for _ in range(max(1, self.min_occurs(p))):
            out += self.occurrence(p, depth, stack, shallow, required, repeat)
        return out

    @staticmethod
    def repeats(p):
        """Whether a particle repeats without bound, so a choice in it may take every option."""
        return p.get("maxOccurs") == "unbounded"

    def occurrence(self, p, depth, stack, shallow, required, repeat):
        tag = p.tag[len(XS):]
        if tag == "element":
            name, decl = self.element_decl(p)
            kind, t = self.type_of(decl)
            if kind == "complex" and self.requires_any(t):
                if self.min_occurs(p) > 0:
                    sys.exit(f"{name} requires an xsd:any")
                return []
            host_name, t = self.path[-1]
            if not shallow:
                alternatives = [i for i, a in self.hosts.direct(self, t) if a == ("element", name)]
                pick = self.pick(("alternative", stack[-1], name), [None] + alternatives) if alternatives else None
                if pick is not None:
                    # The extension element stands where its ECMA-376 sibling would.
                    self.covered.add(("host", self.s.ct_name(t), pick, None))
                    fallback = (lambda: self.particle(p, depth, stack, True, True)) if self.min_occurs(p) else None
                    return [self.hosts.wrap(self, pick, stack, fallback)]
            self.covered.add(("child", stack[-1], name))
            child = self.element(p, depth + 1, stack)
            if not shallow:
                list_type = self.type_of(self.element_decl(p)[1])[1]
                self.hosts.fill_list(self, t, name, list_type, child, host_name, stack)
            return [child]
        if tag == "group":
            ref = self.s.resolve(p, p.get("ref"))
            if ref in HOST_GROUPS:
                host = HOST_GROUPS[ref]
                if host is None or shallow:
                    return []
                decl = self.s.host[host]
                name, _ = self.element_decl(decl)
                self.covered.add(("child", stack[-1], name))
                return [self.element(decl, depth + 1, stack)]
            g = self.s.tables["group"][ref]
            out = []
            for q in g:
                if q.tag in (XS + "sequence", XS + "choice", XS + "all"):
                    out += self.particle(q, depth, stack, shallow, required and self.min_occurs(p) > 0,
                                         repeat or self.repeats(p))
            return out
        if tag in ("sequence", "all"):
            out = []
            for q in p:
                if q.tag in (XS + "sequence", XS + "choice", XS + "group", XS + "element", XS + "all", XS + "any"):
                    out += self.particle(q, depth, stack, shallow, required and self.min_occurs(p) > 0)
            return out
        if tag == "any":
            if shallow or stack[-1][3] != "CT_GraphicalObjectData":
                return []
            out = []
            for qname in self.graphic_data:
                decl = self.s.global_element(qname)
                name, _ = self.element_decl(decl)
                self.covered.add(("child", stack[-1], name))
                out.append(self.element(decl, depth + 1, stack))
            return out
        if tag == "choice":
            options = [q for q in p if q.tag in (XS + "sequence", XS + "choice", XS + "group", XS + "element")]
            if not options:
                return []
            if shallow:
                # The option with the least content, so a deep instance ends.
                q = min(options, key=lambda o: (self.min_occurs(o) > 0, o.tag != XS + "element"))
                return self.particle(q, depth, stack, shallow, True)
            t = self.path[-1][1]
            extras = [i for i, a in self.hosts.direct(self, t) if a == ("choice", self.key(p))]
            if repeat or self.repeats(p):
                # A repeatable choice takes every option once.
                out = []
                for i, q in enumerate(options):
                    self.covered.add(("option", self.key(p), i))
                    out += self.particle(q, depth, stack, shallow, True)
                for item in extras:
                    self.covered.add(("host", self.s.ct_name(t), item, None))
                    out.append(self.hosts.wrap(self, item, stack))
                return out
            q = self.pick(("choice", stack[-1], self.key(p)), options + extras)
            if q in extras:
                self.covered.add(("host", self.s.ct_name(t), q, None))
                least = min(options, key=lambda o: (self.min_occurs(o) > 0, o.tag != XS + "element"))
                fallback = (lambda: self.particle(least, depth, stack, True, True)) if required and self.min_occurs(p) else None
                return [self.hosts.wrap(self, q, stack, fallback)]
            self.covered.add(("option", self.key(p), options.index(q)))
            return self.particle(q, depth, stack, shallow, True)
        return []
