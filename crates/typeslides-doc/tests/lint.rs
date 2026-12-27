//! The lint profiles and their rules (`docs/design/agent-authoring.md`, lint profiles), from
//! mistakes written into the quarterly deck: one test per rule and per way a module takes
//! its profile, each failing when its producer is gone.

use crate::common;

use std::path::Path;

use typecore_doc::Files;
use typecore_doc::profiles;
use typecore_registry::Profile;
use typeslides_doc::{CONFIG, Code, Diagnostic, ENTRY, Severity, build, deck_config, read_folder};
use typeslides_registry::PRESENTATION_COMPONENTS;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

const PLAN: &str = "slides/plan.tsx";
const TITLE: &str = "      <Title>다음 분기 계획</Title>\n";

/// The quarterly deck with `extra` written on the plan slide after its title, every
/// component reachable as `SG.<name>`, and `first` as the module's first line when given.
fn with_plan_first(first: Option<&str>, extra: &str) -> Files {
    let mut files = quarterly();
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    assert!(plan.contains(TITLE));
    let head = first.map(|l| format!("{l}\n")).unwrap_or_default();
    let plan = format!(
        "{head}import * as SG from \"@typeslides/components\";\n{}",
        plan.replace(TITLE, &format!("{TITLE}{extra}\n"))
    );
    files.insert(PLAN.into(), plan.into_bytes());
    files
}

fn with_plan(extra: &str) -> Files {
    with_plan_first(None, extra)
}

/// What building `files` reports: the diagnostics of a refused build, or the warnings and
/// information of one that builds.
fn diagnostics(files: &Files) -> Vec<Diagnostic> {
    match build(files, ENTRY, None) {
        Ok(built) => built.into_diagnostics(),
        Err(e) => {
            let found = e.diagnostics();
            assert!(!found.is_empty(), "{e}");
            found
        }
    }
}

fn of_code(files: &Files, code: Code) -> Vec<Diagnostic> {
    diagnostics(files)
        .into_iter()
        .filter(|d| d.code == code)
        .collect()
}

/// The line of `PLAN` holding `text`, from 1.
fn plan_line(files: &Files, text: &str) -> u32 {
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let index = plan.lines().position(|l| l.contains(text)).unwrap();
    u32::try_from(index + 1).unwrap()
}

const BARE_FRAME: &str = r#"<SG.Shape key="u" geometry="rect" frame={{ x: 914400, y: "1cm", width: "2cm", height: "1cm" }} />"#;

#[test]
fn a_bare_number_in_a_length_is_unit_missing_in_an_authored_module() {
    let files = with_plan(BARE_FRAME);
    let found = of_code(&files, Code::UnitMissing);
    assert_eq!(found.len(), 1, "{found:#?}");
    let d = &found[0];
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.actual.as_deref(), Some("914400"));
    assert_eq!(d.expected, ["2.54cm"]);
    let source = d.source.as_ref().unwrap();
    assert_eq!(source.file, PLAN);
    assert_eq!(source.line, plan_line(&files, "key=\"u\""));
    assert!(
        build(&files, ENTRY, None).is_err(),
        "an error keeps the deck from building"
    );
}

#[test]
fn a_module_marked_imported_takes_bare_numbers() {
    let files = with_plan_first(Some("// typecore: imported"), BARE_FRAME);
    assert!(of_code(&files, Code::UnitMissing).is_empty());
    build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_path_rule_of_the_deck_config_makes_a_module_imported_and_outranks_the_marker() {
    let mut files = with_plan(BARE_FRAME);
    files.insert(
        CONFIG.into(),
        br#"{ "profiles": { "imported": ["slides/p*.tsx"] } }"#.to_vec(),
    );
    assert!(of_code(&files, Code::UnitMissing).is_empty());

    let mut files = with_plan_first(Some("// typecore: imported"), BARE_FRAME);
    files.insert(
        CONFIG.into(),
        br#"{ "profiles": { "authored": ["slides/**"] } }"#.to_vec(),
    );
    assert_eq!(of_code(&files, Code::UnitMissing).len(), 1);
}

#[test]
fn a_deck_config_that_does_not_read_is_value_invalid_at_the_file() {
    let mut files = quarterly();
    files.insert(CONFIG.into(), br#"{ "profile": {} }"#.to_vec());
    let found = of_code(&files, Code::ValueInvalid);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].source.as_ref().unwrap().file, CONFIG);
}

