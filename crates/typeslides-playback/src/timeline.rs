//! A slide's timing tree (`p:timing`) read into its click steps and trigger sequences, each
//! a list of behaviours with their times (`docs/design/playback.md`, 「타이밍 트리에서 단계로」).
//!
//! The main sequence's children are the steps: a child whose start waits for a click is a
//! click step, and a first child that starts with the slide is step 0. Inside a step every
//! time node is given its start and its end from the step's start, and every behaviour
//! (`p:set`, `p:anim`, `p:animEffect`, `p:animMotion`, `p:animRot`, `p:animScale`) is kept
//! with its time, its target and what it changes. What the timeline reads and does not play
//! is reported ([`Unplayed`]), never dropped silently.

mod behaviours;
mod iterate;
mod reader;
mod starts;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use typecore_color::ResolvedColor;
use typecore_model::resolve::Palette;
use typecore_text::units::TextUnit;
use typeslides_model::schema::p;
use typeslides_model::timing::repaired_by_powerpoint;

use crate::clock::MediaCall;
use crate::colour::{ColourBy, ColourSpace};
use crate::ends::NodeTimes;
use crate::filter::FilterSpec;
use crate::formula::Formula;
use crate::graphic::GraphicTarget;
use crate::input::TriggerEvent;
use crate::targets::ShapeText;
use crate::time::Nested;
use reader::{Context, Reader, children, hidden_when_stopped};

/// Something of a slide's timing the playback reads and does not play.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unplayed {
    /// The shape the node targets (`p:spTgt@spid`), when it names one.
    pub target: Option<String>,
    /// What is not played.
    pub what: &'static str,
}

/// A value a behaviour animates to or through.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    Formula(Formula),
    Text(String),
    /// `p:clrVal`, resolved in the slide's palette.
    Colour(ResolvedColor),
}

/// How an `p:anim` moves between its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Calc {
    Linear,
    Discrete,
    /// `calcmode="fmla"`: each value's `fmla` is evaluated with `$` the progress.
    Formula,
}

/// A point of an animation's value list: where in the play (0 to 1) and the value there, and
/// the formula a value of `calcmode="fmla"` is passed through.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    pub at: f64,
    pub value: Value,
    pub formula: Option<Formula>,
}

/// A property of a shape a behaviour animates (ECMA-376 Part 1, 19.5.3's attribute names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Property {
    /// `ppt_x`: the centre's x, a fraction of the slide's width.
    X,
    /// `ppt_y`.
    Y,
    /// `ppt_w`: the width, a fraction of the slide's width.
    W,
    /// `ppt_h`.
    H,
    /// `r`, `style.rotation`, `ppt_r`: the turn, in degrees.
    Rotation,
    /// `style.opacity`.
    Opacity,
    /// `style.visibility`.
    Visibility,
    /// `fillcolor`, `fill.color`: the fill's colour.
    FillColour,
    /// `stroke.color`: the line's colour.
    LineColour,
    /// `style.color`: the text's colour.
    TextColour,
    /// `ppt_c`: the shape's colours, its fill's, its line's and its text's alike.
    Colours,
    /// `fill.on`: whether the fill is drawn.
    FillOn,
    /// `fill.type`: which kind of fill (`solid`).
    FillType,
    /// `stroke.on`: whether the line is drawn.
    LineOn,
    /// `style.fontWeight` (`bold`, `normal`).
    FontWeight,
    /// `style.fontStyle` (`italic`, `normal`).
    FontStyle,
    /// `style.textDecorationUnderline` (`true`, `false`).
    Underline,
    /// `style.fontSize`: a factor of the text's own size.
    FontSize,
    /// `style.fontFamily`.
    FontFamily,
    /// `embeddedN`: how far a 3D model's embedded animation `N - 1` (its `animId`) has played,
    /// 0 to 1 over the animation's length (PowerPoint 16.114 writes a `p:anim` of it from 0 to 1
    /// over the length, `testing/powerpoint-probes/model3d`).
    Embedded(u16),
}

