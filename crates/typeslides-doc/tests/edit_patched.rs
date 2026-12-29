//! A build that follows an edit goes on from the last build: it builds, checks, lints, lays out
//! and hashes the slides the edit wrote and meets no other, equals the full build whatever the
//! edit wrote, and leaves the whole deck to be built where an edit reaches further.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;

use typecore_doc::{Built, Changed, Files};
use typecore_font::AppFonts;
use typeslides_doc::steps::step;
use typeslides_doc::{Code, Diagnostic, ENTRY, Memo, build, read_folder};

/// Where a shape stands that no other one covers.
const FRAME: &str = r#"frame={{ x: "2cm", y: "12cm", width: "8cm", height: "3cm" }}"#;

/// The quarterly deck's master with a layout of a title alone beside its own, its theme and its
/// media, without its slides and deck module.
fn base() -> Files {
    let deck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files: Files = read_folder(&deck)
        .expect("the quarterly deck reads")
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    edit(
        &mut files,
        MASTER,
        "    </Master>",
        "      <Layout id=\"title\" name=\"Title Only\" type=\"titleOnly\">\n        <Shape key=\"title\" placeholder={{ type: \"title\" }} />\n      </Layout>\n    </Master>",
    );
    files
}

/// The deck module that places `calls` after the master, with `imports` beside its own.
fn entry(imports: &str, calls: &str) -> Vec<u8> {
    format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    )
    .into_bytes()
}

/// `files` with `from` replaced by `to` in `path`, once.
pub fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

pub fn changed(paths: &[&str]) -> Changed {
    let paths = paths.iter().map(|path| (*path).to_string());
    Changed::Files(paths.collect::<BTreeSet<_>>())
}

pub fn first(files: &Files, fonts: &Arc<AppFonts>) -> Memo {
    let mut memo = Memo::default();
    memo.build(files, ENTRY, Some(fonts), &Changed::All)
        .expect("the deck builds");
    memo
}

/// Whether `built` is the full build of `files`, provenance and findings included.
fn is_the_full_build(built: &Built, files: &Files, fonts: &Arc<AppFonts>) -> bool {
    *built == build(files, ENTRY, Some(fonts)).expect("the full build succeeds")
}

/// A deck of `count` slides: the middle one a module of its own, every other one a call of one
/// module's component, all in one list or in sections of fifty.
pub fn many(count: usize, sections: bool) -> Files {
    let mut files = base();
    files.insert(
        "slides/plain.tsx".into(),
        br#"import { Slide, Title } from "@typeslides/components";

export default function Plain(props) {
  return (
    <Slide layout="title-content" key={`p${props.n}`}>
      <Title>Slide {props.n}</Title>
    </Slide>
  );
}
"#
        .to_vec(),
    );
    files.insert(
        EDITED.into(),
        br#"import { Box, P, Placeholder, Shape, Slide, Title } from "@typeslides/components";

export default function Edited() {
  return (
    <Slide layout="title-content" key="edited">
      <Title>Edited</Title>
      <Placeholder key="body" type="body" idx={1}>
        <P>One typed letter</P>
      </Placeholder>
      <Box display="flex" gap="8pt" padding="1cm">
        <Shape key="words" geometry="rect"><P>Words in a box</P></Shape>
      </Box>
    </Slide>
  );
}
"#
        .to_vec(),
    );
    let middle = count / 2;
    let call = |n: usize| match n == middle {
        true => "    <Edited />\n".to_string(),
        false => format!("    <Plain n={{{n}}} />\n"),
    };
    let mut calls = String::new();
    for n in 0..count {
        if sections && n % 50 == 0 {
            calls.push_str(&format!("    <Section name=\"Part {}\">\n", n / 50));
        }
        calls.push_str(&call(n));
        if sections && (n % 50 == 49 || n + 1 == count) {
            calls.push_str("    </Section>\n");
        }
    }
    let imports =
        "import Edited from \"./slides/edited\";\nimport Plain from \"./slides/plain\";\n";
    files.insert(ENTRY.into(), entry(imports, &calls));
    files
}

