"""Lists every schema row of the ECMA-376 XSDs in the modelled namespaces, and of the
Open XML SDK descriptions of the extension namespaces and the supplementary descriptions
TypeCORE's `tools/model-gen/gen.py` reads (TypeCORE's `testing/schemas/ms-pptx`), as JSON
[owner, xml, kind]. The ECMA-376 schema files read are the ones `scripts/model-gen.json` names.

Usage: python3 rows.py <ecma-376-dir> <open-xml-sdk-dir> > rows.json

The schema files are checked against the SHA-256 values in TypeCORE's testing/schemas/README.md
first; a mismatch stops the run.
"""
import glob
import json
import os
import sys

from lxml import etree

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

sys.path.insert(0, typecore_checkout.schemas())
import verify  # noqa: E402
sys.path.insert(0, typecore_checkout.model_gen())
from gen import CORRECTIONS, supplements  # noqa: E402

XS = "{http://www.w3.org/2001/XMLSchema}"
SCOPE = typecore_checkout.xsd_scope()


def load(p):
    with open(p, encoding="utf-8-sig") as f:
        return json.load(f)


def main(ecma, sdk):
    verify.require(ecma)
    verify.require(sdk)
    prefix_of = {n["Uri"]: n["Prefix"] for n in load(os.path.join(sdk, "namespaces.json")) if n["Prefix"]}
    roots = {}
    for path in glob.glob(os.path.join(ecma, "*.xsd")):
        root = etree.parse(path).getroot()
        roots[root.get("targetNamespace")] = (os.path.basename(path), root)
    groups, agroups, elements = {}, {}, {}
    qualified_attrs = {tns: root.get("attributeFormDefault") == "qualified" for tns, (_, root) in roots.items()}
    for tns, (_, root) in roots.items():
        for g in root.findall(XS + "group"):
            groups[(tns, g.get("name"))] = g
        for g in root.findall(XS + "attributeGroup"):
            agroups[(tns, g.get("name"))] = g
        for e in root.findall(XS + "element"):
            elements[(tns, e.get("name"))] = e

    def qname(node, value):
        p, _, local = value.rpartition(":")
        return (node.nsmap.get(p or None), local)

    rows = set()

    def walk(node, owner, tns, seen):
        for c in node:
            tag = c.tag
            if tag == XS + "element":
                if c.get("ref"):
                    ns, local = qname(c, c.get("ref"))
                else:
                    ns, local = tns, c.get("name")
                if ns in prefix_of:
                    rows.add((owner, f"{prefix_of[ns]}:{local}", "Child"))
            elif tag == XS + "attribute":
                if c.get("ref"):
                    name = c.get("ref")
                elif qualified_attrs.get(tns) or c.get("form") == "qualified":
                    name = f"{prefix_of[tns]}:{c.get('name')}"
                else:
                    name = c.get("name")
                rows.add((owner, name, "Attribute"))
            elif tag in (XS + "group", XS + "attributeGroup") and c.get("ref"):
                key = qname(c, c.get("ref"))
                table = groups if tag == XS + "group" else agroups
                if key in table and key not in seen:
                    walk(table[key], owner, key[0], seen | {key})
            elif tag in (XS + "extension", XS + "restriction") and c.get("base"):
                base = qname(c, c.get("base"))
                for bns, (_, broot) in roots.items():
                    if bns == base[0]:
                        for ct in broot.findall(XS + "complexType"):
                            if ct.get("name") == base[1]:
                                walk(ct, owner, bns, seen)
                walk(c, owner, tns, seen)
            else:
                walk(c, owner, tns, seen)

    for tns, (fname, root) in roots.items():
        if fname not in SCOPE:
            continue
        p = prefix_of[tns]
        for ct in root.findall(XS + "complexType"):
            walk(ct, f"{p}:{ct.get('name')}", tns, set())
        for st in root.findall(XS + "simpleType"):
            for e in st.iter(XS + "enumeration"):
                rows.add((f"{p}:{st.get('name')}", e.get("value"), "Token"))
    selection = load(os.path.join(sdk, "selection.json"))
    ecma_ns = {tns for tns, (f, _) in roots.items() if f in SCOPE}
    docs = [(meta["prefix"], load(os.path.join(sdk, f))) for f, meta in selection.items() if meta["uri"] not in ecma_ns]
    docs += [(doc["Prefix"], doc) for doc in supplements()]
    # An attribute whose qualified name the descriptions state wrongly takes the name
    # `sdk-corrections.json` gives it, as the generator reads it.
    renamed = {(c["type"], c["attribute"]): c["corrected_qname"] for c in load(CORRECTIONS) if "corrected_qname" in c}
    for prefix, doc in docs:
        for t in doc.get("Types", []):
            ct, _, elem = t["Name"].partition("/")
            if not ct.startswith(prefix + ":"):
                continue
            for a in t.get("Attributes", []):
                q = renamed.get((ct, a["QName"]), a["QName"])
                rows.add((ct, q[1:] if q.startswith(":") else q, "Attribute"))
            for c in t.get("Children", []):
                rows.add((ct, c["Name"].split("/", 1)[1], "Child"))
        for e in doc.get("Enums", []):
            for facet in e.get("Facets", []):
                rows.add((e["Type"], facet["Value"], "Token"))
    json.dump(sorted(rows), sys.stdout, indent=0)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
