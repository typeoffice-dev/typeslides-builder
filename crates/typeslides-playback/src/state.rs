//! The state of a slide's shapes at a position (`docs/design/playback.md`, 「위치마다 그리는
//! 상태」): every shape starts at rest, hidden when its first effect is an entrance; the
//! steps before the current one are evaluated at their end, the current one at its time, and
//! each trigger sequence played so far at its own time. Of two behaviours writing one
//! property, the one that started later wins, and `additive="sum"` adds to the value beneath.
//!
//! The state depends on the position alone, never on how the show reached it.

use std::collections::BTreeMap;

use typecore_color::ResolvedColor;

use crate::clock::MediaCall;
use crate::colour::{ColourSpace, ColourStep, colour};
use crate::filter::FilterSpec;
use crate::formula::{Draws, Inputs};
use crate::path::along;
use crate::targets::{Rest, Target};
use crate::time::Phase;
use crate::timeline::{
    Action, Behaviour, Calc, Key, NEXT_CLICK, Pair, Property, Step, Timeline, Unplayed, Value,
};

/// A position in a slide's playback.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At {
    /// The step: 0 for what plays when the slide starts, `k` for the k-th click.
    pub step: usize,
    /// The time into the step, in ms.
    pub t: u32,
    /// The trigger sequences played so far, in the order they were started.
    pub triggers: Vec<TriggerAt>,
}

impl At {
    /// Step `step` at `t` ms, no trigger sequence played.
    #[must_use]
    pub fn step(step: usize, t: u32) -> Self {
        Self {
            step,
            t,
            triggers: Vec::new(),
        }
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
    /// The filters drawing it.
    pub filters: Vec<ActiveFilter>,
    /// Its colours and text format, drawn by drawing the element again.
    pub style: Style,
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
    fn at_rest(rest: &Rest) -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            cx: rest.cx,
            cy: rest.cy,
            w: rest.w,
            h: rest.h,
            rot: rest.rot,
            scale: (1.0, 1.0),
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
/// approximately.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideState {
    pub shapes: BTreeMap<String, ShapeState>,
    pub approximated: Vec<Unplayed>,
}

/// One behaviour to evaluate: its sequence's rank, its time and the behaviour.
struct Pending<'t> {
    rank: usize,
    t: f64,
    behaviour: &'t Behaviour,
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
            b.timing
                .end()
                .filter(|e| e.is_finite())
                .unwrap_or(b.timing.begin + b.timing.simple.unwrap_or(0.0))
        })
        .fold(0.0, f64::max)
}

/// The time a behaviour of a step already passed is evaluated at: the step's settled time, or
/// past its end for one that lasts until the next click, which the next step has stopped.
fn passed(b: &Behaviour, settled: f64) -> f64 {
    if b.timing.cut.is_some_and(|(c, _)| c == NEXT_CLICK) {
        NEXT_CLICK
    } else {
        settled
    }
}

