//! Library versions through `typeslides` (`docs/design/deck-inputs.md`, the versions of library
//! components): a pin in the deck config the library lacks is an error at its key, a deck at
//! the newest versions has nothing to update, and an update the library cannot make is refused.
//! The library holds one version of every component, so the updates that carry a call across a
//! rename are tested on the library's functions (`typeslides-lang`, tests/versions.rs).

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{copy_folder, quarterly_copy};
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

/// A new deck with a figure tile on its cover slide.
fn deck(name: &str) -> PathBuf {
    let deck = scratch(name);
    assert!(typeslides(&["new", path(&deck)]).status.success());
    let cover = deck.join("slides/cover.tsx");
    let text = std::fs::read_to_string(&cover).expect("the cover reads");
    let text = text
        .replacen(
            "import { CenteredTitle, Slide, Subtitle } from \"@typeslides/components\";",
            "import { CenteredTitle, Slide, Subtitle } from \"@typeslides/components\";\nimport { KpiTile } from \"@typeslides/library\";",
            1,
        )
        .replacen(
            "      <Subtitle>Third quarter, 2026</Subtitle>",
            "      <Subtitle>Third quarter, 2026</Subtitle>\n      <KpiTile key=\"kpi\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"Revenue\" value=\"$41M\" />",
            1,
        );
    assert!(text.contains("<KpiTile"), "the tile is on the cover");
    std::fs::write(&cover, text).expect("the cover writes");
    deck
}

fn config(deck: &Path, text: &str) {
    std::fs::create_dir_all(deck.join(".typeslides")).expect("the folder");
    std::fs::write(deck.join(".typeslides/config.json"), text).expect("the config writes");
}

#[test]
fn a_pin_the_library_lacks_is_an_error_at_its_key() {
    let deck = deck("versions-unknown");
    config(&deck, "{\n  \"library\": {\n    \"KpiTile\": 9\n  }\n}\n");
    let out = typeslides(&["check", path(&deck), "--json"]);
    assert!(!out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    let found = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|d| d["code"] == "library-version-unknown")
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(found["source"]["file"], ".typeslides/config.json");
    assert_eq!(found["source"]["line"], 3);
    assert_eq!(found["actual"], "9");
    assert_eq!(found["expected"][0], "1");
}

