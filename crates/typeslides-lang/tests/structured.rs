//! A slide written as a node tree under `catalog/slide.schema.json`: a tree the schema
//! takes prints as TSX that builds with no diagnostic, and the schema refuses a prop, a
//! child or a bare number it does not take.

use std::path::Path;

use serde_json::{Value, json};
use typeslides_doc::{Code, ENTRY, Severity, read_folder};
use typeslides_lang::{check, print_structured_slide};

use crate::common;

use common::valid;

fn schema() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/components/catalog/slide.schema.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the schema")).expect("JSON")
}

fn length(value: f64, unit: &str) -> Value {
    json!({ "value": value, "unit": unit })
}

/// The quarterly deck's plan slide as a structured tree: its title and a row of two text
/// boxes laid out by a `Box`.
fn plan() -> Value {
    json!({
        "component": "Slide",
        "key": "plan",
        "props": { "layout": "title-content" },
        "children": [
            { "component": "Title", "children": ["다음 분기 계획"] },
            {
                "component": "Box",
                "key": "row",
                "props": {
                    "position": "absolute",
                    "inset": "5cm auto auto 1.27cm",
                    "width": length(31.0, "cm"),
                    "flexDirection": "row",
                    "gap": "1cm"
                },
                "children": [
                    {
                        "component": "TextBox",
                        "key": "left",
                        "props": { "flexGrow": 1, "name": "Left" },
                        "children": ["시장 조사"]
                    },
                    {
                        "component": "TextBox",
                        "key": "right",
                        "props": { "flexGrow": 1, "geometry": "roundRect" },
                        "children": ["출시"]
                    }
                ]
            }
        ]
    })
}

#[test]
fn a_tree_the_schema_takes_prints_as_a_slide_that_builds() {
    let schema = schema();
    let tree = plan();
    valid(&schema, &schema, &tree, "").expect("the schema takes the tree");
    let (path, source) = print_structured_slide(&tree).expect("the slide prints");
    assert_eq!(path, "slides/plan.tsx");
    assert!(source.contains("width=\"31cm\""), "{source}");
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck");
    files.insert(path, source.into_bytes());
    // The printed module exports the slide itself, as an imported deck's modules do, where
    // the quarterly deck's exported a function component.
    let entry = String::from_utf8(files[ENTRY].clone()).expect("UTF-8");
    assert!(entry.contains("<Plan />"));
    files.insert(
        ENTRY.into(),
        entry.replace("<Plan />", "{Plan}").into_bytes(),
    );
    let report = check(&files, ENTRY, None);
    assert!(report.passes(), "{report:#?}");
    // The deck's one review warning is on its motion slide, not on the printed one.
    assert_eq!(report.errors, 0, "{report:#?}");
    assert!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .all(|d| d.code == Code::ContrastLow
                && d.source
                    .as_ref()
                    .is_some_and(|s| s.file == "slides/motion.tsx")),
        "{report:#?}"
    );
}

#[test]
fn the_schema_refuses_what_the_components_do_not_take() {
    let schema = schema();
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut tree = plan();
        edit(&mut tree);
        valid(&schema, &schema, &tree, "").is_err()
    };
    // A prop the text box does not have.
    assert!(refused(
        &|t| t["children"][1]["children"][0]["props"]["colour"] = json!("red")
    ));
    // A length without its unit.
    assert!(refused(&|t| t["children"][1]["props"]["width"] = json!(31)));
    // A unit no length takes.
    assert!(refused(
        &|t| t["children"][1]["props"]["width"] = length(31.0, "em")
    ));
    // A component the slide does not take.
    assert!(refused(
        &|t| t["children"][0]["component"] = json!("Presentation")
    ));
    // A Box nested three deep.
    assert!(refused(&|t| {
        let inner =
            json!({ "component": "Box", "children": [{ "component": "Box", "children": [] }] });
        t["children"][1]["children"][0] = json!({ "component": "Box", "children": [inner] });
    }));
    // A preset geometry the model does not have.
    assert!(refused(&|t| {
        t["children"][1]["children"][1]["props"]["geometry"] = json!("roundedRect")
    }));
}

/// The enumerated values come from the bindings, and none of them is empty.
#[test]
fn the_enumerated_values_are_the_bindings_tokens() {
    let schema = schema();
    let scheme = &schema["$defs"]["Color"]["anyOf"][1]["properties"]["scheme"]["enum"];
    assert!(
        scheme
            .as_array()
            .is_some_and(|v| v.contains(&json!("accent1"))),
        "{scheme}"
    );
    let text = schema.to_string();
    assert!(text.contains("\"sysDashDotDot\""), "the line dashes");
    assert!(text.contains("\"sldImg\""), "the placeholder types");
    assert!(!text.contains("\"enum\":[]"), "an empty enum");
}
