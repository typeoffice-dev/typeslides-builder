//! The time a package is saved at: a write in place and a package assembled state the time they are
//! given in the core properties, and without one, or without a place for it, nothing else moves.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_package::ReadLimits;
use typeslides_pptx::{
    InkFrame, InkPartEdit, Properties, SavedAt, Written, assemble, date_package, date_zip,
    disassemble, read, set_slide_ink, set_slides_hidden, write,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::shown::slide_at;

const CORE: &str = "docProps/core.xml";
const RELS: &str = "_rels/.rels";
const TYPES: &str = "[Content_Types].xml";
const AT: &str = "2026-01-02T03:04:05Z";

fn at() -> SavedAt {
    SavedAt::new((2026, 1, 2), (3, 4, 5)).unwrap()
}

fn file(path: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing")
            .join(path),
    )
    .unwrap()
}

/// A package that states when it was made and saved.
fn stated() -> Vec<u8> {
    file("fixtures/embedded-objects.pptx")
}

/// A package without core properties.
fn bare() -> Vec<u8> {
    file("corpus/decks/first-product/ink-bare.pptx")
}

fn parts(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (entry.name().unwrap().into_owned(), bytes)
        })
        .collect()
}

fn text(package: &[u8], name: &str) -> String {
    String::from_utf8(parts(package).remove(name).unwrap()).unwrap()
}

