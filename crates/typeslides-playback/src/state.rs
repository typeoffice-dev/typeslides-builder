//! The state of a slide's shapes at a position (`docs/design/playback.md`, 「위치마다 그리는
//! 상태」): every shape starts at rest, hidden when its first effect is an entrance; the
//! steps before the current one are evaluated at their end, but for one that had none when the
//! show moved on, which plays on; the current one is evaluated at its time, and each trigger
//! sequence played so far at its own. What two behaviours do to one property is [`Numbers`]'.
//!
//! The state depends on the position alone, what has come on the slide included ([`Course`]).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use typecore_color::ResolvedColor;

use crate::colour::{ColourSpace, ColourStep, colour, pass_through};
use crate::course::{Course, Run};
use crate::filter::FilterSpec;
use crate::formula::{Draws, Inputs, Measures};
use crate::path::{along, leaving};
use crate::standing::{Earlier, Numbers, Replays};
use crate::targets::{Rest, Target, pieces};
use crate::time::{NEXT_CLICK, Phase};
use crate::timeline::{Action, Behaviour, Calc, Key, Property, Step, Timeline, Unplayed, Value};

/// A position in a slide's playback.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At {
    /// The step: 0 for what plays when the slide starts, `k` for the k-th click.
    pub step: usize,
    /// The time into the step, in ms.
    pub t: u32,
    /// The trigger sequences played so far, in the order they were started.
    pub triggers: Vec<TriggerAt>,
    /// What has come on the slide, as the route of a running show keeps it
    /// ([`crate::Route::at`]), which `step`, `t` and `triggers` then agree with. Without it the
    /// steps before `step` stand at their ends, and nothing that waits for an event has started
    /// or ended.
    pub course: Option<Course>,
    /// How far the slide's recording has played, in ms from the end of the slide's transition: a
    /// timeline that holds the recorded strokes
    /// ([`with_recorded_ink`](crate::SlideTimeline::with_recorded_ink)) draws them up to there.
    /// `None` draws every stroke whole.
    pub recorded: Option<u32>,
}

impl At {
    /// Step `step` at `t` ms, no trigger sequence played and every recorded stroke whole.
    #[must_use]
    pub fn step(step: usize, t: u32) -> Self {
        Self {
            step,
            t,
            ..Self::default()
        }
    }

    /// This position with the slide's recording played `shown` ms far ([`At::recorded`]).
    #[must_use]
    pub fn with_recorded(mut self, shown: u32) -> Self {
        self.recorded = Some(shown);
        self
    }
}

/// A trigger sequence's place: its click `click` (from 0), `t` ms into it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TriggerAt {
    pub sequence: usize,
    pub click: usize,
    pub t: u32,
}

/// A filter of `p:animEffect` drawing a shape at a position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveFilter {
    pub spec: FilterSpec,
    /// The share of the filter's run played, 0 at its start and 1 at its end.
    pub progress: f64,
    /// Whether the filter is leaving (`transition="out"`), which PowerPoint plays backwards
    /// (`FilterSpec::reveal`).
    pub leaving: bool,
}

/// How one shape draws at a position.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeState {
    pub visible: bool,
    /// The shape's opacity (`style.opacity`), 0 to 1.
    pub opacity: f64,
    /// The centre, in slide px.
    pub cx: f64,
    pub cy: f64,
    /// The size, in slide px.
    pub w: f64,
    pub h: f64,
    /// The turn, in degrees clockwise.
    pub rot: f64,
    /// A stretch on top of the size (`p:animScale`), per axis.
    pub scale: (f64, f64),
    /// How far it leans (`xshear`, `yshear`): the share of a point's height over the centre it
    /// moves sideways by, and of its way from the centre it moves down by.
    pub shear: (f64, f64),
    /// The filters drawing it.
    pub filters: Vec<ActiveFilter>,
    /// Its colours and text format, drawn by drawing the element again.
    pub style: Style,
}

/// The most filters that draw one shape at a time, each through a mask of its own around those
/// before it. No slide of the decks measured plays more than 7 on one shape.
const MAX_FILTERS: usize = 32;

