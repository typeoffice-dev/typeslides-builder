use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::lint::WrittenMemo;
use std::path::{Path, PathBuf};

use super::*;
use crate::PRESENTATION_COMPONENTS;
use crate::RESERVED_NAMES;
use crate::builds::{Shapes, add_build_list};
use crate::meta::{Category, library_records};
use typecore_registry::node::{Source, object};
use typecore_registry::steps::block_on;

fn call(component: &str, props: Prop, children: Vec<Child>) -> Node {
    let Prop::Object(props) = props else {
        unreachable!()
    };
    Node {
        component: component.into(),
        key: Some("k".into()),
        props,
        children: children.into(),
        source: None,
        call_stack: Vec::new(),
        path: Default::default(),
        map_items: Vec::new(),
    }
}

fn expand(n: &Node) -> Node {
    Registry::new(&PRESENTATION_COMPONENTS)
        .expand(n)
        .unwrap_or_else(|f| panic!("{f}"))
}

fn at<'p>(props: &'p BTreeMap<String, Prop>, path: &str) -> Option<&'p Prop> {
    let mut parts = path.split('.');
    let mut here = props.get(parts.next()?)?;
    for part in parts {
        here = match here {
            Prop::Object(o) => o.get(part)?,
            Prop::List(l) => l.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(here)
}

fn s(v: &str) -> Prop {
    Prop::String(v.into())
}

#[test]
fn every_library_record_is_reserved_and_expands_when_it_names_an_expansion() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for r in library_records() {
        assert!(
            RESERVED_NAMES.contains(&r.name),
            "{} is not reserved",
            r.name
        );
        // A slide pattern's designs draw several roots, and only a slide takes its tag.
        if r.category == Category::Pattern {
            assert!(
                registry.is_library(r.name) && r.expands_to.is_none(),
                "{}",
                r.name
            );
            continue;
        }
        // Neither an effect, which `Animate` reads, nor a `Variant`, which the selection
        // resolves before the tree is expanded, names an expansion.
        assert_eq!(
            registry.is_library(r.name),
            r.expands_to.is_some(),
            "{}: an expansion exactly where the record names what it expands to",
            r.name
        );
    }
    for (name, _) in EXPANSIONS {
        assert!(record(name).is_some(), "{name} expands without a record");
    }
}

#[test]
fn a_read_of_a_prop_the_record_does_not_declare_is_noted() {
    let undeclared = RefCell::new(Vec::new());
    let mut call = Call {
        name: "Title",
        key: None,
        props: BTreeMap::new(),
        children: &[],
        declared: record("Title").map(declared),
        undeclared: &undeclared,
        palette: None,
        consulted: None,
        structure: None,
        here: None,
        reads: None,
    };
    assert!(call.get("frame").is_none(), "declared");
    assert!(call.take("bogus").is_none());
    assert_eq!(undeclared.into_inner(), ["bogus"]);
}

#[test]
fn residue_merges_over_the_root_and_null_deletes() {
    let out = expand(&call(
        "Title",
        object([
            ("frame", object([("x", s("1cm"))])),
            (
                "shape",
                object([(
                    "nvSpPr",
                    object([
                        ("cNvPr", object([("descr", s("d"))])),
                        ("cNvSpPr", object([("spLocks", Prop::Null)])),
                    ]),
                )]),
            ),
        ]),
        vec![Child::Text("Hi".into())],
    ));
    assert_eq!(out.component, "Shape");
    assert_eq!(
        out.key.as_deref(),
        Some("k"),
        "the root takes the call's key"
    );
    assert_eq!(at(&out.props, "nvSpPr.cNvPr.descr"), Some(&s("d")));
    assert_eq!(
        at(&out.props, "nvSpPr.cNvSpPr"),
        Some(&object([])),
        "null deleted the lock the expansion wrote"
    );
    assert_eq!(at(&out.props, "placeholder.type"), Some(&s("title")));
    assert_eq!(at(&out.props, "frame.x"), Some(&s("1cm")));
}

#[test]
fn a_schema_prop_beside_the_declared_ones_is_refused() {
    let n = call(
        "TextBox",
        object([(
            "nvSpPr",
            object([("cNvPr", object([("descr", s("flat"))]))]),
        )]),
        vec![],
    );
    let f = Registry::new(&PRESENTATION_COMPONENTS)
        .expand(&n)
        .unwrap_err();
    assert_eq!(f.code, Code::PropUnknown);
    assert!(f.message.contains("no prop nvSpPr"), "{}", f.message);
    assert!(f.message.contains("`shape`"), "{}", f.message);
}

#[test]
fn a_nested_library_call_takes_the_residue_with_its_nulls() {
    // `BulletList` writes a `TextBox`, which writes the shape: the null reaches the lock
    // `TextBox` writes and deletes it.
    let out = expand(&call(
        "BulletList",
        object([
            ("items", Prop::List(vec![s("a")])),
            ("width", s("4cm")),
            (
                "shape",
                object([(
                    "nvSpPr",
                    object([
                        ("cNvPr", object([("descr", s("d"))])),
                        ("cNvSpPr", object([("txBox", Prop::Null)])),
                    ]),
                )]),
            ),
        ]),
        vec![],
    ));
    assert_eq!(out.component, "Shape");
    assert_eq!(at(&out.props, "nvSpPr.cNvPr.descr"), Some(&s("d")));
    assert_eq!(at(&out.props, "nvSpPr.cNvSpPr.txBox"), None);
    assert_eq!(out.props.get("width"), Some(&s("4cm")));
}

#[test]
fn a_bullet_list_without_a_placeholder_writes_a_text_box() {
    for absent in [Prop::Null, Prop::Bool(false)] {
        let out = expand(&call(
            "BulletList",
            object([("items", Prop::List(vec![s("a")])), ("placeholder", absent)]),
            vec![],
        ));
        assert_eq!(
            at(&out.props, "nvSpPr.cNvSpPr.txBox"),
            Some(&Prop::Bool(true))
        );
        assert!(!out.props.contains_key("placeholder"));
    }
}

