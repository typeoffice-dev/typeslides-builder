//! Design swaps and hidden content (`docs/design/component-model.md`, 「바꾸기」): a swap
//! within one component keeps every role and setting, takes out the design settings the new
//! design does not take, and swapped back gives the source it started from; an alias tag
//! becomes its component's tag with its design; the content a design does not draw is named
//! with the designs that draw it.

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, lower};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_lang::{ComponentSwap, hidden_content, swap_component_edits, swap_design_edits};
use typeslides_registry::Registry;

use crate::common;
use common::applied;
use typeslides_doc::build;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::contract::DeckComponents;

const SUMMARY: &str = "slides/summary.tsx";

/// The quarterly deck with a figure tile in its `basic` design and a takeaway band written
/// as its alias tag on the summary slide.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen(
            "import { BulletList,",
            "import { BulletList, KpiTile, TakeawayBand,",
            1,
        )
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" upColor=\"#1B5E20\" />\n      <TakeawayBand key=\"band\" frame={{ x: \"10cm\", y: \"13cm\", width: \"20cm\", height: \"2cm\" }}>신규 고객이 성장을 이끈다</TakeawayBand>\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

/// The element path of the node of `component` keyed `key`.
fn path_of(node: &Node, component: &str, key: &str) -> Option<String> {
    if node.component == component && node.key.as_deref() == Some(key) {
        return Some(node.path.to_string());
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => path_of(n, component, key),
        Child::Text(_) => None,
    })
}

fn swap(
    files: &Files,
    component: &str,
    key: &str,
    design: &str,
) -> (Files, Vec<String>, Vec<String>) {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let tree = tree(files);
    let path = path_of(&tree, component, key).expect("the call");
    let swap = swap_design_edits(&registry, None, files, &tree, &path, design).expect("the swap");
    let edits = lower(&SLIDES_LANG, files, Some(&tree), &swap.edits).expect("the edits lower");
    (applied(files, &edits), swap.hidden, swap.removed)
}

fn summary(files: &Files) -> String {
    String::from_utf8(files[SUMMARY].clone()).expect("UTF-8")
}

