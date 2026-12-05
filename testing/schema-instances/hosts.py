"""Where an instance carries each element of an extension namespace.

- In an extension list: the SDK names, per host type, the elements its `ext` holds
  (`a:CT_BlipExtension` holds `a14:imgProps`); where it names none, the corpus decks show the
  host (`a16:rowId` in `a:tr`). Each element goes into its own `ext`, under the URI in
  `extension_uris.json` when a corpus deck shows it there.
- In `mc:AlternateContent`: an element the SDK lists among an ECMA-376 type's own children
  (`p14:vortex` in `p:transition`, `a14:m` in `a:p`) is an option of the choice holding its
  ECMA-376 siblings, or the alternative to its one sibling, and stands in an `mc:Choice`
  that requires its namespace. The `mc:Fallback` holds the least ECMA-376 option when the
  schema requires one there.
- In `a:graphicData`: the extension elements a graphic frame shows.
- In a generic extension list: an element no SDK description places goes into the `ext` of
  `ORPHAN_HOST`, whose `ext` the SDK describes as any content, or a chart extension
  namespace's element into the `ext` of `CHART_ORPHAN_HOST`, whose list the model reads as
  the XSD's `c:CT_ExtensionList`. Every type of such a name is placed, each in its own `ext`,
  from its holder's declaration (`Synthesis.declare`). The child list the SDK keeps for
  `a:graphicData` names every element it knows and is not a placement.
"""
import json
import os

from schemas import MC, XS
from sdk_xsd import leaves_of, split

# Extension elements `a:graphicData` holds, with the evidence for the placement.
GRAPHIC_DATA = {
    "cx:CT_RelId/cx:chart": "corpus decks, graphicData uri http://schemas.microsoft.com/office/drawing/2014/chartex",
    "am3d:CT_Model3D/am3d:model3d": "[MS-ODRAWXML] 3D model graphic frame; no corpus deck holds one",
    "com14:CT_CompatShape/com14:compatSp": "[MS-ODRAWXML] compatibility shape; no corpus deck holds one",
    "comp:CT_Compat/comp:legacyDrawing": "legacy drawing object of the DrawingML compatibility namespace "
                                         "(drawingml/2006/compatibility); no corpus deck holds one",
    "sle:CT_Slicer/sle:slicer": "slicer graphic frame; no corpus deck holds one",
    "tsle:CT_Timeline/tsle:timeslicer": "timeline slicer graphic frame; no corpus deck holds one",
}
# The generic extension list that carries the elements no SDK description places.
ORPHAN_HOST = ("p:CT_Shape", "p:extLst")
# The generic chart extension list (`c:CT_ExtensionList`) that carries the chart extension
# namespaces' elements no SDK description places.
CHART_ORPHAN_HOST = ("c:CT_Marker", "c:extLst")
CHART_PREFIXES = ("c14", "c15", "c16", "c16r3")
# Namespaces whose elements no host places on their own: those whose rows no presentation
# instance can hold, with the reasons `testing/coverage/no-instance.json` gives (the coverage
# table lists the same rows apart), and the presentation revision commands, which stand
# only in parts the SDK does not describe; an instance shows the moniker lists a `p188`
# comment holds.
NO_INSTANCE_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "coverage", "no-instance.json")
with open(NO_INSTANCE_FILE, encoding="utf-8") as _f:
    NO_INSTANCE = {e["namespace"]: e["reason"] for e in json.load(_f) if "namespace" in e}
NO_INSTANCE["pc"] = "presentation revision commands, written in PowerPoint's change tracking parts; only those a p188 comment holds are shown"
URIS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "extension_uris.json")


