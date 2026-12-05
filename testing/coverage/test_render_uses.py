"""Tests render_uses.py: the marks it puts on the model's schema sources, how the compiler's
reports of their uses become rows, and that the compiler tells the uses apart as the method
needs. Run with `python3 -m unittest discover -s testing/coverage -p 'test_*.py'`."""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

import render_uses as r

SCHEMA = """\
use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Body")]
pub struct Body {
    #[ooxml(attr = "vert")]
    pub vert: Option<u8>,
    #[ooxml(child = "a:ln", required)]
    pub ln: Option<u8>,
    #[ooxml(choice, required)]
    pub choice: Vec<FillChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillChoice {
    #[ooxml(child = "a:solidFill")]
    Solid(u8),
    #[ooxml(child = "a:noFill")]
    None_,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Cell")]
pub struct Cell {
    #[ooxml(attr = "vert", required)]
    pub vert: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Other")]
pub struct Other {
    #[ooxml(choice)]
    pub choice: Option<Box<FillChoice>>,
}

typecore_ooxml::token_enum!(Wrap, "a:ST_Wrap", { Square => "square", None => "none" });
"""

ROWS = {
    ("a:CT_Body", "vert", "Attribute"), ("a:CT_Body", "a:ln", "Child"), ("a:CT_Cell", "vert", "Attribute"),
    ("a:CT_Body", "a:solidFill", "Child"), ("a:CT_Body", "a:noFill", "Child"),
    ("a:CT_Other", "a:solidFill", "Child"), ("a:CT_Other", "a:noFill", "Child"),
    ("a:ST_Wrap", "square", "Token"), ("a:ST_Wrap", "none", "Token")}


def marked(text=SCHEMA, module="a"):
    tagged = r.Tagged()
    return r.mark_tokens(r.mark_schema(text, module, tagged), tagged), tagged


class MarkTest(unittest.TestCase):
    def test_every_bound_field_and_variant_is_marked_with_its_row(self):
        text, tagged = marked()
        for note in ("f|a:CT_Body|vert|Attribute", "f|a:CT_Body|a:ln|Child", "f|a:CT_Cell|vert|Attribute",
                     "v|a::FillChoice|a:solidFill", "v|a::FillChoice|a:noFill",
                     "t|a:ST_Wrap|square", "t|a:ST_Wrap|none"):
            self.assertIn(f'#[deprecated(note = "{note}")]', text)
        self.assertRegex(text, r'#\[deprecated\(note = "f\|a:CT_Body\|vert\|Attribute"\)\]\n    pub vert')
        self.assertEqual(r.expand_variants(tagged), ROWS)

    def test_the_unknown_field_and_the_choice_fields_are_no_rows(self):
        text, _ = marked()
        self.assertEqual(text.count("#[deprecated"), 7)
        self.assertNotRegex(text, r"#\[deprecated[^\n]*\n    pub (unknown|choice)")

    def test_a_choice_variant_stands_for_its_row_under_every_owner_of_the_enum(self):
        _, tagged = marked()
        self.assertEqual(r.rows_of({"v|a::FillChoice|a:noFill"}, tagged),
                         {("a:CT_Body", "a:noFill", "Child"), ("a:CT_Other", "a:noFill", "Child")})

    def test_the_enum_of_a_choice_field_may_be_named_with_its_module(self):
        _, tagged = marked(SCHEMA.replace("Vec<FillChoice>", "Option<Box<b::FillChoice>>"))
        self.assertEqual(tagged.owners[("b", "FillChoice")], ["a:CT_Body"])

    def test_the_token_macro_must_still_read_as_this_script_expects(self):
        with open(r.source_path(r.ROOT, "typecore/crates/typecore-ooxml/src/lib.rs"), encoding="utf-8") as f:
            patched = r.accept_marks(f.read())
        self.assertIn("$(#[$mark:meta])* $variant:ident => $token:literal", patched)
        with self.assertRaisesRegex(ValueError, "no longer reads"):
            r.accept_marks("macro_rules! token_enum { () => {} }")


class UsesTest(unittest.TestCase):
    def message(self, note, file, code="deprecated", expansion=None):
        span = {"file_name": file, "is_primary": True}
        if expansion:
            span["expansion"] = {"span": {"file_name": expansion, "is_primary": True}}
        return json.dumps({"reason": "compiler-message", "message": {
            "code": {"code": code}, "message": f"use of deprecated field `m::T::f`: {note}", "spans": [span]}})

    def test_only_deprecated_uses_in_the_roots_count(self):
        lines = [self.message("f|a:CT_X|x|Attribute", "crates/render/src/a.rs"),
                 self.message("f|a:CT_X|y|Attribute", "crates/model/src/writer.rs"),
                 self.message("f|a:CT_X|z|Attribute", "crates/render/src/a.rs", code="unused_variables"),
                 "not json", json.dumps({"reason": "compiler-artifact"})]
        self.assertEqual(r.used_notes(lines, ["crates/render/src"]), {"f|a:CT_X|x|Attribute"})

    def test_a_directory_name_is_not_a_prefix_of_a_longer_name(self):
        lines = [self.message("f|a:CT_X|x|Attribute", "crates/render/src2/a.rs")]
        self.assertEqual(r.used_notes(lines, ["crates/render/src"]), set())

    def test_a_file_root_counts_that_file_alone(self):
        lines = [self.message("f|a:CT_X|x|Attribute", "crates/doc/src/faces.rs"),
                 self.message("f|a:CT_X|y|Attribute", "crates/doc/src/faces.rs.orig"),
                 self.message("f|a:CT_X|z|Attribute", "crates/doc/src/other.rs")]
        self.assertEqual(r.used_notes(lines, ["crates/doc/src/faces.rs"]), {"f|a:CT_X|x|Attribute"})

    def test_a_use_inside_a_macro_belongs_to_the_file_that_called_it(self):
        lines = [self.message("f|a:CT_X|x|Attribute", "crates/model/src/macros.rs", expansion="crates/render/src/a.rs"),
                 self.message("f|a:CT_X|y|Attribute", "crates/render/src/a.rs", expansion="crates/model/src/b.rs")]
        self.assertEqual(r.used_notes(lines, ["crates/render/src"]), {"f|a:CT_X|x|Attribute"})


