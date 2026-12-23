//! Nodes of one library expansion all stand at the call's element path and source, so the
//! writer tells them apart by where they are written: two of them stating one key are
//! `key-duplicate`, placed at the call.

use crate::common;

use common::{frame, theme};
use typecore_doc::Files;
use typecore_registry::{Code, Diagnostic, ElementPath, Node, PathStep, Source, object};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// Where the call was written, and the element path the evaluation gave it.
fn call_site() -> (Source, Vec<Source>, ElementPath) {
    let source = Source {
        file: "slides/results.tsx".into(),
        line: 12,
        column: 7,
        end_line: 12,
        end_column: 40,
    };
    let caller = Source {
        file: "slides/results.tsx".into(),
        line: 30,
        column: 5,
        end_line: 30,
        end_column: 22,
    };
    let path = ElementPath(vec![
        PathStep::new("Presentation", None, 0),
        PathStep::new("Slide", Some("results".into()), 0),
        PathStep::new("Cluster", Some("cluster".into()), 0),
    ]);
    (source, vec![caller], path)
}

/// A shape an expansion wrote, standing where its call was written.
fn expanded_shape(key: &str) -> Node {
    let (source, call_stack, path) = call_site();
    let mut node = Node::new("Shape")
        .keyed(key)
        .prop("spPr", frame("1cm", "1cm", "2cm", "1cm"));
    node.source = Some(source);
    node.call_stack = call_stack;
    node.path = path;
    node
}

/// A deck whose one slide holds `shapes` in a group, which no Box lays out.
fn deck_with(shapes: Vec<Node>) -> Node {
    let master = Node::new("Master")
        .prop("id", "main".into())
        .child(theme())
        .child(
            Node::new("Layout")
                .prop("id", "blank".into())
                .prop("type", "blank".into())
                .prop("cSld", object([("name", "Blank".into())])),
        );
    let group = shapes
        .into_iter()
        .fold(Node::new("Group").keyed("cluster"), Node::child);
    let slide = Node::new("Slide")
        .keyed("results")
        .prop("layout", "blank".into())
        .child(group);
    Node::new("Presentation")
        .prop(
            "sldSz",
            object([("cx", "33.867cm".into()), ("cy", "19.05cm".into())]),
        )
        .child(master)
        .child(slide)
}

fn findings(deck: &Node) -> Vec<Diagnostic> {
    match build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        deck,
        &Files::default(),
    ) {
        Ok(built) => built.diagnostics,
        Err(found) => found,
    }
}

#[test]
fn two_nodes_of_one_expansion_with_one_key_are_one_key_duplicate_at_the_call() {
    let found: Vec<Diagnostic> = findings(&deck_with(vec![
        expanded_shape("node"),
        expanded_shape("node"),
    ]))
    .into_iter()
    .filter(|d| d.code == Code::KeyDuplicate)
    .collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    let (source, call_stack, _) = call_site();
    assert_eq!(found[0].actual.as_deref(), Some("node"));
    assert_eq!(found[0].source.as_ref(), Some(&source));
    assert_eq!(found[0].call_stack, call_stack);
}

#[test]
fn nodes_of_one_expansion_with_distinct_keys_are_no_duplicate() {
    let found: Vec<Diagnostic> = findings(&deck_with(vec![
        expanded_shape("node.0"),
        expanded_shape("node.1"),
    ]))
    .into_iter()
    .filter(|d| d.code == Code::KeyDuplicate)
    .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_shape_registering_its_id_once_is_no_duplicate_of_itself() {
    let found: Vec<Diagnostic> = findings(&deck_with(vec![expanded_shape("node")]))
        .into_iter()
        .filter(|d| d.code == Code::KeyDuplicate)
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}