#[test]
fn placeholder_items_are_paragraphs_that_state_only_their_level() {
    let items = Prop::List(vec![
        s("a"),
        object([("text", s("b")), ("items", Prop::List(vec![s("c")]))]),
    ]);
    let out = expand(&call(
        "Placeholder",
        object([
            ("type", s("body")),
            ("idx", Prop::Number(1.0)),
            ("items", items.clone()),
        ]),
        vec![],
    ));
    let paragraphs: Vec<(BTreeMap<String, Prop>, Vec<Child>)> = out
        .children
        .iter()
        .map(|c| match c {
            Child::Node(p) => {
                assert_eq!(p.component, "P");
                (p.props.clone(), p.children.to_vec())
            }
            Child::Text(_) => panic!("{c:?}"),
        })
        .collect();
    assert_eq!(paragraphs.len(), 3);
    assert!(paragraphs[0].0.is_empty() && paragraphs[1].0.is_empty());
    assert_eq!(paragraphs[2].0.get("level"), Some(&Prop::Number(1.0)));
    assert_eq!(paragraphs[2].1, vec![Child::Text("c".into())]);
    assert!(!out.props.contains_key("items"));

    let both = Registry::new(&PRESENTATION_COMPONENTS).expand(&call(
        "Placeholder",
        object([("type", s("body")), ("items", items)]),
        vec![Child::Text("x".into())],
    ));
    assert!(
        both.as_ref()
            .is_err_and(|f| f.message.contains("items or children")),
        "{both:?}"
    );
}

fn table(extra: Prop) -> Node {
    let Prop::Object(extra) = extra else {
        unreachable!()
    };
    let mut props = BTreeMap::from([
        ("columns".to_string(), Prop::List(vec![s("2cm"), s("2cm")])),
        (
            "rows".to_string(),
            Prop::List(vec![
                Prop::List(vec![
                    s("a"),
                    object([
                        ("text", s("b")),
                        ("props", object([("tcPr", object([("anchor", s("ctr"))]))])),
                    ]),
                ]),
                Prop::List(vec![s("c"), s("d")]),
            ]),
        ),
    ]);
    props.extend(extra);
    expand(&Node {
        component: "DataTable".into(),
        key: None,
        props,
        children: vec![].into(),
        source: None,
        call_stack: Vec::new(),
        path: Default::default(),
        map_items: Vec::new(),
    })
}

#[test]
fn a_data_table_takes_cell_and_row_residue_and_row_heights() {
    let out = table(object([
        ("rowHeights", Prop::List(vec![s("1cm"), s("2cm")])),
        (
            "cells",
            object([
                ("r2c1", object([("tcPr", object([("marL", s("0.1in"))]))])),
                ("r1", object([("h", s("3cm"))])),
            ]),
        ),
    ]));
    let tr = |r: usize, path: &str| {
        at(
            &out.props,
            &format!("graphic.graphicData.tbl.tr.{r}.{path}"),
        )
        .cloned()
    };
    assert_eq!(
        tr(0, "h"),
        Some(s("3cm")),
        "the row residue wins over rowHeights"
    );
    assert_eq!(tr(1, "h"), Some(s("2cm")));
    assert_eq!(
        tr(0, "tc.1.tcPr.anchor"),
        Some(s("ctr")),
        "a cell's own props"
    );
    assert_eq!(tr(1, "tc.0.tcPr.marL"), Some(s("0.1in")));
    assert_eq!(tr(1, "tc.1.tcPr"), Some(Prop::Bool(true)));

    for (extra, message) in [
        (
            object([("rowHeights", Prop::List(vec![s("1cm")]))]),
            "one height per row",
        ),
        (
            object([("cells", object([("r3c1", object([]))]))]),
            "outside the table",
        ),
        (
            object([("cells", object([("x1", object([]))]))]),
            "is not r<row>",
        ),
    ] {
        let Prop::Object(extra) = extra else {
            unreachable!()
        };
        let mut n = table(object([]));
        n.component = "DataTable".into();
        let mut props = BTreeMap::from([
            ("columns".to_string(), Prop::List(vec![s("2cm")])),
            (
                "rows".to_string(),
                Prop::List(vec![Prop::List(vec![s("a")]), Prop::List(vec![s("b")])]),
            ),
        ]);
        props.extend(extra);
        n.props = props;
        let r = Registry::new(&PRESENTATION_COMPONENTS).expand(&n);
        assert!(
            r.as_ref().is_err_and(|f| f.message.contains(message)),
            "{r:?}"
        );
    }
}

/// A cell's span is any whole number a source states: one past the table's edge, however large,
/// is refused as spanning past the table and does not overflow the sum that checks it.
#[test]
fn a_cell_span_at_the_edge_of_the_range_spans_past_the_table() {
    for span in [3.0, 1e300, 18_446_744_073_709_551_615.0] {
        for name in ["colSpan", "rowSpan"] {
            let mut n = table(object([]));
            n.component = "DataTable".into();
            n.props = BTreeMap::from([
                ("columns".to_string(), Prop::List(vec![s("2cm"), s("2cm")])),
                (
                    "rows".to_string(),
                    Prop::List(vec![
                        Prop::List(vec![
                            s("a"),
                            object([("text", s("b")), (name, Prop::Number(span))]),
                        ]),
                        Prop::List(vec![s("c"), s("d")]),
                    ]),
                ),
            ]);
            let r = Registry::new(&PRESENTATION_COMPONENTS).expand(&n);
            assert!(
                r.as_ref().is_err_and(|f| f.message.contains("spans past")),
                "{name} {span}: {r:?}"
            );
        }
    }
}

fn chart(component: &str, extra: Prop) -> Result<Node, Box<Diagnostic>> {
    let Prop::Object(extra) = extra else {
        unreachable!()
    };
    let mut props = BTreeMap::from([
        ("frame".to_string(), object([("x", s("1cm"))])),
        (
            "categories".to_string(),
            Prop::List(vec![Prop::Number(1.0), Prop::Number(2.0)]),
        ),
        (
            "series".to_string(),
            Prop::List(vec![object([
                ("name", s("A")),
                (
                    "values",
                    Prop::List(vec![Prop::Number(3.0), Prop::Number(4.0)]),
                ),
            ])]),
        ),
    ]);
    props.extend(extra);
    Registry::new(&PRESENTATION_COMPONENTS).expand(&Node {
        component: component.into(),
        key: None,
        props,
        children: vec![].into(),
        source: None,
        call_stack: Vec::new(),
        path: Default::default(),
        map_items: Vec::new(),
    })
}

#[test]
fn a_chart_takes_its_chart_space_props_as_residue() {
    let out = chart(
        "BarChart",
        object([(
            "shape",
            object([
                (
                    "chart",
                    object([
                        ("legend", Prop::Null),
                        (
                            "plotArea",
                            object([(
                                "barChart",
                                object([("gapWidth", object([("val", Prop::Number(50.0))]))]),
                            )]),
                        ),
                    ]),
                ),
                ("roundedCorners", Prop::Null),
            ]),
        )]),
    )
    .unwrap();
    assert_eq!(out.component, "Chart");
    assert!(at(&out.props, "chart.legend").is_none());
    assert!(!out.props.contains_key("roundedCorners"));
    assert_eq!(
        at(&out.props, "chart.plotArea.barChart.gapWidth.val"),
        Some(&Prop::Number(50.0))
    );
    assert_eq!(
        at(&out.props, "chart.plotArea.barChart.barDir.val"),
        Some(&s("col")),
        "the rest of what the expansion wrote stays"
    );
}