/// The module of the deck's master.
const MASTER: &str = "masters/corporate.tsx";

/// The module of the slide in the middle of [`many`].
pub const EDITED: &str = "slides/edited.tsx";

/// One typed letter looks at the slide it wrote and at no other, at 20 slides and at 2000, in
/// one list and in sections; and builds, expands, walks, lints, lays out and hashes that slide
/// alone.
#[test]
fn one_letter_meets_the_slide_it_wrote_alone_at_20_slides_and_at_2000() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        for count in [20, 2000] {
            let mut files = many(count, sections);
            let mut memo = first(&files, &fonts);
            for letter in ["letters", "letterss"] {
                let before = common::counts(&memo);
                edit(&mut files, EDITED, "One typed letter", "One typed letters");
                memo.build(&files, ENTRY, Some(&fonts), &changed(&[EDITED]))
                    .expect("the edited deck builds");
                let after = common::counts(&memo);
                let what = format!("{count} slides, sections {sections}, {letter}");
                let of = |a: u64, b: u64| b - a;
                let ((core, own), (core_now, own_now)) = (before, after);
                assert_eq!(of(own.builds_patched, own_now.builds_patched), 1, "{what}");
                let met = [
                    of(own.slides_visited, own_now.slides_visited),
                    of(own.subtrees_expanded, own_now.subtrees_expanded),
                    of(own.subtrees_walked, own_now.subtrees_walked),
                    of(own.subtrees_linted, own_now.subtrees_linted),
                    of(own.modules_linted, own_now.modules_linted),
                    of(core.parts.parts_built, core_now.parts.parts_built),
                    of(core.parts.parts_laid_out, core_now.parts.parts_laid_out),
                    of(core.parts.parts_hashed, core_now.parts.parts_hashed),
                ];
                assert_eq!(met, [1; 8], "{what}");
                assert_eq!(
                    of(core.parts.parts_reused, core_now.parts.parts_reused),
                    count as u64 - 1,
                    "{what}"
                );
            }
            if count == 20 {
                let built = memo.kept().expect("the last build is kept");
                assert!(is_the_full_build(built, &files, &fonts), "{sections}");
            }
        }
    }
}

/// A master's frame moved builds the master and no slide, at 20 slides and at 2000: the one slide
/// a plan lays out is laid out and hashed again, and no other is met.
#[test]
fn an_edit_of_a_master_meets_the_laid_out_slide_alone_at_20_slides_and_at_2000() {
    let fonts = common::app_fonts();
    for count in [20, 2000] {
        let mut files = many(count, false);
        let mut memo = first(&files, &fonts);
        for (from, to) in [("y: \"0.76cm\"", "y: \"0.86cm\""), ("40pt", "36pt")] {
            let ((core, own), what) = (common::counts(&memo), format!("{count} slides, {to}"));
            edit(&mut files, MASTER, from, to);
            memo.build(&files, ENTRY, Some(&fonts), &changed(&[MASTER]))
                .expect("the edited deck builds");
            let (core_now, own_now) = common::counts(&memo);
            assert_eq!(own_now.builds_patched - own.builds_patched, 1, "{what}");
            assert_eq!(own_now.masters_built - own.masters_built, 1, "{what}");
            let met = [
                own_now.slides_visited - own.slides_visited,
                core_now.parts.parts_built - core.parts.parts_built,
                core_now.parts.parts_laid_out - core.parts.parts_laid_out,
                core_now.parts.parts_hashed - core.parts.parts_hashed,
            ];
            assert_eq!(met, [0, 0, 1, 1], "{what}");
        }
        if count == 20 {
            let built = memo.kept().expect("the last build is kept");
            assert!(is_the_full_build(built, &files, &fonts));
        }
    }
}

