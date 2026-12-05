use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use typeslides_doc::{export_pptx, import_pptx};

const P14: &str = r#"xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;
const PREFIX: &str =
    r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val=""#;
const SUFFIX: &str = r#""/></p:ext></p:extLst></p:cSld>"#;

fn slides(pptx: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut names: Vec<(u32, String)> = archive
        .file_names()
        .map(|n| n.unwrap())
        .filter_map(|n| {
            let number = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
            Some((number.parse().ok()?, n.into_owned()))
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|(_, name)| {
            let mut text = String::new();
            archive
                .by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        })
        .collect()
}

fn creation_ids(slide: &str) -> Vec<String> {
    slide
        .match_indices("<p14:creationId ")
        .map(|(at, _)| {
            let rest = &slide[at..];
            let val = &rest[rest.find(" val=\"").unwrap() + 6..];
            val[..val.find('"').unwrap()].to_owned()
        })
        .collect()
}

fn round_trip(path: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let source = fs::read(&path).unwrap();
    let expected: Vec<Vec<String>> = slides(&source).iter().map(|s| creation_ids(s)).collect();
    assert!(expected.iter().all(|ids| ids.len() == 1), "{expected:?}");

    let imported = import_pptx(&source).unwrap();
    let preserved: Vec<&String> = imported
        .files
        .iter()
        .filter(|(name, xml)| {
            name.starts_with("preserved/")
                && String::from_utf8_lossy(xml).contains("<p14:creationId")
        })
        .map(|(name, _)| name)
        .collect();
    assert!(preserved.is_empty(), "preserved {preserved:?}");
    let tsx: String = imported
        .files
        .iter()
        .filter(|(name, _)| name.ends_with(".tsx"))
        .map(|(_, src)| String::from_utf8_lossy(src).into_owned())
        .collect();
    for ids in &expected {
        assert!(tsx.contains(&ids[0]), "no creationId {} in the TSX", ids[0]);
    }

    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    let written = slides(&exported);
    assert_eq!(written.len(), expected.len());
    for (i, (slide, ids)) in written.iter().zip(&expected).enumerate() {
        assert_eq!(&creation_ids(slide), ids, "slide {}", i + 1);
        let root = &slide[slide.find("<p:sld ").unwrap()..];
        assert!(
            root[..root.find('>').unwrap()].contains(P14),
            "slide {}",
            i + 1
        );
        let form = format!("{PREFIX}{}{SUFFIX}", ids[0]);
        assert!(slide.contains(&form), "slide {}: {form}", i + 1);
    }
}

#[test]
fn a_creation_id_powerpoint_wrote_imports_typed_and_comes_back_in_place() {
    round_trip("testing/corpus/decks/libreoffice/tablescale.pptx");
    round_trip("testing/corpus/decks/python-pptx/test.pptx");
}

#[test]
fn a_creation_id_in_the_slide_extension_list_comes_back_once_in_powerpoints_form() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".pptx"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 17);
    for name in names {
        round_trip(&format!("testing/corpus/decks/first-product/{name}"));
    }
}
