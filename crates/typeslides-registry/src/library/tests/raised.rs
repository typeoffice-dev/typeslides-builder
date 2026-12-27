//! What raising a node reads: its own props alone, unless they let a library call stand for it.

use super::*;

/// How many nodes `registry` reads to find that no call stands for `node`.
fn read(registry: &Registry, node: &Node) -> usize {
    NODES_NORMALISED.with(|n| n.set(0));
    assert_eq!(registry.raise(node), None);
    NODES_NORMALISED.with(|n| n.get())
}

#[test]
fn a_node_no_call_may_stand_for_is_judged_by_its_own_props() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let of = |component: &str, props: Prop, lines: usize| {
        let words = (0..lines).map(|i| Child::Text(format!("Line {i}")));
        let lines = words.map(|w| Child::from(call("P", object([]), vec![w])));
        call(component, props, lines.collect())
    };
    for lines in [2, 200] {
        let ellipse = object([("geometry", s("ellipse"))]);
        assert_eq!(read(&registry, &of("Shape", ellipse, lines)), 1);
        assert_eq!(read(&registry, &of("GraphicFrame", object([]), lines)), 1);
        assert_eq!(read(&registry, &of("Chart", object([]), lines)), 1);
        // No library call expands to a group.
        assert_eq!(read(&registry, &of("Group", object([]), lines)), 0);
    }
}
