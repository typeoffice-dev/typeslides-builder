//! Positions in a deck module and in its transform against the presentation.

use std::ops::Range;

use typecore_author::{Literal, Value, element_at, offset, position};
use typecore_registry::{Code, Source};
use typeslides_author::transform;

const DECK: &str = "import { Shape, Slide } from \"@typeslides/components\";\n\
const name = \"계산\";\n\
export default (\n  <Slide layout=\"a\" key=\"s\">\n    <Shape frame={{ x: \"1cm\", y: -2 }} items={[\"𝒳 one\", { text: `two` }]} name={name} hidden />\n    <Shape>제목 {\"끝\"}</Shape>\n  </Slide>\n);\n";

fn at(source: &str, needle: &str) -> Source {
    let offset = source.find(needle).unwrap();
    let (line, column) = position(source, offset);
    Source {
        file: "deck.tsx".into(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

fn text<'s>(source: &'s str, range: &Range<usize>) -> &'s str {
    &source[range.clone()]
}

#[test]
fn offset_inverts_position_across_utf16_columns() {
    for needle in [
        "<Slide",
        "<Shape frame",
        "\"𝒳 one\"",
        "{ text",
        "제목",
        "\"끝\"",
    ] {
        let o = DECK.find(needle).unwrap();
        let (line, column) = position(DECK, o);
        assert_eq!(offset(DECK, line, column), Some(o), "{needle}");
    }
    assert_eq!(offset("ab\ncd", 1, 4), None, "past the end of a line");
    assert_eq!(offset("ab\ncd", 3, 1), None, "past the last line");
    assert_eq!(offset("ab\ncd", 2, 3), Some(5), "the end of the source");
}

#[test]
fn the_element_at_a_nodes_source_answers_its_attributes_and_literals() {
    let found = element_at("deck.tsx", DECK, &at(DECK, "<Shape frame"))
        .unwrap()
        .unwrap();
    assert_eq!(found.name, "Shape");
    assert_eq!(text(DECK, &found.name_range), "Shape");
    assert!(text(DECK, &found.range).ends_with("hidden />"));
    assert_eq!(found.children, None, "self-closing");
    let names: Vec<&str> = found.attributes.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["frame", "items", "name", "hidden"]);

    let Some(Value::Literal(x)) = found.value_at(&["frame", "x"]) else {
        panic!("frame.x is a literal");
    };
    assert_eq!(text(DECK, &x.range), "\"1cm\"");
    assert_eq!(x.value, Literal::String("1cm".into()));
    let Some(Value::Literal(y)) = found.value_at(&["frame", "y"]) else {
        panic!("frame.y is a literal");
    };
    assert_eq!(
        (text(DECK, &y.range), &y.value),
        ("-2", &Literal::Number(-2.0))
    );
    let Some(Value::Literal(one)) = found.value_at(&["items", "0"]) else {
        panic!("items[0] is a literal");
    };
    assert_eq!(text(DECK, &one.range), "\"𝒳 one\"");
    let Some(Value::Literal(two)) = found.value_at(&["items", "1", "text"]) else {
        panic!("items[1].text is a literal");
    };
    assert_eq!(
        (text(DECK, &two.range), &two.value),
        ("`two`", &Literal::String("two".into()))
    );
    assert!(
        matches!(found.value_at(&["name"]), Some(Value::Computed(r)) if text(DECK, r) == "name"),
        "a value bound to an identifier is computed where it is used"
    );
    assert_eq!(found.attribute("hidden").unwrap().value, None);
    assert_eq!(found.value_at(&["items", "2"]), None);
}

#[test]
fn an_elements_text_children_are_literals_and_its_children_have_a_range() {
    let found = element_at("deck.tsx", DECK, &at(DECK, "<Shape>"))
        .unwrap()
        .unwrap();
    let children = found.children.clone().unwrap();
    assert_eq!(text(DECK, &children), "제목 {\"끝\"}");
    let texts: Vec<(&str, &Literal)> = found
        .texts
        .iter()
        .map(|t| (text(DECK, &t.range), &t.value))
        .collect();
    assert_eq!(
        texts,
        [
            ("제목 ", &Literal::String("제목 ".into())),
            ("\"끝\"", &Literal::String("끝".into())),
        ]
    );
    let slide = element_at("deck.tsx", DECK, &at(DECK, "<Slide"))
        .unwrap()
        .unwrap();
    assert_eq!(slide.attributes.len(), 2);
    assert!(text(DECK, &slide.range).ends_with("</Slide>"));
}

#[test]
fn a_position_where_no_element_starts_answers_none_and_a_broken_source_its_syntax() {
    assert_eq!(
        element_at("deck.tsx", DECK, &at(DECK, "frame=")).unwrap(),
        None
    );
    let broken = "export default <Slide>;\n";
    let err = element_at("deck.tsx", broken, &at(broken, "<Slide")).unwrap_err();
    assert_eq!(err[0].code, Code::Syntax);
}

#[test]
fn the_runtime_positions_of_a_transformed_source_find_their_elements() {
    // The table the transform hands the runtime holds the line and column each element starts and
    // ends at, in the order of the source.
    let js = crate::find::transform("deck.tsx", DECK).unwrap();
    let table = js
        .split_once("_positionsOf(\"deck.tsx\", [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .expect("the table of positions")
        .0;
    let numbers: Vec<u32> = table
        .split(',')
        .map(|number| number.trim().parse().unwrap())
        .collect();
    let (rows, rest) = numbers.as_chunks::<4>();
    assert!(rest.is_empty(), "{js}");
    let needles = ["<Slide", "<Shape frame", "<Shape>"];
    assert_eq!(rows.len(), needles.len(), "{js}");
    for (&[line, column, end_line, end_column], needle) in rows.iter().zip(needles) {
        let source = Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line,
            end_column,
        };
        let found = element_at("deck.tsx", DECK, &source).unwrap().unwrap();
        assert_eq!(found.range.start, DECK.find(needle).unwrap(), "{needle}");
    }
}