/// The modules of a deck whose slides hold what a deck numbers, pairs or shows across slides:
/// charts, diagrams, comments of both kinds, morph names, notes, footnotes, a title another
/// slide shows, shapes a box places, a path in units of its own and a family no face answers.
fn slides() -> Vec<(&'static str, String)> {
    let slide = |name: &str, imports: &str, props: &str, title: &str, body: &str| {
        format!(
            "import {{ P, Placeholder, R, Shape, Slide, Title{imports} }} from \"@typeslides/components\";\n\n\
             export default function {name}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"{}\"{props}>\n      <Title>{title}</Title>\n{body}    </Slide>\n  );\n}}\n",
            name.to_lowercase()
        )
    };
    let chart = |values: &str| {
        format!(
            r#"      <BarChart key="chart" frame={{{{ x: "2cm", y: "10cm", width: "10cm", height: "6cm" }}}}
        categories={{["a", "b"]}} series={{[{{ name: "Sales", values: [{values}] }}]}} />
"#
        )
    };
    vec![
        (
            "Opening",
            slide(
                "Opening",
                "",
                "",
                "Opening",
                "      <Placeholder key=\"body\" type=\"body\" idx={1}>\n        <P>First point</P>\n        <P>Second point</P>\n      </Placeholder>\n",
            ),
        ),
        (
            "Sales",
            slide("Sales", ", BarChart", "", "Sales", &chart("1, 2")),
        ),
        (
            "Steps",
            slide(
                "Steps",
                ", SmartArt",
                "",
                "Steps",
                "      <SmartArt key=\"steps\" frame={{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"8cm\" }} layout=\"process\" items={[\"One\", \"Two\"]} />\n",
            ),
        ),
        (
            "Remarks",
            slide(
                "Remarks",
                ", Comment",
                "",
                "Remarks",
                "      <Comment key=\"modern\" author=\"Ada\" initials=\"A\" created=\"2026-10-01T09:00:00.000\" pos={{ x: \"20cm\", y: \"5cm\" }}>\n        A remark\n      </Comment>\n      <LegacyComment author=\"Ben\" created=\"2026-09-29T15:00:00.000\" pos={{ x: 20, y: 20 }}>\n        An older remark\n      </LegacyComment>\n",
            )
            // The older comment is written in an imported module alone.
            .replacen("import {", "// typecore: imported\nimport {", 1)
            .replacen(
                "\n\nexport",
                "\nimport { LegacyComment } from \"@typeslides/components/preserved\";\n\nexport",
                1,
            ),
        ),
        (
            "Rows",
            slide(
                "Rows",
                ", Box",
                "",
                "Rows",
                "      <Box display=\"flex\" gap=\"8pt\" padding=\"1cm\">\n        <Shape key=\"one\" geometry=\"rect\"><P>One row</P></Shape>\n        <Shape key=\"two\" geometry=\"rect\"><P>Another</P></Shape>\n      </Box>\n",
            ),
        ),
        (
            "Before",
            slide(
                "Before",
                "",
                "",
                "Before",
                &format!("      <Shape key=\"box\" {FRAME} geometry=\"rect\" morph=\"box\" />\n"),
            ),
        ),
        (
            "After",
            slide(
                "After",
                "",
                " transition={{ spd: \"slow\", morph: { option: \"byObject\" } }}",
                "After",
                &format!(
                    "      <Shape key=\"box\" {FRAME} geometry=\"ellipse\" morph=\"box\" />\n"
                ),
            ),
        ),
        (
            "Sources",
            slide(
                "Sources",
                ", Footnote, Footnotes, Notes, TextBox",
                "",
                "Sources",
                "      <TextBox key=\"text\" frame={{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"2cm\" }}>A claim<Footnote id=\"one\">A source</Footnote></TextBox>\n      <Footnotes key=\"list\" frame={{ x: \"2cm\", y: \"16cm\", width: \"20cm\", height: \"2cm\" }} size=\"10pt\" />\n      <Notes><P>Say it slowly</P></Notes>\n",
            ),
        ),
        (
            "Index",
            slide(
                "Index",
                ", SlideRef, TextBox",
                "",
                "Index",
                "      <TextBox key=\"text\" frame={{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"2cm\" }}>See <SlideRef key=\"ref\" to=\"sales\" format=\"{n} {title}\" /></TextBox>\n",
            ),
        ),
        (
            "Loose",
            slide(
                "Loose",
                "",
                "",
                "Loose",
                "      <Shape key=\"box\" frame={{ x: \"2cm\", y: \"12cm\", width: \"8cm\", height: \"3cm\" }} geometry={{ paths: [{ width: 100, height: 50, d: \"M 0 50 L 100 0 L 100 50 Z\" }] }}>\n        <P><R font={{ latin: \"Nonesuch Display\" }}>Words</R></P>\n      </Shape>\n",
            ),
        ),
        (
            "Totals",
            slide("Totals", ", BarChart", "", "Totals", &chart("3, 4")),
        ),
    ]
}

