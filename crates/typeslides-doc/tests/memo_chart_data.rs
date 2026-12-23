//! One edit to a chart's data through the memo: the memoized build equals the full build, only
//! the slide holding the chart is written again, and the embedded workbook the edited deck is
//! assembled with is the same bytes from either build and states an infinite value as the
//! error cell Excel stores.

use crate::common;

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};
use typeslides_model::deck::Deck;
use typeslides_pptx::{Content, assemble};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// The sheet of every embedded workbook of `deck` as the package writer assembles it, in
/// part order.
fn sheets(deck: &Deck) -> Vec<String> {
    let package = assemble(deck).expect("the deck assembles");
    package
        .parts
        .iter()
        .filter_map(|p| match &p.content {
            Content::Binary(bytes) if p.name.starts_with("ppt/embeddings/") => Some(bytes),
            _ => None,
        })
        .map(|bytes| {
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
            let mut xml = String::new();
            zip.by_name("xl/worksheets/sheet1.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            xml
        })
        .collect()
}

#[test]
fn an_edit_that_makes_a_chart_value_infinite_writes_one_slide_and_the_same_workbook() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    assert!(
        sheets(&first_model.deck)
            .iter()
            .all(|s| !s.contains(r#"t="e""#)),
        "no error cell before the edit"
    );

    let path = "slides/charts.tsx";
    let text = String::from_utf8(files[path].clone()).unwrap();
    let from = "values: [12, 15, 18, 21]";
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(
        path.into(),
        text.replacen(from, "values: [12, Infinity, 18, 21]", 1)
            .into_bytes(),
    );
    let before = memo.work();
    let second = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &Changed::Files(BTreeSet::from([path.to_string()])),
        )
        .unwrap();
    let full = build(&files, ENTRY, Some(&fonts)).unwrap();
    assert!(second == full, "the builds differ");
    let work = memo.work();
    assert_eq!(
        (
            work.parts.parts_built - before.parts.parts_built,
            work.parts.parts_reused - before.parts.parts_reused
        ),
        (1, slides - 1),
        "only the slide holding the chart is written again"
    );

    let second_model = DeckModel::of(&second);
    let memoized = sheets(&second_model.deck);
    let full_model = DeckModel::of(&full);
    assert_eq!(
        memoized,
        sheets(&full_model.deck),
        "the workbooks of the two builds"
    );
    let with_error: Vec<&String> = memoized.iter().filter(|s| s.contains(r#"t="e""#)).collect();
    assert_eq!(with_error.len(), 1, "one workbook holds the infinite value");
    assert!(
        with_error[0].contains(r#"<c r="B3" t="e"><v>#NUM!</v></c>"#),
        "{}",
        with_error[0]
    );
    assert!(!with_error[0].contains("inf"), "{}", with_error[0]);

    // The chart's cache states the point as Excel caches an error cell: 0.
    let bytes = typeslides_pptx::write(&assemble(&second_model.deck).unwrap()).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let charts: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().to_string())
        .filter(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .collect();
    let mut cached = 0;
    for name in charts {
        let mut xml = String::new();
        zip.by_name(&name)
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(!xml.contains("Infinity") && !xml.contains("NaN"), "{name}");
        cached += xml.matches(r#"<c:pt idx="1"><c:v>0</c:v></c:pt>"#).count();
    }
    assert!(cached >= 1, "the infinite point is cached as 0");
}
