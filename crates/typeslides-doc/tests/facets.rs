//! Model validation refuses an authored attribute value outside the range, length or pattern
//! its simple type allows, at the node that wrote it.

use crate::common;

use common::{list, n, placeholder, srgb, theme};
use typecore_doc::Files;
use typecore_registry::{Code, Diagnostic, ExpectedRange, Node, Prop, Severity, Source, object};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

fn source(line: u32) -> Option<Source> {
    Some(Source {
        file: "deck.tsx".into(),
        line,
        column: 5,
        end_line: line,
        end_column: 5,
    })
}

/// A deck whose one slide holds a run with the run properties `r_pr`, written at line 12.
fn deck(r_pr: Prop) -> Node {
    deck_with(r_pr, None)
}

/// The same deck with a one-cell table of style `style`, written at line 20.
fn deck_with(r_pr: Prop, style: Option<&str>) -> Node {
    let master = Node::new("Master")
        .prop("id", "plain".into())
        .child(theme())
        .child(
            Node::new("Layout")
                .prop("id", "blank".into())
                .prop("type", "blank".into()),
        );
    let mut run = Node::new("R").prop("rPr", r_pr).child("text");
    run.source = source(12);
    let slide = Node::new("Slide")
        .keyed("one")
        .prop("layout", "blank".into())
        .child(
            Node::new("Shape")
                .keyed("box")
                .prop("nvSpPr", placeholder("body", Some(1.0)))
                .child(Node::new("P").child(run)),
        );
    let slide = match style {
        Some(style) => {
            let table = object([
                (
                    "tblGrid",
                    object([("gridCol", list(vec![object([("w", "2.54cm".into())])]))]),
                ),
                ("tblPr", object([("tableStyleId", style.into())])),
                (
                    "tr",
                    list(vec![object([
                        ("h", "29.2pt".into()),
                        ("tc", list(vec![object([("tcPr", Prop::Bool(true))])])),
                    ])]),
                ),
            ]);
            let mut frame = Node::new("GraphicFrame")
                .prop(
                    "graphic",
                    object([(
                        "graphicData",
                        object([
                            ("tbl", list(vec![table])),
                            (
                                "uri",
                                "http://schemas.openxmlformats.org/drawingml/2006/table".into(),
                            ),
                        ]),
                    )]),
                )
                .prop(
                    "nvGraphicFramePr",
                    object([("cNvGraphicFramePr", Prop::Bool(true))]),
                )
                .prop(
                    "xfrm",
                    object([
                        ("off", object([("x", n(0.0)), ("y", n(0.0))])),
                        (
                            "ext",
                            object([("cx", "2.54cm".into()), ("cy", "29.2pt".into())]),
                        ),
                    ]),
                );
            frame.source = source(20);
            slide.child(frame)
        }
        None => slide,
    };
    Node::new("Presentation").child(master).child(slide)
}

fn findings(r_pr: Prop) -> Vec<String> {
    findings_of(&deck(r_pr))
}

fn findings_of(deck: &Node) -> Vec<String> {
    match build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        deck,
        &Files::default(),
    ) {
        Ok(_) => Vec::new(),
        Err(findings) => findings
            .iter()
            .map(|f| match &f.source {
                Some(s) => format!("{}:{}: {}", s.file, s.line, f.message),
                None => f.message.clone(),
            })
            .collect(),
    }
}

#[test]
fn values_inside_their_facets_build() {
    let found = findings(object([
        ("sz", "12pt".into()),
        ("solidFill", srgb("FF8000")),
    ]));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_font_size_below_its_range_is_refused_where_it_was_written() {
    // `ST_TextFontSize` runs from 100 to 400000 hundredths of a point.
    let found = findings(object([("sz", "0.5pt".into())]));
    assert!(
        found.iter().any(|f| f
            == "deck.tsx:12: a:CT_TextCharacterProperties@sz=\"50\" is outside its simple \
                type, which takes an integer from 100 to 400000"),
        "{found:?}"
    );
}

#[test]
fn a_colour_of_the_wrong_length_is_refused() {
    // `ST_HexColorRGB` is three bytes of hexadecimal binary.
    let found = findings(object([("solidFill", srgb("F80"))]));
    assert!(
        found
            .iter()
            .any(|f| f.starts_with("deck.tsx:12: a:CT_SRgbColor@val=\"F80\" is outside")),
        "{found:?}"
    );
}

#[test]
fn a_simple_child_element_outside_its_type_is_refused() {
    // `a:tableStyleId` is a braced GUID.
    let guid = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";
    let found = findings_of(&deck_with(object([]), Some(guid)));
    assert!(found.is_empty(), "{found:?}");
    let found = findings_of(&deck_with(object([]), Some("medium-style-2")));
    assert!(
        found.iter().any(|f| f.starts_with(
            "deck.tsx:20: a:CT_TableProperties/a:tableStyleId=\"medium-style-2\" is outside"
        )),
        "{found:?}"
    );
}

/// The diagnostics of a refused build of `deck`.
fn refused(deck: &Node) -> Vec<Diagnostic> {
    match build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        deck,
        &Files::default(),
    ) {
        Ok(_) => panic!("the build is refused"),
        Err(found) => found,
    }
}

#[test]
fn a_value_outside_a_numeric_range_is_value_range_with_the_facet_the_range_and_the_value() {
    let found = refused(&deck(object([("sz", "0.5pt".into())])));
    let d = found
        .iter()
        .find(|d| d.code == Code::ValueRange)
        .unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.prop.as_deref(), Some("sz"));
    assert_eq!(d.actual.as_deref(), Some("50"));
    assert_eq!(
        d.expected,
        vec!["an integer from 100 to 400000".to_string()]
    );
    assert_eq!(
        d.expected_range,
        Some(ExpectedRange {
            min: Some(100.0),
            max: Some(400000.0),
            unit: None
        })
    );
    assert_eq!(d.source.as_ref().map(|s| s.line), Some(12));
}

#[test]
fn a_child_element_outside_its_pattern_is_value_range_without_a_numeric_range() {
    let found = refused(&deck_with(object([]), Some("medium-style-2")));
    let d = found
        .iter()
        .find(|d| d.code == Code::ValueRange)
        .unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!(d.prop.as_deref(), Some("a:tableStyleId"));
    assert_eq!(d.actual.as_deref(), Some("medium-style-2"));
    assert!(!d.expected.is_empty(), "{d:#?}");
    assert_eq!(d.expected_range, None);
    assert_eq!(d.source.as_ref().map(|s| s.line), Some(20));
}