#[test]
fn a_deck_at_the_newest_versions_has_nothing_to_update() {
    let deck = deck("versions-current");
    let out = typeslides(&["upgrade-components", path(&deck), "--check"]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let before = std::fs::read_to_string(deck.join("slides/cover.tsx")).expect("reads");
    let config = std::fs::read_to_string(deck.join(".typeslides/config.json")).expect("reads");
    let out = typeslides(&["upgrade-components", path(&deck)]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(deck.join("slides/cover.tsx")).expect("reads"),
        before
    );
    assert_eq!(
        std::fs::read_to_string(deck.join(".typeslides/config.json")).expect("reads"),
        config
    );
}

#[test]
fn an_update_of_a_component_the_library_lacks_is_refused() {
    let deck = deck("versions-ghost");
    let out = typeslides(&["upgrade-components", path(&deck), "--component", "Ghost"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("Ghost is no library component"), "{err}");
}

#[test]
fn a_swap_on_a_deck_that_pins_the_library_still_swaps() {
    let deck = deck("versions-swap");
    config(
        &deck,
        "{ \"library\": { \"KpiTile\": 1, \"KpiTile/basic\": 1 } }\n",
    );
    let check = typeslides(&["check", path(&deck), "--json"]);
    let report: Value = serde_json::from_slice(&check.stdout).expect("JSON");
    assert_eq!(report["errors"], 0, "{report}");
    let element = "Presentation[0]/Slide[\"cover\"]/KpiTile[\"kpi\"]";
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--element",
        element,
        "--design",
        "headline",
    ]);
    assert!(
        out.status.success(),
        "{out:?}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(deck.join("slides/cover.tsx")).expect("reads");
    assert!(text.contains("design=\"headline\""), "{text}");
}

#[test]
fn a_package_whose_screen_text_lacks_a_message_is_a_warning_with_its_language_and_key() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/library");
    let out = typeslides(&["check-designs", path(&library), "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(report["diagnostics"], serde_json::json!([]));

    let package = copy_folder(&library, "versions-package");
    let ko = package.join("components/KpiTile/strings/ko.ftl");
    let text = std::fs::read_to_string(&ko).expect("reads");
    std::fs::write(
        &ko,
        text.replacen("setting-valueSize = 수치 글자 크기\n", "", 1),
    )
    .expect("writes");
    let out = typeslides(&["check-designs", path(&package), "--json"]);
    // A warning does not fail the command.
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(report["errors"], 0);
    assert_eq!(report["warnings"], 1, "{report}");
    let found = &report["diagnostics"][0];
    assert_eq!(found["code"], "library-text-missing");
    assert_eq!(
        found["expected"],
        serde_json::json!(["ko", "setting-valueSize"])
    );

    // Another failure is a library-invalid error and fails the command.
    let quote = package.join("components/Quote/component.json");
    let text = std::fs::read_to_string(&quote).expect("reads");
    std::fs::write(
        &quote,
        text.replacen("A quote and who said or wrote it.", "", 1),
    )
    .expect("writes");
    let out = typeslides(&["check-designs", path(&package)]);
    assert!(!out.status.success());
    assert!(
        stdout_text(&out).contains("library-invalid"),
        "{}",
        stdout_text(&out)
    );
    std::fs::remove_dir_all(&package).expect("the copy is removed");
}

fn stdout_text(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("UTF-8")
}

#[test]
fn an_unpinned_deck_that_calls_components_with_a_newer_version_is_moved_to_it() {
    let deck = quarterly_copy("versions-update");
    let pinned = std::fs::read_to_string(deck.join(".typeslides/config.json")).expect("reads");
    // The quarterly deck pins the newest contracts, which an unpinned deck moves to.
    let expected: Value = serde_json::from_str(&pinned).expect("JSON");
    std::fs::remove_file(deck.join(".typeslides/config.json")).expect("removed");
    // The quarterly deck states `descr`, which version 1 of its charts does not take.
    let checked = typeslides(&["check", path(&deck), "--json"]);
    assert!(!checked.status.success());
    let waiting = typeslides(&["upgrade-components", path(&deck), "--check"]);
    assert_eq!(waiting.status.code(), Some(1), "{waiting:?}");
    let listed = stdout_text(&waiting);
    let newest = &expected["library"]["BarChart"];
    assert!(
        listed.contains(&format!("BarChart: contract 1 to {newest}")),
        "{listed}"
    );
    assert!(listed.contains("PieChart"), "{listed}");
    // A check writes nothing.
    assert!(!deck.join(".typeslides/config.json").exists());
    let moved = typeslides(&["upgrade-components", path(&deck)]);
    assert!(
        moved.status.success(),
        "{moved:?}\n{}",
        String::from_utf8_lossy(&moved.stderr)
    );
    let written: Value = serde_json::from_str(
        &std::fs::read_to_string(deck.join(".typeslides/config.json")).expect("made"),
    )
    .expect("JSON");
    assert_eq!(
        written["library"]["BarChart"],
        expected["library"]["BarChart"]
    );
    assert_eq!(written["library"]["PieChart/basic"], 2);
    let checked = typeslides(&["check", path(&deck), "--json"]);
    let report: Value = serde_json::from_slice(&checked.stdout).expect("JSON");
    assert_eq!(report["errors"], 0, "{report}");
    assert!(
        typeslides(&["upgrade-components", path(&deck), "--check"])
            .status
            .success()
    );
    std::fs::remove_dir_all(&deck).expect("the copy is removed");
}