/// What a shape does not show of the changes a position gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LeftOut {
    /// Filters past the most that draw one shape ([`MAX_FILTERS`]).
    Filters,
    /// Changes of a colour that gave way to later ones ([`pass_through`]).
    Colours,
}

impl LeftOut {
    pub(crate) fn unplayed(self) -> Unplayed {
        Unplayed {
            target: None,
            what: match self {
                Self::Filters => {
                    "a shape more filters draw at a time than the playback draws one through, \
                     drawn through the first of them"
                }
                Self::Colours => {
                    "a colour more effects change at a time than the playback passes one through, \
                     changed by the last of them"
                }
            },
        }
    }
}

/// The colours and the text format a position gives a shape or a part of its text: each
/// colour as the steps it passes through from the colour it rests in, each format the value
/// the last effect set; empty or `None` where no effect changes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub fill: Vec<ColourStep>,
    pub line: Vec<ColourStep>,
    pub text: Vec<ColourStep>,
    /// `fill.on`, `stroke.on`.
    pub fill_on: Option<bool>,
    pub line_on: Option<bool>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    /// The text's size, a factor of its own.
    pub size: Option<f64>,
    pub family: Option<String>,
    /// A 3D model's embedded animation (`embeddedN`'s `N`) and how far it has played, 0 to 1.
    pub embedded: Option<(u16, f64)>,
}

impl Style {
    /// Whether nothing is changed.
    #[must_use]
    pub fn is_rest(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the text's format (not its colour) is changed.
    #[must_use]
    pub fn formats_text(&self) -> bool {
        self.bold.is_some()
            || self.italic.is_some()
            || self.underline.is_some()
            || self.size.is_some()
            || self.family.is_some()
    }
}

impl ShapeState {
    pub(crate) fn at_rest(rest: &Rest) -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            cx: rest.cx,
            cy: rest.cy,
            w: rest.w,
            h: rest.h,
            rot: rest.rot,
            scale: (1.0, 1.0),
            shear: (0.0, 0.0),
            filters: Vec::new(),
            style: Style::default(),
        }
    }

    /// Whether the shape draws as it rests.
    #[must_use]
    pub fn is_rest(&self, rest: &Rest) -> bool {
        *self == Self::at_rest(rest)
    }

    /// Whether the shape stands, shows and is filtered as it rests, whatever its colours and
    /// text format: its group needs no wrapping.
    #[must_use]
    pub fn stands_at_rest(&self, rest: &Rest) -> bool {
        Self {
            style: Style::default(),
            ..self.clone()
        } == Self::at_rest(rest)
    }
}

/// Every targeted shape's state at a position, by `p:spTgt@spid`, and what of it is drawn
/// approximately or, with what has come on the slide, not played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideState {
    pub shapes: BTreeMap<String, ShapeState>,
    pub approximated: Vec<Unplayed>,
}

/// One behaviour to evaluate: its sequence's rank, its time and the behaviour.
pub(crate) struct Pending<'t> {
    rank: usize,
    t: f64,
    pub behaviour: &'t Behaviour,
    /// What it plays on: a range over several lines is a target a line, each played alike.
    id: &'t str,
    target: &'t Target,
}

/// When a step has settled: the end of its last behaviour, or for one that plays without an
/// end, the end of its first play.
pub(crate) fn settled(step: &Step) -> f64 {
    if let Some(end) = step.end {
        return end;
    }
    step.behaviours
        .iter()
        .map(|b| {
            b.time
                .end()
                .filter(|e| e.is_finite())
                .unwrap_or(b.time.first_end())
        })
        .fold(0.0, f64::max)
}

/// The time a behaviour of a step already passed is evaluated at: the step's settled time, or
/// the next click for one that click stops or starts.
fn passed(b: &Behaviour, settled: f64) -> f64 {
    if b.time.lasts_until_next_click() || b.time.begin() == NEXT_CLICK {
        NEXT_CLICK
    } else {
        settled
    }
}

