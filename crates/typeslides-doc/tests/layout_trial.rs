//! A slide laid out by a plan other than its own stands where a build of the sources that make
//! that plan puts it.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use typecore_doc::{Built, Changed, Files};
use typecore_font::AppFonts;
use typeslides_doc::{
    DeckModel, ENTRY, Memo, SlidesMemo, build, laid_slide, read_folder, slide_laid_by,
};
use typeslides_registry::layout::PartRef;

/// Two shapes without words, one of them stating no height, and two with words: one as tall as
/// its words are and one whose words shrink to it.
const ITEMS: &str = r#"
        <Shape key="bare" geometry="rect" width="6cm" />
        <Shape key="tall" geometry="rect" width="7cm"
               txBody={{ bodyPr: { wrap: "square", spAutoFit: {} }, p: [{ r: [{ t: "상자 안에서 여러 줄로 놓이는 글자는 너비에 따라 높이가 달라집니다" }] }] }} />
        <Shape key="shrunk" geometry="rect" width="4cm" height="1.5cm"
               txBody={{ bodyPr: { wrap: "square", normAutofit: {} }, p: [{ r: [{ t: "상자에 맞추어 줄어드는 글자가 여기에 있습니다" }] }] }} />
        <Shape key="rest" geometry="rect" flexGrow={1} />
"#;

/// The quarterly deck with a summary slide whose items stand in a `Box` of `props`.
fn deck(props: &str) -> Files {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files = read_folder(&folder).expect("the quarterly deck reads");
    let slide = format!(
        r#"import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      <Box key="items" {props}>{ITEMS}      </Box>
    </Slide>
  );
}}
"#
    );
    files.insert("slides/summary.tsx".into(), slide.into_bytes());
    files
}

/// The deck's last slide.
fn summary(built: &Built) -> usize {
    let slides = &DeckModel::of(built).deck.slides;
    slides.iter().position(|s| s.key == "summary").unwrap()
}

/// Checks the summary slide of the deck of `from` laid out by the plan of the deck of `to`
/// against that deck's build.
fn stands_as_built(from: &str, to: &str, fonts: Option<&Arc<AppFonts>>) {
    let files = deck(from);
    let mut memo = Memo::default();
    let built = memo
        .build(&files, ENTRY, fonts, &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    let after = build(&deck(to), ENTRY, fonts).unwrap_or_else(|e| panic!("{e}"));
    let index = summary(&built);
    let (plan, laid) = laid_slide(&after, index).unwrap();
    let mut faces = memo.copied_faces();
    let parsed = faces.parses();
    let slides = memo.part_memo::<SlidesMemo>().unwrap();
    let frames = slide_laid_by(&built, slides, index, plan, &files, fonts, &mut faces)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap();
    assert_eq!(faces.parses(), parsed, "the document's faces are read once");

    let parts = &DeckModel::of(&after).layout.parts;
    let written = parts
        .iter()
        .find(|p| p.part == PartRef::Slide(index))
        .unwrap();
    assert_eq!(written.elements.len(), 4);
    for element in &written.elements {
        assert_eq!(frames[&element.key], element.frame, "{:?}", element.key);
    }
    for container in plan.boxes.keys() {
        assert_eq!(frames[container], laid.frames[container]);
    }

    // The next build takes the slide as it was: nothing is laid out again.
    let before = memo.work().parts.parts_laid_out;
    let again = memo
        .build(&files, ENTRY, fonts, &Changed::Files([].into()))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(again == built);
    assert_eq!(memo.work().parts.parts_laid_out, before);
}

#[test]
fn a_slide_laid_out_by_another_plan_stands_where_a_build_by_it_puts_it() {
    let fonts = common::app_fonts();
    let row = r#"display="flex" gap="1cm" padding="1cm" width="33cm" height="18cm""#;
    let column = r#"display="flex" flexDirection="column" gap="0.4cm" padding="2cm" width="33cm""#;
    let grid = r#"display="grid" gridTemplateColumns="repeat(2, 1fr)" gap="1cm" width="30cm""#;
    for (from, to) in [
        (row, column),
        (column, row),
        (row, grid),
        (grid, column),
        (row, row),
    ] {
        stands_as_built(from, to, Some(&fonts));
    }
    stands_as_built(row, column, None);
}

#[test]
fn a_memo_that_laid_out_nothing_lays_out_no_slide() {
    let files = deck(r#"display="flex""#);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let index = summary(&built);
    let (plan, _) = laid_slide(&built, index).unwrap();
    let memo = Memo::default();
    let slides = memo.part_memo::<SlidesMemo>().unwrap();
    let mut faces = memo.copied_faces();
    let frames = slide_laid_by(&built, slides, index, plan, &files, None, &mut faces);
    assert_eq!(frames, Ok(None));
}
