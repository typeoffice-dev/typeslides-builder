//! A package keeps its kind: a show, a template or a macro-enabled presentation is read with
//! the kind its presentation part's content type names and written back as that kind, a VBA
//! project carried as a preserved part with its bytes and content type, never run.

use std::fs;
use std::path::Path;

use typeslides_model::deck::PackageKind;
use typeslides_pptx::{Content, assemble, disassemble, read, write};

fn deck(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/poi")
            .join(name),
    )
    .expect("the corpus deck")
}

fn part<'a>(package: &'a typeslides_pptx::Package, name: &str) -> Option<&'a [u8]> {
    package
        .parts
        .iter()
        .find(|p| p.name == name)
        .map(|p| match &p.content {
            Content::Xml(b) | Content::Binary(b) => b.as_slice(),
            Content::Typed { .. } => &[],
        })
}

fn content_types(package: &typeslides_pptx::Package) -> String {
    String::from_utf8(part(package, "[Content_Types].xml").unwrap().to_vec()).unwrap()
}

#[test]
fn each_kind_is_read_and_written_back_as_itself() {
    for (name, kind) in [
        ("testPPT.ppsx", PackageKind::Show),
        ("bug59273.potx", PackageKind::Template),
        ("testPPT.pptm", PackageKind::MacroPresentation),
        ("testPPT.ppsm", PackageKind::MacroShow),
        ("bug60993.pptx", PackageKind::Presentation),
    ] {
        let original = read(&deck(name)).unwrap();
        let back = disassemble(&original).unwrap();
        assert_eq!(back.deck.package_kind, kind, "{name}");
        let written = read(&write(&assemble(&back.deck).unwrap()).unwrap()).unwrap();
        assert!(
            content_types(&written).contains(&format!(
                "PartName=\"/ppt/presentation.xml\" ContentType=\"{}\"",
                kind.content_type()
            )),
            "{name}: {}",
            content_types(&written)
        );
    }
}

#[test]
fn a_vba_project_is_carried_with_its_bytes_and_content_type() {
    let bytes = deck("SimpleMacro.pptm");
    let original = read(&bytes).unwrap();
    let vba = part(&original, "ppt/vbaProject.bin").expect("the deck holds a VBA project");
    let back = disassemble(&original).unwrap();
    assert_eq!(back.deck.package_kind, PackageKind::MacroPresentation);
    let written = read(&write(&assemble(&back.deck).unwrap()).unwrap()).unwrap();
    assert_eq!(part(&written, "ppt/vbaProject.bin"), Some(vba));
    let types = content_types(&written);
    assert!(
        types.contains("application/vnd.ms-office.vbaProject"),
        "{types}"
    );
    let rels = String::from_utf8(
        part(&written, "ppt/_rels/presentation.xml.rels")
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        rels.contains("http://schemas.microsoft.com/office/2006/relationships/vbaProject"),
        "{rels}"
    );
}