/// A step, or a click of a trigger sequence, a position has started.
pub(crate) struct Started<'t> {
    pub step: &'t Step,
    /// The time into it; `None` for one the show moved on from, which stands at its end.
    pub t: Option<f64>,
    /// Its place among those started: the values of a later one win.
    rank: usize,
    /// For one that stands at its end, the time what nothing ends has played for.
    slide: Option<f64>,
}

impl Started<'_> {
    /// Whether something in a step that stands at its end plays on, which nothing ends.
    pub(crate) fn plays_on(&self) -> bool {
        self.slide.is_some() && self.step.behaviours.iter().any(|b| b.time.end().is_none())
    }

    /// The time each of its behaviours is evaluated at.
    fn times(&self) -> impl Iterator<Item = (&Behaviour, f64)> {
        let settled = settled(self.step);
        self.step.behaviours.iter().map(move |b| {
            let t = match (self.t, self.slide) {
                (Some(t), _) => t,
                (None, Some(t)) if b.time.end().is_none() => t,
                (None, _) => passed(b, settled),
            };
            (b, t)
        })
    }
}

/// Every step and every click of a trigger sequence `at` has started, and what plays beside them.
pub(crate) fn started<'t>(timeline: &'t Timeline, at: &At) -> Vec<Started<'t>> {
    let mut out = Vec::new();
    let course = at.course.as_ref();
    let slide = course.map(|course| f64::from(course.now));
    // What plays beside the sequences started with the slide, as step 0 did.
    out.push(Started {
        step: &timeline.beside,
        t: match (course, at.step) {
            (Some(course), _) => Some(f64::from(course.now)),
            (None, 0) => Some(f64::from(at.t)),
            (None, _) => None,
        },
        rank: 0,
        slide,
    });
    // How long ago a step started that plays on: one the show moved on from that had no end.
    let plays_on = |step: &Step, run: Option<&Run>| -> Option<f64> {
        let run = run?;
        if step.runs_on || step.end.is_none() {
            run.since(course?.now)
        } else {
            None
        }
    };
    for (k, step) in timeline
        .steps
        .iter()
        .enumerate()
        .take(at.step.saturating_add(1))
    {
        let run = course.and_then(|course| course.steps.get(k));
        let over = k < at.step || run.is_some_and(|run| run.passed.is_some());
        out.push(Started {
            step,
            t: if over {
                plays_on(step, run)
            } else {
                Some(f64::from(at.t))
            },
            rank: k,
            slide,
        });
    }
    let mut rank = timeline.steps.len();
    let mut click = |step: &'t Step, t: Option<f64>| {
        out.push(Started {
            step,
            t,
            rank,
            slide: None,
        });
        rank += 1;
    };
    match course {
        Some(course) => {
            for (sequence, runs) in course.triggers.iter() {
                let Some(sequence) = timeline.triggers.get(sequence) else {
                    continue;
                };
                for (step, run) in sequence.clicks.iter().zip(runs) {
                    let t = match run.passed {
                        Some(_) => plays_on(step, Some(run)),
                        None => run.since(course.now),
                    };
                    click(step, t);
                }
            }
        }
        None => {
            for trigger in &at.triggers {
                let Some(sequence) = timeline.triggers.get(trigger.sequence) else {
                    continue;
                };
                let clicks = sequence.clicks.iter().enumerate();
                for (c, step) in clicks.take(trigger.click.saturating_add(1)) {
                    click(step, (c == trigger.click).then(|| f64::from(trigger.t)));
                }
            }
        }
    }
    out
}

/// The state at `at` of the shapes `timeline` targets.
pub(crate) fn state(
    timeline: &Timeline,
    targets: &BTreeMap<String, Target>,
    size: (f64, f64),
    seed: u64,
    at: &At,
) -> SlideState {
    replayed(timeline, targets, size, seed, at, &mut Replays::default())
}