#[test]
fn a_bare_number_in_a_layout_length_is_unit_missing() {
    let files = with_plan(
        r#"<SG.Shape key="u" geometry="rect" position="absolute" inset="1cm" width={914400} height="1cm" />"#,
    );
    let found = of_code(&files, Code::UnitMissing);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].prop.as_deref(), Some("width"));
    assert_eq!(found[0].expected, ["2.54cm"]);
}

#[test]
fn a_library_call_is_read_as_written() {
    // A declared prop with a unit, and residue written as the expansion's schema props.
    let files = with_plan(
        r#"<SG.TextBox key="u" frame={{ x: "1cm", y: "1cm", width: 914400, height: "1cm" }} spPr={{ ln: { w: 12700 } }}>x</SG.TextBox>"#,
    );
    let found = of_code(&files, Code::UnitMissing);
    let props: Vec<&str> = found.iter().filter_map(|d| d.prop.as_deref()).collect();
    assert_eq!(props, ["frame.width", "w"], "{found:#?}");
    // What the expansion writes in the file's units is no author's mistake.
    let files = with_plan(
        r#"<SG.TextBox key="u" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }}>x</SG.TextBox>"#,
    );
    assert!(of_code(&files, Code::UnitMissing).is_empty());
}

#[test]
fn a_custom_geometry_path_is_in_its_own_units() {
    let files = with_plan(
        r#"<SG.Shape key="u" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }} geometry={{ paths: [{ width: 100, height: 50, d: "M 0 50 L 100 0 Z" }] }} />"#,
    );
    assert!(of_code(&files, Code::UnitMissing).is_empty());
}

#[test]
fn reading_a_deck_folder_keeps_its_config_and_no_other_hidden_entry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/feature-deck/deck");
    let files = read_folder(&root).unwrap();
    assert!(files.contains_key(CONFIG));
    assert!(
        files
            .keys()
            .filter(|k| k.split('/').any(|s| s.starts_with('.')))
            .all(|k| k == CONFIG),
        "{:?}",
        files
            .keys()
            .filter(|k| k.starts_with('.'))
            .collect::<Vec<_>>()
    );
}

/// The quarterly deck with `module` added as `slides/extra.tsx`, its default export put on
/// the plan slide.
fn with_module(module: &str) -> Files {
    let mut files = with_plan("      <Extra />");
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let plan = format!("import Extra from \"./extra\";\n{plan}");
    files.insert(PLAN.into(), plan.into_bytes());
    files.insert("slides/extra.tsx".into(), module.as_bytes().to_vec());
    files
}

const COMPUTED: &str = r#"import { Shape } from "@typeslides/components";
let width = 2;
const items = ["a", "b"];
export default function Extra() {
  return (
    <>
      {items.map((item) => <Shape name={item} geometry="rect" frame={{ x: "1cm", y: "1cm", width: `${width * 1}cm`, height: "1cm" }} />)}
    </>
  );
}
"#;

#[test]
fn the_syntax_rules_warn_and_ride_on_the_build() {
    let files = with_module(COMPUTED);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<(Code, u32)> = built
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str().starts_with("lint-"))
        .map(|d| {
            assert_eq!(d.severity, Severity::Warning, "{d:#?}");
            let s = d.source.as_ref().unwrap();
            assert_eq!(s.file, "slides/extra.tsx");
            (d.code, s.line)
        })
        .collect();
    assert_eq!(
        lines,
        [
            (Code::LintStatementSubset, 2),
            (Code::LintMapKey, 7),
            (Code::LintExpressionSubset, 7),
        ]
    );
    // The same module marked imported is checked by the registry only.
    let files = with_module(&format!("// typecore: imported\n{COMPUTED}"));
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        built
            .diagnostics
            .iter()
            .all(|d| !d.code.as_str().starts_with("lint-"))
    );
}

