//! A SmartArt's drawing in the package: an authored one gets the drawing its layout
//! makes, related from its slide and named in its data model as PowerPoint does; an
//! imported one keeps the drawing it was read with, through the deck and through its
//! TSX.

use crate::common;

use std::collections::BTreeMap;

use common::app_fonts;
use typecore_model::schema::dsp;
use typecore_ooxml::write_fragment;
use typecore_package::DrawingRoot;
use typeslides_doc::{DeckModel, ENTRY, build, import_pptx};
use typeslides_model::read_part;
use typeslides_pptx::{Content, Package, Root, assemble, disassemble, read, write};

const MASTER: &str = r#"import { Layout, Master, Theme } from "@typeslides/components";

const rgb = (val: string) => ({ srgbClr: { val } });
const phClr = { schemeClr: { val: "phClr" as const } };

export function M() {
  return (
    <Master id="m">
      <Theme
        name="T"
        themeElements={{
          clrScheme: {
            name: "T",
            dk1: rgb("000000"), lt1: rgb("FFFFFF"), dk2: rgb("44546A"), lt2: rgb("E7E6E6"),
            accent1: rgb("4472C4"), accent2: rgb("ED7D31"), accent3: rgb("A5A5A5"),
            accent4: rgb("FFC000"), accent5: rgb("5B9BD5"), accent6: rgb("70AD47"),
            hlink: rgb("0563C1"), folHlink: rgb("954F72"),
          },
          fontScheme: {
            name: "T",
            majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
            minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
          },
          fmtScheme: {
            name: "T",
            fillStyleLst: { solidFill: [phClr, phClr, phClr] },
            lnStyleLst: { ln: [{ w: "0.5pt", solidFill: phClr }, { w: "1pt", solidFill: phClr }, { w: "1.5pt", solidFill: phClr }] },
            effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
            bgFillStyleLst: { solidFill: [phClr, phClr, phClr] },
          },
        }}
      />
      <Layout id="blank" name="Blank" type="blank" />
    </Master>
  );
}
"#;

const DECK: &str = r#"import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { M } from "./master";

export default (
  <Presentation slideSize={{ width: "960pt", height: "540pt" }}>
    <M />
    <Slide layout="blank" key="s">
      <SmartArt key="d" frame={{ x: "60pt", y: "60pt", width: "640pt", height: "5418667emu" }}
        layout="process" items={["Plan", { text: "Build", items: ["one"] }, "Ship"]} />
    </Slide>
  </Presentation>
);
"#;

fn files() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("deck.tsx".to_string(), DECK.as_bytes().to_vec()),
        ("master.tsx".to_string(), MASTER.as_bytes().to_vec()),
    ])
}

fn xml(package: &Package, name: &str) -> String {
    let part = package
        .parts
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("{name} missing"));
    match &part.content {
        Content::Typed { root, .. } => root.write(),
        Content::Xml(bytes) => String::from_utf8(bytes.clone()).unwrap(),
        Content::Binary(_) => panic!("{name} is binary"),
    }
}

fn drawing_xml(d: &dsp::Drawing) -> String {
    write_fragment(d, "dsp:drawing")
}