#[test]
fn a_chart_hands_its_graphic_frame_props_to_the_frame() {
    // The lock flags 「잠금」 writes on a chart's graphic frame (PowerPoint 16.114) reach the
    // frame through `graphicFrame`, which the deck builder merges into the frame it lifts the
    // chart into.
    let locks = object([
        ("noGrp", Prop::Bool(true)),
        ("noDrilldown", Prop::Bool(true)),
        ("noMove", Prop::Bool(true)),
        ("noResize", Prop::Bool(true)),
    ]);
    let frame = object([(
        "nvGraphicFramePr",
        object([(
            "cNvGraphicFramePr",
            object([("graphicFrameLocks", locks.clone())]),
        )]),
    )]);
    for kind in [
        "BarChart",
        "LineChart",
        "PieChart",
        "AreaChart",
        "ScatterChart",
        "RadarChart",
    ] {
        let out = chart(kind, object([("graphicFrame", frame.clone())])).unwrap();
        assert_eq!(out.component, "Chart");
        assert_eq!(
            at(
                &out.props,
                "graphicFrame.nvGraphicFramePr.cNvGraphicFramePr.graphicFrameLocks"
            ),
            Some(&locks),
            "{kind}"
        );
    }
}

#[test]
fn the_other_chart_kinds_write_their_groups() {
    let area = chart("AreaChart", object([("grouping", s("stacked"))])).unwrap();
    assert_eq!(
        at(&area.props, "chart.plotArea.areaChart.grouping.val"),
        Some(&s("stacked"))
    );
    assert!(at(&area.props, "chart.plotArea.catAx").is_some());

    let scatter = chart("ScatterChart", object([("lines", Prop::Bool(true))])).unwrap();
    let ser = "chart.plotArea.scatterChart.ser.0";
    assert_eq!(
        at(&scatter.props, &format!("{ser}.xVal.numRef.f")),
        Some(&s("Sheet1!$A$2:$A$3"))
    );
    assert_eq!(
        at(
            &scatter.props,
            "chart.plotArea.scatterChart.scatterStyle.val"
        ),
        Some(&s("lineMarker"))
    );
    assert!(
        at(&scatter.props, "chart.plotArea.valAx.1").is_some(),
        "two value axes"
    );
    let points = chart("ScatterChart", object([])).unwrap();
    assert_eq!(
        at(&points.props, &format!("{ser}.spPr.line")),
        Some(&s("none")),
        "points alone draw no line"
    );
    let text_x = chart(
        "ScatterChart",
        object([("categories", Prop::List(vec![s("a"), s("b")]))]),
    );
    assert!(text_x.is_err_and(|f| f.message.contains("numbers")));

    let radar = chart("RadarChart", object([("filled", Prop::Bool(true))])).unwrap();
    assert_eq!(
        at(&radar.props, "chart.plotArea.radarChart.radarStyle.val"),
        Some(&s("filled"))
    );
}

#[test]
fn a_call_that_cannot_expand_is_a_finding_at_the_call() {
    let mut n = call("PieChart", object([]), vec![]);
    n.source = Some(Source {
        file: "slides/a.tsx".into(),
        line: 3,
        column: 5,
        end_line: 3,
        end_column: 5,
    });
    let root = Node::new("Presentation").child(n);
    let (out, findings) = Registry::new(&PRESENTATION_COMPONENTS).expand_tree(&root);
    assert!(out.children.is_empty(), "the call is left out");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].source.as_ref().map(|s| s.line), Some(3));
    assert!(
        findings[0].message.starts_with("<PieChart>"),
        "{}",
        findings[0]
    );
}

#[test]
fn a_callout_tail_turns_into_its_adjust_values() {
    use super::content::tail_adjust;
    assert_eq!(tail_adjust("bottom", 0.5), Ok((0.0, 75_000.0)));
    assert_eq!(tail_adjust("top", 0.25), Ok((-25_000.0, -75_000.0)));
    assert_eq!(tail_adjust("left", 1.0), Ok((-75_000.0, 50_000.0)));
    assert_eq!(tail_adjust("right", 0.0), Ok((75_000.0, -50_000.0)));
    assert!(tail_adjust("right", 1.5).is_err());
    assert!(tail_adjust("middle", 0.5).is_err());
    let out = expand(&call(
        "Callout",
        object([("tailSide", s("left")), ("tailOffset", Prop::Number(0.25))]),
        vec![Child::Text("look".into())],
    ));
    assert_eq!(
        at(&out.props, "geometry.preset"),
        Some(&s("wedgeRectCallout"))
    );
    assert_eq!(
        at(&out.props, "geometry.adjust.adj1"),
        Some(&Prop::Number(-75_000.0))
    );
    assert_eq!(
        at(&out.props, "geometry.adjust.adj2"),
        Some(&Prop::Number(-25_000.0))
    );
}

/// The text of every run under `n`, in order.
fn texts(n: &Node, out: &mut Vec<String>) {
    for c in &n.children {
        match c {
            Child::Text(t) => out.push(t.clone()),
            Child::Node(k) => texts(k, out),
        }
    }
}

#[test]
fn a_kpi_tile_stacks_its_label_figure_and_change() {
    let out = expand(&call(
        "KpiTile",
        object([
            ("label", s("Revenue")),
            ("value", Prop::Number(12.5)),
            ("delta", s("-3%")),
            ("width", s("4cm")),
        ]),
        vec![],
    ));
    assert_eq!(out.component, "Box");
    assert_eq!(
        out.props.get("width"),
        Some(&s("4cm")),
        "layout props go to the Box"
    );
    let mut t = Vec::new();
    texts(&out, &mut t);
    assert_eq!(t, ["Revenue", "12.5", "-3%"]);
    let Child::Node(change) = &out.children[2] else {
        panic!()
    };
    let mut runs = Vec::new();
    fn collect<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
        for c in &n.children {
            if let Child::Node(k) = c {
                if k.component == "R" {
                    out.push(k);
                }
                collect(k, out);
            }
        }
    }
    collect(change, &mut runs);
    assert_eq!(
        runs[0].props.get("color"),
        Some(&s("#C62828")),
        "a minus reads as down"
    );
    let bad = Registry::new(&PRESENTATION_COMPONENTS).expand(&call(
        "KpiTile",
        object([("label", s("x"))]),
        vec![],
    ));
    assert!(bad.is_err_and(|f| f.message.contains("value")));
}

