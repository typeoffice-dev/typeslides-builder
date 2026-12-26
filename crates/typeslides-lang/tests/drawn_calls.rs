//! The components a design's drawing calls (`docs/design/component-model.md`, versions): an
//! edit that puts the design into a deck pins them with it, so the deck builds as the edit
//! leaves it, and a deck that builds one of them at a version the drawing does not take is
//! told to update that component first.

use std::collections::BTreeMap;
use std::path::Path;

use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, lower};
use typecore_registry::Node;
use typeslides_author::print_element_with;
use typeslides_doc::{ENTRY, build, evaluate, read_folder};
use typeslides_lang::{
    FillRequest, NewCall, Placement, SLIDES_LANG, SampleDeck, UnitChoice, UnitTo, design_offers,
    needs_component_update, new_call, pattern_fill, pattern_layout_in, swap_design_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, Level, SampleSpec};

use crate::common::applied;
use crate::swap_edits::{path_of, replaced, tree};

const CONFIG: &str = ".typeslides/config.json";
const MASTER: &str = "masters/corporate.tsx";
const PLAN: &str = "slides/plan.tsx";
const ADDED: &str = "slides/added.tsx";

/// A block of the deck the calls below stand beside.
const PLAN_TITLE: &str = "<Title>다음 분기 계획</Title>";

