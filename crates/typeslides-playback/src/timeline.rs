//! A slide's timing tree (`p:timing`) read into its click steps and trigger sequences, each
//! a list of behaviours with their times (`docs/design/playback.md`, 「타이밍 트리에서 단계로」).
//!
//! The main sequence's children are the steps: a child whose start waits for a click is a
//! click step, and a first child that starts with the slide is step 0. Inside a step every
//! time node is given its start and its end from the step's start, and every behaviour
//! (`p:set`, `p:anim`, `p:animEffect`, `p:animMotion`, `p:animRot`, `p:animScale`) is kept
//! with its time, its target and what it changes. What the timeline reads and does not play
//! is reported ([`Unplayed`]), never dropped silently.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use typecore_color::ResolvedColor;
use typecore_model::resolve::Palette;
use typecore_model::schema::a;
use typecore_ooxml::value::{Angle, AnimateValueTime, Percent};
use typecore_text::units::TextUnit;
use typeslides_model::schema::p;
use typeslides_model::timing::repaired_by_powerpoint;

use crate::clock::MediaCall;
use crate::colour::{ColourBy, ColourSpace};
use crate::ends::{self, EndBy};
use crate::filter::FilterSpec;
use crate::formula::Formula;
use crate::graphic::GraphicTarget;
use crate::input::TriggerEvent;
use crate::targets::ShapeText;
use crate::time::{Bend, Fill, Loop, Repeat, TimeFilter, Timing, Warp};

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
    fn named(name: &str) -> Option<Self> {
        Some(match name {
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
            "fill.on" => Self::FillOn,
            "fill.type" => Self::FillType,
            "stroke.on" => Self::LineOn,
            "style.fontWeight" => Self::FontWeight,
            "style.fontStyle" => Self::FontStyle,
            "style.textDecorationUnderline" => Self::Underline,
            "style.fontSize" => Self::FontSize,
            "style.fontFamily" => Self::FontFamily,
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
    pub timing: Timing,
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
                let end = b.timing.begin + len;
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
    let mut reader = Reader {
        order: 0,
        copies: 0,
        next_click: Vec::new(),
        first_effects: BTreeMap::new(),
        ranges: BTreeMap::new(),
        units: BTreeMap::new(),
        graphics: BTreeMap::new(),
        unplayed: Vec::new(),
        texts: BTreeMap::new(),
        text,
        palette,
    };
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
                    let mut ids = BTreeMap::new();
                    let mut step = std::mem::take(&mut out.steps[0]);
                    reader.node(
                        other,
                        0.0,
                        None,
                        &mut ids,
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

/// The end of a node that lasts until the next click (`p:endCondLst` with `evt="onNext"`): it
/// plays through its step and stops when the step after it starts.
pub(crate) const NEXT_CLICK: f64 = f64::INFINITY;

/// When the last of `behaviours` ends; `None` when one has no end or lasts until the next click.
fn end_of(behaviours: &[Behaviour]) -> Option<f64> {
    behaviours.iter().try_fold(0.0_f64, |end, b| {
        b.timing.end().filter(|e| e.is_finite()).map(|e| end.max(e))
    })
}

fn children(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
}

/// What an effect node tells the behaviours under it.
#[derive(Clone, Default)]
struct Context {
    /// The effect's class (`presetClass`), from the nearest node stating one.
    class: Option<p::TLTimeNodePresetClassType>,
}

/// The most turns one `p:iterate` plays its effect in, one copy of its behaviours each: a text
/// box of 2048 words or letters, far past what a slide shows (a slide of 18 pt text holds about
/// 2000 letters). An iterate over more plays its effect once, over the whole target, and is
/// reported, so a deck cannot make the timeline grow with its text times its behaviours.
const MAX_ITERATED_UNITS: usize = 2048;

/// The most behaviour copies the iterates of one slide's timeline make together: 16 effects of
/// 2048 letters with one behaviour, or fewer with more behaviours each.
const MAX_COPIES: usize = 32_768;

struct Reader<'t> {
    order: usize,
    /// The behaviour copies the slide's iterates have made so far.
    copies: usize,
    /// The after effects of the step being read that start on the next click
    /// (`masterRel="nextClick"`), which that click's step plays from its start.
    next_click: Vec<Behaviour>,
    /// Each target's first effect, in sequence order, and whether it is an entrance.
    first_effects: BTreeMap<String, bool>,
    ranges: BTreeMap<String, TextRange>,
    units: BTreeMap<String, UnitTarget>,
    graphics: BTreeMap<String, GraphicTarget>,
    unplayed: Vec<Unplayed>,
    /// The texts asked so far, by shape.
    texts: BTreeMap<String, Option<ShapeText>>,
    text: &'t mut dyn FnMut(&str) -> Option<ShapeText>,
    palette: Option<&'t Palette>,
}

impl Reader<'_> {
    fn unplayed(&mut self, target: Option<&str>, what: &'static str) {
        self.unplayed.push(Unplayed {
            target: target.map(str::to_owned),
            what,
        });
    }

    /// A `p:seq` under the root: the main sequence's steps or a trigger sequence's clicks.
    fn sequence(&mut self, seq: &p::TLTimeNodeSequence, out: &mut Timeline) {
        let Some(ctn) = seq.c_tn.as_deref() else {
            return;
        };
        match ctn.node_type {
            Some(p::TLTimeNodeType::MainSeq) => {
                let main_id = ctn.id;
                self.next_click.clear();
                for (index, child) in children(ctn).iter().enumerate() {
                    let carried = std::mem::take(&mut self.next_click);
                    let mut step = self.step(child);
                    step.behaviours.splice(0..0, carried);
                    let auto = index == 0 && starts_with_slide(child, main_id);
                    if auto {
                        out.steps[0].behaviours.extend(step.behaviours);
                    } else {
                        out.steps.push(step);
                    }
                }
            }
            Some(p::TLTimeNodeType::InteractiveSeq) => {
                let Some((shape, event)) = trigger_start(ctn) else {
                    self.unplayed(
                        None,
                        "a trigger sequence started by something other than an event on a shape",
                    );
                    return;
                };
                self.next_click.clear();
                let mut clicks = Vec::new();
                for child in children(ctn) {
                    let carried = std::mem::take(&mut self.next_click);
                    let mut click = self.step(child);
                    click.behaviours.splice(0..0, carried);
                    clicks.push(click);
                }
                // An after effect waiting for a click after the sequence's last never plays.
                self.next_click.clear();
                out.triggers.push(Trigger {
                    shape,
                    event,
                    clicks,
                });
            }
            _ => self.unplayed(
                None,
                "a sequence that is neither the main sequence nor a trigger sequence",
            ),
        }
    }

    /// One child of a sequence, read as a step that starts at 0.
    fn step(&mut self, child: &p::TimeNodeListChoiceChoice) -> Step {
        let mut step = Step::default();
        let mut ids = BTreeMap::new();
        match child {
            p::TimeNodeListChoiceChoice::Par(par) => {
                if let Some(ctn) = par.c_tn.as_deref() {
                    // The step's own start is the click; its content is timed from it.
                    self.container(
                        ctn,
                        (0.0, 0.0),
                        None,
                        &mut ids,
                        &mut step.behaviours,
                        &Context::default(),
                        false,
                    );
                }
            }
            other => self.node(
                other,
                0.0,
                None,
                &mut ids,
                &mut step.behaviours,
                &Context::default(),
            ),
        }
        step
    }

    /// A time node of a step, its parent starting at `parent`.
    fn node(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        use p::TimeNodeListChoiceChoice as N;
        let (ctn, sequential) = match node {
            N::Par(n) => (n.c_tn.as_deref(), false),
            N::Seq(n) => (n.c_tn.as_deref(), true),
            N::Excl(n) => {
                self.unplayed(None, "p:excl, played as p:par");
                (n.c_tn.as_deref(), false)
            }
            N::Anim(b) => return self.anim(b, parent, cut, ids, out, context),
            N::Set(b) => return self.set(b, parent, cut, ids, out, context),
            N::AnimEffect(b) => return self.effect(b, parent, cut, ids, out, context),
            N::AnimMotion(b) => return self.motion(b, parent, cut, ids, out, context),
            N::AnimRot(b) => return self.rotate(b, parent, cut, ids, out, context),
            N::AnimScale(b) => return self.scale(b, parent, cut, ids, out, context),
            N::AnimClr(b) => return self.colour(b, parent, cut, ids, out, context),
            N::Cmd(b) => return self.command(b, parent, cut, ids, out, context),
            // An effect's sound starts with its node; a media node aimed at a shape states how
            // its media plays (`sound`), and the commands play it.
            N::Audio(a) => return self.effect_sound(a, parent, ids, out),
            N::Video(_) => return,
        };
        let Some(ctn) = ctn else {
            return;
        };
        let Some(begin) = begin_of(ctn.st_cond_lst.as_deref(), parent, ids) else {
            return;
        };
        self.container(ctn, (parent, begin), cut, ids, out, context, sequential);
    }

    /// The children of a container starting at `begin`, its parent at `parent`.
    #[allow(clippy::too_many_arguments)]
    fn container(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
        sequential: bool,
    ) {
        let mut context = context.clone();
        if let Some(class) = &ctn.preset_class {
            context.class = Some(class.clone());
        }
        let own = simple_ms(ctn.dur.as_ref());
        let fill = fill_of(ctn.fill.as_ref(), own.is_some());
        let (ended, unread) = ends::end_by(ctn.end_cond_lst.as_deref(), parent, ids);
        if let Some(what) = unread {
            self.unplayed(None, what);
        }
        if matches!(ended, EndBy::NextClick)
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
        {
            self.unplayed(
                None,
                "a node repeating until the next click, held where its first play ends once the \
                 click comes",
            );
        }
        let own_end = match (own.map(|d| begin + d), ended.at()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let own_cut = own_end.map(|e| (e, fill));
        let child_cut = match (cut, own_cut) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        };
        let first = out.len();
        let entrances_before = self.first_effects.clone();
        let mut at = begin;
        let mut child_ends = Vec::new();
        for child in children(ctn) {
            let before = out.len();
            self.node(child, at, child_cut, ids, out, &context);
            if out.len() > before {
                child_ends.push(end_of(&out[before..]));
            }
            if sequential {
                at = end_of(&out[before..]).unwrap_or(at).max(at);
            }
        }
        // A container of no length of its own repeating (`repeatCount`, `repeatDur`, which
        // PowerPoint writes on an effect's p:par) plays its children again, each play as long
        // as they last.
        let simple_end = end_of(&out[first..]);
        let mut period = None;
        if own.is_none()
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
            && let Some(simple_end) = simple_end
            && simple_end > begin
        {
            let length = simple_end - begin;
            let count = match &ctn.repeat_count {
                Some(p::TLTime::Integer(n)) => Some(*n as f64 / 1000.0 * length),
                Some(_) => None,
                None => Some(length),
            };
            let limit = match &ctn.repeat_dur {
                Some(p::TLTime::Integer(d)) => Some(*d as f64),
                _ => None,
            };
            let lasts = match (count, limit) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let looped = Loop {
                begin,
                period: length,
                until: lasts.map(|l| begin + l),
            };
            for b in &mut out[first..] {
                if b.timing.looped.is_some() {
                    self.unplayed(
                        None,
                        "repeats on two nested containers, played as the outer one",
                    );
                }
                b.timing.looped = Some(looped);
            }
            period = Some(length);
        }
        // A container of no length of its own ends as its p:endSync says, and cuts the
        // children still playing then.
        let synced = match ctn.end_sync.as_deref() {
            // An end condition at the next click leaves the children's own end to p:endSync.
            Some(sync) if own.is_none() && !matches!(ended, EndBy::At(_)) => {
                let (end, unread) = ends::synced(sync, &child_ends, ids);
                if let Some(what) = unread {
                    self.unplayed(None, what);
                }
                if let Some(end) = end {
                    for b in &mut out[first..] {
                        if b.timing.cut.is_none_or(|(c, _)| end < c) {
                            b.timing.cut = Some((end, fill));
                        }
                    }
                }
                end
            }
            _ => None,
        };
        // The length acceleration spreads over: the container's play, not the next click that
        // may stop it.
        let played_end = own
            .map(|d| begin + d)
            .or(synced)
            .or_else(|| end_of(&out[first..]));
        let accel = ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0);
        let decel = ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0);
        if (accel > 0.0 || decel > 0.0)
            && let Some(length) = period.or(played_end.map(|e| e - begin))
        {
            let warp = Warp {
                begin,
                length,
                accel,
                decel,
            };
            let mut nested = false;
            for b in &mut out[first..] {
                nested |= b.timing.warp.is_some();
                b.timing.warp = Some(warp);
            }
            if nested {
                self.unplayed(
                    None,
                    "acceleration on two nested containers, played as the outer one",
                );
            }
        }
        // A time filter on a container (PowerPoint keeps one on an effect's p:par and plays
        // it, `testing/vrt/cases/playback-trees`) bends the time its children see, over one play.
        if let Some(text) = ctn.tm_filter.as_deref() {
            match (
                TimeFilter::parse(text),
                period.or(played_end.map(|e| e - begin)),
            ) {
                (Some(filter), Some(length)) => {
                    let bend = Bend {
                        begin,
                        length,
                        filter,
                    };
                    for b in &mut out[first..] {
                        if b.timing.bend.is_some() {
                            self.unplayed(
                                None,
                                "time filters on two nested containers, played as the outer one",
                            );
                        }
                        b.timing.bend = Some(bend.clone());
                    }
                }
                _ => self.unplayed(None, "a time filter (tmFilter) that does not read"),
            }
        }
        // A container that plays its children unit by unit (`p:iterate`) accelerates each
        // unit's play, and removes their values when the last unit ends: PowerPoint 16.114 moved
        // each word of a motion path by word with the effect's accel and decel over the word's
        // own play, and held a font colour by word with fill="remove" on every word until the
        // last one ended (`testing/vrt/cases/playback-iterated`).
        if let Some(iterate) = ctn.iterate.as_deref() {
            self.iterate(iterate, begin, out, first, &entrances_before);
        }
        let end = match (own_end, synced) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
        .or_else(|| end_of(&out[first..]));
        if ctn.spd.is_some_and(|s| s.0 != 100_000) || ctn.auto_rev == Some(true) {
            self.unplayed(None, "speed or reversal on a container (p:par, p:seq)");
        }
        if fill == Fill::Remove
            && let Some(end) = end
        {
            for b in &mut out[first..] {
                if b.timing.cut.is_none_or(|(c, _)| end < c) {
                    b.timing.cut = Some((end, Fill::Remove));
                }
            }
        }
        if let Some(id) = ctn.id {
            ids.insert(id, (begin, end));
        }
        if let Some(after) = ctn.sub_tn_lst.as_deref() {
            for node in &after.choice {
                self.after_effect(node, begin, cut, ids, out, &context);
            }
        }
    }

    /// A node of an effect's `p:subTnLst` (an after effect: hide after the effect, hide or dim
    /// on the next click), the effect beginning at `begin`. One timed from the effect
    /// (`masterRel="sameClick"`, PowerPoint's for 「애니메이션 후 숨기기」, starting when the
    /// effect ends) plays in the effect's step; one waiting for the next click
    /// (`masterRel="nextClick"`) plays from the start of the step that click starts.
    fn after_effect(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        begin: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        match ends::master_rel(node) {
            Some(p::TLTimeNodeMasterRelation::NextClick) => {
                let mut later = Vec::new();
                self.node(node, 0.0, None, &mut BTreeMap::new(), &mut later, context);
                self.next_click.extend(later);
            }
            Some(p::TLTimeNodeMasterRelation::LastClick) => {
                self.unplayed(
                    None,
                    "an after effect timed from the last click (masterRel=\"lastClick\"), \
                     played with its effect",
                );
                self.node(node, begin, cut, ids, out, context);
            }
            Some(p::TLTimeNodeMasterRelation::Unknown(_)) => {
                self.unplayed(
                    None,
                    "an after effect timed from a click the schema does not list, played with its \
                     effect",
                );
                self.node(node, begin, cut, ids, out, context);
            }
            Some(p::TLTimeNodeMasterRelation::SameClick) | None => {
                self.node(node, begin, cut, ids, out, context);
            }
        }
    }

    /// The behaviours `out[first..]` a container starting at `begin` holds, played over their
    /// target's text unit by unit as `iterate` asks: one copy for each word or letter, the
    /// copy for the `i`-th turn (counted from the end for `backwards`) targeting its unit and
    /// starting `i` times the interval later; a break between two paragraphs takes a turn of a
    /// word effect. The interval is `p:tmAbs` in ms, or `p:tmPct` of
    /// one unit's play. A unit's first effect is the shape's: an entrance hides each unit until
    /// its copy shows it, and the shape stays as it was.
    fn iterate(
        &mut self,
        iterate: &p::TLIterateData,
        begin: f64,
        out: &mut Vec<Behaviour>,
        first: usize,
        entrances_before: &BTreeMap<String, bool>,
    ) {
        let unit = match iterate.type_ {
            Some(p::IterateType::Wd) => TextUnit::Word,
            Some(p::IterateType::Lt) => TextUnit::Letter,
            Some(p::IterateType::El) | None => return,
            Some(_) => {
                self.unplayed(None, "p:iterate of a type the playback does not know");
                return;
            }
        };
        let inner: Vec<Behaviour> = out.drain(first..).collect();
        let Some(target) = inner.first().map(|b| b.target.clone()) else {
            return;
        };
        if inner.iter().any(|b| b.target != target) {
            self.unplayed(
                Some(&target),
                "p:iterate over behaviours of more than one target, played as one",
            );
            out.extend(inner);
            return;
        }
        let (shape, paragraphs) = match self.ranges.get(&target) {
            Some(range) => (range.shape.clone(), Some(range.first..=range.last)),
            None => (target.clone(), None),
        };
        let Some(text) = self.text_of(&shape) else {
            self.unplayed(
                Some(&shape),
                "p:iterate on a shape without text, played as one effect",
            );
            out.extend(inner);
            return;
        };
        // Each word takes a turn, and so does each break between two paragraphs; each letter
        // but white space takes one (PowerPoint 16.114, `testing/vrt/cases/playback-units`).
        let mut each: Vec<Option<(usize, usize)>> = Vec::new();
        let mut started = false;
        for (p, units) in text.paragraphs.iter().enumerate() {
            if paragraphs.as_ref().is_none_or(|r| r.contains(&p)) {
                if unit == TextUnit::Word && started {
                    each.push(None);
                }
                started = true;
                each.extend((0..units.count(unit)).map(|i| Some((p, i))));
            }
        }
        let copies = each.len().saturating_mul(inner.len());
        if each.len() > MAX_ITERATED_UNITS || self.copies.saturating_add(copies) > MAX_COPIES {
            self.unplayed(
                Some(&shape),
                "p:iterate over more units than the playback copies an effect for, played as one",
            );
            out.extend(inner);
            return;
        }
        self.copies += copies;
        if iterate.backwards == Some(true) {
            each.reverse();
        }
        let span = end_of(&inner).map_or(0.0, |e| (e - begin).max(0.0));
        let gap = match iterate.choice.as_ref() {
            Some(p::TLIterateDataChoiceChoice::TmAbs(t)) => match t.val {
                Some(p::TLTime::Integer(ms)) => ms as f64,
                _ => 0.0,
            },
            Some(p::TLIterateDataChoiceChoice::TmPct(pct)) => {
                pct.val.map_or(0.0, |v| v.0 as f64 / 100_000.0) * span
            }
            None => 0.0,
        };
        // The shape's own first effect was read from the behaviours; each unit takes it instead.
        let entering = self.first_effects.get(&target).copied();
        if !entrances_before.contains_key(&target) {
            self.first_effects.remove(&target);
        }
        for (i, turn) in each.into_iter().enumerate() {
            let Some((paragraph, index)) = turn else {
                continue;
            };
            let unit_target = UnitTarget {
                shape: shape.clone(),
                units: vec![(paragraph, unit, index..index + 1)],
            };
            let id = unit_target.id();
            self.units.insert(id.clone(), unit_target);
            if let Some(entering) = entering {
                self.first_effects.entry(id.clone()).or_insert(entering);
            }
            let shift = i as f64 * gap;
            out.extend(inner.iter().map(|b| {
                let mut b = b.clone();
                b.target = id.clone();
                b.timing.begin += shift;
                if let Some(warp) = b.timing.warp.as_mut() {
                    warp.begin += shift;
                }
                b
            }));
        }
    }

    /// The text of the shape `spid`, asked once.
    fn text_of(&mut self, spid: &str) -> Option<ShapeText> {
        if let Some(text) = self.texts.get(spid) {
            return text.clone();
        }
        let text = (self.text)(spid);
        self.texts.insert(spid.to_owned(), text.clone());
        text
    }

    /// How many letters [`Self::letters_in`] lists for `spid` and `chars`, counted without
    /// listing them; `None` where it answers `None`.
    fn letters_count(&mut self, spid: &str, chars: Range<usize>) -> Option<usize> {
        let text = self.text_of(spid)?;
        let mut count = 0usize;
        let mut start = 0;
        for units in &text.paragraphs {
            count += units
                .letters
                .iter()
                .filter(|l| start + l.start < chars.end && chars.start < start + l.end)
                .count();
            start += units.chars + 1;
        }
        (count > 0).then_some(count)
    }

    /// The letters of the shape `spid`'s text with a character in `chars`, the characters
    /// counted through its paragraphs with each paragraph's end one more; `None` for a shape
    /// without text or a range covering no letter.
    fn letters_in(
        &mut self,
        spid: &str,
        chars: Range<usize>,
    ) -> Option<Vec<(usize, TextUnit, Range<usize>)>> {
        let text = self.text_of(spid)?;
        let mut out = Vec::new();
        let mut start = 0;
        for (p, units) in text.paragraphs.iter().enumerate() {
            // The letters a range covers in one paragraph follow one another: one run.
            let mut covered = units.letters.iter().enumerate().filter_map(|(i, letter)| {
                let (a, b) = (start + letter.start, start + letter.end);
                (a < chars.end && chars.start < b).then_some(i)
            });
            if let Some(first) = covered.next() {
                let last = covered.next_back().unwrap_or(first);
                out.push((p, TextUnit::Letter, first..last + 1));
            }
            start += units.chars + 1;
        }
        (!out.is_empty()).then_some(out)
    }

    /// The time and target of a behaviour's `p:cBhvr`, and its effect class; `None` (with the
    /// reason reported) when it targets something the playback does not draw.
    fn behaviour(
        &mut self,
        c_bhvr: Option<&p::TLCommonBehaviorData>,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        context: &Context,
    ) -> Option<(Timing, String, usize)> {
        let c_bhvr = c_bhvr?;
        let ctn = c_bhvr.c_tn.as_deref()?;
        let target = match c_bhvr.tgt_el.as_deref().and_then(|t| t.choice.as_ref()) {
            Some(p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => {
                let spid = sp.spid.clone()?;
                match &sp.choice {
                    None => spid,
                    Some(p::TLShapeTargetElementChoiceChoice::TxEl(text)) => {
                        match text.choice.as_ref() {
                            Some(p::TLTextTargetElementChoiceChoice::PRg(range)) => {
                                let (Some(first), Some(last)) = (
                                    range.st.and_then(|v| usize::try_from(v).ok()),
                                    range.end.and_then(|v| usize::try_from(v).ok()),
                                ) else {
                                    self.unplayed(Some(&spid), "a paragraph range out of bounds");
                                    return None;
                                };
                                if last < first {
                                    self.unplayed(Some(&spid), "a paragraph range out of bounds");
                                    return None;
                                }
                                // The text a format change on the range is drawn over.
                                self.text_of(&spid);
                                let range = TextRange {
                                    shape: spid,
                                    first,
                                    last,
                                };
                                let id = range.id();
                                self.ranges.insert(id.clone(), range);
                                id
                            }
                            Some(p::TLTextTargetElementChoiceChoice::CharRg(range)) => {
                                let (Some(first), Some(end)) = (
                                    range.st.and_then(|v| usize::try_from(v).ok()),
                                    range.end.and_then(|v| usize::try_from(v).ok()),
                                ) else {
                                    self.unplayed(Some(&spid), "a character range out of bounds");
                                    return None;
                                };
                                // The id comes from the range's bounds, so a range named again
                                // is the same target and its letters are counted once.
                                let id = format!("{spid}#c{first}-{end}");
                                if !self.units.contains_key(&id) {
                                    let Some(count) = self.letters_count(&spid, first..end) else {
                                        self.unplayed(
                                            Some(&spid),
                                            "a character range out of bounds",
                                        );
                                        return None;
                                    };
                                    // Each letter is a target of its own: a range counts against
                                    // the budget iterated effects copy into.
                                    if self.copies.saturating_add(count) > MAX_COPIES {
                                        self.unplayed(
                                            Some(&spid),
                                            "a character range over more letters than the playback draws apart",
                                        );
                                        return None;
                                    }
                                    self.copies += count;
                                    let units = self.letters_in(&spid, first..end)?;
                                    self.units
                                        .insert(id.clone(), UnitTarget { shape: spid, units });
                                }
                                id
                            }
                            None => spid,
                        }
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::Bg(_)) => {
                        self.unplayed(Some(&spid), "a shape's background (p:bg target)");
                        return None;
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::GraphicEl(element)) => {
                        match element.choice.as_ref() {
                            Some(a::AnimationElementChoiceChoiceChoice::Chart(chart)) => {
                                let Some(part) = GraphicTarget::read(&spid, chart) else {
                                    self.unplayed(Some(&spid), "a chart part naming no build step");
                                    return None;
                                };
                                let id = part.id();
                                self.graphics.insert(id.clone(), part);
                                id
                            }
                            // PowerPoint 16.114 plays a SmartArt built by element as the diagram
                            // at rest (`testing/powerpoint-probes/timing-tree`).
                            Some(a::AnimationElementChoiceChoiceChoice::Dgm(_)) => {
                                self.unplayed(
                                    Some(&spid),
                                    "a SmartArt element build, drawn as the diagram at rest as \
                                     PowerPoint 16.114 plays it",
                                );
                                return None;
                            }
                            None => {
                                self.unplayed(Some(&spid), "a p:graphicEl naming no part");
                                return None;
                            }
                        }
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::SubSp(_)) => {
                        self.unplayed(Some(&spid), "a part of an embedded object (p:subSp)");
                        return None;
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::OleChartEl(_)) => {
                        self.unplayed(
                            Some(&spid),
                            "a part of an embedded OLE chart (p:oleChartEl)",
                        );
                        return None;
                    }
                }
            }
            // Ink is a shape of the slide: its behaviours play on its drawing.
            Some(p::TLTimeTargetElementChoiceChoice::InkTgt(ink)) => ink.spid.clone()?,
            Some(p::TLTimeTargetElementChoiceChoice::SndTgt(_)) => {
                // Sound plays with media (plan 06 G3, plan 04 V20).
                self.unplayed(None, "a sound (p:sndTgt)");
                return None;
            }
            Some(p::TLTimeTargetElementChoiceChoice::BmkTgt(b)) => {
                // A media bookmark plays with media (plan 06 G3, plan 04 V20).
                let spid = b.spid.map(|id| id.to_string());
                self.unplayed(spid.as_deref(), "a media bookmark (p14:bmkTgt)");
                return None;
            }
            Some(p::TLTimeTargetElementChoiceChoice::SldTgt(_)) => {
                self.unplayed(None, "the slide itself (p:sldTgt)");
                return None;
            }
            None => return None,
        };
        let begin = begin_of(ctn.st_cond_lst.as_deref(), parent, ids)?;
        let simple = simple_ms(ctn.dur.as_ref());
        let fill = fill_of(
            ctn.fill.as_ref(),
            simple.is_some() || ctn.repeat_count.is_some() || ctn.repeat_dur.is_some(),
        );
        let (ended, unread) = ends::end_by(ctn.end_cond_lst.as_deref(), parent, ids);
        if let Some(what) = unread {
            self.unplayed(Some(target.as_str()), what);
        }
        // A node repeating until the next click stops where the click finds it, a time the
        // position does not hold; it rests where its first play ends.
        if matches!(ended, EndBy::NextClick)
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
        {
            self.unplayed(
                Some(target.as_str()),
                "a node repeating until the next click, held where its first play ends once the \
                 click comes",
            );
        }
        let cut = match (cut, ended.at()) {
            (Some(c), Some(e)) if c.0 <= e => Some(c),
            (_, Some(e)) => Some((e, fill)),
            (c, None) => c,
        };
        let filter = match ctn.tm_filter.as_deref() {
            Some(text) => {
                let filter = TimeFilter::parse(text);
                if filter.is_none() {
                    self.unplayed(
                        Some(target.as_str()),
                        "a time filter (tmFilter) that does not read",
                    );
                }
                filter
            }
            None => None,
        };
        let timing = Timing {
            begin,
            simple,
            repeat: match &ctn.repeat_count {
                Some(p::TLTime::Integer(n)) => Repeat::Count(*n as f64 / 1000.0),
                Some(p::TLTime::TLTimeIndefinite(_)) => Repeat::Indefinite,
                _ => Repeat::Count(1.0),
            },
            repeat_dur: match &ctn.repeat_dur {
                Some(p::TLTime::Integer(n)) => Some(*n as f64),
                _ => None,
            },
            auto_rev: ctn.auto_rev.unwrap_or(false),
            accel: ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0),
            decel: ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0),
            speed: ctn.spd.map_or(1.0, |s| s.0 as f64 / 100_000.0),
            fill,
            cut,
            warp: None,
            looped: None,
            filter,
            bend: None,
        };
        if let Some(id) = ctn.id {
            ids.insert(id, (begin, timing.end()));
        }
        let entering = context.class == Some(p::TLTimeNodePresetClassType::Entr);
        if context.class.is_some() {
            self.first_effects.entry(target.clone()).or_insert(entering);
        }
        self.order += 1;
        Some((timing, target, self.order))
    }

    fn push(
        &mut self,
        out: &mut Vec<Behaviour>,
        at: Option<(Timing, String, usize)>,
        action: Action,
    ) {
        if let Some((timing, target, order)) = at {
            out.push(Behaviour {
                timing,
                target,
                action,
                order,
            });
        }
    }

    fn set(
        &mut self,
        b: &p::TLSetBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        if property == Property::Visibility
            && context.class.is_none()
            && let Some((_, target, _)) = &at
        {
            // An effect of no class that first shows its target is an entrance.
            let shows =
                matches!(self.variant(b.to.as_deref()), Some(Value::Text(t)) if t == "visible");
            self.first_effects.entry(target.clone()).or_insert(shows);
        }
        let Some(value) = self.variant(b.to.as_deref()) else {
            return;
        };
        self.push(out, at, Action::Set { property, value });
    }

    fn anim(
        &mut self,
        b: &p::TLAnimateBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        let calc = match &b.calcmode {
            Some(p::TLAnimateBehaviorCalcMode::Discrete) => Calc::Discrete,
            Some(p::TLAnimateBehaviorCalcMode::Fmla) => Calc::Formula,
            Some(_) | None => Calc::Linear,
        };
        let mut keys = Vec::new();
        for tav in b.tav_lst.as_deref().map_or(&[][..], |l| &l.tav[..]) {
            let at = match tav.tm {
                Some(AnimateValueTime::Percent(v)) => v as f64 / 100_000.0,
                _ => {
                    if keys.is_empty() {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            let Some(value) = self.variant(tav.val.as_deref()) else {
                continue;
            };
            let formula = tav.fmla.as_deref().and_then(|f| Formula::parse(f).ok());
            keys.push(Key { at, value, formula });
        }
        let attr_value = |s: &Option<String>| s.as_deref().map(text_value);
        let sum_by = keys.is_empty() && b.by.is_some() && b.from.is_none() && b.to.is_none();
        if keys.is_empty() {
            match (attr_value(&b.from), attr_value(&b.to), attr_value(&b.by)) {
                (from, Some(to), _) => {
                    keys.push(Key {
                        at: 0.0,
                        value: from.unwrap_or(Value::Number(f64::NAN)),
                        formula: None,
                    });
                    keys.push(Key {
                        at: 1.0,
                        value: to,
                        formula: None,
                    });
                }
                (_, None, Some(by)) => {
                    keys.push(Key {
                        at: 0.0,
                        value: Value::Number(0.0),
                        formula: None,
                    });
                    keys.push(Key {
                        at: 1.0,
                        value: by,
                        formula: None,
                    });
                }
                _ => {
                    let target = at.as_ref().map(|a| a.1.clone());
                    self.unplayed(target.as_deref(), "a p:anim with no values");
                    return;
                }
            }
        }
        let sum = sum_by
            || b.c_bhvr
                .as_deref()
                .and_then(|c| c.additive.as_ref())
                .is_some_and(|a| *a == p::TLBehaviorAdditiveType::Sum);
        self.push(
            out,
            at,
            Action::Animate {
                property,
                calc,
                keys,
                sum,
            },
        );
    }

    fn command(
        &mut self,
        b: &p::TLCommandBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let call = match (b.type_.as_ref(), b.cmd.as_deref()) {
            (Some(p::TLCommandType::Call) | None, Some(cmd)) => MediaCall::parse(cmd),
            _ => None,
        };
        // 「이전 소리 중지」: the event that stops the effect sounds playing, on the slide.
        if matches!(b.type_, Some(p::TLCommandType::Evt))
            && b.cmd
                .as_deref()
                .is_some_and(|c| c.trim().eq_ignore_ascii_case("onstopaudio"))
        {
            let conds = b
                .c_bhvr
                .as_deref()
                .and_then(|c| c.c_tn.as_deref())
                .and_then(|c| c.st_cond_lst.as_deref());
            if let Some(begin) = begin_of(conds, parent, ids) {
                self.sound_call(begin, String::new(), MediaCall::StopSounds, out);
            }
            return;
        }
        let Some(call) = call else {
            let target = b.c_bhvr.as_deref().and_then(shape_target);
            self.unplayed(
                target.as_deref(),
                "p:cmd other than a media call (an OLE verb or an event)",
            );
            return;
        };
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        self.push(out, at, Action::Command(call));
    }

    /// An effect's sound (`p:audio` aimed at a sound of the slide, `p:sndTgt`), which PowerPoint
    /// writes in the effect's `p:subTnLst` to start when the effect's node begins: it plays its
    /// file once from that time (PowerPoint 16.114's movie, measured: the sound starts as the
    /// effect starts, before the shape it brings in appears). A media node aimed at a shape
    /// plays through the commands instead.
    fn effect_sound(
        &mut self,
        audio: &p::TLMediaNodeAudio,
        parent: f64,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
    ) {
        let Some(node) = audio.c_media_node.as_deref() else {
            return;
        };
        let Some(p::TLTimeTargetElementChoiceChoice::SndTgt(sound)) =
            node.tgt_el.as_deref().and_then(|t| t.choice.as_ref())
        else {
            return;
        };
        let Some(rel) = sound.r_embed.clone() else {
            self.unplayed(None, "a sound (p:sndTgt) naming no relationship");
            return;
        };
        let conds = node.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref());
        if let Some(begin) = begin_of(conds, parent, ids) {
            self.sound_call(begin, rel, MediaCall::Sound, out);
        }
    }

    /// A call to the slide's sounds at `begin`: `MediaCall::Sound` of the sound whose
    /// relationship is `rel`, or `MediaCall::StopSounds`. It draws nothing and holds no step.
    fn sound_call(&mut self, begin: f64, rel: String, call: MediaCall, out: &mut Vec<Behaviour>) {
        self.order += 1;
        out.push(Behaviour {
            timing: Timing::once(begin, 1.0),
            target: rel,
            action: Action::Command(call),
            order: self.order,
        });
    }

    fn effect(
        &mut self,
        b: &p::TLAnimateEffectBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let target = at.as_ref().map(|a| a.1.clone());
        // PowerPoint 16.114 draws nothing for the `image` filter, with or without a property
        // list: its Transparency emphasis writes it beside the `style.opacity` set that does
        // the fading (`testing/vrt/cases/playback-motion`).
        if b.filter.as_deref().is_some_and(|f| f.trim() == "image") {
            return;
        }
        let filter = b.filter.as_deref().and_then(FilterSpec::parse);
        if b.pr_lst.is_some() {
            self.unplayed(target.as_deref(), "p:animEffect's property list (prLst)");
        }
        let entering = match &b.transition {
            Some(p::TLAnimateEffectTransition::In) | None => true,
            Some(p::TLAnimateEffectTransition::Out) => false,
            Some(_) => {
                self.unplayed(target.as_deref(), "p:animEffect with transition=\"none\"");
                return;
            }
        };
        let Some(filter) = filter else {
            self.unplayed(
                target.as_deref(),
                "a p:animEffect filter the playback does not draw",
            );
            return;
        };
        self.push(out, at, Action::Filter { filter, entering });
    }

    fn motion(
        &mut self,
        b: &p::TLAnimateMotionBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let target = at.as_ref().map(|a| a.1.clone());
        // `rAng` and `p:rCtr` are the editor's record of a path turned on the slide; the path's
        // points are already written turned, and PowerPoint 16.114 moves the shape along them
        // alone (`testing/vrt/cases/playback-motion`).
        let from_slide = b.origin == Some(p::TLAnimateMotionBehaviorOrigin::Parent);
        let point = |p: &Option<Box<p::TLPoint>>| {
            p.as_deref().map(|p| Pair {
                x: p.x.map_or(0.0, |v| v.0 as f64 / 100_000.0),
                y: p.y.map_or(0.0, |v| v.0 as f64 / 100_000.0),
            })
        };
        let points = match b.path.as_deref() {
            Some(path) => match crate::path::motion_points(path) {
                Some(points) => points,
                None => {
                    self.unplayed(target.as_deref(), "a motion path that does not read");
                    return;
                }
            },
            None => {
                let from = point(&b.from).unwrap_or(Pair { x: 0.0, y: 0.0 });
                match (point(&b.to), point(&b.by)) {
                    (Some(to), _) => vec![from, to],
                    (None, Some(by)) => vec![
                        from,
                        Pair {
                            x: from.x + by.x,
                            y: from.y + by.y,
                        },
                    ],
                    (None, None) => return,
                }
            }
        };
        self.push(
            out,
            at,
            Action::Motion {
                path: points,
                from_slide,
            },
        );
    }

    fn rotate(
        &mut self,
        b: &p::TLAnimateRotationBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let deg = |a: Option<Angle>| a.map(|a| a.0 as f64 / 60_000.0);
        self.push(
            out,
            at,
            Action::Rotate {
                from: deg(b.from),
                to: deg(b.to),
                by: deg(b.by),
            },
        );
    }

    fn scale(
        &mut self,
        b: &p::TLAnimateScaleBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        // PowerPoint 16.114 stretches a shape's text with the shape whether `zoomContents` is
        // set or not (`testing/vrt/cases/playback-motion`), as the stretch here does.
        let factor = |p: &Option<Box<p::TLPoint>>| {
            p.as_deref().map(|p| Pair {
                x: p.x.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
                y: p.y.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
            })
        };
        self.push(
            out,
            at,
            Action::Scale {
                from: factor(&b.from),
                to: factor(&b.to),
                by: factor(&b.by),
            },
        );
    }

    fn colour(
        &mut self,
        b: &p::TLAnimateColorBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        let target = at.as_ref().map(|a| a.1.clone());
        if !matches!(
            property,
            Property::FillColour | Property::LineColour | Property::TextColour
        ) {
            self.unplayed(
                target.as_deref(),
                "p:animClr of a property that is not a colour",
            );
            return;
        }
        let space = match b.clr_spc {
            Some(p::TLAnimateColorSpace::Hsl) => ColourSpace::Hsl {
                clockwise: b.dir != Some(p::TLAnimateColorDirection::Ccw),
            },
            _ => ColourSpace::Rgb {
                reversed: b.dir == Some(p::TLAnimateColorDirection::Ccw),
            },
        };
        let percent = |v: Option<Percent>| v.map_or(0.0, |v| v.0 as f64 / 100_000.0);
        let by = b.by.as_deref().and_then(|by| match by.choice.as_ref()? {
            p::TLByAnimateColorTransformChoiceChoice::Rgb(rgb) => Some(ColourBy::Rgb([
                percent(rgb.r),
                percent(rgb.g),
                percent(rgb.b),
            ])),
            p::TLByAnimateColorTransformChoiceChoice::Hsl(hsl) => Some(ColourBy::Hsl {
                h: hsl.h.map_or(0.0, |a| a.0 as f64 / 21_600_000.0),
                s: percent(hsl.s),
                l: percent(hsl.l),
            }),
        });
        let from = self.colour_of(b.from.as_deref());
        let to = self.colour_of(b.to.as_deref());
        if to.is_none() && by.is_none() {
            self.unplayed(target.as_deref(), "a p:animClr with no colour to move to");
            return;
        }
        self.push(
            out,
            at,
            Action::Colour {
                property,
                space,
                from,
                to,
                by,
            },
        );
    }

    /// The one property a behaviour's attribute list names that the playback draws; `None`,
    /// reported, for another.
    fn property(
        &mut self,
        c_bhvr: Option<&p::TLCommonBehaviorData>,
        at: Option<&(Timing, String, usize)>,
    ) -> Option<Property> {
        at?;
        let names = c_bhvr
            .and_then(|c| c.attr_name_lst.as_deref())
            .map_or(&[][..], |l| &l.attr_name[..]);
        let target = at.map(|a| a.1.as_str());
        match names.iter().find_map(|n| Property::named(n)) {
            Some(p) => Some(p),
            None => {
                self.unplayed(
                    target,
                    "an animated property the playback does not draw (colour, text style)",
                );
                None
            }
        }
    }
}

/// The shape a media node draws only while it plays (`showWhenStopped="0"`, ECMA-376 Part 1,
/// 19.5.7).
fn hidden_when_stopped(node: &p::TimeNodeListChoiceChoice) -> Option<String> {
    let media = match node {
        p::TimeNodeListChoiceChoice::Audio(a) => a.c_media_node.as_deref()?,
        p::TimeNodeListChoiceChoice::Video(v) => v.c_media_node.as_deref()?,
        _ => return None,
    };
    if media.show_when_stopped != Some(false) {
        return None;
    }
    match media.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// The shape a behaviour's target names.
fn shape_target(c_bhvr: &p::TLCommonBehaviorData) -> Option<String> {
    match c_bhvr.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// Whether the main sequence's child `child` starts with the slide: a start condition other
/// than a click, such as PowerPoint's `evt="onBegin"` on the main sequence (`p:tn`) that it
/// writes beside `delay="indefinite"` for an effect that starts with or after the previous
/// one when nothing comes before it.
fn starts_with_slide(child: &p::TimeNodeListChoiceChoice, main: Option<i64>) -> bool {
    let p::TimeNodeListChoiceChoice::Par(par) = child else {
        return false;
    };
    let Some(conds) = par.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref()) else {
        return true;
    };
    conds.cond.iter().any(|c| {
        let timed = !matches!(c.delay, Some(p::TLTime::TLTimeIndefinite(_)));
        match (c.evt.as_ref(), &c.choice) {
            (None, None) => timed,
            (
                Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => timed && (main.is_none() || tn.val == main),
            (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => timed,
            _ => false,
        }
    })
}

/// The shape a trigger sequence starts on and the event it waits for: the first start condition
/// naming a shape (`p:spTgt`) with a pointer or sound event, or a media bookmark (`p14:bmkTgt`).
fn trigger_start(ctn: &p::TLCommonTimeNodeData) -> Option<(String, TriggerEvent)> {
    ctn.st_cond_lst.as_deref()?.cond.iter().find_map(|c| {
        let evt = c.evt.as_ref()?;
        let p::TLTimeConditionChoiceChoice::TgtEl(t) = c.choice.as_ref()? else {
            return None;
        };
        match (evt, t.choice.as_ref()?) {
            (p::TLTriggerEvent::OnMediaBookmark, p::TLTimeTargetElementChoiceChoice::BmkTgt(b)) => {
                Some((
                    b.spid?.to_string(),
                    TriggerEvent::MediaBookmark(b.bmk_name.clone()?),
                ))
            }
            (evt, p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => {
                Some((sp.spid.clone()?, TriggerEvent::on_shape(evt)?))
            }
            _ => None,
        }
    })
}

/// When a node with start conditions `conds` starts, its parent starting at `parent`; the
/// earliest condition that does not wait for an event outside the step. `None` when every one
/// waits (a click, a trigger, a media bookmark).
fn begin_of(
    conds: Option<&p::TLTimeConditionList>,
    parent: f64,
    ids: &BTreeMap<i64, (f64, Option<f64>)>,
) -> Option<f64> {
    let Some(conds) = conds else {
        return Some(parent);
    };
    conds
        .cond
        .iter()
        .filter_map(|c| {
            let delay = match &c.delay {
                Some(p::TLTime::Integer(d)) => *d as f64,
                Some(p::TLTime::TLTimeIndefinite(_)) => return None,
                Some(p::TLTime::Unknown(_)) => return None,
                None => 0.0,
            };
            let node = |id: Option<i64>| id.and_then(|id| ids.get(&id).copied());
            match (c.evt.as_ref(), &c.choice) {
                (None, None) => Some(parent + delay),
                (
                    Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => Some(node(tn.val).map_or(parent, |(b, _)| b) + delay),
                (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => {
                    Some(parent + delay)
                }
                (
                    Some(p::TLTriggerEvent::OnEnd | p::TLTriggerEvent::End),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => node(tn.val).and_then(|(_, e)| e).map(|e| e + delay),
                _ => None,
            }
        })
        .reduce(f64::min)
}

/// One play's length in ms; `None` for `indefinite` or none stated.
fn simple_ms(dur: Option<&p::TLTime>) -> Option<f64> {
    match dur {
        Some(p::TLTime::Integer(d)) => Some(*d as f64),
        _ => None,
    }
}

/// A node's fill: as stated, else SMIL's `auto`, which holds a node that states no length of
/// its own and removes one that does.
fn fill_of(fill: Option<&p::TLTimeNodeFillType>, timed: bool) -> Fill {
    match fill {
        Some(p::TLTimeNodeFillType::Hold | p::TLTimeNodeFillType::Freeze) => Fill::Hold,
        Some(p::TLTimeNodeFillType::Remove | p::TLTimeNodeFillType::Transition) => Fill::Remove,
        Some(_) | None if timed => Fill::Remove,
        Some(_) | None => Fill::Hold,
    }
}

impl Reader<'_> {
    /// A value of `p:to` or `p:val`, a colour resolved in the slide's palette.
    fn variant(&self, v: Option<&p::TLAnimVariant>) -> Option<Value> {
        Some(match v?.choice.as_ref()? {
            p::TLAnimVariantChoiceChoice::BoolVal(b) => {
                Value::Number(if b.val? { 1.0 } else { 0.0 })
            }
            p::TLAnimVariantChoiceChoice::IntVal(i) => Value::Number(i.val? as f64),
            p::TLAnimVariantChoiceChoice::FltVal(f) => Value::Number(f.val?.0),
            p::TLAnimVariantChoiceChoice::StrVal(s) => text_value(s.val.as_deref()?),
            p::TLAnimVariantChoiceChoice::ClrVal(c) => {
                Value::Colour(self.palette?.resolve(c.choice.as_ref()?).ok()?)
            }
        })
    }

    /// A colour of `p:from` or `p:to`, resolved in the slide's palette.
    fn colour_of(&self, c: Option<&a::Color3>) -> Option<ResolvedColor> {
        self.palette?.resolve(c?.choice.as_ref()?).ok()
    }
}

/// A string value: a number, a formula, or a word (`visible`, `hidden`).
fn text_value(s: &str) -> Value {
    if let Ok(n) = s.trim().parse::<f64>() {
        return Value::Number(n);
    }
    match Formula::parse(s) {
        Ok(f) => Value::Formula(f),
        Err(_) => Value::Text(s.trim().to_owned()),
    }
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