impl Property {
    /// The property the attribute `name` names, whatever its case ([MS-OI29500] 2.1.1144).
    fn named(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "ppt_x" => Self::X,
            "ppt_y" => Self::Y,
            "ppt_w" => Self::W,
            "ppt_h" => Self::H,
            "r" | "style.rotation" | "ppt_r" => Self::Rotation,
            "style.opacity" => Self::Opacity,
            "style.visibility" => Self::Visibility,
            "fillcolor" | "fill.color" => Self::FillColour,
            "stroke.color" => Self::LineColour,
            "style.color" => Self::TextColour,
            "ppt_c" => Self::Colours,
            "fill.on" => Self::FillOn,
            "fill.type" => Self::FillType,
            "stroke.on" => Self::LineOn,
            "style.fontweight" => Self::FontWeight,
            "style.fontstyle" => Self::FontStyle,
            "style.textdecorationunderline" => Self::Underline,
            "style.fontsize" => Self::FontSize,
            "style.fontfamily" => Self::FontFamily,
            _ => {
                let n: u16 = name.strip_prefix("embedded")?.parse().ok()?;
                return (n >= 1).then_some(Self::Embedded(n));
            }
        })
    }
}

/// A point given as fractions (`p:by`, `p:from`, `p:to` of a motion or a scale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pair {
    pub x: f64,
    pub y: f64,
}

/// What a behaviour changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// `p:set`.
    Set { property: Property, value: Value },
    /// `p:anim`: the property through `keys`; `sum` adds the value to the one beneath.
    Animate {
        property: Property,
        calc: Calc,
        keys: Vec<Key>,
        sum: bool,
    },
    /// `p:animEffect`: the target drawn through a filter at the node's progress; `entering`
    /// for `transition="in"`, which shows the target as the filter runs, else it hides it.
    Filter { filter: FilterSpec, entering: bool },
    /// `p:animMotion`: the target moved along `path`, its curves flattened into points, in
    /// slide fractions from where it stands, or (`from_slide`, `origin="parent"`) its centre
    /// placed on the path's points measured from the slide's top left.
    Motion { path: Vec<Pair>, from_slide: bool },
    /// `p:animRot`: a turn from `from` to `to`, in degrees; `by` when only that is stated.
    Rotate {
        from: Option<f64>,
        to: Option<f64>,
        by: Option<f64>,
    },
    /// `p:animScale`: a stretch, each axis a factor.
    Scale {
        from: Option<Pair>,
        to: Option<Pair>,
        by: Option<Pair>,
    },
    /// `p:animClr`: a colour property moved from `from` (the colour beneath where `None`)
    /// towards `to`, or offset by `by`, through `space`.
    Colour {
        property: Property,
        space: ColourSpace,
        from: Option<ResolvedColor>,
        to: Option<ResolvedColor>,
        by: Option<ColourBy>,
    },
    /// `p:cmd type="call"`: a command to the target's media, which draws nothing itself.
    Command(MediaCall),
}

/// One behaviour of a step: its time, its target shape and what it changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Behaviour {
    pub time: Nested,
    /// `p:spTgt@spid`.
    pub target: String,
    pub action: Action,
    /// The behaviour's place in the timing tree, in document order: of two behaviours that
    /// start together, the later one's value wins.
    pub order: usize,
}

/// One step: the behaviours a click (or the slide's start, for step 0) plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Step {
    pub behaviours: Vec<Behaviour>,
    /// When the step's last behaviour ends, from the step's start; `None` when one plays
    /// until something else ends it.
    pub end: Option<f64>,
}

/// Holds each step, and each click of a trigger sequence, until the effect sounds it plays have
/// played their files out: PowerPoint 16.114's movie kept a slide whose effect sound played 4 s
/// for those 4 s past its `advTm` of 3 s, and started the next click only after it
/// (`testing/powerpoint-probes/effect-sound`). `length` answers a sound's length by its
/// relationship; a sound of no known length holds nothing.
pub(crate) fn hold_for_sounds(timeline: &mut Timeline, length: &dyn Fn(&str) -> Option<f64>) {
    let steps = timeline.steps.iter_mut().chain(
        timeline
            .triggers
            .iter_mut()
            .flat_map(|t| t.clicks.iter_mut()),
    );
    for step in steps {
        for b in &step.behaviours {
            if b.action == Action::Command(MediaCall::Sound)
                && let Some(len) = length(&b.target)
            {
                let end = b.time.begin() + len;
                step.end = step.end.map(|e| e.max(end));
            }
        }
    }
}

/// A trigger sequence: the events on one shape (clicks, by default) that each start a step of
/// their own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trigger {
    /// The shape whose event starts the sequence.
    pub shape: String,
    /// The event on it each step waits for.
    pub event: TriggerEvent,
    pub clicks: Vec<Step>,
}

/// Paragraphs `first` to `last` (from 0) of the text of shape `shape` (`p:txEl`, `p:pRg`):
/// a target of its own, drawn by the groups the render keys by paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextRange {
    /// `p:spTgt@spid`.
    pub shape: String,
    pub first: usize,
    pub last: usize,
}

