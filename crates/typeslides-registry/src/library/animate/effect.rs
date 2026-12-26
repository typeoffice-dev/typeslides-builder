//! One child of `Animate`: an effect component or a `Kept`, read from its call and written as
//! the time node PowerPoint writes for it.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::behaviours::Of;
use super::nodes::{at, delay_cond};
use super::own::{Own, Takes};
use super::parts::{Part, Parts, interval_of};
use super::play::Play;
use super::presets::{FROM, PRESETS, Preset};
use super::props::{given, milliseconds, only_declared, shape};
use super::trigger::Trigger;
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

    /// The start `stated` names.
    fn named(stated: &Prop) -> Option<Self> {
        Start::ALL
            .into_iter()
            .find(|s| matches!(stated, Prop::String(name) if name == s.name()))
    }

    /// What the call `n` states, a click where it states nothing.
    fn of(n: &Node) -> Result<Self, String> {
        let Some(stated) = given(n, "start") else {
            return Ok(Start::OnClick);
        };
        Start::named(stated).ok_or_else(|| {
            format!(
                "start is onClick, withPrevious or afterPrevious, not {}",
                js::string(stated)
            )
        })
    }

    /// The start an effect's `nodeType` states; `None` for a node that is no effect.
    pub fn of_node(ctn: &Prop) -> Option<Self> {
        let Prop::String(node_type) = at(ctn, &["nodeType"])? else {
            return None;
        };
        Start::ALL.into_iter().find(|s| s.node_type() == node_type)
    }
}

/// The paragraphs an effect plays by: how many milliseconds after one the next starts, `None`
/// where each starts as the effect says.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ByParagraph {
    pub gap: Option<f64>,
}

/// One effect of a slide's timing.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Entry {
    pub start: Start,
    /// What starts its sequence, `None` for the main sequence.
    pub trigger: Option<Trigger>,
    /// Its time node without its number, start and build group.
    pub ctn: BTreeMap<String, Prop>,
    /// The paragraphs it plays by, until they are effects of their own ([`super::divide`]).
    pub paragraphs: Option<ByParagraph>,
    /// How many turns its words or letters take, 1 for one that plays on its target as one.
    pub turns: usize,
}

/// The names an entry is put down in for the pass that knows the text ([`Entry::put_down`]).
const DOWN: [&str; 4] = ["start", "trigger", "effect", "gap"];

impl Entry {
    /// What the call `n`, a child of `Animate`, states.
    pub fn of(n: &Node) -> Result<Self, String> {
        let entry = match n.component == KEPT {
            true => match n.props.get("effect").and_then(|e| at(e, &["cTn"])) {
                Some(Prop::Object(ctn)) => Entry::plain(ctn.clone()),
                _ => return Err("Kept holds its effect's time node as effect: { cTn }".into()),
            },
            false => {
                let preset = PRESETS
                    .iter()
                    .find(|p| p.name == n.component)
                    .ok_or("Animate holds effects only")?;
                preset_entry(preset, n)?
            }
        };
        only_declared(n)?;
        Ok(Entry {
            start: Start::of(n)?,
            trigger: Trigger::of(n)?,
            ..entry
        })
    }

    /// The effect of the time node `ctn`, started by a click.
    pub fn plain(ctn: BTreeMap<String, Prop>) -> Self {
        Entry {
            start: Start::OnClick,
            trigger: None,
            ctn,
            paragraphs: None,
            turns: 1,
        }
    }

    /// Whether it waits for the slide's shapes: where it stands, or what stands after it, depends
    /// on its target's text, or a bookmark of a media starts it.
    pub fn waits(&self) -> bool {
        self.paragraphs.is_some()
            || interval_of(&self.ctn).is_some()
            || matches!(self.trigger, Some(Trigger::Bookmark { .. }))
    }

    /// The entry as a prop, which [`Entry::taken_up`] reads again.
    pub fn put_down(&self) -> Prop {
        let [start, trigger, effect, gap] = DOWN;
        let mut out = BTreeMap::from([
            (start.to_string(), text(self.start.name())),
            (effect.to_string(), Prop::Object(self.ctn.clone())),
        ]);
        if let Some(by) = &self.trigger {
            out.insert(trigger.into(), by.prop());
        }
        if let Some(by) = self.paragraphs {
            // Paragraphs without a gap are said in a value of their own: a prop that is null is
            // taken for one that is not there.
            out.insert(gap.into(), by.gap.map_or(Prop::Bool(false), num));
        }
        Prop::Object(out)
    }

    /// The entry [`Entry::put_down`] wrote as `down`; `None` for anything else.
    pub fn taken_up(down: Prop) -> Option<Self> {
        let Prop::Object(mut down) = down else {
            return None;
        };
        let [start, trigger, effect, gap] = DOWN;
        let Some(Prop::Object(ctn)) = down.remove(effect) else {
            return None;
        };
        Some(Entry {
            start: Start::named(down.get(start)?)?,
            trigger: match down.remove(trigger) {
                Some(by) => Some(Trigger::stated(&by)?),
                None => None,
            },
            paragraphs: down.remove(gap).map(|gap| ByParagraph {
                gap: match gap {
                    Prop::Number(ms) => Some(ms),
                    _ => None,
                },
            }),
            ..Entry::plain(ctn)
        })
    }
}

/// What an effect component's call states, its start and trigger aside.
fn preset_entry(preset: &Preset, n: &Node) -> Result<Entry, String> {
    let key = shape(n, "target")?.ok_or("an effect names its target shape by key")?;
    let own = Own::of(preset.takes, n)?;
    let duration = milliseconds(n, "duration")?.or(preset.duration);
    let delay = milliseconds(n, "delay")?.unwrap_or(0.0);
    let parts = Parts::of(n, duration.unwrap_or(0.0))?;
    let subtype = match (preset.takes, &own) {
        (Takes::Side, Own::Side(side)) => FROM
            .iter()
            .find(|(name, _)| name == side)
            .map_or(0.0, |(_, subtype)| *subtype),
        _ => preset.subtype,
    };
    let target = obj([("spTgt", obj([("spid", text(&key))]))]);
    let of = Of {
        target: &target,
        own: &own,
        duration,
    };
    let mut behaviours = Vec::new();
    for behaviour in preset.behaviours {
        behaviours.extend(of.write(*behaviour)?);
    }
    let mut ctn = BTreeMap::from([
        ("presetId".to_string(), num(preset.id_of(&own))),
        ("presetClass".to_string(), text(preset.class)),
        ("presetSubtype".to_string(), num(subtype)),
        ("stCondLst".to_string(), delay_cond(num(delay))),
        (
            "childTnLst".to_string(),
            obj([("choice", Prop::List(behaviours))]),
        ),
    ]);
    Play::of(n, preset.eased)?.write(preset.holds, &mut ctn);
    if let Some(parts) = parts {
        parts.write(&mut ctn);
    }
    Ok(Entry {
        paragraphs: parts
            .filter(|parts| parts.part == Part::Paragraph)
            .map(|parts| ByParagraph {
                gap: parts
                    .gap
                    .map(|gap| js::round(gap.milliseconds(duration.unwrap_or(0.0)))),
            }),
        ..Entry::plain(ctn)
    })
}
