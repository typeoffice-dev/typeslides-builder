//! Transitions as PowerPoint saves them (testing/powerpoint-probes/transitions, "Fallbacks").
//!
//! A `p14` transition, `p15:prstTrans` or `p159:morph` goes in an `mc:AlternateContent` whose
//! `mc:Choice` requires the transition's namespace and whose `mc:Fallback` holds the
//! `p:transition` PowerPoint writes in its place: the same transition with a fade for the
//! extension and no `p14:dur`. A standard transition with `p14:dur` goes in one whose choice
//! requires `p14` and whose fallback is the transition without `p14:dur`. In both, PowerPoint
//! sets `spd` from `p14:dur`, leaves out a duration that is its speed's own and leaves out
//! `spd="fast"`, the default. A `p14` transition to the left or to the right states which
//! ([`SIDES`]).
//!
//! The writer turns a part's `transition` prop into that form, and the reader turns alternate
//! content of exactly that form back into the prop, so a deck reads the same whichever form it
//! holds.

use std::collections::BTreeMap;

use typecore_ooxml::{Bound, FieldKind, TypeBinding};
use typeslides_model::schema::p;

use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::write::{
    ALTERNATE_CONTENT, CHOICE, FALLBACK, Target, prop_name, prop_names,
};

/// The namespaces whose transitions PowerPoint saves in alternate content.
const EXTENSIONS: [&str; 3] = ["p14", "p15", "p159"];

/// The prop of `p:transition`'s `p14:dur`.
const DURATION: &str = "dur";

/// The prop of `p:transition`'s `spd`.
const SPEED: &str = "spd";

/// Each speed with the longest duration PowerPoint gives it, in milliseconds, which is also
/// the duration it stands for: a longer duration than the last is slow.
const SPEEDS: [(&str, u64); 3] = [("fast", 500), ("med", 750), ("slow", 1000)];

/// The speed `p:transition` takes when it states none.
const DEFAULT_SPEED: &str = "fast";

/// The presets of `p15:prstTrans` PowerPoint keeps. It saves another preset as a fade and asks
/// to repair a deck whose `p15:prstTrans` has no preset.
pub(crate) const PRESETS: [&str; 12] = [
    "fallOver",
    "drape",
    "curtains",
    "wind",
    "prestige",
    "fracture",
    "crush",
    "peelOff",
    "pageCurlDouble",
    "pageCurlSingle",
    "airplane",
    "origami",
];

/// The `p14` transitions that go to the left or to the right, by their props, each with the side it
/// takes when a deck states none: the one the playback draws. PowerPoint 16.114 asks to repair a
/// file that leaves the side out, unlike the options of the other `p14` transitions
/// (`testing/powerpoint-probes/transitions`, 「Results」).
const SIDES: [(&str, &str); 5] = [
    ("switch", "r"),
    ("flip", "r"),
    ("ferris", "l"),
    ("gallery", "l"),
    ("conveyor", "l"),
];

/// The side the transition of the prop `name` takes when a deck states none.
pub(crate) fn usual_side(name: &str) -> Option<&'static str> {
    SIDES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, side)| *side)
}

/// The prop of a part of type `ty` that holds its `p:transition`.
pub(crate) fn field(ty: &TypeBinding) -> Option<String> {
    ty.fields
        .iter()
        .find(|f| {
            f.kind == FieldKind::Child
                && f.element.is_some_and(|e| e().ct == "p:CT_SlideTransition")
        })
        .map(|f| prop_name(f.field))
}

/// The prop of the extension transition `transition` names and its namespace prefix, if it
/// names one.
fn extension(transition: &BTreeMap<String, Prop>) -> Option<(&String, &'static str)> {
    let ty = <p::SlideTransition as Bound>::binding();
    let names = prop_names(&ty);
    transition.keys().find_map(|key| {
        let (_, Target::Variant(i, j)) = names.iter().find(|(n, _)| n == key)? else {
            return None;
        };
        let xml = ty.fields[*i].choice?().variants[*j].xml;
        let prefix = xml.split_once(':')?.0;
        EXTENSIONS.contains(&prefix).then_some((key, prefix))
    })
}

/// A `p14:dur` prop in milliseconds.
fn milliseconds(value: &Prop) -> Option<u64> {
    match value {
        Prop::String(s) => s.trim().parse().ok(),
        Prop::Number(n) if *n >= 0.0 && n.fract() == 0.0 => Some(*n as u64),
        _ => None,
    }
}