#[test]
fn a_swatch_shows_a_hex_color_as_its_value() {
    let out = expand(&call(
        "Swatch",
        object([("color", s("#1f4e79")), ("label", s("Navy"))]),
        vec![],
    ));
    let mut t = Vec::new();
    texts(&out, &mut t);
    assert_eq!(t, ["Navy", "#1F4E79"]);
    let scheme = expand(&call(
        "Swatch",
        object([
            ("color", object([("scheme", s("accent1"))])),
            ("label", s("Accent")),
        ]),
        vec![],
    ));
    let mut t = Vec::new();
    texts(&scheme, &mut t);
    assert_eq!(
        t,
        ["Accent"],
        "a scheme color has no value to show unless given one"
    );
}

#[test]
fn a_diagram_with_connectors_needs_a_key_and_takes_no_coordinates() {
    let mut n = call(
        "Cycle",
        object([
            ("items", Prop::List(vec![s("a"), s("b")])),
            ("diameter", s("4cm")),
        ]),
        vec![],
    );
    n.key = None;
    let r = Registry::new(&PRESENTATION_COMPONENTS).expand(&n);
    assert!(r.is_err_and(|f| f.message.contains("needs a key")));
    n.key = Some("loop".into());
    let out = expand(&n);
    let keys: Vec<Option<String>> = out
        .children
        .iter()
        .map(|c| match c {
            Child::Node(k) => k.key.clone(),
            Child::Text(_) => None,
        })
        .collect();
    assert_eq!(
        keys,
        [
            Some("loop.0".into()),
            Some("loop.1".into()),
            Some("loop.link0".into()),
            Some("loop.link1".into())
        ]
    );
    let Child::Node(link) = &out.children[2] else {
        panic!()
    };
    assert_eq!(
        at(&link.props, "from.shape"),
        Some(&s("loop.0")),
        "a connector names its shapes by key"
    );
    let missing = Registry::new(&PRESENTATION_COMPONENTS).expand(&call(
        "Cycle",
        object([("items", Prop::List(vec![s("a"), s("b")]))]),
        vec![],
    ));
    assert!(missing.is_err_and(|f| f.message.contains("diameter")));
}

#[test]
fn raise_offers_the_call_whose_expansion_gives_the_node_back() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let calls = [
        call("Title", object([]), vec![Child::Text("Hello".into())]),
        call(
            "Title",
            object([
                (
                    "frame",
                    object([
                        ("x", s("1cm")),
                        ("y", s("1cm")),
                        ("width", s("4cm")),
                        ("height", s("1cm")),
                    ]),
                ),
                (
                    "shape",
                    object([("nvSpPr", object([("cNvPr", object([("descr", s("d"))]))]))]),
                ),
            ]),
            vec![Child::Text("Hi".into())],
        ),
        call("Subtitle", object([]), vec![Child::Text("Sub".into())]),
        call("CenteredTitle", object([]), vec![]),
        call(
            "Placeholder",
            object([("type", s("body")), ("idx", Prop::Number(2.0))]),
            vec![Child::Text("Body".into())],
        ),
        call(
            "TextBox",
            object([("fill", s("#FF0000"))]),
            vec![Child::Text("Box".into())],
        ),
        call("SlideNumber", object([]), vec![]),
        call("DateTime", object([("format", s("datetime4"))]), vec![]),
        call("Footer", object([]), vec![Child::Text("foot".into())]),
    ];
    for c in calls {
        let n = expand(&c);
        let raised = registry
            .raise(&n)
            .unwrap_or_else(|| panic!("{} is not raised from {n:?}", c.component));
        assert_eq!(raised.component, c.component, "{raised:?}");
        assert!(
            !raised.props.contains_key("nvSpPr"),
            "the residue goes in shape: {raised:?}"
        );
        assert_eq!(
            registry.normalized(&expand(&raised)),
            registry.normalized(&n),
            "{} comes back from its raise",
            c.component
        );
    }
}

#[test]
fn raise_offers_nothing_for_a_node_no_library_component_gives() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let plain = call("Shape", object([("geometry", s("ellipse"))]), vec![]);
    assert_eq!(registry.raise(&plain), None);
    // A title placeholder whose text body has props of its own is not a title call.
    let mut title = expand(&call("Title", object([]), vec![Child::Text("x".into())]));
    *title.children = vec![Child::from(
        Node::new("TextBody").prop("bodyPr", object([])),
    )];
    assert_eq!(registry.raise(&title), None);
    // A text box with no geometry: `TextBox` always writes one, and residue cannot take
    // out what a convenience prop writes, so its expansion never gives this node back.
    let bare = call(
        "Shape",
        object([(
            "nvSpPr",
            object([("cNvSpPr", object([("txBox", Prop::Bool(true))]))]),
        )]),
        vec![],
    );
    assert_eq!(registry.raise(&bare), None);
}

/// A shape whose text an import states in its schema text body holds text as one with
/// paragraph children does: an `Animate` effect on it takes a build group, and the build list
/// names the shape, under the one kind's name.
#[test]
fn an_animate_builds_a_shape_whose_text_its_text_body_states() {
    let text_body = object([(
        "txBody",
        object([
            ("bodyPr", Prop::Bool(true)),
            (
                "p",
                Prop::List(vec![object([(
                    "r",
                    Prop::List(vec![object([("t", s("Revenue"))])]),
                )])]),
            ),
        ]),
    )]);
    let mut shape = call("Shape", text_body, Vec::new());
    shape.key = Some("revenue".into());
    let animate = Node::new("Animate").child(Node::new("Fade").prop("target", s("revenue")));
    let mut timing = expand(&animate);
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let shapes = [Child::from(shape)];
    let problems = add_build_list(&mut timing, &Shapes::of(&registry, &shapes, None));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        timing.props.get("bldLst"),
        Some(&object([(
            "bldP",
            Prop::List(vec![object([
                ("grpId", Prop::Number(0.0)),
                ("spid", s("revenue")),
            ])])
        )]))
    );
}

