//! The language server over the in-memory connection, on the quarterly deck: what each
//! request answers, and that a build's positions follow the edits made after it.

use crate::lsp_client;

use lsp_client::{Client, quarterly, uri};
use serde_json::{Value, json};
use typeslides_doc::{DECK_TYPES, ENTRY};

const PLAN: &str = "slides/plan.tsx";

fn doc(path: &str) -> Value {
    json!({ "uri": uri(path) })
}

fn labels(answer: &Value) -> Vec<String> {
    answer["items"]
        .as_array()
        .expect("a completion list")
        .iter()
        .map(|i| i["label"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_child_position_offers_what_the_parent_takes_in_tier_order_and_imports_it() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    // A half-written tag inside the slide: the file does not parse, the slide still holds it.
    let at = c.text(PLAN).find("      <PlanComment").unwrap();
    c.change(PLAN, at..at, "      <Te\n");
    let caret = c.at(PLAN, "<Te\n", 3);
    let answer = c
        .request(
            "textDocument/completion",
            json!({ "textDocument": doc(PLAN), "position": caret }),
        )
        .unwrap();
    let items = answer["items"].as_array().unwrap();
    let names = labels(&answer);
    assert!(names.iter().any(|n| n == "TextBox"), "{names:?}");
    assert!(names.iter().any(|n| n == "Notes"), "{names:?}");
    // Authoring components sort before the primitives.
    let sort = |n: &str| {
        items.iter().find(|i| i["label"] == n).unwrap()["sortText"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(sort("TextBox") < sort("Notes") || sort("TextBox").starts_with('0'));
    let textbox = items.iter().find(|i| i["label"] == "TextBox").unwrap();
    assert_eq!(
        textbox["textEdit"]["range"]["start"],
        c.at(PLAN, "<Te\n", 1)
    );
    let import = &textbox["additionalTextEdits"][0];
    assert_eq!(import["newText"], ", TextBox", "{import}");
    assert_eq!(
        import["range"]["start"],
        c.at(PLAN, " } from \"@typeslides/components\"", 0)
    );
    c.shutdown();
}

#[test]
fn a_filled_single_slot_is_not_offered_again() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let at = c.text(PLAN).find("      <PlanComment").unwrap();
    c.change(PLAN, at..at, "      <Notes>n</Notes>\n");
    c.change(
        PLAN,
        0..0,
        "import { Notes } from \"@typeslides/components\";\n",
    );
    let caret = c.at(PLAN, "      <PlanComment", 0);
    let answer = c
        .request(
            "typeslides/allowedChildren",
            json!({ "textDocument": doc(PLAN), "position": caret }),
        )
        .unwrap();
    assert_eq!(answer["parent"], "Slide", "{answer}");
    let names: Vec<&str> = answer["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(!names.contains(&"Notes"), "{names:?}");
    assert!(names.contains(&"SlideTiming"), "{names:?}");
    let timing = answer["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "SlideTiming")
        .unwrap();
    assert_eq!(timing["remaining"], 1);
    // A prop value has no child position.
    let in_prop = c.at(PLAN, "layout=\"process\"", 9);
    let answer = c
        .request(
            "typeslides/allowedChildren",
            json!({ "textDocument": doc(PLAN), "position": in_prop }),
        )
        .unwrap();
    assert_eq!(answer["parent"], Value::Null);
    assert!(answer["reason"].is_string());
    c.shutdown();
}

#[test]
fn deck_values_complete_from_the_last_build() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let caret = c.at(PLAN, "layout=\"title-content\"", 8);
    let answer = c
        .request(
            "textDocument/completion",
            json!({ "textDocument": doc(PLAN), "position": caret }),
        )
        .unwrap();
    assert_eq!(labels(&answer), ["title-content"]);
    assert_eq!(answer["items"][0]["detail"], "제목 및 내용");
    let colors = c.at(PLAN, "colors=\"accent2\"", 8);
    let answer = c
        .request(
            "textDocument/completion",
            json!({ "textDocument": doc(PLAN), "position": colors }),
        )
        .unwrap();
    let names = labels(&answer);
    assert!(names.contains(&"accent1".to_string()), "{names:?}");
    assert!(
        answer["items"][0]["detail"]
            .as_str()
            .is_some_and(|d| d.starts_with('#'))
    );
    c.shutdown();
}

#[test]
fn a_build_diagnostic_follows_the_edits_after_it_and_goes_with_its_element() {
    let mut files = quarterly();
    let text = String::from_utf8(files[PLAN].clone()).unwrap();
    // A second notes page refuses the slide's notes slot.
    let broken = text.replacen(
        "      <PlanComment />",
        "      <Notes>a</Notes>\n      <Notes>b</Notes>\n      <PlanComment />",
        1,
    );
    files.insert(PLAN.into(), broken.into_bytes());
    let mut c = Client::start(files, json!({}));
    c.open(PLAN);
    c.built();
    let found = c.diagnostics(PLAN);
    let child = found
        .iter()
        .find(|d| d["code"] == "child-count")
        .unwrap_or_else(|| panic!("{found:#?}"));
    let second = c.text(PLAN).find("<Notes>b").unwrap() + 1;
    assert_eq!(
        child["range"]["start"],
        lsp_client::position(c.text(PLAN), second)
    );
    // Two lines above it: the same diagnostic moves down two lines before any build.
    let at = c.text(PLAN).find("      <Title>").unwrap();
    c.change(PLAN, at..at, "      {/* one */}\n      {/* two */}\n");
    let moved = c.next_notification("textDocument/publishDiagnostics");
    let moved = moved["diagnostics"].as_array().unwrap();
    let child = moved
        .iter()
        .find(|d| d["code"] == "child-count")
        .unwrap_or_else(|| panic!("{moved:#?}"));
    let second = c.text(PLAN).find("<Notes>b").unwrap() + 1;
    assert_eq!(
        child["range"]["start"],
        lsp_client::position(c.text(PLAN), second)
    );
    // Deleting the element drops the diagnostic before the next build confirms it.
    c.built();
    let start = c.text(PLAN).find("      <Notes>b</Notes>\n").unwrap();
    let end = start + "      <Notes>b</Notes>\n".len();
    c.change(PLAN, start..end, "");
    let gone = c.next_notification("textDocument/publishDiagnostics");
    assert!(
        !gone["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "child-count"),
        "{gone:#?}"
    );
    c.built();
    assert!(
        !c.diagnostics(PLAN)
            .iter()
            .any(|d| d["code"] == "child-count")
    );
    c.shutdown();
}

#[test]
fn stale_deck_types_are_fixed_by_the_edit_that_writes_them() {
    let mut files = quarterly();
    files.insert(DECK_TYPES.into(), b"// stale\n".to_vec());
    let mut c = Client::start(files, json!({}));
    c.open(ENTRY);
    c.built();
    let found = c.diagnostics(DECK_TYPES);
    let stale = found
        .iter()
        .find(|d| d["code"] == "deck-types-stale")
        .unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!(stale["severity"], 3);
    let actions = c
        .request(
            "textDocument/codeAction",
            json!({
                "textDocument": doc(DECK_TYPES),
                "range": stale["range"],
                "context": { "diagnostics": [stale] },
            }),
        )
        .unwrap();
    let action = actions[0].clone();
    assert!(action.get("edit").is_none(), "resolved later: {action}");
    let resolved = c.request("codeAction/resolve", action).unwrap();
    let edits = &resolved["edit"]["changes"][uri(DECK_TYPES)];
    let written = edits[0]["newText"].as_str().unwrap();
    assert!(written.contains("\"title-content\""), "{written}");
    assert_eq!(
        edits[0]["range"]["end"],
        json!({ "line": 1, "character": 0 })
    );
    c.shutdown();
}

#[test]
fn hover_inlay_hints_and_lenses_read_the_layout_report() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let hover = c
        .request(
            "textDocument/hover",
            json!({ "textDocument": doc(PLAN), "position": c.at(PLAN, "<SmartArt\n        key=\"loop\"", 2) }),
        )
        .unwrap();
    let text = hover["contents"]["value"].as_str().unwrap();
    assert!(text.contains("**SmartArt**"), "{text}");
    assert!(text.contains("10.6 × 10.6 cm"), "{text}");
    // A title that states no size names the part its size comes from.
    let title = c
        .request(
            "textDocument/hover",
            json!({ "textDocument": doc(PLAN), "position": c.at(PLAN, "<Title>", 2) }),
        )
        .unwrap();
    let text = title["contents"]["value"].as_str().unwrap();
    assert!(
        text.contains("size 40 pt inherited from master `corporate`'s title text style"),
        "{text}"
    );
    let end = lsp_client::position(c.text(PLAN), c.text(PLAN).len());
    let hints = c
        .request(
            "textDocument/inlayHint",
            json!({ "textDocument": doc(PLAN), "range": { "start": { "line": 0, "character": 0 }, "end": end } }),
        )
        .unwrap();
    let labels: Vec<&str> = hints
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["label"].as_str().unwrap())
        .collect();
    assert!(labels.contains(&"20 × 6 cm"), "{labels:?}");
    let lenses = c
        .request(
            "textDocument/codeLens",
            json!({ "textDocument": doc(PLAN) }),
        )
        .unwrap();
    let commands: Vec<&str> = lenses
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["command"]["command"].as_str().unwrap())
        .collect();
    assert_eq!(commands, ["typeslides.render", "typeslides.layoutReport"]);
    assert_eq!(lenses[0]["command"]["arguments"][0]["slide"], "plan");
    c.shutdown();
}

#[test]
fn a_layout_id_goes_to_its_layout_and_renames_with_every_slide() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let def = c
        .request(
            "textDocument/definition",
            json!({ "textDocument": doc(PLAN), "position": c.at(PLAN, "layout=\"title-content\"", 9) }),
        )
        .unwrap();
    assert_eq!(def["uri"], uri("masters/corporate.tsx"));
    let master =
        String::from_utf8(c.host.files.lock().unwrap()["masters/corporate.tsx"].clone()).unwrap();
    let layout = master.find("<Layout id=\"title-content\"").unwrap() + 1;
    assert_eq!(
        def["range"]["start"],
        lsp_client::position(&master, layout),
        "{def}"
    );
    let edit = c
        .request(
            "textDocument/rename",
            json!({
                "textDocument": doc(PLAN),
                "position": c.at(PLAN, "layout=\"title-content\"", 9),
                "newName": "content",
            }),
        )
        .unwrap();
    let changes = edit["changes"].as_object().unwrap();
    // The layout's id and the seven slides' layout attributes.
    let total: usize = changes.values().map(|v| v.as_array().unwrap().len()).sum();
    assert_eq!(total, 8, "{edit:#}");
    assert!(changes.contains_key(&uri("masters/corporate.tsx")));
    assert!(
        changes[&uri(PLAN)]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["newText"] == "content")
    );
    c.shutdown();
}

