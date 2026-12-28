//! A slide laid out by a plan other than its own, or with its words at other sizes, stands where
//! a build of the sources that make that plan or state those sizes puts it.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::{Built, Changed, Files};
use typecore_font::AppFonts;
use typeslides_doc::{
    DeckModel, ENTRY, Memo, PartInfo, SlideTrial, SlidesMemo, WordSizes, build, laid_slide,
    read_folder,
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
    deck_of(props, ITEMS)
}

/// [`deck`] with the items `items`.
fn deck_of(props: &str, items: &str) -> Files {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files = read_folder(&folder).expect("the quarterly deck reads");
    let slide = format!(
        r#"import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      <Box key="items" {props}>{items}      </Box>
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

/// The layout the build of a deck made of its last slide.
fn built_layout(built: &Built) -> &PartInfo {
    let part = PartRef::Slide(summary(built));
    let parts = &DeckModel::of(built).layout.parts;
    parts.iter().find(|p| p.part == part).unwrap()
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
    let (plan, _) = laid_slide(&after, index).unwrap();
    let mut faces = memo.copied_faces();
    let parsed = faces.parses();
    let trial = SlideTrial {
        built: &built,
        memo: memo.part_memo::<SlidesMemo>().unwrap(),
        files: &files,
        fonts,
        index,
        plan,
        words: None,
    };
    let tried = trial.laid_out(&mut faces);
    let tried = tried.unwrap_or_else(|e| panic!("{e}")).unwrap();
    assert_eq!(faces.parses(), parsed, "the document's faces are read once");
    assert_eq!(tried.elements.len(), 4);
    assert_eq!(&tried, built_layout(&after));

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
    let trial = SlideTrial {
        built: &built,
        memo: memo.part_memo::<SlidesMemo>().unwrap(),
        files: &files,
        fonts: None,
        index,
        plan,
        words: None,
    };
    assert_eq!(trial.laid_out(&mut memo.copied_faces()), Ok(None));
}

#[test]
fn words_tried_at_another_size_stand_where_a_build_of_that_size_puts_them() {
    let fonts = common::app_fonts();
    let column = r#"display="flex" flexDirection="column" gap="0.4cm" width="12cm""#;
    let files = deck(column);
    let mut memo = Memo::default();
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    let index = summary(&built);
    let (plan, _) = laid_slide(&built, index).unwrap();
    // The words name no size, so they are set at the 18 pt a shape's words have.
    let all: BTreeSet<Vec<usize>> = (0..4).map(|n| vec![n]).collect();
    for (elements, stated) in [
        (all, vec!["상자 안에서", "상자에 맞추어"]),
        ([vec![1]].into(), vec!["상자 안에서"]),
    ] {
        let words = WordSizes {
            elements: &elements,
            size: &|size| size * 2.0 / 3.0,
        };
        let trial = SlideTrial {
            built: &built,
            memo: memo.part_memo::<SlidesMemo>().unwrap(),
            files: &files,
            fonts: Some(&fonts),
            index,
            plan,
            words: Some(&words),
        };
        let tried = trial.laid_out(&mut memo.copied_faces());
        let tried = tried.unwrap_or_else(|e| panic!("{e}")).unwrap();

        let items = stated.iter().fold(ITEMS.to_string(), |items, words| {
            let run = format!("{{ t: \"{words}");
            assert_eq!(items.matches(&run).count(), 1);
            items.replace(&run, &format!("{{ rPr: {{ sz: \"12pt\" }}, t: \"{words}"))
        });
        let after = build(&deck_of(column, &items), ENTRY, Some(&fonts));
        let after = after.unwrap_or_else(|e| panic!("{e}"));
        let frames = |info: &PartInfo| -> Vec<_> {
            info.elements.iter().map(|e| (e.frame, e.lines)).collect()
        };
        assert_eq!(frames(&tried), frames(built_layout(&after)));
        assert_ne!(frames(&tried), frames(built_layout(&built)));
    }
}