/// The path of the module of the slide `name`.
fn module(name: &str) -> String {
    format!("slides/{}.tsx", name.to_lowercase())
}

/// The deck of [`slides`], in two sections or in one list.
fn deck(sections: bool) -> Files {
    let mut files = base();
    let (mut imports, mut calls) = (String::new(), String::new());
    let slides = slides();
    let half = slides.len() / 2;
    for (at, (name, text)) in slides.into_iter().enumerate() {
        if sections && (at == 0 || at == half) {
            if at > 0 {
                calls.push_str("    </Section>\n");
            }
            calls.push_str(&format!("    <Section name=\"Part {at}\">\n"));
        }
        imports.push_str(&format!(
            "import {name} from \"./{}\";\n",
            module(name).trim_end_matches(".tsx")
        ));
        calls.push_str(&format!("    <{name} />\n"));
        files.insert(module(name), text.into_bytes());
    }
    if sections {
        calls.push_str("    </Section>\n");
    }
    files.insert(ENTRY.into(), entry(&imports, &calls));
    files
}

/// Whether a build follows an edit, or builds the whole deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Patch,
    Whole,
}

/// One edit: what it does, the slide's module it writes, the text replaced and the text put in
/// its place, and how its build is made.
type Edit = (&'static str, &'static str, &'static str, &'static str, By);