class Hosts:
    def __init__(self, synthesis):
        self.x = synthesis
        self.sdk = synthesis.sdk
        with open(URIS, encoding="utf-8") as f:
            self.uris = json.load(f)["uris"]
        self.graphic_data = [i for i in GRAPHIC_DATA if i.split("/")[1].split(":")[0] in self.x.extension]
        # Extension types an `ext` element takes; the hosts write that `ext` themselves.
        self.ext_types = set()
        # (host type, list element) -> (SDK list type, ext element) where the list type is
        # in an extension namespace, so the `ext` it holds is a row of its own.
        self.list_rows = {}
        self.ext = self.index_ext()
        self.index_corpus()
        self.orphans = self.index_orphans()
        chart = [o for o in self.orphans if split(o[1])[1].split(":")[0] in CHART_PREFIXES]
        self.ext.setdefault(CHART_ORPHAN_HOST, []).extend(chart)
        self.ext.setdefault(ORPHAN_HOST, []).extend(o for o in self.orphans if o not in chart)
        self.direct_cache = {}

    def placeable(self, item):
        ct, elem = split(item)
        prefix = elem.split(":")[0]
        return not ct.startswith("xsd:") and prefix in self.x.extension and prefix not in NO_INSTANCE

    def index_ext(self):
        """(host type, list element) -> [(ext type, item)] for every SDK extension list of
        ECMA-376 `ext` elements that names what its `ext` holds."""
        out = {}
        for ct in sorted(self.sdk.entries):
            d = self.sdk.definition(ct)
            if not d or not d.get("Particle"):
                continue
            for leaf in leaves_of(d["Particle"]):
                lct, lelem = split(leaf["Name"])
                if not self.x.is_ext_list(lct):
                    continue
                for ext in leaves_of(self.sdk.definition(lct)["Particle"]):
                    ect, eelem = split(ext["Name"])
                    if lct.split(":")[0] in self.x.extension:
                        self.list_rows[(ct, lelem)] = (lct, eelem)
                    if ect.split(":")[0] in self.x.extension:
                        self.ext_types.add(ect)
                    ed = self.sdk.definition(ect)
                    for i in leaves_of(ed.get("Particle") if ed else None):
                        if self.placeable(i["Name"]):
                            out.setdefault((ct, lelem), []).append((ect, i["Name"]))
        return out

    def index_corpus(self):
        """Hosts the corpus decks show for an element no SDK extension list names."""
        hosted = {i for v in self.ext.values() for _, i in v}
        types = self.element_types()
        for elem, seen in sorted(self.uris.items()):
            items = [t["Name"] for t in self.sdk.entries.get(self.item_type(elem), []) if t["Name"].endswith("/" + elem)]
            if len(items) != 1 or items[0] in hosted or not self.placeable(items[0]):
                continue
            for host in sorted({u["host"] for u in seen}):
                for ct in sorted(types.get(host, ())):
                    out = self.ext.setdefault((ct, host.split(":")[0] + ":extLst"), [])
                    if (None, items[0]) not in out:
                        out.append((None, items[0]))

    def item_type(self, elem):
        for ct, entries in self.sdk.entries.items():
            if any(t["Name"].endswith("/" + elem) for t in entries) and ct.split(":")[0] in self.x.extension:
                return ct
        return None

    def element_types(self):
        """ECMA-376 element name -> the complex types it is declared with."""
        s = self.x.s
        out = {}
        for (uri, _), node in s.tables["complexType"].items():
            if s.prefix_of.get(uri) not in self.x.ecma:
                continue
            for el in node.iter(XS + "element"):
                if el.get("name") and el.get("type"):
                    t = s.resolve(el, el.get("type"))
                    if t in s.tables["complexType"]:
                        out.setdefault(f"{s.prefix_of[uri]}:{el.get('name')}", set()).add(
                            f"{s.prefix_of.get(t[0])}:{t[1]}")
        return out

    def index_orphans(self):
        """Every element of an extension namespace no host places and no extension type holds."""
        placed = {i for v in self.ext.values() for _, i in v} | set(self.graphic_data)
        for ct, entries in self.sdk.entries.items():
            # An `ext` type places its elements only through a list that holds it (above).
            if any(split(t["Name"])[1].endswith(":ext") for t in entries):
                continue
            d = self.sdk.definition(ct)
            placed |= {i["Name"] for i in leaves_of(d.get("Particle") if d else None)}
        out = []
        for ct in sorted(self.sdk.entries):
            for t in self.sdk.entries[ct]:
                item = t["Name"]
                _, elem = split(item)
                # Only a type of an extension namespace has rows of its own. Every type of
                # a name is placed (`c16:filteredLitCache` is three), each in its own `ext`.
                if elem and ct.split(":")[0] in self.x.extension and self.placeable(item) and item not in placed \
                        and ct not in self.ext_types and (None, item) not in out:
                    out.append((None, item))
        return out

    def items(self):
        """Every item a host places, so the schemas declare it globally."""
        out = {i for v in self.ext.values() for _, i in v} | set(self.graphic_data)
        for ct in sorted(self.sdk.entries):
            if ct.split(":")[0] in self.x.ecma:
                d = self.sdk.definition(ct)
                out |= {i["Name"] for i in leaves_of(d.get("Particle") if d else None) if self.placeable(i["Name"])}
        return sorted(out)

    def uri(self, item, host):
        """The URI an `ext` holding `item` carries in a corpus deck, else a placeholder."""
        elem = split(item)[1]
        seen = self.uris.get(elem, [])
        exact = [u for u in seen if u["host"] == host]
        if exact:
            return exact[0]["uri"]
        if len({u["uri"] for u in seen}) == 1:
            return seen[0]["uri"]
        return f"urn:typeslides:unconfirmed:{elem}"

    # direct children -------------------------------------------------------------

    def direct(self, g, t):
        """[(item, anchor)] for the extension elements the SDK lists among a type's own
        children: ("choice", key of the XSD choice), ("element", name of the sibling) or
        ("append",)."""
        key = g.key(t)
        if key in self.direct_cache:
            return self.direct_cache[key]
        out = []
        ct = g.s.ct_name(t)
        d = self.sdk.definition(ct) if ct and ct.split(":")[0] in self.x.ecma and not g.s.is_synthetic(t) else None
        if d and d.get("Particle"):
            choices, elements = {}, set()
            for p in g.particles(t):
                self.xsd_shape(g, p, choices, elements)
            self.walk(d["Particle"], None, g, choices, elements, out)
        self.direct_cache[key] = out
        return out

    def xsd_shape(self, g, p, choices, elements):
        if p.tag == XS + "choice":
            choices.setdefault(frozenset(self.x.leaf_names(p)), g.key(p))
        if p.tag == XS + "element":
            elements.add(g.s.qname(g.element_decl(p)[0]))
        if p.tag == XS + "group" and p.get("ref"):
            grp = g.s.tables["group"].get(g.s.resolve(p, p.get("ref")))
            for q in grp if grp is not None else []:
                self.xsd_shape(g, q, choices, elements)
        if p.tag in (XS + "sequence", XS + "choice"):
            for q in p:
                self.xsd_shape(g, q, choices, elements)

    def walk(self, p, parent, g, choices, elements, out):
        if "Kind" not in p:
            if not self.placeable(p["Name"]):
                return
            anchor = ("append",)
            if parent is not None and parent.get("Kind") == "Choice":
                siblings = frozenset(split(i["Name"])[1] for i in leaves_of(parent) if not self.placeable(i["Name"]))
                if siblings in choices:
                    anchor = ("choice", choices[siblings])
                elif len(siblings) == 1 and next(iter(siblings)) in elements:
                    anchor = ("element", g.s.clark(next(iter(siblings))))
            out.append((p["Name"], anchor))
            return
        for q in p.get("Items", []):
            self.walk(q, p, g, choices, elements, out)

    def retyped(self, g, name, t):
        """The extension elements of the type the SDK gives an ECMA-376 element in place of
        its XSD type, which an instance of the element holds as `direct` places a type's own:
        `p:contentPart` is `p:CT_Rel` in the XSD and `p:CT_ContentPart`, holding
        `p14:nvContentPartPr` and `p14:xfrm`, in the SDK, and PowerPoint writes those in it
        (`testing/powerpoint-probes/saved-parts`)."""
        ct = g.s.ct_name(t)
        if ct is None or ct.split(":")[0] not in self.x.ecma:
            return []
        if not hasattr(self, "sdk_types_of"):
            self.sdk_types_of = {}
            for entries in self.sdk.entries.values():
                for e in entries:
                    ect, elem = split(e["Name"])
                    if elem:
                        self.sdk_types_of.setdefault(elem, set()).add(ect)
        types = self.sdk_types_of.get(g.s.qname(name), set())
        if len(types) != 1 or ct in types:
            return []
        d = self.sdk.definition(next(iter(types)))
        return [i["Name"] for i in leaves_of(d.get("Particle") if d else None) if self.placeable(i["Name"])]

    # placement -------------------------------------------------------------------

    def decl(self, g, item):
        """The declaration an instance builds `item` from: its global element, or, for a name
        several types share, the local one in its holder (`Synthesis.holders`)."""
        holder = self.x.holders.get(item)
        if holder is None:
            return g.s.global_element(split(item)[1])
        _, holder_type = g.type_of(g.s.global_element(holder))
        return next(holder_type.iter(XS + "element"))

    def wrap(self, g, item, stack, fallback=None):
        """`mc:AlternateContent` whose `mc:Choice` holds `item`; `fallback()` builds the
        `mc:Fallback`'s content without counting it as covered."""
        ac = g.s.make("{%s}AlternateContent" % MC)
        choice = g.s.make("{%s}Choice" % MC, ac, Requires=split(item)[1].split(":")[0])
        choice.append(g.element(self.decl(g, item), 0, stack))
        if fallback is not None:
            saved = (set(g.covered), dict(g.counters), len(g.expect), set(g.expanded))
            g.minimal = True
            nodes = fallback()
            g.minimal = False
            g.covered, g.counters, g.expanded = saved[0], saved[1], saved[3]
            del g.expect[saved[2]:]
            g.s.make("{%s}Fallback" % MC, ac).extend(nodes)
        return ac

    def fill_list(self, g, t, name, lt, node, host_name, stack):
        """Appends to an extension list element `node` (child `name` of type `t`, of list
        type `lt`) an `ext` per element its host holds."""
        ct = g.s.ct_name(t)
        hosted = self.ext.get((ct, g.s.qname(name)), [])
        ext_name = self.ext_element(g, lt) if hosted else None
        lrow = self.list_rows.get((ct, g.s.qname(name)))
        for ect, item in hosted:
            g.covered.add(("host", ct, item, ect, lrow))
            ext = g.s.make(ext_name, node)
            ext.set("uri", self.uri(item, g.s.qname(host_name)))
            child = g.element(self.decl(g, item), 0, stack)
            ext.append(child)
            if item in self.x.holders:
                g.held.append((child, self.x.holders[item]))

    def ext_element(self, g, lt):
        """The `ext` element an XSD extension list type holds."""
        names = set()
        for p in g.particles(lt):
            self.child_names(g, p, names)
        return g.s.clark(next(n for n in sorted(names) if n.endswith(":ext")))

    def rows(self, g, t):
        """[(row, declaration)] the hosts add to an instance of type `t`."""
        ct = g.s.ct_name(t)
        if ct is None:
            return []
        out = [(("host", ct, item, None), self.decl(g, item)) for item, _ in self.direct(g, t)]
        names = set()
        for p in g.particles(t):
            self.child_names(g, p, names)
        for name in sorted(names):
            lrow = self.list_rows.get((ct, name))
            out += [(("host", ct, item, ect, lrow), self.decl(g, item)) for ect, item in self.ext.get((ct, name), [])]
        return out

    def child_names(self, g, p, out):
        if p.tag == XS + "element":
            out.add(g.s.qname(g.element_decl(p)[0]))
        elif p.tag == XS + "group" and p.get("ref"):
            grp = g.s.tables["group"].get(g.s.resolve(p, p.get("ref")))
            for q in grp if grp is not None else []:
                self.child_names(g, q, out)
        elif p.tag in (XS + "sequence", XS + "choice", XS + "all"):
            for q in p:
                self.child_names(g, q, out)


def mc_prefixes(node, uri_of):
    """The namespaces `mc:Choice/@Requires` names, which the root must declare."""
    out = {MC}
    for c in node.iter("{%s}Choice" % MC):
        out |= {uri_of[p] for p in c.get("Requires", "").split() if p in uri_of}
    return out
