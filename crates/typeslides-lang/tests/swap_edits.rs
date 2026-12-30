//! The swaps on the incremental path (`docs/design/component-model.md`, 「실시간 편집 경로」):
//! each edit, applied as an editor applies it, builds through the memo exactly as a full
//! build of the edited files does, and writes again only the slide it changes.

use std::collections::BTreeSet;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;
use typeslides_lang::SlidesQueryError;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, ParamValue, Target, lower};
use typecore_lang::rekey_edits;
use typecore_lang::{BoxKind, box_kind_edits};
use typecore_registry::{Child, Node};
use typeslides_doc::{
    Code, ENTRY, Memo, SourceEdit, VariantSelection, build, build_variant, evaluate, read_folder,
};
use typeslides_lang::{
    FillRequest, MakeComponent, MakeInto, UnitChoice, UnitTo, hidden_content_with,
    layout_change_edits, layout_change_plan, make_component_edits, pattern_fill,
    swap_component_edits, swap_design_edits, swap_pattern_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, SampleSpec};

use crate::common;
use common::applied;
use typeslides_registry::PRESENTATION_COMPONENTS;

pub const SUMMARY: &str = "slides/summary.tsx";
const CHARTS: &str = "slides/charts.tsx";
const PLAN: &str = "slides/plan.tsx";

pub fn replaced(mut files: Files, file: &str, from: &str, to: &str) -> Files {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
}

/// The quarterly deck with a figure tile and an alias band on the summary slide, and a grid
/// of two text boxes on the plan slide.
fn deck() -> Files {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let files = replaced(
        files,
        SUMMARY,
        "import { BulletList,",
        "import { BulletList, KpiTile, TakeawayBand,",
    );
    let files = replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" upColor=\"#1B5E20\" />\n      <TakeawayBand key=\"band\" frame={{ x: \"10cm\", y: \"13cm\", width: \"20cm\", height: \"2cm\" }}>신규 고객이 성장을 이끈다</TakeawayBand>\n      <DateTime key=\"date\" />",
    );
    let files = replaced(files, PLAN, "import {", "import { Box, TextBox,");
    replaced(
        files,
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Box key=\"grid\" position=\"absolute\" inset=\"12cm auto auto 1cm\" width=\"20cm\" height=\"3cm\" display=\"grid\" gridTemplateColumns=\"1fr 1fr\">\n        <TextBox key=\"left\" gridColumn=\"1\" gridRow=\"1\">왼쪽</TextBox>\n        <TextBox key=\"right\" gridColumn=\"2\" gridRow=\"1\">오른쪽</TextBox>\n      </Box>",
    )
}

pub fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

pub fn path_of(node: &Node, component: &str, key: &str) -> String {
    fn find(node: &Node, component: &str, key: &str) -> Option<String> {
        if node.component == component && node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, component, key),
            Child::Text(_) => None,
        })
    }
    find(node, component, key).unwrap_or_else(|| panic!("no <{component} key={key:?}>"))
}

/// The files the source edits change.
fn changed_files(edits: &[SourceEdit]) -> Changed {
    Changed::Files(
        edits
            .iter()
            .map(|e| e.file.clone())
            .collect::<BTreeSet<_>>(),
    )
}

/// Applies `edits` to `files` through `memo`: the memoized build equals the full build of
/// the edited files, and only `slides` slides are written again.
pub fn through_memo(memo: &mut Memo, files: &mut Files, edits: &[AstEdit], slides: u64) {
    through_memo_in(
        memo,
        files,
        edits,
        Vec::new(),
        &VariantSelection::default(),
        slides,
    );
}

/// [`through_memo`] with the variant-file edits `rekeys` in the same patch, built in the
/// variant `selection`.
fn through_memo_in(
    memo: &mut Memo,
    files: &mut Files,
    edits: &[AstEdit],
    rekeys: Vec<SourceEdit>,
    selection: &VariantSelection,
    slides: u64,
) {
    let root = tree(files);
    let mut lowered = lower(&SLIDES_LANG, files, Some(&root), edits).expect("the edits lower");
    lowered.extend(rekeys);
    *files = applied(files, &lowered);
    let before = memo.work();
    let incremental = memo
        .build_variant(files, ENTRY, None, &changed_files(&lowered), selection)
        .expect("the edited deck builds");
    let full =
        build_variant(files, ENTRY, None, selection).expect("the edited deck builds in full");
    assert!(
        incremental == full,
        "the memoized build differs from the full one"
    );
    let work = memo.work();
    assert_eq!(
        work.parts.parts_built - before.parts.parts_built,
        slides,
        "slides written again"
    );
}

