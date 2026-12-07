//! The registry's library expansions give the trees the JavaScript library gave: every deck
//! under test is evaluated twice, once with the library components as elements the
//! registry expands and once with `legacy-library.js` (the JavaScript the expansions
//! replaced) resolving them at run time, and the two trees are compared node by node.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_registry::Node;
use typecore_script::ModuleSources;
use typeslides_doc::{ENTRY, read_folder};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_script::evaluate;

const LEGACY_LIBRARY: &str = include_str!("legacy-library.js");
const LEGACY_DIR: &str = "__legacy";

/// Every library component, in the forms the JavaScript took.
const EVERY_COMPONENT: &str = r##"
import {
  Animate, Appear, BarChart, BulletList, CenteredTitle, DataTable, DateTime, Fade, FadeOut, Field,
  FloatIn, FlyIn, Footer, LineChart, P, PieChart, Placeholder, Presentation, R, Slide, SlideNumber,
  Split, Subtitle, TextBox, Title, Wipe, Zoom,
} from "@typeslides/components";

const frame = { x: "1cm", y: "2cm", width: "8cm", height: "6cm" };
const quarters = ["Q1", "Q2", "Q3"];

export default (
  <Presentation>
    <Slide layout="a" key="s1">
      <Title key="t">Hello <R bold>world</R> {3}</Title>
      <CenteredTitle>Cover</CenteredTitle>
      <Subtitle name="sub" shape={{ nvSpPr: { cNvPr: { descr: "described" } } }}>Sub</Subtitle>
      <Placeholder type="body" idx={1} frame={frame}>
        <P>one</P>
        <P level={1}>two</P>
      </Placeholder>
      <Placeholder type="pic" idx={2} />
      <TextBox key="tb" frame={frame} fill={{ scheme: "accent1" }}>plain</TextBox>
      <TextBox frame={frame} geometry="ellipse" shape={{ txBody: { bodyPr: { anchor: "ctr" } } }}>
        <P>first</P>
        <P>second</P>
      </TextBox>
      <SlideNumber />
      <SlideNumber idx={4}>Page <Field type="slidenum">‹#›</Field></SlideNumber>
      <DateTime />
      <DateTime format="datetime4">2026-10-16</DateTime>
      <Footer>foot</Footer>
      <BulletList frame={frame} items={["a", 2, { text: "b", items: ["c", { text: "d", items: ["e"] }] }]} />
      <BulletList placeholder={{ type: "body", idx: 1 }} bullet={{ char: "-", font: "Calibri" }} items={["x"]} />
      <DataTable
        frame={frame}
        name="table"
        columns={["2cm", "2cm", "2cm"]}
        rows={[["a", { text: "b", colSpan: 2 }], [{ text: "c", rowSpan: 2 }, "", 3], ["d", null]]}
        header={false}
        banded={false}
        rowHeight="0.8cm"
      />
      <DataTable frame={frame} columns={["3cm"]} rows={[["only"]]} style="{2D5ABB26-0587-4C30-8999-92F81FD0307C}" />
      <BarChart frame={frame} categories={quarters} series={[{ name: "A", values: [1, 2.5, 0.1], color: "#FF0000" }, { name: "B", values: [3, 4, 5] }]} />
      <BarChart frame={frame} name="bars" title="Totals" legend="b" direction="bar" grouping="stacked" dataLabels categories={[2024, 2025, 2026]} series={[{ name: "A", values: [1, 2, 3] }]} />
      <BarChart frame={frame} legend={false} grouping="percentStacked" categories={quarters} series={[{ name: "A", values: [1, 2, 3], color: { scheme: "accent2" } }]} />
      <LineChart frame={frame} markers={false} smooth dataLabels categories={quarters} series={[{ name: "L", values: [1e21, 0.0000001, -3] }]} />
      <LineChart frame={frame} title="Trend" categories={quarters} series={[{ name: "L", values: [1, 2, 3] }, { name: "M", values: [3, 2, 1] }]} />
      <PieChart frame={frame} categories={["in", "out"]} series={[{ name: "share", values: [64, 36] }]} />
      <PieChart frame={frame} doughnut holeSize={60} dataLabels={false} legend="t" categories={["in", "out"]} series={[{ name: "share", values: [1, 3] }]} />
      <Animate>
        <Appear target="t" />
        <Fade target="tb" start="withPrevious" duration={0.75} />
        <FlyIn target="t" start="afterPrevious" from="left" delay={0.25} />
        <FlyIn target="t" from="top" />
        <FlyIn target="t" start="withPrevious" from="right" />
        <FlyIn target="t" start="withPrevious" />
        <Wipe target="t" start="withPrevious" from="right" />
        <Wipe target="t" />
        <Zoom target="t" start="afterPrevious" />
        <Split target="t" />
        <FloatIn target="t" start="withPrevious" duration={2} />
        <FadeOut target="t" start="afterPrevious" delay={1.5} />
      </Animate>
    </Slide>
  </Presentation>
);
"##;

