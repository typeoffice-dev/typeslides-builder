//! `Box` and item props: what the registry writes into the shape tree and the layout
//! plan it hands on.

use crate::common;

use common::theme;
use typecore_doc::Files;
use typecore_layout::taffy::prelude::*;
use typecore_layout::{LayoutNode, NodeKind};
use typecore_registry::box_edit::{box_key, drawn_key, node_key};
use typecore_registry::layout::{Element, ElementKind, PlanKey};
use typecore_registry::{Child, Diagnostic, Node, Prop, Source, object};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::kinds::SLIDE;
use typeslides_registry::layout::PartRef;
use typeslides_registry::{Built, Registry, build_deck};

fn deck(master_props: &[(&str, Prop)], slide: Node) -> Node {
    let mut master = Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(Node::new("Layout").prop("id", "l".into()));
    for (k, v) in master_props {
        master = master.prop(k, v.clone());
    }
    Node::new("Presentation").child(master).child(slide)
}

fn build(root: &Node) -> Result<Built, Vec<Diagnostic>> {
    build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        root,
        &Files::default(),
    )
}

fn shape(key: &str) -> Node {
    Node::new("Shape").keyed(key)
}

fn tree(built: &Built) -> &p::GroupShape {
    built.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap()
}

fn children<S>(node: &LayoutNode<PlanKey, Element, S>) -> &[LayoutNode<PlanKey, Element, S>] {
    match &node.kind {
        NodeKind::Container(c) => c,
        NodeKind::Leaf(_) => &[],
    }
}

fn element<S>(node: &LayoutNode<PlanKey, Element, S>) -> &Element {
    match &node.kind {
        NodeKind::Leaf(e) => e,
        NodeKind::Container(_) => panic!("{:?} is a container", node.key),
    }
}

#[test]
fn a_box_is_not_written_and_its_children_are_planned_in_place() {
    let slide = Node::new("Slide").prop("layout", "l".into()).child(
        Node::new("Box")
            .prop("display", "flex".into())
            .prop("gap", "8pt".into())
            .child(shape("a").prop("flexGrow", Prop::Number(1.0)))
            .child(shape("b").prop("width", "2cm".into())),
    );
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let entries: Vec<_> = tree(&built).choice.iter().collect();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|e| matches!(e, p::GroupShapeChoiceChoice::Sp(_)))
    );

    assert_eq!(built.layout.parts.len(), 1);
    let part = &built.layout.parts[0];
    assert_eq!(built.plan_parts, [PartRef::Slide(0)]);
    assert!(part.of(SLIDE, &built.deck.slides[0].key));
    let tree = part.tree();
    let boxed = &children(&tree)[0];
    assert_eq!(boxed.style.display, Display::Flex);
    assert_eq!(boxed.style.gap.width, length(101_600.0));
    let leaves = children(boxed);
    assert_eq!(element(&leaves[0]).location, vec![0]);
    assert_eq!(element(&leaves[1]).location, vec![1]);
    assert_eq!(element(&leaves[0]).kind, ElementKind::Shape);
    assert_eq!(leaves[0].style.flex_grow, 1.0);
    assert_eq!(leaves[1].style.size.width, length(720_000.0));
    assert_eq!(leaves[0].key.key.as_deref(), Some("a"));
}

#[test]
fn a_grouped_box_is_one_group_and_its_children_are_inside_it() {
    let slide = Node::new("Slide")
        .prop("layout", "l".into())
        .child(shape("before").prop("frame", frame_prop()))
        .child(
            Node::new("Box")
                .keyed("pair")
                .prop("group", Prop::Bool(true))
                .child(shape("a"))
                .child(shape("b")),
        );
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let entries = &tree(&built).choice;
    assert_eq!(entries.len(), 2);
    let p::GroupShapeChoiceChoice::GrpSp(group) = &entries[1] else {
        panic!("the box is a group")
    };
    assert_eq!(group.choice.len(), 2);
    let part = &built.layout.parts[0];
    let boxed = &children(&part.root)[0];
    assert_eq!(part.groups.get(&boxed.key), Some(&vec![1]));
    assert_eq!(element(&children(boxed)[1]).location, vec![1, 1]);
}

/// `node` written at line `line` of the slide's module.
fn at_line(line: u32, node: Node) -> Node {
    let source = Source {
        file: "slides/one.tsx".into(),
        line,
        column: 7,
        end_line: line,
        end_column: 60,
    };
    Node {
        source: Some(source),
        ..node
    }
}

