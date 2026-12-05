//! What the default import builds to prove its forms: the deck is built a fixed number of
//! times (the literal deck, the restructured one, the printed deck with its marks, and the
//! `Box`es' candidates), however many slides the package holds and however many elements the
//! rewrites change. Each build is one pass over the deck, so the import costs a fixed number of
//! passes, not one for every element or candidate.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use typeslides_doc::{ImportForm, ImportOptions, import_pptx_with_options};

const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";
const SLIDE_TYPE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

/// The corpus deck of one slide with `slides` copies of that slide.
fn with_slides(slides: usize) -> Vec<u8> {
    let original = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/python-pptx/test_slides.pptx"),
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(original)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        files.push((name, data));
    }
    let slide = |name: &str| files.iter().find(|(n, _)| n == name).unwrap().1.clone();
    let (slide_xml, slide_rels) = (slide(SLIDE), slide(SLIDE_RELS));
    for (name, data) in &mut files {
        let mut text = String::from_utf8_lossy(data).into_owned();
        match name.as_str() {
            "ppt/presentation.xml" => {
                let list: String = (1..slides)
                    .map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 300 + i, 9000 + i))
                    .collect();
                text = text.replacen("</p:sldIdLst>", &format!("{list}</p:sldIdLst>"), 1);
            }
            "ppt/_rels/presentation.xml.rels" => {
                let rels: String = (1..slides)
                    .map(|i| {
                        format!(
                            r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{}.xml"/>"#,
                            9000 + i,
                            i + 1
                        )
                    })
                    .collect();
                text = text.replacen("</Relationships>", &format!("{rels}</Relationships>"), 1);
            }
            "[Content_Types].xml" => {
                let types: String = (1..slides)
                    .map(|i| {
                        format!(
                            r#"<Override PartName="/ppt/slides/slide{}.xml" ContentType="{SLIDE_TYPE}"/>"#,
                            i + 1
                        )
                    })
                    .collect();
                text = text.replacen("</Types>", &format!("{types}</Types>"), 1);
            }
            _ => continue,
        }
        *data = text.into_bytes();
    }
    for i in 1..slides {
        files.push((format!("ppt/slides/slide{}.xml", i + 1), slide_xml.clone()));
        files.push((
            format!("ppt/slides/_rels/slide{}.xml.rels", i + 1),
            slide_rels.clone(),
        ));
    }
    for (name, data) in files {
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// How many decks the import of `slides` slides built, and how many slides it wrote.
fn builds(slides: usize, form: ImportForm) -> usize {
    let imported = import_pptx_with_options(
        &with_slides(slides),
        &ImportOptions {
            form,
            ..ImportOptions::default()
        },
    )
    .unwrap();
    let written = imported
        .files
        .keys()
        .filter(|path| path.starts_with("slides/"))
        .count();
    assert_eq!(written, slides, "{:?}", imported.files.keys());
    imported.report.builds
}

#[test]
fn the_default_import_builds_the_deck_a_fixed_number_of_times() {
    let one = builds(1, ImportForm::Identity);
    let many = builds(12, ImportForm::Identity);
    assert_eq!(one, many, "the builds grow with the slides");
    // The literal deck, the restructured deck, the printed deck with its marks, and the
    // candidates of the rounds the `Box`es take (this deck takes two).
    assert!(one <= 5, "{one} builds");
}

#[test]
fn the_other_forms_build_the_deck_a_fixed_number_of_times_too() {
    for form in [ImportForm::Package, ImportForm::Applied] {
        let one = builds(1, form);
        assert_eq!(one, builds(12, form), "{form:?}");
        assert!(one <= 5, "{form:?}: {one} builds");
    }
}

#[test]
fn the_literal_import_builds_nothing() {
    assert_eq!(builds(3, ImportForm::Literal), 0);
}
