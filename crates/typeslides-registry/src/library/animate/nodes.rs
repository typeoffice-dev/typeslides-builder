//! Building and reading the time nodes of a slide's timing as props.

use super::super::{num, obj};
use typecore_registry::node::Prop;

/// Numbers the time node `value` (a `cTn`'s props) and every one inside it, outer first, in
/// document order, as PowerPoint numbers them; `next` gives the numbers.
fn number_ctn(value: &mut Prop, next: &mut impl FnMut() -> f64) {
    match value {
        Prop::Object(o) => {
            o.insert("id".to_string(), num(next()));
            for (k, v) in o.iter_mut() {
                if k != "id" {
                    number_nodes(v, next);
                }
            }
        }
        Prop::List(items) => items.iter_mut().for_each(|v| number_ctn(v, next)),
        _ => {}
    }
}

/// Numbers every time node under `value` (each `cTn` object).
pub(crate) fn number_nodes(value: &mut Prop, next: &mut impl FnMut() -> f64) {
    match value {
        Prop::Object(o) => {
            for (k, v) in o.iter_mut() {
                if k == "cTn" {
                    number_ctn(v, next);
                } else {
                    number_nodes(v, next);
                }
            }
        }
        Prop::List(items) => items.iter_mut().for_each(|v| number_nodes(v, next)),
        _ => {}
    }
}

pub(super) fn delay_cond(delay: Prop) -> Prop {
    obj([("cond", obj([("delay", delay)]))])
}

/// The value at `path`, stepping into a list that holds one element as the element: the
/// import writes a field that may repeat as a list even when it holds one.
pub(super) fn at<'p>(value: &'p Prop, path: &[&str]) -> Option<&'p Prop> {
    path.iter().try_fold(value, |v, k| match one(v) {
        Prop::Object(o) => o.get(*k),
        _ => None,
    })
}

pub(super) fn one(value: &Prop) -> &Prop {
    match value {
        Prop::List(items) if items.len() == 1 => &items[0],
        other => other,
    }
}

/// A field that holds one element or a list of them.
pub(super) fn list(value: &Prop) -> Vec<&Prop> {
    match value {
        Prop::List(items) => items.iter().collect(),
        one => vec![one],
    }
}

pub(super) fn number(value: Option<&Prop>) -> Option<f64> {
    match value? {
        Prop::Number(n) => Some(*n),
        Prop::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// The time nodes of a time node list, each with the kind of the element that holds it: the
/// list of choices a list of several kinds is read as, or the items of its one kind.
pub(super) fn children(list: &Prop) -> Option<Vec<(&str, &Prop)>> {
    let Prop::Object(kinds) = one(list) else {
        return None;
    };
    if let Some(choices) = kinds.get("choice") {
        if kinds.len() != 1 {
            return None;
        }
        return self::list(choices)
            .into_iter()
            .map(|choice| match one(choice) {
                Prop::Object(o) if o.len() == 1 => {
                    o.iter().next().map(|(kind, v)| (kind.as_str(), v))
                }
                _ => None,
            })
            .collect();
    }
    let [(kind, items)] = kinds.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    Some(
        self::list(items)
            .into_iter()
            .map(|item| (kind.as_str(), item))
            .collect(),
    )
}

/// The `cTn` of a time node: a container's own, or the one of a behaviour.
pub(super) fn ctn_of(node: &Prop) -> Option<&Prop> {
    at(node, &["cTn"])
        .or_else(|| at(node, &["cBhvr", "cTn"]))
        .or_else(|| at(node, &["cMediaNode", "cTn"]))
}

/// A percent in thousandths, the unit the file states it in: a number is in that unit, a text
/// carries its own.
pub(super) fn thousandths(value: &Prop) -> Option<f64> {
    match one(value) {
        Prop::Number(n) => Some(*n),
        Prop::String(s) => {
            let percent: f64 = s.trim().strip_suffix('%')?.trim_end().parse().ok()?;
            percent
                .is_finite()
                .then(|| (percent * 1000.0).round_ties_even())
        }
        _ => None,
    }
}

/// A field that may repeat, of `values`: the value where there is one, else the list.
pub(super) fn repeated(mut values: Vec<Prop>) -> Prop {
    match values.len() {
        1 => values.remove(0),
        _ => Prop::List(values),
    }
}