/// Edits of the deck of [`slides`] in turn, each beside the way its build is made.
const EDITS: &[Edit] = &[
    (
        "a letter",
        "Opening",
        "First point",
        "First points",
        By::Patch,
    ),
    (
        "a letter taken back",
        "Opening",
        "First points",
        "First point",
        By::Patch,
    ),
    (
        "a title nobody shows",
        "Opening",
        "<Title>Opening",
        "<Title>Openings",
        By::Patch,
    ),
    (
        "a title another slide shows",
        "Sales",
        "<Title>Sales",
        "<Title>Selling",
        By::Whole,
    ),
    ("a chart's value", "Sales", "[1, 2]", "[1, 25]", By::Patch),
    (
        "a chart after another",
        "Totals",
        "[3, 4]",
        "[3, 45]",
        By::Patch,
    ),
    (
        "a chart added",
        "Opening",
        "      <Placeholder key=\"body\"",
        "      <BarChart key=\"chart\" frame={{ x: \"20cm\", y: \"10cm\", width: \"10cm\", height: \"6cm\" }} categories={[\"a\"]} series={[{ name: \"s\", values: [1] }]} />\n      <Placeholder key=\"body\"",
        By::Whole,
    ),
    (
        "a letter beside the chart",
        "Opening",
        "First point",
        "First points",
        By::Patch,
    ),
    (
        "a chart it renumbered",
        "Sales",
        "[1, 25]",
        "[1, 26]",
        By::Patch,
    ),
    (
        "a diagram's text",
        "Steps",
        "\"Two\"",
        "\"Two again\"",
        By::Patch,
    ),
    (
        "a diagram's item",
        "Steps",
        "\"Two again\"",
        "\"Two\", \"Three\"",
        By::Patch,
    ),
    (
        "a letter beside a diagram",
        "Steps",
        "<Title>Steps",
        "<Title>Step",
        By::Patch,
    ),
    (
        "a comment's text",
        "Remarks",
        "A remark",
        "A longer remark",
        By::Patch,
    ),
    (
        "an older comment's text",
        "Remarks",
        "An older remark",
        "An old remark",
        By::Patch,
    ),
    (
        "a comment's author",
        "Remarks",
        "author=\"Ada\"",
        "author=\"Eve\"",
        By::Whole,
    ),
    (
        "a comment's text taken back",
        "Remarks",
        "A longer remark",
        "A remark",
        By::Patch,
    ),
    (
        "a letter in a box",
        "Rows",
        "One row",
        "One longer row",
        By::Patch,
    ),
    (
        "the gap of a box",
        "Rows",
        "gap=\"8pt\"",
        "gap=\"12pt\"",
        By::Patch,
    ),
    (
        "a shape a box places",
        "Rows",
        "        <Shape key=\"two\"",
        "        <Shape key=\"between\" geometry=\"ellipse\"><P>Between</P></Shape>\n        <Shape key=\"two\"",
        By::Patch,
    ),
    (
        "a letter beside a box",
        "Rows",
        "<Title>Rows",
        "<Title>Row",
        By::Patch,
    ),
    (
        "a morph's name unpaired",
        "Before",
        "morph=\"box\"",
        "morph=\"other\"",
        By::Whole,
    ),
    (
        "another name unpaired",
        "Before",
        "morph=\"other\"",
        "morph=\"third\"",
        By::Patch,
    ),
    (
        "a morph's name paired",
        "Before",
        "morph=\"third\"",
        "morph=\"box\"",
        By::Patch,
    ),
    (
        "a letter beside a morph",
        "After",
        "<Title>After",
        "<Title>Afters",
        By::Patch,
    ),
    (
        "a morph taken out",
        "After",
        "option: \"byObject\"",
        "option: \"byWord\"",
        By::Patch,
    ),
    (
        "the notes",
        "Sources",
        "Say it slowly",
        "Say it fast",
        By::Patch,
    ),
    (
        "a letter beside a footnote",
        "Sources",
        "A claim",
        "A claims",
        By::Patch,
    ),
    (
        "a footnote's text",
        "Sources",
        "A source",
        "A better source",
        By::Whole,
    ),
    (
        "a letter beside a reference",
        "Index",
        ">See ",
        ">Read ",
        By::Patch,
    ),
    (
        "a number stated",
        "Loose",
        "width: 100",
        "width: 110",
        By::Patch,
    ),
    (
        "words in a family no face answers",
        "Loose",
        "Words",
        "Word",
        By::Patch,
    ),
    (
        "a length",
        "Loose",
        "width: \"8cm\"",
        "width: \"9cm\"",
        By::Patch,
    ),
    (
        "another family",
        "Loose",
        "Nonesuch Display",
        "Nonesuch Text",
        By::Patch,
    ),
    ("a letter in it", "Loose", "Word<", "Words<", By::Patch),
    (
        "a shape added",
        "Loose",
        "      <Title>Loose</Title>\n",
        "      <Title>Loose</Title>\n      <Shape key=\"new\" geometry=\"ellipse\" frame={{ x: \"12cm\", y: \"12cm\", width: \"2cm\", height: \"2cm\" }} />\n",
        By::Patch,
    ),
    (
        "the shape moved",
        "Loose",
        "x: \"12cm\"",
        "x: \"13cm\"",
        By::Patch,
    ),
    (
        "the slide's layout",
        "Loose",
        "layout=\"title-content\"",
        "layout=\"title\"",
        By::Patch,
    ),
    (
        "the slide hidden",
        "Loose",
        "key=\"loose\"",
        "key=\"loose\" hidden",
        By::Whole,
    ),
    (
        "a letter in a hidden slide",
        "Loose",
        "Words<",
        "Word<",
        By::Patch,
    ),
    (
        "a slide's key",
        "Loose",
        "key=\"loose\"",
        "key=\"looser\"",
        By::Whole,
    ),
    ("a letter in it", "Loose", "Word<", "Words<", By::Patch),
];

