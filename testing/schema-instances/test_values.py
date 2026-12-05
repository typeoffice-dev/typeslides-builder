"""Tests the values the generator draws where the model refuses a value the schemas it walks
would take: a type the SDK names and defines nowhere, a union member's pattern, a shape
reference typed as text and a list item's bounds.
Run with `python3 -m unittest discover -s testing/schema-instances -p 'test_*.py'`."""
import os
import re
import shutil
import sys
import tempfile
import unittest

from generate import prepare
from schemas import XS
from walker import Generator

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import typecore_checkout  # noqa: E402

SCHEMAS = typecore_checkout.schemas()
GUID = r"\{[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}\}"


class Values(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.out = tempfile.mkdtemp()
        s, _, hosts, _, _, _ = prepare(os.path.join(SCHEMAS, "ecma-376"), os.path.join(SCHEMAS, "open-xml-sdk"),
                                       cls.out)
        cls.s = s
        cls.g = Generator(s, hosts)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.out)

    def complex_type(self, qname):
        prefix, local = qname.split(":")
        return self.s.tables["complexType"][(self.s.uri_of[prefix], local)]

    def attribute_values(self, ct, name):
        t = self.complex_type(ct)
        for a in self.g.attributes(t):
            aname, decl = self.g.attr_name(a)
            if aname == name:
                return self.g.values(self.g.attr_value_type(t, aname, decl))
        self.fail(f"{ct} has no attribute {name}")

    def child_values(self, ct, qname):
        """The values the simple child element `qname` of `ct` is drawn from."""
        clark = self.s.clark(qname)

        def find(node):
            for p in node:
                if p.tag == XS + "element":
                    name, decl = self.g.element_decl(p)
                    if name == clark:
                        return decl
                elif p.tag == XS + "group" and p.get("ref"):
                    found = find(self.s.tables["group"][self.s.resolve(p, p.get("ref"))])
                    if found is not None:
                        return found
                elif p.tag in (XS + "sequence", XS + "choice", XS + "all"):
                    found = find(p)
                    if found is not None:
                        return found
            return None

        for holder in self.g.content_holders(self.complex_type(ct)):
            decl = find(holder)
            if decl is not None:
                kind, st = self.g.type_of(decl)
                self.assertEqual(kind, "simple")
                return self.g.values(st)
        self.fail(f"{ct} has no child {qname}")

    def test_a_type_the_sdk_defines_nowhere_takes_its_base(self):
        for ct, child in [("ask:CT_LineSketchStyleProperties", "ask:seed"), ("cx:CT_Series", "cx:axisId")]:
            with self.subTest(child=child):
                values = self.child_values(ct, child)
                self.assertTrue(values and all(v.isdigit() for v in values), f"{ct}/{child}: {values}")

    def test_a_union_member_keeps_its_pattern(self):
        values = self.attribute_values("dsp:CT_Shape", "modelId")
        self.assertTrue(values)
        for v in values:
            self.assertRegex(v, rf"^(-?[0-9]+|{GUID})$")

    def test_every_shape_reference_takes_a_number(self):
        checked = 0
        for ct, attr in sorted(self.g.references):
            prefix, local = ct.split(":")
            if (self.s.uri_of[prefix], local) not in self.s.tables["complexType"]:
                continue
            values = self.attribute_values(ct, attr)
            self.assertTrue(values and all(v.isdigit() for v in values), f"{ct}@{attr}: {values}")
            checked += 1
        # p:CT_OleObject and p:CT_Control are a:ST_ShapeID tokens, a14:CT_CameraTool a string.
        self.assertEqual(checked, len(self.g.references))

    def test_a_list_item_takes_its_bounds(self):
        values = self.attribute_values("p14:CT_SectionOld", "slideIdLst")
        self.assertTrue(values)
        for v in values:
            self.assertTrue(re.fullmatch(r"[0-9]+", v) and 256 <= int(v) < 2**31, v)


if __name__ == "__main__":
    unittest.main()
