"""A content-model reader for the ECMA-376 XSDs, shared by the generator and the coverage join."""
import glob
import os
from lxml import etree

XS = "http://www.w3.org/2001/XMLSchema"


def q(tag):
    return "{%s}%s" % (XS, tag)


class Schema:
    def __init__(self, directory):
        self.complex, self.simple, self.groups, self.agroups, self.elements, self.prefix = {}, {}, {}, {}, {}, {}
        for path in sorted(glob.glob(os.path.join(directory, "*.xsd"))):
            root = etree.parse(path).getroot()
            tns = root.get("targetNamespace")
            for p, u in root.nsmap.items():
                if p and u == tns:
                    self.prefix.setdefault(u, p)
            for child in root:
                name = child.get("name")
                if name is None:
                    continue
                key = (tns, name)
                table = {q("complexType"): self.complex, q("simpleType"): self.simple, q("group"): self.groups,
                         q("attributeGroup"): self.agroups, q("element"): self.elements}.get(child.tag)
                if table is not None:
                    table[key] = (child, tns)

    def qname(self, node, value):
        if value is None:
            return None
        if ":" in value:
            p, local = value.split(":", 1)
            return (node.nsmap.get(p), local)
        return (node.nsmap.get(None), value)
