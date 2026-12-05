//! The app font set at startup: a `$TYPECORE_FONTS` folder that is missing or empty stops
//! the `decks` tool before it reads a deck, with the first file that did not read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// `decks <list>` over an empty deck list, with `$TYPECORE_FONTS` naming `fonts`.
fn decks(name: &str, fonts: &Path) -> Output {
    let work = scratch(&format!("{name}-work"), true);
    let list = work.join("decks.txt");
    std::fs::write(&list, "").expect("an empty list");
    Command::new(env!("CARGO_BIN_EXE_decks"))
        .arg(&list)
        .env("TYPECORE_FONTS", fonts)
        .output()
        .expect("decks runs")
}

fn assert_stops_at_startup(name: &str, fonts: &Path) {
    let output = decks(name, fonts);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    let expected = format!(
        "$TYPECORE_FONTS: the app font set reads no face: app font \
         LiberationSans-Regular.ttf could not be read: {}: ",
        fonts.join("LiberationSans-Regular.ttf").display()
    );
    assert!(stderr.starts_with(&expected), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "no totals are printed");
}

#[test]
fn a_missing_font_folder_stops_decks_at_startup() {
    assert_stops_at_startup("fonts-missing", &scratch("fonts-missing-folder", false));
}

#[test]
fn an_empty_font_folder_stops_decks_at_startup() {
    assert_stops_at_startup("fonts-empty", &scratch("fonts-empty-folder", true));
}

/// A set that reads is not refused: an empty list runs to its totals.
#[test]
fn the_fetched_font_folder_is_not_refused() {
    let fonts = typecore_font::env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let output = decks("fonts-fetched", &fonts);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("reads no face"),
        "run TypeCORE's scripts/fetch-fonts.py; stderr: {stderr}"
    );
    assert_ne!(output.status.code(), Some(2), "stderr: {stderr}");
}