/// [`state`], what its changes without a start took counted in `replays`.
pub(crate) fn replayed(
    timeline: &Timeline,
    targets: &BTreeMap<String, Target>,
    size: (f64, f64),
    seed: u64,
    at: &At,
    replays: &mut Replays,
) -> SlideState {
    let steps = started(timeline, at);
    let mut pending: Vec<Pending<'_>> = steps
        .iter()
        .flat_map(|started| {
            started.times().flat_map(move |(behaviour, t)| {
                pieces(targets, &behaviour.target).map(move |(id, target)| Pending {
                    rank: started.rank,
                    t,
                    behaviour,
                    id,
                    target,
                })
            })
        })
        .collect();
    // Later starts win: by sequence, then start, then document order.
    pending.sort_by(|a, b| {
        (a.rank, a.behaviour.time.begin(), a.behaviour.order)
            .partial_cmp(&(b.rank, b.behaviour.time.begin(), b.behaviour.order))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // The shapes some of whose changes set out from what the shape stands at.
    let following: BTreeSet<&str> = pending
        .iter()
        .filter(|p| p.behaviour.action.follows_on())
        .map(|p| p.id)
        .collect();
    let mut earlier: BTreeMap<&str, Earlier<'_>> = BTreeMap::new();
    let mut shapes: BTreeMap<&str, (ShapeState, Numbers)> = BTreeMap::new();
    let mut approximated = Vec::new();
    let mut left_out = BTreeSet::new();
    let at_rest = |target: &Target| {
        let rest = target.rest;
        (ShapeState::at_rest(&rest), Numbers::at_rest(rest, size))
    };
    for spid in timeline.entering.iter().chain(&timeline.unshown) {
        for (id, target) in pieces(targets, spid) {
            let mut hidden = at_rest(target);
            hidden.0.visible = false;
            shapes.insert(id, hidden);
        }
    }
    for p in &pending {
        let b = p.behaviour;
        if b.action == Action::Nothing {
            continue;
        }
        let phase = b.time.phase(p.t);
        if let Action::Command(call) = &b.action {
            // A media object hidden while stopped is drawn while its play command plays
            // (`showWhenStopped="0"`, ECMA-376 Part 1, 19.5.29).
            if call.plays()
                && timeline.unshown.contains(p.id)
                && matches!(phase, Phase::Active(_))
                && let Some((shape, _)) = shapes.get_mut(p.id)
            {
                shape.visible = true;
            }
            continue;
        }
        if phase == Phase::Before {
            continue;
        }
        let mut start = None;
        if following.contains(p.id) && b.action.moves() {
            let stands = || {
                let numbers = shapes.get(p.id).map(|(_, numbers)| numbers.clone());
                numbers.unwrap_or_else(|| Numbers::at_rest(p.target.rest, size))
            };
            let earlier = earlier
                .entry(p.id)
                .and_modify(|earlier| {
                    if !earlier.of(p.rank) {
                        *earlier = Earlier::new(p.rank, stands());
                    }
                })
                .or_insert_with(|| Earlier::new(p.rank, stands()));
            if b.action.follows_on() {
                start = earlier.at(b.time.begin(), seed, replays);
                if start.is_none() {
                    approximated.push(Unplayed {
                        target: Some(b.target.clone()),
                        what: "a change without a start beside too many others of its shape",
                    });
                    start = Some(Rc::new(stands()));
                }
            }
            earlier.keep(p, start.clone());
        }
        if phase == Phase::Gone {
            continue;
        }
        let (shape, numbers) = shapes.entry(p.id).or_insert_with(|| at_rest(p.target));
        left_out.extend(change(p, p.t, start.as_deref(), numbers, Some(shape), seed));
    }
    approximated.extend(left_out.into_iter().map(LeftOut::unplayed));
    approximated.sort();
    approximated.dedup();
    SlideState {
        shapes: shapes
            .into_iter()
            .map(|(id, (mut shape, numbers))| {
                numbers.give(&mut shape);
                (id.to_owned(), shape)
            })
            .collect(),
        approximated,
    }
}

/// Plays the behaviour of `p` as it stands `t` ms into its step: over the shape's `numbers`, one that
/// states no start from `start`, and over what else of its `shape` it changes, where that is asked for.
/// Answers what the shape does not show because of it.
pub(crate) fn change(
    p: &Pending<'_>,
    t: f64,
    start: Option<&Numbers>,
    numbers: &mut Numbers,
    shape: Option<&mut ShapeState>,
    seed: u64,
) -> Option<LeftOut> {
    let b = p.behaviour;
    let phase = b.time.phase(t);
    let (Phase::Active(progress) | Phase::Held(progress)) = phase else {
        return None;
    };
    let rest = measures(|property| numbers.resting(property));
    let inputs = Inputs {
        rest,
        start: start.map_or(rest, |start| measures(|property| start.value(property))),
        progress,
    };
    let mut draws = Sequence::seeded(seed, &p.target.key, b.order.order);
    // How far past its end the behaviour's bounce carries what comes there by `slope` a play.
    let bouncing = b.time.bouncing(t);
    let past = |slope: f64| bouncing.map_or(0.0, |bouncing| bouncing.past(slope));
    match &b.action {
        Action::Set { property, value } => {
            let value = value_of(value, &inputs, &mut draws);
            return apply(numbers, shape, *property, value, false);
        }
        Action::Colour {
            property,
            space,
            from,
            to,
            by,
        } => {
            let step = match (to, by) {
                (Some(to), _) => ColourStep::Toward {
                    from: *from,
                    to: *to,
                    space: *space,
                    progress,
                },
                (None, Some(by)) => ColourStep::By {
                    by: *by,
                    space: *space,
                    progress,
                },
                (None, None) => return None,
            };
            return recolour(&mut shape?.style, *property, step);
        }
        Action::Animate {
            property,
            calc,
            keys,
            sum,
        } => {
            let stood = start.and_then(|start| start.value(*property));
            let mut at =
                |progress: f64| interpolate(keys, *calc, progress, &inputs, &mut draws, stood);
            let mut v = at(progress);
            // It bounces by the whole change, however the last stretch between two values goes.
            if bouncing.is_some()
                && *calc != Calc::Discrete
                && let [first, .., last] = &keys[..]
                && let (Computed::Number(from), Computed::Number(to)) = (at(first.at), at(last.at))
                && let Computed::Number(v) = &mut v
            {
                *v += past(to - from);
            }
            return apply(numbers, shape, *property, v, *sum);
        }
        // A filter that has ended stays where it ended: one stopped halfway shows half
        // (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`), an entrance that ran
        // to its end the shape whole, through no filter.
        Action::Filter { filter, entering } => {
            let progress = progress.max(0.0);
            let whole = *entering && progress >= 1.0;
            if let Some(shape) = shape
                && (!whole || matches!(phase, Phase::Active(_)))
            {
                if shape.filters.len() >= MAX_FILTERS {
                    return Some(LeftOut::Filters);
                }
                shape.filters.push(ActiveFilter {
                    spec: *filter,
                    progress,
                    leaving: !*entering,
                });
            }
        }
        Action::Motion { path, from_slide } => {
            let mut at = along(path, progress);
            if bouncing.is_some() {
                let slope = leaving(path);
                at.x += past(slope.x);
                at.y += past(slope.y);
            }
            // `origin="parent"` puts the centre on the path's point from the slide's top left
            // (`testing/vrt/cases/playback-motion`).
            let from = if *from_slide {
                (0.0, 0.0)
            } else {
                (rest.x, rest.y)
            };
            numbers.put(Property::X, from.0 + at.x);
            numbers.put(Property::Y, from.1 + at.y);
        }
        Action::Rotate { from, to, by } => {
            let through =
                |start: f64, end: f64| start + (end - start) * progress + past(end - start);
            match (from, to, by) {
                (from, Some(to), _) => {
                    let stood = || start.and_then(|start| start.value(Property::Rotation));
                    let from = from.or_else(stood).unwrap_or(0.0);
                    numbers.put(Property::Rotation, through(from, *to));
                }
                (Some(from), None, Some(by)) => {
                    numbers.put(Property::Rotation, through(*from, from + by));
                }
                (None, None, Some(by)) => numbers.add(Property::Rotation, through(0.0, *by)),
                (_, None, None) => {}
            }
        }
        Action::Scale { from, to, by } => {
            let stood = start.map_or((1.0, 1.0), |start| start.scale);
            let axis =
                |now: &mut f64, stood: f64, f: Option<f64>, t: Option<f64>, b: Option<f64>| {
                    let through =
                        |start: f64, end: f64| start + (end - start) * progress + past(end - start);
                    match (f, t, b) {
                        (f, Some(to), _) => *now = through(f.unwrap_or(stood), to),
                        (Some(from), None, Some(by)) => *now = through(from, from * by),
                        (None, None, Some(by)) => *now *= through(1.0, by),
                        (_, None, None) => {}
                    }
                };
            let scale = &mut numbers.scale;
            axis(
                &mut scale.0,
                stood.0,
                from.map(|p| p.x),
                to.map(|p| p.x),
                by.map(|p| p.x),
            );
            axis(
                &mut scale.1,
                stood.1,
                from.map(|p| p.y),
                to.map(|p| p.y),
                by.map(|p| p.y),
            );
        }
        Action::Command(_) | Action::Nothing => {}
    }
    None
}

/// What a computed value is: a number, a word or a colour.
#[derive(Clone, Debug, PartialEq)]
enum Computed {
    Number(f64),
    Word(String),
    Colour(ResolvedColor),
}

/// The numbers a formula reads, as `of` tells them.
fn measures(of: impl Fn(Property) -> Option<f64>) -> Measures {
    let of = |property| of(property).unwrap_or_default();
    Measures {
        x: of(Property::X),
        y: of(Property::Y),
        w: of(Property::W),
        h: of(Property::H),
        r: of(Property::Rotation),
    }
}

fn value_of(value: &Value, inputs: &Inputs, draws: &mut dyn Draws) -> Computed {
    match value {
        Value::Number(n) => Computed::Number(*n),
        Value::Formula(f) => Computed::Number(f.value(inputs, draws)),
        Value::Text(t) => Computed::Word(t.clone()),
        Value::Colour(c) => Computed::Colour(*c),
    }
}

/// Passes the colours `property` names in `style` through `step`, and answers whether an earlier
/// change of one of them gave way to it ([`pass_through`]).
fn recolour(style: &mut Style, property: Property, step: ColourStep) -> Option<LeftOut> {
    let every = property == Property::Colours;
    let mut fits = true;
    if every || property == Property::FillColour {
        fits &= pass_through(&mut style.fill, step);
    }
    if every || property == Property::LineColour {
        fits &= pass_through(&mut style.line, step);
    }
    if every || property == Property::TextColour {
        fits &= pass_through(&mut style.text, step);
    }
    (!fits).then_some(LeftOut::Colours)
}

/// Whether a word reads as true (`true`, `on`, `1`).
fn truth(word: &str) -> bool {
    matches!(word.trim(), "true" | "on" | "1")
}

/// The value of `keys` at `progress`: between the two keys around it, linearly, or the last
/// one reached for `discrete` and for words; a key's `fmla` takes the value as `$`.
fn interpolate(
    keys: &[Key],
    calc: Calc,
    progress: f64,
    inputs: &Inputs,
    draws: &mut dyn Draws,
    underlying: Option<f64>,
) -> Computed {
    let number = |k: &Key, draws: &mut dyn Draws| match &k.value {
        Value::Number(n) if n.is_nan() => underlying
            .map(Computed::Number)
            .unwrap_or(Computed::Number(0.0)),
        other => value_of(other, inputs, draws),
    };
    let Some(first) = keys.first() else {
        return Computed::Number(0.0);
    };
    let index = keys.iter().rposition(|k| k.at <= progress).unwrap_or(0);
    let key = &keys[index];
    let next = keys.get(index + 1);
    let here = number(key, draws);
    let formula = |v: Computed, k: &Key, draws: &mut dyn Draws| match (&k.formula, v) {
        (Some(f), Computed::Number(x)) => Computed::Number(f.value(
            &Inputs {
                progress: x,
                ..*inputs
            },
            draws,
        )),
        (_, v) => v,
    };
    // Before a first key inside the play the value is that key's. A play taken back before its
    // start goes on along its first stretch.
    if calc == Calc::Discrete || (progress < first.at && first.at > 0.0) {
        return formula(here, key, draws);
    }
    let Some(next) = next else {
        return formula(here, key, draws);
    };
    let there = number(next, draws);
    match (here, there) {
        (Computed::Number(a), Computed::Number(b)) => {
            let span = next.at - key.at;
            let u = if span > 0.0 {
                (progress - key.at) / span
            } else {
                1.0
            };
            formula(Computed::Number(a + (b - a) * u), key, draws)
        }
        (Computed::Colour(a), Computed::Colour(b)) => {
            let span = next.at - key.at;
            let u = if span > 0.0 {
                (progress - key.at) / span
            } else {
                1.0
            };
            Computed::Colour(colour(
                &[ColourStep::Toward {
                    from: Some(a),
                    to: b,
                    space: ColourSpace::Rgb { reversed: false },
                    progress: u,
                }],
                a,
            ))
        }
        (here, _) => here,
    }
}

/// Puts `property` at `value`, or adds it for `sum`: a number of the shape's, else what its `shape`
/// shows. Answers whether an earlier change of a colour gave way to it ([`recolour`]).
fn apply(
    numbers: &mut Numbers,
    shape: Option<&mut ShapeState>,
    property: Property,
    value: Computed,
    sum: bool,
) -> Option<LeftOut> {
    if let Computed::Number(v) = value
        && numbers.resting(property).is_some()
    {
        if sum {
            numbers.add(property, v);
        } else {
            numbers.put(property, v);
        }
        return None;
    }
    let shape = shape?;
    let style = &mut shape.style;
    match (property, value) {
        (Property::Visibility, Computed::Word(w)) => shape.visible = w != "hidden",
        (Property::Visibility, Computed::Number(n)) => shape.visible = n != 0.0,
        (
            Property::FillColour | Property::LineColour | Property::TextColour | Property::Colours,
            Computed::Colour(c),
        ) => return recolour(style, property, ColourStep::Set(c)),
        (Property::FillOn, Computed::Word(w)) => style.fill_on = Some(truth(&w)),
        (Property::FillOn, Computed::Number(n)) => style.fill_on = Some(n != 0.0),
        (Property::LineOn, Computed::Word(w)) => style.line_on = Some(truth(&w)),
        (Property::LineOn, Computed::Number(n)) => style.line_on = Some(n != 0.0),
        (Property::FontWeight, Computed::Word(w)) => style.bold = Some(w.trim() == "bold"),
        (Property::FontStyle, Computed::Word(w)) => style.italic = Some(w.trim() == "italic"),
        (Property::Underline, Computed::Word(w)) => style.underline = Some(truth(&w)),
        (Property::Underline, Computed::Number(n)) => style.underline = Some(n != 0.0),
        (Property::FontFamily, Computed::Word(w)) => style.family = Some(w),
        // Neither a word for a number nor a number for a word changes anything, and a fill drawn as
        // solid is what a fill colour draws: the fill type changes nothing more.
        _ => {}
    }
    None
}

/// The values `rand` draws for one behaviour in one show: SplitMix64 seeded by the show's seed,
/// the target's key (from its provenance) and the behaviour's place. A behaviour draws the same
/// values at every position of the show, so a frame never jumps; another show seed draws others,
/// as PowerPoint, which takes `rand` from a system random source, draws others in every show.
struct Sequence(u64);

impl Sequence {
    fn seeded(seed: u64, key: &str, order: usize) -> Self {
        // FNV-1a over the seed, the key and the order.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in seed
            .to_le_bytes()
            .into_iter()
            .chain(key.bytes())
            .chain((order as u64).to_le_bytes())
        {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        Self(h)
    }
}

impl Draws for Sequence {
    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}
