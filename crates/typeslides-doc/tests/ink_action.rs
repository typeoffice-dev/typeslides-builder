//! A content part related to an ink action file, the strokes drawn while a recording was made
//! (`docs/design/playback.md` 「녹음한 잉크」), keeps its relationship through the deck: read as
//! the inkAction kind, written in the literal form as `inkAction:` before the file's path, and
//! built back into the same package.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;

use typecore_model::relationship::{RelKind, RelTarget};
use typeslides_doc::{ENTRY, export_pptx, import_pptx};
use typeslides_model::deck::INK_ACTION_RELATIONSHIP;
use typeslides_pptx::{assemble, disassemble, read, write};

/// An ink action file of one stroke, started 2643 ms into the slide.
const ACTIONS: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/><inkml:channel name="T" type="integer" units="dev"/></inkml:traceFormat></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.05292" units="cm"/><inkml:brushProperty name="height" value="0.05292" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="2643"><iact:property name="dataType"/><iact:actionData xml:id="d0"><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" xml:id="stk0" contextRef="#ctx0" brushRef="#br0">1000 1000 0, 2000 1500 40</inkml:trace></iact:actionData></iact:action></iact:actions>"##;

/// Every part of the package `bytes`, by name.
fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        out.insert(name, data);
    }
    out
}

/// A probe deck of one ink content part, its InkML file swapped for an ink action file the
/// part relates to by the inkAction type, as PowerPoint keeps a recording's stroke.
fn recorded_ink() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/first-product/ink-p14-element.pptx");
    let mut back = disassemble(&read(&fs::read(path).unwrap()).unwrap()).unwrap();
    let deck = &mut back.deck;
    let rel = Arc::make_mut(&mut deck.slides[0])
        .rels
        .iter_mut()
        .find(|r| r.kind == RelKind::Ink)
        .expect("the probe's ink");
    assert!(
        matches!(&rel.target, RelTarget::Asset(_)),
        "the ink is a file of the deck"
    );
    deck.assets
        .insert("ink/inkAction1.xml".into(), ACTIONS.as_bytes().to_vec());
    rel.kind = INK_ACTION_RELATIONSHIP;
    rel.target = RelTarget::Asset("ink/inkAction1.xml".into());
    write(&assemble(deck).unwrap()).unwrap()
}

#[test]
fn an_ink_action_part_reads_writes_and_builds_back_to_the_same_package() {
    let package = parts(&recorded_ink());
    let rels = String::from_utf8_lossy(&package["ppt/slides/_rels/slide1.xml.rels"]).into_owned();
    assert!(
        rels.contains(
            r#"Type="http://schemas.microsoft.com/office/2011/relationships/inkAction" Target="../ink/inkAction1.xml""#
        ),
        "{rels}"
    );
    let types = String::from_utf8_lossy(&package["[Content_Types].xml"]).into_owned();
    assert!(
        types.contains(
            r#"<Override PartName="/ppt/ink/inkAction1.xml" ContentType="application/vnd.ms-office.inkAction+xml"/>"#
        ),
        "{types}"
    );
    // The literal form states the relationship's kind before the file's path.
    let imported = import_pptx(&recorded_ink()).unwrap().files;
    let sources: String = imported
        .iter()
        .filter(|(p, _)| p.ends_with(".tsx"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(
        sources.contains(r#""inkAction:ink/inkAction1.xml""#),
        "{sources}"
    );
    let once = export_pptx(&imported, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let built = parts(&once);
    assert_eq!(
        built["ppt/ink/inkAction1.xml"],
        ACTIONS.as_bytes(),
        "the file is kept byte for byte"
    );
    let slide = String::from_utf8_lossy(&built["ppt/slides/slide1.xml"]).into_owned();
    let rels = String::from_utf8_lossy(&built["ppt/slides/_rels/slide1.xml.rels"]).into_owned();
    let id = rels
        .split("<Relationship ")
        .find(|r| r.contains("relationships/inkAction"))
        .and_then(|r| r.split("Id=\"").nth(1))
        .and_then(|r| r.split('"').next())
        .expect("the inkAction relationship");
    assert!(
        slide.contains(&format!(r#"r:id="{id}""#)),
        "the content part names it: {slide}"
    );
    // Imported again and built, the package is the same, part for part.
    let again = export_pptx(&import_pptx(&once).unwrap().files, ENTRY, None)
        .unwrap_or_else(|e| panic!("{e}"));
    let again = parts(&again);
    assert_eq!(
        built.keys().collect::<Vec<_>>(),
        again.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &built {
        assert!(again[name] == *bytes, "{name} differs");
    }
}
