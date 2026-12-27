//! A deck states any identifier its attribute can hold: an edit that adds a shape or a time node
//! takes a number the identifier's type allows, whatever the largest the deck states.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_ooxml::write_fragment;
use typeslides_doc::{
    DeckModel, ENTRY, InkEdit, Narration, NarrationAudio, build, evaluate, import_pptx, ink_part,
    narration_edit, slide_ink_edit,
};

const LARGEST: &str = "4294967295";
const UNSIGNED_INT_MAX: u64 = 4_294_967_295;

/// A corpus deck whose first slide holds a shape and a time node.
fn deck() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/poi/prProps.pptx"),
    )
    .unwrap()
}

/// `package` with the first `<tag id="N"` of the slide part given the number `LARGEST`.
fn with_largest(package: &[u8], tags: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            let mut xml = String::from_utf8(data).unwrap();
            for tag in tags {
                let key = format!("<{tag} id=\"");
                let at = xml.find(&key).unwrap() + key.len();
                let end = at + xml[at..].find('"').unwrap();
                xml.replace_range(at..end, LARGEST);
            }
            data = xml.into_bytes();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The numbers `tag` states in `xml`.
fn numbers(xml: &str, tag: &str) -> BTreeSet<u64> {
    xml.split(&format!("<{tag} id=\""))
        .skip(1)
        .filter_map(|piece| piece.split('"').next()?.parse().ok())
        .collect()
}

fn trace() -> InkTrace {
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    InkTrace {
        brush: InkBrush::default(),
        points: vec![at(2_540_160.0, 2_540_160.0), at(3_810_240.0, 3_810_240.0)],
        at: None,
    }
}

#[test]
fn a_narration_takes_numbers_the_types_allow_past_the_largest_the_deck_states() {
    let package = with_largest(&deck(), &["p:cNvPr", "p:cTn"]);
    let imported = import_pptx(&package).unwrap();
    let files = imported.files;
    let built = build(&files, ENTRY, None).unwrap();
    let narration = Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 4200,
        clicks_ms: vec![1500],
        ink: Vec::new(),
    };
    let edit = narration_edit(&built, &files, 0, Some(&narration)).expect("a narration is added");
    let mut added = files.clone();
    for p in &edit.patches {
        let mut text = String::from_utf8(added[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        added.insert(p.file.clone(), text.into_bytes());
    }
    for (path, bytes) in &edit.files {
        added.insert(path.clone(), bytes.clone());
    }
    let after = build(&added, ENTRY, None).unwrap();
    let deck_model = DeckModel::of(&built);
    let before_xml = write_fragment(&deck_model.deck.slides[0].slide, "p:sld");
    let after_model = DeckModel::of(&after);
    let after_xml = write_fragment(&after_model.deck.slides[0].slide, "p:sld");
    for tag in ["p:cNvPr", "p:cTn"] {
        let before = numbers(&before_xml, tag);
        let new: Vec<u64> = numbers(&after_xml, tag)
            .difference(&before)
            .copied()
            .collect();
        assert!(!new.is_empty(), "{tag}");
        assert!(new.iter().all(|n| *n <= UNSIGNED_INT_MAX), "{tag}: {new:?}");
    }
}

#[test]
fn an_ink_part_takes_a_shape_number_the_type_allows_past_the_largest_the_deck_states() {
    let package = with_largest(&deck(), &["p:cNvPr"]);
    let imported = import_pptx(&package).unwrap();
    let files = imported.files;
    let built = build(&files, ENTRY, None).unwrap();
    let root = evaluate(&files, ENTRY).unwrap().root;
    let change = slide_ink_edit(
        &built,
        &root,
        &files,
        0,
        &[InkEdit::Add {
            traces: vec![trace()],
        }],
        &|asset: &str| ink_part(asset).is_empty(),
    )
    .expect("an ink part is added");
    let numbers: Vec<u64> = change
        .package
        .iter()
        .filter_map(|p| match p {
            typeslides_pptx::InkPartEdit::Add { shape, .. } => Some(*shape),
            _ => None,
        })
        .collect();
    assert_eq!(numbers.len(), 1);
    assert!((1..=UNSIGNED_INT_MAX).contains(&numbers[0]), "{numbers:?}");
}
