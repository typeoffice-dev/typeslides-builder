//! The app font set at startup: a `$TYPECORE_FONTS` folder that is missing or empty stops
//! every command that measures or draws text before it reads its input, with the first file
//! that did not read, and writes nothing.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::quarterly_copy;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder of its own under the target directory for one test, empty or not there at all.
fn scratch(name: &str, create: bool) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    if create {
        std::fs::create_dir_all(&dir).expect("a folder");
    }
    dir
}

fn text(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

/// `typeslides <args>` with `$TYPECORE_FONTS` naming `fonts` and nothing on standard input.
fn typeslides(args: &[&str], fonts: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env("TYPECORE_FONTS", fonts)
        .stdin(Stdio::null())
        .output()
        .expect("typeslides runs")
}

/// The one line `command` stops with over a set that reads no face in `fonts`.
fn refusal(command: &str, fonts: &Path) -> String {
    format!(
        "typeslides {command}: $TYPECORE_FONTS: the app font set reads no face: app font \
         LiberationSans-Regular.ttf could not be read: {}: ",
        fonts.join("LiberationSans-Regular.ttf").display()
    )
}

/// Every command that measures or draws text, over a copy of the quarterly deck at `deck`,
/// with the folder each writes into so the test can show it stayed empty.
fn commands(deck: &Path, out: &Path, unread: &Path) -> Vec<(&'static str, Vec<String>)> {
    let deck = text(deck).to_string();
    let pptx = text(&repo().join("testing/fixtures/notes/notes.pptx")).to_string();
    let out = text(out).to_string();
    let unread = text(unread).to_string();
    vec![
        (
            "export",
            vec!["export".into(), deck.clone(), format!("{out}/deck.pptx")],
        ),
        (
            "import",
            vec!["import".into(), pptx, format!("{out}/imported")],
        ),
        (
            "render",
            vec![
                "render".into(),
                deck.clone(),
                "--out".into(),
                format!("{out}/slides"),
                "--format".into(),
                "png".into(),
            ],
        ),
        ("check", vec!["check".into(), deck.clone()]),
        ("describe", vec!["describe".into(), deck.clone()]),
        ("layout", vec!["layout".into(), deck.clone()]),
        // The edits file is never read: the font set is.
        ("edit", vec!["edit".into(), deck, "--edits".into(), unread]),
        ("lsp", vec!["lsp".into()]),
    ]
}

fn assert_stops_at_startup(name: &str, fonts: &Path) {
    let deck = quarterly_copy(&format!("{name}-deck"));
    let out = scratch(&format!("{name}-out"), true);
    let unread = out.join("no-such-edits.json");
    for (command, args) in commands(&deck, &out, &unread) {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = typeslides(&args, fonts);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(1),
            "typeslides {command} exits 1; stderr: {stderr}"
        );
        assert!(
            stderr.starts_with(&refusal(command, fonts)),
            "typeslides {command} stops with the first unread file; stderr: {stderr}"
        );
        assert_eq!(
            stderr.lines().count(),
            1,
            "typeslides {command} reports it once; stderr: {stderr}"
        );
        assert!(
            output.stdout.is_empty(),
            "typeslides {command} prints no answer: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    let written: Vec<_> = std::fs::read_dir(&out)
        .expect("the output folder")
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(written.is_empty(), "nothing is written: {written:?}");
}

#[test]
fn a_missing_font_folder_stops_every_text_command_at_startup() {
    assert_stops_at_startup("fonts-missing", &scratch("fonts-missing-folder", false));
}

#[test]
fn an_empty_font_folder_stops_every_text_command_at_startup() {
    assert_stops_at_startup("fonts-empty", &scratch("fonts-empty-folder", true));
}

/// A set that reads is not refused: the check leaves the fetched folder alone.
#[test]
fn the_fetched_font_folder_is_not_refused() {
    let fonts = typecore_font::env::FONTS
        .get()
        .map_or_else(|| repo().join("target/fonts"), PathBuf::from);
    let deck = quarterly_copy("fonts-fetched");
    let output = typeslides(&["check", text(&deck), "--json"], &fonts);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "run TypeCORE's scripts/fetch-fonts.py; stderr: {stderr}"
    );
    assert!(!stderr.contains("reads no face"), "{stderr}");
}
