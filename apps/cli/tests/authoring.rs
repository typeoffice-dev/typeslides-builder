//! Authoring with `typeslides` and the deck folder alone (`docs/design/agent-authoring.md`,
//! 「CLI로만 쓸 때」): a new deck, the catalog's files a card or a pattern names, the slides
//! a render picks, what a kept edit changed, and output read by a reader that stops early.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// A folder under the target directory named for one test, removed first.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `typeslides <args>` without the app font set.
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

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("UTF-8 output")
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            stdout(out),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

#[test]
fn a_new_deck_builds_and_takes_a_pattern_module_as_a_slide() {
    let deck = scratch("new-deck");
    let out = typeslides(&["new", path(&deck)]);
    assert!(out.status.success(), "{out:?}");
    let out = typeslides(&["check", path(&deck), "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    assert_eq!(json(&out)["errors"], 0);
    // The measurements kept for the next run stay out of version control.
    let ignored = std::fs::read_to_string(deck.join(".gitignore")).expect("a .gitignore");
    assert!(
        ignored.lines().any(|l| l == ".typeslides/measures.json"),
        "{ignored}"
    );
    assert!(deck.join(".typeslides/measures.json").is_file());

    // Every pattern is built on the new deck's master: its example placed as it is builds.
    let pattern = typeslides(&["catalog", "file", "catalog/examples/TwoOptions.tsx"]);
    assert!(pattern.status.success());
    std::fs::write(deck.join("slides/options.tsx"), &pattern.stdout).expect("a slide");
    let entry = std::fs::read_to_string(deck.join("deck.tsx")).expect("the entry");
    let entry = entry
        .replace(
            "import Cover from \"./slides/cover\";\n",
            "import Cover from \"./slides/cover\";\nimport Options from \"./slides/options\";\n",
        )
        .replace("    <Cover />\n", "    <Cover />\n    <Options />\n");
    std::fs::write(deck.join("deck.tsx"), entry).expect("the entry is written");
    let out = typeslides(&["describe", path(&deck), "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    let keys: Vec<Value> = json(&out)["slides"]
        .as_array()
        .expect("slides")
        .iter()
        .map(|s| s["key"].clone())
        .collect();
    assert_eq!(keys, ["cover", "two-options"]);

    let out = typeslides(&["new", path(&deck)]);
    assert_eq!(out.status.code(), Some(1), "a folder with files is refused");
}

/// `--lang` declares the deck's text language in its entry; a word that is no language tag is a
/// usage mistake and writes nothing.
#[test]
fn a_new_deck_declares_the_language_it_is_asked_for() {
    let deck = scratch("new-deck-lang");
    let out = typeslides(&["new", path(&deck), "--lang", "ko-KR"]);
    assert!(out.status.success(), "{out:?}");
    let entry = std::fs::read_to_string(deck.join("deck.tsx")).expect("the entry");
    assert!(
        entry.contains(
            "defaultTextStyle={{ defPPr: { defRPr: { lang: \"ko-KR\" } }, ...exampleTextLevels }}"
        ),
        "{entry}"
    );
    let out = typeslides(&["check", path(&deck), "--json"]);
    assert_eq!(json(&out)["errors"], 0, "{}", stdout(&out));
    let wrong = scratch("new-deck-wrong-lang");
    let out = typeslides(&["new", path(&wrong), "--lang", "korean"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!wrong.join("deck.tsx").exists());
}

#[test]
fn the_catalog_serves_the_files_its_cards_and_patterns_name() {
    let out = typeslides(&["catalog", "file", "catalog/guide.md"]);
    assert!(out.status.success());
    assert!(stdout(&out).starts_with("# TypeSlides authoring guide"));

    let hits = json(&typeslides(&["catalog", "patterns", "compare", "--json"]));
    let example = hits[0]["example"].as_str().expect("an example path");
    let out = typeslides(&["catalog", "file", example, "--json"]);
    assert!(out.status.success());
    assert!(
        json(&out)["text"]
            .as_str()
            .is_some_and(|t| t.contains("<Slide"))
    );
    let schema = hits[0]["schema"].as_str().expect("a schema path");
    let out = typeslides(&["catalog", "file", schema]);
    serde_json::from_str::<Value>(&stdout(&out)).expect("the pattern's schema");

    let card = json(&typeslides(&["catalog", "show", "TextBox", "--json"]));
    let example = card["content"]["examples"][0].as_str().expect("an example");
    assert!(typeslides(&["catalog", "file", example]).status.success());

    for schema in [
        "catalog/plan.schema.json",
        "catalog/glossary.schema.json",
        "catalog/responses/edit-request.schema.json",
    ] {
        let out = typeslides(&["catalog", "file", schema]);
        let text = stdout(&out);
        serde_json::from_str::<Value>(&text).expect("a schema");
    }

    let paths = json(&typeslides(&["catalog", "file", "--json"]));
    assert!(
        paths
            .as_array()
            .expect("paths")
            .contains(&Value::from("catalog/guide.md"))
    );

    let out = typeslides(&["catalog", "file", "catalog/examples/Cover.tx", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let error = json(&out);
    assert_eq!(error["kind"], "unknown-file");
    assert_eq!(error["nearest"][0], "catalog/examples/Cover.tsx");
}

#[test]
fn render_draws_the_slides_it_names_numbered_by_their_place() {
    let deck = scratch("render-picked");
    assert!(typeslides(&["new", path(&deck)]).status.success());
    let module = typeslides(&["catalog", "file", "catalog/examples/Closing.tsx"]);
    std::fs::write(deck.join("slides/closing.tsx"), &module.stdout).expect("a slide");
    let entry = std::fs::read_to_string(deck.join("deck.tsx")).expect("the entry");
    let entry = entry
        .replace(
            "import Cover from \"./slides/cover\";\n",
            "import Cover from \"./slides/cover\";\nimport Closing from \"./slides/closing\";\n",
        )
        .replace("    <Cover />\n", "    <Cover />\n    <Closing />\n");
    std::fs::write(deck.join("deck.tsx"), entry).expect("the entry is written");

    let out_dir = deck.join("out");
    let out = typeslides(&[
        "render",
        path(&deck),
        "--out",
        path(&out_dir),
        "--format",
        "svg",
        "--slide",
        "closing",
    ]);
    assert!(out.status.success(), "{out:?}");
    let mut written: Vec<String> = std::fs::read_dir(&out_dir)
        .expect("the output")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    written.sort();
    assert_eq!(written, ["slide-2.svg"]);

    let out = typeslides(&[
        "render",
        path(&deck),
        "--out",
        path(&out_dir),
        "--format",
        "svg",
        "--slide",
        "nothing",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("its slides are cover, closing"));
}

#[test]
fn a_kept_edit_says_what_it_changed() {
    let deck = scratch("edit-changed");
    assert!(typeslides(&["new", path(&deck)]).status.success());
    let layout = json(&typeslides(&["layout", path(&deck), "--json"]));
    let title = layout["slides"][0]["elements"][0]["path"].clone();
    let request = serde_json::json!({ "edits": [{
        "op": "set-prop",
        "target": { "element": title },
        "prop": "frame",
        "value": "{ x: \"2cm\", y: \"2cm\", width: \"20cm\", height: \"3cm\" }",
    }] });
    let edits = deck.join("edits.json");
    std::fs::write(&edits, request.to_string()).expect("the edits");
    let out = typeslides(&["edit", path(&deck), "--edits", path(&edits)]);
    let text = stdout(&out);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("changed: cover/"), "{text}");
    let changed = text
        .lines()
        .find(|l| l.starts_with("changed: "))
        .expect("a change");
    assert!(changed.contains("frame"), "{text}");
}

#[test]
fn a_reader_that_stops_early_ends_typeslides_without_a_panic() {
    // Both answers are far larger than a pipe's buffer, so typeslides is still writing when the
    // reader goes: one printed as JSON, one written as it is.
    stops_early(&["catalog", "file", "catalog/cards.json", "--json"]);
    stops_early(&["catalog", "file", "catalog/cards.json"]);
}

fn stops_early(args: &[&str]) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("typeslides runs");
    let mut first = [0u8; 1];
    let mut reader = child.stdout.take().expect("a stdout");
    reader.read_exact(&mut first).expect("a byte");
    drop(reader);
    let out = child.wait_with_output().expect("typeslides ends");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert_ne!(out.status.code(), Some(101), "{stderr}");
}