#[test]
fn every_box_is_recorded_where_it_was_written_and_named_by_what_is_drawn_for_it() {
    let pair = Node::new("Box")
        .keyed("pair")
        .prop("group", Prop::Bool(true))
        .child(shape("b"));
    let slide = Node::new("Slide").prop("layout", "l".into()).child(at_line(
        4,
        Node::new("Box")
            .child(shape("a"))
            .child(at_line(6, pair))
            .child(at_line(9, Node::new("Box").child(shape("c")))),
    ));
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let plan = &built.layout.parts[0];
    let boxes: Vec<_> = plan
        .boxes
        .iter()
        .map(|(key, site)| {
            let element = site.element.as_ref().unwrap();
            let line = site.source.as_ref().unwrap().line;
            (key.path.clone(), line, element.key.as_deref())
        })
        .collect();
    assert_eq!(
        boxes,
        [
            (vec![0], 4, None),
            (vec![0, 1], 6, Some("pair")),
            (vec![0, 2], 9, None)
        ]
    );

    // The page's own layout is a container and no `Box`.
    let paths: Vec<&[usize]> = vec![&[], &[0], &[0, 1], &[0, 2]];
    let names: Vec<String> = paths
        .iter()
        .map(|path| node_key("s", plan, plan.container_at(path).unwrap()))
        .collect();
    assert_eq!(
        names,
        [
            box_key("s", &[]),
            box_key("s", &[0]),
            // The one written as a group is the group drawn.
            drawn_key("s", &[1]),
            box_key("s", &[0, 2]),
        ]
    );
    for path in [&[0, 0][..], &[0, 3], &[1]] {
        assert_eq!(plan.container_at(path), None, "{path:?}");
    }

    let drawn = |location: &[usize]| plan.at_location(location).map(|n| n.key.path.clone());
    assert_eq!(drawn(&[0]), Some(vec![0, 0]));
    assert_eq!(drawn(&[1]), Some(vec![0, 1]));
    assert_eq!(drawn(&[1, 0]), Some(vec![0, 1, 0]));
    assert_eq!(drawn(&[2]), Some(vec![0, 2, 0]));
    assert_eq!(drawn(&[3]), None);
}

#[test]
fn the_group_a_box_is_written_as_says_where_the_box_was_written() {
    let slide = Node::new("Slide").prop("layout", "l".into()).child(at_line(
        5,
        Node::new("Box")
            .keyed("pair")
            .prop("group", Prop::Bool(true))
            .child(shape("a")),
    ));
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let written = built.sites.parts.units[0]
        .iter()
        .find(|site| site.location == [0])
        .expect("the group has a site");
    let element = written.site.element.as_ref().unwrap();
    assert_eq!(element.key.as_deref(), Some("pair"));
    assert_eq!(written.site.source.as_ref().map(|s| s.line), Some(5));
    let boxed = built.layout.parts[0].boxes.values().next().unwrap();
    assert_eq!(boxed.source, written.site.source);
}

fn frame_prop() -> Prop {
    object([
        ("x", "1cm".into()),
        ("y", "1cm".into()),
        ("width", "2cm".into()),
        ("height", "2cm".into()),
    ])
}

#[test]
fn a_top_level_element_joins_the_root_only_with_item_props() {
    let slide = Node::new("Slide")
        .prop("layout", "l".into())
        .child(shape("framed").prop("frame", frame_prop()))
        .child(
            shape("pinned")
                .prop("position", "absolute".into())
                .prop("inset", "1cm".into()),
        )
        .child(shape("plain"));
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let tree = built.layout.parts[0].tree();
    let leaves = children(&tree);
    assert_eq!(leaves.len(), 1);
    assert_eq!(leaves[0].key.key.as_deref(), Some("pinned"));
    assert_eq!(element(&leaves[0]).location, vec![1]);
    assert_eq!(leaves[0].style.position, Position::Absolute);
    assert_eq!(leaves[0].style.inset.left, length(360_000.0));
    assert_eq!(leaves[0].style.inset.bottom, length(360_000.0));
}

