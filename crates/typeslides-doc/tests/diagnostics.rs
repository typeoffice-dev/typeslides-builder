//! Each diagnostic code the transform, the JSX runtime and the registry produce, from a
//! mistake written into the quarterly deck (`docs/design/agent-authoring.md`, the code
//! list): one test per code, each failing when its producer is gone.

use crate::common;

use std::path::Path;

use typecore_doc::DocError;
use typecore_doc::Files;
use typeslides_doc::{Applicability, Code, Diagnostic, ENTRY, Severity, build, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

const PLAN: &str = "slides/plan.tsx";
const TITLE: &str = "      <Title>다음 분기 계획</Title>\n";

/// The quarterly deck with `extra` written on the plan slide after its title, every
/// component reachable as `SG.<name>`, and the preserved entry as `Kept.<name>` when `extra`
/// uses it (an import `lint-import-scope` refuses in an authored module).
fn with_plan(extra: &str) -> Files {
    let mut files = quarterly();
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    assert!(plan.contains(TITLE));
    let kept = if extra.contains("Kept.") {
        "import * as Kept from \"@typeslides/components/preserved\";\n"
    } else {
        ""
    };
    let plan = format!(
        "import * as SG from \"@typeslides/components\";\n{kept}{}",
        plan.replace(TITLE, &format!("{TITLE}{extra}\n"))
    );
    files.insert(PLAN.into(), plan.into_bytes());
    files
}

/// The quarterly deck with one replacement in one file.
fn replaced(file: &str, from: &str, to: &str) -> Files {
    let mut files = quarterly();
    let text = String::from_utf8(files[file].clone()).unwrap();
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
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

/// The one diagnostic of `code`, which must exist.
fn one(files: &Files, code: Code) -> Diagnostic {
    let found = diagnostics(files);
    found
        .iter()
        .find(|d| d.code == code)
        .cloned()
        .unwrap_or_else(|| panic!("no {code} among {found:#?}"))
}

/// The line of `PLAN` holding `text`, from 1, after the import lines `with_plan` adds.
fn plan_line(files: &Files, text: &str) -> u32 {
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let index = plan.lines().position(|l| l.contains(text)).unwrap();
    u32::try_from(index + 1).unwrap()
}

fn at_plan(d: &Diagnostic, files: &Files, text: &str) {
    let source = d
        .source
        .as_ref()
        .unwrap_or_else(|| panic!("no source: {d:#?}"));
    assert_eq!(source.file, PLAN, "{d:#?}");
    assert_eq!(source.line, plan_line(files, text), "{d:#?}");
}

const FRAME: &str = r#"frame={{ x: "1cm", y: "1cm", width: "4cm", height: "2cm" }}"#;

#[test]
fn the_quarterly_deck_reports_only_that_it_was_measured_by_estimate() {
    let built = build(&quarterly(), ENTRY, None).unwrap();
    let codes: Vec<Code> = built.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(
        codes,
        vec![Code::LayoutEstimated],
        "{:#?}",
        built.diagnostics
    );
    assert_eq!(built.diagnostics[0].severity, Severity::Info);
}

#[test]
fn layout_estimated_is_not_reported_with_the_app_font_set() {
    let built = build(&quarterly(), ENTRY, Some(&common::app_fonts())).unwrap();
    assert_eq!(built.diagnostics, Vec::new());
}

#[test]
fn syntax() {
    let files = replaced(
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Titl>",
    );
    let d = one(&files, Code::Syntax);
    let source = d.source.as_ref().unwrap();
    assert_eq!(source.file, PLAN);
    assert!(matches!(
        build(&files, ENTRY, None),
        Err(DocError::Author(_))
    ));
}

#[test]
fn module_unresolved() {
    let files = replaced("deck.tsx", "./slides/plan", "./slides/nowhere");
    let d = one(&files, Code::ModuleUnresolved);
    assert!(d.message.contains("nowhere"), "{d:#?}");
}

#[test]
fn component_unknown() {
    let files = with_plan("      <div />");
    let d = one(&files, Code::ComponentUnknown);
    assert!(d.message.contains("<div>"), "{d:#?}");
    at_plan(&d, &files, "<div />");
}

/// A capitalised name bound nowhere is an unknown component where it was written, with
/// its element path and the components nearest it, and the rest of the deck evaluates.
#[test]
fn component_unknown_for_a_name_bound_nowhere() {
    let files = with_plan("      <TextBx key=\"typo\">x</TextBx>\n      <Bogus />");
    let found = diagnostics(&files);
    let unknown: Vec<&Diagnostic> = found
        .iter()
        .filter(|d| d.code == Code::ComponentUnknown)
        .collect();
    assert_eq!(unknown.len(), 2, "{found:#?}");
    let typo = unknown[0];
    assert!(typo.message.contains("<TextBx>"), "{typo:#?}");
    at_plan(typo, &files, "<TextBx");
    assert_eq!(typo.expected, vec!["TextBox".to_string()], "{typo:#?}");
    let element = typo.element.as_ref().expect("the element");
    assert_eq!(element.component, "TextBx");
    assert_eq!(element.key.as_deref(), Some("typo"));
    let path = element.path.to_string();
    assert!(
        path.contains("/Slide[") && path.ends_with("/TextBx[\"typo\"]"),
        "{path}"
    );
    let bogus = unknown[1];
    at_plan(bogus, &files, "<Bogus");
    let path = bogus
        .element
        .as_ref()
        .expect("the element")
        .path
        .to_string();
    assert!(path.ends_with("/Bogus[1]"), "{path}");
}

#[test]
fn prop_unknown_names_the_prop_and_the_nearest_ones() {
    let files = with_plan(
        r#"      <SG.TextBox key="x" fram={{ x: "1cm", y: "1cm", width: "4cm", height: "2cm" }}>x</SG.TextBox>"#,
    );
    let d = one(&files, Code::PropUnknown);
    assert_eq!(d.prop.as_deref(), Some("fram"));
    assert!(d.expected.contains(&"frame".to_string()), "{d:#?}");
    at_plan(&d, &files, "fram=");
    let source = d.source.as_ref().unwrap();
    assert!(
        (source.end_line, source.end_column) > (source.line, source.column),
        "the record carries the element's end: {source:?}"
    );
    let element = d.element.as_ref().expect("the element");
    assert_eq!(
        element.path.to_string(),
        r#"Presentation[0]/Section[2]/Slide["plan"]/TextBox["x"]"#,
        "{d:#?}"
    );
}

#[test]
fn prop_conflict() {
    let files = with_plan(&format!(
        r#"      <SG.TextBox key="x" {FRAME} shape={{{{ spPr: {{ xfrm: {{ off: {{ x: 0, y: 0 }}, ext: {{ cx: 1, cy: 1 }} }} }} }}}}>x</SG.TextBox>"#
    ));
    let d = one(&files, Code::PropConflict);
    assert_eq!(d.prop.as_deref(), Some("frame"));
}

#[test]
fn value_invalid() {
    let files = with_plan(r#"      <SG.TextBox key="x" frame="here">x</SG.TextBox>"#);
    let d = one(&files, Code::ValueInvalid);
    assert_eq!(d.prop.as_deref(), Some("frame"));
}

#[test]
fn child_not_allowed_in_a_structure_component() {
    let files = with_plan(r#"      <SG.Section name="안쪽" />"#);
    let d = one(&files, Code::ChildNotAllowed);
    assert!(
        d.message.contains("a Slide does not take Section"),
        "{d:#?}"
    );
    at_plan(&d, &files, "<SG.Section");
}

#[test]
fn child_not_allowed_offers_to_wrap_it_where_the_slide_takes_a_wrapper() {
    let files = with_plan("      <SG.P>떠 있는 문단</SG.P>");
    let d = one(&files, Code::ChildNotAllowed);
    assert!(!d.expected.is_empty(), "{d:#?}");
    assert_eq!(d.fixes.len(), d.expected.len(), "{d:#?}");
    let fix = &d.fixes[0];
    assert_eq!(fix.applicability, Applicability::MaybeIncorrect);
    let line = plan_line(&files, "<SG.P>");
    assert_eq!(fix.edits[0].line, line);
    assert_eq!(fix.edits[0].text, format!("<{}>", d.expected[0]));
    assert_eq!(fix.edits[1].text, format!("</{}>", d.expected[0]));
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let written = plan.lines().nth(line as usize - 1).unwrap();
    assert_eq!(
        fix.edits[1].end_column as usize,
        written.encode_utf16().count() + 1,
        "the closing tag goes after the element: {written:?}"
    );
}

#[test]
fn child_count() {
    let files = with_plan("      <SG.Notes />\n      <SG.Notes />");
    let d = one(&files, Code::ChildCount);
    assert!(d.message.contains("takes one Notes"), "{d:#?}");
}

#[test]
fn child_count_below_a_slots_least() {
    // A deck with no master: the export refuses it, so the check reports it.
    let files = replaced("deck.tsx", "    <CorporateMaster />\n", "");
    let d = one(&files, Code::ChildCount);
    assert!(
        d.message
            .contains("a Presentation takes at least 1 Master, given 0"),
        "{d:#?}"
    );
}

#[test]
fn text_not_allowed() {
    let files = with_plan("      떠 있는 글");
    let d = one(&files, Code::TextNotAllowed);
    assert!(d.message.contains("a Slide holds no text"), "{d:#?}");
}

#[test]
fn unit_invalid() {
    let files = with_plan(&format!(
        r#"      <SG.TextBox key="x" {FRAME}><SG.R size="12px">x</SG.R></SG.TextBox>"#
    ));
    let d = one(&files, Code::UnitInvalid);
    assert_eq!(d.actual.as_deref(), Some("12px"), "{d:#?}");
}

#[test]
fn enum_invalid_names_the_nearest_presets() {
    let files = with_plan(&format!(
        r#"      <SG.TextBox key="x" {FRAME} geometry={{{{ preset: "roundedRect", adjust: {{ adj: 1 }} }}}}>x</SG.TextBox>"#
    ));
    let d = one(&files, Code::EnumInvalid);
    assert!(d.expected.contains(&"roundRect".to_string()), "{d:#?}");
}

#[test]
fn enum_invalid_for_a_preset_named_without_adjust_values() {
    for geometry in [r#""roundedRect""#, r#"{ preset: "roundedRect" }"#] {
        let files = with_plan(&format!(
            r#"      <SG.Shape key="x" {FRAME} geometry={{{geometry}}} />"#
        ));
        let d = one(&files, Code::EnumInvalid);
        assert_eq!(d.actual.as_deref(), Some("roundedRect"), "{d:#?}");
        assert!(d.expected.contains(&"roundRect".to_string()), "{d:#?}");
        // The shape's other conveniences are not reported as props it has not.
        let unknown = all_of(&files, Code::PropUnknown);
        assert!(unknown.is_empty(), "{unknown:#?}");
    }
}

#[test]
fn enum_invalid_for_a_value_the_enumeration_of_its_attribute_lacks() {
    for (props, prop, actual, takes) in [
        (
            r#"scene3d={{ camera: { prst: "orthographicFront" }, lightRig: { rig: "threePt", dir: "0deg" } }}"#,
            "dir",
            "0deg",
            "t",
        ),
        (
            r#"shape3d={{ prstMaterial: "metall" }}"#,
            "prstMaterial",
            "metall",
            "metal",
        ),
        (
            r#"spPr={{ ln: { w: "1pt", cap: "round" } }}"#,
            "cap",
            "round",
            "rnd",
        ),
    ] {
        let files = with_plan(&format!(
            r#"      <SG.Shape key="x" {FRAME} geometry="rect" {props} />"#
        ));
        let d = one(&files, Code::EnumInvalid);
        assert_eq!(d.prop.as_deref(), Some(prop), "{d:#?}");
        assert_eq!(d.actual.as_deref(), Some(actual), "{d:#?}");
        assert!(d.expected.contains(&takes.to_string()), "{d:#?}");
    }
}

#[test]
fn colour_invalid() {
    let files = with_plan(&format!(
        r##"      <SG.TextBox key="x" {FRAME} fill="#12345">x</SG.TextBox>"##
    ));
    let d = one(&files, Code::ColourInvalid);
    assert_eq!(d.actual.as_deref(), Some("#12345"));
}

#[test]
fn required_missing() {
    let files = replaced(
        PLAN,
        r#"<Slide layout="title-content" key="plan">"#,
        r#"<Slide key="plan">"#,
    );
    let d = one(&files, Code::RequiredMissing);
    assert!(d.message.contains("names no layout"), "{d:#?}");
}

/// PowerPoint 16.114 asks to repair a deck holding an embedded object that shows no picture. An
/// object of the VML form shows the shape its `spid` names.
#[test]
fn an_embedded_object_needs_the_picture_it_is_shown_by() {
    let with_object = |more: &str| {
        let mut files = with_plan(&format!(
            r#"      <SG.OleObject key="sheet" {FRAME} src="embeddings/sheet.xlsx" progId="Excel.Sheet.12" {more} />"#
        ));
        files.insert("embeddings/sheet.xlsx".into(), b"PK sheet".to_vec());
        files
    };
    let files = with_object("");
    let d = one(&files, Code::RequiredMissing);
    assert!(d.message.contains("needs its preview"), "{d:#?}");
    at_plan(&d, &files, "<SG.OleObject");
    for shown in [r#"preview="img/logo.png""#, r#"spid="_x0000_s1026""#] {
        let found = all_of(&with_object(shown), Code::RequiredMissing);
        assert!(found.is_empty(), "{shown}: {found:#?}");
    }
}

#[test]
fn adjust_partial() {
    let files = with_plan(&format!(
        r#"      <SG.TextBox key="x" {FRAME} geometry="rect" shape={{{{ spPr: {{ prstGeom: {{ prst: "wedgeRectCallout", avLst: {{ gd: [{{ name: "adj1", fmla: "val 0" }}] }} }} }} }}}}>x</SG.TextBox>"#
    ));
    one(&files, Code::AdjustPartial);
}

#[test]
fn adjust_unknown() {
    let files = with_plan(&format!(
        r#"      <SG.TextBox key="x" {FRAME} geometry={{{{ preset: "roundRect", adjust: {{ nope: 1 }} }}}}>x</SG.TextBox>"#
    ));
    let d = one(&files, Code::AdjustUnknown);
    assert_eq!(d.expected, vec!["adj".to_string()]);
}

#[test]
fn layout_unknown_names_the_nearest_layout() {
    let files = replaced(
        PLAN,
        r#"layout="title-content""#,
        r#"layout="title-contnet""#,
    );
    let d = one(&files, Code::LayoutUnknown);
    assert_eq!(d.expected, vec!["title-content".to_string()]);
    assert_eq!(d.source.as_ref().map(|s| s.file.as_str()), Some(PLAN));
}

#[test]
fn placeholder_unpaired_is_a_warning_at_the_placeholder() {
    let files = with_plan(r#"      <SG.Placeholder type="pic" idx={9}>사진</SG.Placeholder>"#);
    let built = build(&files, ENTRY, None).expect("a warning does not refuse the build");
    let d = built
        .diagnostics
        .iter()
        .find(|d| d.code == Code::PlaceholderUnpaired)
        .unwrap_or_else(|| panic!("{:#?}", built.diagnostics));
    assert_eq!(d.severity, Severity::Warning);
    at_plan(d, &files, "<SG.Placeholder");
    assert!(!d.expected.is_empty(), "{d:#?}");
}

#[test]
fn morph_unpaired_is_a_warning_at_the_shape_naming_it_and_its_slide() {
    let files = with_plan(&format!(
        r#"      <SG.Shape key="box" {FRAME} geometry="rect" morph="revenue" />"#
    ));
    let built = build(&files, ENTRY, None).expect("a warning does not refuse the build");
    let d = built
        .diagnostics
        .iter()
        .find(|d| d.code == Code::MorphUnpaired)
        .unwrap_or_else(|| panic!("{:#?}", built.diagnostics));
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.prop.as_deref(), Some("morph"));
    assert_eq!(d.actual.as_deref(), Some("revenue"));
    assert!(d.message.contains("slide plan"), "{d:#?}");
    at_plan(d, &files, "<SG.Shape");
}

#[test]
fn an_authored_morph_transition_pairs_the_morph_names_it_joins() {
    let mut files = with_plan(&format!(
        r#"      <SG.Shape key="revenue" {FRAME} geometry="rect" morph="revenue" />"#
    ));
    let motion = "slides/motion.tsx";
    let old = r#"<Slide layout="title-content" key="motion">"#;
    let text = String::from_utf8(files[motion].clone()).unwrap();
    assert!(text.contains(old));
    let text = text.replacen(
        old,
        &format!(
            r#"<Slide layout="title-content" key="motion" transition={{{{ spd: "slow", morph: {{ option: "byObject" }} }}}}>
      <Shape key="revenue" {FRAME} geometry="rect" morph="revenue" />"#
        ),
        1,
    );
    files.insert(motion.into(), text.into_bytes());
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e:?}"));
    let unpaired: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::MorphUnpaired)
        .collect();
    assert!(unpaired.is_empty(), "{unpaired:#?}");
}

#[test]
fn key_duplicate() {
    let files = replaced(PLAN, r#"key="plan""#, r#"key="cover""#);
    let d = one(&files, Code::KeyDuplicate);
    assert_eq!(d.actual.as_deref(), Some("cover"));
}

/// The diagnostics of `code` building `files` reports.
fn all_of(files: &Files, code: Code) -> Vec<Diagnostic> {
    diagnostics(files)
        .into_iter()
        .filter(|d| d.code == code)
        .collect()
}

#[test]
fn key_duplicate_between_two_elements_of_one_slide() {
    let files = with_plan(&format!(
        "      <SG.TextBox key=\"note\" {FRAME}>One</SG.TextBox>\n      \
         <SG.TextBox key=\"note\" {FRAME}>Two</SG.TextBox>"
    ));
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].actual.as_deref(), Some("note"));
    at_plan(&found[0], &files, "Two");
}

#[test]
fn key_duplicate_between_two_elements_one_map_callback_writes() {
    let files = with_plan(&format!(
        "      {{[\"One\", \"Two\"].map((t) => <SG.TextBox key=\"note\" {FRAME}>{{t}}</SG.TextBox>)}}"
    ));
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
}

#[test]
fn key_duplicate_between_two_calls_of_one_function_component() {
    let files = with_plan(&format!(
        "      {{(() => {{ const Note = () => <SG.TextBox key=\"note\" {FRAME}>One</SG.TextBox>; \
         return [<Note />, <Note />]; }})()}}"
    ));
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
}

#[test]
fn key_duplicate_in_a_box_is_reported_once() {
    let files = with_plan(
        "      <SG.Box><SG.TextBox key=\"note\" height=\"2cm\">One</SG.TextBox>\
         <SG.TextBox key=\"note\" height=\"2cm\">Two</SG.TextBox></SG.Box>",
    );
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
}

const MASTER: &str = "masters/corporate.tsx";

/// The quarterly deck with `layouts` written in its master after the title-content layout.
fn with_layouts(layouts: &str) -> Files {
    replaced(
        MASTER,
        "      </Layout>\n",
        &format!("      </Layout>\n{layouts}"),
    )
}

/// The line of `MASTER` holding `text`, from 1.
fn master_line(files: &Files, text: &str) -> u32 {
    let master = String::from_utf8(files[MASTER].clone()).unwrap();
    let index = master.lines().position(|l| l.contains(text)).unwrap();
    u32::try_from(index + 1).unwrap()
}

#[test]
fn key_duplicate_between_two_layouts_of_one_master() {
    let files = with_layouts(
        "      <Layout key=\"alt\" id=\"alt-a\" name=\"A\" type=\"blank\" />\n      \
         <Layout key=\"alt\" id=\"alt-b\" name=\"B\" type=\"blank\" />\n",
    );
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].actual.as_deref(), Some("alt"));
    // The later layout is the one reported.
    let source = found[0].source.as_ref().expect("a source");
    assert_eq!(source.file, MASTER, "{:#?}", found[0]);
    assert_eq!(source.line, master_line(&files, "alt-b"), "{:#?}", found[0]);
}