/// Every kind of edit of a slide, in one list and in sections, builds as the full build does,
/// each by a build that follows it or, where it reaches other slides, by one of the whole deck,
/// after which the next edit is followed again.
#[test]
fn every_kind_of_edit_builds_as_the_full_build() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let mut files = deck(sections);
        let mut memo = first(&files, &fonts);
        let mut made = Vec::new();
        for (what, slide, from, to, _) in EDITS {
            let path = module(slide);
            edit(&mut files, &path, from, to);
            if to.contains("BarChart") {
                edit(&mut files, &path, "import { P,", "import { BarChart, P,");
            }
            let before = common::slides_work(&memo).builds_patched;
            let built = memo
                .build(&files, ENTRY, Some(&fonts), &changed(&[&path]))
                .unwrap_or_else(|e| panic!("{what}, sections {sections}: {e:?}"));
            assert!(
                is_the_full_build(&built, &files, &fonts),
                "{what}, sections {sections}: the build differs from the full build"
            );
            made.push(match common::slides_work(&memo).builds_patched - before {
                0 => By::Whole,
                _ => By::Patch,
            });
        }
        let differ: Vec<_> = EDITS
            .iter()
            .zip(&made)
            .filter(|((.., by), made)| by != *made)
            .map(|((what, ..), made)| (what, made))
            .collect();
        assert!(differ.is_empty(), "sections {sections}: {differ:?}");
    }
}

/// The edits of the master, one after another: what each is, the text it takes out and the one it
/// puts in, and which build it is followed by.
const MASTER_EDITS: [(&str, &str, &str, By); 10] = [
    (
        "its title moved",
        "y: \"0.76cm\"",
        "y: \"0.86cm\"",
        By::Patch,
    ),
    (
        "its body narrower",
        "width: \"31.33cm\", height: \"12.6cm\"",
        "width: \"21.33cm\", height: \"12.6cm\"",
        By::Patch,
    ),
    ("the size of its titles", "40pt", "36pt", By::Patch),
    (
        "a shape added",
        "      <Shape key=\"date\"",
        "      <Shape key=\"mark\" geometry=\"rect\" frame={{ x: \"1cm\", y: \"1cm\", width: \"1cm\", height: \"1cm\" }} />\n      <Shape key=\"date\"",
        By::Patch,
    ),
    (
        "the shape moved",
        "x: \"1cm\", y: \"1cm\"",
        "x: \"2cm\", y: \"1cm\"",
        By::Patch,
    ),
    ("a blank line", "      <Theme", "\n      <Theme", By::Patch),
    (
        "its color map",
        "<Master id=\"corporate\"",
        "<Master id=\"corporate\" clrMap={{ bg1: \"lt1\", tx1: \"dk1\", bg2: \"lt2\", tx2: \"dk2\", accent1: \"accent2\", accent2: \"accent1\", accent3: \"accent3\", accent4: \"accent4\", accent5: \"accent5\", accent6: \"accent6\", hlink: \"hlink\", folHlink: \"folHlink\" }}",
        By::Whole,
    ),
    (
        "the name of a layout",
        "제목 및 내용",
        "제목과 내용",
        By::Whole,
    ),
    (
        "a layout more",
        "    </Master>",
        "      <Layout id=\"bare\" name=\"Bare\" type=\"blank\" />\n    </Master>",
        By::Whole,
    ),
    (
        "its title moved back",
        "y: \"0.86cm\"",
        "y: \"0.76cm\"",
        By::Patch,
    ),
];