#[test]
fn an_authored_smartart_carries_its_drawing_as_powerpoint_relates_it() {
    let fonts = app_fonts();
    let built = build(&files(), ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let drawing = deck_model.deck.diagrams[0]
        .drawing
        .clone()
        .expect("a drawing");
    // Three nodes and the two arrows between them.
    let shapes = drawing.sp_tree.as_deref().unwrap().choice.len();
    assert_eq!(shapes, 5);

    let package = assemble(&deck_model.deck).unwrap();
    let rels = xml(&package, "ppt/slides/_rels/slide1.xml.rels");
    let id = rels
        .split("<Relationship ")
        .find(|r| r.contains("relationships/diagramDrawing"))
        .and_then(|r| r.split("Id=\"").nth(1))
        .and_then(|r| r.split('"').next())
        .unwrap_or_else(|| panic!("no drawing relationship in {rels}"));
    assert!(
        rels.contains(r#"Target="../diagrams/drawing1.xml""#),
        "{rels}"
    );
    let data = xml(&package, "ppt/diagrams/data1.xml");
    assert!(
        data.contains(&format!(r#"<dsp:dataModelExt relId="{id}""#)),
        "{data}"
    );
    assert!(xml(&package, "ppt/diagrams/drawing1.xml").contains("<dsp:spTree>"));
    let types = xml(&package, "[Content_Types].xml");
    assert!(
        types.contains(r#"PartName="/ppt/diagrams/drawing1.xml" ContentType="application/vnd.ms-office.drawingml.diagramDrawing+xml""#),
        "{types}"
    );

    // Read back, the drawing is the diagram's and the reference is not in its data.
    let back = disassemble(&read(&write(&package).unwrap()).unwrap()).unwrap();
    let diagram = &back.deck.diagrams[0];
    assert_eq!(
        diagram.drawing.as_ref().map(drawing_xml),
        Some(drawing_xml(&drawing))
    );
    assert!(diagram.data.ext_lst.is_none(), "{:?}", diagram.data.ext_lst);
    assert!(
        back.dropped.iter().all(|d| !d.contains("drawing")),
        "{:?}",
        back.dropped
    );
}

#[test]
fn an_imported_smartart_keeps_the_drawing_it_was_read_with() {
    let fonts = app_fonts();
    let built = build(&files(), ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let mut deck = DeckModel::of(&built).deck.as_ref().clone();
    // A drawing no layout would make: the first shape moved to 12345.
    let laid = drawing_xml(deck.diagrams[0].drawing.as_ref().unwrap());
    let first = laid
        .split(r#"<a:off x=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let marked = laid.replacen(&format!(r#"<a:off x="{first}""#), r#"<a:off x="12345""#, 1);
    assert_ne!(marked, laid);
    deck.diagrams[0].drawing = Some(read_part(marked.as_bytes()).unwrap());
    let bytes = write(&assemble(&deck).unwrap()).unwrap();

    // Through the deck: read as written.
    let back = disassemble(&read(&bytes).unwrap()).unwrap();
    assert_eq!(
        back.deck.diagrams[0].drawing.as_ref().map(drawing_xml),
        Some(marked.clone())
    );
    assert!(matches!(
        read(&bytes)
            .unwrap()
            .parts
            .iter()
            .find(|p| p.name == "ppt/diagrams/drawing1.xml")
            .map(|p| &p.content),
        Some(Content::Typed {
            root: Root::Drawing(DrawingRoot::DiagramPersistLayout(_)),
            ..
        })
    ));

    // Through its TSX: imported, built again, laid out again, and kept.
    let imported = import_pptx(&bytes).unwrap_or_else(|e| panic!("{e}"));
    let rebuilt = build(&imported.files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let rebuilt_model = DeckModel::of(&rebuilt);
    assert_eq!(
        rebuilt_model.deck.diagrams[0]
            .drawing
            .as_ref()
            .map(drawing_xml),
        Some(marked)
    );
}

#[test]
fn an_imported_smartart_whose_data_was_edited_is_drawn_again() {
    let fonts = app_fonts();
    let built = build(&files(), ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let mut deck = DeckModel::of(&built).deck.as_ref().clone();
    let laid = drawing_xml(deck.diagrams[0].drawing.as_ref().unwrap());
    let first = laid
        .split(r#"<a:off x=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let marked = laid.replacen(&format!(r#"<a:off x="{first}""#), r#"<a:off x="12345""#, 1);
    deck.diagrams[0].drawing = Some(read_part(marked.as_bytes()).unwrap());
    let bytes = write(&assemble(&deck).unwrap()).unwrap();
    let mut imported = import_pptx(&bytes).unwrap_or_else(|e| panic!("{e}"));
    // The data model names the item before the drawing shows it: the first "Ship" is the
    // point's text.
    let (path, text) = imported
        .files
        .iter()
        .find_map(|(p, b)| {
            let t = String::from_utf8(b.clone()).ok()?;
            t.contains("\"Ship\"").then(|| (p.clone(), t))
        })
        .expect("a module holds the item");
    imported.files.insert(
        path,
        text.replacen("\"Ship\"", "\"Launch\"", 1).into_bytes(),
    );
    let rebuilt = build(&imported.files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let rebuilt_model = DeckModel::of(&rebuilt);
    let drawn = rebuilt_model.deck.diagrams[0]
        .drawing
        .as_ref()
        .map(drawing_xml)
        .unwrap();
    assert!(drawn.contains(">Launch<"), "{drawn}");
    assert!(!drawn.contains(">Ship<"), "{drawn}");
    assert!(!drawn.contains(r#"<a:off x="12345""#), "{drawn}");
}
