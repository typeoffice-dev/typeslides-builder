"""The schema components the generator reads: the ECMA-376 XSDs and the schemas written
from the Open XML SDK descriptions of the extension namespaces, indexed by kind."""
import glob
import json
import os
import sys

from lxml import etree

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

sys.path.insert(0, typecore_checkout.model_gen())
from gen import supplements  # noqa: E402

XS = "{http://www.w3.org/2001/XMLSchema}"
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
# The attributes of the XML namespace the OOXML schemas refer to.
XML_NAMESPACE_SCHEMA = """<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"
  targetNamespace="http://www.w3.org/XML/1998/namespace">
  <xsd:attribute name="space"><xsd:simpleType><xsd:restriction base="xsd:NCName">
    <xsd:enumeration value="default"/><xsd:enumeration value="preserve"/>
  </xsd:restriction></xsd:simpleType></xsd:attribute>
  <xsd:attribute name="lang" type="xsd:language"/>
</xsd:schema>
"""
W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
# The groups shared-math.xsd leaves to the host document. A presentation writes
# DrawingML run properties where WordprocessingML writes its own run properties;
# WordprocessingML's run and paragraph content has no presentation form.
HOST_SCHEMA = f"""<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema" targetNamespace="{W}">
  <xsd:group name="EG_RPr"><xsd:sequence>
    <xsd:any namespace="{A}" processContents="lax" minOccurs="0"/>
  </xsd:sequence></xsd:group>
  <xsd:group name="EG_RPrMath"><xsd:sequence>
    <xsd:any namespace="{A}" processContents="lax" minOccurs="0"/>
  </xsd:sequence></xsd:group>
  <xsd:group name="EG_RunInnerContent"><xsd:sequence/></xsd:group>
  <xsd:group name="EG_PContentMath"><xsd:sequence/></xsd:group>
</xsd:schema>
"""
HOST_ELEMENTS = f"""<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:a="{A}" targetNamespace="{A}">
  <xsd:element name="rPr" type="a:CT_TextCharacterProperties"/>
</xsd:schema>
"""
HOST_GROUPS = {(W, "EG_RPr"): (A, "rPr"), (W, "EG_RPrMath"): (A, "rPr"), (W, "EG_RunInnerContent"): None,
               (W, "EG_PContentMath"): None}
PATTERN_SAMPLES = ["50%", "100%", "0%", "10.5%", "{00000000-0000-0000-0000-000000000000}", "1in", "2.5cm",
                   "1", "0"]


def load_json(p):
    with open(p, encoding="utf-8-sig") as f:
        return json.load(f)


class Schemas:
    def __init__(self, ecma, sdk):
        self.prefix_of = {n["Uri"]: n["Prefix"] for n in load_json(os.path.join(sdk, "namespaces.json")) if n["Prefix"]}
        self.prefix_of.update({doc["TargetNamespace"]: doc["Prefix"] for doc in supplements()})
        self.uri_of = {p: u for u, p in self.prefix_of.items()}
        self.tables = {k: {} for k in ("complexType", "simpleType", "group", "attributeGroup", "element", "attribute")}
        self.attr_qualified = {}
        self.files = []
        # Schema files written from the SDK descriptions; their values are written back as
        # read, since the model gives extension values no unit.
        self.synthetic = set()
        # The namespace prefix of each schema file, by URL.
        self.url_prefix = {}
        for path in sorted(glob.glob(os.path.join(ecma, "*.xsd"))):
            self.add(path)
        xml_ns = etree.fromstring(XML_NAMESPACE_SCHEMA.encode())
        for node in xml_ns.findall(XS + "attribute"):
            self.tables["attribute"][(xml_ns.get("targetNamespace"), node.get("name"))] = node
        host = etree.fromstring(HOST_ELEMENTS.encode())
        self.host = {(A, e.get("name")): e for e in host.findall(XS + "element")}

    def add(self, path, synthetic=False):
        root = etree.parse(path).getroot()
        tns = root.get("targetNamespace")
        self.files.append((tns, path))
        self.url_prefix[root.getroottree().docinfo.URL] = self.prefix_of.get(tns)
        if synthetic:
            self.synthetic.add(root.getroottree().docinfo.URL)
        self.attr_qualified[tns] = root.get("attributeFormDefault") == "qualified"
        for kind, table in self.tables.items():
            for node in root.findall(XS + kind):
                table[(tns, node.get("name"))] = node

    def is_synthetic(self, node):
        return node.getroottree().docinfo.URL in self.synthetic

    def global_element(self, qname):
        prefix, local = qname.split(":")
        return self.tables["element"][(self.uri_of[prefix], local)]

    def resolve(self, node, value):
        prefix, _, local = value.rpartition(":")
        # The `xml` prefix is bound by definition and never appears in a namespace map.
        uri = "http://www.w3.org/XML/1998/namespace" if prefix == "xml" else node.nsmap.get(prefix or None)
        return (uri, local)

    def tns(self, node):
        return node.getroottree().getroot().get("targetNamespace")

    def ct_name(self, node):
        """`prefix:name` of a named complex type, the form the SDK descriptions use."""
        name = node.get("name")
        return f"{self.prefix_of.get(self.tns(node), '?')}:{name}" if name else None

    def qname(self, clark):
        """`prefix:local` of a `{uri}local` name."""
        q = etree.QName(clark)
        return f"{self.prefix_of[q.namespace]}:{q.localname}" if q.namespace else q.localname

    def make(self, clark, parent=None, **attrs):
        """A new element declaring its own namespace and the relationship namespace under
        their usual prefixes, so moving it between trees never rebinds a prefix."""
        uri = etree.QName(clark).namespace
        nsmap = {"r": self.uri_of["r"]}
        if uri in self.prefix_of:
            nsmap[self.prefix_of[uri]] = uri
        node = etree.Element(clark, nsmap=nsmap, **attrs)
        if parent is not None:
            parent.append(node)
        return node

    def clark(self, qname):
        prefix, local = qname.split(":")
        return "{%s}%s" % (self.uri_of[prefix], local)