/// A shape whose text body holds only an empty paragraph, as PowerPoint writes an empty
/// shape, is built as text: PowerPoint lists it in the build list whatever its text body
/// holds (testing/powerpoint-probes/build-text), so an imported timing on it raises.
#[test]
fn an_animate_builds_a_shape_whose_text_body_holds_only_an_empty_paragraph() {
    let empty = object([("endParaRPr", object([("lang", s("ko-KR"))]))]);
    let text_body = object([(
        "txBody",
        object([
            ("bodyPr", Prop::Bool(true)),
            ("lstStyle", Prop::Bool(true)),
            ("p", Prop::List(vec![empty])),
        ]),
    )]);
    let mut shape = call("Shape", text_body, Vec::new());
    shape.key = Some("box".into());
    let animate = Node::new("Animate").child(Node::new("Fade").prop("target", s("box")));
    let mut timing = expand(&animate);
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let shapes = [Child::from(shape)];
    let problems = add_build_list(&mut timing, &Shapes::of(&registry, &shapes, None));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        timing.props.get("bldLst"),
        Some(&object([(
            "bldP",
            Prop::List(vec![object([
                ("grpId", Prop::Number(0.0)),
                ("spid", s("box")),
            ])])
        )]))
    );
}

/// A chart whose title run states its language, as PowerPoint writes it and an import reads
/// it (lists of one paragraph and one run), raises to its library chart: the residue lands
/// inside those lists, and the call expands back to the chart.
#[test]
fn a_chart_raises_with_residue_inside_a_list_of_one() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let bar = call(
        "BarChart",
        object([
            ("categories", Prop::List(vec![s("A"), s("B")])),
            (
                "series",
                Prop::List(vec![object([
                    ("name", s("S")),
                    (
                        "values",
                        Prop::List(vec![Prop::Number(1.0), Prop::Number(2.0)]),
                    ),
                ])]),
            ),
            ("title", s("T")),
        ]),
        Vec::new(),
    );
    let mut chart = expand(&bar);
    let Some(Prop::Object(space)) = chart.props.get_mut("chart") else {
        panic!("a chart space")
    };
    let Some(Prop::Object(title)) = space.get_mut("title") else {
        panic!("a title")
    };
    title.insert(
        "tx".into(),
        object([(
            "rich",
            object([
                ("bodyPr", Prop::Bool(true)),
                (
                    "p",
                    Prop::List(vec![object([(
                        "r",
                        Prop::List(vec![object([
                            ("rPr", object([("lang", s("en-US"))])),
                            ("t", s("T")),
                        ])]),
                    )])]),
                ),
            ]),
        )]),
    );
    let raised = registry.raise(&chart).expect("raises");
    assert_eq!(raised.component, "BarChart");
    assert_eq!(raised.props.get("title"), Some(&s("T")));
    let back = registry.expand(&raised).expect("expands");
    assert_eq!(registry.normalized(&back), registry.normalized(&chart));
}

/// A blank value (`null`) has no point in the cache, which still counts it, and a chart whose
/// cache skips a point raises to a call with `null` there.
#[test]
fn a_chart_keeps_a_blank_value() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let values = Prop::List(vec![
        Prop::Number(1.0),
        Prop::Null,
        Prop::Number(3.0),
        Prop::Null,
    ]);
    let series = Prop::List(vec![object([("name", s("S")), ("values", values)])]);
    let line = call(
        "LineChart",
        object([
            (
                "categories",
                Prop::List(vec![s("A"), s("B"), s("C"), s("D")]),
            ),
            ("series", series.clone()),
        ]),
        Vec::new(),
    );
    let chart = expand(&line);
    let written = format!("{:?}", chart.props);
    assert!(!written.contains("\"null\""), "{written}");
    let raised = registry.raise(&chart).expect("raises");
    assert_eq!(raised.component, "LineChart");
    assert_eq!(raised.props.get("series"), Some(&series));
    let back = registry.expand(&raised).expect("expands");
    assert_eq!(registry.normalized(&back), registry.normalized(&chart));
}

/// A table as PowerPoint writes one and an import reads it (lists of one, a run's language
/// and proofing state, its own row and column ids) raises to `DataTable`: the cell text
/// becomes `rows`, what a cell states beyond it stays in that cell's `cells` residue, and
/// the call expands back to the graphic frame.
#[test]
fn a_powerpoint_table_raises_to_data_table_with_cell_residue() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cell = |t: &str| {
        object([
            ("tcPr", Prop::Bool(true)),
            (
                "txBody",
                object([
                    ("bodyPr", Prop::Bool(true)),
                    ("lstStyle", Prop::Bool(true)),
                    (
                        "p",
                        Prop::List(vec![object([
                            ("endParaRPr", object([("lang", s("ko-KR"))])),
                            (
                                "r",
                                Prop::List(vec![object([
                                    (
                                        "rPr",
                                        object([
                                            ("dirty", Prop::Bool(false)),
                                            ("lang", s("en-US")),
                                        ]),
                                    ),
                                    ("t", s(t)),
                                ])]),
                            ),
                        ])]),
                    ),
                ]),
            ),
        ])
    };
    let row = |id: f64, cells: Vec<Prop>| {
        object([
            ("h", Prop::Number(370840.0)),
            (
                "extLst",
                object([(
                    "ext",
                    object([
                        ("uri", s("{0D108BD9-81ED-4DB2-BD59-A6C34878D82A}")),
                        ("rowId", object([("val", Prop::Number(id))])),
                    ]),
                )]),
            ),
            ("tc", Prop::List(cells)),
        ])
    };
    let frame = call(
        "GraphicFrame",
        object([
            (
                "nvGraphicFramePr",
                object([(
                    "cNvGraphicFramePr",
                    object([("graphicFrameLocks", object([("noGrp", Prop::Bool(true))]))]),
                )]),
            ),
            (
                "graphic",
                object([(
                    "graphicData",
                    object([
                        (
                            "uri",
                            s("http://schemas.openxmlformats.org/drawingml/2006/table"),
                        ),
                        (
                            "tbl",
                            Prop::List(vec![object([
                                (
                                    "tblPr",
                                    object([
                                        ("firstRow", Prop::Bool(true)),
                                        ("bandRow", Prop::Bool(true)),
                                        (
                                            "tableStyleId",
                                            s("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"),
                                        ),
                                    ]),
                                ),
                                (
                                    "tblGrid",
                                    object([(
                                        "gridCol",
                                        Prop::List(vec![
                                            object([("w", Prop::Number(3048000.0))]),
                                            object([("w", Prop::Number(3048000.0))]),
                                        ]),
                                    )]),
                                ),
                                (
                                    "tr",
                                    Prop::List(vec![
                                        row(1_234_567.0, vec![cell("Region"), cell("Revenue")]),
                                        row(7_654_321.0, vec![cell("North"), cell("12")]),
                                    ]),
                                ),
                            ])]),
                        ),
                    ]),
                )]),
            ),
        ]),
        Vec::new(),
    );
    let raised = registry.raise(&frame).expect("raises");
    assert_eq!(raised.component, "DataTable");
    assert_eq!(
        raised.props.get("rows"),
        Some(&Prop::List(vec![
            Prop::List(vec![s("Region"), s("Revenue")]),
            Prop::List(vec![s("North"), s("12")]),
        ]))
    );
    let Some(Prop::Object(cells)) = raised.props.get("cells") else {
        panic!("the run properties stay as cell residue: {raised:?}")
    };
    assert!(cells.contains_key("r1c1") && cells.contains_key("r2"));
    let back = registry.expand(&raised).expect("expands");
    assert_eq!(registry.normalized(&back), registry.normalized(&frame));
}

