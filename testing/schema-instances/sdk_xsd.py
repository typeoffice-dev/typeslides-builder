"""Writes an XSD per extension namespace from the Open XML SDK schema descriptions, so the
generator walks an extension element with the same code that walks the ECMA-376 XSDs.

Each complex type of an extension namespace becomes an `xsd:complexType` of the same name,
its particle and attributes translated as TypeCORE's `tools/model-gen/gen.py` reads them: no `Occurs`
is exactly once, `{}` is any number, a missing `Min` is 0; `RequiredValidator` is
`use="required"`; number and string validators are facets; `EnumValue<Class>` is the
enumeration the SDK lists under that class name, the attribute's own namespace first, and
an ECMA-376 enumeration is the XSD's simple type. An `Any` in a description becomes nothing:
an instance never puts foreign content there.

An element of another extension namespace is declared in a group of that namespace's
schema, so it takes that namespace; a run of ECMA-376 elements is the XSD group with the
same elements. A list of `ext` elements in an ECMA-376 namespace is that namespace's own
extension list type, so the extension hosts fill it as they fill the ECMA-376 lists.
"""
import os
import re
import sys

from lxml import etree

from schemas import XS

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

sys.path.insert(0, typecore_checkout.model_gen())
from gen import Sdk, leaves_of  # noqa: E402
from facets import SDK_ONLY_TYPES  # noqa: E402

XSD = "http://www.w3.org/2001/XMLSchema"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
VALUE_TYPES = {"BooleanValue": "boolean", "OnOffValue": "boolean", "TrueFalseValue": "boolean",
               "TrueFalseBlankValue": "boolean", "Int16Value": "short", "Int32Value": "int", "Int64Value": "long",
               "IntegerValue": "integer", "UInt16Value": "unsignedShort", "UInt32Value": "unsignedInt",
               "UInt64Value": "unsignedLong", "ByteValue": "unsignedByte", "SByteValue": "byte",
               "DoubleValue": "double", "SingleValue": "float", "DecimalValue": "decimal",
               "DateTimeValue": "dateTime", "HexBinaryValue": "hexBinary", "Base64BinaryValue": "base64Binary",
               "StringValue": "string"}
NUMBER_FACETS = {"MinInclusive": "minInclusive", "MaxInclusive": "maxInclusive", "MinExclusive": "minExclusive",
                 "MaxExclusive": "maxExclusive"}
INTEGER_BASES = {"short", "int", "long", "integer", "unsignedShort", "unsignedInt", "unsignedLong", "unsignedByte",
                 "byte"}
UNBOUNDED = None


def occurs(p):
    occ = p.get("Occurs")
    if not occ:
        return 1, 1
    return occ[0].get("Min", 0), occ[0].get("Max", UNBOUNDED)


def split(item):
    ct, _, elem = item.partition("/")
    return ct, elem


