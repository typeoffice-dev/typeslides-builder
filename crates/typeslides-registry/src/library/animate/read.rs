//! The effects that write a slide's timing, read back from it: R9
//! (`docs/design/import-restructuring.md`).

use std::collections::BTreeMap;

use super::super::{js, node, num, obj, text};
use super::effect::{Entry, KEPT, Start};
use super::nodes::{at, children, list, number, one, thousandths};
use super::play::Play;
use super::presets::{FROM, PRESETS};
use typecore_registry::node::{Node, Prop};

/// The effects that write `timing` (a slide's `p:timing` as props), read back from its
/// sequences: the main one, then each one a click on a shape plays. `None` when it has a form
/// `Animate` does not write; a reading is only a candidate, which the expansion proves.
pub(crate) fn effects_of(timing: &Prop) -> Option<Vec<Node>> {
    let root = at(timing, &["tnLst", "par", "cTn"])?;
    let mut out = Vec::new();
    for (kind, sequence) in children(at(root, &["childTnLst"])?)? {
        if kind != "seq" {
            return None;
        }
        let ctn = at(sequence, &["cTn"])?;
        let trigger = match at(ctn, &["nodeType"])? {
            Prop::String(s) if s == "mainSeq" => None,
            Prop::String(s) if s == "interactiveSeq" => {
                let pressed = ["stCondLst", "cond", "tgtEl", "spTgt", "spid"];
                Some(js::string(at(ctn, &pressed)?))
            }
            _ => return None,
        };
        for step in list(at(ctn, &["childTnLst", "par"])?) {
            for group in list(at(step, &["cTn", "childTnLst", "par"])?) {
                for effect in list(at(group, &["cTn", "childTnLst", "par"])?) {
                    out.push(read_effect(at(effect, &["cTn"])?, trigger.as_deref())?);
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// One effect's time node as the effect component that writes it, or as a `Kept` where no
/// component does. `None` when it is no effect of a sequence or points at another time node
/// by number.
fn read_effect(ctn: &Prop, trigger: Option<&str>) -> Option<Node> {
    let start = Start::of_node(ctn)?;
    let own = own_node(ctn)?;
    let mut call = preset_call(ctn)
        .filter(|call| Entry::of(call).is_ok_and(|entry| same(&Prop::Object(entry.ctn), &own)))
        .unwrap_or_else(|| {
            let effect = obj([("cTn", own.clone())]);
            let props = BTreeMap::from([("effect".to_string(), effect)]);
            node(KEPT, props, Vec::new())
        });
    if start != Start::OnClick {
        call.props.insert("start".to_string(), text(start.name()));
    }
    if let Some(shape) = trigger {
        call.props.insert("trigger".to_string(), text(shape));
    }
    Some(call)
}

/// The call of the effect component whose preset `ctn` states, without its start.
fn preset_call(ctn: &Prop) -> Option<Node> {
    let id = number(at(ctn, &["presetId"]))?;
    let Prop::String(class) = at(ctn, &["presetClass"])? else {
        return None;
    };
    let subtype = number(at(ctn, &["presetSubtype"])).unwrap_or(0.0);
    let preset = PRESETS
        .iter()
        .find(|p| p.id == id && p.class == class && p.subtype.is_none_or(|s| s == subtype))?;
    let mut props = BTreeMap::new();
    let nodes = at(ctn, &["childTnLst"])?;
    props.insert("target".to_string(), text(&first_target(nodes)?));
    if preset.subtype.is_none() {
        let (from, _) = FROM.iter().find(|(_, s)| *s == subtype)?;
        if *from != "bottom" {
            props.insert("from".to_string(), text(from));
        }
    }
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    if delay != 0.0 {
        props.insert("delay".to_string(), num(delay / 1000.0));
    }
    if let Some(d) = played(nodes)
        && d != preset.duration
    {
        props.insert("duration".to_string(), num(d / 1000.0));
    }
    Play::read(ctn).put(&mut props);
    Some(node(preset.name, props, Vec::new()))
}

/// How long one pass of an effect plays, in milliseconds: its animating behaviours' own
/// duration; a visibility set lasts 1 ms.
fn played(nodes: &Prop) -> Option<f64> {
    children(nodes)?
        .into_iter()
        .filter(|(kind, _)| *kind != "set")
        .filter_map(|(_, behaviour)| number(at(behaviour, &["cBhvr", "cTn", "dur"])))
        .reduce(f64::max)
}

/// An effect's time node as `Animate` holds it: without its number, start and build group.
/// `None` when it points at another time node by number.
fn own_node(ctn: &Prop) -> Option<Prop> {
    let Prop::Object(o) = one(ctn) else {
        return None;
    };
    if refers_to_node(ctn) {
        return None;
    }
    let mut own = o.clone();
    for k in ["id", "nodeType", "grpId"] {
        own.remove(k);
    }
    let mut own = Prop::Object(own);
    unnumber(&mut own);
    Some(own)
}

/// Whether a time node under `value` is pointed at by number (`tn`).
fn refers_to_node(value: &Prop) -> bool {
    match value {
        Prop::Object(o) => o.iter().any(|(k, v)| k == "tn" || refers_to_node(v)),
        Prop::List(items) => items.iter().any(refers_to_node),
        _ => false,
    }
}

/// Takes the number out of every time node under `value`.
fn unnumber(value: &mut Prop) {
    match value {
        Prop::Object(o) => {
            for (k, v) in o.iter_mut() {
                if k == "cTn" {
                    strip_id(v);
                }
                unnumber(v);
            }
        }
        Prop::List(items) => items.iter_mut().for_each(unnumber),
        _ => {}
    }
}

fn strip_id(value: &mut Prop) {
    match value {
        Prop::Object(o) => {
            o.remove("id");
        }
        Prop::List(items) => items.iter_mut().for_each(strip_id),
        _ => {}
    }
}

/// The first shape a behaviour targets.
fn first_target(value: &Prop) -> Option<String> {
    match value {
        Prop::Object(o) => {
            if let Some(Prop::String(spid)) = at(value, &["spTgt", "spid"]) {
                return Some(spid.clone());
            }
            o.values().find_map(first_target)
        }
        Prop::List(items) => items.iter().find_map(first_target),
        _ => None,
    }
}

/// Whether two time nodes write the same: a field that may repeat is a list or its one
/// element, a time node list names its kinds or lists its choices, and a number may be stated
/// as text or as a percent.
fn same(a: &Prop, b: &Prop) -> bool {
    match (one(a), one(b)) {
        (Prop::Object(a), Prop::Object(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|((name, a), (other, b))| {
                    name == other
                        && match name.as_str() {
                            "childTnLst" | "subTnLst" => same_nodes(a, b),
                            _ => same(a, b),
                        }
                })
        }
        (Prop::List(a), Prop::List(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Prop::Number(n), stated @ Prop::String(_))
        | (stated @ Prop::String(_), Prop::Number(n)) => {
            number(Some(stated)).or_else(|| thousandths(stated)) == Some(*n)
        }
        (a, b) => a == b,
    }
}

fn same_nodes(a: &Prop, b: &Prop) -> bool {
    match (children(a), children(b)) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(&b)
                    .all(|((kind, a), (other, b))| kind == other && same(a, b))
        }
        _ => same(a, b),
    }
}
