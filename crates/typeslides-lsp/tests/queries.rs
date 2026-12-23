//! The queries over a document set a program holds itself answer as the server does over the
//! protocol: the same deck, built once by the product's analysis, asked at the recorded cases'
//! carets.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::lsp_client::{Client, offset, position, quarterly, uri};
use serde_json::{Value, json};
use typecore_doc::{Changed, Files};
use typecore_lsp::{
    Documents, LspProduct, Options, Snapshot, completion_at, hover_at, quick_fixes, source_range,
};
use typecore_model::language::Language;
use typecore_registry::{Source, SourceEdit};
use typeslides_lsp::{Slides, definition_at, rename_at};

const CARET: &str = "/*|*/";

/// The deck of the case `name`, its file and the byte offset of the caret marked in it.
fn case(name: &str) -> (Files, String, usize) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/lsp")
        .join(name);
    let case: Value =
        serde_json::from_slice(&std::fs::read(dir.join("case.json")).unwrap()).unwrap();
    let file = case["file"].as_str().unwrap().to_string();
    let mut files = quarterly();
    let mut caret = None;
    for path in under(&dir.join("files")) {
        let deck_path = path
            .strip_prefix(dir.join("files"))
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let mut bytes = std::fs::read(&path).unwrap();
        if deck_path == file {
            let text = String::from_utf8(bytes).unwrap();
            caret = text.find(CARET);
            bytes = text.replacen(CARET, "", 1).into_bytes();
        }
        files.insert(deck_path, bytes);
    }
    (files, file, caret.unwrap_or(0))
}

