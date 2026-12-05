//! The residue merge: objects merged key by key, anything else replaced, `null` deleting
//! the value it lands on.

use std::collections::BTreeMap;

use typecore_registry::node::Prop;

/// `over` merged into `base`.
pub(crate) fn deep_merge(
    mut base: BTreeMap<String, Prop>,
    over: BTreeMap<String, Prop>,
) -> BTreeMap<String, Prop> {
    for (key, value) in over {
        match value {
            Prop::Null => {
                base.remove(&key);
            }
            Prop::Object(o) => match base.remove(&key) {
                Some(Prop::Object(b)) => {
                    base.insert(key, Prop::Object(deep_merge(b, o)));
                }
                _ => {
                    base.insert(key, Prop::Object(strip_nulls(o)));
                }
            },
            other => {
                base.insert(key, other);
            }
        }
    }
    base
}

/// `over` laid on `base` as one residue: objects merged key by key, anything else
/// replaced, and a `null` kept, so that merging the result equals merging `base` and then
/// `over`.
pub(crate) fn layer(
    mut base: BTreeMap<String, Prop>,
    over: BTreeMap<String, Prop>,
) -> BTreeMap<String, Prop> {
    for (key, value) in over {
        match (base.remove(&key), value) {
            (Some(Prop::Object(b)), Prop::Object(o)) => {
                base.insert(key, Prop::Object(layer(b, o)));
            }
            (_, v) => {
                base.insert(key, v);
            }
        }
    }
    base
}

/// `props` with every `null` an object holds taken out, at any depth; a list keeps its
/// items as they are, `null` among them.
pub(crate) fn strip_nulls(props: BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
    props
        .into_iter()
        .filter(|(_, v)| *v != Prop::Null)
        .map(|(k, v)| (k, strip(v)))
        .collect()
}

fn strip(value: Prop) -> Prop {
    match value {
        Prop::Object(o) => Prop::Object(strip_nulls(o)),
        Prop::List(items) => Prop::List(items.into_iter().map(strip).collect()),
        other => other,
    }
}

/// The residue that turns `base` into `target`: the keys whose values differ, objects
/// compared key by key, and `null` for a key `target` lacks.
pub(crate) fn residue(
    base: &BTreeMap<String, Prop>,
    target: &BTreeMap<String, Prop>,
) -> BTreeMap<String, Prop> {
    let mut out = BTreeMap::new();
    for (key, value) in target {
        match (base.get(key), value) {
            (Some(b), v) if b == v => {}
            (Some(Prop::Object(b)), Prop::Object(t)) => {
                let inner = residue(b, t);
                // An empty object here would read as "no change", which is what it is.
                if !inner.is_empty() {
                    out.insert(key.clone(), Prop::Object(inner));
                }
            }
            _ => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    for key in base.keys() {
        if !target.contains_key(key) {
            out.insert(key.clone(), Prop::Null);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::node::object;

    fn props(p: Prop) -> BTreeMap<String, Prop> {
        match p {
            Prop::Object(o) => o,
            _ => unreachable!(),
        }
    }

    #[test]
    fn objects_merge_key_by_key_and_null_deletes() {
        let base = props(object([
            (
                "a",
                object([("x", Prop::Number(1.0)), ("y", Prop::Number(2.0))]),
            ),
            ("b", Prop::Bool(true)),
            ("c", Prop::List(vec![Prop::Number(1.0)])),
        ]));
        let over = props(object([
            ("a", object([("y", Prop::Null), ("z", Prop::Number(3.0))])),
            ("b", Prop::Null),
            ("c", Prop::List(vec![Prop::Number(2.0)])),
        ]));
        assert_eq!(
            deep_merge(base, over),
            props(object([
                (
                    "a",
                    object([("x", Prop::Number(1.0)), ("z", Prop::Number(3.0))])
                ),
                ("c", Prop::List(vec![Prop::Number(2.0)])),
            ]))
        );
    }

    #[test]
    fn a_null_where_nothing_stands_leaves_nothing() {
        let over = props(object([("a", object([("y", Prop::Null)]))]));
        assert_eq!(
            deep_merge(BTreeMap::new(), over),
            props(object([("a", object([]))]))
        );
    }

    #[test]
    fn the_residue_merged_over_its_base_gives_the_target() {
        let base = props(object([
            (
                "a",
                object([("x", Prop::Number(1.0)), ("y", Prop::Number(2.0))]),
            ),
            ("b", Prop::Bool(true)),
        ]));
        let target = props(object([
            (
                "a",
                object([("x", Prop::Number(1.0)), ("z", Prop::Number(3.0))]),
            ),
            ("d", Prop::String("new".into())),
        ]));
        let r = residue(&base, &target);
        assert_eq!(
            r,
            props(object([
                ("a", object([("y", Prop::Null), ("z", Prop::Number(3.0))])),
                ("b", Prop::Null),
                ("d", Prop::String("new".into())),
            ]))
        );
        assert_eq!(deep_merge(base, r), target);
    }
}
