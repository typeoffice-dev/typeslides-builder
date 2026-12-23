//! Building and reading the time nodes of a slide's timing as props.

use std::collections::BTreeMap;

use super::super::{num, obj, text};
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

/// A `cTn` that plays for `duration` milliseconds and holds its end.
fn held(duration: f64) -> BTreeMap<String, Prop> {
    BTreeMap::from([
        ("dur".to_string(), num(duration)),
        ("fill".to_string(), text("hold")),
    ])
}

fn attribute(name: &str) -> Prop {
    obj([("attrName", Prop::List(vec![text(name)]))])
}

/// A behaviour that sets the target's visibility at `delay`.
pub(super) fn visibility(target: &Prop, value: &str, delay: f64) -> Prop {
    let mut ctn = held(1.0);
    ctn.insert("stCondLst".to_string(), delay_cond(num(delay)));
    obj([(
        "set",
        obj([
            (
                "cBhvr",
                obj([
                    ("cTn", Prop::Object(ctn)),
                    ("tgtEl", target.clone()),
                    ("attrNameLst", attribute("style.visibility")),
                ]),
            ),
            ("to", str_val(value)),
        ]),
    )])
}

pub(super) fn str_val(v: &str) -> Prop {
    obj([("strVal", obj([("val", text(v))]))])
}

/// A behaviour that shows the target through `filter` as it enters or leaves.
pub(super) fn filter(target: &Prop, transition: &str, filter: &str, duration: f64) -> Prop {
    obj([(
        "animEffect",
        obj([
            ("transition", text(transition)),
            ("filter", text(filter)),
            (
                "cBhvr",
                obj([
                    ("cTn", obj([("dur", num(duration))])),
                    ("tgtEl", target.clone()),
                ]),
            ),
        ]),
    )])
}

/// A behaviour that moves the attribute `attr` from a value to a value.
pub(super) fn anim(
    target: &Prop,
    attr: &str,
    duration: f64,
    additive: bool,
    [from, to]: [Prop; 2],
) -> Prop {
    let mut c_bhvr = BTreeMap::new();
    if additive {
        c_bhvr.insert("additive".to_string(), text("base"));
    }
    c_bhvr.insert("cTn".to_string(), Prop::Object(held(duration)));
    c_bhvr.insert("tgtEl".to_string(), target.clone());
    c_bhvr.insert("attrNameLst".to_string(), attribute(attr));
    obj([(
        "anim",
        obj([
            ("calcmode", text("lin")),
            ("valueType", text("num")),
            ("cBhvr", Prop::Object(c_bhvr)),
            (
                "tavLst",
                obj([(
                    "tav",
                    Prop::List(vec![
                        obj([("tm", num(0.0)), ("val", from)]),
                        obj([("tm", num(100_000.0)), ("val", to)]),
                    ]),
                )]),
            ),
        ]),
    )])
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