TOY = """\
macro_rules! token_enum_toy {
    ($name:ident, $st:literal, { $($(#[$m:meta])* $v:ident => $t:literal),+ }) => {
        pub enum $name { $($(#[$m])* $v,)+ }
    };
}
pub(crate) use token_enum_toy;
mod typecore_ooxml { pub(crate) use super::token_enum_toy as token_enum; }

#[derive(Default)]
#[ooxml(ct = "a:CT_Body")]
pub struct Body {
    #[ooxml(attr = "vert")]
    pub vert: Option<u8>,
    #[ooxml(child = "a:ln", required)]
    pub ln: Option<u8>,
    #[ooxml(choice, required)]
    pub choice: Vec<FillChoice>,
}

#[ooxml(choice)]
pub enum FillChoice {
    #[ooxml(child = "a:solidFill")]
    Solid(u8),
    #[ooxml(child = "a:noFill")]
    None_,
}

#[derive(Default)]
#[ooxml(ct = "a:CT_Cell")]
pub struct Cell {
    #[ooxml(attr = "vert", required)]
    pub vert: Option<u8>,
}

typecore_ooxml::token_enum!(Wrap, "a:ST_Wrap", { Square => "square", None => "none" });
"""


@unittest.skipUnless(shutil.which("rustc"), "needs rustc")
class CompilerTest(unittest.TestCase):
    """The premise of the method: the compiler tells two fields of one name apart and sees every
    way of naming a field or a variant."""

    def uses(self, consumer):
        text, tagged = marked(TOY)
        model = re.sub(r"^\s*#\[ooxml\(.*\)\]\n", "", text, flags=re.M)
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "src"))
            with open(os.path.join(d, "src", "model.rs"), "w") as f:
                f.write("#![allow(deprecated)]\n" + model)
            with open(os.path.join(d, "src", "lib.rs"), "w") as f:
                f.write("mod model;\nuse model::*;\n" + consumer)
            done = subprocess.run(["rustc", "--edition", "2024", "--crate-type", "lib", "--error-format=json", "-W", "deprecated",
                                   "--out-dir", d, "src/lib.rs"], capture_output=True, text=True, cwd=d)
            self.assertNotIn('"level":"error"', done.stderr, done.stderr)
            lines = [json.dumps({"reason": "compiler-message", "message": json.loads(l)})
                     for l in done.stderr.splitlines() if l.startswith("{")]
        return r.rows_of(r.used_notes(lines, ["src"]), tagged)

    def test_two_fields_of_one_name_are_told_apart(self):
        self.assertEqual(self.uses("pub fn f(c: &Cell) -> u8 { c.vert.unwrap_or(0) }\n"),
                         {("a:CT_Cell", "vert", "Attribute")})

    def test_a_pattern_a_match_and_a_variant_are_uses(self):
        rows = self.uses("pub fn f(b: &Body, w: &Wrap) -> u8 {\n"
                         "    let Body { ln, .. } = b;\n"
                         "    let _ = ln;\n"
                         "    match (b.choice.first(), w) { (Some(FillChoice::Solid(v)), Wrap::Square) => *v, _ => 0 }\n}\n")
        self.assertEqual(rows, {("a:CT_Body", "a:ln", "Child"), ("a:CT_Body", "a:solidFill", "Child"),
                                ("a:ST_Wrap", "square", "Token")})

    def test_what_nothing_names_is_not_a_use(self):
        self.assertEqual(self.uses("pub fn f(b: &Body) -> usize { b.choice.len() }\n"), set())


class RootsTest(unittest.TestCase):
    """The drawn roots are the drawing stack's; the model's readers are listed apart."""

    CONFIG = {"schema_dirs": ["typecore/crates/typecore-model/src/schema", "crates/typeslides-model/src/schema"],
              "drawn_roots": ["crates/typeslides-render/src", "crates/typeslides-doc/src/layout/deck_faces.rs"],
              "reader_roots": ["typecore/crates/typecore-model/src/resolve", "crates/typeslides-model/src/resolve",
                               "crates/typeslides-model/src/canvas.rs"]}

    def test_the_committed_drawn_roots_hold_no_reader(self):
        with open(os.path.join(os.path.dirname(os.path.abspath(r.__file__)), "render.json")) as f:
            config = json.load(f)
        r.check_roots(config)
        self.assertTrue(config["reader_roots"])

    def test_a_reader_root_among_the_drawn_roots_fails(self):
        for root in ("crates/typeslides-model/src/resolve", "crates/typeslides-model/src/canvas.rs",
                     "typecore/crates/typecore-model/src/chart", "crates/typeslides-model/src",
                     "typecore/crates/typecore-model/src", "typecore/crates/typecore-model/src/resolve/color"):
            config = dict(self.CONFIG, drawn_roots=self.CONFIG["drawn_roots"] + [root])
            with self.assertRaisesRegex(ValueError, "holds the model's readers"):
                r.check_roots(config)

    def test_a_drawing_crate_beside_the_model_passes(self):
        r.check_roots(dict(self.CONFIG, drawn_roots=self.CONFIG["drawn_roots"] + ["crates/typeslides-model2/src"]))


if __name__ == "__main__":
    unittest.main()