/// A cell's `fill` and `border` write its fill and its four edges, and a table whose cells
/// state them raises with them as the cells' `fill` and `border`, which expand back to it.
#[test]
fn a_cell_fill_and_border_are_cell_spec_props_both_ways() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let table = call(
        "DataTable",
        object([
            ("columns", Prop::List(vec![s("3cm"), s("3cm")])),
            (
                "rows",
                Prop::List(vec![Prop::List(vec![
                    object([
                        ("text", s("A")),
                        ("fill", s("#1B2A4A")),
                        (
                            "border",
                            object([("width", s("1pt")), ("color", s("#000000"))]),
                        ),
                    ]),
                    s("B"),
                ])]),
            ),
        ]),
        Vec::new(),
    );
    let frame = expand(&table);
    let tc = at(&frame.props, "graphic.graphicData.tbl.tr.0.tc.0.tcPr")
        .or_else(|| at(&frame.props, "graphic.graphicData.tbl.tr.tc.0.tcPr"))
        .expect("the first cell's properties");
    let Prop::Object(tc) = tc else {
        panic!("{tc:?}")
    };
    for edge in ["lnL", "lnR", "lnT", "lnB"] {
        assert!(tc.contains_key(edge), "{tc:?}");
    }
    assert!(tc.contains_key("solidFill"), "{tc:?}");
    let raised = registry.raise(&frame).expect("raises");
    assert_eq!(raised.component, "DataTable");
    let Some(Prop::List(rows)) = raised.props.get("rows") else {
        panic!("{raised:?}")
    };
    let Prop::List(cells) = &rows[0] else {
        panic!()
    };
    let Prop::Object(first) = &cells[0] else {
        panic!("{cells:?}")
    };
    assert!(
        first.contains_key("fill") && first.contains_key("border"),
        "{first:?}"
    );
    assert!(!raised.props.contains_key("cells"), "{raised:?}");
    let back = registry.expand(&raised).expect("expands");
    assert_eq!(registry.normalized(&back), registry.normalized(&frame));
}

/// A deck of the example theme (accent1 dark blue, accent2 orange, accent3 grey, accent4
/// gold) with `accent2` as given: one master with one layout, and `slides` in one section.
fn themed_deck(accent2: &str, slides: Vec<Node>) -> Node {
    let scheme = [
        ("dk1", "1A1A1A"),
        ("lt1", "FFFFFF"),
        ("dk2", "1F4E79"),
        ("lt2", "EDEFF2"),
        ("accent1", "1F4E79"),
        ("accent2", accent2),
        ("accent3", "A5A5A5"),
        ("accent4", "FFC000"),
        ("accent5", "5B9BD5"),
        ("accent6", "70AD47"),
        ("hlink", "0563C1"),
        ("folHlink", "954F72"),
    ];
    let colors = Prop::Object(
        scheme
            .into_iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    object([("srgbClr", object([("val", s(v))]))]),
                )
            })
            .collect(),
    );
    let theme = Node::new("Theme").prop("themeElements", object([("clrScheme", colors)]));
    let master = Node::new("Master")
        .prop("id", s("main"))
        .child(theme)
        .child(Node::new("Layout").prop("id", s("obj")));
    let section = slides
        .into_iter()
        .fold(Node::new("Section").prop("name", s("all")), Node::child);
    let mut root = Node::new("Presentation").child(master).child(section);
    root.assign_paths();
    root
}

fn slide_of(key: &str, content: Vec<Node>) -> Node {
    content.into_iter().fold(
        Node::new("Slide").keyed(key).prop("layout", s("obj")),
        Node::child,
    )
}

fn diagram(component: &str, props: Prop) -> Node {
    let mut node = call(component, props, vec![]);
    node.key = Some("d".into());
    node
}

fn strings(items: &[&str]) -> Prop {
    Prop::List(items.iter().map(|i| s(i)).collect())
}

/// The text of every shape of `node` with the scheme color of its run, in tree order.
fn text_colors(node: &Node, out: &mut Vec<(String, String)>) {
    if node.component == "R"
        && let Some(Prop::Object(color)) = node.props.get("color")
        && let Some(Prop::String(name)) = color.get("scheme")
    {
        let text: String = node
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Text(t) => Some(t.as_str()),
                Child::Node(_) => None,
            })
            .collect();
        out.push((text, name.clone()));
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            text_colors(n, out);
        }
    }
}

fn colors_of(root: &Node) -> Vec<(String, String)> {
    let mut out = Vec::new();
    text_colors(root, &mut out);
    out
}

fn quadrant() -> Node {
    diagram(
        "Quadrant",
        object([("items", strings(&["Blue", "Orange", "Grey", "Gold"]))]),
    )
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn a_diagram_takes_the_text_color_that_stands_out_from_each_of_its_fills() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let (tree, found) = registry.expand_tree(&themed_deck(
        "ED7D31",
        vec![slide_of("s", vec![quadrant()])],
    ));
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        colors_of(&tree),
        pairs(&[
            ("Blue", "bg1"),
            ("Orange", "tx1"),
            ("Grey", "tx1"),
            ("Gold", "tx1")
        ])
    );
    let hub = diagram(
        "HubSpoke",
        object([
            ("center", s("Growth")),
            ("items", strings(&["Price", "Reach"])),
            ("radius", s("4cm")),
        ]),
    );
    let (tree, found) =
        registry.expand_tree(&themed_deck("ED7D31", vec![slide_of("s", vec![hub])]));
    assert!(found.is_empty(), "{found:#?}");
    // The hub is filled with accent2, the others with accent1.
    assert_eq!(
        colors_of(&tree),
        pairs(&[("Growth", "tx1"), ("Price", "bg1"), ("Reach", "bg1")])
    );
}

