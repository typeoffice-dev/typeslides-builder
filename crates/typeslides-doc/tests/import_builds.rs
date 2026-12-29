//! What the default import builds to prove its forms: the deck is built a fixed number of
//! times (the literal deck, the restructured one, the printed deck with its marks, and the
//! `Box`es' candidates), however many slides the package holds and however many elements the
//! rewrites change. Each build is one pass over the deck, so the import costs a fixed number of
//! passes, not one for every element or candidate.

use std::path::Path;

use typeslides_doc::{ImportForm, ImportOptions, import_pptx_with_options};

use crate::package_files::edited;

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
    let more = |of: &dyn Fn(usize) -> String| -> String { (1..slides).map(of).collect() };
    edited(&original, |files| {
        let mut put = |name: &str, end: &str, more: String| {
            let text = String::from_utf8_lossy(&files[name]);
            let text = text.replacen(end, &format!("{more}{end}"), 1);
            files.insert(name.to_string(), text.into_bytes());
        };
        put(
            "ppt/presentation.xml",
            "</p:sldIdLst>",
            more(&|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 300 + i, 9000 + i)),
        );
        put(
            "ppt/_rels/presentation.xml.rels",
            "</Relationships>",
            more(&|i| {
                format!(
                    r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{}.xml"/>"#,
                    9000 + i,
                    i + 1
                )
            }),
        );
        put(
            "[Content_Types].xml",
            "</Types>",
            more(&|i| {
                format!(
                    r#"<Override PartName="/ppt/slides/slide{}.xml" ContentType="{SLIDE_TYPE}"/>"#,
                    i + 1
                )
            }),
        );
        let (slide, rels) = (files[SLIDE].clone(), files[SLIDE_RELS].clone());
        for i in 2..=slides {
            files.insert(format!("ppt/slides/slide{i}.xml"), slide.clone());
            files.insert(format!("ppt/slides/_rels/slide{i}.xml.rels"), rels.clone());
        }
    })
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