fn under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(under(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// The set of `files` with the build the product's analysis makes of them.
fn built(files: &Files, product: &Slides) -> Documents<Slides> {
    let mut docs = Documents::new(product.lang(), files.clone());
    let mut analyser = product.analyser();
    let analysed = product.analyse(&mut analyser, &Changed::All, files, None);
    let (snapshot, _) = Snapshot::of_analysis(docs.generation(), product, files, analysed);
    docs.take_built(Arc::new(snapshot));
    docs
}

/// A server with `files`, its file `file` open and built, and the position of byte `at`.
fn server(files: &Files, file: &str, at: usize) -> (Client, Value, Value) {
    // The server withholds the type-expressible findings unless asked; the set holds every one.
    let options = json!({ "reportTypeExpressible": true });
    let mut c = Client::start_with(files.clone(), options, Options::default());
    c.open(file);
    c.built();
    let doc = json!({ "uri": uri(file) });
    let position = position(c.text(file), at);
    (c, doc, position)
}

fn text_of(files: &Files, file: &str) -> String {
    String::from_utf8(files[file].clone()).unwrap()
}

#[test]
fn completion_hover_and_definition_answer_as_the_server_does() {
    let product = Slides::default();
    for name in ["children-in-slide", "layout-value", "hover-and-hints"] {
        let (files, file, at) = case(name);
        let mut docs = built(&files, &product);
        let (mut c, doc, place) = server(&files, &file, at);
        let text = text_of(&files, &file);
        let ask = json!({ "textDocument": doc, "position": place });

        let served = c.request("textDocument/completion", ask.clone()).unwrap();
        let own = completion_at(&mut docs, &product, &file, at, Language::English);
        let labels = |items: Option<&Vec<Value>>| -> Vec<(Value, Value)> {
            items
                .into_iter()
                .flatten()
                .map(|i| (i["label"].clone(), i["textEdit"]["newText"].clone()))
                .collect()
        };
        let own_labels: Vec<(Value, Value)> = own
            .iter()
            .flat_map(|c| &c.items)
            .map(|i| (json!(i.label), json!(i.text)))
            .collect();
        assert_eq!(labels(served["items"].as_array()), own_labels, "{name}");

        let served = c.request("textDocument/hover", ask.clone()).unwrap();
        let own = hover_at(&mut docs, &product, &file, at, Language::English);
        assert_eq!(
            served["contents"]["value"].as_str().map(str::to_owned),
            own.as_ref().map(|h| h.markdown.clone()),
            "{name}"
        );
        if let Some(own) = own {
            assert_eq!(offset(&text, &served["range"]["start"]), own.range.start);
            assert_eq!(offset(&text, &served["range"]["end"]), own.range.end);
        }

        let served = c.request("textDocument/definition", ask).unwrap();
        let own = definition_at(&mut docs, &product, &file, at);
        match own {
            None => assert!(served.is_null(), "{name}: {served}"),
            Some(place) => {
                assert_eq!(served["uri"], uri(&place.path).as_str(), "{name}");
                let target = text_of(&files, &place.path);
                assert_eq!(
                    offset(&target, &served["range"]["start"]),
                    place.range.start
                );
                assert_eq!(offset(&target, &served["range"]["end"]), place.range.end);
            }
        }
        c.shutdown();
    }
}

#[test]
fn a_rename_and_a_quick_fix_answer_as_the_server_does() {
    let product = Slides::default();
    let (files, file, _) = case("prop-fix");
    let mut docs = built(&files, &product);
    let text = text_of(&files, &file);
    let at = text.find("key=\"").unwrap() + 5;
    let (mut c, doc, place) = server(&files, &file, at);
    let served = c
        .request(
            "textDocument/rename",
            json!({ "textDocument": doc, "position": place, "newName": "renamed" }),
        )
        .unwrap();
    let own = rename_at(&mut docs, &file, at, "renamed").unwrap();
    let served_count: usize = served["changes"]
        .as_object()
        .unwrap()
        .values()
        .map(|e| e.as_array().unwrap().len())
        .sum();
    assert_eq!(served_count, own.len(), "{served}");
    for (path, change) in &own {
        let target = text_of(&files, path);
        let edits = served["changes"][uri(path)].as_array().unwrap();
        assert!(
            edits.iter().any(|e| {
                offset(&target, &e["range"]["start"]) == change.range.start
                    && offset(&target, &e["range"]["end"]) == change.range.end
                    && e["newText"] == change.text.as_str()
            }),
            "{path}: {change:?} in {edits:?}"
        );
    }

    let fixes = quick_fixes(&mut docs, &file, Language::English);
    let diagnostics = c.diagnostics(&file);
    let mut served_titles = Vec::new();
    for d in &diagnostics {
        let actions = c
            .request(
                "textDocument/codeAction",
                json!({ "textDocument": doc, "range": d["range"], "context": { "diagnostics": [d] } }),
            )
            .unwrap();
        for action in actions.as_array().into_iter().flatten() {
            let resolved = c.request("codeAction/resolve", action.clone()).unwrap();
            served_titles.push((action["title"].clone(), resolved["edit"].clone()));
        }
    }
    assert!(!fixes.is_empty(), "the case has a fix");
    assert_eq!(fixes.len(), served_titles.len());
    for (own, (title, edit)) in fixes.iter().zip(&served_titles) {
        assert_eq!(*title, own.title.as_str());
        for e in &own.edits {
            let target = text_of(&files, &e.file);
            let (start, end) = bytes_of(&target, e);
            let served = edit["changes"][uri(&e.file)].as_array().unwrap();
            assert!(
                served.iter().any(|s| {
                    offset(&target, &s["range"]["start"]) == start
                        && offset(&target, &s["range"]["end"]) == end
                        && s["newText"] == e.text.as_str()
                }),
                "{e:?} in {served:?}"
            );
        }
    }
    c.shutdown();
}

fn bytes_of(text: &str, e: &SourceEdit) -> (usize, usize) {
    let range = source_range(
        text,
        &Source {
            file: e.file.clone(),
            line: e.line,
            column: e.column,
            end_line: e.end_line,
            end_column: e.end_column,
        },
    )
    .unwrap();
    (range.start, range.end)
}

#[test]
fn a_place_of_the_last_build_moves_over_the_text_written_since() {
    let product = Slides::default();
    let (files, file, at) = case("hover-and-hints");
    let mut docs = built(&files, &product);
    let before = hover_at(&mut docs, &product, &file, at, Language::English).unwrap();
    let text = format!("\n\n{}", text_of(&files, &file));
    docs.write(&file, Some(&text));
    let after = hover_at(&mut docs, &product, &file, at + 2, Language::English).unwrap();
    assert_eq!(after.markdown, before.markdown);
    assert_eq!(after.range.start, before.range.start + 2);
}
