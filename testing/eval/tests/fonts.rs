//! The app font set at startup: a `$TYPECORE_FONTS` folder that is missing or empty stops
//! `typeslides-eval` before it reads its input or writes anything, with the first file that did not
//! read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn eval_root() -> PathBuf {
    typeslides_eval::root()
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

/// `typeslides-eval <args>` with `$TYPECORE_FONTS` naming `fonts`.
fn typeslides_eval(args: &[&str], fonts: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides-eval"))
        .args(args)
        .env("TYPECORE_FONTS", fonts)
        .output()
        .expect("typeslides-eval runs")
}

/// The start of the one line `typeslides-eval` stops with over a set that reads no face in `fonts`.
fn refusal(fonts: &Path) -> String {
    format!(
        "typeslides-eval: TYPECORE_FONTS: the app font set reads no face: app font \
         LiberationSans-Regular.ttf could not be read: {}: ",
        fonts.join("LiberationSans-Regular.ttf").display()
    )
}

fn assert_refused(args: &[&str], fonts: &Path) {
    let output = typeslides_eval(args, fonts);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{args:?}; stderr: {stderr}");
    assert!(
        stderr.starts_with(&refusal(fonts)),
        "{args:?} stops with the first unread file; stderr: {stderr}"
    );
    assert_eq!(stderr.lines().count(), 1, "{args:?}; stderr: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?} prints no answer");
}

fn assert_stops_at_startup(name: &str, fonts: &Path) {
    let out = scratch(&format!("{name}-out"), false);
    let session = eval_root().join("sessions/new-three-mistakes.json");
    // Neither input is read: the font set comes first.
    assert_refused(
        &["run", "--out", out.to_str().expect("a UTF-8 path")],
        fonts,
    );
    assert!(
        !out.exists(),
        "a run over no font set creates no output folder"
    );
    assert_refused(&["score", "no-such-run.json"], fonts);
    assert_refused(&["replay", session.to_str().expect("a UTF-8 path")], fonts);
}

#[test]
fn a_missing_font_folder_stops_typeslides_eval_at_startup() {
    assert_stops_at_startup("fonts-missing", &scratch("fonts-missing-folder", false));
}

#[test]
fn an_empty_font_folder_stops_typeslides_eval_at_startup() {
    assert_stops_at_startup("fonts-empty", &scratch("fonts-empty-folder", true));
}

/// A set that reads is not refused: `score` goes on to read its input and fails on that.
#[test]
fn the_fetched_font_folder_is_not_refused() {
    let fonts = typecore_font::env::FONTS
        .get()
        .map_or_else(|| eval_root().join("../../target/fonts"), PathBuf::from);
    let output = typeslides_eval(&["score", "no-such-run.json"], &fonts);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no-such-run.json"),
        "run TypeCORE's scripts/fetch-fonts.py; stderr: {stderr}"
    );
    assert!(!stderr.contains("reads no face"), "{stderr}");
}
