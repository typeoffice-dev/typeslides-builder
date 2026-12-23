//! `make_component_edits` (`docs/design/component-model.md`, 「라이브러리 컴포넌트와 문서
//! 컴포넌트」): the selected elements become a document component whose first design draws
//! them from the checked values, or a new design of a component that has roles for every
//! value; its records are what the package's schemas take.

use std::path::Path;

use serde_json::Value;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{ParamValue, Target};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_lang::{MakeComponent, MakeInto, make_component_edits};
use typeslides_registry::Registry;
use typeslides_registry::contract::RoleKind;

use crate::common;
use common::{applied, valid};
use typeslides_registry::PRESENTATION_COMPONENTS;

const SUMMARY: &str = "slides/summary.tsx";

/// The quarterly deck with a figure written as two text boxes on its summary slide.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen("import { BulletList,", "import { BulletList, TextBox,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <TextBox key=\"label\" frame={{ x: \"2cm\", y: \"13cm\", width: \"6cm\", height: \"1cm\" }} size={12}>매출</TextBox>\n      <TextBox key=\"value\" frame={{ x: \"2cm\", y: \"14cm\", width: \"6cm\", height: \"2cm\" }} size={28}>412억</TextBox>\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files
}

fn path_of(node: &Node, key: &str) -> String {
    fn find(node: &Node, key: &str) -> Option<String> {
        if node.component == "TextBox" && node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, key),
            Child::Text(_) => None,
        })
    }
    find(node, key).expect("the text box")
}

/// The request that makes the two text boxes `into`, their texts the roles `label` and
/// `value`.
fn request(tree: &Node, into: MakeInto, names: [&str; 2]) -> MakeComponent {
    let target = |key: &str| Target::Path {
        element: path_of(tree, key),
    };
    let value = |key: &str, name: &str| ParamValue {
        target: target(key),
        path: vec!["children".into(), "0".into()],
        name: name.into(),
        label: None,
    };
    MakeComponent {
        targets: vec![target("label"), target("value")],
        values: vec![value("label", names[0]), value("value", names[1])],
        into,
    }
}

fn file(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).unwrap_or_else(|_| panic!("{path} is UTF-8"))
}

/// Whether `record` is one the package schema `schema` takes.
fn conforms(schema: &str, record: &str) {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/library/catalog")
                .join(schema),
        )
        .expect("the schema reads"),
    )
    .expect("the schema is JSON");
    let value: Value = serde_json::from_str(record).expect("the record is JSON");
    valid(&schema, &schema, &value, "$").unwrap_or_else(|e| panic!("{schema}: {e}\n{record}"));
}

#[test]
fn selected_elements_become_a_document_component_with_one_design() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let into = MakeInto::New {
        component: "KpiCard".into(),
        label: "지표 카드".into(),
        design: "basic".into(),
        design_label: Some("기본".into()),
    };
    let made = make_component_edits(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &files,
        &tree,
        &request(&tree, into, ["label", "value"]),
    )
    .expect("the component");
    assert_eq!(
        made.roles
            .iter()
            .map(|r| (r.name.as_str(), r.kind))
            .collect::<Vec<_>>(),
        [("label", RoleKind::Text), ("value", RoleKind::Text)]
    );
    let out = applied(&files, &made.edits);
    let component = file(&out, "components/KpiCard/component.json");
    conforms("component.schema.json", &component);
    assert!(
        component.contains("\"label\": \"지표 카드\""),
        "{component}"
    );
    assert!(
        component.contains("\"defaultDesign\": \"basic\""),
        "{component}"
    );
    let design = file(&out, "components/KpiCard/designs/basic.json");
    conforms("design.schema.json", &design);
    assert!(design.contains("\"tree\": \"basic.tsx\""), "{design}");
    let tsx = file(&out, "components/KpiCard/designs/basic.tsx");
    assert!(
        tsx.starts_with("import { TextBox } from \"@typeslides/components\";\n"),
        "{tsx}"
    );
    assert!(
        tsx.contains(
            "export default function Basic({ label, value }: { label: string; value: string }) {"
        ),
        "{tsx}"
    );
    assert!(tsx.contains("size={12}>{label}</TextBox>"), "{tsx}");
    assert!(tsx.contains("size={28}>{value}</TextBox>"), "{tsx}");
    assert_eq!(
        file(&out, "components/index.ts"),
        "export const KpiCard = \"KpiCard\";\n"
    );
    let summary = file(&out, SUMMARY);
    assert!(
        summary.contains("<KpiCard design=\"basic\" label=\"매출\" value=\"412억\" />"),
        "{summary}"
    );
    assert!(
        summary.contains("import { KpiCard } from \"../components/index\";"),
        "{summary}"
    );
}

#[test]
fn selected_elements_become_a_design_of_a_component_that_has_their_roles() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let into = MakeInto::Existing {
        component: "KpiTile".into(),
        design: "stacked".into(),
        design_label: None,
    };
    let made = make_component_edits(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &files,
        &tree,
        &request(&tree, into, ["label", "value"]),
    )
    .expect("the design");
    let out = applied(&files, &made.edits);
    assert!(!out.contains_key("components/KpiTile/component.json"));
    assert!(!out.contains_key("components/index.ts"));
    conforms(
        "design.schema.json",
        &file(&out, "components/KpiTile/designs/stacked.json"),
    );
    let summary = file(&out, SUMMARY);
    assert!(
        summary.contains("<KpiTile design=\"stacked\" label=\"매출\" value=\"412억\" />"),
        "{summary}"
    );
    assert!(
        summary.contains("KpiTile } from \"@typeslides/components\""),
        "{summary}"
    );
}

#[test]
fn a_value_no_role_takes_or_a_required_role_no_value_gives_is_refused() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let into = || MakeInto::Existing {
        component: "KpiTile".into(),
        design: "stacked".into(),
        design_label: None,
    };
    let refused = |names: [&str; 2]| -> QueryError {
        make_component_edits(&registry, &files, &tree, &request(&tree, into(), names))
            .expect_err("refused")
    };
    let err = refused(["label", "caption"]);
    assert!(
        err.to_string().contains("KpiTile has no role caption"),
        "{err}"
    );
    let err = refused(["label", "delta"]);
    assert!(err.to_string().contains("requires the role value"), "{err}");
    // A library design id is the library's.
    let into = MakeInto::Existing {
        component: "KpiTile".into(),
        design: "basic".into(),
        design_label: None,
    };
    let err = make_component_edits(
        &registry,
        &files,
        &tree,
        &request(&tree, into, ["label", "value"]),
    )
    .expect_err("refused");
    assert!(
        err.to_string().contains("has a library design basic"),
        "{err}"
    );
}