#[test]
fn every_swap_builds_as_the_full_build_and_writes_its_slide_alone() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");

    // A design swap that takes out a design setting.
    let root = tree(&files);
    let swap = swap_design_edits(
        &registry,
        None,
        &files,
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        "headline",
    )
    .expect("the swap");
    assert_eq!(swap.removed, ["upColor"]);
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // A design swap back, with no design setting to take out.
    let root = tree(&files);
    let swap = swap_design_edits(
        &registry,
        None,
        &files,
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        "basic",
    )
    .expect("the swap");
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // An alias tag's swap: the tag and its element path change.
    let root = tree(&files);
    let swap = swap_design_edits(
        &registry,
        None,
        &files,
        &root,
        &path_of(&root, "TakeawayBand", "band"),
        "subtle",
    )
    .expect("the swap");
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // A swap to another component: a bar chart becomes a pie.
    let root = tree(&files);
    let swap = swap_component_edits(
        &registry,
        &DeckComponents::of_files(&registry, &files),
        &files,
        &root,
        &path_of(&root, "BarChart", "revenue"),
        "PieChart",
        None,
    )
    .expect("the swap");
    through_memo(&mut memo, &mut files, &swap.edits, 1);
    assert!(String::from_utf8_lossy(&files[CHARTS]).contains("<PieChart design=\"basic\""));

    // A grid box laid out across: its items lose their grid placements.
    let root = tree(&files);
    let edits =
        box_kind_edits(&root, &path_of(&root, "Box", "grid"), BoxKind::Row).expect("the edits");
    through_memo(&mut memo, &mut files, &edits, 1);
    let plan = String::from_utf8_lossy(&files[PLAN]).to_string();
    assert!(
        !plan.contains("gridRow") && !plan.contains("gridColumn"),
        "{plan}"
    );

    // On the layout a slide follows, one whose placeholders all have their pair stays as it is;
    // the quarterly master has one layout, so the layout change itself is the next deck's.
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let slide = path_of(&root, "Slide", "summary");
    let plan =
        layout_change_plan(&built, &files, &root, &slide, "title-content").expect("the plan");
    assert!(
        plan.placeholders.iter().all(|p| p.paired.is_some()),
        "{plan:#?}"
    );
    let edits = layout_change_edits(&root, &plan, &[]).expect("the edits");
    assert!(edits.is_empty(), "{edits:#?}");
    assert!(layout_change_plan(&built, &files, &root, &slide, "no-such-layout").is_err());
}

#[test]
fn a_layout_change_builds_as_the_full_build_and_writes_its_slide_alone() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
        .expect("the master")
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    files.insert(
        ENTRY.into(),
        b"import { P, Placeholder, Presentation, Slide, Title } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Slide layout=\"twoObj\" key=\"two\">\n      <Title>Two</Title>\n      <Placeholder key=\"left\" type=\"body\" idx={1}><P>Left</P></Placeholder>\n      <Placeholder key=\"right\" type=\"body\" idx={2}><P>Right</P></Placeholder>\n    </Slide>\n    <Slide layout=\"obj\" key=\"other\">\n      <Title>Other</Title>\n    </Slide>\n  </Presentation>\n);\n".to_vec(),
    );
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let slide = path_of(&root, "Slide", "two");
    let plan = layout_change_plan(&built, &files, &root, &slide, "obj").expect("the plan");
    let edits = layout_change_edits(&root, &plan, &[]).expect("the edits");
    through_memo(&mut memo, &mut files, &edits, 1);
}

/// The variant file that moves the summary slide's band and its tile for the `exec` audience.
const EXEC: &str = r#"{
  "values": {
    "slides/summary.tsx#default/Slide[\"summary\"]/TakeawayBand[\"band\"]@frame.y": "14cm",
    "slides/summary.tsx#default/Slide[\"summary\"]/KpiTile[\"kpi\"]@value": "500억"
  }
}
"#;

