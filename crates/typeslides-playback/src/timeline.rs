//! A slide's timing tree (`p:timing`) read into its click steps and trigger sequences, each
//! a list of behaviours with their times (`docs/design/playback.md`, 「타이밍 트리에서 단계로」).
//!
//! The main sequence's children are the steps: a child whose start waits for a click is a
//! click step, and a first child that starts with the slide is step 0. Inside a step every
//! time node is given its start and its end from the step's start, and every behaviour
//! (`p:set`, `p:anim`, `p:animEffect`, `p:animMotion`, `p:animRot`, `p:animScale`) is kept
//! with its time, its target and what it changes. What the timeline reads and does not play
//! is reported ([`Unplayed`]), never dropped silently.

mod again;
mod behaviours;
mod conditions;
mod given;
mod iterate;
mod kept;
mod onward;
mod reader;
mod spans;
mod started;
mod starts;
mod work;

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::Range;
use std::sync::Arc;

use typecore_color::ResolvedColor;
use typecore_model::resolve::Palette;
use typecore_text::units::TextUnit;
use typeslides_model::schema::p;
use typeslides_model::timing::repaired_by_powerpoint;

use crate::clock::MediaCall;
use crate::colour::{ColourBy, ColourSpace};
use crate::course::{Awaited, Course};
use crate::ends;
use crate::filter::FilterSpec;
use crate::formula::Formula;
use crate::graphic::GraphicTarget;
use crate::input::TriggerEvent;
use crate::targets::ShapeText;
use crate::time::Nested;
use again::MAX_AGAIN;
use conditions::Standing;
#[cfg(test)]
pub(crate) use iterate::MAX_COPIES;
use kept::Left;
pub(crate) use kept::Memo;
use reader::{Found, Reader, children, hidden_when_stopped, join, stop};
pub(crate) use spans::Span;
pub(crate) use work::{Copies, weight};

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

impl Value {
    /// Whether the value is told from what the shape stands at as the behaviour begins: it is that
    /// itself, which stands for a start the behaviour does not state, or a formula that reads it.
    fn follows_on(&self) -> bool {
        match self {
            Self::Number(n) => n.is_nan(),
            Self::Formula(formula) => formula.follows_on(),
            Self::Text(_) | Self::Colour(_) => false,
        }
    }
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
    /// `xshear`: how far the shape leans, a share of its height.
    ShearX,
    /// `yshear`: the same of its width.
    ShearY,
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
    /// Whether the property's values are numbers.
    fn is_number(self) -> bool {
        matches!(
            self,
            Self::X
                | Self::Y
                | Self::W
                | Self::H
                | Self::Rotation
                | Self::Opacity
                | Self::FontSize
                | Self::Embedded(_)
        )
    }