#[test]
fn a_swap_takes_out_the_design_settings_and_keeps_the_hidden_roles_in_the_source() {
    let files = deck();
    let (swapped, hidden, removed) = swap(&files, "KpiTile", "kpi", "headline");
    assert_eq!(removed, ["upColor"]);
    assert_eq!(hidden, ["delta"]);
    let text = summary(&swapped);
    assert!(
        text.contains("<KpiTile key=\"kpi\" design=\"headline\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" />"),
        "{text}"
    );
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let tree = tree(&swapped);
    let path = path_of(&tree, "KpiTile", "kpi").expect("the call");
    let hidden = hidden_content(&registry, None, &tree, &path).expect("the call");
    assert_eq!(hidden.design, "headline");
    assert_eq!(hidden.hidden, ["delta"]);
    assert_eq!(hidden.drawn_by, ["basic"]);
}

#[test]
fn a_swap_and_its_return_give_the_source_back_without_design_settings() {
    // A figure tile without a design setting: the swap there and back is the source it was.
    let mut files = deck();
    let text = summary(&files).replacen(" upColor=\"#1B5E20\"", "", 1);
    files.insert(SUMMARY.into(), text.into_bytes());
    let (there, _, _) = swap(&files, "KpiTile", "kpi", "headline");
    let (back, hidden, removed) = swap(&there, "KpiTile", "kpi", "basic");
    assert_eq!(summary(&back), summary(&files));
    assert!(hidden.is_empty() && removed.is_empty());
}

#[test]
fn an_alias_swap_writes_the_component_tag_and_imports_it() {
    let files = deck();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let evaluated = tree(&files);
    let path = path_of(&evaluated, "TakeawayBand", "band").expect("the call");
    let swap =
        swap_design_edits(&registry, None, &files, &evaluated, &path, "subtle").expect("the swap");
    assert!(matches!(&swap.edits[0], AstEdit::RenameTag { to, .. } if to == "KeyMessage"));
    assert_eq!((swap.from.as_str(), swap.to.as_str()), ("band", "subtle"));
    let edits =
        lower(&SLIDES_LANG, &files, Some(&evaluated), &swap.edits).expect("the edits lower");
    let text = summary(&applied(&files, &edits));
    assert!(
        text.contains("<KeyMessage design=\"subtle\" key=\"band\" frame="),
        "{text}"
    );
    assert!(
        text.contains("신규 고객이 성장을 이끈다</KeyMessage>"),
        "{text}"
    );
    assert!(
        text.contains("SlideNumber, Title, KeyMessage } from \"@typeslides/components\";"),
        "{text}"
    );
}

#[test]
fn a_design_the_component_does_not_have_is_refused() {
    let files = deck();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let evaluated = tree(&files);
    let path = path_of(&evaluated, "KpiTile", "kpi").expect("the call");
    let err =
        swap_design_edits(&registry, None, &files, &evaluated, &path, "ring").expect_err("refused");
    assert!(
        err.to_string().contains("KpiTile has no design \"ring\""),
        "{err}"
    );
}

#[test]
fn an_element_a_library_tree_design_drew_is_no_deck_source_an_edit_writes() {
    let mut files = deck();
    let text = summary(&files)
        .replacen("import { BulletList,", "import { BulletList, NumberBadge,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <NumberBadge key=\"badge\" design=\"ring\" number=\"7\" frame={{ x: \"1cm\", y: \"1cm\", width: \"2cm\", height: \"2cm\" }} />\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    let evaluated = tree(&files);
    let call = path_of(&evaluated, "NumberBadge", "badge").expect("the call");
    let drawn = format!("{call}/Shape[0]");
    let edit = AstEdit::SetProp {
        target: typecore_lang::ast::Target::Path { element: drawn },
        prop: "name".into(),
        value: "\"x\"".into(),
    };
    let err = lower(&SLIDES_LANG, &files, Some(&evaluated), &[edit]).expect_err("refused");
    assert!(
        err.to_string()
            .contains("is a library design, which is no document source"),
        "{err}"
    );
    // The call itself takes the edit.
    let edit = AstEdit::SetProp {
        target: typecore_lang::ast::Target::Path { element: call },
        prop: "number".into(),
        value: "\"8\"".into(),
    };
    let edits = lower(&SLIDES_LANG, &files, Some(&evaluated), &[edit]).expect("the call's prop");
    assert!(summary(&applied(&files, &edits)).contains("number=\"8\""));
}

const CHARTS: &str = "slides/charts.tsx";

fn charts(files: &Files) -> String {
    String::from_utf8(files[CHARTS].clone()).expect("UTF-8")
}

fn swap_to(
    files: &Files,
    component: &str,
    key: &str,
    target: &str,
    design: Option<&str>,
) -> (Files, ComponentSwap) {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let tree = tree(files);
    let path = path_of(&tree, component, key).expect("the call");
    let components = DeckComponents::of_files(&registry, files);
    let swap = swap_component_edits(&registry, &components, files, &tree, &path, target, design)
        .expect("the swap");
    let edits = lower(&SLIDES_LANG, files, Some(&tree), &swap.edits).expect("the edits lower");
    (applied(files, &edits), swap)
}

#[test]
fn a_chart_kind_change_carries_the_data_and_hides_the_series_a_pie_does_not_draw() {
    let files = deck();
    let (swapped, swap) = swap_to(&files, "BarChart", "revenue", "PieChart", None);
    assert_eq!(swap.warning.as_deref(), Some("mapping-PieChart"));
    assert_eq!(swap.design, "basic");
    assert_eq!(swap.hidden, ["series[1]"]);
    assert!(swap.dropped.is_empty() && swap.removed.is_empty());
    let text = charts(&swapped);
    assert!(
        text.contains("<PieChart design=\"basic\"\n        key=\"revenue\""),
        "{text}"
    );
    assert!(
        text.contains("{ name: \"제품 B\", values: [8, 9.5, 11, 10] }"),
        "{text}"
    );
    // The pie draws the first series and reports the second as hidden content.
    let built = build(&swapped, ENTRY, None).expect("the deck builds");
    let hidden: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.code == typeslides_doc::Code::DesignContentHidden)
        .collect();
    assert_eq!(hidden.len(), 1, "{hidden:?}");
    assert_eq!(hidden[0].expected, ["series[1]"]);
}

#[test]
fn a_component_swap_takes_out_the_settings_the_target_does_not_take() {
    let files = deck();
    let (swapped, swap) = swap_to(&files, "PieChart", "share", "BarChart", Some("basic"));
    assert_eq!(swap.removed, ["doughnut"]);
    assert_eq!(swap.warning, None);
    let text = charts(&swapped);
    assert!(!text.contains("doughnut"), "{text}");
    assert!(
        text.contains("<BarChart design=\"basic\"\n        key=\"share\""),
        "{text}"
    );
    build(&swapped, ENTRY, None).expect("the deck builds");
}

#[test]
fn a_chart_swapped_there_and_back_is_its_source_with_its_design_written() {
    let files = deck();
    let (there, _) = swap_to(&files, "BarChart", "revenue", "LineChart", None);
    let (back, swap) = swap_to(&there, "LineChart", "revenue", "BarChart", None);
    assert!(swap.dropped.is_empty() && swap.removed.is_empty() && swap.hidden.is_empty());
    // The import the swap there added stays.
    assert_eq!(
        charts(&back),
        charts(&files)
            .replacen("<BarChart\n", "<BarChart design=\"basic\"\n", 1)
            .replacen("Title }", "Title, LineChart }", 1)
    );
}

#[test]
fn a_swap_to_a_component_without_a_mapping_is_mapping_missing() {
    let files = deck();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let evaluated = tree(&files);
    let path = path_of(&evaluated, "KpiTile", "kpi").expect("the call");
    let components = DeckComponents::of_files(&registry, &files);
    let swap = |element: &str, target: &str| {
        swap_component_edits(
            &registry,
            &components,
            &files,
            &evaluated,
            element,
            target,
            None,
        )
    };
    let err = swap(&path, "PieChart").expect_err("refused");
    assert!(
        matches!(&err, QueryError::MappingMissing { component, target, targets }
            if component == "KpiTile" && target == "PieChart" && targets.is_empty()),
        "{err:?}"
    );
    let json = serde_json::to_value(&err).expect("serializes");
    assert_eq!(json["kind"], "mapping-missing");
    let path = path_of(&evaluated, "BarChart", "revenue").expect("the call");
    let err = swap(&path, "KpiTile").expect_err("refused");
    assert!(
        err.to_string().contains("it maps to LineChart, PieChart"),
        "{err}"
    );
}