#[test]
fn root_props_inherit_from_the_master_one_by_one() {
    let slide = Node::new("Slide")
        .prop("layout", "l".into())
        .prop("padding", "1cm 2cm".into())
        .child(shape("a").prop("gridColumn", "2 / span 2".into()));
    let built = build(&deck(
        &[
            ("display", "grid".into()),
            ("gridTemplateColumns", "[left] 1fr [mid] 2fr 1fr".into()),
            ("padding", "5cm".into()),
        ],
        slide,
    ))
    .unwrap_or_else(|f| panic!("{f:?}"));
    let root = &built.layout.parts[0].tree();
    assert_eq!(root.style.display, Display::Grid);
    assert_eq!(root.style.grid_template_columns.len(), 3);
    assert_eq!(
        root.style.grid_template_column_names[0],
        vec!["left".to_owned()]
    );
    assert_eq!(root.style.padding.top, length(360_000.0));
    assert_eq!(root.style.padding.left, length(720_000.0));
    let leaf = &children(root)[0];
    assert_eq!(leaf.style.grid_column.start, GridPlacement::Line(2.into()));
    assert_eq!(leaf.style.grid_column.end, GridPlacement::Span(2));
    // The master and its layout have nothing laid out, so only the slide has a plan.
    assert_eq!(built.layout.parts.len(), 1);
}

#[test]
fn grid_areas_are_read_and_a_ragged_area_is_refused() {
    let with_areas = |areas: &str| {
        deck(
            &[],
            Node::new("Slide")
                .prop("layout", "l".into())
                .prop("display", "grid".into())
                .prop("gridTemplateAreas", areas.into())
                .child(shape("a").prop("gridRow", "head".into())),
        )
    };
    let built =
        build(&with_areas(r#""head head" "side main""#)).unwrap_or_else(|f| panic!("{f:?}"));
    let areas = built.layout.parts[0]
        .tree()
        .style
        .grid_template_areas
        .clone()
        .unwrap();
    assert_eq!((areas.row_count, areas.column_count), (2, 2));
    let head = areas.areas.iter().find(|a| a.name == "head").unwrap();
    assert_eq!(
        (
            head.row_start,
            head.row_end,
            head.column_start,
            head.column_end
        ),
        (1, 2, 1, 3)
    );

    let findings = build(&with_areas(r#""a b" "b a""#)).unwrap_err();
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("not a rectangle")),
        "{findings:?}"
    );
}

#[test]
fn what_a_box_cannot_take_is_refused_with_its_source() {
    let refused = |slide: Node| {
        build(&deck(&[], slide))
            .unwrap_err()
            .into_iter()
            .map(|f| f.message)
            .collect::<Vec<_>>()
    };
    let slide = |child: Node| Node::new("Slide").prop("layout", "l".into()).child(child);

    let m = refused(slide(
        Node::new("Box").child(shape("a").prop("frame", frame_prop())),
    ));
    assert!(m.iter().any(|m| m.contains("takes no frame")), "{m:?}");

    let m = refused(slide(
        Node::new("Box").child(Child::Text("loose words".into())),
    ));
    assert!(m.iter().any(|m| m.contains("holds no text")), "{m:?}");

    let m = refused(slide(Node::new("Box").prop("color", "red".into())));
    assert!(
        m.iter().any(|m| m.contains("Box has no prop color")),
        "{m:?}"
    );

    let m = refused(slide(Node::new("Box").prop("display", "none".into())));
    assert!(m.iter().any(|m| m.contains("display: none")), "{m:?}");

    let m = refused(slide(shape("a").prop("width", "3em".into())));
    assert!(
        m.iter().any(|m| m.contains("width") && m.contains("3em")),
        "{m:?}"
    );

    let m = refused(slide(shape("a").prop("position", "sticky".into())));
    assert!(m.iter().any(|m| m.contains("sticky")), "{m:?}");

    let m = refused(slide(
        shape("a")
            .prop("position", "absolute".into())
            .prop("anchor", "nobody".into()),
    ));
    assert!(m.iter().any(|m| m.contains("anchor \"nobody\"")), "{m:?}");
}

#[test]
fn an_anchor_names_another_element_by_its_key() {
    let slide = Node::new("Slide")
        .prop("layout", "l".into())
        .child(shape("target").prop("width", "2cm".into()))
        .child(
            shape("badge")
                .prop("position", "absolute".into())
                .prop("inset", "0".into())
                .prop("anchor", "target".into()),
        );
    let built = build(&deck(&[], slide)).unwrap_or_else(|f| panic!("{f:?}"));
    let leaves = children(&built.layout.parts[0].root);
    assert_eq!(leaves[1].anchor.as_ref(), Some(&leaves[0].key));
}
