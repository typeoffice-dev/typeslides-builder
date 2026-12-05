//! A preset name the standard lacks makes PowerPoint 16.114 ask to repair the deck
//! (`testing/powerpoint-probes/path-validity`, `geometry-pic-unknown` and `geometry-sp-unknown`).
//! A module an author writes refuses it with `enum-invalid`, whether it is given as the
//! `geometry` prop or through `spPr`; a module marked imported keeps the name, so a viewer still
//! opens and draws a deck another producer wrote with a name this build does not know.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_registry::Code;
use typeslides_doc::{DeckModel, ENTRY, build, export_pptx, import_pptx, read_folder};
use typeslides_render::{RenderOptions, render_slide};

const MOTION: &str = "slides/motion.tsx";

fn deck() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

/// The motion slide's source with `change` applied.
fn with_motion(change: impl Fn(&str) -> String) -> Files {
    let mut files = deck();
    let source = String::from_utf8(files[MOTION].clone()).unwrap();
    let changed = change(&source);
    assert_ne!(source, changed);
    files.insert(MOTION.to_string(), changed.into_bytes());
    files
}

/// The diagnostics of building the deck in `files`, which must be refused.
fn refused(files: &Files) -> Vec<typecore_registry::Diagnostic> {
    match build(files, ENTRY, None) {
        Err(DocError::Model(found)) => found,
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("the deck was built"),
    }
}

#[test]
fn a_preset_name_the_standard_lacks_is_refused_for_a_shape_and_for_a_picture() {
    let shape = with_motion(|s| s.replacen(r#"geometry="ellipse""#, r#"geometry="zzUnknown""#, 1));
    let found = refused(&shape);
    assert!(
        found
            .iter()
            .any(|d| d.code == Code::EnumInvalid && d.message.contains("zzUnknown")),
        "{found:?}"
    );
    let picture = with_motion(|s| {
        s.replacen(
            r#"src="img/logo.png" descr="SlideGlance 로고""#,
            r#"src="img/logo.png" geometry="zzUnknown" descr="SlideGlance 로고""#,
            1,
        )
    });
    let found = refused(&picture);
    assert!(
        found
            .iter()
            .any(|d| d.code == Code::EnumInvalid && d.message.contains("zzUnknown")),
        "{found:?}"
    );
}

#[test]
fn a_preset_name_the_standard_lacks_is_refused_where_the_schema_prop_states_it() {
    let files = with_motion(|s| {
        s.replacen(
            r#"geometry="ellipse""#,
            r#"spPr={{ prstGeom: { prst: "zzUnknown", avLst: true } }}"#,
            1,
        )
    });
    let found = refused(&files);
    assert!(
        found.iter().any(|d| d.message.contains("zzUnknown")),
        "{found:?}"
    );
}

/// A package whose first slide names the preset `zzUnknown` for its first shape that is no
/// placeholder.
fn package_with_an_unknown_preset() -> Vec<u8> {
    let original = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/python-pptx/test_slides.pptx"),
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(original)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            let xml = String::from_utf8(data).unwrap();
            let at = xml.find(r#"<a:prstGeom prst=""#).unwrap() + r#"<a:prstGeom prst=""#.len();
            let end = at + xml[at..].find('"').unwrap();
            data = format!("{}zzUnknown{}", &xml[..at], &xml[end..]).into_bytes();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn an_imported_package_with_a_preset_name_the_standard_lacks_imports_builds_and_draws() {
    let imported = import_pptx(&package_with_an_unknown_preset()).unwrap();
    let source = imported
        .files
        .values()
        .any(|f| String::from_utf8_lossy(f).contains("zzUnknown"));
    assert!(source, "the import dropped the name");
    let built = build(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e:?}"));
    let deck_model = DeckModel::of(&built);
    render_slide(&deck_model.deck, 0, &RenderOptions::default()).expect("the slide draws");
    let exported = export_pptx(&imported.files, ENTRY, None).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(exported)).unwrap();
    let mut slide = String::new();
    zip.by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    assert!(slide.contains(r#"prst="zzUnknown""#), "{slide}");
}