#[test]
fn circles_that_let_the_page_show_through_are_judged_over_the_page() {
    let venn = diagram(
        "Venn",
        object([
            ("items", strings(&["A", "B", "C"])),
            ("size", s("5cm")),
            ("shared", s("All")),
        ]),
    );
    let (tree, found) = Registry::new(&PRESENTATION_COMPONENTS)
        .expand_tree(&themed_deck("ED7D31", vec![slide_of("s", vec![venn])]));
    assert!(found.is_empty(), "{found:#?}");
    // 60% of the dark blue over white is a mid blue: white would stand at about 3.1, the
    // dark text at about 5.5.
    assert_eq!(
        colors_of(&tree),
        pairs(&[("A", "tx1"), ("B", "tx1"), ("C", "tx1"), ("All", "tx1")])
    );
}

#[test]
fn a_color_the_author_gave_is_kept_and_a_call_on_no_master_keeps_bg1() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut authored = quadrant();
    authored
        .props
        .insert("color".into(), object([("scheme", s("accent6"))]));
    let (tree, _) =
        registry.expand_tree(&themed_deck("ED7D31", vec![slide_of("s", vec![authored])]));
    assert!(colors_of(&tree).iter().all(|(_, c)| c == "accent6"));

    let expanded = registry
        .expand(&quadrant())
        .unwrap_or_else(|f| panic!("{f}"));
    assert!(colors_of(&expanded).iter().all(|(_, c)| c == "bg1"));
}

#[test]
fn an_expansion_that_read_the_palette_is_taken_again_only_while_the_palette_is_the_same() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let slides = || {
        vec![
            slide_of("diagram", vec![quadrant()]),
            slide_of(
                "plain",
                vec![call(
                    "TextBox",
                    object([]),
                    vec![Child::Text("note".into())],
                )],
            ),
        ]
    };
    let mut kept = Expansions::default();
    let build = |accent2: &str, kept: &mut Expansions| {
        let (tree, found) = block_on(registry.expand_tree_reusing(
            &themed_deck(accent2, slides()),
            kept,
            &WrittenMemo::default(),
            None,
            &Pins::default(),
        ))
        .joined();
        assert!(found.is_empty(), "{found:#?}");
        kept.keep(&tree);
        tree
    };
    let first = build("ED7D31", &mut kept);
    let (expanded, reused) = (kept.expanded, kept.reused);
    assert_eq!(reused, 0);
    assert_eq!(colors_of(&first)[1], ("Orange".into(), "tx1".into()));

    // The same deck again takes every unit from the build before.
    build("ED7D31", &mut kept);
    assert_eq!((kept.expanded, kept.reused), (expanded, reused + expanded));

    // A darker accent2 changes the theme and the diagram's slide; the plain slide and the
    // layout are taken again.
    let (expanded, reused) = (kept.expanded, kept.reused);
    let darker = build("7F3B08", &mut kept);
    assert_eq!(colors_of(&darker)[1], ("Orange".into(), "bg1".into()));
    assert_eq!(
        kept.expanded - expanded,
        2,
        "the theme and the diagram's slide"
    );
    assert_eq!(kept.reused - reused, 2, "the layout and the plain slide");
}

/// `node`'s tree written in `slides/s.tsx`, one line per node in tree order, each called from
/// line `call` of `deck.tsx`, and the slide keyed `mapped` built in the item `item` of a
/// `map` callback.
fn written(node: &mut Node, call: u32, mapped: &str, item: usize) {
    fn place(node: &mut Node, call: u32, line: &mut u32, items: &[Vec<usize>]) {
        let at = |file: &str, line: u32| Source {
            file: file.into(),
            line,
            column: 1,
            end_line: line,
            end_column: 9,
        };
        *line += 1;
        node.source = Some(at("slides/s.tsx", *line));
        node.call_stack = vec![at("deck.tsx", call)];
        node.map_items = items.to_vec();
        for child in &mut node.children {
            if let Child::Node(n) = child {
                place(n, call, line, items);
            }
        }
    }
    let mut line = 0;
    place(node, call, &mut line, &[]);
    for child in &mut node.children {
        let Child::Node(section) = child else {
            continue;
        };
        for grandchild in &mut section.children {
            if let Child::Node(slide) = grandchild
                && slide.key.as_deref() == Some(mapped)
            {
                let mut line = 100;
                place(slide, call, &mut line, &[vec![item]]);
            }
        }
    }
}

#[test]
fn an_expansion_whose_call_moved_is_taken_where_the_call_stands_now() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    // A diagram, a text box, and a box holding text, which the child check reports.
    let deck = |line: u32, item: usize| {
        let mut deck = themed_deck(
            "ED7D31",
            vec![
                slide_of("diagram", vec![quadrant()]),
                slide_of(
                    "plain",
                    vec![call(
                        "TextBox",
                        object([]),
                        vec![Child::Text("note".into())],
                    )],
                ),
                slide_of(
                    "stray",
                    vec![Node::new("Box").child(Child::Text("stray".into()))],
                ),
            ],
        );
        written(&mut deck, line, "plain", item);
        deck
    };
    let build = |deck: &Node, kept: &mut Expansions| {
        let (tree, found) = block_on(registry.expand_tree_reusing(
            deck,
            kept,
            &WrittenMemo::default(),
            None,
            &Pins::default(),
        ))
        .joined();
        let full = registry.expand_tree(deck);
        assert_eq!(
            (&tree, &found),
            (&full.0, &full.1),
            "the full build's tree and findings"
        );
        kept.keep(&tree);
        found
    };
    let mut kept = Expansions::default();
    let first = build(&deck(5, 0), &mut kept);
    assert!(
        first.iter().any(|d| d.code == Code::TextNotAllowed),
        "the text in the box is reported: {first:#?}"
    );
    let units = kept.expanded;
    // A line added above the calls: every unit is taken with its positions moved.
    let moved = build(&deck(6, 0), &mut kept);
    assert_ne!(
        first, moved,
        "the finding stands where its element does now"
    );
    assert_eq!(
        (kept.expanded, kept.reused, kept.moved),
        (units, units, units)
    );
    // The plain slide built in another item of its callback is expanded again.
    build(&deck(6, 1), &mut kept);
    assert_eq!(
        (kept.expanded, kept.reused, kept.moved),
        (units + 1, 2 * units - 1, units)
    );
}

