//! A deck that holds an `xsd:double` equals itself, `NaN` included: a SmartArt layout's
//! rules state `fact="NaN" max="NaN"`.

use std::collections::BTreeMap;

use typecore_model::parts::{CellValue, Chart, Diagram, Sheet, Workbook};
use typecore_model::schema::dgm;
use typecore_ooxml::value::XsdDouble;
use typecore_ooxml::{UnionMember, write_fragment};
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::schema;

const LAYOUT: &str = concat!(
    r#"<dgm:layoutDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram">"#,
    r#"<dgm:layoutNode name="node"><dgm:ruleLst>"#,
    r#"<dgm:rule type="primFontSz" val="5" fact="NaN" max="NaN"/>"#,
    r#"</dgm:ruleLst></dgm:layoutNode></dgm:layoutDef>"#,
);

fn layout() -> dgm::DiagramDefinition {
    read_part(LAYOUT.as_bytes()).expect("the layout reads")
}

/// The rule of [`LAYOUT`].
fn rule(layout: &dgm::DiagramDefinition) -> &dgm::NumericRule {
    let node = layout.layout_node.as_deref().expect("a layout node");
    let [dgm::LayoutNodeChoiceChoice::RuleLst(rules)] = node.choice.as_slice() else {
        panic!("expected one rule list, got {:?}", node.choice);
    };
    let [rule] = rules.rule.as_slice() else {
        panic!("expected one rule, got {:?}", rules.rule);
    };
    rule
}

#[test]
fn a_rule_that_states_nan_equals_itself() {
    let layout = layout();
    let rule = rule(&layout);
    assert_eq!(rule.fact, Some(XsdDouble::from(f64::NAN)));
    assert_eq!(rule.max, Some(XsdDouble::from(f64::NAN)));
    assert_eq!(rule.val, Some(XsdDouble::from(5.0)));
    assert_eq!(rule, &rule.clone());
    assert_eq!(layout, layout.clone());
}

#[test]
fn a_deck_holding_a_nan_equals_itself_and_its_reading() {
    let deck = Deck {
        diagrams: vec![
            Diagram {
                layout: Some(layout()),
                ..Diagram::default()
            }
            .into(),
        ],
        ..Deck::default()
    };
    assert_eq!(deck, deck.clone());
    let again = Deck {
        diagrams: vec![
            Diagram {
                layout: Some(layout()),
                ..Diagram::default()
            }
            .into(),
        ],
        ..Deck::default()
    };
    assert_eq!(deck, again);

    // A different value is still a difference.
    let mut changed = again;
    let rules = changed.diagrams[0]
        .layout
        .as_mut()
        .and_then(|layout| layout.layout_node.as_mut())
        .and_then(|node| match node.choice.as_mut_slice() {
            [dgm::LayoutNodeChoiceChoice::RuleLst(rules)] => Some(rules),
            _ => None,
        })
        .expect("a rule list");
    rules.rule[0].val = Some(XsdDouble::from(6.0));
    assert_ne!(deck, changed);
}

fn workbook_with(cell: CellValue) -> Deck {
    Deck {
        charts: vec![
            Chart {
                workbook: Some(Workbook::Cells(vec![Sheet {
                    name: "Sheet1".into(),
                    cells: BTreeMap::from([((0, 0), cell)]),
                }])),
                ..Chart::default()
            }
            .into(),
        ],
        ..Deck::default()
    }
}

/// A chart cache that states `NaN` for a number gives a workbook cell holding it.
#[test]
fn a_workbook_cell_holding_a_nan_equals_itself() {
    let deck = workbook_with(CellValue::Number(f64::NAN));
    assert_eq!(deck, deck.clone());
    assert_eq!(deck, workbook_with(CellValue::Number(f64::NAN)));
    assert_ne!(deck, workbook_with(CellValue::Number(1.0)));
    assert_ne!(deck, workbook_with(CellValue::Text("NaN".into())));
}

#[test]
fn a_nan_is_written_as_it_was_read() {
    let written = write_fragment(&layout(), "dgm:layoutDef");
    assert!(
        written.contains(r#"fact="NaN""#) && written.contains(r#"max="NaN""#),
        "{written}"
    );
}

/// The equality above holds for every `xsd:double` the schema binds only while none is held
/// as a bare `f64`, whose `NaN` is not equal to itself.
#[test]
fn no_schema_field_or_union_member_holds_a_bare_float() {
    let mut bare: Vec<String> = Vec::new();
    let mut doubles = 0;
    let mut note = |owner: &str, name: &str, value: &str| match value {
        "f32" | "f64" => bare.push(format!("{owner} {name}: {value}")),
        "units::XsdDouble" => doubles += 1,
        _ => {}
    };
    for t in schema::bindings() {
        for f in t.fields {
            note(t.ct, f.xml, f.value);
            for v in f.choice.map_or(&[][..], |choice| choice().variants) {
                note(t.ct, v.xml, v.value);
            }
        }
    }
    for u in schema::union_bindings() {
        for m in u.members {
            if let UnionMember::Value(value) = m {
                note(u.st, u.rust, value);
            }
        }
    }
    assert!(bare.is_empty(), "bare floats: {bare:#?}");
    assert!(doubles > 0, "no field is bound to units::XsdDouble");
    // The registry matches the spelling a union member records.
    let parameter = schema::union_bindings()
        .into_iter()
        .find(|u| u.st == "dgm:ST_ParameterVal")
        .expect("the parameter value union is bound");
    assert!(
        parameter
            .members
            .iter()
            .any(|m| matches!(m, UnionMember::Value("units::XsdDouble"))),
        "{:?}",
        parameter.members
    );
}

/// A deck is `Eq`, which the compiler checks of every type it reaches (a bound type's field
/// assertions, a hand-written type's derive), so a bare float added anywhere under it fails
/// to compile.
#[test]
fn a_deck_is_eq() {
    fn is_eq<T: Eq>() {}
    is_eq::<Deck>();
}