#[test]
fn layouts_with_other_keys_or_none_are_no_duplicate() {
    let files = with_layouts(
        "      <Layout key=\"alt\" id=\"alt-a\" name=\"A\" type=\"blank\" />\n      \
         <Layout key=\"other\" id=\"alt-b\" name=\"B\" type=\"blank\" />\n      \
         <Layout id=\"alt-c\" name=\"C\" type=\"blank\" />\n      \
         <Layout id=\"alt-d\" name=\"D\" type=\"blank\" />\n",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e:?}"));
    let found: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::KeyDuplicate)
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

const SECOND_MASTER: &str = "masters/second.tsx";

/// `files` with a second master, `masters/second.tsx`, written after the corporate master.
/// Its `Master` element carries `attrs` before its `id`; its layout states `layout_attrs`.
fn with_second_master(mut files: Files, attrs: &str, layout_attrs: &str) -> Files {
    let deck = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let deck = deck
        .replacen(
            "import Cover",
            "import { SecondMaster } from \"./masters/second\";\nimport Cover",
            1,
        )
        .replacen(
            "    <CorporateMaster />\n",
            "    <CorporateMaster />\n    <SecondMaster />\n",
            1,
        );
    files.insert("deck.tsx".into(), deck.into_bytes());
    files.insert(
        SECOND_MASTER.into(),
        format!(
            r#"import {{ Layout, Master, Theme }} from "@typeslides/components";
import {{ corporateTheme }} from "../theme";

export function SecondMaster() {{
  return (
    <Master {attrs} id="second">
      <Theme {{...corporateTheme}} />
      <Layout {layout_attrs} id="second-alt" name="A" type="blank" />
    </Master>
  );
}}
"#
        )
        .into_bytes(),
    );
    files
}

