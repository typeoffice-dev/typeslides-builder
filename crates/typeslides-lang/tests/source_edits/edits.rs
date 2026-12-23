//! Each source edit operation as a minimal patch whose memoized build equals the full build.

use typecore_author::edit::VariableKind;
use typecore_doc::Files;
use typecore_lang::ast::{ArrayTarget, AstEdit, ParamValue, PropExtraction, ValueRef, lower};
use typecore_lang::{Chip, value_source};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::CONFIG;
use typeslides_lang::SLIDES_LANG;

use crate::source_edits::*;
use typeslides_doc::{SourceEdit, deck_config};

#[test]
fn an_element_is_inserted_at_its_place_and_moved_into_a_box() {
    let files = deck();
    let t = tree(&files);
    let after = edited(
        &files,
        AstEdit::Insert {
            target: path(&t, "row"),
            index: Some(1),
            tsx: "<Shape key=\"mid\" geometry=\"rect\" flexGrow={1} />".into(),
        },
    );
    assert_eq!(
        text(&after, PLAN),
        PLAN_SOURCE.replace(
            "        <Shape key=\"right\"",
            "        <Shape key=\"mid\" geometry=\"rect\" flexGrow={1} />\n        <Shape key=\"right\""
        )
    );
    let row = node(&tree(&after), "row").clone();
    let keys: Vec<_> = row
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => n.key.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(keys, ["left", "mid", "right"]);

    // Within the slide: the bar goes before the badge.
    let after = edited(
        &files,
        AstEdit::Move {
            target: path(&t, "bar"),
            to: path(&t, "plan"),
            index: Some(1),
        },
    );
    let badge = "      <Shape key=\"badge\" name=\"Badge\" fill={brand} geometry=\"rect\" frame={{ x: \"1cm\", y: \"12cm\", width: \"2cm\", height: \"1cm\" }} />\n";
    let bar = "      <Shape key=\"bar\" name=\"Bar\" fill={brand} geometry=\"rect\" frame={{ x: \"4cm\", y: \"12cm\", width: \"2cm\", height: \"1cm\" }} />\n";
    assert_eq!(
        text(&after, PLAN),
        PLAN_SOURCE.replace(&format!("{badge}{bar}"), &format!("{bar}{badge}"))
    );
    // Within the box: the right shape goes first.
    let after = edited(
        &files,
        AstEdit::Move {
            target: path(&t, "right"),
            to: path(&t, "row"),
            index: Some(0),
        },
    );
    let left = "        <Shape key=\"left\" geometry=\"rect\" flexGrow={1} />\n";
    let right = "        <Shape key=\"right\" geometry=\"rect\" flexGrow={1} />\n";
    assert_eq!(
        text(&after, PLAN),
        PLAN_SOURCE.replace(&format!("{left}{right}"), &format!("{right}{left}"))
    );
    let row = node(&tree(&after), "row").clone();
    assert!(
        matches!(&row.children[0], Child::Node(n) if n.key.as_deref() == Some("right")),
        "the right shape is the row's first child"
    );
}

#[test]
fn array_elements_are_added_removed_and_reordered_through_the_map() {
    let files = deck();
    let t = tree(&files);
    let array = ArrayTarget::Map {
        element: node(&t, "Sales").path.to_string(),
        site: None,
    };
    let labels = |files: &Files| -> Vec<String> {
        let t = tree(files);
        let plan = node(&t, "plan").clone();
        plan.children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) if n.component == "TextBox" => n.key.clone(),
                _ => None,
            })
            .collect()
    };
    assert_eq!(labels(&files), ["Single", "Sales", "Profit"]);
    let added = edited(
        &files,
        AstEdit::ArrayAdd {
            array: array.clone(),
            index: 1,
            value: Some("{ label: \"Cost\", value: \"40\" }".into()),
        },
    );
    assert!(text(&added, PLAN).contains(
        "  { label: \"Sales\", value: \"1,280\" },\n  { label: \"Cost\", value: \"40\" },\n  { label: \"Profit\""
    ));
    assert_eq!(labels(&added), ["Single", "Sales", "Cost", "Profit"]);
    let removed = edited(
        &files,
        AstEdit::ArrayRemove {
            array: array.clone(),
            index: 0,
        },
    );
    assert_eq!(labels(&removed), ["Single", "Profit"]);
    let moved = edited(
        &files,
        AstEdit::ArrayMove {
            array,
            from: 1,
            to: 0,
        },
    );
    assert!(text(&moved, PLAN).contains(
        "const ITEMS = [\n  { label: \"Profit\", value: \"320\" },\n  { label: \"Sales\", value: \"1,280\" },\n];"
    ));
    assert_eq!(labels(&moved), ["Single", "Profit", "Sales"]);
}

