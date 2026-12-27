//! The form PowerPoint saves a timing in whose effects a bookmark of a sound or a video starts.
//!
//! The target of such a trigger (`p14:bmkTgt`) belongs to the namespace of 2010, so the timing goes
//! in an `mc:AlternateContent`: its `mc:Choice` requires `p14` and holds the timing, and its
//! `mc:Fallback` holds the timing without the sequences a bookmark starts and without the builds
//! of the effects in them, every other time node with its number (PowerPoint 16.114, an effect
//! started by a bookmark in the animation pane).
//!
//! The writer turns a part's `timing` prop into that form, and the reader turns alternate content
//! of exactly that form back into the prop, so a deck reads the same whichever form it holds.

use std::collections::{BTreeMap, BTreeSet};

use typecore_ooxml::{FieldKind, TypeBinding};
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::write::{ALTERNATE_CONTENT, CHOICE, FALLBACK, prop_name};

use super::divide::target;
use super::nodes::{at, children, list, one};
use super::read::{same, unnumber};
use super::trigger::Trigger;
use crate::library::js;

/// The namespace a trigger by a bookmark needs.
const REQUIRED: &str = "p14";

/// An effect as a build list names it: the shape it plays on and its build group.
type Built = (String, String);

/// The prop of a part of type `ty` that holds its `p:timing`.
pub(crate) fn field(ty: &TypeBinding) -> Option<String> {
    ty.fields
        .iter()
        .find(|f| {
            f.kind == FieldKind::Child && f.element.is_some_and(|e| e().ct == "p:CT_SlideTiming")
        })
        .map(|f| prop_name(f.field))
}

/// The alternate content PowerPoint saves the timing `value` of the prop `name` as; `None` for one
/// no bookmark starts an effect of, which it saves as it is.
pub(crate) fn alternate(name: &str, value: &Prop) -> Option<Node> {
    let without = without_bookmarks(value)?;
    let mut fallback = Node::new(FALLBACK);
    if let Some(without) = without {
        fallback = fallback.prop(name, without);
    }
    let choice = Node::new(CHOICE)
        .prop("requires", REQUIRED.into())
        .prop(name, value.clone());
    Some(Node::new(ALTERNATE_CONTENT).child(choice).child(fallback))
}

/// The timing prop of a part of type `ty` that alternate content `node` read from the part stands
/// for: its choice's timing, when `node` is what [`alternate`] writes for it but for the numbers of
/// the time nodes.
pub(crate) fn fold(ty: &TypeBinding, node: &Node) -> Option<(String, Prop)> {
    let name = field(ty)?;
    let [Child::Node(choice), Child::Node(fallback)] = &node.children[..] else {
        return None;
    };
    let value = choice.props.get(&name)?;
    let written = alternate(&name, value)?;
    let [Child::Node(own), Child::Node(rest)] = &written.children[..] else {
        return None;
    };
    let plain = |branch: &Node| {
        branch.children.is_empty() && branch.props.keys().all(|k| *k == name || k == "requires")
    };
    let kept = match (fallback.props.get(&name), rest.props.get(&name)) {
        (Some(read), Some(written)) => {
            let (mut read, mut written) = (read.clone(), written.clone());
            unnumber(&mut read);
            unnumber(&mut written);
            same(&read, &written)
        }
        (None, None) => true,
        _ => false,
    };
    (kept
        && plain(choice)
        && plain(fallback)
        && choice.props.get("requires") == own.props.get("requires"))
    .then(|| (name, value.clone()))
}

/// The timing `value` without the sequences a bookmark starts, which is nothing where it plays
/// nothing else; `None` when it has no such sequence.
fn without_bookmarks(value: &Prop) -> Option<Option<Prop>> {
    let nodes = children(at(value, &["tnLst", "par", "cTn", "childTnLst"])?)?;
    let started = |kind: &str, node: &Prop| {
        kind == "seq"
            && at(node, &["cTn"])
                .and_then(Trigger::of_sequence)
                .is_some_and(|trigger| matches!(trigger, Trigger::Bookmark { .. }))
    };
    let (gone, kept): (Vec<_>, Vec<_>) = nodes.into_iter().partition(|(kind, v)| started(kind, v));
    if gone.is_empty() {
        return None;
    }
    let [(first, _), ..] = &kept[..] else {
        return Some(None);
    };
    let nodes = match kept.iter().all(|(kind, _)| kind == first) {
        true => {
            let of_kind = kept.iter().map(|(_, v)| (*v).clone()).collect();
            ((*first).to_string(), Prop::List(of_kind))
        }
        false => {
            let choices = kept.iter().map(|(kind, v)| {
                let choice = [((*kind).to_string(), (*v).clone())];
                Prop::Object(choice.into_iter().collect())
            });
            ("choice".to_string(), Prop::List(choices.collect()))
        }
    };
    let mut out = value.clone();
    root_of(&mut out)?.insert(
        "childTnLst".to_string(),
        Prop::Object([nodes].into_iter().collect()),
    );
    let mut built = BTreeSet::new();
    kept.iter()
        .for_each(|(_, node)| effects_in(node, &mut built));
    keep_builds(&mut out, &built);
    Some(Some(out))
}

/// The time node every other of the timing `value` stands in.
fn root_of(value: &mut Prop) -> Option<&mut BTreeMap<String, Prop>> {
    let mut at = value;
    for step in ["tnLst", "par", "cTn"] {
        at = object(at)?.get_mut(step)?;
    }
    object(at)
}

/// The object `value` is, or holds alone, to change it.
fn object(value: &mut Prop) -> Option<&mut BTreeMap<String, Prop>> {
    match value {
        Prop::Object(o) => Some(o),
        Prop::List(items) => match &mut items[..] {
            [Prop::Object(o)] => Some(o),
            _ => None,
        },
        _ => None,
    }
}

/// The effects of a build group under `value`.
fn effects_in(value: &Prop, out: &mut BTreeSet<Built>) {
    match value {
        Prop::Object(o) => {
            if let Some(group) = o.get("grpId")
                && let Some(target) = target(value)
            {
                out.insert((target.shape, js::string(one(group))));
            }
            o.values().for_each(|v| effects_in(v, out));
        }
        Prop::List(items) => items.iter().for_each(|v| effects_in(v, out)),
        _ => {}
    }
}

/// Leaves the builds of `built` alone in the build list of `timing`, and no list without one.
fn keep_builds(timing: &mut Prop, built: &BTreeSet<Built>) {
    let Prop::Object(timing) = timing else {
        return;
    };
    let Some(listed) = timing.get_mut("bldLst").and_then(object) else {
        return;
    };
    let kept = |build: &Prop| {
        let of = |name: &str| at(build, &[name]).map(js::string);
        // PowerPoint counts the first group of a shape as 0 where a build states none.
        let group = of("grpId").unwrap_or_else(|| js::number(0.0));
        of("spid").is_none_or(|shape| built.contains(&(shape, group)))
    };
    for (kind, builds) in listed.iter_mut() {
        let rest = list(builds)
            .into_iter()
            .filter(|build| match kind.as_str() {
                "choice" => matches!(one(build), Prop::Object(o) if o.values().all(kept)),
                _ => kept(build),
            });
        *builds = Prop::List(rest.cloned().collect());
    }
    listed.retain(|_, builds| !matches!(builds, Prop::List(items) if items.is_empty()));
    if listed.is_empty() {
        timing.remove("bldLst");
    }
}
