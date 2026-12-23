//! `typeslides upgrade-components` imports TypeSlides' packages where a deck imports TypeSlides's
//! names, and `--check` says an update is waiting while one does.

use crate::common;

use std::path::Path;
use std::process::{Command, Output};

use common::quarterly_copy;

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

/// Every module of the deck whose text names one of the packages, by path.
fn importing(deck: &Path, name: &str) -> usize {
    let mut found = 0;
    let mut folders = vec![deck.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let p = entry.path();
            if p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            {
                continue;
            }
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|e| e == "tsx")
                && std::fs::read_to_string(&p).unwrap().contains(name)
            {
                found += 1;
            }
        }
    }
    found
}

#[test]
fn the_upgrade_imports_the_packages_by_their_names() {
    let deck = quarterly_copy("import-renamed-upgrade");
    let now = importing(&deck, "\"@typeslides/");
    assert!(now > 1);
    let mut folders = vec![deck.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|e| e == "tsx") {
                let text = std::fs::read_to_string(&p).unwrap();
                std::fs::write(&p, text.replace("\"@typeslides/", "\"@slideglance/")).unwrap();
            }
        }
    }
    assert_eq!(importing(&deck, "\"@slideglance/"), now);
    let checked = typeslides(&["upgrade-components", path(&deck), "--check"]);
    assert!(
        !checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stdout)
    );
    let upgraded = typeslides(&["upgrade-components", path(&deck)]);
    assert!(
        upgraded.status.success(),
        "{}",
        String::from_utf8_lossy(&upgraded.stderr)
    );
    assert_eq!(importing(&deck, "\"@slideglance/"), 0);
    assert_eq!(importing(&deck, "\"@typeslides/"), now);
}
