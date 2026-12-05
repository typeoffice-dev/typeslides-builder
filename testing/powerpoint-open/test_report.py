"""Tests of the report's stale rule and of expected repairs.
Run: python3 -m unittest discover -s testing/powerpoint-open"""

import unittest

from report import EXPECTED_REPAIR, classify, expected_repairs, staleness

REPORT = {"commit": "a" * 40, "dirty": False, "inputs": ["crates", "testing/roundtrip"]}


class Staleness(unittest.TestCase):
    def test_report_made_at_head_is_current(self):
        self.assertIsNone(staleness(REPORT, "a" * 40, []))

    def test_later_commit_touching_no_input_keeps_it_current(self):
        # The commit that adds the report itself moves HEAD and changes no input.
        self.assertIsNone(staleness(REPORT, "b" * 40, []))

    def test_later_commit_changing_an_input_makes_it_stale(self):
        reason = staleness(REPORT, "b" * 40, ["crates/typeslides-pptx/src/lib.rs"])
        self.assertIsNotNone(reason)
        self.assertIn("crates/typeslides-pptx/src/lib.rs", reason)

    def test_decks_from_a_dirty_tree_are_stale_even_at_head(self):
        self.assertIsNotNone(staleness(dict(REPORT, dirty=True), "a" * 40, []))


SOURCES = {
    "sources": {
        "one": {"decks": ["a.pptx", "b.pptx"], "powerpoint_repairs": {"b.pptx": "units in mm"}},
        "two": {"decks": ["b.pptx"]},
    }
}


def deck(path, result):
    return {"path": path, "sha256": "0" * 64, "result": result, "detail": ""}


class ExpectedRepairs(unittest.TestCase):
    def test_only_the_decks_the_corpus_data_names_are_expected(self):
        self.assertEqual(expected_repairs(SOURCES), {"testing/corpus/decks/one/b.pptx": "units in mm"})

    def test_a_repair_the_corpus_data_expects_is_counted_apart_from_ok_and_failures(self):
        decks = [
            deck("roundtrip-out/testing__corpus__decks__one__a.pptx", "ok"),
            deck("roundtrip-out/testing__corpus__decks__one__b.pptx", "REPAIR"),
            deck("roundtrip-out/testing__corpus__decks__two__b.pptx", "REPAIR"),
            deck("testing/corpus/decks/one/b.pptx", "REPAIR"),
            deck("/abs/testing/corpus/decks/one/b.pptx", "ERROR"),
        ]
        opened = classify(decks, expected_repairs(SOURCES))
        self.assertEqual([d["result"] for d in decks], ["ok", EXPECTED_REPAIR, "REPAIR", EXPECTED_REPAIR, "ERROR"])
        self.assertEqual(decks[1]["expected_repair"], "units in mm")
        self.assertNotIn("expected_repair", decks[0])
        self.assertNotIn("expected_repair", decks[2])
        self.assertEqual(decks[4]["expected_repair"], "units in mm")
        self.assertEqual(opened, [])

    def test_an_expected_repair_that_did_not_happen_is_reported(self):
        decks = [deck("roundtrip-out/testing__corpus__decks__one__b.pptx", "ok")]
        self.assertEqual(classify(decks, expected_repairs(SOURCES)), [decks[0]["path"]])
        self.assertEqual(decks[0]["result"], "ok")


if __name__ == "__main__":
    unittest.main()