/// `transition` with the speed PowerPoint sets from its duration, without a duration that is
/// its speed's own and without the default speed.
fn normalized(transition: &BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
    let mut out = transition.clone();
    if let Some(ms) = out.get(DURATION).and_then(milliseconds) {
        let (speed, own) = SPEEDS
            .iter()
            .find(|(_, longest)| ms <= *longest)
            .unwrap_or(&SPEEDS[SPEEDS.len() - 1]);
        out.insert(SPEED.into(), Prop::String((*speed).into()));
        if ms == *own {
            out.remove(DURATION);
        }
    }
    if out.get(SPEED) == Some(&Prop::String(DEFAULT_SPEED.into())) {
        out.remove(SPEED);
    }
    out
}

/// Gives `transition` the side PowerPoint does not open the file without, where it states none.
fn state_side(transition: &mut BTreeMap<String, Prop>) {
    for (name, side) in SIDES {
        let Some(kind) = transition.get_mut(name) else {
            continue;
        };
        if *kind == Prop::Bool(true) {
            *kind = Prop::Object(BTreeMap::new());
        }
        if let Prop::Object(options) = kind {
            let stated = || Prop::String(side.into());
            options.entry("dir".into()).or_insert_with(stated);
        }
    }
}

/// How the transition prop `name` holding `value` is written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Written {
    /// As the prop, bare in `p:transition`.
    Prop(Prop),
    /// As alternate content.
    Alternate(Node),
}

/// How PowerPoint saves the transition prop `name` holding `value`: alternate content for an
/// extension transition or one with `p14:dur`, normalized; anything else as it is.
pub(crate) fn written(name: &str, value: &Prop) -> Written {
    let Prop::Object(given) = value else {
        return Written::Prop(value.clone());
    };
    if extension(given).is_none() && !given.contains_key(DURATION) {
        return Written::Prop(value.clone());
    }
    let mut transition = normalized(given);
    state_side(&mut transition);
    let mut fallback = transition.clone();
    fallback.remove(DURATION);
    let requires = match extension(&transition) {
        Some((key, prefix)) => {
            fallback.remove(key);
            fallback.insert("fade".into(), Prop::Bool(true));
            prefix
        }
        None if transition.contains_key(DURATION) => "p14",
        None => return Written::Prop(Prop::Object(transition)),
    };
    let choice = Node::new(CHOICE)
        .prop("requires", Prop::String(requires.into()))
        .prop(name, Prop::Object(transition));
    // An empty element is `true`, as the reader reads it.
    let fallback = Node::new(FALLBACK).prop(
        name,
        if fallback.is_empty() {
            Prop::Bool(true)
        } else {
            Prop::Object(fallback)
        },
    );
    Written::Alternate(Node::new(ALTERNATE_CONTENT).child(choice).child(fallback))
}

/// The duration of a transition with no kind, advance or sound that PowerPoint saves as no
/// transition at all: the duration of its "None" transition, in milliseconds.
const DROPPED_DURATION: u64 = 2000;

/// Why PowerPoint would not keep the transition `value` as written: one holding nothing but
/// `p14:dur` of [`DROPPED_DURATION`] and a speed, which PowerPoint drops, or a `p15:prstTrans`
/// with no preset or with one PowerPoint does not keep.
pub(crate) fn refused(value: &Prop) -> Option<String> {
    let Prop::Object(transition) = value else {
        return None;
    };
    if transition.get(DURATION).and_then(milliseconds) == Some(DROPPED_DURATION)
        && transition.keys().all(|k| k == DURATION || k == SPEED)
    {
        return Some(format!(
            "a transition with no kind, advance or sound and p14:dur {DROPPED_DURATION} is \
             one PowerPoint saves as no transition"
        ));
    }
    let preset = match transition.get("prstTrans")? {
        Prop::Object(o) => o.get("prst"),
        _ => None,
    };
    match preset {
        None => Some(
            "p15:prstTrans states no prst; PowerPoint asks to repair a deck holding one".into(),
        ),
        Some(Prop::String(p)) if PRESETS.contains(&p.as_str()) => None,
        Some(other) => Some(format!(
            "p15:prstTrans prst {other:?} is none of {}; PowerPoint saves it as a fade",
            PRESETS.join(", ")
        )),
    }
}

/// The transition prop of a part of type `ty` that alternate content `node` read from the
/// part stands for: its choice's transition, when `node` is exactly what [`written`] writes
/// for it and the writer does not refuse it. A transition the writer refuses (one another
/// producer wrote with `p14:dur` 2000 and nothing else) stays alternate content, written as
/// read.
pub(crate) fn fold(ty: &TypeBinding, node: &Node) -> Option<(String, Prop)> {
    let name = field(ty)?;
    let Some(Child::Node(choice)) = node.children.first() else {
        return None;
    };
    let value = choice.props.get(&name)?;
    (refused(value).is_none() && written(&name, value) == Written::Alternate(node.clone()))
        .then(|| (name, value.clone()))
}

#[cfg(test)]
mod tests;