#[test]
fn an_alias_swap_rekeys_the_variant_values_of_its_call_in_the_same_patch() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = deck();
    files.insert(
        ".typeslides/config.json".into(),
        format!(
            r#"{{ "library": {}, "variants": {{ "audience": [{{ "id": "exec", "label": "Executives" }}] }} }}"#,
            Registry::shared().newest_pins().to_json()
        )
        .into_bytes(),
    );
    files.insert(
        "variants/audience/exec.json".into(),
        EXEC.as_bytes().to_vec(),
    );
    let exec = VariantSelection {
        audience: Some("exec".into()),
        ..VariantSelection::default()
    };
    let unresolved = |files: &Files| {
        build_variant(files, ENTRY, None, &exec)
            .expect("the variant builds")
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::OverrideUnresolved)
            .count()
    };
    assert_eq!(unresolved(&files), 0);
    let mut memo = Memo::default();
    memo.build_variant(&files, ENTRY, None, &Changed::All, &exec)
        .expect("the deck builds");

    let root = tree(&files);
    let swap = swap_design_edits(
        &registry,
        None,
        &files,
        &root,
        &path_of(&root, "TakeawayBand", "band"),
        "subtle",
    )
    .expect("the swap");
    assert_eq!(swap.rekeyed.len(), 1, "{:?}", swap.rekeyed);
    assert_eq!(
        swap.rekeyed[0].to,
        "slides/summary.tsx#default/Slide[\"summary\"]/KeyMessage[\"band\"]@frame.y"
    );
    through_memo_in(&mut memo, &mut files, &swap.edits, swap.rekeys, &exec, 1);
    assert_eq!(
        unresolved(&files),
        0,
        "the moved band still finds its value"
    );
    let text = String::from_utf8_lossy(&files["variants/audience/exec.json"]).to_string();
    assert!(
        text.contains("KpiTile[\\\"kpi\\\"]@value"),
        "the tile's key stays: {text}"
    );

    // A design swap within one component writes no key anew.
    let root = tree(&files);
    let swap = swap_design_edits(
        &registry,
        None,
        &files,
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        "headline",
    )
    .expect("the swap");
    assert!(swap.rekeys.is_empty());
    through_memo_in(&mut memo, &mut files, &swap.edits, swap.rekeys, &exec, 1);
    assert_eq!(unresolved(&files), 0);
}

#[test]
fn a_rekey_writes_a_renamed_prop_into_the_keys_of_the_element_itself() {
    let mut files = deck();
    files.insert(
        "variants/audience/exec.json".into(),
        EXEC.as_bytes().to_vec(),
    );
    let root = tree(&files);
    let (edits, rekeyed) = rekey_edits(
        &SLIDES_LANG,
        &files,
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        "KpiCard",
        &[("value", "amount")],
    )
    .expect("the rekey");
    assert_eq!(edits.len(), 1);
    assert_eq!(
        rekeyed[0].to,
        "slides/summary.tsx#default/Slide[\"summary\"]/KpiCard[\"kpi\"]@amount"
    );
    let out = applied(&files, &edits);
    let text = String::from_utf8_lossy(&out["variants/audience/exec.json"]).to_string();
    assert!(text.contains("KpiCard[\\\"kpi\\\"]@amount"), "{text}");
    assert!(
        text.contains("TakeawayBand[\\\"band\\\"]@frame.y"),
        "the band's key stays: {text}"
    );
}

/// The summary slide's figure written as two text boxes, which `make_component_edits` makes a
/// component: its texts the roles `label` and `value`.
fn figure_deck() -> Files {
    let files = replaced(
        deck(),
        SUMMARY,
        "import { BulletList,",
        "import { BulletList, TextBox,",
    );
    replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <TextBox key=\"label\" frame={{ x: \"2cm\", y: \"16cm\", width: \"6cm\", height: \"1cm\" }}>매출</TextBox>\n      <TextBox key=\"value\" frame={{ x: \"2cm\", y: \"17cm\", width: \"6cm\", height: \"2cm\" }}>412억</TextBox>\n      <DateTime key=\"date\" />",
    )
}

