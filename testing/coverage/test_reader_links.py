"""Tests reader_links.py: the marks it puts on the readers, the regions it reads from them, and
that a row a reader names is drawn only when the drawing stack uses what the reader made of it.
Run with `python3 -m unittest discover -s testing/coverage -p 'test_*.py'`."""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

import reader_links as links
import render_uses as r

READER = """\
use crate::model::*;

/// What a body reads as.
#[derive(Debug, Default)]
pub struct Read {
    pub vert: u8,
    pub(crate) line: u8,
    pub wrap: bool,
}

pub fn read(b: &Body) -> Read {
    let wrap = matches!(b.choice.first(), Some(FillChoice::Solid(_)));
    Read { vert: b.vert.unwrap_or(0), line: lift(b), wrap }
}

fn lift(b: &Body) -> u8 {
    b.ln.unwrap_or(0) // a comment naming { and "
}

impl Read {
    pub fn tall(&self) -> bool {
        self.line > 1
    }
}

impl Default for Body {
    fn default() -> Self {
        Self { vert: None, ln: None, choice: Vec::new() }
    }
}

pub fn cell(c: &Cell) -> u8 {
    c.vert.unwrap_or(0)
}
"""


class MaskTest(unittest.TestCase):
    def test_comments_strings_and_characters_are_blanked_and_lifetimes_kept(self):
        text = "a('{', \"}\\\"\", r#\"{\"#) // }\n/* { /* } */ */ <'a> b"
        masked = links.mask(text)
        self.assertEqual(len(masked), len(text))
        self.assertEqual([c for c in masked if c in "{}()"], ["(", ")"])
        self.assertIn("<'a>", masked)


class MarkTest(unittest.TestCase):
    def test_fields_and_reachable_functions_are_marked_with_their_place(self):
        text = links.mark_reader(READER, "src/reader.rs")
        for note in ("src/reader.rs:6|vert", "src/reader.rs:7|line", "src/reader.rs:8|wrap",
                     "src/reader.rs:11|read", "src/reader.rs:16|lift", "src/reader.rs:21|tall",
                     "src/reader.rs:32|cell"):
            self.assertIn(f'#[deprecated(note = "n|{note}")]', text)
        # A trait implementation's function is reached by no name.
        self.assertNotIn("|default", text)
        self.assertEqual(text.count("#[deprecated"), 7)

    def test_a_function_body_is_a_region_of_the_function(self):
        text = links.mark_reader(READER, "src/reader.rs")
        owners = {owner for _, _, owner in links.regions(text)}
        self.assertEqual(owners, {"src/reader.rs:11|read", "src/reader.rs:16|lift", "src/reader.rs:21|tall",
                                  "src/reader.rs:32|cell", "live"})

    def test_a_struct_literal_field_is_written_and_an_access_is_read(self):
        text = "Read { vert: b.vert.unwrap_or(0), line: f(a, b), wrap }; x.vert"
        masked = links.mask(text)
        at = text.index("vert")
        start, end = links.construction(masked, at)
        self.assertEqual(text[start:end].strip(), "b.vert.unwrap_or(0)")
        at = text.index("line")
        start, end = links.construction(masked, at)
        self.assertEqual(text[start:end].strip(), "f(a, b)")
        at = text.rindex("vert")
        self.assertIsNone(links.construction(masked, at))


TOY_SCHEMA = """\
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

#[ooxml(ct = "a:CT_Cell")]
pub struct Cell {
    #[ooxml(attr = "vert", required)]
    pub vert: Option<u8>,
}
"""


@unittest.skipUnless(shutil.which("rustc"), "needs rustc")
class CompilerTest(unittest.TestCase):
    """What the drawing stack uses of a reader decides which of the reader's rows are drawn."""

    def rows(self, draw):
        tagged = r.Tagged()
        schema = re.sub(r"^\s*#\[ooxml\(.*\)\]\n", "", r.mark_schema(TOY_SCHEMA, "a", tagged), flags=re.M)
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "src"))
            files = {"model.rs": "#![allow(deprecated)]\n" + schema,
                     "reader.rs": links.mark_reader(READER, "src/reader.rs"),
                     "draw.rs": "use crate::model::*;\nuse crate::reader::*;\n" + draw,
                     "lib.rs": "#![allow(dead_code)]\nmod model;\nmod reader;\nmod draw;\n"}
            for name, text in files.items():
                with open(os.path.join(d, "src", name), "w") as f:
                    f.write(text)
            done = subprocess.run(["rustc", "--edition", "2024", "--crate-type", "lib", "--error-format=json",
                                   "-W", "deprecated", "--out-dir", d, "src/lib.rs"],
                                  capture_output=True, text=True, cwd=d)
            self.assertNotIn('"level":"error"', done.stderr, done.stderr)
            lines = [json.dumps({"reason": "compiler-message", "message": json.loads(l)})
                     for l in done.stderr.splitlines() if l.startswith("{")]
            found = links.uses(lines, r.NOTE)
            drawn, read = links.live_notes(found, d, ["src/draw.rs"], ["src/reader.rs"])
        return r.rows_of(drawn, tagged), r.rows_of(read, tagged)

    def test_a_row_reaches_the_drawing_through_the_field_it_was_read_into(self):
        drawn, read = self.rows("pub fn f(b: &Body) -> u8 { read(b).vert }\n")
        self.assertEqual(drawn, {("a:CT_Body", "vert", "Attribute"), ("a:CT_Body", "a:solidFill", "Child")})
        self.assertEqual(read, {("a:CT_Body", "vert", "Attribute"), ("a:CT_Body", "a:ln", "Child"),
                                ("a:CT_Body", "a:solidFill", "Child"), ("a:CT_Cell", "vert", "Attribute")})

    def test_a_field_used_through_a_method_carries_the_function_that_made_it(self):
        drawn, _ = self.rows("pub fn f(b: &Body) -> bool { read(b).tall() }\n")
        self.assertEqual(drawn, {("a:CT_Body", "a:ln", "Child"), ("a:CT_Body", "a:solidFill", "Child")})

    def test_a_reader_the_drawing_never_reaches_draws_nothing(self):
        drawn, read = self.rows("pub fn f(b: &Body) -> u8 { b.vert.unwrap_or(0) }\n")
        self.assertEqual(drawn, {("a:CT_Body", "vert", "Attribute")})
        self.assertIn(("a:CT_Cell", "vert", "Attribute"), read)


if __name__ == "__main__":
    unittest.main()