/// The corporate master of `files` stating `key` as its JSX key.
fn corporate_key(mut files: Files, key: &str) -> Files {
    let master = String::from_utf8(files[MASTER].clone()).unwrap();
    assert!(master.contains("<Master id=\"corporate\""));
    files.insert(
        MASTER.into(),
        master
            .replacen(
                "<Master id=\"corporate\"",
                &format!("<Master key=\"{key}\" id=\"corporate\""),
                1,
            )
            .into_bytes(),
    );
    files
}

/// The line of the second master's module holding `text`, from 1.
fn second_master_line(files: &Files, text: &str) -> u32 {
    let master = String::from_utf8(files[SECOND_MASTER].clone()).unwrap();
    let index = master.lines().position(|l| l.contains(text)).unwrap();
    u32::try_from(index + 1).unwrap()
}

#[test]
fn layouts_of_two_masters_with_one_key_are_no_duplicate() {
    // The key names a layout among its master's: the two stand at different element paths.
    let files = with_second_master(
        with_layouts(
            "      <Layout key=\"alt\" id=\"corporate-alt\" name=\"A\" type=\"blank\" />\n",
        ),
        "",
        "key=\"alt\"",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e:?}"));
    let found: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::KeyDuplicate)
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn key_duplicate_between_two_masters() {
    let files = with_second_master(corporate_key(quarterly(), "main"), "key=\"main\"", "");
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].actual.as_deref(), Some("main"));
    // The later master is the one reported.
    let source = found[0].source.as_ref().expect("a source");
    assert_eq!(source.file, SECOND_MASTER, "{:#?}", found[0]);
    assert_eq!(
        source.line,
        second_master_line(&files, "id=\"second\""),
        "{:#?}",
        found[0]
    );
}