fn make_request(root: &Node, into: MakeInto) -> MakeComponent {
    let target = |key: &str| Target::Path {
        element: path_of(root, "TextBox", key),
    };
    let value = |key: &str, name: &str| ParamValue {
        target: target(key),
        path: vec!["children".into(), "0".into()],
        name: name.into(),
        label: None,
    };
    MakeComponent {
        targets: vec![target("label"), target("value")],
        values: vec![value("label", "label"), value("value", "value")],
        into,
    }
}

#[test]
fn a_made_component_builds_through_the_memo_as_in_full_and_writes_its_slide_alone() {
    let registry = Registry::shared();
    for into in [
        MakeInto::New {
            component: "Figure".into(),
            label: "수치".into(),
            design: "stacked".into(),
            design_label: None,
        },
        MakeInto::Existing {
            component: "KpiTile".into(),
            design: "stacked".into(),
            design_label: None,
        },
    ] {
        let mut files = figure_deck();
        let mut memo = Memo::default();
        memo.build(&files, ENTRY, None, &Changed::All)
            .expect("the deck builds");
        let root = tree(&files);
        let made = make_component_edits(registry, &files, &root, &make_request(&root, into))
            .expect("the selection makes a component");
        files = applied(&files, &made.edits);
        let before = memo.work();
        let incremental = memo
            .build(&files, ENTRY, None, &changed_files(&made.edits))
            .unwrap_or_else(|e| panic!("{} builds: {e}", made.component));
        let full = build(&files, ENTRY, None).expect("the made deck builds in full");
        assert!(
            incremental == full,
            "the memoized build differs from the full one"
        );
        assert_eq!(
            memo.work().parts.parts_built - before.parts.parts_built,
            1,
            "{}: slides written again",
            made.component
        );
        // The slide calls the component, whose design drew the two texts in the call's place.
        fn calls(node: &Node, component: &str) -> bool {
            node.component == component
                || node.children.iter().any(|c| match c {
                    Child::Node(n) => calls(n, component),
                    Child::Text(_) => false,
                })
        }
        assert!(calls(&tree(&files), &made.component), "{}", made.component);
    }
}

const PATTERNS: &str = "slides/patterns.tsx";

/// A deck on the catalog's example master, whose slide layouts are of the title, content,
/// section, two-content and picture types: an opening slide calling the slide pattern `Cover`,
/// a slide of a title over two points and a closing slide, each a slide of its own.
fn pattern_deck() -> Files {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
        .expect("the master")
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    files.insert(
        ENTRY.into(),
        b"import { Presentation } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\nimport Patterns from \"./slides/patterns\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Patterns />\n  </Presentation>\n);\n".to_vec(),
    );
    files.insert(
        PATTERNS.into(),
        b"import { P, Placeholder, Slide, Title } from \"@typeslides/components\";\nimport { Cover } from \"@typeslides/library\";\n\nexport default function Patterns() {\n  return (\n    <>\n      <Slide layout=\"title\" key=\"opening\">\n        <Cover key=\"cover\" design=\"centered\" title=\"Results\" subtitle=\"2026\" />\n      </Slide>\n      <Slide layout=\"obj\" key=\"choice\">\n        <Title>Two ways</Title>\n        <Placeholder key=\"body\" type=\"body\" idx={1}><P>Build it</P><P>Buy it</P></Placeholder>\n      </Slide>\n      <Slide layout=\"obj\" key=\"end\">\n        <Title>Thanks</Title>\n      </Slide>\n    </>\n  );\n}\n".to_vec(),
    );
    files
}

/// A call of each component that declares a mapping beyond the charts, written on the
/// summary slide, with the pairs each declares: the target, the message that says how the
/// meaning changes and the settings the target does not take, which the swap takes out.
pub struct Mapped {
    pub component: &'static str,
    pub key: &'static str,
    pub call: &'static str,
    /// The texts the call's role values hold, which a swap carries unchanged.
    texts: &'static [&'static str],
    pub pairs: &'static [(&'static str, &'static str, &'static [&'static str])],
    /// The target settings a swap writes because the target requires them, by target.
    written: &'static [(&'static str, &'static str)],
}

