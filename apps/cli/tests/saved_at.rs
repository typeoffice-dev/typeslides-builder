//! The time the files a command writes say they were saved at: the time of the command, or the one
//! `--saved-at` gives, with which the same deck gives the same bytes.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use zip::ZipArchive;

use crate::common::quarterly_copy;

const AT: &str = "2026-01-02T03:04:05Z";

fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// The text of the element `name` of the core properties of the package at `file`.
fn stated(file: &Path, name: &str) -> String {
    let bytes = std::fs::read(file).expect("the file");
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a package");
    let mut core = String::new();
    zip.by_name("docProps/core.xml")
        .expect("core properties")
        .read_to_string(&mut core)
        .expect("text");
    let (_, rest) = core
        .split_once(&format!("<dcterms:{name} xsi:type=\"dcterms:W3CDTF\">"))
        .expect("the time");
    rest.split('<').next().expect("its text").to_owned()
}

#[test]
fn an_export_says_when_it_was_saved() {
    let deck = quarterly_copy("saved-at-export");
    let out = scratch("saved-at-export-out");
    let export = |name: &str, more: &[&str]| {
        let file = out.join(name);
        let mut args = vec!["export", path(&deck), path(&file)];
        args.extend(more);
        let ran = typeslides(&args);
        assert!(ran.status.success(), "{ran:?}");
        file
    };
    let given = export("given.pptx", &["--saved-at", AT]);
    assert_eq!(stated(&given, "modified"), AT);
    assert_eq!(stated(&given, "created"), AT);
    let again = export("again.pptx", &["--saved-at", AT]);
    assert_eq!(
        std::fs::read(&given).expect("a file"),
        std::fs::read(&again).expect("a file"),
        "the same deck at the same time"
    );
    // The time of the command, which is past every time this test names.
    let now = export("now.pptx", &[]);
    assert!(stated(&now, "modified").as_str() > AT);
}

#[test]
fn a_text_that_is_no_time_is_a_usage_mistake() {
    let deck = quarterly_copy("saved-at-refused");
    let out = scratch("saved-at-refused-out").join("deck.pptx");
    for args in [
        vec!["export", path(&deck), path(&out), "--saved-at", "today"],
        vec![
            "export",
            path(&deck),
            path(&out),
            "--saved-at",
            "2026-01-02T12:04:05+09:00",
        ],
        vec!["batch", path(&deck), "--saved-at", "2026-01-02"],
    ] {
        let ran = typeslides(&args);
        assert_eq!(ran.status.code(), Some(2), "{ran:?}");
        let said = String::from_utf8_lossy(&ran.stderr);
        assert!(
            said.contains("--saved-at takes a time in UTC to the second"),
            "{said}"
        );
    }
    assert!(!out.exists());
}