#[test]
fn every_master_after_the_first_on_a_key_is_reported() {
    let mut files = with_second_master(corporate_key(quarterly(), "main"), "key=\"main\"", "");
    // A third master on the same key, written as the second is.
    let second = String::from_utf8(files[SECOND_MASTER].clone()).unwrap();
    files.insert(
        "masters/third.tsx".into(),
        second
            .replace("SecondMaster", "ThirdMaster")
            .replace("id=\"second\"", "id=\"third\"")
            .replace("id=\"second-alt\"", "id=\"third-alt\"")
            .into_bytes(),
    );
    let deck = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    files.insert(
        "deck.tsx".into(),
        deck.replacen(
            "import Cover",
            "import { ThirdMaster } from \"./masters/third\";\nimport Cover",
            1,
        )
        .replacen(
            "    <SecondMaster />\n",
            "    <SecondMaster />\n    <ThirdMaster />\n",
            1,
        )
        .into_bytes(),
    );
    let found = all_of(&files, Code::KeyDuplicate);
    assert_eq!(found.len(), 2, "{found:#?}");
}

#[test]
fn masters_with_other_keys_or_none_are_no_duplicate() {
    for (first, second) in [
        (Some("one"), Some("two")),
        (Some("one"), None),
        (None, Some("two")),
        (None, None),
    ] {
        let files = match first {
            Some(key) => corporate_key(quarterly(), key),
            None => quarterly(),
        };
        let attrs = second.map_or_else(String::new, |key| format!("key=\"{key}\""));
        let files = with_second_master(files, &attrs, "");
        let built =
            build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{first:?} {second:?}: {e:?}"));
        let found: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::KeyDuplicate)
            .collect();
        assert!(found.is_empty(), "{first:?} {second:?}: {found:#?}");
    }
}