#[test]
fn a_code_name_is_found_where_the_deck_imports_it() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open("theme.ts");
    let found = c
        .request(
            "textDocument/references",
            json!({
                "textDocument": doc("theme.ts"),
                "position": c.at("theme.ts", "corporateTheme", 3),
                "context": { "includeDeclaration": false },
            }),
        )
        .unwrap();
    let uris: Vec<&str> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["uri"].as_str().unwrap())
        .collect();
    // The master's import and its use; the declaration is left out.
    assert_eq!(uris.len(), 2, "{found:#}");
    assert!(
        uris.iter().all(|u| *u == uri("masters/corporate.tsx")),
        "{found:#}"
    );
    c.shutdown();
}

#[test]
fn a_slide_key_renames_in_the_custom_show_and_in_links_too() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open("slides/cover.tsx");
    c.built();
    let edit = c
        .request(
            "textDocument/rename",
            json!({
                "textDocument": doc("slides/cover.tsx"),
                "position": c.at("slides/cover.tsx", "key=\"cover\"", 6),
                "newName": "front",
            }),
        )
        .unwrap();
    let changes = edit["changes"].as_object().unwrap();
    assert_eq!(
        changes[&uri("slides/cover.tsx")].as_array().unwrap().len(),
        1
    );
    let deck = changes[&uri(ENTRY)].as_array().unwrap();
    assert_eq!(deck.len(), 1, "the custom show's slides: {edit:#}");
    let link = changes[&uri("slides/media.tsx")].as_array().unwrap();
    assert_eq!(link[0]["newText"], "slide:front", "{edit:#}");
    c.shutdown();
}