impl TextRange {
    /// The id behaviours name the range by, never a shape's `p:cNvPr@id`.
    pub fn id(&self) -> String {
        format!("{}#p{}-{}", self.shape, self.first, self.last)
    }
}

/// Words or letters of the text of shape `shape`, each `(paragraph, unit, index)` the unit's
/// place among its paragraph's units of that kind: a target of its own, drawn by the groups the
/// render keys by word and letter. An effect played unit by unit (`p:iterate`) targets one unit
/// at a time; a character range (`p:charRg`) targets the letters it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnitTarget {
    /// `p:spTgt@spid`.
    pub shape: String,
    /// Runs of units, each `(paragraph, unit, indices)`: a range of the paragraph's units of
    /// that kind, so a character range over many letters is held in one run per paragraph.
    pub units: Vec<(usize, TextUnit, Range<usize>)>,
}

impl UnitTarget {
    /// Each unit the runs cover, as `(paragraph, unit, index)`.
    pub fn each(&self) -> impl Iterator<Item = (usize, TextUnit, usize)> + '_ {
        self.units.iter().flat_map(|(paragraph, unit, indices)| {
            indices.clone().map(move |i| (*paragraph, *unit, i))
        })
    }

    /// The id behaviours name the units by, never a shape's `p:cNvPr@id`.
    pub fn id(&self) -> String {
        let mut id = self.shape.clone();
        for (paragraph, unit, index) in self.each() {
            let kind = match unit {
                TextUnit::Word => 'w',
                TextUnit::Letter => 'l',
            };
            id.push_str(&format!("#p{paragraph}{kind}{index}"));
        }
        id
    }
}

/// A slide's timing read into steps and trigger sequences.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Timeline {
    /// `steps[0]` plays when the slide starts (empty when nothing does); `steps[k]` for `k`
    /// from 1 is the k-th click.
    pub steps: Vec<Step>,
    pub triggers: Vec<Trigger>,
    /// The shapes whose first effect is an entrance, which start hidden.
    pub entering: BTreeSet<String>,
    /// The media shapes a media node under the root draws only while they play
    /// (`p:cMediaNode@showWhenStopped="0"`): a recorded narration, a sound whose icon the show
    /// hides. Media does not play here, so the show does not draw them.
    pub unshown: BTreeSet<String>,
    /// The paragraph ranges behaviours target, by their id.
    pub ranges: BTreeMap<String, TextRange>,
    /// The words and letters behaviours target, by their id.
    pub units: BTreeMap<String, UnitTarget>,
    /// The texts of the shapes whose words and letters behaviours target, by `p:cNvPr@id`.
    pub texts: BTreeMap<String, ShapeText>,
    /// The chart and diagram parts behaviours target, by their id.
    pub graphics: BTreeMap<String, GraphicTarget>,
    pub unplayed: Vec<Unplayed>,
}

/// Reads `timing`; `text` answers the text of a shape an effect plays word by word or letter
/// by letter, by `p:cNvPr@id`, and `palette` resolves the colours it names.
pub(crate) fn read(
    timing: Option<&p::SlideTiming>,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
    palette: Option<&Palette>,
) -> Timeline {
    let mut out = Timeline {
        steps: vec![Step::default()],
        ..Timeline::default()
    };
    let Some(timing) = timing else {
        return out;
    };
    // PowerPoint checks a slide's timing right after reading it and drops the whole tree when
    // the check fails, so the slide plays without effects (docs/design/playback.md,
    // 「시퀀스와 단계」).
    if repaired_by_powerpoint(timing).is_some() {
        out.unplayed.push(Unplayed {
            target: None,
            what: "a timing tree PowerPoint drops on open: the slide plays without its timing",
        });
        return out;
    }
    let mut reader = Reader::new(text, palette);
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    for root in roots {
        let p::TimeNodeListChoiceChoice::Par(root) = root else {
            reader.unplayed(None, "a timing tree whose root is not a p:par");
            continue;
        };
        let Some(ctn) = root.c_tn.as_deref() else {
            continue;
        };
        for child in children(ctn) {
            if let Some(spid) = hidden_when_stopped(child) {
                out.unshown.insert(spid);
            }
            match child {
                p::TimeNodeListChoiceChoice::Seq(seq) => reader.sequence(seq, &mut out),
                other => {
                    // A node beside the sequences plays with the slide's start: read it into
                    // step 0.
                    let mut step = std::mem::take(&mut out.steps[0]);
                    reader.node(
                        other,
                        0.0,
                        &mut NodeTimes::default(),
                        &mut step.behaviours,
                        &Context::default(),
                    );
                    out.steps[0] = step;
                }
            }
        }
    }
    for step in out
        .steps
        .iter_mut()
        .chain(out.triggers.iter_mut().flat_map(|t| t.clicks.iter_mut()))
    {
        step.end = end_of(&step.behaviours);
    }
    out.entering = reader
        .first_effects
        .into_iter()
        .filter_map(|(spid, entr)| entr.then_some(spid))
        .collect();
    out.ranges = reader.ranges;
    out.units = reader.units;
    out.texts = reader
        .texts
        .into_iter()
        .filter_map(|(spid, text)| Some((spid, text?)))
        .collect();
    out.graphics = reader.graphics;
    out.unplayed = reader.unplayed;
    out.unplayed.sort();
    out.unplayed.dedup();
    out
}