/// Every edit of a master builds as the full build does, the slides that inherit from it laid out
/// again, by a build that follows it unless it reaches a slide layout; with a slide edited beside
/// it as well, and after it.
#[test]
fn an_edit_of_a_master_builds_as_the_full_build() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let mut files = deck(sections);
        let mut memo = first(&files, &fonts);
        let opening = module("Opening");
        for (at, (what, from, to, by)) in MASTER_EDITS.into_iter().enumerate() {
            edit(&mut files, MASTER, from, to);
            let mut paths = vec![MASTER];
            // Every other edit writes a slide too.
            if at % 2 == 1 {
                edit(&mut files, &opening, "First point", "First points");
                paths.push(&opening);
            }
            let before = common::slides_work(&memo).builds_patched;
            let built = memo
                .build(&files, ENTRY, Some(&fonts), &changed(&paths))
                .unwrap_or_else(|e| panic!("{what}, sections {sections}: {e:?}"));
            assert!(
                is_the_full_build(&built, &files, &fonts),
                "{what}, sections {sections}: the build differs from the full build"
            );
            let patched = common::slides_work(&memo).builds_patched - before;
            assert_eq!(
                patched,
                u64::from(by == By::Patch),
                "{what}, sections {sections}"
            );
            edit(&mut files, &opening, "First point", "First pointy");
            let built = memo
                .build(&files, ENTRY, Some(&fonts), &changed(&[&opening]))
                .expect("a letter after it builds");
            assert!(
                is_the_full_build(&built, &files, &fonts),
                "a letter after {what}"
            );
        }
    }
}

/// An edit of two slides at once and of a component several slides call is followed; one of a
/// value a component writes builds the whole deck. Each build is the full build.
#[test]
fn an_edit_of_several_slides_builds_as_the_full_build() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let mut files = deck(sections);
        files.insert(
            "parts/foot.tsx".into(),
            b"import { P, R, Shape } from \"@typeslides/components\";\nimport { words } from \"./words\";\n\nexport default function Foot() {\n  return (\n    <Shape key=\"foot\" geometry=\"rect\" frame={{ x: \"2cm\", y: \"17cm\", width: \"20cm\", height: \"1cm\" }}>\n      <P><R>{words}</R></P>\n    </Shape>\n  );\n}\n"
                .to_vec(),
        );
        files.insert(
            "parts/words.ts".into(),
            b"export const words = \"Foot\";\n".to_vec(),
        );
        for name in ["Opening", "Steps", "Totals"] {
            let path = module(name);
            edit(
                &mut files,
                &path,
                "    </Slide>",
                "      <Foot />\n    </Slide>",
            );
            edit(
                &mut files,
                &path,
                "\n\nexport",
                "\nimport Foot from \"../parts/foot\";\n\nexport",
            );
        }
        let mut memo = first(&files, &fonts);
        // `slides`: how many a build that follows the edit visits; none builds the whole deck.
        let mut build_edited = |files: &Files, paths: &[&str], slides: Option<u64>| {
            let before = common::slides_work(&memo);
            let built = memo
                .build(files, ENTRY, Some(&fonts), &changed(paths))
                .expect("the edited deck builds");
            assert!(is_the_full_build(&built, files, &fonts), "{paths:?}");
            let after = common::slides_work(&memo);
            let patched = after.builds_patched - before.builds_patched;
            assert_eq!(patched, u64::from(slides.is_some()), "{paths:?}");
            if let Some(slides) = slides {
                let visited = after.slides_visited - before.slides_visited;
                assert_eq!(visited, slides, "{paths:?}, sections {sections}");
            }
        };
        let (opening, totals) = (module("Opening"), module("Totals"));
        edit(&mut files, &opening, "First point", "First points");
        edit(&mut files, &totals, "<Title>Totals", "<Title>Total");
        build_edited(&files, &[&opening, &totals], Some(2));
        edit(&mut files, "parts/foot.tsx", "y: \"17cm\"", "y: \"16cm\"");
        build_edited(&files, &["parts/foot.tsx"], Some(3));
        edit(&mut files, "parts/words.ts", "Foot", "Feet");
        build_edited(&files, &["parts/words.ts"], None);
        edit(&mut files, &opening, "First points", "First point");
        build_edited(&files, &[&opening], Some(1));
    }
}