#[test]
fn symbols_and_the_custom_requests_answer_from_the_build() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    let first = c.built();
    let symbols = c
        .request(
            "textDocument/documentSymbol",
            json!({ "textDocument": doc(PLAN) }),
        )
        .unwrap();
    assert_eq!(symbols[0]["name"], "Slide \"plan\"");
    let kids: Vec<&str> = symbols[0]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(kids, ["SmartArt \"steps\"", "SmartArt \"loop\""]);
    let found = c
        .request("workspace/symbol", json!({ "query": "loop" }))
        .unwrap();
    assert_eq!(found[0]["name"], "SmartArt \"loop\"");
    let context = c.request("typeslides/describeDeck", json!({})).unwrap();
    assert_eq!(context["masters"][0]["layouts"][0]["id"], "title-content");
    let one = c
        .request("typeslides/layoutReport", json!({ "slide": "plan" }))
        .unwrap();
    assert_eq!(one["slides"].as_array().unwrap().len(), 1);
    // A changed frame shows in the difference from the first build.
    let at = c.text(PLAN).find("width: \"20cm\"").unwrap() + "width: \"".len();
    c.change(PLAN, at..at + 2, "18");
    c.built();
    let diff = c
        .request(
            "typeslides/layoutReport",
            json!({ "sinceVersion": first["version"] }),
        )
        .unwrap();
    let changed: Vec<&str> = diff["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(changed.iter().any(|n| n.starts_with("plan/")), "{diff:#}");
    let drawn = c
        .request(
            "typeslides/render",
            json!({ "slide": "plan", "format": "svg" }),
        )
        .unwrap();
    assert_eq!(drawn["format"], "svg");
    assert_eq!(drawn["data"], "U3ZnIHBsYW4=", "base64 of `Svg plan`");
    let card = c
        .request("typeslides/catalog", json!({ "name": "TextBox" }))
        .unwrap();
    assert!(card.is_object(), "{card}");
    c.shutdown();
}

#[test]
fn diagnostics_typescript_reports_are_sent_only_when_the_client_asks() {
    let mut files = quarterly();
    let text = String::from_utf8(files[PLAN].clone()).unwrap();
    files.insert(
        PLAN.into(),
        text.replacen("<Title>", "<Title bogus=\"1\">", 1)
            .into_bytes(),
    );
    let mut c = Client::start(files.clone(), json!({}));
    c.open(PLAN);
    c.built();
    assert!(
        !c.diagnostics(PLAN)
            .iter()
            .any(|d| d["code"] == "prop-unknown")
    );
    c.shutdown();
    let mut c = Client::start(files, json!({ "reportTypeExpressible": true }));
    c.open(PLAN);
    c.built();
    let found = c.diagnostics(PLAN);
    let unknown = found
        .iter()
        .find(|d| d["code"] == "prop-unknown")
        .unwrap_or_else(|| panic!("{found:#?}"));
    // Underlined at the prop's attribute.
    let at = c.text(PLAN).find("bogus=").unwrap();
    assert_eq!(
        unknown["range"]["start"],
        lsp_client::position(c.text(PLAN), at),
        "{unknown:#}"
    );
    c.shutdown();
}

#[test]
fn ranges_cover_their_elements_past_hangul_emoji_and_tabs() {
    let mut files = quarterly();
    let cover = "import { Slide, TextBox, Title } from \"@typeslides/components\";\n\n\
export default function Cover() {\n\
\treturn (\n\
\t\t<Slide layout=\"title-content\" key=\"cover\">\n\
\t\t\t<Title>😀 이모지\t제목</Title>\n\
\t\t\t<TextBox fram={{ x: \"2cm\", y: \"6cm\", width: \"10cm\", height: \"2cm\" }}>😀😀 한글</TextBox>\t<TextBox frme={{ x: \"1cm\" }}>끝 🎉</TextBox>\n\
\t\t</Slide>\n\
\t);\n\
}\n";
    files.insert("slides/cover.tsx".into(), cover.as_bytes().to_vec());
    let mut c = Client::start(files, json!({ "reportTypeExpressible": true }));
    c.open("slides/cover.tsx");
    c.built();
    let text = c.text("slides/cover.tsx").to_string();
    let mut covered: Vec<String> = c
        .diagnostics("slides/cover.tsx")
        .iter()
        .filter(|d| d["code"] == "prop-unknown")
        .map(|d| {
            let start = lsp_client::offset(&text, &d["range"]["start"]);
            let end = lsp_client::offset(&text, &d["range"]["end"]);
            text[start..end].to_string()
        })
        .collect();
    covered.sort();
    assert_eq!(
        covered,
        [
            "fram={{ x: \"2cm\", y: \"6cm\", width: \"10cm\", height: \"2cm\" }}",
            "frme={{ x: \"1cm\" }}",
        ]
    );
    c.shutdown();
}

#[test]
fn a_deck_that_stops_building_is_answered_from_its_last_build() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    // A tag left open above the diagrams: the deck no longer builds.
    let at = c.text(PLAN).find("      <SmartArt").unwrap();
    c.change(PLAN, at..at, "      <Shape\n");
    let failed = c.built();
    assert!(failed["errors"].as_u64().unwrap() > 0, "{failed}");
    let caret = c.at(PLAN, "layout=\"title-content\"", 8);
    let answer = c
        .request(
            "textDocument/completion",
            json!({ "textDocument": doc(PLAN), "position": caret }),
        )
        .unwrap();
    assert_eq!(labels(&answer), ["title-content"]);
    // The diagram moved down a line since the last build that built; its hover follows.
    let hover = c
        .request(
            "textDocument/hover",
            json!({ "textDocument": doc(PLAN), "position": c.at(PLAN, "<SmartArt\n        key=\"loop\"", 2) }),
        )
        .unwrap();
    let text = hover["contents"]["value"].as_str().unwrap();
    assert!(text.contains("10.6 × 10.6 cm"), "{text}");
    let context = c.request("typeslides/describeDeck", json!({})).unwrap();
    assert_eq!(context["masters"][0]["layouts"][0]["id"], "title-content");
    c.shutdown();
}

