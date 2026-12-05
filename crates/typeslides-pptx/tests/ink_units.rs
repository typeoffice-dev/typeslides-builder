//! Ink whose channels state a length unit PowerPoint does not read: PowerPoint 16.114 asks to
//! repair such a deck and the repair removes the ink, so reading it says so and the ink is not
//! drawn; ink in centimetres or inches reads without a word.

use std::fs;
use std::path::Path;

use typecore_model::ink::{read_inkml, unread_units};
use typeslides_pptx::{Content, read};

fn deck() -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/first-product/ink-units-mm.pptx"),
    )
    .unwrap()
}

fn ink(package: &typeslides_pptx::Package) -> Vec<u8> {
    match &package
        .parts
        .iter()
        .find(|p| p.name == "ppt/ink/ink1.xml")
        .unwrap()
        .content
    {
        Content::Xml(b) => b.clone(),
        other => panic!("the ink part is kept as XML: {other:?}"),
    }
}

#[test]
fn ink_in_millimetres_is_reported_and_not_drawn() {
    let package = read(&deck()).unwrap();
    assert!(
        package
            .findings
            .iter()
            .any(|f| f.part == "ppt/ink/ink1.xml" && f.message.contains("in mm")),
        "{:?}",
        package.findings
    );
    assert!(read_inkml(&ink(&package), 10_000).is_empty());
}

#[test]
fn ink_in_centimetres_or_inches_reads_and_draws() {
    for unit in ["cm", "in"] {
        let package = read(&deck()).unwrap();
        let bytes = String::from_utf8(ink(&package))
            .unwrap()
            .replace("units=\"mm\"", &format!("units=\"{unit}\""))
            .replace("units=\"1/mm\"", &format!("units=\"1/{unit}\""));
        assert!(!read_inkml(bytes.as_bytes(), 10_000).is_empty(), "{unit}");
        assert!(unread_units(bytes.as_bytes()).is_none(), "{unit}");
    }
}