    /// The property the attribute `name` names, whatever its case ([MS-OI29500] 2.1.1144).
    fn named(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "ppt_x" => Self::X,
            "ppt_y" => Self::Y,
            "ppt_w" => Self::W,
            "ppt_h" => Self::H,
            "r" | "style.rotation" | "ppt_r" => Self::Rotation,
            "xshear" => Self::ShearX,
            "yshear" => Self::ShearY,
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

impl Action {
    /// Whether the behaviour reads what the shape stands at as it begins: it says where it ends and
    /// not where it starts, or names a property without its mark (`ppt_x`).
    pub(crate) fn follows_on(&self) -> bool {
        match self {
            Self::Set { value, .. } => value.follows_on(),
            Self::Animate { keys, .. } => keys.iter().any(|k| {
                let formula = k.formula.as_ref();
                k.value.follows_on() || formula.is_some_and(Formula::follows_on)
            }),
            Self::Rotate { from, to, .. } => from.is_none() && to.is_some(),
            Self::Scale { from, to, .. } => from.is_none() && to.is_some(),
            _ => false,
        }
    }

    /// Whether the behaviour changes a number of the shape: its place, its size, its turn, its
    /// opacity.
    pub(crate) fn moves(&self) -> bool {
        matches!(
            self,
            Self::Set { .. }
                | Self::Animate { .. }
                | Self::Motion { .. }
                | Self::Rotate { .. }
                | Self::Scale { .. }
        )
    }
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
    /// slide fractions from where it rests, or (`from_slide`, `origin="parent"`) its centre
    /// placed on the path's points measured from the slide's top left.
    Motion { path: Vec<Pair>, from_slide: bool },
    /// `p:animRot`: a turn from `from` to `to` or, without `to`, on by `by`, in degrees.
    Rotate {
        from: Option<f64>,
        to: Option<f64>,
        by: Option<f64>,
    },
    /// `p:animScale`: a stretch from `from` to `to` or, without `to`, to `by` times where it
    /// starts, each axis a factor.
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
    /// Nothing on the slide, for as long as the behaviour lasts: a property the playback does not
    /// draw, or a filter PowerPoint shows the target whole through. The step lasts as long.
    Nothing,
}

/// One behaviour of a step: its time, its target shape and what it changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Behaviour {
    pub time: Nested,
    /// `p:spTgt@spid`.
    pub target: String,
    pub action: Action,
    /// The behaviour's place in the timing tree: of two behaviours that start together, the later
    /// one's value wins.
    pub order: Place,
}

/// A behaviour's place in the timing tree, in document order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    /// The step, the trigger click or what plays beside them it stands in, in reading order.
    pub strand: usize,
    /// Its number in it, from that of the strand's first behaviour before anything had come on the
    /// slide. What random effects draw hangs on it, so nothing that comes changes that.
    pub order: usize,
}

/// One step: the behaviours a click (or the slide's start, for step 0) plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Step {
    pub behaviours: Vec<Behaviour>,
    /// When the step's last behaviour ends, from the step's start; `None` when one plays
    /// until something else ends it, or a node may still start.
    pub end: Option<f64>,
    /// How long after the end of the step before it the step starts by itself, in ms; `None`
    /// for one that waits for a click.
    pub after: Option<f64>,
    /// Whether the step, already moved on from, plays on: it had no end when the click came, or
    /// its sequence plays every step on.
    pub runs_on: bool,
}

impl Behaviour {
    /// When it stops the sounds playing, for one that does.
    fn stops_sounds(&self) -> Option<f64> {
        (self.action == Action::Command(MediaCall::StopSounds)).then(|| self.time.begin())
    }
}

impl Step {
    /// Takes the end of the step's behaviours; `open` when a node may still start. One that lasts
    /// until the next click ends at no time the step knows.
    fn settle(&mut self, open: bool) {
        self.end = if open {
            None
        } else {
            self.behaviours.iter().try_fold(0.0_f64, |end, b| {
                b.time.end().filter(|e| e.is_finite()).map(|e| end.max(e))
            })
        };
    }

    /// The step as its sequence leaves it.
    fn leave(&mut self, left: Left) {
        self.after = left.after;
        self.runs_on = left.runs_on;
        if let Some((at, fill)) = left.stopped {
            stop(&mut self.behaviours, at, fill);
            self.end = Some(at);
        }
    }

    /// Whether it is the step of a slide nothing starts with.
    fn plays_nothing(&self) -> bool {
        self.behaviours.is_empty() && self.end == Some(0.0) && !self.runs_on
    }

    /// Plays `other` with this step.
    fn join(&mut self, other: &Step) {
        self.behaviours.extend(other.behaviours.iter().cloned());
        self.end = self.end.zip(other.end).map(|(a, b)| a.max(b));
        self.runs_on |= other.runs_on;
    }
}