/// `package` with `edit` made of the text of its part `name`; the part is taken out for `None`.
fn with(package: &[u8], name: &str, edit: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (part, bytes) in parts(package) {
        let bytes = match part == name {
            true => match edit(std::str::from_utf8(&bytes).unwrap()) {
                Some(text) => text.into_bytes(),
                None => continue,
            },
            false => bytes,
        };
        out.start_file(part.as_str(), SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The parts that differ between two packages, or that one of them lacks.
fn differing(a: &[u8], b: &[u8]) -> BTreeSet<String> {
    let (a, b) = (parts(a), parts(b));
    a.keys()
        .chain(b.keys())
        .filter(|name| a.get(*name) != b.get(*name))
        .cloned()
        .collect()
}

fn hide(package: &[u8], at: Option<SavedAt>) -> Written {
    let first = BTreeSet::from([slide_at(package, 0)]);
    set_slides_hidden(package, &first, true, &ReadLimits::default(), at).unwrap()
}

fn stroke(part: &str) -> InkPartEdit {
    InkPartEdit::Add {
        part: part.to_owned(),
        inkml: b"<x/>".to_vec(),
        frame: InkFrame {
            x: 0,
            y: 0,
            cx: 360,
            cy: 360,
        },
        shape: 2,
    }
}

fn ink(package: &[u8], edits: &[InkPartEdit], at: Option<SavedAt>) -> Written {
    set_slide_ink(
        package,
        slide_at(package, 0),
        edits,
        &ReadLimits::default(),
        at,
    )
    .unwrap()
}

/// The properties a package read into a deck states.
fn properties(package: &[u8]) -> Properties {
    let deck = disassemble(&read(package).unwrap()).unwrap().deck;
    Properties::of(&deck).unwrap_or_default()
}

#[test]
fn a_change_in_place_states_when_it_was_saved_and_nothing_else_of_the_properties_moves() {
    let original = stated();
    let before = properties(&original);
    assert_eq!(before.modified.as_deref(), Some("2013-01-27T09:15:58Z"));
    let hidden = [
        hide(&original, None).bytes,
        hide(&original, Some(at())).bytes,
    ];
    let inked = [
        ink(&original, &[stroke("ppt/ink/ink1.xml")], None).bytes,
        ink(&original, &[stroke("ppt/ink/ink1.xml")], Some(at())).bytes,
    ];
    for [undated, dated] in [hidden, inked] {
        assert_eq!(text(&undated, CORE), text(&original, CORE));
        assert_eq!(
            differing(&undated, &dated),
            BTreeSet::from([CORE.to_owned()])
        );
        assert_eq!(
            text(&dated, CORE),
            text(&original, CORE).replace("2013-01-27T09:15:58Z", AT)
        );
        let expected = Properties {
            modified: Some(AT.to_owned()),
            ..before.clone()
        };
        assert_eq!(properties(&dated), expected);
    }
}

#[test]
fn what_changes_nothing_is_no_save() {
    let original = stated();
    let limits = ReadLimits::default();
    let first = BTreeSet::from([slide_at(&original, 0)]);
    let shown = set_slides_hidden(&original, &first, false, &limits, Some(at()));
    assert_eq!(shown.unwrap().bytes, original);
    assert_eq!(ink(&original, &[], Some(at())).bytes, original);
    // A stroke drawn and taken out again before the file was written.
    let part = "ppt/ink/ink1.xml";
    let edits = [
        stroke(part),
        InkPartEdit::Remove {
            part: part.to_owned(),
        },
    ];
    let back = ink(&original, &edits, Some(at())).bytes;
    assert_eq!(text(&back, CORE), text(&original, CORE));
}

#[test]
fn a_package_without_core_properties_gets_them_with_the_time_of_the_save_alone() {
    let original = bare();
    assert!(!parts(&original).contains_key(CORE));
    for dated in [
        hide(&original, Some(at())).bytes,
        ink(&original, &[stroke("ppt/ink/ink100.xml")], Some(at())).bytes,
    ] {
        // Who made the package and when is not known.
        let expected = Properties {
            modified: Some(AT.to_owned()),
            ..Properties::default()
        };
        assert_eq!(properties(&dated), expected);
        assert!(text(&dated, TYPES).contains(
            r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#
        ));
        // The part stands in the package once: a later save writes into it.
        let again = hide(&dated, None).bytes;
        let later = SavedAt::new((2027, 1, 1), (0, 0, 0));
        let slides = BTreeSet::from([slide_at(&again, 0)]);
        let shown =
            set_slides_hidden(&again, &slides, false, &ReadLimits::default(), later).unwrap();
        assert_eq!(text(&shown.bytes, RELS), text(&dated, RELS));
        assert_eq!(
            properties(&shown.bytes).modified.as_deref(),
            Some("2027-01-01T00:00:00Z")
        );
    }
}

/// A package written again with no slide changed states the time alone.
#[test]
fn a_package_written_again_states_the_time() {
    let limits = ReadLimits::default();
    let original = stated();
    let dated = date_zip(&original, &limits, at()).unwrap();
    assert_eq!(dated.warnings, Vec::<String>::new());
    assert_eq!(
        differing(&original, &dated.bytes),
        BTreeSet::from([CORE.to_owned()])
    );
    assert_eq!(properties(&dated.bytes).modified.as_deref(), Some(AT));
    let made = date_zip(&bare(), &limits, at()).unwrap();
    assert_eq!(properties(&made.bytes).modified.as_deref(), Some(AT));
    assert!(date_zip(b"no package", &limits, at()).is_err());
}

/// The part is found by the package's relationship to it, not by its usual name.
#[test]
fn the_part_is_the_one_the_package_relates() {
    let original = file("corpus/decks/python-pptx/test_slides.pptx");
    let relocated = {
        let core = text(&original, CORE);
        let moved = with(&original, RELS, |r| {
            Some(r.replace("docProps/core.xml", "docProps/thumbnail.xml"))
        });
        let mut zip = ZipWriter::new_append(Cursor::new(moved)).unwrap();
        zip.start_file("docProps/thumbnail.xml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(core.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    };
    let dated = hide(&relocated, Some(at())).bytes;
    assert_eq!(text(&dated, CORE), text(&original, CORE));
    assert!(text(&dated, "docProps/thumbnail.xml").contains(AT));
}

/// Properties of a foreign package that have no place for the time are copied as they are stored,
/// and the change is written all the same.
#[test]
fn properties_that_do_not_read_are_left_and_the_change_is_written() {
    let original = stated();
    let huge = format!("<dc:title>{}</dc:title>", "a".repeat(1 << 20));
    let core = |edit: &dyn Fn(&str) -> String| with(&original, CORE, |c| Some(edit(c)));
    let rels = |to: &str| {
        with(&original, RELS, |r| {
            Some(r.replace("Target=\"docProps/core.xml\"", to))
        })
    };
    for (case, package) in [
        ("not XML", core(&|_| "<cp:coreProperties".to_owned())),
        ("another root", core(&|_| "<other/>".to_owned())),
        (
            "entities",
            core(&|c| c.replace("?>", "?><!DOCTYPE a [<!ENTITY b \"b\">]>")),
        ),
        ("huge", core(&|c| c.replace("<dc:title/>", &huge))),
        ("no part", with(&original, CORE, |_| None)),
        (
            "outside the package",
            rels("Target=\"../../../../etc/hosts\""),
        ),
        (
            "a web address",
            rels("Target=\"https://example.com/core.xml\" TargetMode=\"External\""),
        ),
        ("the presentation", rels("Target=\"ppt/presentation.xml\"")),
        ("the content types", rels("Target=\"[Content_Types].xml\"")),
    ] {
        let dated = hide(&package, Some(at())).bytes;
        assert_eq!(dated, hide(&package, None).bytes, "{case}");
        assert_eq!(differing(&package, &dated).len(), 1, "{case}: the slide");
    }
}

/// The package a deck is written to states the time given, as the time it was made too when the
/// deck states none, and without a time its bytes are the ones they always are.
#[test]
fn a_package_assembled_states_the_time_it_is_given() {
    for (original, created) in [
        (stated(), "2013-01-27T09:14:16Z"),
        // It states when it was saved and not when it was made.
        (file("corpus/decks/python-pptx/test_slides.pptx"), AT),
        (bare(), AT),
    ] {
        let deck = disassemble(&read(&original).unwrap()).unwrap().deck;
        let before = Properties::of(&deck).unwrap_or_default();
        let undated = write(&assemble(&deck).unwrap()).unwrap();
        let mut package = assemble(&deck).unwrap();
        date_package(&mut package, at());
        let dated = write(&package).unwrap();
        let expected = Properties {
            created: Some(created.to_owned()),
            modified: Some(AT.to_owned()),
            ..before.clone()
        };
        assert_eq!(properties(&dated), expected);
        assert_eq!(properties(&undated), before);
        let moved = differing(&undated, &dated);
        let new = [CORE, RELS, TYPES].map(str::to_owned);
        match parts(&undated).contains_key(CORE) {
            true => assert_eq!(moved, BTreeSet::from([CORE.to_owned()])),
            false => assert_eq!(moved, BTreeSet::from(new)),
        }
        // The same time gives the same bytes.
        let mut package = assemble(&deck).unwrap();
        date_package(&mut package, at());
        assert_eq!(write(&package).unwrap(), dated);
    }
}