#[test]
fn a_child_a_box_does_not_lay_out_is_reported_once() {
    let files = with_plan("      <SG.Box><SG.OleObject key=\"ole\" /></SG.Box>");
    let found = all_of(&files, Code::ChildNotAllowed);
    assert_eq!(found.len(), 1, "{found:#?}");
}

#[test]
fn one_element_in_both_branches_of_an_alternate_content_is_no_duplicate() {
    let files = with_plan(&format!(
        "      <Kept.AlternateContent><Kept.Choice requires=\"p14\">\
         <SG.Shape key=\"kept\" {FRAME} geometry=\"rect\" /></Kept.Choice>\
         <Kept.Fallback><SG.Shape key=\"kept\" {FRAME} geometry=\"rect\" /></Kept.Fallback>\
         </Kept.AlternateContent>"
    ));
    let found = all_of(&files, Code::KeyDuplicate);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn reference_dangling() {
    let files = replaced(
        "deck.tsx",
        r#"slides={["cover", "results"]}"#,
        r#"slides={["cover", "resluts"]}"#,
    );
    let d = one(&files, Code::ReferenceDangling);
    assert!(d.message.contains("resluts"), "{d:#?}");
}

#[test]
fn asset_missing_names_the_nearest_file() {
    let files = with_plan(&format!(
        r#"      <SG.Picture key="p" {FRAME} src="img/logo.jpg" />"#
    ));
    let d = one(&files, Code::AssetMissing);
    assert!(d.expected.contains(&"img/logo.png".to_string()), "{d:#?}");
}

#[test]
fn preserved_invalid() {
    let files = with_plan(&format!(
        r#"      <SG.Shape key="s" {FRAME}><Kept.Preserved src="preserved/none.xml" /></SG.Shape>"#
    ));
    let d = one(&files, Code::PreservedInvalid);
    assert!(d.message.contains("does not list"), "{d:#?}");
}

#[test]
fn part_invalid() {
    // XML kept as written that does not close is listed as read, and the part it goes in
    // cannot be read back.
    let mut files = with_plan(&format!(
        r#"      <SG.Shape key="s" {FRAME}><Kept.Preserved src="preserved/1.xml" /></SG.Shape>"#
    ));
    let broken = br#"<a:foo xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#;
    files.insert("preserved/1.xml".into(), broken.to_vec());
    let manifest = format!(
        r#"{{ "files": [{{ "path": "preserved/1.xml", "sha256": "{}" }}] }}"#,
        typeslides_registry::hex_sha256(broken)
    );
    files.insert("preserved/manifest.json".into(), manifest.into_bytes());
    one(&files, Code::PartInvalid);
}

#[test]
fn library_invalid() {
    let files = with_plan(&format!(
        r#"      <SG.DataTable key="t" {FRAME} columns={{["a"]}} rows={{[["1", "2"]]}} />"#
    ));
    let d = one(&files, Code::LibraryInvalid);
    assert!(
        d.message.contains("more cells than the table has columns"),
        "{d:#?}"
    );
    at_plan(&d, &files, "<SG.DataTable");
}

#[test]
fn prop_unknown_of_a_deck_level_component_names_the_prop() {
    let cases = [
        (
            "slides/plan.tsx",
            "key=\"steps\"",
            "key=\"steps\" bogus=\"1\"",
            "SmartArt",
        ),
        (
            "slides/results.tsx",
            "key=\"check\"",
            "key=\"check\" bogus=\"1\"",
            "Comment",
        ),
        (
            "slides/plan-comment.tsx",
            "<LegacyComment ",
            "<LegacyComment bogus=\"1\" ",
            "LegacyComment",
        ),
        (
            "deck.tsx",
            "<CustomShow ",
            "<CustomShow bogus=\"1\" ",
            "CustomShow",
        ),
    ];
    for (file, from, to, component) in cases {
        let d = one(&replaced(file, from, to), Code::PropUnknown);
        assert!(
            d.message
                .contains(&format!("a {component} has no prop bogus")),
            "{d:#?}"
        );
        assert_eq!(d.prop.as_deref(), Some("bogus"), "{d:#?}");
    }
}

#[test]
fn frame_in_box() {
    let files = with_plan(&format!(
        r#"      <SG.Box><SG.TextBox key="x" {FRAME}>x</SG.TextBox></SG.Box>"#
    ));
    let d = one(&files, Code::FrameInBox);
    assert_eq!(d.prop.as_deref(), Some("frame"));
}

#[test]
fn one_run_reports_the_runtime_and_the_registry_mistakes_together() {
    let files = with_plan(&format!(
        "      <div />\n      <SG.TextBox key=\"x\" {FRAME} colour=\"red\">x</SG.TextBox>"
    ));
    let Err(DocError::Model(found)) = build(&files, ENTRY, None) else {
        panic!("the build is refused");
    };
    let codes: Vec<Code> = found.iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::ComponentUnknown), "{found:#?}");
    assert!(codes.contains(&Code::PropUnknown), "{found:#?}");
}