#[test]
fn a_literal_in_a_component_becomes_a_prop_and_a_reference_a_literal() {
    let files = deck();
    let t = tree(&files);
    let single = path(&t, "Single");
    let after = edited(
        &files,
        AstEdit::ExtractProp {
            target: single,
            path: vec!["fill".into()],
            name: "tone".into(),
            value: Some("\"#C00000\"".into()),
        },
    );
    assert_eq!(
        text(&after, KPI),
        KPI_SOURCE
            .replace(
                "{ label, value = \"0\", x }: { label: string; value?: string; x: string }",
                "{ label, value = \"0\", x, tone = \"#F1F5F9\" }: { label: string; value?: string; x: string; tone?: string }"
            )
            .replace("fill=\"#F1F5F9\"", "fill={tone}")
    );
    assert!(text(&after, PLAN).contains("<Kpi tone=\"#C00000\" label=\"Single\" x=\"1cm\" />"));
    let t2 = tree(&after);
    assert_eq!(
        props(node(&t2, "Single")).get("fill"),
        Some(&Prop::String("#C00000".into()))
    );
    assert_eq!(
        props(node(&t2, "Sales")).get("fill"),
        Some(&Prop::String("#F1F5F9".into()))
    );
    // The value now comes from the call; the others still read the default.
    let chip = |files: &Files, t: &Node, key: &str, prop: &str| {
        value_source(
            &SLIDES_LANG,
            files,
            t,
            &node(t, key).path.to_string(),
            &[prop.to_string()],
        )
        .unwrap()
        .chip
    };
    assert_eq!(chip(&after, &t2, "Single", "fill"), Chip::ThisOnly);
    assert_eq!(chip(&after, &t2, "Sales", "fill"), Chip::Shared { uses: 3 });

    // `fill={brand}` reads a binding two shapes use; inlined, the badge's fill is its own.
    assert_eq!(chip(&files, &t, "badge", "fill"), Chip::Shared { uses: 2 });
    let inlined = edited(
        &files,
        AstEdit::InlineReference {
            target: path(&t, "badge"),
            path: vec!["fill".into()],
            value: None,
        },
    );
    assert!(
        text(&inlined, PLAN)
            .contains("<Shape key=\"badge\" name=\"Badge\" fill=\"#1F4E79\" geometry")
    );
    let t3 = tree(&inlined);
    assert_eq!(chip(&inlined, &t3, "badge", "fill"), Chip::Set);
    assert_eq!(chip(&inlined, &t3, "bar", "fill"), Chip::Set);
}

fn extraction(
    target: typecore_lang::ast::Target,
    path: &[&str],
    name: &str,
    value: &str,
) -> PropExtraction {
    PropExtraction {
        target,
        path: path.iter().map(|s| (*s).to_string()).collect(),
        name: name.into(),
        value: Some(value.into()),
    }
}

#[test]
fn several_literals_of_one_component_become_props_in_one_edit() {
    let files = deck();
    let t = tree(&files);
    let single = path(&t, "Single");
    let after = edited(
        &files,
        AstEdit::ExtractProps {
            props: vec![
                extraction(single.clone(), &["fill"], "tone", "\"#C00000\""),
                extraction(single, &["frame", "y"], "top", "\"2cm\""),
            ],
        },
    );
    assert_eq!(
        text(&after, KPI),
        KPI_SOURCE
            .replace(
                "{ label, value = \"0\", x }: { label: string; value?: string; x: string }",
                "{ label, value = \"0\", x, tone = \"#F1F5F9\", top = \"5cm\" }: { label: string; value?: string; x: string; tone?: string; top?: string }"
            )
            .replace("fill=\"#F1F5F9\"", "fill={tone}")
            .replace("y: \"5cm\"", "y: top")
    );
    assert!(
        text(&after, PLAN)
            .contains("<Kpi tone=\"#C00000\" top=\"2cm\" label=\"Single\" x=\"1cm\" />")
    );
    let t2 = tree(&after);
    assert_eq!(
        props(node(&t2, "Single")).get("fill"),
        Some(&Prop::String("#C00000".into()))
    );
    assert_eq!(
        props(node(&t2, "Sales")).get("fill"),
        Some(&Prop::String("#F1F5F9".into()))
    );
}

