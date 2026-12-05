//! A tree equals itself when a prop holds a `NaN`, as a SmartArt layout's rule factors do
//! (`fact={NaN}`).

use std::collections::BTreeMap;

use typecore_registry::{Node, Prop};

#[test]
fn a_nan_prop_equals_itself() {
    let nan = Prop::Number(f64::NAN);
    assert_eq!(nan, nan.clone());
    assert_eq!(nan, Prop::Number(-f64::NAN));
    assert_ne!(nan, Prop::Number(0.0));
    assert_ne!(nan, Prop::String("NaN".into()));
}

#[test]
fn numbers_equal_when_they_are_the_same_number() {
    assert_eq!(Prop::Number(2.5), Prop::Number(2.5));
    assert_ne!(Prop::Number(2.5), Prop::Number(3.5));
    assert_ne!(Prop::Number(f64::INFINITY), Prop::Number(f64::NEG_INFINITY));
    // `0` and `-0` write as different texts, so a tree that changes one to the other differs.
    assert_ne!(Prop::Number(0.0), Prop::Number(-0.0));
}

#[test]
fn a_tree_whose_props_hold_a_nan_equals_its_copy() {
    let nested = Prop::List(vec![
        Prop::Number(f64::NAN),
        Prop::Object(BTreeMap::from([(
            "max".to_string(),
            Prop::Number(f64::NAN),
        )])),
    ]);
    let tree = Node::new("Rule")
        .prop("fact", Prop::Number(f64::NAN))
        .prop("other", nested)
        .child(Node::new("Inner").prop("val", Prop::Number(f64::NAN)));
    assert_eq!(tree, tree.clone());

    let mut changed = tree.clone();
    changed.props.insert("fact".into(), Prop::Number(1.0));
    assert_ne!(tree, changed);
}