/// When the last of `behaviours` ends; `None` when one has no end or lasts until the next click.
fn end_of(behaviours: &[Behaviour]) -> Option<f64> {
    behaviours.iter().try_fold(0.0_f64, |end, b| {
        b.time.end().filter(|e| e.is_finite()).map(|e| end.max(e))
    })
}

/// `own`, a slide's timeline, after `inherited`, the timeline of its layout or master: the
/// inherited step 0 plays with the slide's step 0, and the inherited clicks come before the
/// slide's own (PowerPoint 16.114 played a layout's click before the slide's,
/// `testing/powerpoint-probes/timing-tree`). Each inherited behaviour's target is renamed
/// through `rename` (a layout shape's id to the slide's id for it) and left out when it names
/// nothing the slide draws.
pub(crate) fn inherit(
    own: Timeline,
    mut inherited: Timeline,
    rename: &dyn Fn(&str) -> Option<String>,
) -> Timeline {
    let lift = inherited
        .steps
        .iter()
        .chain(inherited.triggers.iter().flat_map(|t| t.clicks.iter()))
        .flat_map(|s| s.behaviours.iter())
        .map(|b| b.order)
        .max()
        .unwrap_or(0);
    let renamed = |step: Step| -> Step {
        let behaviours: Vec<Behaviour> = step
            .behaviours
            .into_iter()
            .filter_map(|mut b| {
                b.target = rename(&b.target)?;
                Some(b)
            })
            .collect();
        let end = end_of(&behaviours);
        Step { behaviours, end }
    };
    let raise = |mut step: Step| -> Step {
        for b in &mut step.behaviours {
            b.order += lift;
        }
        step
    };
    let mut own_steps = own.steps.into_iter().map(raise);
    let mut inherited_steps = std::mem::take(&mut inherited.steps)
        .into_iter()
        .map(renamed);
    let mut first = inherited_steps.next().unwrap_or_default();
    if let Some(own_first) = own_steps.next() {
        first.behaviours.extend(own_first.behaviours);
        first.end = end_of(&first.behaviours);
    }
    let mut steps = vec![first];
    steps.extend(inherited_steps);
    steps.extend(own_steps);
    let mut triggers: Vec<Trigger> = inherited
        .triggers
        .into_iter()
        .filter_map(|t| {
            Some(Trigger {
                shape: rename(&t.shape)?,
                event: t.event,
                clicks: t.clicks.into_iter().map(renamed).collect(),
            })
        })
        .collect();
    triggers.extend(own.triggers.into_iter().map(|t| Trigger {
        shape: t.shape,
        event: t.event,
        clicks: t.clicks.into_iter().map(raise).collect(),
    }));
    let mut entering: BTreeSet<String> = inherited
        .entering
        .iter()
        .filter_map(|s| rename(s))
        .collect();
    entering.extend(own.entering);
    let mut unplayed = own.unplayed;
    unplayed.extend(inherited.unplayed);
    if !inherited.ranges.is_empty() || !inherited.units.is_empty() || !inherited.graphics.is_empty()
    {
        unplayed.push(Unplayed {
            target: None,
            what: "a layout's or a master's effect on a part of a shape, a chart or a diagram",
        });
    }
    unplayed.sort();
    unplayed.dedup();
    Timeline {
        steps,
        triggers,
        entering,
        unshown: own.unshown,
        ranges: own.ranges,
        units: own.units,
        texts: own.texts,
        graphics: own.graphics,
        unplayed,
    }
}
