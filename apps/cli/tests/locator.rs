//! `--at <locator>` on the quarterly deck (`slides/x.tsx:7#slide/element`, `deck.pptx#sld256/sp7`): `typeslides layout` and `typeslides describe` find the element a
//! locator names in a deck folder and in a PPTX file, after the slides are reordered, and in
//! `typeslides watch`; a locator that matches nothing exits 1 with the `locator` error.

use crate::common;

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::quarterly_copy;
use serde_json::Value;

/// `typeslides <args>` without the app font set.
fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

/// The locator of the element keyed `element` on the slide keyed `slide`, as `typeslides` finds it.
fn locator_of(deck: &Path, slide: &str, element: &str) -> String {
    let at = format!("x.tsx#{slide}/{element}");
    let out = typeslides(&["layout", path(deck), "--at", &at, "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    json(&out)["found"].as_str().expect("a locator").to_string()
}

#[test]
fn layout_at_a_locator_reports_the_element_it_names_and_how_it_was_found() {
    let deck = quarterly_copy("locator-layout");
    let locator = locator_of(&deck, "summary", "points");
    assert!(
        locator.starts_with("slides/summary.tsx:7#summary/points  (slide 7, element 2, @"),
        "{locator}"
    );
    let found = json(&typeslides(&[
        "layout",
        path(&deck),
        "--at",
        &locator,
        "--json",
    ]));
    assert_eq!(found["slide"], 7);
    assert_eq!(found["slide_by"], "key-and-hash");
    assert_eq!(found["same_content"], true);
    assert_eq!(found["element_by"], "key");
    assert_eq!(found["layout"]["key"], "points");
    assert_eq!(found["found"], locator.as_str());
    assert!(
        found["text"]
            .as_str()
            .unwrap()
            .starts_with("매출 12% 증가\n"),
        "{found}"
    );

    let text = typeslides(&["layout", path(&deck), "--at", &locator]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.starts_with("slide 7 (summary), found by key-and-hash\n"),
        "{text}"
    );
    assert!(text.contains("  points at 1.27, 4.45"), "{text}");
    assert!(text.contains("    source: slides/summary.tsx:7"), "{text}");
    assert!(text.contains("  | 매출 12% 증가\n"), "{text}");

    let described = json(&typeslides(&[
        "describe",
        path(&deck),
        "--at",
        &locator,
        "--json",
    ]));
    assert_eq!(described["context"]["key"], "summary");
    assert_eq!(described["context"]["title"], "요약");
}

#[test]
fn a_locator_finds_its_slide_after_the_slides_are_reordered_and_warns_when_it_changed() {
    let deck = quarterly_copy("locator-reorder");
    let locator = locator_of(&deck, "summary", "table");
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let reordered = source.replacen("      <Results />\n", "", 1).replacen(
        "      <Summary />\n",
        "      <Summary />\n      <Results />\n",
        1,
    );
    std::fs::write(&entry, reordered).unwrap();
    let found = json(&typeslides(&[
        "layout",
        path(&deck),
        "--at",
        &locator,
        "--json",
    ]));
    assert_eq!(found["slide"], 6, "the summary moved up");
    assert_eq!(found["slide_by"], "key-and-hash");
    assert_eq!(found["layout"]["key"], "table");

    let slide = deck.join("slides/summary.tsx");
    let text = std::fs::read_to_string(&slide).unwrap();
    std::fs::write(&slide, text.replacen("재고 회전 개선", "재고 회전 유지", 1)).unwrap();
    let out = typeslides(&["layout", path(&deck), "--at", &locator]);
    assert!(out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("warning: slide 6 changed since the locator was made"),
        "{stderr}"
    );
}

#[test]
fn a_locator_copied_from_a_pptx_names_the_shape_by_number_and_resolves_in_the_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("locator-pptx");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pptx = dir.join("quarterly.pptx");
    let deck = quarterly_copy("locator-pptx-deck");
    assert!(
        typeslides(&["export", path(&deck), path(&pptx)])
            .status
            .success()
    );
    let found = json(&typeslides(&[
        "layout",
        path(&pptx),
        "--at",
        "quarterly.pptx#sld262/2",
        "--json",
    ]));
    let locator = found["found"].as_str().unwrap().to_string();
    assert!(locator.starts_with("quarterly.pptx#sld262/sp"), "{locator}");
    assert!(locator.contains("  (slide 7, @"), "{locator}");
    let again = json(&typeslides(&[
        "describe",
        path(&pptx),
        "--at",
        &locator,
        "--json",
    ]));
    assert_eq!(again["slide_by"], "key-and-hash");
    assert_eq!(again["element_by"], "shape");
    assert_eq!(again["location"], serde_json::json!([1]));
}

#[test]
fn a_locator_that_matches_nothing_or_does_not_read_exits_1() {
    let deck = quarterly_copy("locator-nothing");
    let out = typeslides(&[
        "layout",
        path(&deck),
        "--at",
        "x.tsx#summary/nowhere",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let error = json(&out);
    assert_eq!(error["kind"], "locator");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("slide 7 has no element"),
        "{error}"
    );
    let out = typeslides(&["describe", path(&deck), "--at", "slide 3", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["kind"], "locator");
}

#[test]
fn watch_answers_a_locator_query_with_the_rest_of_the_line() {
    let deck = quarterly_copy("locator-watch");
    let locator = locator_of(&deck, "motion", "inner");
    let mut child = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(["watch", path(&deck)])
        .env_remove("TYPECORE_FONTS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("typeslides runs");
    let mut stdin = child.stdin.take().expect("a stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("a stdout")).lines();
    let mut ask = |query: &str| -> Value {
        writeln!(stdin, "{query}").expect("the query is written");
        let line = lines.next().expect("an answer").expect("a line");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    };
    let layout = ask(&format!("layout --at {locator}"));
    assert_eq!(layout["layout"]["key"], "inner");
    assert_eq!(layout["location"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        layout,
        json(&typeslides(&[
            "layout",
            path(&deck),
            "--at",
            &locator,
            "--json"
        ]))
    );
    let described = ask(&format!("describe --at {locator}"));
    assert_eq!(described["context"]["key"], "motion");
    assert_eq!(ask("check --at x.tsx#cover")["kind"], "query-invalid");
    drop(stdin);
    assert!(child.wait().expect("typeslides ends").success());
}
