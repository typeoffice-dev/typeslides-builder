//! A diagnostic of a deck that did not build is placed as its reader finds it: the slide by
//! its number and the element by its component and its words, with no file name.

use std::path::Path;
use std::sync::Arc;

use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::{DiagnosticPlace, ElementDescription};
use typecore_registry::Diagnostic;
use typeslides_doc::place_diagnostics;
use typeslides_doc::{ENTRY, Memo, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// The places of the diagnostics of the build of `files` through `memo`, which fails, with
/// `changed` changed since its last build.
fn places(memo: &mut Memo, files: &Files, changed: &Changed) -> (DocError, Vec<DiagnosticPlace>) {
    let error = memo
        .build(files, ENTRY, None, changed)
        .expect_err("the build fails");
    let root = &memo.evaluated().expect("a tree is kept").root;
    let diagnostics: Vec<Arc<Diagnostic>> = error.diagnostics().into_iter().map(Arc::new).collect();
    let placed = place_diagnostics(root, &diagnostics);
    (error, placed.into_iter().map(|p| p.place).collect())
}

#[test]
fn an_element_the_build_refuses_is_placed_on_its_slide_by_what_it_is() {
    let mut files = quarterly();
    edit(
        &mut files,
        "slides/results.tsx",
        "<Title>분기 실적</Title>",
        "<Title bogus=\"x\">분기 실적</Title>",
    );
    let mut memo = Memo::default();
    let (error, placed) = places(&mut memo, &files, &Changed::All);
    assert!(matches!(error, DocError::Model(_)), "{error}");
    let title = placed
        .iter()
        .find(|p| p.element.as_ref().is_some_and(|e| e.component == "Title"))
        .unwrap_or_else(|| panic!("no diagnostic on the title: {placed:?}"));
    assert_eq!(
        *title,
        DiagnosticPlace {
            page: Some(2),
            page_key: Some("results".into()),
            element: Some(ElementDescription {
                component: "Title".into(),
                key: None,
                words: Some("분기 실적".into()),
            }),
        }
    );
    let text = serde_json::to_string(&placed).unwrap();
    assert!(!text.contains("results.tsx"), "{text}");
}

#[test]
fn a_source_error_is_placed_on_the_slide_its_module_holds() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    edit(&mut files, "slides/summary.tsx", "<Slide", "<Slide <<");
    let changed = Changed::Files(["slides/summary.tsx".to_string()].into_iter().collect());
    let (error, placed) = places(&mut memo, &files, &changed);
    assert!(matches!(error, DocError::Author(_)), "{error}");
    assert!(!placed.is_empty());
    for place in &placed {
        assert_eq!(place.page, Some(7), "{placed:?}");
        assert_eq!(place.page_key.as_deref(), Some("summary"));
        assert_eq!(place.element, None);
    }
}

#[test]
fn a_diagnostic_of_no_slide_stands_on_none() {
    let mut files = quarterly();
    edit(
        &mut files,
        "masters/corporate.tsx",
        "<Layout id=\"title-content\"",
        "<Layout bogus=\"x\" id=\"title-content\"",
    );
    let mut memo = Memo::default();
    let (_, placed) = places(&mut memo, &files, &Changed::All);
    assert!(!placed.is_empty());
    assert!(
        placed
            .iter()
            .all(|p| p.page.is_none() && p.element.is_none()),
        "{placed:?}"
    );
}
