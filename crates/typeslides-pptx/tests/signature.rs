//! A signed package: the signature signs the package as read, so the deck keeps neither the
//! origin part nor the signatures, and reading it warns that the signature is not written.

use std::fs;
use std::path::Path;

use typeslides_pptx::{Content, Package, Part, assemble, disassemble, merge_edit, read, write};

const ORIGIN: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
const SIGNATURE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature";

fn xml(package: &mut Package, name: &str, edit: impl Fn(&str) -> String) {
    let part = package
        .parts
        .iter_mut()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no part {name}"));
    let Content::Xml(bytes) = &part.content else {
        panic!("{name} is not kept as XML")
    };
    let text = String::from_utf8(bytes.clone()).unwrap();
    part.content = Content::Xml(edit(&text).into_bytes());
}

/// A python-pptx deck with a digital signature origin and one signature added.
fn signed() -> Package {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/python-pptx/test_slides.pptx");
    let mut package = read(&fs::read(path).unwrap()).unwrap();
    xml(&mut package, "[Content_Types].xml", |t| {
        t.replace(
            "</Types>",
            "<Default Extension=\"sigs\" \
             ContentType=\"application/vnd.openxmlformats-package.digital-signature-origin\"/>\
             <Override PartName=\"/_xmlsignatures/sig1.xml\" \
             ContentType=\"application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml\"/>\
             </Types>",
        )
    });
    xml(&mut package, "_rels/.rels", |t| {
        t.replace(
            "</Relationships>",
            &format!(
                "<Relationship Id=\"rIdSig\" Type=\"{ORIGIN}\" \
                 Target=\"_xmlsignatures/origin.sigs\"/></Relationships>"
            ),
        )
    });
    package.parts.push(Part {
        name: "_xmlsignatures/origin.sigs".into(),
        content: Content::Binary(Vec::new()),
    });
    package.parts.push(Part {
        name: "_xmlsignatures/_rels/origin.sigs.rels".into(),
        content: Content::Xml(
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"{SIGNATURE}\" Target=\"sig1.xml\"/>\
                 </Relationships>"
            )
            .into_bytes(),
        ),
    });
    package.parts.push(Part {
        name: "_xmlsignatures/sig1.xml".into(),
        content: Content::Xml(
            b"<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\" Id=\"idPackageSignature\"/>"
                .to_vec(),
        ),
    });
    package
}

#[test]
fn a_signature_is_not_kept_and_its_loss_is_a_warning() {
    let back = disassemble(&signed()).unwrap();
    assert_eq!(
        back.warnings,
        vec![
            "the package: its digital signature (_xmlsignatures/origin.sigs, signed by \
             _xmlsignatures/sig1.xml) is not written, since writing the package again \
             invalidates it"
                .to_owned()
        ]
    );
    assert!(
        back.deck
            .preserved_parts
            .iter()
            .all(|p| !p.name.starts_with("_xmlsignatures")),
        "{:?}",
        back.deck.preserved_parts
    );
    assert!(
        back.deck
            .assets
            .paths()
            .all(|p| !p.starts_with("_xmlsignatures"))
    );
    let written = read(&write(&assemble(&back.deck).unwrap()).unwrap()).unwrap();
    let names: Vec<&str> = written.parts.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.iter().all(|n| !n.starts_with("_xmlsignatures")),
        "{names:?}"
    );
}

#[test]
fn an_unsigned_package_has_no_warning() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/python-pptx/test_slides.pptx");
    let back = disassemble(&read(&fs::read(path).unwrap()).unwrap()).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// POI's signed presentation: one signature over every part but the document properties, the
/// thumbnail, the presentation and view properties.
fn poi_signed() -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/package-files/signed/hello-world-signed.pptx"),
    )
    .unwrap()
}

/// `package` with each named part's bytes passed through `edit`.
fn rezip(package: &[u8], edit: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).unwrap();
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&edit(&name, bytes)).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn names(package: &[u8]) -> Vec<String> {
    read(package)
        .unwrap()
        .parts
        .into_iter()
        .map(|p| p.name)
        .collect()
}

/// The package written from the deck read from `original`: what an edit is merged against.
fn base(original: &[u8]) -> Vec<u8> {
    write(&assemble(&disassemble(&read(original).unwrap()).unwrap().deck).unwrap()).unwrap()
}

#[test]
fn an_edit_of_a_part_the_signature_signs_drops_the_signature_with_a_warning() {
    let original = poi_signed();
    let base = base(&original);
    let edited = rezip(&base, |name, bytes| {
        if name == "ppt/slides/slide1.xml" {
            String::from_utf8(bytes)
                .unwrap()
                .replacen("</a:t>", "!</a:t>", 1)
                .into_bytes()
        } else {
            bytes
        }
    });
    let merged = merge_edit(&original, &base, &edited, &Default::default()).unwrap();
    let parts = names(&merged.bytes);
    assert!(
        parts.iter().all(|n| !n.starts_with("_xmlsignatures")),
        "{parts:?}"
    );
    assert_eq!(merged.warnings.len(), 1, "{:?}", merged.warnings);
    assert!(
        merged.warnings[0].contains("ppt/slides/slide1.xml"),
        "{:?}",
        merged.warnings
    );
    let types = read(&merged.bytes)
        .unwrap()
        .parts
        .into_iter()
        .find(|p| p.name == "[Content_Types].xml")
        .map(|p| match p.content {
            Content::Xml(b) => String::from_utf8(b).unwrap(),
            _ => String::new(),
        })
        .unwrap();
    assert!(!types.contains("_xmlsignatures/sig1.xml"), "{types}");
    let root = read(&merged.bytes)
        .unwrap()
        .parts
        .into_iter()
        .find(|p| p.name == "_rels/.rels")
        .map(|p| match p.content {
            Content::Xml(b) => String::from_utf8(b).unwrap(),
            _ => String::new(),
        })
        .unwrap();
    assert!(!root.contains(ORIGIN), "{root}");
}

#[test]
fn an_edit_of_parts_the_signature_leaves_out_keeps_it() {
    let original = poi_signed();
    let base = base(&original);
    let edited = rezip(&base, |name, bytes| {
        if name == "ppt/viewProps.xml" {
            String::from_utf8(bytes)
                .unwrap()
                .replacen(
                    "<p:restoredLeft sz=\"15620\"",
                    "<p:restoredLeft sz=\"20000\"",
                    1,
                )
                .into_bytes()
        } else {
            bytes
        }
    });
    let merged = merge_edit(&original, &base, &edited, &Default::default()).unwrap();
    assert!(merged.warnings.is_empty(), "{:?}", merged.warnings);
    assert!(
        !merged.written.is_empty(),
        "the edit was not written: {:?}",
        merged.written
    );
    let original_parts = read(&original).unwrap();
    let merged_parts = read(&merged.bytes).unwrap();
    for name in [
        "_xmlsignatures/sig1.xml",
        "_xmlsignatures/origin.sigs",
        "_xmlsignatures/_rels/origin.sigs.rels",
    ] {
        let get = |p: &typeslides_pptx::Package| {
            p.parts
                .iter()
                .find(|x| x.name == name)
                .map(|x| format!("{:?}", x.content))
        };
        assert_eq!(get(&merged_parts), get(&original_parts), "{name}");
        assert!(get(&merged_parts).is_some(), "{name} is kept");
    }
}
