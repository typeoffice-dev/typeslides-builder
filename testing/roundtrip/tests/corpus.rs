//! The corpus round trip fails on an opaque fragment that is a child row of the coverage table,
//! and only on one.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

struct Workdir(PathBuf);

impl Workdir {
    fn new(name: &str) -> Workdir {
        let dir = std::env::temp_dir().join(format!("typeslides-roundtrip-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a work directory");
        Workdir(dir)
    }
}

impl Drop for Workdir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A package holding one tag list whose children are `children`.
fn deck(dir: &Path, name: &str, children: &str) -> PathBuf {
    let path = dir.join(name);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("a deck file"));
    zip.start_file("ppt/tags/tag1.xml", zip::write::SimpleFileOptions::default()).expect("a part");
    write!(zip, r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:tagLst xmlns:p="{P}">{children}</p:tagLst>"#)
        .expect("the part's bytes");
    zip.finish().expect("a finished package");
    path
}

fn run(dir: &Path, deck: &Path, rows: Option<&Path>) -> (Output, String) {
    let list = dir.join("decks.txt");
    std::fs::write(&list, format!("{}\n", deck.display())).expect("a deck list");
    let report = dir.join("report.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_typeslides-roundtrip"));
    command.arg(&list).arg(&report);
    if let Some(rows) = rows {
        command.arg("--rows").arg(rows);
    }
    let output = command.output().expect("the runner starts");
    let report = std::fs::read_to_string(&report).unwrap_or_default();
    (output, report)
}

/// A rows file that declares `p:bogus` in a tag list.
fn rows_declaring_bogus(dir: &Path) -> PathBuf {
    let path = dir.join("rows.json");
    std::fs::write(&path, r#"[["p:CT_TagList", "p:bogus", "Child"], ["p:CT_TagList", "p:tag", "Child"]]"#).expect("a rows file");
    path
}

fn committed_rows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../coverage/rows.json")
}

#[test]
fn a_fragment_that_is_a_row_fails_the_run_and_is_named() {
    let dir = Workdir::new("row");
    let rows = rows_declaring_bogus(&dir.0);
    let (output, report) = run(&dir.0, &deck(&dir.0, "bogus.pptx", r#"<p:tag name="a" val="b"/><p:bogus/>"#), Some(&rows));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("p:bogus in p:CT_TagList"), "{stderr}");
    assert!(report.contains(r#""fragments_by_namespace": {"p": 1}"#), "{report}");
    assert!(report.contains(r#""fragments_that_are_rows": 1"#), "{report}");
}

#[test]
fn a_fragment_that_is_no_row_is_counted_and_passes() {
    let dir = Workdir::new("counted");
    let (output, report) = run(&dir.0, &deck(&dir.0, "bogus.pptx", r#"<p:bogus/>"#), Some(&committed_rows()));
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(report.contains(r#""fragments_by_namespace": {"p": 1}"#), "{report}");
    assert!(report.contains(r#""fragments_that_are_rows": 0"#), "{report}");
}

#[test]
fn without_the_rows_the_fragments_are_only_counted() {
    let dir = Workdir::new("norows");
    let (output, report) = run(&dir.0, &deck(&dir.0, "bogus.pptx", r#"<p:bogus/>"#), None);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(report.contains(r#""fragments_that_are_rows": null"#), "{report}");
}

#[test]
fn a_foreign_namespace_and_a_deck_without_fragments_pass() {
    let dir = Workdir::new("clean");
    let rows = rows_declaring_bogus(&dir.0);
    let foreign = run(&dir.0, &deck(&dir.0, "foreign.pptx", r#"<x:foreign xmlns:x="urn:x"/>"#), Some(&rows));
    assert_eq!(foreign.0.status.code(), Some(0), "{}", String::from_utf8_lossy(&foreign.0.stderr));
    assert!(foreign.1.contains(r#""fragments_by_namespace": {"urn:x": 1}"#), "{}", foreign.1);
    let clean = run(&dir.0, &deck(&dir.0, "clean.pptx", r#"<p:tag name="a" val="b"/>"#), Some(&rows));
    assert_eq!(clean.0.status.code(), Some(0), "{}", String::from_utf8_lossy(&clean.0.stderr));
    assert!(clean.1.contains(r#""fragments_by_namespace": {}"#), "{}", clean.1);
}

/// A Strict deck is written Strict, its percentages as the Strict schemas require ("75%": ISO
/// 29500-1 `s:ST_Percentage` is a string with a percent sign), and the round trip compares it with
/// its source in the transitional form: a source that states the percentages as integers (the Open
/// XML SDK's Strict decks) differs from its copy in nothing.
#[test]
fn a_strict_deck_stating_integer_percentages_round_trips_without_a_difference() {
    let dir = Workdir::new("strict");
    for name in ["main_rpr_strike_dblstrike", "uDbl_rprU_UnderlineDouble"] {
        let deck = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../corpus/decks/open-xml-sdk")
            .join(format!("{name}.pptx"));
        let out = dir.0.join("out");
        std::fs::create_dir_all(&out).expect("an output directory");
        let list = dir.0.join("decks.txt");
        std::fs::write(&list, format!("{}\n", deck.display())).expect("a deck list");
        let report = dir.0.join("report.json");
        let output = Command::new(env!("CARGO_BIN_EXE_typeslides-roundtrip"))
            .arg(&list)
            .arg(&report)
            .arg("--out")
            .arg(&out)
            .output()
            .expect("the runner starts");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{name}: {stdout}{stderr}");
        let written = out.join(deck.to_string_lossy().replace('/', "__"));
        let layout = zip_part(&written, "ppt/slideLayouts/slideLayout1.xml");
        assert!(layout.contains(r#"<a:tint val="75%"/>"#), "{name}: the written layout states percentages as Strict requires");
        assert!(layout.contains("purl.oclc.org"), "{name}: written Strict");
    }
}

fn zip_part(package: &Path, part: &str) -> String {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(package).expect("the written deck")).expect("a zip");
    let mut text = String::new();
    zip.by_name(part).expect("the part").read_to_string(&mut text).expect("UTF-8");
    text
}