/// The state at `at` of the shapes `timeline` targets.
pub(crate) fn state(
    timeline: &Timeline,
    targets: &BTreeMap<String, Target>,
    size: (f64, f64),
    seed: u64,
    at: &At,
) -> SlideState {
    let mut pending = Vec::new();
    for (k, step) in timeline
        .steps
        .iter()
        .enumerate()
        .take(at.step.saturating_add(1))
    {
        let t = if k < at.step {
            settled(step)
        } else {
            f64::from(at.t)
        };
        let past = k < at.step;
        pending.extend(step.behaviours.iter().map(|b| Pending {
            rank: k,
            t: if past { passed(b, t) } else { t },
            behaviour: b,
        }));
    }
    let main_ranks = timeline.steps.len();
    let mut rank = main_ranks;
    for trigger in &at.triggers {
        let Some(sequence) = timeline.triggers.get(trigger.sequence) else {
            continue;
        };
        for (c, click) in sequence
            .clicks
            .iter()
            .enumerate()
            .take(trigger.click.saturating_add(1))
        {
            let t = if c < trigger.click {
                settled(click)
            } else {
                f64::from(trigger.t)
            };
            let past = c < trigger.click;
            pending.extend(click.behaviours.iter().map(|b| Pending {
                rank,
                t: if past { passed(b, t) } else { t },
                behaviour: b,
            }));
            rank += 1;
        }
    }
    // Later starts win: by sequence, then start, then document order.
    pending.sort_by(|a, b| {
        (a.rank, a.behaviour.timing.begin, a.behaviour.order)
            .partial_cmp(&(b.rank, b.behaviour.timing.begin, b.behaviour.order))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = SlideState::default();
    for spid in timeline.entering.iter().chain(&timeline.unshown) {
        if let Some(target) = targets.get(spid) {
            let mut s = ShapeState::at_rest(&target.rest);
            s.visible = false;
            out.shapes.insert(spid.clone(), s);
        }
    }
    let (sw, sh) = size;
    for p in pending {
        let b = p.behaviour;
        let Some(target) = targets.get(&b.target) else {
            continue;
        };
        if let Action::Command(call) = &b.action {
            // A media object hidden while stopped is drawn while its play command plays
            // (`showWhenStopped="0"`, ECMA-376 Part 1, 19.5.29).
            let plays = matches!(call, MediaCall::PlayFrom(_) | MediaCall::TogglePause);
            if plays
                && timeline.unshown.contains(&b.target)
                && matches!(b.timing.phase(p.t), Phase::Active(_))
                && let Some(shape) = out.shapes.get_mut(&b.target)
            {
                shape.visible = true;
            }
            continue;
        }
        let progress = match b.timing.phase(p.t) {
            Phase::Active(x) | Phase::Held(x) => x,
            Phase::Before | Phase::Gone => continue,
        };
        let rest = target.rest;
        let shape = out
            .shapes
            .entry(b.target.clone())
            .or_insert_with(|| ShapeState::at_rest(&rest));
        let inputs = Inputs {
            ppt_x: rest.cx / sw,
            ppt_y: rest.cy / sh,
            ppt_w: rest.w / sw,
            ppt_h: rest.h / sh,
            ppt_r: rest.rot,
            progress,
        };
        let mut draws = Sequence::seeded(seed, &target.key, b.order);
        match &b.action {
            Action::Set { property, value } => {
                apply(
                    shape,
                    *property,
                    value_of(value, &inputs, &mut draws),
                    false,
                    (sw, sh),
                );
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
                    (None, None) => continue,
                };
                if let Some(steps) = colour_steps(&mut shape.style, *property) {
                    steps.push(step);
                }
            }
            Action::Animate {
                property,
                calc,
                keys,
                sum,
            } => {
                let v = interpolate(
                    keys,
                    *calc,
                    progress,
                    &inputs,
                    &mut draws,
                    current(shape, *property, (sw, sh)),
                );
                apply(shape, *property, v, *sum, (sw, sh));
            }
            Action::Filter { filter, entering } => {
                if filter.approximated(!*entering) {
                    out.approximated.push(Unplayed {
                        target: Some(b.target.clone()),
                        what: "a slide filter leaving, drawn as its entrance run backwards",
                    });
                }
                if matches!(b.timing.phase(p.t), Phase::Active(_)) {
                    shape.filters.push(ActiveFilter {
                        spec: *filter,
                        progress,
                        leaving: !*entering,
                    });
                } else if !*entering {
                    // A held exit filter leaves the shape unseen.
                    shape.filters.push(ActiveFilter {
                        spec: *filter,
                        progress: 1.0,
                        leaving: true,
                    });
                }
            }
            Action::Motion { path, from_slide } => {
                let at = along(path, progress, sw, sh);
                if *from_slide {
                    // `origin="parent"`: the centre on the path's point from the slide's top
                    // left (`testing/vrt/cases/playback-motion`).
                    shape.cx = at.x * sw;
                    shape.cy = at.y * sh;
                } else {
                    let start = path.first().copied().unwrap_or(Pair { x: 0.0, y: 0.0 });
                    shape.cx += (at.x - start.x) * sw;
                    shape.cy += (at.y - start.y) * sh;
                }
            }
            Action::Rotate { from, to, by } => {
                let turn = match (from, to, by) {
                    (_, _, Some(by)) if to.is_none() => by * progress,
                    (Some(from), Some(to), _) => from + (to - from) * progress,
                    (None, Some(to), _) => to * progress,
                    _ => 0.0,
                };
                shape.rot += turn;
            }
            Action::Command(_) => {}
            Action::Scale { from, to, by } => {
                let axis = |f: Option<f64>, t: Option<f64>, b: Option<f64>| match (f, t, b) {
                    (_, _, Some(b)) if t.is_none() => 1.0 + (b - 1.0) * progress,
                    (f, Some(t), _) => {
                        let f = f.unwrap_or(1.0);
                        f + (t - f) * progress
                    }
                    _ => 1.0,
                };
                shape.scale.0 *= axis(from.map(|p| p.x), to.map(|p| p.x), by.map(|p| p.x));
                shape.scale.1 *= axis(from.map(|p| p.y), to.map(|p| p.y), by.map(|p| p.y));
            }
        }
    }
    out.approximated.sort();
    out.approximated.dedup();
    out
}

/// A property's value as it stands, in the units the timing tree writes it in.
fn current(shape: &ShapeState, property: Property, (sw, sh): (f64, f64)) -> Option<f64> {
    Some(match property {
        Property::X => shape.cx / sw,
        Property::Y => shape.cy / sh,
        Property::W => shape.w / sw,
        Property::H => shape.h / sh,
        Property::Rotation => shape.rot,
        Property::Opacity => shape.opacity,
        Property::FontSize => shape.style.size.unwrap_or(1.0),
        Property::Embedded(n) => shape
            .style
            .embedded
            .filter(|(at, _)| *at == n)
            .map_or(0.0, |(_, v)| v),
        Property::Visibility
        | Property::FillColour
        | Property::LineColour
        | Property::TextColour
        | Property::FillOn
        | Property::FillType
        | Property::LineOn
        | Property::FontWeight
        | Property::FontStyle
        | Property::Underline
        | Property::FontFamily => return None,
    })
}

/// What a computed value is: a number, a word or a colour.
#[derive(Clone, Debug, PartialEq)]
enum Computed {
    Number(f64),
    Word(String),
    Colour(ResolvedColor),
}

fn value_of(value: &Value, inputs: &Inputs, draws: &mut dyn Draws) -> Computed {
    match value {
        Value::Number(n) => Computed::Number(*n),
        Value::Formula(f) => Computed::Number(f.value(inputs, draws)),
        Value::Text(t) => Computed::Word(t.clone()),
        Value::Colour(c) => Computed::Colour(*c),
    }
}

/// The colour steps of `property` in `style`; `None` for a property that is not a colour.
fn colour_steps(style: &mut Style, property: Property) -> Option<&mut Vec<ColourStep>> {
    match property {
        Property::FillColour => Some(&mut style.fill),
        Property::LineColour => Some(&mut style.line),
        Property::TextColour => Some(&mut style.text),
        _ => None,
    }
}

/// The largest factor `style.fontSize` takes: a 1 pt run made the largest size `a:rPr@sz`
/// allows, 4000 pt.
const MAX_SIZE_FACTOR: f64 = 4000.0;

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
    if calc == Calc::Discrete || progress < first.at {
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

/// Writes `value` into `property`, or adds it for `sum`.
fn apply(
    shape: &mut ShapeState,
    property: Property,
    value: Computed,
    sum: bool,
    (sw, sh): (f64, f64),
) {
    let style = &mut shape.style;
    match (property, value) {
        (Property::Visibility, Computed::Word(w)) => shape.visible = w != "hidden",
        (Property::Visibility, Computed::Number(n)) => shape.visible = n != 0.0,
        (
            Property::FillColour | Property::LineColour | Property::TextColour,
            Computed::Colour(c),
        ) => {
            if let Some(steps) = colour_steps(style, property) {
                steps.push(ColourStep::Set(c));
            }
        }
        (Property::FillOn, Computed::Word(w)) => style.fill_on = Some(truth(&w)),
        (Property::FillOn, Computed::Number(n)) => style.fill_on = Some(n != 0.0),
        (Property::LineOn, Computed::Word(w)) => style.line_on = Some(truth(&w)),
        (Property::LineOn, Computed::Number(n)) => style.line_on = Some(n != 0.0),
        (Property::FontWeight, Computed::Word(w)) => style.bold = Some(w.trim() == "bold"),
        (Property::FontStyle, Computed::Word(w)) => style.italic = Some(w.trim() == "italic"),
        (Property::Underline, Computed::Word(w)) => style.underline = Some(truth(&w)),
        (Property::Underline, Computed::Number(n)) => style.underline = Some(n != 0.0),
        (Property::FontFamily, Computed::Word(w)) => style.family = Some(w),
        (Property::Embedded(n), Computed::Number(v)) if v.is_finite() => {
            let base = match style.embedded {
                Some((at, b)) if sum && at == n => b,
                _ => 0.0,
            };
            style.embedded = Some((n, base + v));
        }
        // A factor that is not a number is left out, and one past the largest text size a
        // run states (4000 pt) of the smallest (1 pt) is held there.
        (Property::FontSize, Computed::Number(v)) if v.is_finite() => {
            let base = if sum { style.size.unwrap_or(1.0) } else { 0.0 };
            style.size = Some((base + v).clamp(0.0, MAX_SIZE_FACTOR));
        }
        // A fill drawn as solid is what a fill colour draws: the fill type changes nothing more.
        (Property::FillType, _) => {}
        (_, Computed::Word(_) | Computed::Colour(_)) => {}
        (property, Computed::Number(v)) => {
            let slot = match property {
                Property::X => (&mut shape.cx, sw),
                Property::Y => (&mut shape.cy, sh),
                Property::W => (&mut shape.w, sw),
                Property::H => (&mut shape.h, sh),
                Property::Rotation => (&mut shape.rot, 1.0),
                Property::Opacity => (&mut shape.opacity, 1.0),
                _ => return,
            };
            let (field, unit) = slot;
            if sum {
                *field += v * unit;
            } else {
                *field = v * unit;
            }
            if property == Property::Opacity {
                shape.opacity = shape.opacity.clamp(0.0, 1.0);
            }
        }
    }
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