/// A deck that refers to a slide it does not have is built with that error: a letter in another
/// slide is followed and leaves the error where it stood, and one that mends the reference builds
/// the whole deck.
#[test]
fn an_edit_beside_a_reference_to_no_slide_builds_as_the_full_build() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let mut files = deck(sections);
        let referring = module(
            slides()
                .iter()
                .find(|(_, text)| text.contains("to=\"sales\""))
                .map(|(name, _)| name)
                .expect("a slide refers to another"),
        );
        edit(&mut files, &referring, "to=\"sales\"", "to=\"none\"");
        let mut memo = first(&files, &fonts);
        let opening = module("Opening");
        for (path, from, to, followed) in [
            (&opening, "First point", "First points", 1),
            (&referring, "to=\"none\"", "to=\"sales\"", 0),
            (&opening, "First points", "First point", 1),
        ] {
            edit(&mut files, path, from, to);
            let before = common::slides_work(&memo).builds_patched;
            let built = memo
                .build(&files, ENTRY, Some(&fonts), &changed(&[path]))
                .expect("the edited deck builds");
            assert!(is_the_full_build(&built, &files, &fonts), "{to}");
            let dangling = |d: &Arc<Diagnostic>| d.code == Code::ReferenceDangling;
            let stands = files[&referring].windows(9).any(|w| w == b"to=\"none\"");
            assert_eq!(built.diagnostics.iter().any(dangling), stands, "{to}");
            let patched = common::slides_work(&memo).builds_patched - before;
            assert_eq!(patched, followed, "{to}, sections {sections}");
        }
    }
}

/// A build that follows an edit, dropped after any of its steps, leaves the memo building the
/// next edit as the full build does, and the edit after that is followed again.
#[test]
fn a_followed_build_dropped_between_two_steps_leaves_the_next_edit_to_the_whole_deck() {
    let fonts = common::app_fonts();
    let mut files = deck(true);
    let mut memo = first(&files, &fonts);
    let (opening, steps) = (module("Opening"), module("Steps"));
    let mut dropped = 0;
    for cut in 1.. {
        let word = |n: usize| format!("Point {n}<");
        let text = String::from_utf8(files[&opening].clone()).unwrap();
        let from = text.find("<P>").expect("the body has a paragraph") + "<P>".len();
        let to = text[from..].find('<').expect("the paragraph closes") + from + 1;
        let was = text[from..to].to_string();
        edit(&mut files, &opening, &was, &word(2 * cut));
        let ended = {
            let edited = changed(&[&opening]);
            let mut build = pin!(memo.build_stepping(&files, ENTRY, Some(&fonts), &edited));
            (0..cut).any(|_| step(build.as_mut()).is_some())
        };
        edit(&mut files, &opening, &word(2 * cut), &word(2 * cut + 1));
        edit(&mut files, &steps, "\"Two", "\"Two and");
        let built = memo
            .build(&files, ENTRY, Some(&fonts), &changed(&[&opening, &steps]))
            .expect("the edited deck builds");
        assert!(
            is_the_full_build(&built, &files, &fonts),
            "dropped after {cut} steps"
        );
        let before = common::slides_work(&memo).builds_patched;
        edit(&mut files, &opening, &word(2 * cut + 1), &word(2 * cut));
        let built = memo
            .build(&files, ENTRY, Some(&fonts), &changed(&[&opening]))
            .expect("the edited deck builds");
        assert!(
            is_the_full_build(&built, &files, &fonts),
            "after {cut} steps"
        );
        assert_eq!(common::slides_work(&memo).builds_patched - before, 1);
        if ended {
            break;
        }
        dropped += 1;
    }
    assert!(dropped > 3, "the build ran in {dropped} steps");
}
