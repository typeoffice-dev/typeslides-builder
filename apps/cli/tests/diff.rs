//! `typeslides diff` and `typeslides suggest` (`docs/design/deck-inputs.md`, 「두 빌드의 요소 차이」, 「돌아온
//! PPTX의 대응」, 「가져오기 정리 항목」): a title edit is one changed field of its slide, a PPTX
//! exported from a deck and read back unchanged maps to no edit, and an authored deck has no
//! cleanup item.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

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

fn json(out: &Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("the answer is JSON")
}

/// A new deck, and a copy of it whose cover title reads otherwise.
fn decks(name: &str) -> (PathBuf, PathBuf) {
    let before = scratch(&format!("{name}-before"));
    assert!(typeslides(&["new", path(&before)]).status.success());
    let after = scratch(&format!("{name}-after"));
    assert!(typeslides(&["new", path(&after)]).status.success());
    let cover = after.join("slides/cover.tsx");
    let text = std::fs::read_to_string(&cover).expect("the cover reads");
    let edited = text.replacen("<CenteredTitle>", "<CenteredTitle>New ", 1);
    assert_ne!(edited, text, "the cover has a centered title");
    std::fs::write(&cover, edited).expect("the cover writes");
    (before, after)
}

#[test]
fn a_title_edit_is_one_changed_field_of_its_slide() {
    let (before, after) = decks("diff-title");
    let diff = json(&typeslides(&[
        "diff",
        path(&before),
        path(&after),
        "--json",
    ]));
    let slides = diff["slides"].as_array().expect("slides");
    assert_eq!(slides.len(), 1, "{diff:#}");
    assert_eq!(slides[0]["change"], "changed");
    let changed = slides[0]["changed"].as_array().expect("changed elements");
    let fields: Vec<&Value> = changed
        .iter()
        .flat_map(|e| e["fields"].as_array().into_iter().flatten())
        .collect();
    assert_eq!(fields.len(), 1, "{diff:#}");
    assert!(
        fields[0]["right"]
            .as_str()
            .is_some_and(|t| t.starts_with("New ")),
        "{diff:#}"
    );
    assert_eq!(fields[0]["origin"]["kind"], "literal", "{diff:#}");
    assert_eq!(diff["compared"], 1, "only the edited slide is compared");
}

#[test]
fn a_pptx_read_back_unchanged_maps_to_no_edit() {
    let (deck, _) = decks("diff-returned");
    let pptx = scratch("diff-returned.pptx");
    let export = typeslides(&["export", path(&deck), path(&pptx)]);
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let changes = json(&typeslides(&["diff", path(&deck), path(&pptx), "--json"]));
    assert_eq!(changes["edits"], Value::Array(Vec::new()), "{changes:#}");
}

#[test]
fn an_authored_deck_has_no_cleanup_item() {
    let (deck, _) = decks("suggest-authored");
    let items = json(&typeslides(&["suggest", path(&deck), "--json"]));
    assert_eq!(items, Value::Array(Vec::new()));
}