#[test]
fn elements_over_several_lines_fold() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    let folds = c
        .request(
            "textDocument/foldingRange",
            json!({ "textDocument": doc(PLAN) }),
        )
        .unwrap();
    let text = c.text(PLAN).to_string();
    let slide = lsp_client::position(&text, text.find("<Slide").unwrap());
    let close = lsp_client::position(&text, text.find("</Slide>").unwrap());
    let ranges: Vec<(u64, u64)> = folds
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["startLine"].as_u64().unwrap(),
                f["endLine"].as_u64().unwrap(),
            )
        })
        .collect();
    let expected = (
        slide["line"].as_u64().unwrap(),
        close["line"].as_u64().unwrap() - 1,
    );
    assert!(ranges.contains(&expected), "{ranges:?}");
    c.shutdown();
}

#[test]
fn a_deck_broken_for_long_forgets_its_last_good_build() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let at = c.text(PLAN).find("      <SmartArt").unwrap();
    c.change(PLAN, at..at, "      <Shape\n");
    c.built();
    assert!(c.request("typeslides/describeDeck", json!({})).is_ok());
    // More edits than the server keeps for the last good build, the deck broken throughout.
    for i in 0..4100 {
        if i % 2 == 0 {
            c.change(PLAN, at..at, "x");
        } else {
            c.change(PLAN, at..at + 1, "");
        }
    }
    c.built();
    // One more build so the bound is checked against every edit.
    c.change(PLAN, at..at, " ");
    c.built();
    let context = c.request("typeslides/describeDeck", json!({}));
    assert!(
        context.is_err(),
        "answered from a build 4100 edits old: {context:?}"
    );
    c.shutdown();
}