pub const MAPPED: &[Mapped] = &[
    Mapped {
        component: "ProcessSteps",
        key: "steps",
        call: r#"<ProcessSteps key="steps" design="chevron" position="absolute" inset="13cm auto auto 2cm" width="20cm" stepHeight="2cm" items={["Plan", "Build", "Ship"]} />"#,
        texts: &["Plan", "Build", "Ship"],
        pairs: &[
            ("Cycle", "mapping-Cycle", &["stepHeight"]),
            ("BulletList", "mapping-BulletList", &["stepHeight"]),
        ],
        written: &[("Cycle", "diameter")],
    },
    Mapped {
        component: "Cycle",
        key: "loop",
        call: r#"<Cycle key="loop" position="absolute" inset="13cm auto auto 2cm" diameter="4cm" items={["Plan", "Build", "Ship"]} />"#,
        texts: &["Plan", "Build", "Ship"],
        pairs: &[
            ("ProcessSteps", "mapping-ProcessSteps", &["diameter"]),
            ("BulletList", "mapping-BulletList", &["diameter"]),
        ],
        written: &[("ProcessSteps", "stepHeight")],
    },
    Mapped {
        component: "Pyramid",
        key: "levels",
        call: r#"<Pyramid key="levels" design="tapered" position="absolute" inset="13cm auto auto 2cm" width="10cm" layerHeight="1cm" items={["Vision", "Plans", "Tasks"]} />"#,
        texts: &["Vision", "Plans", "Tasks"],
        pairs: &[("BulletList", "mapping-BulletList", &["layerHeight"])],
        written: &[],
    },
    Mapped {
        component: "Hierarchy",
        key: "org",
        call: r#"<Hierarchy key="org" position="absolute" inset="13cm auto auto 2cm" width="12cm" items={[{ text: "CEO", items: ["CTO", "CFO"] }]} />"#,
        texts: &["CEO", "CTO", "CFO"],
        pairs: &[("BulletList", "mapping-BulletList", &[])],
        written: &[],
    },
    Mapped {
        component: "KeyMessage",
        key: "takeaway",
        call: r#"<KeyMessage key="takeaway" design="band" frame={{ x: "2cm", y: "13cm", width: "20cm", height: "2cm" }}>Growth comes from new customers</KeyMessage>"#,
        texts: &["Growth comes from new customers"],
        pairs: &[("Callout", "mapping-Callout", &[])],
        written: &[],
    },
    Mapped {
        component: "Callout",
        key: "remark",
        call: r#"<Callout key="remark" frame={{ x: "2cm", y: "13cm", width: "8cm", height: "3cm" }} tailSide="left">The dip is the holiday week</Callout>"#,
        texts: &["The dip is the holiday week"],
        pairs: &[("KeyMessage", "mapping-KeyMessage", &["tailSide"])],
        written: &[],
    },
];

/// The quarterly deck with `entry`'s call on the summary slide, pinned to `pins` (the newest
/// library's when `None`).
pub fn mapped_deck(entry: &Mapped, pins: Option<&str>) -> Files {
    let files = replaced(
        deck(),
        SUMMARY,
        "import { BulletList,",
        "import { BulletList, Callout, Cycle, Hierarchy, KeyMessage, Pyramid, ProcessSteps,",
    );
    let mut files = replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        &format!("      {}\n      <DateTime key=\"date\" />", entry.call),
    );
    files.insert(
        ".typeslides/config.json".into(),
        format!(
            r#"{{ "library": {} }}"#,
            pins.map_or_else(
                || Registry::shared().newest_pins().to_json(),
                str::to_string
            )
        )
        .into_bytes(),
    );
    files
}