/// Holds each step, and each click of a trigger sequence, until the effect sounds it plays have
/// played their files out: PowerPoint 16.114's movie kept a slide whose effect sound played 4 s
/// for those 4 s past its `advTm` of 3 s, and started the next click only after it
/// (`testing/powerpoint-probes/effect-sound`). `lengths` holds each sound's length by its
/// relationship; a sound of no known length holds nothing.
pub(crate) fn hold_for_sounds(timeline: &mut Timeline, lengths: &BTreeMap<String, f64>) {
    for step in timeline.each_step_mut() {
        let sounds = step.behaviours.iter().filter_map(|b| {
            let sounds = b.action == Action::Command(MediaCall::Sound);
            Some(b.time.begin() + lengths.get(&b.target).filter(|_| sounds)?)
        });
        let last = sounds.reduce(f64::max);
        if let (Some(end), Some(last)) = (step.end, last)
            && last > end
        {
            Arc::make_mut(step).end = Some(last);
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
    /// What the event does once the sequence has started.
    pub restart: Option<p::TLTimeNodeRestartType>,
    pub clicks: Vec<Arc<Step>>,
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

    /// The paragraphs of `text` it covers.
    pub fn within(&self, text: &ShapeText) -> Range<usize> {
        let end = self.last.saturating_add(1).min(text.paragraphs.len());
        self.first.min(end)..end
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
    /// Whether each line of them plays about its own middle; else all of them about one.
    pub by_line: bool,
    /// The behaviours that name them where they play by line: each plays on every line.
    pub named: Copies,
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
    pub steps: Vec<Arc<Step>>,
    /// How many of the clicks are of the master and the layout, which come before the slide's own.
    pub inherited_clicks: usize,
    pub triggers: Vec<Trigger>,
    /// What plays beside the sequences, from the slide's start for as long as it is shown.
    pub beside: Arc<Step>,
    /// What nodes of the slide wait for while the show runs: the timeline is read again with
    /// what came of it.
    pub awaits: BTreeSet<Awaited>,
    /// Whether a node is timed by one of another step, which starts at a time only the show
    /// tells.
    pub linked: bool,
    /// Whether moving on from a step does other than take it to its end (`p:seq` without
    /// `nextAc="seek"`), so what it leaves depends on when the show moved on.
    pub leaves_steps: bool,
    /// Whether the show going back plays the last step a click started again, the timed ones after
    /// it taken back with it (`p:seq@prevAc="skipTimed"`).
    pub skips_timed: bool,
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
    /// The chart parts and the shape backgrounds behaviours target, by their id.
    pub graphics: BTreeMap<String, GraphicTarget>,
    /// The slide's own containers, by `p:cTn@id`: ids name a node within its part, so what plays
    /// from the layout and the master is not among them.
    pub spans: BTreeMap<i64, Span>,
    pub unplayed: Vec<Unplayed>,
    /// What reading it with what had come took, in the units of [`again::MAX_AGAIN`].
    pub took: usize,
    /// Whether `awaits`, read before anything came, holds all that nodes of the slide wait for at any
    /// time; without it one of them waits for something only once something else has come.
    pub awaits_all: bool,
    /// Of what is waited for, what nodes in the steps of its sequences wait for, whatever has come: how long
    /// a step plays hangs on nothing else that comes. Read before anything came.
    pub awaits_in_steps: BTreeSet<Awaited>,
    /// What of `unplayed` the slide reports only with what has come on it.
    pub arisen: Vec<Unplayed>,
}

impl Timeline {
    /// Every step, click of a trigger sequence and what plays beside them.
    fn each_step(&self) -> impl Iterator<Item = &Step> {
        self.steps
            .iter()
            .chain(self.triggers.iter().flat_map(|t| &t.clicks))
            .chain(std::iter::once(&self.beside))
            .map(Arc::as_ref)
    }

    /// `units` with the behaviours of the steps that name those that play line by line.
    fn named(&self, mut units: BTreeMap<String, UnitTarget>) -> BTreeMap<String, UnitTarget> {
        if units.values().any(|unit| unit.by_line) {
            for behaviour in self.each_step().flat_map(|step| &step.behaviours) {
                if let Some(unit) = units.get_mut(&behaviour.target)
                    && unit.by_line
                {
                    unit.named = unit.named.more(behaviour);
                }
            }
        }
        units
    }

    /// Every step, click of a trigger sequence and what plays beside them.
    fn each_step_mut(&mut self) -> impl Iterator<Item = &mut Arc<Step>> {
        self.steps
            .iter_mut()
            .chain(self.triggers.iter_mut().flat_map(|t| t.clicks.iter_mut()))
            .chain(std::iter::once(&mut self.beside))
    }

    /// The effect sounds the slide plays, as [`Level::sound`] names them.
    pub(crate) fn sounds(&self) -> impl Iterator<Item = &str> {
        self.each_step()
            .flat_map(|step| &step.behaviours)
            .filter(|b| b.action == Action::Command(MediaCall::Sound))
            .map(|b| b.target.as_str())
    }

    /// Whether the slide plays otherwise once something has come on it.
    pub(crate) fn waits(&self) -> bool {
        self.linked || self.leaves_steps || !self.awaits.is_empty()
    }
}

/// Whose a part of a slide's timing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    Master,
    Layout,
    Slide,
}

impl Level {
    /// What the slide knows the sound by that the part names by its relationship `rel`: the
    /// slide's own by the relationship, one of a part above with the part before it.
    pub fn sound(self, rel: &str) -> String {
        match self {
            Self::Master => format!("master:{rel}"),
            Self::Layout => format!("layout:{rel}"),
            Self::Slide => rel.to_owned(),
        }
    }
}

/// The timing of one part of a slide: its master's, its layout's or its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part<'t> {
    pub level: Level,
    pub timing: &'t p::SlideTiming,
    /// What the slide knows the part's shapes by; `None` for the slide's own part.
    pub names: Option<&'t BTreeMap<String, String>>,
}

impl<'t> Part<'t> {
    fn roots(&self) -> &'t [p::TimeNodeListChoiceChoice] {
        self.timing
            .tn_lst
            .as_deref()
            .map_or(&[][..], |l| &l.choice[..])
    }
}