#[test]
fn signature_help_inside_a_props_object_lists_its_types_fields_and_the_one_written() {
    const MEDIA: &str = "slides/media.tsx";
    let mut c = Client::start(quarterly(), json!({}));
    c.open(MEDIA);
    c.built();
    let at = c.text(MEDIA).find("geometry=\"rect\"").unwrap();
    c.change(MEDIA, at..at, "spPr={{ ln: { w: 12700,  } }} ");
    let help = |c: &mut Client, needle: &str, ahead: usize| {
        let position = c.at(MEDIA, needle, ahead);
        c.request(
            "textDocument/signatureHelp",
            json!({ "textDocument": doc(MEDIA), "position": position }),
        )
        .unwrap()
    };
    // Inside `ln`'s object, after the field written: the line's fields, none active.
    let answer = help(&mut c, "w: 12700, ", 10);
    let signature = &answer["signatures"][0];
    let label = signature["label"].as_str().unwrap();
    assert!(label.starts_with("{ "), "{label}");
    assert!(label.contains("w?: Length"), "{label}");
    let parameters = signature["parameters"].as_array().unwrap();
    assert_eq!(answer["activeParameter"], parameters.len());
    // In the value of `w`: that field is active, documented by its schema row.
    let answer = help(&mut c, "12700", 2);
    let active = answer["activeParameter"].as_u64().unwrap() as usize;
    let parameter = &answer["signatures"][0]["parameters"][active];
    let [start, end] = [0, 1].map(|i| parameter["label"][i].as_u64().unwrap() as usize);
    let label: Vec<u16> = answer["signatures"][0]["label"]
        .as_str()
        .unwrap()
        .encode_utf16()
        .collect();
    assert_eq!(
        String::from_utf16(&label[start..end]).unwrap(),
        "w?: Length"
    );
    assert_eq!(
        parameter["documentation"]["value"],
        "`a:CT_LineProperties@w`"
    );
    // Inside `spPr`'s own object: the shape properties, `ln` among them.
    let answer = help(&mut c, "spPr={{ ", 8);
    let label = answer["signatures"][0]["label"].as_str().unwrap();
    assert!(label.contains("ln?: LinePropertiesProps | true"), "{label}");
    // Outside any object literal: nothing.
    let answer = help(&mut c, "key=\"logo\"", 1);
    assert_eq!(answer, Value::Null);
    c.shutdown();
}