#[test]
fn a_pattern_swap_writes_the_layout_its_target_needs_and_its_slide_alone() {
    let registry = Registry::shared();
    let mut files = pattern_deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    // Cover fills the title slide's centred title and subtitle; SectionBreak fills a section
    // slide's title and body, which its contract's mapping carries the two roles to.
    let swap = swap_pattern_edits(
        registry,
        &files,
        &built,
        &root,
        &path_of(&root, "Cover", "cover"),
        "SectionBreak",
        None,
    )
    .expect("the swap");
    assert!(
        swap.edits.iter().any(|e| matches!(
            e,
            AstEdit::SetProp { prop, value, .. } if prop == "layout" && value == "\"secHead\""
        )),
        "{:#?}",
        swap.edits
    );
    through_memo(&mut memo, &mut files, &swap.edits, 1);
    let text = String::from_utf8_lossy(&files[PATTERNS]).to_string();
    assert!(
        text.contains("<Slide layout=\"secHead\" key=\"opening\">")
            && text.contains("<SectionBreak key=\"cover\" design=\"heading\"")
            && text.contains("title=\"Results\"")
            && text.contains("subtitle=\"2026\""),
        "{text}"
    );

    // A pattern its contract declares no mapping to is refused.
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let err = swap_pattern_edits(
        registry,
        &files,
        &built,
        &root,
        &path_of(&root, "SectionBreak", "cover"),
        "TwoOptions",
        None,
    )
    .expect_err("no mapping to TwoOptions");
    assert!(matches!(err, QueryError::MappingMissing { .. }), "{err:?}");
}

#[test]
fn a_slide_filled_into_two_options_takes_the_two_content_layout_and_its_slide_alone() {
    let registry = Registry::shared();
    let mut files = pattern_deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let slide = path_of(&root, "Slide", "choice");
    let unit = |element: &str, to: UnitTo| UnitChoice {
        element: format!("{slide}/{element}"),
        path: Vec::new(),
        to,
    };
    let role = |r: &str| UnitTo::Role { role: r.into() };
    let request = FillRequest {
        slide: slide.clone(),
        pattern: "TwoOptions".into(),
        design: None,
        units: vec![
            unit("Title[0]", role("title")),
            unit("Placeholder[\"body\"]/P[0]", role("left")),
            unit("Placeholder[\"body\"]/P[1]", role("right")),
            unit("Placeholder[\"body\"]", UnitTo::Drop),
        ],
    };
    let fill = pattern_fill(
        registry,
        &files,
        &built,
        &root,
        &request,
        &SampleSpec::default(),
    )
    .expect("the fill");
    // The contract fills a title and two bodies, which the two-content layout alone holds.
    assert_eq!(fill.design, "columns");
    assert_eq!(fill.layout, "twoObj");
    through_memo(&mut memo, &mut files, &fill.edits, 1);
    let text = String::from_utf8_lossy(&files[PATTERNS]).to_string();
    assert!(
        text.contains("<Slide layout=\"twoObj\" key=\"choice\">\n        <TwoOptions design=\"columns\" title=\"Two ways\" left={[\"Build it\"]} right={[\"Buy it\"]} />"),
        "{text}"
    );
}

#[test]
fn a_pattern_the_deck_has_no_slide_layout_for_is_refused_with_the_nearest() {
    // The quarterly master's one slide layout holds a title and a body: a section break stands
    // on it, a cover's centred title and subtitle do not.
    let registry = Registry::shared();
    let files = replaced(
        replaced(
            deck(),
            PLAN,
            "import {",
            "import { SectionBreak } from \"@typeslides/library\";\nimport {",
        ),
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<SectionBreak key=\"part\" design=\"heading\" title=\"2부\" />",
    );
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let err = swap_pattern_edits(
        registry,
        &files,
        &built,
        &root,
        &path_of(&root, "SectionBreak", "part"),
        "Cover",
        None,
    )
    .expect_err("no title slide layout");
    assert!(
        matches!(err.product_error(), Some(SlidesQueryError::PatternLayoutMissing { needs, nearest, .. })
            if needs == &["ctrTitle", "subTitle"] && nearest.as_deref() == Some("title-content")),
        "{err:?}"
    );
}

const CARD_CONTRACT: &str = r#"{
  "id": "Card",
  "version": 1,
  "level": "block",
  "label": "Card",
  "summary": "A titled card with an optional note.",
  "gallery": "shape",
  "keywords": ["card"],
  "roles": [
    { "name": "title", "kind": "text", "required": true, "type": "string", "description": "The title." },
    { "name": "note", "kind": "text", "type": "string", "description": "A note." }
  ],
  "defaultDesign": "basic"
}
"#;

const CARD_BASIC: &str = r#"{
  "component": "Card",
  "id": "basic",
  "version": 1,
  "form": { "tree": "basic.tsx" },
  "requiresContract": 1,
  "settings": [{ "name": "ring", "type": "string", "description": "A ring." }]
}
"#;

