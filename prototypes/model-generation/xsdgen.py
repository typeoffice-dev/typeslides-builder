"""Generates schema-bound Rust types for the closure of one complex type.

Usage: python3 xsdgen.py <ecma-376-dir> <CT_Name> <raw|semantic> <out.rs> [naming.json]

`raw` names every field after its XML name and keeps integers as integers: the
layer that is regenerated whenever the schema changes. `semantic` applies the
renames in naming.json and the unit types (Emu, Angle, Percent, FontSize): the
starting point of a model that is generated once and then edited by hand.

Every construct the generator does not translate stops it with an error, so no
row is dropped silently.
"""
import json
import re
import sys

from xsd import Schema, q

DML = "http://schemas.openxmlformats.org/drawingml/2006/main"
SHARED = "http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes"
XSD_NS = "http://www.w3.org/2001/XMLSchema"
PREFIX = {
    DML: "a",
    SHARED: "s",
    "http://schemas.openxmlformats.org/presentationml/2006/main": "p",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships": "r",
    "http://schemas.openxmlformats.org/drawingml/2006/chart": "c",
}
KEYWORDS = {"type", "ref", "in", "mod", "fn", "use", "match", "loop", "box", "impl", "move", "self", "struct", "enum", "where", "dyn", "for", "as", "if", "else", "const", "static", "crate", "super", "trait", "let", "mut", "pub", "return", "true", "false", "while", "break", "continue", "unsafe", "extern", "async", "await", "abstract", "final", "override", "macro", "typeof", "virtual", "yield", "priv", "do", "become", "try", "gen"}
INTEGER = {"int", "long", "short", "byte", "integer", "nonNegativeInteger", "positiveInteger", "unsignedInt", "unsignedShort", "unsignedByte", "negativeInteger", "nonPositiveInteger"}


class Stop(Exception):
    pass


def snake(name):
    s = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s).lower().replace("-", "_").replace(":", "_")
    return s + "_" if s in KEYWORDS else s


def camel(name):
    parts = re.split(r"[^A-Za-z0-9]+", name)
    s = "".join(p[:1].upper() + p[1:] for p in parts if p)
    return "V" + s if s[:1].isdigit() else s