/// The quarterly deck pinning the library versions `library`, a JSON object, or none, with a
/// slide layout for every placeholder set a slide pattern fills. Its slides of charts and of a
/// table, which are written for later contracts than the first, are taken out.
fn deck(library: Option<&str>) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    match library {
        Some(library) => files.insert(
            CONFIG.into(),
            format!("{{ \"library\": {library} }}").into_bytes(),
        ),
        None => files.remove(CONFIG),
    };
    let layouts = r#"      <Layout id="opening" name="표지" type="title">
        <Shape key="title" placeholder={{ type: "ctrTitle" }} />
        <Shape key="subtitle" placeholder={{ type: "subTitle", idx: 1 }} />
      </Layout>
      <Layout id="picture" name="그림" type="picTx">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="picture" placeholder={{ type: "pic", idx: 1 }}
               frame={{ x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" }} />
      </Layout>
      <Layout id="two" name="콘텐츠 2개" type="twoObj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="left" placeholder={{ type: "body", idx: 1 }}
               frame={{ x: "1.27cm", y: "4.45cm", width: "15cm", height: "12.6cm" }} />
        <Shape key="right" placeholder={{ type: "body", idx: 2 }}
               frame={{ x: "17.6cm", y: "4.45cm", width: "15cm", height: "12.6cm" }} />
      </Layout>
    </Master>"#;
    let files = replaced(files, MASTER, "    </Master>", layouts);
    let files = replaced(files, ENTRY, "      <Charts />\n", "");
    replaced(files, ENTRY, "      <Summary />\n", "")
}

/// `deck` with `call`, one element, beside the title of its plan slide.
fn holding(deck: Files, component: &str, call: &str) -> Files {
    let files = replaced(
        deck,
        PLAN,
        "import {",
        &format!("import {{ {component} }} from \"@typeslides/library\";\nimport {{"),
    );
    replaced(
        files,
        PLAN,
        PLAN_TITLE,
        &format!("{PLAN_TITLE}\n      {call}"),
    )
}

const TABLE: &str = r#"<DataTable key="held" frame={{ x: "2cm", y: "12cm", width: "6cm", height: "2cm" }} columns={["3cm", "3cm"]} rows={[["가", "나"]]} />"#;
const MESSAGE: &str = r#"<KeyMessage key="held" design="band" frame={{ x: "2cm", y: "15cm", width: "20cm", height: "2cm" }}>신규 고객이 성장을 이끈다</KeyMessage>"#;

fn made(files: &Files, tree: &Node, component: &str, design: &str) -> Result<NewCall, QueryError> {
    let deck = SampleDeck {
        files,
        tree,
        fonts: None,
    };
    let sample = SampleSpec::default();
    let registry = Registry::shared();
    new_call(
        registry,
        &deck,
        component,
        design,
        &sample,
        &BTreeMap::new(),
    )
}

fn pins(call: &NewCall) -> Vec<(&str, u32)> {
    call.pins
        .iter()
        .map(|p| (p.key.as_str(), p.version))
        .collect()
}

/// `files` with a slide of `call`, a call of the slide pattern `component`, on the slide layout
/// that holds it, and the versions the call pins.
fn with_slide(files: &Files, component: &str, design: &str, call: &NewCall) -> Files {
    let built = build(files, ENTRY, None).expect("the deck builds");
    let layout = pattern_layout_in(&built, files, component, Some(design)).expect("a layout");
    assert_eq!(layout.placement, Placement::Placed, "{component} {design}");
    let layout = layout.layout.expect("a layout");
    let (code, tags) = print_element_with(&call.call, &|_| None);
    let registry = Registry::shared();
    let (library, runtime): (Vec<String>, Vec<String>) = tags
        .into_iter()
        .partition(|tag| registry.contract_of_tag(tag).is_some());
    let runtime: Vec<String> = runtime.into_iter().chain(["Slide".to_string()]).collect();
    let module = format!(
        "import {{ {} }} from \"@typeslides/components\";\nimport {{ {} }} from \"@typeslides/library\";\n\nexport const Added = () => (\n  <Slide key=\"added\" layout=\"{layout}\">\n    {code}\n  </Slide>\n);\n",
        runtime.join(", "),
        library.join(", "),
    );
    let mut files = files.clone();
    files.insert(ADDED.into(), module.into_bytes());
    if let Some((path, config)) = call.config(&files).expect("the config reads") {
        files.insert(path.into(), config.into_bytes());
    }
    let files = replaced(
        files,
        ENTRY,
        "import Plan ",
        "import { Added } from \"./slides/added\";\nimport Plan ",
    );
    replaced(files, ENTRY, "<Plan />", "<Plan />\n      <Added />")
}

/// The deck of `files` builds, and with no error.
fn builds(files: &Files, what: &str) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let errors: Vec<_> = built.diagnostics.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{what}: {errors:#?}");
}

#[test]
fn a_slide_of_every_pattern_builds_in_a_deck_that_pins_no_version() {
    let registry = Registry::shared();
    let files = deck(None);
    let root = tree(&files);
    let table = registry.contract("DataTable").expect("the table").version;
    let mut tables = 0;
    for pattern in registry.contracts().filter(|c| c.level == Level::Slide) {
        for design in registry.designs(pattern.id) {
            let what = format!("{} {}", pattern.id, design.id);
            let call = made(&files, &root, pattern.id, design.id).expect("a call");
            builds(&with_slide(&files, pattern.id, design.id, &call), &what);
            if pattern.id.starts_with("Table") {
                assert_eq!(pins(&call), [("DataTable", table)], "{what}");
                tables += 1;
            }
        }
    }
    assert!(tables > 0, "the library has patterns that draw a table");
}

#[test]
fn a_component_the_deck_builds_too_old_for_a_drawing_is_updated_first() {
    let told = |refused: QueryError| {
        assert!(needs_component_update(&refused), "{refused}");
        let text = refused.to_string();
        assert!(text.contains("update DataTable first"), "{text}");
    };
    let grid = |files: &Files| made(files, &tree(files), "TableComparison", "grid");
    // A call of the deck builds the table at version 1 and would move with a pin.
    let called = holding(deck(None), "DataTable", TABLE);
    told(grid(&called).expect_err("the deck draws tables by version 1"));
    let first = deck(Some(r#"{ "DataTable": 1 }"#));
    told(grid(&first).expect_err("the deck pins tables to version 1"));
    // At the version that takes what the drawing writes nothing is pinned anew.
    let second = holding(deck(Some(r#"{ "DataTable": 2 }"#)), "DataTable", TABLE);
    let call = grid(&second).expect("a call");
    assert_eq!(pins(&call), []);
    builds(
        &with_slide(&second, "TableComparison", "grid", &call),
        "pinned",
    );
}

#[test]
fn an_older_component_that_takes_what_a_drawing_writes_stays_as_the_deck_builds_it() {
    let files = holding(deck(None), "KeyMessage", MESSAGE);
    let registry = Registry::shared();
    assert!(
        registry
            .contract("KeyMessage")
            .expect("the message")
            .version
            > 1
    );
    let call = made(&files, &tree(&files), "MetricHighlight", "focus").expect("a call");
    assert!(
        pins(&call)
            .iter()
            .all(|(key, _)| !key.starts_with("KeyMessage")),
        "{:?}",
        pins(&call)
    );
    builds(
        &with_slide(&files, "MetricHighlight", "focus", &call),
        "held",
    );
}

#[test]
fn a_slide_filled_into_every_pattern_builds_in_a_deck_that_pins_no_version() {
    let files = deck(None);
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let root = tree(&files);
    let slide = path_of(&root, "Slide", "plan");
    let registry = Registry::shared();
    // The title is all the slide gives; every other role the pattern requires holds its sample.
    for pattern in registry.contracts().filter(|c| c.level == Level::Slide) {
        let title = pattern.roles.iter().find(|r| r.name == "title");
        let request = FillRequest {
            slide: slide.clone(),
            pattern: pattern.id.into(),
            design: None,
            units: vec![UnitChoice {
                element: format!("{slide}/Title[0]"),
                path: Vec::new(),
                to: match title {
                    Some(_) => UnitTo::Role {
                        role: "title".into(),
                    },
                    None => UnitTo::Drop,
                },
            }],
        };
        let sample = SampleSpec::default();
        let fill = pattern_fill(registry, &files, &built, &root, &request, &sample);
        let fill = fill.unwrap_or_else(|e| panic!("{}: {e}", pattern.id));
        let edits = lower(&SLIDES_LANG, &files, Some(&root), &fill.edits);
        let edits = edits.unwrap_or_else(|e| panic!("{}: {e}", pattern.id));
        builds(&applied(&files, &edits), pattern.id);
    }
}

const OWN: &str = r#"{
  "component": "KpiTile",
  "id": "sheet",
  "version": 1,
  "form": { "tree": "sheet.tsx" },
  "requiresContract": 1,
  "renders": ["delta"]
}
"#;

const OWN_TSX: &str = r#"import { DataTable } from "@typeslides/library";

export default function Sheet({ label, value, delta, frame, name, position, inset, width }) {
  return (
    <DataTable frame={frame} name={name} position={position} inset={inset} width={width}
               columns={["3cm", "3cm", "3cm"]} rows={[[label, value, delta ?? ""]]} descr={String(label)} />
  );
}
"#;

const TILE: &str = r#"<KpiTile key="kpi" design="basic" position="absolute" inset="13cm auto auto 2cm" width="9cm" label="매출" value="412억" delta="+18%" />"#;

#[test]
fn a_design_of_the_deck_brings_the_versions_its_module_draws_by() {
    let with = |mut files: Files, module: &str| {
        files.insert("components/KpiTile/designs/sheet.json".into(), OWN.into());
        files.insert("components/KpiTile/designs/sheet.tsx".into(), module.into());
        holding(files, "KpiTile", TILE)
    };
    let with_own = |files: Files| with(files, OWN_TSX);
    let registry = Registry::shared();
    let swapped = |files: &Files| {
        let components = DeckComponents::of_files(registry, files);
        let root = tree(files);
        let kpi = path_of(&root, "KpiTile", "kpi");
        let offers = design_offers(registry, &components, files, &root, &kpi).expect("the offers");
        let offer = offers.offers.into_iter().find(|o| o.design == "sheet");
        let swap = swap_design_edits(registry, Some(&components), files, &root, &kpi, "sheet");
        (offer.expect("the deck's design").needs_update, swap)
    };
    let pinned = |edits: &[AstEdit]| -> Vec<String> {
        let pins = edits.iter().filter_map(|e| match e {
            AstEdit::SetLibraryPins { pins } => Some(pins),
            _ => None,
        });
        pins.flatten().map(|p| p.key.clone()).collect()
    };
    let files = with_own(deck(None));
    let (needs, swap) = swapped(&files);
    let swap = swap.expect("the swap");
    assert!(!needs);
    assert_eq!(pinned(&swap.edits), ["DataTable"]);
    let root = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let edits = lower(&SLIDES_LANG, &files, Some(&root), &swap.edits).expect("the edits lower");
    builds(&applied(&files, &edits), "swapped");

    let held = holding(with_own(deck(None)), "DataTable", TABLE);
    let (needs, swap) = swapped(&held);
    assert!(needs);
    let refused = swap.expect_err("the deck draws tables by version 1");
    assert!(needs_component_update(&refused), "{refused}");

    // One that draws by the first version goes on drawing by it.
    let older = OWN_TSX.replace(" descr={String(label)}", "");
    assert_ne!(older, OWN_TSX);
    let files = with(deck(None), &older);
    let (needs, swap) = swapped(&files);
    let swap = swap.expect("the swap");
    assert!(!needs);
    assert_eq!(pinned(&swap.edits), [""; 0]);
    let root = tree(&files);
    let edits = lower(&SLIDES_LANG, &files, Some(&root), &swap.edits).expect("the edits lower");
    builds(&applied(&files, &edits), "drawn by the first version");
}