const CARD_WIDE: &str = r#"{
  "component": "Card",
  "id": "wide",
  "version": 1,
  "form": { "tree": "wide.tsx" },
  "requiresContract": 1,
  "renders": ["note"]
}
"#;

const CARD_TSX: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Card({ title, note, frame, name }) {
  return (
    <Shape geometry="rect" frame={frame} name={name}>
      <P><R>{title}</R></P>
      {note ? <P><R>{note}</R></P> : null}
    </Shape>
  );
}
"#;

const BOXED: &str = r#"{ "component": "KpiTile", "id": "boxed", "version": 1, "form": { "tree": "boxed.tsx" }, "requiresContract": 1 }
"#;

const BOXED_TSX: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Boxed({ label, value, frame, name }) {
  return (
    <Shape geometry="rect" frame={frame} name={name}>
      <P><R>{label}</R></P>
      <P><R>{value}</R></P>
    </Shape>
  );
}
"#;

/// The deck with a deck component `Card` and a deck design `boxed` of the library's `KpiTile`.
pub fn deck_with_components() -> Files {
    let mut files = deck();
    for (path, text) in [
        ("components/index.ts", "export const Card = \"Card\";\n"),
        ("components/Card/component.json", CARD_CONTRACT),
        ("components/Card/designs/basic.json", CARD_BASIC),
        ("components/Card/designs/basic.tsx", CARD_TSX),
        ("components/Card/designs/wide.json", CARD_WIDE),
        ("components/Card/designs/wide.tsx", CARD_TSX),
        ("components/KpiTile/designs/boxed.json", BOXED),
        ("components/KpiTile/designs/boxed.tsx", BOXED_TSX),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    let files = replaced(
        files,
        SUMMARY,
        "import { BulletList,",
        "import { Card } from \"../components\";\nimport { BulletList,",
    );
    replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <Card key=\"card\" frame={{ x: \"10cm\", y: \"9cm\", width: \"8cm\", height: \"3cm\" }} title=\"Revenue\" note=\"Up\" ring=\"1\" />\n      <DateTime key=\"date\" />",
    )
}

#[test]
fn deck_designs_swap_and_report_hidden_content_as_library_designs_do() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = deck_with_components();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");

    // A deck component's call: its default design hides the note, and `wide` draws it.
    let root = tree(&files);
    let card = path_of(&root, "Card", "card");
    let components = DeckComponents::of_files(&registry, &files);
    let hidden = hidden_content_with(
        &registry,
        Some(&components),
        &root,
        &card,
        &Default::default(),
    )
    .expect("the call");
    assert_eq!(
        (hidden.component.as_str(), hidden.design.as_str()),
        ("Card", "basic")
    );
    assert_eq!(hidden.hidden, ["note"]);
    assert_eq!(hidden.drawn_by, ["wide"]);

    // The swap writes the design and takes out the design setting `wide` lacks.
    let swap = swap_design_edits(&registry, Some(&components), &files, &root, &card, "wide")
        .expect("the swap");
    assert_eq!((swap.from.as_str(), swap.to.as_str()), ("basic", "wide"));
    assert_eq!(swap.removed, ["ring"]);
    assert!(swap.hidden.is_empty(), "{:?}", swap.hidden);
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // The library's call to a deck design: its design settings and the content the deck
    // design does not draw are reported, and no version is pinned.
    let root = tree(&files);
    let components = DeckComponents::of_files(&registry, &files);
    let kpi = path_of(&root, "KpiTile", "kpi");
    let swap = swap_design_edits(&registry, Some(&components), &files, &root, &kpi, "boxed")
        .expect("the swap");
    assert_eq!((swap.from.as_str(), swap.to.as_str()), ("basic", "boxed"));
    assert_eq!(swap.hidden, ["delta"]);
    assert!(
        swap.edits
            .iter()
            .all(|e| !matches!(e, AstEdit::SetLibraryPins { .. })),
        "{:?}",
        swap.edits
    );
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // Back from the deck design to a library design.
    let root = tree(&files);
    let components = DeckComponents::of_files(&registry, &files);
    let hidden = hidden_content_with(
        &registry,
        Some(&components),
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        &Default::default(),
    )
    .expect("the call");
    assert_eq!(hidden.design, "boxed");
    assert_eq!(hidden.hidden, ["delta"]);
    assert!(
        hidden.drawn_by.contains(&"basic".to_string()),
        "{:?}",
        hidden.drawn_by
    );
    let swap = swap_design_edits(
        &registry,
        Some(&components),
        &files,
        &root,
        &path_of(&root, "KpiTile", "kpi"),
        "basic",
    )
    .expect("the swap");
    assert_eq!((swap.from.as_str(), swap.to.as_str()), ("boxed", "basic"));
    through_memo(&mut memo, &mut files, &swap.edits, 1);

    // A design nobody has names the deck's designs among the others.
    let root = tree(&files);
    let components = DeckComponents::of_files(&registry, &files);
    let err = swap_design_edits(&registry, Some(&components), &files, &root, &card, "round")
        .expect_err("refused");
    assert!(err.to_string().contains("basic, wide"), "{err}");
    // Without the deck a deck component's call is no call of a component with designs.
    assert!(swap_design_edits(&registry, None, &files, &root, &card, "basic").is_err());
}