/// A kept expansion is moved to where its call stands now without being made again, which is
/// right while no expansion reads a position into what it writes: `Call` holds none, and no
/// expansion reads one from the children it is handed. The machinery in `mod.rs` and `anew.rs`
/// keeps the expansions by the path of their call and copies the call's positions onto the nodes
/// an expansion makes, which the move follows; `raise.rs` and `raise_table.rs` raise imported
/// elements and expand nothing.
#[test]
fn no_expansion_reads_a_position_of_the_children_it_is_handed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/library");
    // `.source`, `.call_stack`, `.path` or `.map_items` read from a value (not a range
    // `..path`) and not followed by more of a name.
    let name = |c: char| c.is_alphanumeric() || c == '_';
    let reads = |line: &str| {
        ["source", "call_stack", "path", "map_items"]
            .iter()
            .any(|field| {
                line.match_indices(&format!(".{field}")).any(|(at, m)| {
                    line[..at]
                        .chars()
                        .next_back()
                        .is_some_and(|c| name(c) || c == ')' || c == ']')
                        && !line[at + m.len()..].chars().next().is_some_and(name)
                })
            })
    };
    let mut readers = Vec::new();
    let entries = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .expect("the library folder reads")
            .map(|entry| entry.expect("an entry reads").path())
            .collect()
    };
    let mut waiting = entries(&dir);
    while let Some(path) = waiting.pop() {
        let name = path
            .strip_prefix(&dir)
            .ok()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let tests = path.file_stem().is_some_and(|stem| stem == "tests");
        if tests || ["mod.rs", "anew.rs", "raise.rs", "raise_table.rs"].contains(&name) {
            continue;
        }
        if path.is_dir() {
            waiting.extend(entries(&path));
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("the module reads");
        for (i, line) in text.lines().enumerate() {
            if reads(line) {
                readers.push(format!("{name}:{}: {}", i + 1, line.trim()));
            }
        }
    }
    assert!(
        readers.is_empty(),
        "an expansion reads a position: {readers:#?}"
    );
}

/// A figure tile with its change, in `design` where one is given.
fn kpi(design: Option<&str>) -> Node {
    let mut n = call(
        "KpiTile",
        object([
            ("label", s("Revenue")),
            ("value", s("$41M")),
            ("delta", s("+18%")),
        ]),
        Vec::new(),
    );
    if let Some(d) = design {
        n.props.insert("design".into(), s(d));
    }
    n
}

#[test]
fn a_contract_tag_expands_through_the_design_it_names() {
    let basic = expand(&kpi(None));
    assert_eq!(expand(&kpi(Some("basic"))), basic);
    // The headline design draws the figure above its label and not the change.
    let headline = expand(&kpi(Some("headline")));
    assert_ne!(headline, basic);
    assert_eq!(headline.children.len(), 2);
    assert_eq!(basic.children.len(), 3);
}

#[test]
fn a_design_the_contract_does_not_have_is_design_unknown() {
    let f = Registry::new(&PRESENTATION_COMPONENTS)
        .expand(&kpi(Some("tiles")))
        .expect_err("refused");
    assert_eq!(f.code, Code::DesignUnknown);
    assert_eq!(f.actual.as_deref(), Some("tiles"));
    assert_eq!(f.expected, ["basic", "headline"]);
}

#[test]
fn an_alias_expands_as_its_component_in_its_design_and_says_so() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let band = |tag: &str, design: Option<&str>| {
        let mut n = call("KeyMessage", object([]), vec![Child::Text("Grow".into())]);
        n.component = tag.into();
        if let Some(d) = design {
            n.props.insert("design".into(), s(d));
        }
        n
    };
    assert_eq!(
        expand(&band("TakeawayBand", None)),
        expand(&band("KeyMessage", Some("band")))
    );
    let notes = r.design_notes(&band("TakeawayBand", None), &Pins::default());
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].code, Code::DesignAlias);
    assert_eq!(notes[0].expected, ["KeyMessage", "band"]);
    // A values design lays its values under the call's props.
    assert_ne!(
        expand(&band("KeyMessage", Some("subtle"))),
        expand(&band("KeyMessage", Some("band")))
    );
}

#[test]
fn content_a_design_does_not_draw_is_named_and_stays_out_of_its_expansion() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let notes = r.design_notes(&kpi(Some("headline")), &Pins::default());
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].code, Code::DesignContentHidden);
    assert_eq!(notes[0].expected, ["delta"]);
    assert!(
        r.design_notes(&kpi(Some("basic")), &Pins::default())
            .is_empty()
    );
}

#[test]
fn raise_offers_the_design_whose_call_states_the_least() {
    // A values design's call leaves out what its values lay under it.
    let values = [
        ("fill", r#"{"scheme":"bg2"}"#),
        ("color", r#"{"scheme":"tx1"}"#),
    ];
    let lifted = BTreeMap::from([
        ("fill".to_string(), object([("scheme", "bg2".into())])),
        ("color".to_string(), object([("scheme", "accent1".into())])),
    ]);
    let left = raise::without_values(lifted, &values);
    assert_eq!(left.keys().collect::<Vec<_>>(), ["color"]);
    // Of the designs whose call gives the node back, the one that states the least, the
    // default design (first) among equals.
    let call = |design: &str, props: &[(&str, Prop)]| {
        let mut n = Node::new("KeyMessage").prop("design", design.into());
        for (k, v) in props {
            n.props.insert((*k).to_string(), v.clone());
        }
        n
    };
    let band = call("band", &[("fill", object([("scheme", "bg2".into())]))]);
    let subtle = call("subtle", &[]);
    let chosen = raise::least([band.clone(), subtle.clone()].into_iter()).unwrap();
    assert_eq!(
        chosen.props.get("design"),
        Some(&Prop::String("subtle".into()))
    );
    let chosen = raise::least([call("band", &[]), call("subtle", &[])].into_iter()).unwrap();
    assert_eq!(
        chosen.props.get("design"),
        Some(&Prop::String("band".into()))
    );
}

#[test]
fn a_raised_call_names_its_design() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let call = Node::new("BarChart")
        .keyed("c")
        .prop("categories", Prop::List(vec!["Q1".into(), "Q2".into()]))
        .prop(
            "series",
            Prop::List(vec![object([
                ("name", "Sales".into()),
                (
                    "values",
                    Prop::List(vec![Prop::Number(1.0), Prop::Number(2.0)]),
                ),
            ])]),
        );
    let node = r.expand(&call).expect("expands");
    let raised = r.raise(&node).expect("raises");
    assert_eq!(
        raised.props.get("design"),
        Some(&Prop::String("basic".into()))
    );
}

mod raised;
mod versions;
