"""Tests join.py's judgement: a row missing any of model, component, read and write is
unsupported. Run with `python3 -m unittest discover -s testing/coverage -p 'test_*.py'`."""
import json
import os
import re
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import typecore_checkout  # noqa: E402

import join

ROWS = [["a:CT_X", "x", "Attribute"], ["a:CT_X", "y", "Attribute"], ["a:CT_X", "a:c", "Child"],
        ["b:CT_Y", "z", "Attribute"]]
BINDINGS = [["a:CT_X", "x", "Attribute", "X.x", "x"], ["a:CT_X", "y", "Attribute", "X.y", "y"],
            ["a:CT_X", "a:c", "Child", "X.c", ""], ["b:CT_Y", "z", "Attribute", "Y.z", "z"]]


class JoinTest(unittest.TestCase):
    def build(self, record, entries=(), drawn=(), allowlist=(), read=()):
        with tempfile.TemporaryDirectory() as d:
            paths = []
            render = {"drawn": list(drawn), "read": list(read)}
            for name, data in (("rows", ROWS), ("bindings", BINDINGS), ("record", record), ("render", render)):
                paths.append(os.path.join(d, name + ".json"))
                with open(paths[-1], "w") as f:
                    json.dump(data, f)
            return join.build(*paths, entries=list(entries), allowlist=list(allowlist))

    def test_a_row_without_a_read_or_a_write_is_unsupported(self):
        text, totals = self.build([["a:CT_X", "x", "Attribute", True, True],
                                   ["a:CT_X", "y", "Attribute", True, False],
                                   ["a:CT_X", "a:c", "Child", True, True]])
        # y was written back wrongly, z was held by no instance, a:c has no component.
        self.assertEqual(totals["unsupported"], 3)
        self.assertIn("read: 3 · written back: 2 · unsupported: 3", text)
        self.assertIn("| `a` | 1 / 0 / 1 / 1 / 1 | 2 / 2 / 2 / 1 / 2 | - |", text)
        wrong = text.split("## Rows read or written back wrongly")[1].split("##")[0]
        self.assertIn("| `a:CT_X` | `y` | Attribute |", wrong)
        unheld = text.split("## Rows no instance reads into a typed field")[1]
        self.assertIn("| `b` | 1 |", unheld)

    def test_a_row_read_and_written_with_a_component_is_supported(self):
        text, totals = self.build([["a:CT_X", "x", "Attribute", True, True],
                                   ["a:CT_X", "y", "Attribute", True, True],
                                   ["a:CT_X", "a:c", "Child", True, True],
                                   ["b:CT_Y", "z", "Attribute", True, True]])
        self.assertEqual(totals["unsupported"], 1)
        self.assertIn("written back: 4 · unsupported: 1", text)

    def test_a_reached_namespace_lists_the_rows_it_misses(self):
        text, _ = self.build([["a:CT_X", "x", "Attribute", True, True],
                              ["b:CT_Y", "z", "Attribute", True, True]])
        unheld = text.split("## Rows no instance reads into a typed field")[1]
        self.assertIn("| `a:CT_X` | `y` | Attribute |", unheld)
        self.assertNotIn("| `a` |", unheld)

    def test_check_fails_when_unsupported_rows_grow(self):
        text, totals = self.build([["a:CT_X", "x", "Attribute", True, True]])
        self.assertIsNone(join.check(text, totals, text))
        fewer = text.replace(f"unsupported: {totals['unsupported']}", "unsupported: 1")
        self.assertEqual(join.check(text, totals, fewer), f"unsupported rows grew from 1 to {totals['unsupported']}")


    def test_a_no_instance_row_is_listed_apart_and_not_unsupported(self):
        text, totals = self.build([["a:CT_X", "x", "Attribute", True, True],
                                   ["a:CT_X", "y", "Attribute", True, True]],
                                  [{"namespace": "b", "reason": "no part holds it"},
                                   {"row": ["a:CT_X", "a:c", "Child"], "reason": "no relationship type"}])
        self.assertEqual(totals["unsupported"], 0)
        self.assertEqual(totals["no instance"], 2)
        self.assertIn("read: 2 · written back: 2 · unsupported: 0 · no instance: 2", text)
        apart = text.split("## Rows no presentation instance can hold")[1].split("##")[0]
        self.assertIn("| namespace `b` | 1 | no part holds it |", apart)
        self.assertIn("| `a:CT_X` `a:c` | 1 | no relationship type |", apart)
        self.assertNotIn("| `b` |", text.split("## Rows no presentation instance can hold")[0])

    def test_an_owner_entry_names_every_row_of_the_owner(self):
        _, totals = self.build([["b:CT_Y", "z", "Attribute", True, True]],
                               [{"owner": "a:CT_X", "reason": "no element has this type"}])
        self.assertEqual(totals["no instance"], 3)
        self.assertEqual(totals["unsupported"], 0)

    def test_an_entry_naming_no_row_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "names no row"):
            self.build([], [{"owner": "a:CT_Nothing", "reason": "x"}])

    def test_an_entry_naming_a_supported_row_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "supported row"):
            self.build([["b:CT_Y", "z", "Attribute", True, True]], [{"namespace": "b", "reason": "x"}])

    def test_an_entry_naming_a_row_an_instance_held_is_an_error(self):
        # a:c has no component but an instance read and wrote it: it is unsupported, not apart.
        with self.assertRaisesRegex(ValueError, "row an instance held"):
            self.build([["a:CT_X", "a:c", "Child", True, True]],
                       [{"row": ["a:CT_X", "a:c", "Child"], "reason": "no relationship type"}])

    def test_a_held_row_without_a_component_is_unsupported(self):
        text, totals = self.build([["a:CT_X", "x", "Attribute", True, True],
                                   ["a:CT_X", "y", "Attribute", True, True],
                                   ["a:CT_X", "a:c", "Child", True, True],
                                   ["b:CT_Y", "z", "Attribute", True, True]])
        self.assertEqual(totals["without a component"], 1)
        self.assertEqual(totals["unsupported"], 1)
        missing = text.split("## Rows without a component")[1].split("##")[0]
        self.assertIn("| `a:CT_X` | `a:c` | Child |", missing)

    def test_check_fails_when_no_instance_rows_grow(self):
        text, totals = self.build([], [{"namespace": "b", "reason": "x"}])
        fewer = text.replace("no instance: 1", "no instance: 0")
        self.assertEqual(join.check(text, totals, fewer), "no instance rows grew from 0 to 1")

    def test_a_drawn_row_is_counted_and_a_row_nothing_draws_is_listed(self):
        text, totals = self.build([], drawn=[["a:CT_X", "x", "Attribute"], ["b:CT_Y", "z", "Attribute"]])
        self.assertEqual(totals["not drawn"], 2)
        self.assertIn("drawn: 2 · read, not drawn: 0 · exempt from drawing: 0 · not drawn: 2 · tokens not named: 0", text)
        self.assertIn("| `a` | 3 | 1 | 0 | 0 | 2 | 0 |", text)
        self.assertIn("| `b` | 1 | 1 | 0 | 0 | 0 | 0 |", text)
        listed = text.split("## Rows the renderer does not draw")[1].split("##")[0]
        self.assertIn("| `a:CT_X` | `y` | Attribute | - |", listed)
        self.assertNotIn("| `a:CT_X` | `x` | Attribute |", listed)

    def test_a_row_only_a_reader_names_is_read_and_not_drawn(self):
        text, totals = self.build([], drawn=[["a:CT_X", "x", "Attribute"]],
                                  read=[["a:CT_X", "x", "Attribute"], ["a:CT_X", "y", "Attribute"]])
        self.assertEqual((totals["not drawn"], totals["read, not drawn"]), (3, 1))
        self.assertIn("drawn: 1 · read, not drawn: 1 ·", text)
        self.assertIn("| `a` | 3 | 1 | 1 | 0 | 2 | 0 |", text)
        listed = text.split("## Rows the renderer does not draw")[1].split("##")[0]
        self.assertIn("| `a:CT_X` | `y` | Attribute | yes |", listed)
        self.assertIn("| `a:CT_X` | `a:c` | Child | - |", listed)

    def test_check_fails_when_the_rows_read_and_not_drawn_grow(self):
        text, totals = self.build([], read=[["a:CT_X", "y", "Attribute"]])
        fewer = text.replace("read, not drawn: 1", "read, not drawn: 0")
        self.assertEqual(join.check(text, totals, fewer), "read, not drawn rows grew from 0 to 1")

    def test_a_token_no_code_names_is_counted_apart_from_a_row_nothing_draws(self):
        rows = ROWS + [["a:ST_T", "tok", "Token"]]
        bindings = BINDINGS + [["a:ST_T", "tok", "Token", "", "value"]]
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for name, data in (("rows", rows), ("bindings", bindings), ("record", []),
                               ("render", {"drawn": [], "read": []})):
                paths.append(os.path.join(d, name + ".json"))
                with open(paths[-1], "w") as f:
                    json.dump(data, f)
            text, totals = join.build(*paths, entries=[], allowlist=[])
        self.assertEqual((totals["not drawn"], totals["tokens not named"]), (4, 1))
        listed = text.split("## Tokens no code names")[1]
        self.assertIn("| `a:ST_T` | `tok` | Token |", listed)
        self.assertNotIn("| `a:ST_T` | `tok` | Token |", text.split("## Tokens no code names")[0])

    def test_an_allowlist_entry_exempts_the_rows_it_names_with_its_reason(self):
        text, totals = self.build([], allowlist=[{"owner": "a:CT_X", "reason": "locks, nothing to draw"},
                                                 {"row": ["b:CT_Y", "z", "Attribute"], "reason": "a counter"}])
        self.assertEqual(totals["exempt from drawing"], 4)
        self.assertEqual(totals["not drawn"], 0)
        exempt = text.split("## Rows exempt from drawing")[1].split("##")[0]
        self.assertIn("| `a:CT_X` | 3 | locks, nothing to draw |", exempt)
        self.assertIn("| `b:CT_Y` `z` | 1 | a counter |", exempt)

    def test_an_allowlist_entry_naming_no_row_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "render allowlist entry names no row"):
            self.build([], allowlist=[{"owner": "a:CT_Nothing", "reason": "x"}])

    def test_an_allowlist_entry_naming_only_no_instance_rows_is_an_error(self):
        # The rows of namespace b are set apart, so an allowlist entry for them excuses nothing.
        with self.assertRaisesRegex(ValueError, "render allowlist entry names no row"):
            self.build([["b:CT_Y", "z", "Attribute", True, True]], entries=[{"namespace": "b", "reason": "x"}],
                       allowlist=[{"namespace": "b", "reason": "x"}])

    def test_an_allowlist_entry_naming_only_rows_the_renderer_draws_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "only rows the renderer draws"):
            self.build([], drawn=[["b:CT_Y", "z", "Attribute"]], allowlist=[{"owner": "b:CT_Y", "reason": "x"}])

    def test_an_allowlist_entry_excuses_only_the_rows_nothing_draws(self):
        text, totals = self.build([], drawn=[["a:CT_X", "x", "Attribute"]],
                                  allowlist=[{"owner": "a:CT_X", "reason": "the locks"}])
        self.assertEqual((totals["exempt from drawing"], totals["not drawn"]), (2, 1))
        self.assertIn("| `a` | 3 | 1 | 0 | 2 | 0 | 0 |", text)

    def test_an_entry_combines_namespace_owner_name_and_kind_fields(self):
        rows = {("a:CT_X", "x", "Attribute"), ("a:CT_X", "a:c", "Child"), ("a:CT_Z", "a:extLst", "Child"),
                ("b:CT_Y", "a:extLst", "Child")}
        names = lambda entry: sorted(join.no_instance([entry], rows))
        self.assertEqual(names({"xml": "*:extLst", "kind": "Child"}),
                         [("a:CT_Z", "a:extLst", "Child"), ("b:CT_Y", "a:extLst", "Child")])
        self.assertEqual(names({"namespace": "a", "xml": "*:extLst"}), [("a:CT_Z", "a:extLst", "Child")])
        self.assertEqual(names({"owner": ["a:CT_Z", "b:*"]}),
                         [("a:CT_Z", "a:extLst", "Child"), ("b:CT_Y", "a:extLst", "Child")])
        self.assertEqual(names({"owner": "a:CT_X", "xml": ["x", "y"]}), [("a:CT_X", "x", "Attribute")])
        with self.assertRaises(ValueError):
            names({"reason": "names nothing"})

    def test_a_render_record_naming_a_row_no_binding_holds_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "no binding holds"):
            self.build([], drawn=[["a:CT_X", "gone", "Attribute"]])

    def test_check_fails_when_the_rows_not_drawn_or_exempt_grow(self):
        text, totals = self.build([])
        shrunk = text.replace(f"not drawn: {totals['not drawn']}", "not drawn: 1")
        self.assertEqual(join.check(text, totals, shrunk), f"not drawn rows grew from 1 to {totals['not drawn']}")
        text, totals = self.build([], allowlist=[{"owner": "a:CT_X", "reason": "x"}])
        shrunk = text.replace(f"exempt from drawing: {totals['exempt from drawing']}", "exempt from drawing: 1")
        self.assertEqual(join.check(text, totals, shrunk),
                         f"exempt from drawing rows grew from 1 to {totals['exempt from drawing']}")

    def test_the_committed_entries_each_name_a_row(self):
        with open(join.NO_INSTANCE) as f:
            entries = json.load(f)
        with open(os.path.join(os.path.dirname(join.NO_INSTANCE), "rows.json")) as f:
            rows = {tuple(r) for r in json.load(f)}
        with open(os.path.join(os.path.dirname(join.NO_INSTANCE), "read-write.json")) as f:
            held = {tuple(r[:3]) for r in json.load(f)}
        apart = join.no_instance(entries, rows)
        self.assertEqual(len(apart) > 0, True)
        self.assertEqual(sorted(r for r in apart if r in held), [])
        for e in entries:
            self.assertTrue(e["reason"])

    def test_the_committed_allowlist_names_rows_the_renderer_does_not_draw(self):
        here = os.path.dirname(join.NO_INSTANCE)
        with open(join.RENDER_ALLOWLIST) as f:
            entries = json.load(f)
        with open(os.path.join(here, "rows.json")) as f:
            rows = {tuple(r) for r in json.load(f)}
        with open(os.path.join(here, "render-uses.json")) as f:
            drawn = {tuple(r) for r in json.load(f)["drawn"]}
        with open(join.NO_INSTANCE) as f:
            apart = join.no_instance(json.load(f), rows)
        exempt = join.no_instance(entries, rows - set(apart), "render allowlist")
        repository = os.path.dirname(os.path.dirname(here))
        shared = typecore_checkout.root()
        for e in entries:
            self.assertTrue(e["reason"])
            self.assertTrue([r for r in exempt if r not in drawn and join.matches(e, r)], e)
            # A source file a reason points at exists, a shared crate's in the TypeCORE checkout.
            for path in re.findall(r"crates/[\w./-]+\.rs", e["reason"]):
                holder = shared if path.startswith("crates/typecore-") else repository
                self.assertTrue(os.path.exists(os.path.join(holder, path)), f"{path} in {e['reason']}")


if __name__ == "__main__":
    unittest.main()