class Synthesis:
    def __init__(self, sdk_dir, s):
        self.sdk = Sdk(sdk_dir)
        self.s = s
        # A namespace with an ECMA-376 XSD among the schemas; every other modelled one
        # (the DrawingML compatibility namespace has none there) is synthesized.
        with_xsd = {tns for tns, _ in s.files}
        self.ecma = {p for p, u in self.sdk.prefix_uri.items() if p in self.sdk.modelled and u in with_xsd}
        self.extension = self.sdk.modelled - self.ecma
        self.docs = {}
        self.imports = {}
        self.emitted = set()
        self.groups = set()
        self.simple_types = set()
        self.globals = {}
        # The holder element of each item whose name several placed types share (`declare`).
        self.holders = {}
        # What the SDK describes and no schema can say, reported by the run.
        self.unresolved = []
        self.ecma_groups = self.index_ecma_groups()
        self.ecma_ext_lists = self.index_ext_lists()

    # ECMA-376 lookups ------------------------------------------------------------

    def xsd_has(self, kind, qname):
        prefix, local = qname.split(":")
        return (self.s.uri_of.get(prefix), local) in self.s.tables[kind]

    def leaf_names(self, node, seen=()):
        out = set()
        for c in node:
            if c.tag == XS + "element":
                if c.get("ref"):
                    out.add(self.s.qname("{%s}%s" % self.s.resolve(c, c.get("ref"))))
                else:
                    out.add(self.s.qname("{%s}%s" % (self.s.tns(c), c.get("name"))))
            elif c.tag == XS + "group" and c.get("ref"):
                ref = self.s.resolve(c, c.get("ref"))
                g = self.s.tables["group"].get(ref)
                if g is not None and ref not in seen:
                    out |= self.leaf_names(g, seen + (ref,))
            elif c.tag in (XS + "sequence", XS + "choice", XS + "all"):
                out |= self.leaf_names(c, seen)
        return out

    def index_ecma_groups(self):
        out = {}
        for (uri, name), g in sorted(self.s.tables["group"].items(), key=lambda kv: (kv[0][0] or "", kv[0][1])):
            prefix = self.s.prefix_of.get(uri)
            if prefix in self.ecma:
                out.setdefault(frozenset(self.leaf_names(g)), f"{prefix}:{name}")
        return out

    def index_ext_lists(self):
        """Per ECMA-376 namespace, the complex type holding only that namespace's `ext`."""
        out = {}
        for (uri, name), ct in sorted(self.s.tables["complexType"].items(), key=lambda kv: (kv[0][0] or "", kv[0][1])):
            prefix = self.s.prefix_of.get(uri)
            if prefix in self.ecma and self.leaf_names(ct) == {f"{prefix}:ext"}:
                out.setdefault(prefix, f"{prefix}:{name}")
        return out

    # documents -------------------------------------------------------------------

    def doc(self, prefix):
        if prefix not in self.docs:
            nsmap = {p: u for p, u in self.sdk.prefix_uri.items() if p in self.sdk.modelled}
            nsmap.update({"xsd": XSD, "r": R})
            self.docs[prefix] = etree.Element(XS + "schema", nsmap=nsmap, targetNamespace=self.sdk.prefix_uri[prefix],
                                              elementFormDefault="qualified")
            self.imports[prefix] = set()
        return self.docs[prefix]

    def use(self, doc_prefix, qname):
        self.doc(doc_prefix)
        prefix = qname.split(":")[0]
        if prefix not in ("xsd", doc_prefix):
            self.imports[doc_prefix].add(prefix)
        return qname

    def is_ext_list(self, ct):
        """Whether an SDK type is a list of ECMA-376 `ext` elements."""
        d = self.sdk.definition(ct)
        elems = {split(l["Name"])[1] for l in leaves_of(d.get("Particle") if d else None)}
        return len(elems) == 1 and next(iter(elems)).split(":")[1] == "ext" \
            and next(iter(elems)).split(":")[0] in self.ecma

    def ext_list(self, ct):
        """The ECMA-376 extension list type an SDK list of ECMA-376 `ext` elements stands for."""
        d = self.sdk.definition(ct)
        leaves = leaves_of(d.get("Particle")) if d else []
        elems = {split(l["Name"])[1] for l in leaves}
        if len(elems) == 1:
            prefix, local = next(iter(elems)).split(":")
            if local == "ext" and prefix in self.ecma:
                return self.ecma_ext_lists.get(prefix)
        return None

    # simple types ----------------------------------------------------------------

    def restriction(self, base, validators):
        facets = []
        for v in validators:
            name = v.get("Name")
            for arg in v.get("Arguments", []):
                key, value = arg.get("Name"), arg.get("Value")
                if name == "NumberValidator" and key in NUMBER_FACETS and base not in ("string", "token"):
                    if base in INTEGER_BASES:
                        value = str(int(float(value)))
                    facets.append((NUMBER_FACETS[key], value))
                elif name == "StringValidator" and key == "Pattern":
                    facets.append(("pattern", value))
                elif name == "StringValidator" and key == "Length":
                    facets.append(("length", value))
                elif name == "StringValidator" and key == "MaxLength":
                    facets.append(("maxLength", value))
                elif name == "StringValidator" and key == "IsToken" and value == "True" and base == "string":
                    base = "token"
                elif name == "StringValidator" and key == "IsUri" and value == "True" and base == "string":
                    base = "anyURI"
        if not facets:
            return f"xsd:{base}", None
        st = etree.Element(XS + "simpleType")
        r = etree.SubElement(st, XS + "restriction", base=f"xsd:{base}")
        for tag, value in facets:
            etree.SubElement(r, XS + tag, value=value)
        return None, st

    def enum(self, doc_prefix, cls, owner_prefix):
        candidates = self.sdk.enums.get(cls, [])
        if not candidates:
            self.unresolved.append(f"no enumeration {cls}")
            return "xsd:string"
        e = next((c for c in candidates if c["Type"].split(":")[0] == owner_prefix), candidates[0])
        st = e["Type"]
        prefix = st.split(":")[0]
        if prefix in self.ecma and self.xsd_has("simpleType", st):
            return self.use(doc_prefix, st)
        if prefix not in self.extension:
            self.unresolved.append(f"enumeration {st} in a namespace with no schema")
            return "xsd:string"
        if st not in self.simple_types:
            self.simple_types.add(st)
            node = etree.SubElement(self.doc(prefix), XS + "simpleType", name=st.split(":")[1])
            r = etree.SubElement(node, XS + "restriction", base="xsd:string")
            for f in e.get("Facets", []):
                etree.SubElement(r, XS + "enumeration", value=f["Value"])
        return self.use(doc_prefix, st)

    def union(self, doc_prefix, validators):
        """The union the validators of one `UnionId` describe: an enumeration by its type,
        a number by its XSD type, a string, each with the facets its validator states."""
        named, inline = [], []
        for v in validators:
            t = v.get("Type", "")
            if v.get("Name") == "EnumValidator" and t:
                e = next((c for cs in self.sdk.enums.values() for c in cs if c["Type"] == t), None)
                named.append(self.enum(doc_prefix, e["Name"], t.split(":")[0]) if e else self.use(doc_prefix, t))
                continue
            if v.get("Name") == "NumberValidator" and t.startswith("xsd:"):
                qname, node = self.restriction(t[4:], [v])
            elif v.get("Name") == "StringValidator":
                # A member keeps its facets: a string member with a pattern (`dsp:CT_Shape@modelId`
                # is an int or a GUID) takes only what the pattern matches.
                qname, node = self.restriction("string", [v])
            else:
                continue
            if qname is not None:
                named.append(qname)
            else:
                inline.append(node)
        st = etree.Element(XS + "simpleType")
        u = etree.SubElement(st, XS + "union")
        if named:
            u.set("memberTypes", " ".join(dict.fromkeys(named)))
        u.extend(inline)
        return None, st

    def value_type(self, doc_prefix, sdk_type, validators, owner_prefix):
        """(type qname, inline simpleType node): one of the two is None."""
        if any("UnionId" in v for v in validators):
            return self.union(doc_prefix, [v for v in validators if "UnionId" in v])
        base, _, inner = sdk_type.partition("<")
        inner = inner[:-1]
        if base == "EnumValue":
            return self.enum(doc_prefix, inner.split(".")[-1], owner_prefix), None
        if base == "ListValue":
            # `ListValue<EnumValue<...Enum>>` keeps its generic item type whole.
            item_type = inner if "<" in inner else inner.split(".")[-1]
            # A number validator bounds each item (`p14:CT_SectionOld@slideIdLst`: 256 up).
            plain = [v for v in validators if v.get("Name") == "NumberValidator" and "UnionId" not in v]
            item, node = self.value_type(doc_prefix, item_type, plain, owner_prefix)
            st = etree.Element(XS + "simpleType")
            lst = etree.SubElement(st, XS + "list")
            if item is not None:
                lst.set("itemType", item)
            else:
                lst.append(node)
            return None, st
        if base not in VALUE_TYPES:
            self.unresolved.append(f"value type {sdk_type}")
        return self.restriction(VALUE_TYPES.get(base, "string"), validators)

    def leaf_text(self, validators):
        """The simple type of an element's text, from the type-level validators. A type the
        SDK names and defines nowhere (`cx:ST_AxisId`) takes the base `SDK_ONLY_TYPES` of
        TypeCORE's tools/model-gen/facets.py gives it; a new such type is reported."""
        for v in validators:
            t = v.get("Type", "")
            if t.startswith("xsd:"):
                return self.restriction(t[4:], [v])
            if v.get("Name") == "NumberValidator" and t and not v.get("Arguments"):
                if t in SDK_ONLY_TYPES:
                    return self.restriction(SDK_ONLY_TYPES[t][4:], [v])
                if not (t.split(":")[0] in self.ecma and self.xsd_has("simpleType", t)):
                    self.unresolved.append(f"text of type {t}, which no schema defines: add its base to "
                                           f"SDK_ONLY_TYPES in TypeCORE's tools/model-gen/facets.py")
        return "xsd:string", None

    @staticmethod
    def typed(node, qname, inline):
        if qname is not None:
            node.set("type", qname)
        else:
            node.append(inline)
        return node

    # complex types ---------------------------------------------------------------

    def simple_only(self, ct):
        d = self.sdk.definition(ct)
        return d is not None and d.get("IsLeafText") and not d.get("Attributes") and not d.get("Particle")

    def element_type(self, doc_prefix, item, node):
        """Types an element declaration `node` as the SDK types `item`; False when it cannot."""
        ct, _ = split(item)
        prefix = ct.split(":")[0]
        if prefix == "xsd":
            entry = next((e for e in self.sdk.entries.get(ct, []) if e["Name"] == item), {})
            qname, inline = self.restriction(ct[4:], entry.get("Validators", []))
            self.typed(node, qname, inline)
            return True
        if prefix in self.ecma:
            if self.xsd_has("complexType", ct) or self.xsd_has("simpleType", ct):
                node.set("type", self.use(doc_prefix, ct))
                return True
            self.unresolved.append(f"{ct} is in no ECMA-376 XSD")
            return False
        if prefix not in self.extension:
            self.unresolved.append(f"{item}: namespace {prefix} is not modelled")
            return False
        ext_list = self.ext_list(ct)
        if ext_list is not None:
            node.set("type", self.use(doc_prefix, ext_list))
            return True
        if self.simple_only(ct):
            qname, inline = self.leaf_text(self.sdk.definition(ct).get("Validators", []))
            self.typed(node, qname, inline)
            return True
        if self.sdk.definition(ct) is None:
            self.unresolved.append(f"{ct} has no description")
            return False
        self.complex(ct)
        node.set("type", self.use(doc_prefix, ct))
        return True

    def bounds(self, node, p):
        lo, hi = occurs(p)
        if lo != 1:
            node.set("minOccurs", str(lo))
        if hi != 1:
            node.set("maxOccurs", "unbounded" if hi is UNBOUNDED else str(hi))
        return node

    def particle(self, doc_prefix, p):
        """The XSD particles an SDK particle translates to (none for an `Any`)."""
        kind = p.get("Kind")
        if kind == "Any":
            return []
        if kind is None:
            return self.leaf(doc_prefix, p)
        names = frozenset(split(l["Name"])[1] for l in leaves_of(p))
        prefixes = {n.split(":")[0] for n in names}
        if len(prefixes) == 1 and next(iter(prefixes)) in self.ecma and names in self.ecma_groups:
            return [self.bounds(etree.Element(XS + "group", ref=self.use(doc_prefix, self.ecma_groups[names])), p)]
        tag = XS + ("choice" if kind == "Choice" else "sequence")
        node = self.bounds(etree.Element(tag), p)
        for q in p.get("Items", []):
            node.extend(self.particle(doc_prefix, q))
        return [node] if len(node) else []

    def leaf(self, doc_prefix, p):
        item = p["Name"]
        _, elem = split(item)
        prefix, local = elem.split(":")
        if prefix == doc_prefix:
            node = etree.Element(XS + "element", name=local)
            return [self.bounds(node, p)] if self.element_type(doc_prefix, item, node) else []
        if prefix in self.ecma:
            if self.xsd_has("element", elem):
                return [self.bounds(etree.Element(XS + "element", ref=self.use(doc_prefix, elem)), p)]
            self.unresolved.append(f"{item}: an ECMA-376 element no XSD group or global element declares")
            return []
        if prefix not in self.extension:
            return []
        group = self.group(item)
        if group is None:
            return []
        return [self.bounds(etree.Element(XS + "group", ref=self.use(doc_prefix, group)), p)]

    def group(self, item):
        """A group of the element's own namespace declaring it, for a parent in another namespace."""
        ct, elem = split(item)
        prefix, local = elem.split(":")
        name = "G_" + re.sub(r"[^A-Za-z0-9_]", "_", ct) + "_" + local
        if name not in self.groups:
            node = etree.Element(XS + "element", name=local)
            if not self.element_type(prefix, item, node):
                return None
            self.groups.add(name)
            g = etree.SubElement(self.doc(prefix), XS + "group", name=name)
            etree.SubElement(g, XS + "sequence").append(node)
        return f"{prefix}:{name}"

    def attribute(self, doc_prefix, ct, a):
        qn = a["QName"]
        prefix, _, local = qn.rpartition(":")
        required = any(v.get("Name") == "RequiredValidator" for v in a.get("Validators", []))
        if prefix and prefix != doc_prefix:
            node = etree.Element(XS + "attribute", ref=self.use(doc_prefix, qn))
            if not self.xsd_has("attribute", qn):
                self.unresolved.append(f"{ct}@{qn}: no global attribute declares it")
                return None
        else:
            node = etree.Element(XS + "attribute", name=local)
            if prefix:
                node.set("form", "qualified")
            validators = [v for v in a.get("Validators", [])
                          if v.get("Name") in ("NumberValidator", "StringValidator", "EnumValidator")]
            qname, inline = self.value_type(doc_prefix, a.get("Type", "StringValue"), validators, ct.split(":")[0])
            self.typed(node, qname, inline)
        if required:
            node.set("use", "required")
        return node

    def complex(self, ct):
        if ct in self.emitted:
            return
        self.emitted.add(ct)
        prefix = ct.split(":")[0]
        d = self.sdk.definition(ct)
        node = etree.SubElement(self.doc(prefix), XS + "complexType", name=ct.split(":", 1)[1])
        attrs = [x for x in (self.attribute(prefix, ct, a) for a in d.get("Attributes", [])) if x is not None]
        if d.get("IsLeafText"):
            qname, inline = self.leaf_text(d.get("Validators", []))
            ext = etree.SubElement(etree.SubElement(node, XS + "simpleContent"), XS + "extension")
            if qname is None:
                # An extension's base is a named type: the restriction goes into a named type.
                name = "ST_" + ct.split(":", 1)[1] + "_Text"
                named = etree.SubElement(self.doc(prefix), XS + "simpleType", name=name)
                named.extend(list(inline))
                qname = f"{prefix}:{name}"
            ext.set("base", qname)
            ext.extend(attrs)
            return
        if d.get("Particle"):
            for p in self.particle(prefix, d["Particle"]):
                if p.tag == XS + "element" or p.tag == XS + "group":
                    seq = etree.Element(XS + "sequence")
                    seq.append(p)
                    p = seq
                node.append(p)
                break
        node.extend(attrs)

    # output ----------------------------------------------------------------------

    def declare(self, item, shared=False):
        """A global element for `item`, which a host places or a part starts with. An element
        name several placed types share (`shared`) cannot be one global element: each type
        is declared locally in a holder, a complex type and a global element both named
        `<name>.<type>`, which an instance validates the element in; the `ext` that holds it
        takes any content, so the instance itself does not."""
        ct, elem = split(item)
        prefix, local = elem.split(":")
        if shared:
            holder = f"{local}.{ct.split(':')[1]}"
            inner = etree.Element(XS + "element", name=local)
            if not self.element_type(prefix, item, inner):
                return f"{item} cannot be declared"
            doc = self.doc(prefix)
            holder_type = etree.SubElement(doc, XS + "complexType", name=holder)
            etree.SubElement(holder_type, XS + "sequence").append(inner)
            etree.SubElement(doc, XS + "element", name=holder, type=f"{prefix}:{holder}")
            self.holders[item] = f"{prefix}:{holder}"
            return None
        if (prefix, local) in self.globals:
            if self.globals[(prefix, local)] != ct:
                return f"{elem} is declared as {self.globals[(prefix, local)]}, not {ct}"
            return None
        node = etree.Element(XS + "element", name=local)
        if not self.element_type(prefix, item, node):
            return f"{item} cannot be declared"
        self.globals[(prefix, local)] = ct
        self.doc(prefix).append(node)
        return None

    def emit_all(self):
        """Every complex type of every extension namespace, so each is reached or listed."""
        for ct in sorted(self.sdk.entries):
            prefix = ct.split(":")[0]
            concrete = any(split(t["Name"])[1] for t in self.sdk.entries[ct])
            if prefix in self.extension and concrete and not self.simple_only(ct) and self.ext_list(ct) is None:
                self.complex(ct)

    def write(self, out_dir, ecma_files):
        """Writes every schema; returns [(namespace, path)]."""
        paths = {p: os.path.abspath(os.path.join(out_dir, f"sdk-{p}.xsd.tmp")) for p in self.docs}
        location = dict(ecma_files)
        out = []
        for prefix, doc in sorted(self.docs.items()):
            for i, other in enumerate(sorted(self.imports[prefix] - {"r"} | {"r"})):
                uri = self.sdk.prefix_uri.get(other) if other != "r" else R
                imp = etree.Element(XS + "import", namespace=uri)
                where = paths.get(other) or location.get(uri)
                if where:
                    imp.set("schemaLocation", where)
                doc.insert(i, imp)
            with open(paths[prefix], "wb") as f:
                f.write(etree.tostring(doc, pretty_print=True))
            out.append((self.sdk.prefix_uri[prefix], paths[prefix]))
        return out