class Gen:
    def __init__(self, schema, mode, naming):
        self.s, self.mode, self.naming = schema, mode, naming
        self.structs, self.enums, self.tokens, self.order = {}, {}, {}, []
        self.value_types = {}

    def prefixed(self, key):
        ns, local = key
        return f"{PREFIX[ns]}:{local}"

    # simple types ---------------------------------------------------------------------------

    def value_type(self, key):
        if key is None:
            return "String"
        ns, local = key
        if ns == XSD_NS:
            if local == "boolean":
                return "bool"
            if local in INTEGER:
                return "i64"
            if local == "unsignedLong":
                return "u64"
            if local in ("double", "float", "decimal"):
                return "f64"
            return "String"
        if key in self.value_types:
            return self.value_types[key]
        node, _ = self.s.simple[key]
        self.value_types[key] = "String"
        enums = [e.get("value") for e in node.iter(q("enumeration"))]
        restriction = node.find(q("restriction"))
        union = node.find(q("union"))
        if enums and restriction is not None:
            name = camel(local.removeprefix("ST_"))
            self.tokens[name] = (self.prefixed(key), enums)
            result = name
        elif restriction is not None:
            result = self.value_type(self.s.qname(restriction, restriction.get("base")))
        elif union is not None:
            members = [self.s.qname(union, m) for m in (union.get("memberTypes") or "").split()]
            kinds = {"i64" if k.startswith("units::") else k for k in (self.value_type(m) for m in members)}
            measured = any(m[1] in ("ST_Percentage", "ST_UniversalMeasure", "ST_PositiveFixedPercentage", "ST_PositivePercentage", "ST_FixedPercentage") for m in members)
            result = "Measure" if measured and kinds <= {"i64", "Measure", "String"} and "i64" in kinds | {"Measure"} else "String"
        else:
            result = "String"
        if self.mode == "semantic" and result in ("i64", "Measure"):
            if re.search(r"Coordinate|LineWidth|TextMargin|TextIndent|TextSpacingPoint", local):
                result = "units::Emu"
            elif "Angle" in local:
                result = "units::Angle"
            elif "Percent" in local:
                result = "units::Percent"
            elif local == "ST_TextFontSize":
                result = "units::FontSize"
        if result == "Measure":
            result = "units::Measure"
        self.value_types[key] = result
        return result

    # complex types --------------------------------------------------------------------------

    def struct_name(self, key):
        return camel(key[1].removeprefix("CT_"))

    def complex(self, key):
        name = self.struct_name(key)
        if name in self.structs:
            return name
        self.structs[name] = None
        node, tns = self.s.complex[key]
        fields, used = [], set()
        content = node
        for wrapper in (q("complexContent"), q("simpleContent")):
            w = node.find(wrapper)
            if w is not None:
                if wrapper == q("simpleContent"):
                    raise Stop(f"{key[1]}: simple content")
                ext = w.find(q("extension"))
                if ext is None:
                    raise Stop(f"{key[1]}: complex content restriction")
                base = self.s.qname(ext, ext.get("base"))
                base_node, _ = self.s.complex[base]
                self.collect(base_node, key, fields, used)
                content = ext
        self.collect(content, key, fields, used)
        fields.append(("unknown", "::ooxml_runtime::Unknown", "unknown", None))
        self.structs[name] = (self.prefixed(key), fields)
        self.order.append(name)
        return name

    def field_name(self, owner, xml, used):
        local = xml.split(":")[-1]
        renamed = self.naming.get(f"{owner[1]}@{xml}") or self.naming.get(f"{owner[1]}/{xml}") if self.mode == "semantic" else None
        base = renamed or snake(xml if xml.startswith("r:") else local)
        n, i = base, 2
        while n in used:
            n, i = f"{base}_{i}", i + 1
        used.add(n)
        return n

    def collect(self, node, owner, fields, used):
        for c in node:
            if c.tag == q("attribute"):
                self.attribute(c, owner, fields, used)
            elif c.tag == q("attributeGroup"):
                g, _ = self.s.agroups[self.s.qname(c, c.get("ref"))]
                self.collect(g, owner, fields, used)
            elif c.tag in (q("sequence"), q("choice"), q("group"), q("element")):
                self.particle(c, owner, fields, used, 1, 1)
            elif c.tag in (q("annotation"),):
                continue
            elif c.tag == q("anyAttribute"):
                continue
            else:
                raise Stop(f"{owner[1]}: unhandled {etree_local(c.tag)}")

    def attribute(self, c, owner, fields, used):
        if c.get("ref"):
            ref = c.get("ref")
            xml = ref
            ty = self.s.qname(c, ref)
            decl = self.ref_attribute(ty)
            vtype = self.value_type(self.s.qname(decl, decl.get("type"))) if decl is not None else "String"
        else:
            xml = c.get("name")
            vtype = self.value_type(self.s.qname(c, c.get("type")))
        optional = c.get("use") != "required"
        rust = f"Option<{vtype}>" if optional else vtype
        fields.append((self.field_name(owner, xml, used), rust, "attr", xml))

    def ref_attribute(self, key):
        import glob, os
        from lxml import etree
        for path in glob.glob(os.path.join(sys.argv[1], "*.xsd")):
            root = etree.parse(path).getroot()
            if root.get("targetNamespace") != key[0]:
                continue
            for a in root.findall(q("attribute")):
                if a.get("name") == key[1]:
                    return a
        return None

    def occurs(self, c, min_o, max_o):
        mn = int(c.get("minOccurs", "1"))
        mx = c.get("maxOccurs", "1")
        mx = 10**9 if mx == "unbounded" else int(mx)
        return min_o * mn, max_o * mx

    def particle(self, c, owner, fields, used, min_o, max_o):
        mn, mx = self.occurs(c, min_o, max_o)
        tag = c.tag
        if tag == q("group"):
            g, _ = self.s.groups[self.s.qname(c, c.get("ref"))]
            inner = [x for x in g if x.tag in (q("sequence"), q("choice"))]
            for x in inner:
                self.particle(x, owner, fields, used, mn, mx)
        elif tag == q("sequence"):
            items = [x for x in c if x.tag != q("annotation")]
            if mx > 1 and len([x for x in items if x.tag != q("any")]) > 1:
                raise Stop(f"{owner[1]}: repeating sequence of several particles")
            for x in items:
                self.particle(x, owner, fields, used, mn, mx)
        elif tag == q("choice"):
            self.choice(c, owner, fields, used, mn, mx)
        elif tag == q("element"):
            self.element(c, owner, fields, used, mn, mx)
        elif tag == q("any"):
            return
        else:
            raise Stop(f"{owner[1]}: unhandled particle {etree_local(tag)}")

    def element_target(self, c):
        if c.get("ref"):
            key = self.s.qname(c, c.get("ref"))
            decl, tns = self.s.elements[key]
            return f"{PREFIX[key[0]]}:{key[1]}", self.s.qname(decl, decl.get("type"))
        tns = c.getroottree().getroot().get("targetNamespace")
        if c.get("type") is None:
            raise Stop(f"anonymous type on element {c.get('name')}")
        return f"{PREFIX[tns]}:{c.get('name')}", self.s.qname(c, c.get("type"))

    def element(self, c, owner, fields, used, mn, mx):
        xml, ty = self.element_target(c)
        if ty in self.s.complex:
            inner, simple = self.complex(ty), False
        else:
            inner, simple = self.value_type(ty), True
        rust = f"Vec<{inner}>" if mx > 1 else (inner if mn >= 1 else f"Option<{inner}>")
        fields.append((self.field_name(owner, xml, used), rust, "child", (xml, simple)))

    def choice(self, c, owner, fields, used, mn, mx):
        variants = []
        for x in c:
            if x.tag == q("annotation"):
                continue
            if x.tag == q("element"):
                variants.append(x)
            elif x.tag == q("group"):
                g, _ = self.s.groups[self.s.qname(x, x.get("ref"))]
                for inner in g:
                    if inner.tag == q("choice"):
                        variants.extend(v for v in inner if v.tag == q("element"))
                        if any(v.tag not in (q("element"), q("annotation")) for v in inner):
                            raise Stop(f"{owner[1]}: nested particle in a choice group")
                    elif inner.tag == q("sequence"):
                        raise Stop(f"{owner[1]}: sequence group inside a choice")
            else:
                raise Stop(f"{owner[1]}: {etree_local(x.tag)} inside a choice")
        names = [self.element_target(v)[0] for v in variants]
        enum = camel(owner[1].removeprefix("CT_")) + "Choice" + ("" if not any(f[2] == "choice" for f in fields) else str(sum(1 for f in fields if f[2] == "choice") + 1))
        vs, vused = [], set()
        for v in variants:
            xml, ty = self.element_target(v)
            vname = camel(xml.split(":")[1])
            while vname in vused:
                vname += "2"
            vused.add(vname)
            if ty in self.s.complex:
                vs.append((vname, f"Box<{self.complex(ty)}>", xml, False))
            else:
                vs.append((vname, self.value_type(ty), xml, True))
        self.enums[enum] = vs
        self.order.append(enum)
        rust = f"Vec<{enum}>" if mx > 1 else (enum if mn >= 1 else f"Option<{enum}>")
        fields.append((self.field_name(owner, snake(enum).removesuffix("_choice") or "choice", used), rust, "choice", names))

    # output ---------------------------------------------------------------------------------

    def render(self):
        out = ["// Generated by xsdgen.py. Do not edit; regenerate.", "#![allow(clippy::all, dead_code)]", "",
               "use ooxml_derive::Ooxml;", "use ooxml_runtime::Unknown;", "#[allow(unused_imports)]", "use ooxml_runtime::value as units;", ""]
        for name in self.order:
            if name in self.structs:
                ct, fields = self.structs[name]
                out.append("#[derive(Debug, Clone, PartialEq, Ooxml)]")
                out.append(f'#[ooxml(ct = "{ct}")]')
                out.append(f"pub struct {name} {{")
                for fname, rust, kind, xml in fields:
                    if kind == "attr":
                        out.append(f'    #[ooxml(attr = "{xml}")]')
                    elif kind == "child":
                        x, simple = xml
                        out.append(f'    #[ooxml(child = "{x}"{", simple" if simple else ""})]')
                    elif kind == "choice":
                        out.append("    #[ooxml(choice)]")
                    else:
                        out.append("    #[ooxml(unknown)]")
                    out.append(f"    pub {fname}: {rust.replace('::ooxml_runtime::Unknown', 'Unknown')},")
                out.append("}")
                out.append("")
            else:
                out.append("#[derive(Debug, Clone, PartialEq, Ooxml)]")
                out.append("#[ooxml(choice)]")
                out.append(f"pub enum {name} {{")
                for vname, rust, xml, simple in self.enums[name]:
                    out.append(f'    #[ooxml(child = "{xml}"{", simple" if simple else ""})]')
                    out.append(f"    {vname}({rust}),")
                out.append("}")
                out.append("")
        for name, (st, tokens) in sorted(self.tokens.items()):
            used, arms = set(), []
            for t in tokens:
                v = camel(t) or "Empty"
                while v in used:
                    v += "2"
                used.add(v)
                arms.append(f'{v} => "{t}"')
            out.append(f'ooxml_runtime::token_enum!({name}, "{st}", {{ {", ".join(arms)} }});')
        out.append("")
        out.append("/// Every generated type's binding table.")
        out.append("pub fn bindings() -> Vec<ooxml_runtime::TypeBinding> {")
        out.append("    use ooxml_runtime::Bound;")
        out.append("    vec![" + ", ".join(f"{n}::binding()" for n in self.order if n in self.structs) + "]")
        out.append("}")
        out.append("")
        out.append("/// Every generated token enum's binding table.")
        out.append("pub fn token_bindings() -> Vec<ooxml_runtime::TokenBinding> {")
        out.append("    vec![" + ", ".join(f"{n}::BINDING" for n in sorted(self.tokens)) + "]")
        out.append("}")
        return "\n".join(out) + "\n"


def etree_local(tag):
    return tag.split("}")[-1]


def main():
    directory, ct, mode, out = sys.argv[1:5]
    naming = json.load(open(sys.argv[5])) if len(sys.argv) > 5 else {}
    g = Gen(Schema(directory), mode, naming)
    try:
        g.complex((DML, ct))
    except Stop as e:
        sys.exit(f"xsdgen: {e}")
    text = g.render()
    for name in [n for n in g.order if n in g.structs]:
        pass
    open(out, "w").write(text)
    print(f"{len(g.structs)} structs · {len(g.enums)} choice enums · {len(g.tokens)} token enums · {text.count(chr(10))} lines")


if __name__ == "__main__":
    main()
