//! The blocks of a slide, the source of a value and a deck component's props.

use typecore_lang::{Chip, component_props, value_source};
use typeslides_doc::{CONFIG, Code, ENTRY};
use typeslides_lang::SLIDES_LANG;
use typeslides_lang::{BlockKind, blocks, built, describe_deck, layout_report, run};
use typeslides_registry::Registry;

use crate::source_edits::*;

#[test]
fn queries_answer_blocks_value_sources_and_prop_types() {
    let files = deck();
    let r = run(&files, ENTRY, None);
    let (built_deck, t) = built(r).expect("the deck builds");
    let report = layout_report(&built_deck, &t, &files, None);
    let plan = node(&t, "plan").clone();
    let slide_report = report
        .slides
        .iter()
        .find(|s| s.key == "plan")
        .expect("the plan slide is laid out");
    let read = |p: &str| files.get(p).map(|b| String::from_utf8(b.clone()).unwrap());
    let answer = blocks(
        &t,
        &plan.path.to_string(),
        &Registry::default(),
        &read,
        Some(slide_report),
    )
    .unwrap();
    // Each run of `Kpi` is a block holding the library block of its text box.
    let calls: Vec<_> = answer
        .blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Call)
        .map(|b| {
            let inner: Vec<_> = b
                .blocks
                .iter()
                .map(|i| (i.kind, i.component.as_str(), i.nodes.len()))
                .collect();
            (b.component.as_str(), b.items.clone(), inner)
        })
        .collect();
    let text_box = vec![(BlockKind::Library, "TextBox", 1)];
    assert_eq!(
        calls,
        [
            ("Kpi", vec![], text_box.clone()),
            ("Kpi", vec![0], text_box.clone()),
            ("Kpi", vec![1], text_box)
        ]
    );
    assert!(
        answer
            .blocks
            .iter()
            .all(|b| b.kind != BlockKind::Call || b.frame.is_some())
    );
    assert!(answer.nodes.iter().any(|p| p.contains("badge")));

    let chip = |key: &str, path: &[&str]| {
        let p: Vec<String> = path.iter().map(|s| s.to_string()).collect();
        value_source(
            &SLIDES_LANG,
            &files,
            &t,
            &node(&t, key).path.to_string(),
            &p,
        )
        .unwrap()
        .chip
    };
    assert_eq!(chip("left", &["geometry"]), Chip::Set);
    assert_eq!(chip("badge", &["line"]), Chip::Default);
    assert_eq!(chip("Single", &["name"]), Chip::ThisOnly);
    assert_eq!(chip("Sales", &["name"]), Chip::ListItem);
    assert_eq!(chip("Single", &["fill"]), Chip::Shared { uses: 3 });
    assert_eq!(chip("Single", &["children", "0"]), Chip::Shared { uses: 3 });
    assert_eq!(chip("badge", &["fill"]), Chip::Shared { uses: 2 });
    assert_eq!(chip("Sales", &["frame", "x"]), Chip::Automatic);

    // A `const` of the slide module two shapes read is shared by both.
    let mut local = files.clone();
    let plan = text(&files, PLAN)
        .replace(
            "export default function Plan()",
            "const tone = \"#C00000\";\n\nexport default function Plan()",
        )
        .replace("fill={brand}", "fill={tone}");
    local.insert(PLAN.into(), plan.into_bytes());
    let lt = tree(&local);
    let tone = value_source(
        &SLIDES_LANG,
        &local,
        &lt,
        &node(&lt, "badge").path.to_string(),
        &["fill".into()],
    )
    .unwrap();
    assert_eq!(tone.chip, Chip::Shared { uses: 2 });
    assert_eq!(tone.written.unwrap().file, PLAN);

    let props = component_props(&SLIDES_LANG, &files, KPI, "Kpi").unwrap();
    let names: Vec<_> = props.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["label", "value", "x"]);
    assert!(!props[0].optional);
    assert_eq!(props[1].default.as_deref(), Some("\"0\""));
    assert!(component_props(&SLIDES_LANG, &files, KPI, "Missing").is_err());
}

/// A prop given by its name alone is `true` as its element says it, with no literal to name;
/// in a component's definition it is that of every run, as a literal is.
#[test]
fn a_prop_given_by_its_name_alone_is_written_at_its_element() {
    let mut files = deck();
    let plan = text(&files, PLAN)
        .replace("<Box key=\"row\" ", "<Box key=\"row\" group ")
        .replace(
            "{ITEMS.map((it, i) => (",
            "{ITEMS.map((it) => (\n        <Box key={`${it.label}-box`} group={it.value === \"320\"} />\n      ))}\n      {ITEMS.map((it, i) => (",
        );
    files.insert(PLAN.into(), plan.into_bytes());
    let kpi = text(&files, KPI).replace("<TextBox key={label}", "<TextBox group key={label}");
    files.insert(KPI.into(), kpi.into_bytes());
    let t = tree(&files);
    let source = |key: &str| {
        let element = node(&t, key).path.to_string();
        value_source(&SLIDES_LANG, &files, &t, &element, &["group".into()]).unwrap()
    };
    let row = source("row");
    assert_eq!(row.chip, Chip::Set);
    assert_eq!((row.written, row.range, row.form), (None, None, None));
    assert_eq!(source("Single").chip, Chip::Shared { uses: 3 });
    // An expression that comes out `true` is computed.
    assert_eq!(source("Profit-box").chip, Chip::Automatic);
}

#[test]
fn the_deck_context_lists_the_variables_and_the_build_checks_their_module() {
    let mut files = deck();
    files.insert(
        CONFIG.into(),
        format!(
            r#"{{ "variables": "variables.ts", "library": {} }}"#,
            typeslides_registry::Registry::shared()
                .newest_pins()
                .to_json()
        )
        .into_bytes(),
    );
    files.insert(
        "variables.ts".into(),
        b"/** @variable {\"label\":\"Brand\",\"kind\":\"text\"} */\nexport const tone = \"#1F4E79\";\n".to_vec(),
    );
    let plan = text(&files, PLAN)
        .replace(
            "import { brand } from \"./brand\";",
            "import { tone } from \"../variables\";",
        )
        .replace("fill={brand}", "fill={tone}");
    files.insert(PLAN.into(), plan.into_bytes());
    let (built_deck, t) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let context = describe_deck(&built_deck, &t, &files, None);
    assert_eq!(context.variables.len(), 1);
    let v = &context.variables[0];
    assert_eq!((v.name.as_str(), v.uses), ("tone", 2));
    assert_eq!(v.meta.as_ref().map(|m| m.label.as_str()), Some("Brand"));
    assert_eq!(v.value, serde_json::json!("#1F4E79"));

    // A module holding a computed value, and a key naming no module, are value-invalid.
    let mut computed = files.clone();
    computed.insert(
        "variables.ts".into(),
        b"export const tone = \"#1F4E\" + \"79\";\n".to_vec(),
    );
    let report = run(&computed, ENTRY, None).report;
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == Code::ValueInvalid
                && d.source.as_ref().is_some_and(|s| s.file == "variables.ts"))
    );
    let mut missing = files.clone();
    missing.remove("variables.ts");
    let report = run(&missing, ENTRY, None).report;
    assert!(report.diagnostics.iter().any(|d| {
        d.code == Code::ValueInvalid
            && d.source
                .as_ref()
                .is_some_and(|s| s.file == CONFIG && s.line == 1 && s.column == 3)
    }));
}