fn folder(path: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn is_module(path: &str) -> bool {
    [".tsx", ".ts", ".jsx", ".js"]
        .iter()
        .any(|ext| path.ends_with(ext))
        && !path.ends_with(".d.ts")
}

/// The deck's modules transformed, with the main entry pointed at the legacy library.
fn legacy_modules(files: &Files) -> ModuleSources {
    let mut out = BTreeMap::new();
    for (path, bytes) in files.iter().filter(|(p, _)| is_module(p)) {
        let source = std::str::from_utf8(bytes).unwrap();
        let js = typeslides_author::transform(path, source).unwrap_or_else(|e| panic!("{e:#?}"));
        let up = "../".repeat(path.matches('/').count());
        let up = if up.is_empty() { "./".to_string() } else { up };
        let legacy = format!("\"{up}{LEGACY_DIR}/index.js\"");
        let js = js
            .replace("\"@typeslides/components\"", &legacy)
            .replace("'@typeslides/components'", &legacy);
        out.insert(path.clone(), Arc::from(js));
    }
    out.insert(
        format!("{LEGACY_DIR}/index.js"),
        Arc::from(
            "export * from \"@typeslides/components/components.js\";\nexport * from \"./library.js\";\n",
        ),
    );
    out.insert(
        format!("{LEGACY_DIR}/library.js"),
        Arc::from(LEGACY_LIBRARY),
    );
    out
}

/// Counts the nodes of a tree by component.
fn census(node: &Node, out: &mut BTreeMap<String, usize>) {
    *out.entry(node.component.clone()).or_default() += 1;
    for c in &node.children {
        if let typecore_registry::Child::Node(n) = c {
            census(n, out);
        }
    }
}

/// The first place two trees differ, as a path of components.
fn first_difference(a: &Node, b: &Node, path: &str) -> Option<String> {
    let here = format!("{path}/{}", a.component);
    if a.component != b.component
        || a.key != b.key
        || a.source != b.source
        || a.call_stack != b.call_stack
    {
        return Some(format!("{here}: {a:?}\n  against {b:?}"));
    }
    if a.props != b.props {
        return Some(format!(
            "{here} props:\n  {:?}\n  against {:?}",
            a.props, b.props
        ));
    }
    if a.children.len() != b.children.len() {
        return Some(format!(
            "{here}: {} children against {}",
            a.children.len(),
            b.children.len()
        ));
    }
    for (i, (x, y)) in a.children.iter().zip(&b.children).enumerate() {
        use typecore_registry::Child;
        match (x, y) {
            (Child::Node(x), Child::Node(y)) => {
                if let Some(d) = first_difference(x, y, &format!("{here}[{i}]")) {
                    return Some(d);
                }
            }
            (x, y) if x != y => return Some(format!("{here}[{i}]: {x:?} against {y:?}")),
            _ => {}
        }
    }
    None
}

/// The components the JavaScript library defined.
const LEGACY_COMPONENTS: &[&str] = &[
    "Placeholder",
    "Title",
    "CenteredTitle",
    "Subtitle",
    "TextBox",
    "BarChart",
    "LineChart",
    "PieChart",
    "Animate",
    "Appear",
    "Fade",
    "FlyIn",
    "Wipe",
    "Zoom",
    "Split",
    "FloatIn",
    "FadeOut",
    "SlideNumber",
    "DateTime",
    "Footer",
    "BulletList",
    "DataTable",
];

/// Both trees of a deck, expanded by the registry and by the legacy JavaScript; returns
/// the legacy components the deck calls, with how often.
fn compare(label: &str, files: &Files) -> BTreeMap<String, usize> {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let tree = typeslides_doc::evaluate(files, ENTRY)
        .unwrap_or_else(|e| panic!("{label}: {e}"))
        .root;
    let mut calls = BTreeMap::new();
    census(&tree, &mut calls);
    calls.retain(|name, _| LEGACY_COMPONENTS.contains(&name.as_str()));
    let (expanded, findings) = registry.expand_tree(&tree);
    assert!(findings.is_empty(), "{label}: {findings:?}");
    let legacy = evaluate(legacy_modules(files), ENTRY)
        .unwrap_or_else(|e| panic!("{label} (legacy): {e}"))
        .root;
    // The legacy tree holds no library calls; the walk only takes out its nulls.
    let (legacy, _) = registry.expand_tree(&legacy);
    if let Some(d) = first_difference(&expanded, &legacy, "") {
        panic!("{label}: the expansion differs from the JavaScript at {d}");
    }
    calls
}

#[test]
fn every_component_expands_as_the_javascript_did() {
    let files: Files = BTreeMap::from([(ENTRY.to_string(), EVERY_COMPONENT.as_bytes().to_vec())]);
    let calls = compare("every component", &files);
    let missing: Vec<&&str> = LEGACY_COMPONENTS
        .iter()
        .filter(|c| !calls.contains_key(**c))
        .collect();
    assert!(missing.is_empty(), "not exercised: {missing:?}");
}

#[test]
fn the_quarterly_deck_expands_as_the_javascript_did() {
    assert!(!compare("quarterly", &folder("../../testing/decks/quarterly")).is_empty());
}

#[test]
fn the_feature_deck_expands_as_the_javascript_did() {
    assert!(!compare("feature deck", &folder("../../testing/feature-deck/deck")).is_empty());
}
