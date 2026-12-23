//! A narration recorded on an imported slide is written as one `Narration` child
//! (`docs/design/playback.md` 「내레이션」): the deck it lowers to is the deck the narration's
//! literal form writes, byte for byte, and the slide takes later edits of its narration and its
//! timing as an authored slide does.

use crate::narrated;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use narrated::{narrated, two_click_deck};
use typecore_doc::Files;
use typeslides_doc::{
    ENTRY, ImportOptions, Narration, NarrationAudio, build, export_pptx, has_narration,
    import_pptx, import_pptx_with_options, narration_edit, recording_clear_edit, timing_clear_edit,
};

fn narration() -> Narration {
    Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 5000,
        clicks_ms: vec![1500, 3100],
        ink: Vec::new(),
    }
}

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

/// `files` with `narration` recorded on the first slide, or its narration cleared.
fn recorded(files: &Files, narration: Option<&Narration>) -> Files {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    narrated(files, &narration_edit(&built, files, 0, narration).unwrap())
}

fn export(files: &Files) -> Vec<u8> {
    export_pptx(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The module the first slide is written in.
fn slide_module(files: &Files) -> String {
    files
        .iter()
        .filter(|(p, _)| p.ends_with(".tsx"))
        .find(|(_, b)| String::from_utf8_lossy(b).contains("<Narration"))
        .map(|(p, b)| String::from_utf8_lossy(b).into_owned() + "\n// " + p)
        .unwrap_or_default()
}

#[test]
fn a_narration_recorded_again_on_its_imported_slide_lowers_to_the_same_package() {
    let once = export(&recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    ));
    // The deck PowerPoint would hold: imported again, the narration in its literal form.
    let imported = import_pptx(&once).unwrap().files;
    let again = recorded(&imported, Some(&narration()));
    let module = slide_module(&again);
    assert_eq!(
        module.matches("<Narration").count(),
        1,
        "one Narration child: {module}"
    );
    let (a, b) = (parts(&once), parts(&export(&again)));
    assert_eq!(
        a.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "the same parts"
    );
    for (name, bytes) in &a {
        assert!(
            *bytes == b[name],
            "{name} differs:\n{}\n---\n{}",
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&b[name])
        );
    }
}

/// An import that restructures the deck leaves the shapes' numbers out, and the slide's timing
/// names them by key alone.
#[test]
fn a_restructured_slide_with_effects_takes_a_narration() {
    let imported = import_pptx_with_options(&two_click_deck(), &ImportOptions::default())
        .unwrap()
        .files;
    let written = |files: &Files| {
        String::from_utf8(parts(&export(files))["ppt/slides/slide1.xml"].clone()).unwrap()
    };
    let before = written(&imported);
    let slide = written(&recorded(&imported, Some(&narration())));
    assert_eq!(slide.matches(r#"isNarration="1""#).count(), 1, "{slide}");
    for (effect, spid) in before.split(r#"<p:spTgt spid=""#).skip(1).enumerate() {
        let spid = spid.split('"').next().unwrap();
        let named = format!(r#"<p:spTgt spid="{spid}"/>"#);
        assert_eq!(
            slide.matches(&named).count(),
            before.matches(&named).count(),
            "the shape of behaviour {effect}: {slide}"
        );
    }
    assert_eq!(
        slide.matches("<p:spTgt ").count(),
        before.matches("<p:spTgt ").count() + 2,
        "the play command and the audio: {slide}"
    );
}

#[test]
fn an_imported_slide_recorded_on_clears_its_narration_and_keeps_its_times() {
    let files = recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    );
    let cleared = recorded(&files, None);
    let built = build(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!has_narration(&built, 0));
    let slide = parts(&export(&cleared))["ppt/slides/slide1.xml"].clone();
    let slide = String::from_utf8(slide).unwrap();
    assert!(slide.contains(r#"advTm="5000""#), "{slide}");
}

#[test]
fn an_imported_slide_recorded_twice_holds_one_narration() {
    let once = recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    );
    let mut second = narration();
    second.duration_ms = 7000;
    let twice = recorded(&once, Some(&second));
    assert_eq!(slide_module(&twice).matches("<Narration").count(), 1);
    let slide = parts(&export(&twice))["ppt/slides/slide1.xml"].clone();
    let slide = String::from_utf8(slide).unwrap();
    assert!(slide.contains(r#"advTm="7000""#), "{slide}");
    assert_eq!(slide.matches("isNarration").count(), 1, "{slide}");
}

#[test]
fn an_imported_slide_recorded_on_loses_its_time_and_keeps_its_narration() {
    let files = recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let untimed = narrated(
        &files,
        &typeslides_doc::NarrationEdit {
            patches: timing_clear_edit(&built, &files, 0).unwrap(),
            files: Vec::new(),
        },
    );
    let built = build(&untimed, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&built, 0));
    let slide = parts(&export(&untimed))["ppt/slides/slide1.xml"].clone();
    let slide = String::from_utf8(slide).unwrap();
    assert!(!slide.contains("advTm"), "{slide}");
}

#[test]
fn the_recording_views_clear_on_an_imported_slide_keeps_only_the_clicks() {
    let files = recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let cleared = narrated(
        &files,
        &typeslides_doc::NarrationEdit {
            patches: recording_clear_edit(&built, &files, 0).unwrap(),
            files: Vec::new(),
        },
    );
    let built = build(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!has_narration(&built, 0));
    let package = parts(&export(&cleared));
    let slide = String::from_utf8(package["ppt/slides/slide1.xml"].clone()).unwrap();
    assert!(!slide.contains("advTm"), "{slide}");
    assert!(!slide.contains("<p:transition"), "{slide}");
    let tags: String = package
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/tags/"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(tags.contains("|1.5|1.6"), "{tags}");
}

#[test]
fn an_imported_slide_recorded_again_with_no_click_keeps_its_clicks() {
    let once = recorded(
        &import_pptx(&two_click_deck()).unwrap().files,
        Some(&narration()),
    );
    let mut silent = narration();
    silent.clicks_ms.clear();
    let twice = recorded(&once, Some(&silent));
    let package = parts(&export(&twice));
    let tags: String = package
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/tags/"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(tags.contains("|1.5|1.6"), "{tags}");
}
