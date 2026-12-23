//! One child of `Animate`: an effect component or a `Kept`, read from its call and written as
//! the time node PowerPoint writes for it.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::{anim, at, delay_cond, filter, str_val, visibility};
use super::play::Play;
use super::presets::{Behaviour, FROM, PRESETS, Preset, WIPE};
use typecore_registry::node::{Node, Prop};

/// The component that holds an imported effect no preset writes.
pub(super) const KEPT: &str = "Kept";

/// Whether `component` is an effect `Animate` takes as a child.
pub(crate) fn is_effect(component: &str) -> bool {
    component == KEPT || PRESETS.iter().any(|p| p.name == component)
}

/// When an effect starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Start {
    OnClick,
    WithPrevious,
    AfterPrevious,
}

impl Start {
    const ALL: [Start; 3] = [Start::OnClick, Start::WithPrevious, Start::AfterPrevious];

    pub fn name(self) -> &'static str {
        match self {
            Start::OnClick => "onClick",
            Start::WithPrevious => "withPrevious",
            Start::AfterPrevious => "afterPrevious",
        }
    }

    /// The `nodeType` of an effect that starts so.
    pub fn node_type(self) -> &'static str {
        match self {
            Start::OnClick => "clickEffect",
            Start::WithPrevious => "withEffect",
            Start::AfterPrevious => "afterEffect",
        }
    }

    /// What the call `n` states, a click where it states nothing.
    fn of(n: &Node) -> Result<Self, String> {
        match n.props.get("start") {
            None | Some(Prop::Null) => Ok(Start::OnClick),
            Some(stated) => Start::ALL
                .into_iter()
                .find(|s| matches!(stated, Prop::String(name) if name == s.name()))
                .ok_or_else(|| {
                    format!(
                        "start is onClick, withPrevious or afterPrevious, not {}",
                        js::string(stated)
                    )
                }),
        }
    }

    /// The start an effect's `nodeType` states; `None` for a node that is no effect.
    pub fn of_node(ctn: &Prop) -> Option<Self> {
        let Prop::String(node_type) = at(ctn, &["nodeType"])? else {
            return None;
        };
        Start::ALL.into_iter().find(|s| s.node_type() == node_type)
    }
}

/// One child of `Animate`: when it starts, the shape whose click starts its sequence, `None`
/// for the main sequence, and its time node without its number, start and build group.
pub(super) struct Entry {
    pub start: Start,
    pub trigger: Option<String>,
    pub ctn: BTreeMap<String, Prop>,
}

impl Entry {
    /// What the call `n`, a child of `Animate`, states.
    pub fn of(n: &Node) -> Result<Self, String> {
        let ctn = if n.component == KEPT {
            match n.props.get("effect").and_then(|e| at(e, &["cTn"])) {
                Some(Prop::Object(o)) => o.clone(),
                _ => return Err("Kept holds its effect's time node as effect: { cTn }".into()),
            }
        } else {
            let preset = PRESETS
                .iter()
                .find(|p| p.name == n.component)
                .ok_or("Animate holds effects only")?;
            preset_ctn(preset, n)?
        };
        Ok(Entry {
            start: Start::of(n)?,
            trigger: shape(n, "trigger")?,
            ctn,
        })
    }
}

/// The key of the shape the prop `name` names, `None` where it is not written.
fn shape(n: &Node, name: &str) -> Result<Option<String>, String> {
    match n.props.get(name) {
        None | Some(Prop::Null) => Ok(None),
        Some(Prop::String(key)) => Ok(Some(key.clone())),
        Some(other) => Err(format!(
            "{name} names a shape by its key, not {}",
            js::string(other)
        )),
    }
}

/// A prop that counts seconds, in whole milliseconds.
fn milliseconds(n: &Node, name: &str) -> Result<Option<f64>, String> {
    match n.props.get(name) {
        None | Some(Prop::Null) => Ok(None),
        Some(Prop::Number(s)) => Ok(Some(js::round(s * 1000.0))),
        Some(_) => Err(format!("an effect's {name} is a number of seconds")),
    }
}

fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The time node of an effect component's call.
fn preset_ctn(preset: &Preset, n: &Node) -> Result<BTreeMap<String, Prop>, String> {
    let key = shape(n, "target")?.ok_or("an effect names its target shape by key")?;
    let from = match n.props.get("from") {
        None | Some(Prop::Null) => "bottom",
        Some(Prop::String(s)) if FROM.iter().any(|(k, _)| k == s) => s.as_str(),
        Some(other) => {
            return Err(format!(
                "from is top, right, bottom or left, not {}",
                js::string(other)
            ));
        }
    };
    let duration = milliseconds(n, "duration")?.unwrap_or(preset.duration);
    let delay = milliseconds(n, "delay")?.unwrap_or(0.0);
    let subtype = preset.subtype.or_else(|| lookup(FROM, from)).unwrap_or(0.0);
    let target = obj([("spTgt", obj([("spid", text(&key))]))]);
    let behaviours = preset
        .behaviours
        .iter()
        .map(|b| behaviour(b, &target, from, duration))
        .collect();
    let mut ctn = BTreeMap::from([
        ("presetId".to_string(), num(preset.id)),
        ("presetClass".to_string(), text(preset.class)),
        ("presetSubtype".to_string(), num(subtype)),
        ("stCondLst".to_string(), delay_cond(num(delay))),
        (
            "childTnLst".to_string(),
            obj([("choice", Prop::List(behaviours))]),
        ),
    ]);
    Play::of(n)?.write(&mut ctn);
    Ok(ctn)
}

fn behaviour(b: &Behaviour, target: &Prop, from: &str, duration: f64) -> Prop {
    match *b {
        Behaviour::Show => visibility(target, "visible", 0.0),
        Behaviour::Hide => visibility(target, "hidden", (duration - 1.0).max(0.0)),
        Behaviour::Filter(transition, stated) => {
            let through = match stated {
                Some(f) => f.to_string(),
                None => format!("wipe({})", lookup(WIPE, from).unwrap_or("down")),
            };
            filter(target, transition, &through, duration)
        }
        Behaviour::Move(attr, start, end, additive) => anim(
            target,
            attr,
            duration,
            additive,
            [str_val(&start.resolve(from)), str_val(&end.resolve(from))],
        ),
        Behaviour::Grow(attr) => anim(
            target,
            attr,
            duration,
            false,
            [
                obj([("fltVal", obj([("val", num(0.0))]))]),
                str_val(&format!("#{attr}")),
            ],
        ),
    }
}