/// The answer to `initialize` and the section the client's settings are read from are the
/// server's wire: the capabilities, the server's name, and `typeslides` in
/// `workspace/didChangeConfiguration`, with `slideglance` read while it is absent.
#[test]
fn the_initialize_answer_and_the_settings_section_keep_their_wire_form() {
    let mut c = Client::start(quarterly(), json!({}));
    assert_eq!(
        c.initialized,
        json!({
            "capabilities": {
                "codeActionProvider": { "codeActionKinds": ["quickfix"], "resolveProvider": true },
                "codeLensProvider": { "resolveProvider": false },
                "completionProvider": { "triggerCharacters": ["<", "\"", "'", "{"] },
                "definitionProvider": true,
                "documentSymbolProvider": true,
                "foldingRangeProvider": true,
                "hoverProvider": true,
                "inlayHintProvider": true,
                "positionEncoding": "utf-16",
                "referencesProvider": true,
                "renameProvider": true,
                "signatureHelpProvider": {
                    "retriggerCharacters": [" "],
                    "triggerCharacters": ["{", ",", ":"]
                },
                "textDocumentSync": 2,
                "workspaceSymbolProvider": true
            },
            "serverInfo": { "name": "typeslides lsp", "version": env!("CARGO_PKG_VERSION") }
        })
    );
    c.open(PLAN);
    c.built();
    let end = lsp_client::position(c.text(PLAN), c.text(PLAN).len());
    let hints = |c: &mut Client| {
        c.request(
            "textDocument/inlayHint",
            json!({ "textDocument": doc(PLAN), "range": { "start": { "line": 0, "character": 0 }, "end": end } }),
        )
        .unwrap()
        .as_array()
        .map_or(0, Vec::len)
    };
    assert!(hints(&mut c) > 0, "the frames are shown by default");
    c.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "typeslides": { "inlayHints": { "frames": false } } } }),
    );
    assert_eq!(
        hints(&mut c),
        0,
        "the frames are off under the typeslides section"
    );
    c.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "slideglance": { "inlayHints": { "frames": true } } } }),
    );
    assert!(
        hints(&mut c) > 0,
        "the earlier section is read while typeslides is absent"
    );
    c.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": {
            "typeslides": { "inlayHints": { "frames": false } },
            "slideglance": { "inlayHints": { "frames": true } }
        } }),
    );
    assert_eq!(
        hints(&mut c),
        0,
        "typeslides is read over the earlier section"
    );
    c.shutdown();
}

/// A request named after the earlier prefix `slideglance/` is answered as the `typeslides/`
/// method of that name.
#[test]
fn a_request_under_the_earlier_prefix_is_answered() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let now = c.request("typeslides/describeDeck", json!({})).unwrap();
    let earlier = c.request("slideglance/describeDeck", json!({})).unwrap();
    assert_eq!(earlier, now);
    assert!(c.request("slideglance/noSuchMethod", json!({})).is_err());
    c.shutdown();
}
