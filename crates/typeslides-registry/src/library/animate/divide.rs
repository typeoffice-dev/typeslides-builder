//! What a slide's timing takes from the shapes of its effects: the paragraphs an effect plays by,
//! each an effect of its own as PowerPoint writes them
//! (`testing/powerpoint-probes/effect-options`), how many turns the words or letters of one
//! take, which says where the group after it begins, and whether a bookmark that starts effects
//! is one of its media.

use std::collections::BTreeMap;

use super::super::{num, obj};
use super::effect::{ByParagraph, Entry, Start};
use super::nodes::{at, delay_cond, list, number, one};
use super::parts::interval_of;
use super::read::states_kinds;
use super::tree::time_nodes;
use typecore_registry::diagnostic::{Code, Problem};
use typecore_registry::node::Prop;

/// A shape's text as an effect plays it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShapeText {
    /// Whether the shape draws a fill, a line or a style of its own behind it.
    pub background: bool,
    pub paragraphs: Vec<ParagraphText>,
}

/// One paragraph of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParagraphText {
    /// Its list level, 0 for the first.
    pub level: i64,
    pub words: usize,
    pub letters: usize,
    /// Whether it holds no text at all.
    pub empty: bool,
}

/// How the parts of an effect played by paragraph start, which the build list says too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Together {
    /// One after another (`build="p"`).
    Apart,
    /// All at once (`build="allAtOnce"`).
    AtOnce,
}

/// The setting on a divided effect's time node the build list is written from, taken off it
/// there ([`crate::builds`]).
pub(crate) const TOGETHER: &str = "partsStart";

impl Together {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Together::Apart => "p",
            Together::AtOnce => "allAtOnce",
        }
    }
}

/// The time node list of the entries put down in `down`, each divided and counted by the text of
/// its target, which `text` answers by the shape's key; and why an effect cannot play so. One that
/// cannot is left out: `media` holds the bookmarks of the slide's sounds and videos, by the key of
/// each, and an effect none of them starts plays at no time. The steps and groups state their
/// kinds where the ones of `whole` do, the time node list the effects have undivided.
pub(crate) fn divided(
    down: Prop,
    whole: Option<&Prop>,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
    media: &BTreeMap<&str, Vec<String>>,
) -> (Prop, Vec<Problem>) {
    let mut problems = Vec::new();
    let mut entries = Vec::new();
    for entry in list(&down).into_iter().cloned().filter_map(Entry::taken_up) {
        if let Some(problem) = entry.trigger.as_ref().and_then(|by| by.missing(media)) {
            problems.push(problem);
            continue;
        }
        match divide(entry, text) {
            Ok(parts) => entries.extend(parts),
            Err(why) => problems.push(Problem::new(Code::LibraryInvalid, why)),
        }
    }
    (
        time_nodes(entries, whole.is_some_and(states_kinds)),
        problems,
    )
}

/// The effects `entry` plays as.
pub(super) fn divide(
    mut entry: Entry,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
) -> Result<Vec<Entry>, String> {
    if let Some(by) = entry.paragraphs.take() {
        let key = target(&Prop::Object(entry.ctn.clone()))
            .ok_or("an effect names its target shape by key")?
            .shape;
        let text = text(&key).filter(|t| t.paragraphs.iter().any(|p| !p.empty));
        let text =
            text.ok_or_else(|| format!("build: {key} holds no text to play by paragraph"))?;
        return Ok(by_paragraph(&entry, by, &text));
    }
    if interval_of(&entry.ctn).is_some()
        && let Some(target) = target(&Prop::Object(entry.ctn.clone()))
        && let Some(text) = text(&target.shape)
    {
        entry.turns = turns(&entry.ctn, target.paragraphs, &text);
    }
    Ok(vec![entry])
}

/// How many words or letters take a turn: the breaks between paragraphs are not counted, though
/// each takes a turn when the effect plays.
fn turns(ctn: &BTreeMap<String, Prop>, only: Option<[usize; 2]>, text: &ShapeText) -> usize {
    let words = matches!(ctn.get("iterate").and_then(|i| at(i, &["type"])),
        Some(Prop::String(kind)) if kind == "wd");
    text.paragraphs
        .iter()
        .enumerate()
        .filter(|(i, _)| only.is_none_or(|[first, last]| (first..=last).contains(i)))
        .map(|(_, p)| if words { p.words } else { p.letters })
        .sum::<usize>()
        .max(1)
}

