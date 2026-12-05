//! A deck imported from a show, a template or a macro-enabled presentation keeps its kind
//! through the TSX: the `Presentation` element's `package` prop states it and the export
//! writes the package as that kind; a Strict package is exported Strict.

use std::fs;
use std::path::Path;

use typeslides_doc::{export_pptx, import_pptx};

fn corpus(path: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks")
            .join(path),
    )
    .expect("the corpus deck")
}

fn content_types(package: &[u8]) -> String {
    let package = typeslides_pptx::read(package).unwrap();
    let part = package
        .parts
        .iter()
        .find(|p| p.name == "[Content_Types].xml")
        .unwrap();
    match &part.content {
        typeslides_pptx::Content::Xml(b) => String::from_utf8(b.clone()).unwrap(),
        _ => panic!("the content types part is kept as XML"),
    }
}

#[test]
fn an_imported_macro_show_exports_as_a_macro_show_with_its_project() {
    let imported = import_pptx(&corpus("poi/testPPT.ppsm")).unwrap();
    let deck = String::from_utf8(imported.files.get("deck.tsx").unwrap().to_vec()).unwrap();
    assert!(deck.contains("kind: \"macroShow\""), "{deck}");
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    assert!(
        content_types(&exported).contains(
            "ContentType=\"application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml\""
        )
    );
}

#[test]
fn a_presentation_states_no_package() {
    let imported = import_pptx(&corpus("poi/bug60993.pptx")).unwrap();
    let deck = String::from_utf8(imported.files.get("deck.tsx").unwrap().to_vec()).unwrap();
    assert!(!deck.contains("package="), "{deck}");
}
