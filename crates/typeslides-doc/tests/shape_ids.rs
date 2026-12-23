//! Shape numbers (`p:cNvPr@id`): a shape that states its number keeps it, and every other
//! shape takes the number its provenance gives, moved on when a stated number has it.

use crate::common;

use common::{n, theme};
use typecore_doc::Files;
use typecore_registry::{Child, Node, object};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

fn deck(shapes: Vec<Node>) -> Node {
    let master = Node::new("Master")
        .prop("id", "plain".into())
        .child(theme())
        .child(
            Node::new("Layout")
                .prop("id", "blank".into())
                .prop("type", "blank".into()),
        );
    let mut slide = Node::new("Slide")
        .keyed("one")
        .prop("layout", "blank".into());
    slide.children = shapes.into_iter().map(Child::from).collect();
    Node::new("Presentation").child(master).child(slide)
}

/// The shape numbers of the slide's shapes in tree order, after the tree's own.
fn shape_ids(shapes: Vec<Node>) -> Vec<u32> {
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck(shapes),
        &Files::default(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let xml = typecore_ooxml::write_fragment(&built.deck.slides[0].slide, "p:sld");
    xml.split(r#"<p:cNvPr id=""#)
        .skip(2)
        .filter_map(|s| s.split('"').next()?.parse().ok())
        .collect()
}

fn automatic(key: &str) -> Node {
    Node::new("Shape").keyed(key)
}

fn stated(key: &str, id: u32) -> Node {
    Node::new("Shape").keyed(key).prop(
        "nvSpPr",
        object([("cNvPr", object([("id", n(f64::from(id)))]))]),
    )
}

#[test]
fn a_number_a_later_shape_states_is_not_given_to_an_earlier_one() {
    let alone = shape_ids(vec![automatic("a")]);
    let [given] = alone[..] else {
        panic!("{alone:?}")
    };
    assert!((2..=0x7fff_ffff).contains(&given), "{given}");
    // The same shape keeps its number when others come and go.
    assert_eq!(
        shape_ids(vec![automatic("a"), automatic("c")])[0],
        given,
        "the number follows the shape's provenance"
    );
    let both = shape_ids(vec![automatic("a"), stated("b", given)]);
    assert_eq!(both[1], given, "a stated number is kept");
    assert_ne!(both[0], given, "{both:?}");
    let next = if given == 0x7fff_ffff { 2 } else { given + 1 };
    assert_eq!(both[0], next, "moved to the next free number");
}
