//! The effects that write a slide's timing, read back from it: R9
//! (`docs/design/import-restructuring.md`).

use std::collections::BTreeMap;

use super::super::{js, node, num, obj, text};
use super::divide::{ShapeText, TOGETHER, divide, target, widened};
use super::effect::{Entry, KEPT, Start};
use super::nodes::{at, children, list, number, one, thousandths};
use super::own::{Own, turn};
use super::parts::Parts;
use super::play::Play;
use super::presets::PRESETS;
use super::trigger::Trigger;
use typecore_registry::node::{Node, Prop};

/// Answers the text of the shape of a key, `None` for a shape that takes none.
pub(crate) type Texts<'t> = dyn FnMut(&str) -> Option<ShapeText> + 't;

/// One effect as a sequence of the timing plays it.
struct Played<'p> {
    ctn: &'p Prop,
    start: Start,
    /// What starts the sequence, `None` in the main one.
    trigger: Option<Trigger>,
}

/// The effects that write `timing` (a slide's `p:timing` as props), read back from its
/// sequences: the main one, then each one a trigger plays. The effects on the parts of
/// one shape's text are read as the one effect that plays by them where it writes them all.
/// `None` when the timing has a form `Animate` does not write; a reading is only a candidate,
/// which the expansion proves.
pub(crate) fn effects_of(timing: &Prop, texts: &mut Texts<'_>) -> Option<Vec<Node>> {
    let root = at(timing, &["tnLst", "par", "cTn"])?;
    let mut out = Vec::new();
    for (kind, sequence) in children(at(root, &["childTnLst"])?)? {
        if kind != "seq" {
            return None;
        }
        let played = played_by(at(sequence, &["cTn"])?)?;
        let mut rest = &played[..];
        while let Some(first) = rest.first() {
            let parts = parts_of_one_text(rest);
            match one_build(timing, &rest[..parts], texts) {
                Some(call) => {
                    out.push(call);
                    rest = &rest[parts..];
                }
                None => {
                    out.push(read_effect(first)?);
                    rest = &rest[1..];
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Whether the first step of the time node list `nodes` (`p:tnLst`) states its kind, as every step
/// and group does in a presentation PowerPoint opened in the binary format.
pub(crate) fn states_kinds(nodes: &Prop) -> bool {
    at(nodes, &["par", "cTn", "childTnLst"])
        .and_then(children)
        .and_then(|sequences| sequences.first().map(|(_, sequence)| *sequence))
        .and_then(|sequence| at(sequence, &["cTn", "childTnLst", "par"]))
        .and_then(|steps| list(steps).first().copied())
        .and_then(|step| at(step, &["cTn", "nodeType"]))
        .is_some()
}

/// The effects of the sequence `ctn`, in the order they play.
fn played_by(ctn: &Prop) -> Option<Vec<Played<'_>>> {
    let trigger = match at(ctn, &["nodeType"])? {
        Prop::String(s) if s == "mainSeq" => None,
        Prop::String(s) if s == "interactiveSeq" => Some(Trigger::of_sequence(ctn)?),
        _ => return None,
    };
    let mut out = Vec::new();
    for step in list(at(ctn, &["childTnLst", "par"])?) {
        for group in list(at(step, &["cTn", "childTnLst", "par"])?) {
            for effect in list(at(group, &["cTn", "childTnLst", "par"])?) {
                let ctn = at(effect, &["cTn"])?;
                out.push(Played {
                    ctn,
                    start: Start::of_node(ctn)?,
                    trigger: trigger.clone(),
                });
            }
        }
    }
    Some(out)
}

/// One effect's time node as the effect component that writes it, or as a `Kept` where no
/// component does. `None` when it is no effect of a sequence or points at another time node
/// by number.
fn read_effect(effect: &Played<'_>) -> Option<Node> {
    let own = own_node(effect.ctn)?;
    let call = preset_call(&own)
        .filter(|call| {
            Entry::of(call).is_ok_and(|entry| {
                entry.paragraphs.is_none() && same(&Prop::Object(entry.ctn), &own)
            })
        })
        .unwrap_or_else(|| {
            let effect = obj([("cTn", own.clone())]);
            let props = BTreeMap::from([("effect".to_string(), effect)]);
            node(KEPT, props, Vec::new())
        });
    Some(placed(call, effect))
}

/// `call` started as `effect` starts, in the sequence it plays in.
fn placed(mut call: Node, effect: &Played<'_>) -> Node {
    if effect.start != Start::OnClick {
        call.props
            .insert("start".to_string(), text(effect.start.name()));
    }
    if let Some(trigger) = &effect.trigger {
        call.props.insert("trigger".to_string(), trigger.prop());
    }
    call
}

/// How many of the first of `effects` play on the parts of one shape's text as one build: 0 where
/// the first is on no part.
fn parts_of_one_text(effects: &[Played<'_>]) -> usize {
    let part = |effect: &Played<'_>| {
        let target = target(effect.ctn)?;
        let group = number(at(effect.ctn, &["grpId"]))?;
        (target.background || target.paragraphs.is_some()).then_some((target.shape, group))
    };
    let Some(first) = effects.first().and_then(part) else {
        return 0;
    };
    effects
        .iter()
        .take_while(|effect| part(effect).as_ref() == Some(&first))
        .count()
}

/// The one effect that plays by paragraph and writes `effects`, the parts of one shape's text;
/// `None` where none does.
fn one_build(timing: &Prop, effects: &[Played<'_>], texts: &mut Texts<'_>) -> Option<Node> {
    let first = effects.first()?;
    let nodes: Vec<Prop> = effects
        .iter()
        .map(|effect| own_node(effect.ctn))
        .collect::<Option<_>>()?;
    let call = preset_call(&widened(nodes.first()?))?;
    let delay = |ctn: &Prop| number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    let together = together_of(timing, first.ctn);
    // Parts that all start with the first stand a gap apart, the smallest step between them.
    let step = nodes
        .iter()
        .map(|ctn| delay(ctn) - delay(&nodes[0]))
        .filter(|step| *step > 0.0)
        .reduce(f64::min);
    [None, Some(step.unwrap_or(0.0))]
        .into_iter()
        .map(|gap| {
            let mut call = placed(call.clone(), first);
            call.props.insert("build".to_string(), text("paragraph"));
            if let Some(gap) = gap {
                call.props.insert("gap".to_string(), num(gap / 1000.0));
            }
            call
        })
        .find(|call| {
            let Some(parts) = Entry::of(call).ok().and_then(|e| divide(e, texts).ok()) else {
                return false;
            };
            parts.len() == effects.len()
                && parts.into_iter().zip(effects).zip(&nodes).all(
                    |((mut part, effect), written)| {
                        part.start == effect.start
                            && part.ctn.remove(TOGETHER) == together
                            && same(&Prop::Object(part.ctn), written)
                    },
                )
        })
}

/// How the build list of `timing` says the parts of the text start that the effect `ctn` is one
/// of; `None` where it says nothing.
fn together_of(timing: &Prop, ctn: &Prop) -> Option<Prop> {
    let shape = target(ctn)?.shape;
    let group = number(at(ctn, &["grpId"]))?;
    let listed = at(timing, &["bldLst"])?;
    let entries: Vec<&Prop> = match at(listed, &["choice"]) {
        Some(choices) => list(choices)
            .into_iter()
            .filter_map(|choice| at(choice, &["bldP"]))
            .collect(),
        None => at(listed, &["bldP"]).map(list).unwrap_or_default(),
    };
    entries
        .into_iter()
        .find(|entry| {
            at(entry, &["spid"]).map(js::string) == Some(shape.clone())
                && number(at(entry, &["grpId"])) == Some(group)
        })
        .and_then(|entry| at(entry, &["build"]))
        .cloned()
}

/// The call of the effect component whose preset `ctn` states, without its start.
fn preset_call(ctn: &Prop) -> Option<Node> {
    let id = number(at(ctn, &["presetId"]))?;
    let Prop::String(class) = at(ctn, &["presetClass"])? else {
        return None;
    };
    let subtype = number(at(ctn, &["presetSubtype"])).unwrap_or(0.0);
    let preset = PRESETS.iter().find(|p| p.writes(class, id, subtype))?;
    let nodes = at(ctn, &["childTnLst"])?;
    let mut props = BTreeMap::from([("target".to_string(), text(&target(nodes)?.shape))]);
    Own::read(preset.takes, ctn)?.put(&mut props);
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    if delay != 0.0 {
        props.insert("delay".to_string(), num(delay / 1000.0));
    }
    let duration = played(nodes).or(preset.duration);
    if duration != preset.duration
        && let Some(duration) = duration
    {
        props.insert("duration".to_string(), num(duration / 1000.0));
    }
    Play::read(ctn).put(preset.eased, &mut props);
    if let Prop::Object(ctn) = one(ctn)
        && let Some(parts) = Parts::read(ctn)
    {
        parts.put(duration.unwrap_or(0.0), &mut props);
    }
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
pub(super) fn unnumber(value: &mut Prop) {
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

/// Whether two time nodes write the same: a field that may repeat is a list or its one
/// element, a time node list names its kinds or lists its choices, and a number may be stated
/// as text, as a percent or as an angle.
pub(super) fn same(a: &Prop, b: &Prop) -> bool {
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
            let read = number(Some(stated)).or_else(|| thousandths(stated));
            read.or_else(|| turn(stated)) == Some(*n)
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