/// Every time node of `parts`, those inside others and their after effects included.
fn nodes<'t>(parts: &[Part<'t>]) -> impl Iterator<Item = &'t p::TimeNodeListChoiceChoice> {
    let mut ahead: Vec<_> = parts.iter().flat_map(Part::roots).collect();
    iter::from_fn(move || {
        let node = ahead.pop()?;
        if let Some(ctn) = ends::time_node(node) {
            ahead.extend(children(ctn));
            ahead.extend(ctn.sub_tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]));
        }
        Some(node)
    })
}

/// Whether an effect of `parts` changes a colour, which the slide's palette resolves.
pub(crate) fn changes_colours(parts: &[Part<'_>]) -> bool {
    use p::TimeNodeListChoiceChoice as N;
    let colour = |value: Option<&p::TLAnimVariant>| {
        let choice = value.and_then(|value| value.choice.as_ref());
        matches!(choice, Some(p::TLAnimVariantChoiceChoice::ClrVal(_)))
    };
    nodes(parts).any(|node| match node {
        N::AnimClr(_) => true,
        N::Set(b) => colour(b.to.as_deref()),
        N::Anim(b) => {
            let list = b.tav_lst.as_deref().map_or(&[][..], |l| &l.tav[..]);
            list.iter().any(|tav| colour(tav.val.as_deref()))
        }
        _ => false,
    })
}

/// Reads the parts of a slide, its master's before its layout's before its own: the steps 0 of
/// all of them play together, and the clicks of an earlier part come before those of a later one
/// (PowerPoint 16.114 played a layout's click before the slide's,
/// `testing/powerpoint-probes/timing-tree`).
///
/// `course` is what has come on the slide; without it nothing that waits for something has
/// started or ended. `text` answers the text of a shape an effect plays word by word or letter by
/// letter, by the id the slide knows it by, and `palette` resolves the colours the parts name.
pub(crate) fn read(
    parts: &[Part<'_>],
    course: Option<&Course>,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
    palette: Option<&Palette>,
    memo: &mut Memo,
) -> Timeline {
    let mut before = Found {
        texts: BTreeMap::new(),
        standing: Standing::default(),
        again: false,
        work: 0,
    };
    let mut readings = 1;
    loop {
        let events = course.map(|c| &c.events[..]);
        let mut reader = Reader::new(text, palette, events, before, memo);
        reader.cut = course.is_some_and(|course| course.hurried);
        let mut out = read_once(parts, course, &mut reader);
        let found = reader.found();
        if found.again {
            // A slide that takes much work is not read over and over either.
            if found.work <= MAX_AGAIN && reader.memo.once(parts).read_on(readings) {
                before = found;
                readings += 1;
                continue;
            }
            reader.unplayed(
                None,
                "effects that wait for one another, timed as the last reading of the slide found them",
            );
        }
        match course {
            Some(_) => {
                let once = reader.memo.once(parts).units;
                out.took = once.saturating_mul(readings).saturating_add(found.work);
            }
            None => (out.awaits_all, out.awaits_in_steps) = reader.named_by_all(parts),
        }
        out.entering = reader
            .given
            .entering
            .into_all()
            .into_iter()
            .filter_map(|(spid, entering)| entering.then_some(spid))
            .collect();
        out.awaits = reader.awaits;
        out.linked = reader.linked;
        out.ranges = reader.given.ranges.into_all();
        out.units = out.named(reader.given.units.into_all());
        out.graphics = reader.given.graphics.into_all();
        out.spans = reader.spans;
        out.texts = found
            .texts
            .into_iter()
            .filter_map(|(spid, text)| Some((spid, text?)))
            .collect();
        out.unplayed = reader.unplayed;
        out.unplayed.sort();
        out.unplayed.dedup();
        return out;
    }
}

fn read_once<'t>(parts: &[Part<'t>], course: Option<&Course>, reader: &mut Reader<'t>) -> Timeline {
    let nothing = reader.memo.nothing();
    let mut out = Timeline {
        steps: vec![Arc::clone(&nothing)],
        beside: nothing,
        ..Timeline::default()
    };
    for (index, part) in parts.iter().enumerate() {
        // PowerPoint checks a slide's timing right after reading it and drops the whole tree when
        // the check fails, so the slide plays without effects (docs/design/playback.md,
        // 「시퀀스와 단계」).
        if repaired_by_powerpoint(part.timing).is_some() {
            reader.unplayed(
                None,
                "a timing tree PowerPoint drops on open: the slide plays without its timing",
            );
            continue;
        }
        reader.enter(index, part);
        let mut beside = Vec::new();
        for root in part.roots() {
            let (p::TimeNodeListChoiceChoice::Par(_), Some(ctn)) = (root, ends::container(root))
            else {
                reader.unplayed(None, "a timing tree whose root is not a p:par");
                continue;
            };
            reader.lasting.extend(ctn.id.map(|id| (index, id)));
            for child in children(ctn) {
                if part.names.is_none()
                    && let Some(spid) = hidden_when_stopped(child)
                {
                    out.unshown.insert(spid);
                }
                let p::TimeNodeListChoiceChoice::Seq(seq) = child else {
                    beside.push(child);
                    continue;
                };
                let Some(ctn) = seq.c_tn.as_deref() else {
                    continue;
                };
                match ctn.node_type {
                    Some(p::TLTimeNodeType::InteractiveSeq) if reader.starts_beside(ctn) => {
                        beside.push(child);
                    }
                    Some(p::TLTimeNodeType::MainSeq) => {
                        reader.main_sequence(seq, ctn, course, &mut out);
                    }
                    Some(p::TLTimeNodeType::InteractiveSeq) => {
                        reader.trigger_sequence(seq, ctn, course, &mut out);
                    }
                    _ => reader.unplayed(
                        None,
                        "a sequence that is neither the main sequence nor a trigger sequence",
                    ),
                }
            }
        }
        join(&mut out.beside, reader.beside(&beside));
        if part.names.is_some() {
            out.inherited_clicks = out.steps.len() - 1;
        }
    }
    out
}