#[test]
fn a_mistake_inside_a_component_used_twice_is_two_diagnostics_with_their_calls() {
    let mut files = with_plan("      <Card y=\"1cm\" />\n      <Card y=\"4cm\" />");
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let plan = format!(
        "{plan}\nfunction Card({{ y }}: {{ y: string }}) {{\n  return <SG.TextBox frame={{{{ x: \"1cm\", y, width: \"4cm\", height: \"2cm\" }}}} colour=\"red\">x</SG.TextBox>;\n}}\n"
    );
    files.insert(PLAN.into(), plan.into_bytes());
    let found: Vec<Diagnostic> = diagnostics(&files)
        .into_iter()
        .filter(|d| d.code == Code::PropUnknown)
        .collect();
    assert_eq!(found.len(), 2, "{found:#?}");
    let definition = plan_line(&files, "colour=\"red\"");
    let calls: Vec<u32> = found
        .iter()
        .map(|d| {
            assert_eq!(
                d.source.as_ref().map(|s| s.line),
                Some(definition),
                "{d:#?}"
            );
            d.call_stack[0].line
        })
        .collect();
    assert_eq!(
        calls,
        vec![
            plan_line(&files, "<Card y=\"1cm\""),
            plan_line(&files, "<Card y=\"4cm\"")
        ]
    );
    // One definition, two elements: the element paths tell them apart.
    let paths: Vec<String> = found
        .iter()
        .map(|d| d.element.as_ref().expect("the element").path.to_string())
        .collect();
    assert_eq!(
        paths,
        vec![
            r#"Presentation[0]/Section[2]/Slide["plan"]/TextBox[1]"#,
            r#"Presentation[0]/Section[2]/Slide["plan"]/TextBox[2]"#
        ]
    );
}
