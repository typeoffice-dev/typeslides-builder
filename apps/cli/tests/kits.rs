//! Kits through `typeslides` (`docs/design/component-model.md`, 「키트」): `typeslides kit check` installs the
//! harbor kit and refuses a broken one with its reason in the language asked for, and
//! `typeslides kit apply` writes the kit's copy into a new deck's folder, its folders made, and `--none`
//! takes the copy out of it again.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::copy_folder;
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

fn harbor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/kits/harbor")
}

#[test]
fn the_harbor_kit_installs_and_a_broken_one_is_refused_with_its_reason() {
    let out = typeslides(&["kit", "check", path(&harbor()), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(report["installs"], true);
    assert_eq!(report["designs"].as_array().map(Vec::len), Some(4));
    let broken = copy_folder(&harbor(), "kit-broken");
    for file in ["kit.json", "kit.1.json"] {
        let at = broken.join(file);
        let text = std::fs::read_to_string(&at).expect("the record reads");
        std::fs::write(
            &at,
            text.replace(
                "\"defaults\": { \"KpiTile\": \"tile\" }",
                "\"defaults\": { \"KpiTile\": \"ring\" }",
            ),
        )
        .expect("the record writes");
    }
    let out = typeslides(&["kit", "check", path(&broken), "--ui-language", "ko"]);
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("KpiTile의 기본 디자인 ring이(가) 키트에 없습니다"),
        "{text}"
    );
    assert!(text.contains("키트를 설치할 수 없습니다"), "{text}");
}

#[test]
fn applying_the_kit_writes_its_copy_and_no_kit_takes_it_out() {
    let deck = scratch("kit-apply");
    assert!(typeslides(&["new", path(&deck)]).status.success());
    let out = typeslides(&["kit", "apply", path(&deck), path(&harbor()), "--check"]);
    assert!(
        !out.status.success(),
        "the plan changes the deck: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(!deck.join("kits").exists(), "--check writes nothing");
    let out = typeslides(&["kit", "apply", path(&deck), path(&harbor())]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for file in [
        "kits/harbor/kit.json",
        "kits/harbor/master.tsx",
        "kits/harbor/patterns/Cover/designs/plain.tsx",
        "kits/harbor/strings/ko.ftl",
    ] {
        assert!(deck.join(file).is_file(), "{file} is written");
    }
    assert!(!deck.join("kits/harbor/kit.1.json").exists());
    let config = std::fs::read_to_string(deck.join(".typeslides/config.json")).expect("config");
    assert!(config.contains("\"harbor\": 1"), "{config}");
    assert!(typeslides(&["check", path(&deck)]).status.success());
    // Applied already: nothing to change.
    let out = typeslides(&["kit", "apply", path(&deck), path(&harbor()), "--check"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let out = typeslides(&["kit", "apply", path(&deck), "--none"]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !deck.join("kits").exists(),
        "the copy and its folders are taken out"
    );
    let entry = std::fs::read_to_string(deck.join("deck.tsx")).expect("the entry");
    assert!(!entry.contains("HarborMaster"), "{entry}");
    assert!(typeslides(&["check", path(&deck)]).status.success());
}