/// `entry` played by the paragraphs of `text`: the shape's background first where it draws one,
/// then each paragraph of the first level with the deeper ones after it.
fn by_paragraph(entry: &Entry, by: ByParagraph, text: &ShapeText) -> Vec<Entry> {
    let mut parts: Vec<(Prop, usize, bool)> = Vec::new();
    // Paragraphs that start apart leave the background a start of its own; with a gap between
    // them it comes with the first.
    let mut unit = 0;
    if text.background {
        parts.push((obj([("bg", Prop::Bool(true))]), 0, true));
        unit = usize::from(by.gap.is_none());
    }
    let mut leads = 0;
    for (i, paragraph) in text.paragraphs.iter().enumerate() {
        if paragraph.empty {
            continue;
        }
        let first = leads == 0;
        let lead = first || paragraph.level == 0;
        if lead {
            if !first {
                unit += 1;
            }
            leads += 1;
        }
        let range = obj([("st", num(i as f64)), ("end", num(i as f64))]);
        parts.push((obj([("txEl", obj([("pRg", range)]))]), unit, lead));
    }
    let (_, delay) = started(&entry.ctn);
    let together = match by.gap {
        Some(0.0) => Together::AtOnce,
        _ => Together::Apart,
    };
    parts
        .into_iter()
        .enumerate()
        .map(|(i, (part, unit, lead))| {
            let mut ctn = entry.ctn.clone();
            if let Some(nodes) = ctn.get_mut("childTnLst") {
                narrow(nodes, &part);
            }
            if let Some(gap) = by.gap {
                ctn.insert(
                    "stCondLst".into(),
                    delay_cond(num(delay + gap * unit as f64)),
                );
            }
            ctn.insert(TOGETHER.into(), Prop::String(together.name().into()));
            Entry {
                start: match (by.gap, i) {
                    (_, 0) => entry.start,
                    (None, _) if lead => entry.start,
                    _ => Start::WithPrevious,
                },
                ctn,
                ..entry.clone()
            }
        })
        .collect()
}

/// How the effect of the time node `ctn` starts: whether with the previous one, and how many
/// milliseconds after its group.
pub(crate) fn started(ctn: &BTreeMap<String, Prop>) -> (bool, f64) {
    let with_previous = Start::WithPrevious.node_type();
    (
        matches!(ctn.get("nodeType"), Some(Prop::String(kind)) if kind == with_previous),
        number(
            ctn.get("stCondLst")
                .and_then(|conds| at(conds, &["cond", "delay"])),
        )
        .unwrap_or(0.0),
    )
}

/// Points every behaviour under `value` that targets a shape at the part `part` of it.
fn narrow(value: &mut Prop, part: &Prop) {
    match value {
        Prop::Object(o) => {
            if let Some(Prop::Object(shape)) = o.get_mut("spTgt")
                && let Prop::Object(part) = part
            {
                shape.extend(part.clone());
            }
            o.values_mut().for_each(|v| narrow(v, part));
        }
        Prop::List(items) => items.iter_mut().for_each(|v| narrow(v, part)),
        _ => {}
    }
}

/// What the behaviours of an effect play on.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Target {
    /// The shape's key.
    pub shape: String,
    /// Whether it is the shape's background alone.
    pub background: bool,
    /// The first and the last of the paragraphs, where it is a range of them.
    pub paragraphs: Option<[usize; 2]>,
}

/// The first shape a behaviour under `value` targets, and the part of it.
pub(crate) fn target(value: &Prop) -> Option<Target> {
    match value {
        Prop::Object(o) => {
            if let Some(shape) = o.get("spTgt")
                && let Some(Prop::String(key)) = at(shape, &["spid"])
            {
                let index = |end: &str| {
                    number(at(shape, &["txEl", "pRg", end]))
                        .filter(|n| *n >= 0.0)
                        .map(|n| n as usize)
                };
                return Some(Target {
                    shape: key.clone(),
                    background: at(shape, &["bg"]) == Some(&Prop::Bool(true)),
                    paragraphs: index("st").zip(index("end")).map(|(a, b)| [a, b]),
                });
            }
            o.values().find_map(target)
        }
        Prop::List(items) => items.iter().find_map(target),
        _ => None,
    }
}

/// `value` with every behaviour that targets a part of a shape pointed at the shape.
pub(super) fn widened(value: &Prop) -> Prop {
    match value {
        Prop::Object(o) => Prop::Object(
            o.iter()
                .map(|(name, v)| {
                    let v = match (name.as_str(), one(v)) {
                        ("spTgt", Prop::Object(shape)) => Prop::Object(
                            shape
                                .iter()
                                .filter(|(k, _)| k.as_str() == "spid")
                                .map(|(k, v)| (k.clone(), v.clone()))
                                .collect(),
                        ),
                        _ => widened(v),
                    };
                    (name.clone(), v)
                })
                .collect(),
        ),
        Prop::List(items) => Prop::List(items.iter().map(widened).collect()),
        other => other.clone(),
    }
}
