//! The recorded protocol cases under `testing/lsp/` (`testing/lsp/README.md`): each case's
//! answers compared with the ones it recorded, and each quick fix applied, built, and its
//! diagnostic gone. `TYPECORE_LSP_RECORD=1` records them instead.

use crate::lsp_client;

use std::path::{Path, PathBuf};

use lsp_client::{Client, quarterly, uri};
use serde_json::{Value, json};
use typecore_lsp::Options;

const CARET: &str = "/*|*/";

fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/lsp")
}

/// Every file under `dir`, by its path from `dir`.
fn files_under(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let deck_path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            files_under(&path, &deck_path, out);
        } else {
            out.push((deck_path, std::fs::read(&path).unwrap()));
        }
    }
}

/// URIs written from the deck folder, so a recording does not depend on where it ran.
fn portable(v: Value) -> Value {
    let text = serde_json::to_string(&v).unwrap();
    let root = uri("");
    serde_json::from_str(&text.replace(&root, "deck:")).unwrap()
}

/// Applies a workspace edit's changes to the open file, last first.
fn apply(c: &mut Client, file: &str, edit: &Value) {
    let edits = edit["changes"][uri(file)]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut ranges: Vec<(usize, usize, String)> = edits
        .iter()
        .map(|e| {
            let text = c.text(file);
            (
                lsp_client::offset(text, &e["range"]["start"]),
                lsp_client::offset(text, &e["range"]["end"]),
                e["newText"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    ranges.sort_by_key(|r| std::cmp::Reverse(r.0));
    for (start, end, text) in ranges {
        c.change(file, start..end, &text);
    }
}

fn run_case(dir: &Path) -> Value {
    let case: Value =
        serde_json::from_slice(&std::fs::read(dir.join("case.json")).unwrap()).unwrap();
    let file = case["file"].as_str().unwrap().to_string();
    let mut files = quarterly();
    let mut overrides = Vec::new();
    files_under(&dir.join("files"), "", &mut overrides);
    let mut caret = None;
    for (path, bytes) in overrides {
        let mut bytes = bytes;
        if path == file {
            let text = String::from_utf8(bytes).unwrap();
            caret = text.find(CARET);
            bytes = text.replacen(CARET, "", 1).into_bytes();
        }
        files.insert(path, bytes);
    }
    let init = case.get("initialization").cloned().unwrap_or(json!({}));
    let locale = case.get("locale").and_then(Value::as_str);
    let mut c = Client::start_in(files, init, Options::default(), locale);
    c.open(&file);
    c.built();
    let doc = json!({ "uri": uri(&file) });
    let at = |c: &Client| {
        let offset = caret.expect("the case's file marks a caret");
        lsp_client::position(c.text(&file), offset)
    };
    let mut answers = serde_json::Map::new();
    for request in case["requests"].as_array().unwrap() {
        let kind = request.as_str().unwrap();
        let answer = match kind {
            "completion" => c
                .request(
                    "textDocument/completion",
                    json!({ "textDocument": doc, "position": at(&c) }),
                )
                .unwrap(),
            "hover" => c
                .request(
                    "textDocument/hover",
                    json!({ "textDocument": doc, "position": at(&c) }),
                )
                .unwrap(),
            "definition" => c
                .request(
                    "textDocument/definition",
                    json!({ "textDocument": doc, "position": at(&c) }),
                )
                .unwrap(),
            "diagnostics" => Value::Array(c.diagnostics(&file)),
            "inlayHints" => {
                let end = lsp_client::position(c.text(&file), c.text(&file).len());
                c.request(
                    "textDocument/inlayHint",
                    json!({ "textDocument": doc, "range": { "start": { "line": 0, "character": 0 }, "end": end } }),
                )
                .unwrap()
            }
            "fixes" => fixes(&mut c, &file),
            other => panic!("{}: no request kind {other}", dir.display()),
        };
        answers.insert(kind.to_string(), portable(answer));
    }
    c.shutdown();
    Value::Object(answers)
}

/// Each diagnostic's quick fixes by title; the first one applied, built, and the codes the
/// file has after it.
fn fixes(c: &mut Client, file: &str) -> Value {
    let mut out = Vec::new();
    for d in c.diagnostics(file) {
        let actions = c
            .request(
                "textDocument/codeAction",
                json!({
                    "textDocument": { "uri": uri(file) },
                    "range": d["range"],
                    "context": { "diagnostics": [d] },
                }),
            )
            .unwrap();
        let actions = actions.as_array().cloned().unwrap_or_default();
        if actions.is_empty() {
            continue;
        }
        let titles: Vec<Value> = actions.iter().map(|a| a["title"].clone()).collect();
        let resolved = c.request("codeAction/resolve", actions[0].clone()).unwrap();
        apply(c, file, &resolved["edit"]);
        c.built();
        let after: Vec<Value> = c
            .diagnostics(file)
            .iter()
            .map(|d| d["code"].clone())
            .collect();
        let gone = !c
            .diagnostics(file)
            .iter()
            .any(|n| n["code"] == d["code"] && n["message"] == d["message"]);
        assert!(gone, "{} is still reported after its fix", d["code"]);
        out.push(json!({
            "code": d["code"],
            "titles": titles,
            "edit": resolved["edit"],
            "after": after,
        }));
        break;
    }
    Value::Array(out)
}

#[test]
fn the_recorded_cases_answer_as_recorded() {
    let record = std::env::var_os("TYPECORE_LSP_RECORD").is_some();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(cases())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("case.json").is_file())
        .collect();
    dirs.sort();
    assert!(dirs.len() >= 4, "the cases under testing/lsp: {dirs:?}");
    let mut stale = Vec::new();
    for dir in dirs {
        let answers = run_case(&dir);
        // A recording of nothing defends nothing: every answer holds something.
        for (kind, answer) in answers.as_object().unwrap() {
            let empty = answer.is_null()
                || answer.as_array().is_some_and(Vec::is_empty)
                || answer["items"].as_array().is_some_and(Vec::is_empty);
            assert!(!empty, "{}: {kind} answered nothing", dir.display());
        }
        let path = dir.join("expected.json");
        let text = format!("{}\n", serde_json::to_string_pretty(&answers).unwrap());
        if record {
            std::fs::write(&path, text).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            stale.push(dir.display().to_string());
        }
    }
    assert!(
        stale.is_empty(),
        "answers differ from the recordings (TYPECORE_LSP_RECORD=1 records them): {stale:?}"
    );
}
