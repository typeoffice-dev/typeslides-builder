//! Document variants through `typeslides` (`docs/design/deck-inputs.md`, 「내보내기와 질의」): `typeslides variants`
//! reports each option's state, `typeslides check --variant` checks a variant's build, and `typeslides export`
//! writes one selection or every combination under the names the design gives.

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
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// A new deck with a language and an audience option, the language's file translating none of
/// its paragraphs.
fn variant_deck(name: &str) -> PathBuf {
    let parent = scratch(name);
    let deck = parent.join("report");
    let out = typeslides(&["new", path(&deck)]);
    assert!(out.status.success(), "{out:?}");
    std::fs::create_dir_all(deck.join(".typeslides")).expect("a folder");
    std::fs::write(
        deck.join(".typeslides/config.json"),
        r#"{ "variants": {
              "language": [{ "id": "en", "label": "English", "lang": "en-US" }],
              "audience": [{ "id": "exec", "label": "임원용" }] } }"#,
    )
    .expect("the config");
    std::fs::create_dir_all(deck.join("variants/language")).expect("a folder");
    std::fs::write(deck.join("variants/language/en.json"), "{}").expect("a variant file");
    deck
}

#[test]
fn variants_reports_each_option_and_check_reports_a_variant_build() {
    let deck = variant_deck("variants-report");
    let out = typeslides(&["variants", path(&deck), "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report = json(&out);
    assert_eq!(report["axes"][1]["axis"], "language");
    let en = &report["axes"][1]["options"][0];
    assert_eq!(en["id"], "en");
    let missing = en["missing"].as_array().expect("missing units");
    assert!(!missing.is_empty(), "{en}");
    assert!(missing[0]["key"].as_str().unwrap().ends_with("@$text"));

    let out = typeslides(&["check", path(&deck), "--variant", "language=en", "--json"]);
    assert!(out.status.success(), "warnings only: {out:?}");
    let found = json(&out)["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "translation-missing")
        .count();
    assert_eq!(found, missing.len());
    // The variant's measurements are kept apart from the default's, and taken back alike.
    let kept: Vec<_> = std::fs::read_dir(deck.join(".typeslides/measures"))
        .expect("the variants' measurements")
        .collect();
    assert_eq!(kept.len(), 1);
    let again = typeslides(&["check", path(&deck), "--variant", "language=en", "--json"]);
    assert_eq!(
        again.stdout, out.stdout,
        "the same check from kept measurements"
    );
    let out = typeslides(&["check", path(&deck), "--json"]);
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("translation-missing"),
        "the default build translates nothing"
    );
    // An option the settings lack is refused.
    let out = typeslides(&["check", path(&deck), "--variant", "language=fr", "--json"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("variant-invalid"));
    let out = typeslides(&["check", path(&deck), "--variant", "colour=red"]);
    assert_eq!(out.status.code(), Some(2), "a usage mistake");
}

#[test]
fn export_writes_a_selection_or_every_combination_under_its_name() {
    let deck = variant_deck("variants-export");
    let all = deck.parent().unwrap().join("all");
    let out = typeslides(&["export", path(&deck), path(&all), "--all-variants"]);
    assert!(out.status.success(), "{out:?}");
    let mut names: Vec<String> = std::fs::read_dir(&all)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "report (English · 임원용).pptx",
            "report (English).pptx",
            "report (임원용).pptx",
            "report.pptx",
        ]
    );
    for name in &names {
        let bytes = std::fs::read(all.join(name)).unwrap();
        assert!(bytes.starts_with(b"PK"), "{name} is a package");
    }
    let one = deck.parent().unwrap().join("one");
    std::fs::create_dir_all(&one).unwrap();
    let out = typeslides(&[
        "export",
        path(&deck),
        path(&one),
        "--variant",
        "audience=exec",
    ]);
    assert!(out.status.success(), "{out:?}");
    assert!(one.join("report (임원용).pptx").is_file());
    let out = typeslides(&[
        "export",
        path(&deck),
        path(&one),
        "--variant",
        "audience=exec",
        "--all-variants",
    ]);
    assert_eq!(out.status.code(), Some(2));
}