const LOGO: &str = "slides/logo.tsx";
const LOGO_SOURCE: &str = r##"import { Shape } from "@typeslides/components";

export function Logo() {
  return <Shape key="mark" geometry="rect" frame={{ x: "20cm", y: "1cm", width: "2cm", height: "2cm" }} />;
}

export function Square() {
  const side = "3cm";
  return <Shape key="square" geometry="rect" frame={{ x: "20cm", y: "5cm", width: side, height: side }} />;
}
"##;

/// The deck with a `Logo` component that takes no props, called once on the plan slide.
fn with_logo() -> Files {
    let mut files = deck();
    let plan = PLAN_SOURCE
        .replace(
            "import { brand } from \"./brand\";",
            "import { brand } from \"./brand\";\nimport { Logo, Square } from \"./logo\";",
        )
        .replace(
            "      <Title>Plan</Title>\n",
            "      <Title>Plan</Title>\n      <Logo />\n      <Square />\n",
        );
    files.insert(PLAN.to_string(), plan.into_bytes());
    files.insert(LOGO.to_string(), LOGO_SOURCE.as_bytes().to_vec());
    files
}

#[test]
fn a_component_with_no_parameters_takes_several_props_in_one_pattern() {
    let files = with_logo();
    let t = tree(&files);
    let logo = path(&t, "mark");
    let x = extraction(logo.clone(), &["frame", "x"], "frameX", "\"21cm\"");
    let y = extraction(logo, &["frame", "y"], "frameY", "\"2cm\"");
    // Each alone writes the whole pattern where the parameters open: two of them meet.
    let alone = |e: &PropExtraction| {
        lower(
            &SLIDES_LANG,
            &files,
            Some(&t),
            &[AstEdit::ExtractProp {
                target: e.target.clone(),
                path: e.path.clone(),
                name: e.name.clone(),
                value: e.value.clone(),
            }],
        )
        .expect("one value lowers")
    };
    let (ex, ey) = (alone(&x), alone(&y));
    let opens = |edits: &[SourceEdit]| {
        edits
            .iter()
            .filter(|e| e.file == LOGO && e.text.starts_with("{ "))
            .map(|e| (e.line, e.column))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        opens(&ex),
        opens(&ey),
        "both write the pattern at one place"
    );
    let after = edited(&files, AstEdit::ExtractProps { props: vec![x, y] });
    assert_eq!(
        text(&after, LOGO),
        LOGO_SOURCE
            .replace("Logo()", "Logo({ frameX = \"20cm\", frameY = \"1cm\" })")
            .replace("x: \"20cm\", y: \"1cm\"", "x: frameX, y: frameY")
    );
    assert!(text(&after, PLAN).contains("<Logo frameX=\"21cm\" frameY=\"2cm\" />"));
    let t2 = tree(&after);
    let frame = props(node(&t2, "mark")).get("frame").cloned();
    let Some(Prop::Object(frame)) = frame else {
        panic!("the mark keeps a frame: {frame:?}");
    };
    assert_eq!(frame.get("x"), Some(&Prop::String("21cm".into())));
    assert_eq!(frame.get("y"), Some(&Prop::String("2cm".into())));
}

