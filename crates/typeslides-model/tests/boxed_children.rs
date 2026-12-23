//! A schema struct holds each optional child element behind a `Box`, so its size
//! grows with its own field count and never with the size of what it contains.
//! Reading builds values on the stack, and an inline child tree would be copied
//! through every frame of the descent, past the 1 MB stack of the wasm build.

use crate::typecore;

use std::fs;
use std::path::{Path, PathBuf};

use typecore_model::schema::{a, c, dgm};
use typeslides_model::schema::p;

/// The largest size a schema struct may have, in bytes.
const SIZE_BOUND: usize = 1024;

/// Every `.rs` file under `dir`, directory modules included.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

#[test]
fn every_optional_child_element_is_boxed() {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/schema");
    let shared = typecore::crate_dir("typecore-model").join("src/schema");
    let mut inline = Vec::new();
    let mut checked = 0;
    for path in sources(&shared).into_iter().chain(sources(&own)) {
        let source = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = source.lines().collect();
        for (i, pair) in lines.windows(2).enumerate() {
            let [attr, field] = pair else { continue };
            let attr = attr.trim();
            if !attr.starts_with("#[ooxml(child = ") || attr.contains("simple") {
                continue;
            }
            let Some((_, ty)) = field.trim().split_once(": ") else {
                continue;
            };
            if !ty.starts_with("Option<") {
                continue;
            }
            checked += 1;
            if !ty.starts_with("Option<Box<") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                inline.push(format!("{name}:{}: {}", i + 2, field.trim()));
            }
        }
    }
    assert!(checked > 1000, "the scan reached only {checked} fields");
    assert!(
        inline.is_empty(),
        "inline child elements:\n{}",
        inline.join("\n")
    );
}

#[test]
fn part_roots_and_heavy_types_stay_small() {
    let sizes = [
        ("p:CT_Slide", size_of::<p::Slide>()),
        ("p:CT_SlideMaster", size_of::<p::SlideMaster>()),
        ("p:CT_Shape", size_of::<p::Shape>()),
        ("a:CT_OfficeStyleSheet", size_of::<a::OfficeStyleSheet>()),
        ("a:CT_ShapeProperties", size_of::<a::ShapeProperties>()),
        (
            "a:CT_TextCharacterProperties",
            size_of::<a::TextCharacterProperties>(),
        ),
        (
            "a:CT_TextParagraphProperties",
            size_of::<a::TextParagraphProperties>(),
        ),
        ("c:CT_ChartSpace", size_of::<c::ChartSpace>()),
        (
            "dgm:CT_DiagramDefinition",
            size_of::<dgm::DiagramDefinition>(),
        ),
    ];
    let over: Vec<_> = sizes.iter().filter(|(_, s)| *s > SIZE_BOUND).collect();
    assert!(over.is_empty(), "over {SIZE_BOUND} bytes: {over:?}");
}
