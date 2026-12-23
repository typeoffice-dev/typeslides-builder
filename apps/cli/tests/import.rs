//! `typeslides import` (`docs/design/import-restructuring.md`): the import settings file reaches the
//! restructurer, a settings file with a field it does not know is refused, and `--template`
//! writes the theme, masters and slide layouts without slides.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh folder of the test's own under the target directory.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("typeslides-import")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    dir
}

/// The quarterly deck written as a PPTX in `dir`, as PowerPoint content would arrive.
fn quarterly(dir: &Path) -> PathBuf {
    let files =
        typeslides_doc::read_folder(&repo().join("testing/decks/quarterly")).expect("reads");
    let bytes = typeslides_doc::export_pptx(&files, typeslides_doc::ENTRY, None).expect("exports");
    let path = dir.join("quarterly.pptx");
    std::fs::write(&path, bytes).expect("writes");
    path
}

fn import(dir: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("import")
        .arg(quarterly(dir))
        .arg(dir.join("deck"))
        .args(extra)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn report(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The repeat threshold and the residue threshold a settings file states are the ones the
/// restructurer uses: with no repeat reaching the one and no residue under the other, R12
/// and R5 apply to nothing, where the defaults apply both.
#[test]
fn the_settings_file_sets_the_thresholds() {
    let dir = scratch("settings");
    let default = import(&dir, &[]);
    assert!(default.status.success(), "{}", report(&default));
    assert!(
        report(&default).contains("restructured: R12: ")
            && !report(&default).contains("restructured: R12: 0 applied"),
        "{}",
        report(&default)
    );
    assert!(
        report(&default).contains("restructured: R5: ")
            && !report(&default).contains("restructured: R5: 0 applied"),
        "{}",
        report(&default)
    );
    let settings = dir.join("settings.json");
    std::fs::write(&settings, r#"{ "repeat": 1000, "residueRatio": 0 }"#).expect("writes");
    let tuned = scratch("settings-tuned");
    let out = import(&tuned, &["--settings", settings.to_str().expect("a path")]);
    assert!(out.status.success(), "{}", report(&out));
    assert!(!tuned.join("deck/styles.ts").exists(), "{}", report(&out));
    assert!(!tuned.join("deck/components").exists(), "{}", report(&out));
    for code in ["R12", "R5"] {
        let line = format!("restructured: {code}: ");
        let stated = report(&out)
            .lines()
            .find(|l| l.contains(&line))
            .map(str::to_string);
        assert!(
            stated.as_deref().is_none_or(|l| l.contains(": 0 applied")),
            "{}",
            report(&out)
        );
    }
}

/// A settings file naming a field the import does not take is refused, not ignored.
#[test]
fn a_settings_file_with_an_unknown_field_is_refused() {
    let dir = scratch("unknown");
    let settings = dir.join("settings.json");
    std::fs::write(&settings, r#"{ "repeats": 2 }"#).expect("writes");
    let out = import(&dir, &["--settings", settings.to_str().expect("a path")]);
    assert!(!out.status.success());
    assert!(report(&out).contains("repeats"), "{}", report(&out));
}

/// `--template` writes a template deck: the masters with their slide layouts and theme,
/// and no slide.
#[test]
fn a_template_import_writes_no_slides() {
    let dir = scratch("template");
    let out = import(&dir, &["--template"]);
    assert!(out.status.success(), "{}", report(&out));
    let deck = dir.join("deck");
    assert!(deck.join("masters").is_dir());
    assert!(!deck.join("slides").exists());
    let entry = std::fs::read_to_string(deck.join("deck.tsx")).expect("deck.tsx");
    // The notes master's `SlideNumber` begins with the same letters.
    let slide = |at: usize| {
        let after = entry[at + "<Slide".len()..].chars().next();
        !after.is_some_and(|c| c.is_ascii_alphanumeric())
    };
    assert!(
        !entry.match_indices("<Slide").any(|(at, _)| slide(at)),
        "{entry}"
    );
}