#[test]
fn an_import_outside_the_components_and_the_deck_refuses_the_build() {
    let files = with_module(
        "import { Shape } from \"@typeslides/components/primitives/shape\";\nexport default function Extra() { return <Shape />; }\n",
    );
    let found = of_code(&files, Code::LintImportScope);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert_eq!(
        found[0].actual.as_deref(),
        Some("@typeslides/components/primitives/shape")
    );
    assert!(build(&files, ENTRY, None).is_err());
}

#[test]
fn a_schema_prop_a_convenience_writes_is_convenience_first() {
    let shape = r#"<SG.Shape key="u" geometry="rect" spPr={{ xfrm: { off: { x: "1cm", y: "1cm" }, ext: { cx: "2cm", cy: "1cm" } } }} />"#;
    let files = with_plan(shape);
    let found = of_code(&files, Code::LintConvenienceFirst);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(found[0].prop.as_deref(), Some("spPr.xfrm"));
    assert_eq!(found[0].expected, ["frame"]);
    let files = with_plan_first(Some("// typecore: imported"), shape);
    assert!(of_code(&files, Code::LintConvenienceFirst).is_empty());
}

#[test]
fn a_tree_a_library_component_expands_to_is_library_first_with_its_call_as_the_fix() {
    use typecore_registry::{Child, Node};
    use typeslides_registry::Registry;
    let call = Node::new("Title").child(Child::Text("다음 분기 계획".into()));
    let expanded = Registry::new(&PRESENTATION_COMPONENTS)
        .expand(&call)
        .unwrap();
    let basic = typeslides_author::print_element(&expanded);
    let module = format!(
        "import {{ Shape, P, R }} from \"@typeslides/components\";\nexport default function Extra() {{\n  return (\n{basic}\n  );\n}}\n"
    );
    let files = with_module(&module);
    let found = of_code(&files, Code::LintLibraryFirst);
    assert_eq!(found.len(), 1, "{found:#?}");
    let d = &found[0];
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.expected, ["Title"]);
    let source = d.source.as_ref().unwrap();
    assert_eq!(source.file, "slides/extra.tsx");
    let fix = d.fixes.first().expect("a residue-free call offers its fix");
    let text = &fix.edits[0].text;
    assert!(
        text.starts_with("<Title>") && text.contains("다음 분기 계획"),
        "{text}"
    );
    assert_eq!(
        (fix.edits[0].line, fix.edits[0].column),
        (source.line, source.column)
    );

    // A residue as large as the basic form offers no fix.
    let mut files = with_module(&module);
    files.insert(
        CONFIG.into(),
        br#"{ "lint": { "libraryFirstResidue": 0 } }"#.to_vec(),
    );
    common::pin(&mut files);
    let found = of_code(&files, Code::LintLibraryFirst);
    assert_eq!(found.len(), 1);
    assert!(found[0].fixes.is_empty());
}

#[test]
fn a_hex_color_of_the_theme_is_hex_theme_with_its_slot() {
    // The quarterly deck's accent2 is ED7D31.
    let shape = r##"<SG.Shape key="u" geometry="rect" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }} fill="#ed7d31" line={{ color: "#123456" }} />"##;
    let files = with_plan(shape);
    let found = of_code(&files, Code::HexTheme);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(found[0].prop.as_deref(), Some("fill"));
    assert_eq!(found[0].actual.as_deref(), Some("#ED7D31"));
    assert_eq!(found[0].expected, [r#"{ scheme: "accent2" }"#]);
    let files = with_plan_first(Some("// typecore: imported"), shape);
    assert!(of_code(&files, Code::HexTheme).is_empty());
}

/// The feature deck holds content migrated in the primitive form and checked as imported,
/// and hand-written section modules its config keeps authored: a config that marks the
/// whole deck imported turns the authored rules off where they must hold.
#[test]
fn the_feature_deck_checks_its_hand_written_modules_as_authored() {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/feature-deck/deck"))
            .unwrap();
    let config = deck_config(&files).unwrap();
    let profiles = profiles(&files, &config.profiles);
    for module in [
        "sections/text.tsx",
        "sections/charts.tsx",
        "section.ts",
        "theme.ts",
    ] {
        assert_eq!(profiles.of(module), Profile::Authored, "{module}");
    }
    assert_eq!(profiles.of("masters/feature.tsx"), Profile::Imported);
    let built = build(&files, ENTRY, None).unwrap();
    let errors: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}