#[test]
fn two_values_written_as_one_literal_are_one_prop() {
    let files = with_logo();
    let t = tree(&files);
    let square = path(&t, "square");
    // Width and height both read `side`: one literal, so one prop the call gives once.
    let after = edited(
        &files,
        AstEdit::ExtractProps {
            props: vec![
                extraction(square.clone(), &["frame", "width"], "frameWidth", "\"4cm\""),
                extraction(
                    square.clone(),
                    &["frame", "height"],
                    "frameHeight",
                    "\"4cm\"",
                ),
            ],
        },
    );
    let logo = text(&after, LOGO);
    assert!(
        logo.contains("export function Square({ frameWidth = \"3cm\" }) {"),
        "{logo}"
    );
    assert!(logo.contains("const side = frameWidth;"), "{logo}");
    assert!(text(&after, PLAN).contains("<Square frameWidth=\"4cm\" />"));
    // Two values for that one prop at the one call are refused.
    let refused = lower(
        &SLIDES_LANG,
        &files,
        Some(&t),
        &[AstEdit::ExtractProps {
            props: vec![
                extraction(square.clone(), &["frame", "width"], "frameWidth", "\"4cm\""),
                extraction(square, &["frame", "height"], "frameHeight", "\"5cm\""),
            ],
        }],
    );
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn one_literal_read_through_two_calls_is_one_prop_each_call_gives() {
    let files = deck();
    let t = tree(&files);
    let after = edited(
        &files,
        AstEdit::ExtractProps {
            props: vec![
                extraction(path(&t, "Single"), &["fill"], "tone", "\"#C00000\""),
                extraction(path(&t, "Sales"), &["fill"], "other", "\"#00B050\""),
            ],
        },
    );
    assert_eq!(
        text(&after, KPI),
        KPI_SOURCE
            .replace(
                "{ label, value = \"0\", x }: { label: string; value?: string; x: string }",
                "{ label, value = \"0\", x, tone = \"#F1F5F9\" }: { label: string; value?: string; x: string; tone?: string }"
            )
            .replace("fill=\"#F1F5F9\"", "fill={tone}")
    );
    let plan = text(&after, PLAN);
    assert!(
        plan.contains("<Kpi tone=\"#C00000\" label=\"Single\""),
        "{plan}"
    );
    assert!(
        plan.contains("<Kpi tone=\"#00B050\" key={it.label}"),
        "{plan}"
    );
    // Two values one call would give the same prop with two values are refused.
    let refused = lower(
        &SLIDES_LANG,
        &files,
        Some(&t),
        &[AstEdit::ExtractProps {
            props: vec![
                extraction(path(&t, "Sales"), &["fill"], "tone", "\"#C00000\""),
                extraction(path(&t, "Profit"), &["fill"], "tone", "\"#00B050\""),
            ],
        }],
    );
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn a_call_expands_to_its_jsx_and_selected_jsx_becomes_a_component() {
    let files = deck();
    let t = tree(&files);
    let before = node(&t, "Single").clone();
    let after = edited(
        &files,
        AstEdit::Expand {
            call: path(&t, "Single"),
        },
    );
    let plan = text(&after, PLAN);
    assert!(!plan.contains("<Kpi label=\"Single\""), "{plan}");
    assert!(
        plan.contains("<TextBox key=\"Single\" fill=\"#F1F5F9\""),
        "{plan}"
    );
    assert!(
        plan.starts_with(
            "import { Box, Shape, Slide, Title, TextBox } from \"@typeslides/components\";"
        ),
        "{plan}"
    );
    let expanded = node(&tree(&after), "Single").clone();
    assert_eq!(expanded.props, before.props);
    assert_eq!(expanded.children, before.children);
    assert_eq!(expanded.call_stack.len(), before.call_stack.len() - 1);
    // A call in a `map` has no one JSX.
    assert!(
        lower(
            &SLIDES_LANG,
            &files,
            Some(&t),
            &[AstEdit::Expand {
                call: path(&t, "Sales")
            }]
        )
        .is_err()
    );

    let made = edited(
        &files,
        AstEdit::MakeComponent {
            targets: vec![path(&t, "badge"), path(&t, "bar")],
            name: "Badges".into(),
            params: vec![ParamValue {
                target: path(&t, "badge"),
                path: vec!["name".into()],
                name: "label".into(),
                label: Some("Label".into()),
            }],
        },
    );
    let plan = text(&made, PLAN);
    assert!(
        plan.contains("function Badges({ label = \"Badge\" }: { /** Label */ label?: string }) {"),
        "{plan}"
    );
    assert!(
        plan.contains("      <Badges />\n      <Kpi label=\"Single\""),
        "{plan}"
    );
    let t2 = tree(&made);
    assert_eq!(node(&t2, "badge").props, node(&t, "badge").props);
    assert_eq!(node(&t2, "bar").props, node(&t, "bar").props);
}

#[test]
fn a_rename_follows_the_binding_and_a_variable_takes_the_literals() {
    let files = deck();
    let t = tree(&files);
    let renamed = edited(
        &files,
        AstEdit::Rename {
            file: BRAND.into(),
            line: 1,
            column: 14,
            to: "primary".into(),
        },
    );
    assert_eq!(
        text(&renamed, BRAND),
        "export const primary = \"#1F4E79\";\n"
    );
    let plan = text(&renamed, PLAN);
    assert!(
        plan.contains("import { primary } from \"./brand\";"),
        "{plan}"
    );
    assert_eq!(plan.matches("fill={primary}").count(), 2, "{plan}");

    let uses = [
        ValueRef {
            target: path(&t, "badge"),
            path: vec!["name".into()],
        },
        ValueRef {
            target: path(&t, "bar"),
            path: vec!["geometry".into()],
        },
    ];
    // The first variable creates the module and the config key naming it.
    let created = edited(
        &files,
        AstEdit::CreateVariable {
            name: "shapeName".into(),
            label: "도형 이름".into(),
            kind: VariableKind::Text,
            value: None,
            format: None,
            date: None,
            module: None,
            uses: uses[..1].to_vec(),
        },
    );
    assert_eq!(
        text(&created, "variables.ts"),
        "/** @variable {\"label\":\"도형 이름\",\"kind\":\"text\"} */\nexport const shapeName = \"Badge\";\n"
    );
    // The deck's config keeps its members and gains the key first.
    assert_eq!(
        text(&created, CONFIG),
        text(&files, CONFIG).replacen("{\n", "{\n  \"variables\": \"variables.ts\",\n", 1)
    );
    let plan = text(&created, PLAN);
    assert!(
        plan.contains("import { shapeName } from \"../variables\";"),
        "{plan}"
    );
    assert!(
        plan.contains("<Shape key=\"badge\" name={shapeName}"),
        "{plan}"
    );
    let t2 = tree(&created);
    assert_eq!(node(&t2, "badge").props, node(&t, "badge").props);
    let chip = value_source(
        &SLIDES_LANG,
        &created,
        &t2,
        &node(&t2, "badge").path.to_string(),
        &["name".into()],
    )
    .unwrap();
    assert_eq!(chip.written.unwrap().file, "variables.ts");
    // A text variable takes a new value where it is declared.
    let set = edited(
        &created,
        AstEdit::SetVariable {
            name: "shapeName".into(),
            label: None,
            value: Some("\"Mark\"".into()),
            date: None,
            format: None,
        },
    );
    assert_eq!(
        node(&tree(&set), "badge").props.get("name"),
        Some(&Prop::String("Mark".into()))
    );

    // The deck config names one module inside the deck.
    for bad in ["../values.ts", "/values.ts", "slides/*.ts"] {
        let mut files = Files::new();
        files.insert(
            CONFIG.into(),
            format!("{{ \"variables\": \"{bad}\" }}").into_bytes(),
        );
        assert!(deck_config(&files).is_err(), "{bad}");
    }
    // A second variable joins the import of the module the deck config names; a date
    // variable writes its date in its format.
    let mut configured = files.clone();
    let config = format!(
        r#"{{ "variables": "slides/values.ts", "review": {{}}, "library": {} }}"#,
        typeslides_registry::Registry::shared()
            .newest_pins()
            .to_json()
    );
    configured.insert(CONFIG.into(), config.clone().into_bytes());
    configured.insert("slides/values.ts".into(), Vec::new());
    let t3 = tree(&configured);
    let made = edited(
        &configured,
        AstEdit::CreateVariable {
            name: "geometry".into(),
            label: "모양".into(),
            kind: VariableKind::Text,
            value: Some("\"rect\"".into()),
            format: None,
            date: None,
            module: None,
            uses: uses[1..].to_vec(),
        },
    );
    assert!(text(&made, "slides/values.ts").ends_with("export const geometry = \"rect\";\n"));
    assert_eq!(text(&made, CONFIG), config);
    assert!(text(&made, PLAN).contains("import { geometry } from \"./values\";"));
    let dated = edited(
        &made,
        AstEdit::CreateVariable {
            name: "day".into(),
            label: "발표일".into(),
            kind: VariableKind::Date,
            value: None,
            format: Some("yyyy년 M월 d일".into()),
            date: Some("2026-10-17".into()),
            module: None,
            uses: Vec::new(),
        },
    );
    assert!(
        text(&dated, "slides/values.ts").ends_with("export const day = \"2026년 10월 17일\";\n")
    );
    let used = edited(
        &made,
        AstEdit::UseVariable {
            name: "geometry".into(),
            uses: vec![ValueRef {
                target: path(&t3, "left"),
                path: vec!["geometry".into()],
            }],
        },
    );
    assert_eq!(text(&used, PLAN).matches("geometry={geometry}").count(), 2);
}
