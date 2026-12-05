//! `typeslides data`: the data files a new deck reads with their reads and the elements that show
//! them, the cells of one sheet, and a file the folder lacks answered with the nearest one.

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

/// A new deck whose cover subtitle reads a cell of `data/figures.csv`.
fn deck(name: &str) -> PathBuf {
    let deck = scratch(name);
    assert!(typeslides(&["new", path(&deck)]).status.success());
    std::fs::create_dir_all(deck.join("data")).unwrap();
    std::fs::write(deck.join("data/figures.csv"), "구분,값\n매출,12\n고객,40\n").unwrap();
    let cover = deck.join("slides/cover.tsx");
    let text = std::fs::read_to_string(&cover).unwrap();
    let import = text
        .lines()
        .find(|l| l.starts_with("import {"))
        .expect("the cover imports the components")
        .to_string();
    let with_data = import.replacen(" } from", ", data } from", 1);
    let text = text.replacen(
        &import,
        &format!("{with_data}\n\nconst figures = data(\"data/figures.csv\");"),
        1,
    );
    let subtitle = text
        .lines()
        .find(|l| l.contains("<Subtitle"))
        .expect("the cover has a subtitle")
        .to_string();
    let indent: String = subtitle.chars().take_while(|c| *c == ' ').collect();
    let text = text.replacen(
        &subtitle,
        &format!(
            "{indent}<Subtitle>{{figures.cell(\"figures!B2\", {{ format: \"#,##0\" }})}}</Subtitle>"
        ),
        1,
    );
    std::fs::write(&cover, text).unwrap();
    deck
}

#[test]
fn typeslides_data_lists_the_files_their_reads_and_the_elements_that_show_them() {
    let deck = deck("data-sources");
    let out = typeslides(&["data", path(&deck), "--json"]);
    assert!(out.status.success(), "{out:?}");
    let answer = json(&out);
    let file = &answer["files"][0];
    assert_eq!(file["path"], "data/figures.csv");
    assert_eq!(file["kind"], "csv");
    assert_eq!(file["status"], "read");
    assert_eq!(file["sheets"], serde_json::json!(["figures"]));
    let read = &file["uses"][0];
    assert_eq!(read["method"], "cell");
    assert_eq!(read["at"], "figures!B2");
    assert_eq!(read["value"], "12");
    assert_eq!(read["site"]["file"], "slides/cover.tsx");
    let elements = read["elements"].as_array().expect("the elements");
    assert_eq!(elements.len(), 1, "{read}");
    assert!(
        elements[0].as_str().unwrap().ends_with("Subtitle[1]"),
        "{read}"
    );
}

#[test]
fn typeslides_data_reads_the_cells_of_a_sheet() {
    let deck = deck("data-read");
    let out = typeslides(&[
        "data",
        path(&deck),
        "data/figures.csv",
        "--range",
        "A1:B2",
        "--json",
    ]);
    assert!(out.status.success(), "{out:?}");
    let grid = json(&out);
    assert_eq!(grid["sheet"], "figures");
    assert_eq!(grid["range"], "A1:B2");
    assert_eq!(
        grid["rows"],
        serde_json::json!([["구분", "값"], ["매출", 12.0]])
    );
    let missing = typeslides(&["data", path(&deck), "data/figure.csv", "--json"]);
    assert!(!missing.status.success());
    let error = json(&missing);
    assert_eq!(error["kind"], "data");
    assert_eq!(error["nearest"], serde_json::json!(["data/figures.csv"]));
}