fn summary_text(files: &Files) -> String {
    String::from_utf8(files[SUMMARY].clone()).expect("UTF-8")
}

#[test]
fn every_declared_role_mapping_swaps_by_its_roles_and_builds_as_the_full_build() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for entry in MAPPED {
        for (target, warning, removed) in entry.pairs {
            let at = format!("{} to {target}", entry.component);
            let mut files = mapped_deck(entry, None);
            let mut memo = Memo::default();
            memo.build(&files, ENTRY, None, &Changed::All)
                .expect("the deck builds");
            let before_text = summary_text(&files);
            let root = tree(&files);
            let swap = swap_component_edits(
                &registry,
                &DeckComponents::of_files(&registry, &files),
                &files,
                &root,
                &path_of(&root, entry.component, entry.key),
                target,
                None,
            )
            .unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(swap.warning.as_deref(), Some(*warning), "{at}");
            assert!(swap.dropped.is_empty(), "{at}: {:?}", swap.dropped);
            assert!(swap.hidden.is_empty(), "{at}: {:?}", swap.hidden);
            let mut taken: Vec<&str> = swap.removed.iter().map(String::as_str).collect();
            taken.sort_unstable();
            let mut expected = removed.to_vec();
            expected.sort_unstable();
            assert_eq!(taken, expected, "{at}: settings taken out");
            let written: Vec<&str> = entry
                .written
                .iter()
                .filter(|(t, _)| t == target)
                .map(|(_, name)| *name)
                .collect();
            assert_eq!(swap.written, written, "{at}: settings written");
            through_memo(&mut memo, &mut files, &swap.edits, 1);
            let after = summary_text(&files);
            let call = after
                .lines()
                .find(|l| {
                    l.contains(&format!("<{target} "))
                        && l.contains("key=\"{}\"".replace("{}", entry.key).as_str())
                })
                .unwrap_or_else(|| panic!("{at}: no <{target}> call in {after}"));
            assert!(
                call.contains(&format!("design=\"{}\"", swap.design)),
                "{at}: {call}"
            );
            assert!(!after.contains(&format!("<{} ", entry.component)), "{at}");
            // The values the mapping carries stay as the source wrote them.
            for text in entry.texts {
                assert!(
                    before_text.contains(text) && after.contains(text),
                    "{at}: {text}"
                );
            }
        }
    }
}

#[test]
fn a_deck_pinned_to_the_first_version_has_no_mapping_to_the_new_targets() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for entry in MAPPED {
        let files = mapped_deck(entry, Some("{}"));
        let root = tree(&files);
        for (target, _, _) in entry.pairs {
            let err = swap_component_edits(
                &registry,
                &DeckComponents::of_files(&registry, &files),
                &files,
                &root,
                &path_of(&root, entry.component, entry.key),
                target,
                None,
            )
            .expect_err("the first version declares no such mapping");
            assert!(
                matches!(&err, QueryError::MappingMissing { component, target: t, .. }
                    if component == entry.component && t == target),
                "{} to {target}: {err:?}",
                entry.component
            );
        }
    }
}
