//! PresentationML elements at DrawingML's shared positions (`a:graphicData` and the
//! extensions): the DrawingML schema names no PresentationML type, every such position's
//! PresentationML element has a codec, and a part read through the model types them.

use crate::typecore;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use typecore_model::schema::a;
use typecore_ooxml::{
    ChoiceBinding, FieldKind, ProductElement, VariantElement, read_fragment, write_fragment,
};
use typeslides_model::read_part;
use typeslides_model::schema::{self, PRESENTATION_EXTENSIONS, p};

/// Whether `module` is a PresentationML module of the schema.
fn presentation(module: &str) -> bool {
    let prefix = if module == "p_roam" { "pRoam" } else { module };
    schema::presentation::PREFIXES.contains(&prefix)
}

/// The Rust sources of the schema module `dir` holds, `foo.rs` and `foo/*.rs` alike.
fn sources(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).expect("the schema folder") {
        let path = entry.expect("an entry").path();
        let module = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        if path.is_dir() {
            for inner in fs::read_dir(&path).expect("a module folder") {
                let inner = inner.expect("an entry").path();
                let text = fs::read_to_string(&inner).expect("a module file");
                out.push((module.clone(), text));
            }
        } else {
            out.push((module, fs::read_to_string(&path).expect("a module file")));
        }
    }
    out
}

#[test]
fn no_drawingml_module_names_a_presentationml_type() {
    let dir = typecore::crate_dir("typecore-model").join("src/schema");
    let mut naming = BTreeSet::new();
    for (module, text) in sources(&dir) {
        if presentation(&module)
            || ["mod", "drawing", "presentation", "presentation_extensions"]
                .contains(&module.as_str())
        {
            continue;
        }
        for line in text.lines() {
            let words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'));
            for word in words {
                let Some((path, _)) = word.split_once("::") else {
                    continue;
                };
                if presentation(path) {
                    naming.insert(format!("{module}: {line}"));
                }
            }
            if line.starts_with("use super::{")
                && line
                    .trim_start_matches("use super::{")
                    .trim_end_matches("};")
                    .split(',')
                    .any(|m| presentation(m.trim()))
            {
                naming.insert(format!("{module}: {line}"));
            }
        }
    }
    assert!(naming.is_empty(), "{naming:#?}");
}

#[test]
fn every_presentationml_element_at_a_shared_position_has_a_codec() {
    let mut points = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for t in schema::bindings() {
        for f in t.fields.iter().filter(|f| f.kind == FieldKind::Choice) {
            let Some(choice) = f.choice else { continue };
            let ChoiceBinding { variants, .. } = choice();
            for v in variants {
                if let VariantElement::Extension { point } = v.holds {
                    points.insert(point);
                    seen.insert((point, v.xml));
                    let binding = v.element(Some(&PRESENTATION_EXTENSIONS));
                    assert!(binding.is_some(), "{point} {} has no codec", v.xml);
                }
            }
        }
    }
    assert_eq!(
        points.into_iter().collect::<Vec<_>>(),
        ["a:ext", "a:graphicData", "c:ext", "cx:ext"]
    );
    // 83 in `a:graphicData`, and 165 in each of the three extensions.
    assert_eq!(seen.len(), 83 + 3 * 165);
}

#[test]
fn a_position_takes_the_type_its_own_schema_gives_the_name() {
    let at_graphic_data = PRESENTATION_EXTENSIONS
        .codec("a:graphicData", "p14:extLst")
        .expect("a codec");
    let elsewhere = PRESENTATION_EXTENSIONS
        .codec("a:ext", "p14:extLst")
        .expect("a codec");
    assert_eq!((at_graphic_data.binding)().ct, "p:CT_ExtensionListModify");
    assert_eq!((elsewhere.binding)().ct, "p:CT_ExtensionList");
}

const OLE: &str = r#"<a:graphicData xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj name="Worksheet" r:id="rId2" imgW="1" imgH="2" progId="Excel.Sheet.12"><p:embed/></p:oleObj></a:graphicData>"#;

#[test]
fn a_part_read_through_the_model_types_its_ole_object() {
    let data: a::GraphicalObjectData = read_part(OLE.as_bytes()).expect("reads");
    let [a::GraphicalObjectDataContentChoice::OleObj(ole)] = data.content.as_slice() else {
        panic!("{:?}", data.content);
    };
    let ole = ole.get::<p::OleObject>().expect("typed as the OLE object");
    assert_eq!(ole.prog_id.as_deref(), Some("Excel.Sheet.12"));
    assert_eq!(
        format!("{:?}", data.content[0]),
        format!("OleObj({:?})", Box::new(ole.clone()))
    );
    let back: a::GraphicalObjectData =
        read_part(write_fragment(&data, "a:graphicData").as_bytes()).expect("reads again");
    assert_eq!(back, data);
}

#[test]
fn a_reader_without_the_codecs_keeps_the_element_as_read() {
    let data: a::GraphicalObjectData = read_fragment(OLE.as_bytes()).expect("reads");
    let [a::GraphicalObjectDataContentChoice::OleObj(ProductElement::Opaque(raw))] =
        data.content.as_slice()
    else {
        panic!("{:?}", data.content);
    };
    assert!(raw.xml.starts_with("<p:oleObj"), "{}", raw.xml);
    let typed: a::GraphicalObjectData = read_part(OLE.as_bytes()).expect("reads");
    let kept: a::GraphicalObjectData =
        read_part(write_fragment(&data, "a:graphicData").as_bytes()).expect("reads again");
    assert_eq!(
        kept, typed,
        "the element kept as read is the element the codec reads"
    );
}
