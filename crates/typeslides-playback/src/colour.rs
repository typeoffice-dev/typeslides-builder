//! Colour animation (`docs/design/playback.md`, 「동작이 바꾸는 값」): a fill's, a line's or a
//! text's colour set (`p:set` of a colour), moved towards a colour (`p:animClr` with `p:to`)
//! or offset (`p:animClr` with `p:by`) through RGB or HSL. A position keeps the steps that
//! act on a colour in the order they won, and the colour drawn is the colour the element rests
//! in passed through them, so a run of text in two colours keeps both under an offset.

use typecore_color::{Hsl, ResolvedColor, Rgb};

/// The space a colour moves through (`p:animClr@clrSpc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourSpace {
    /// Red, green and blue; `reversed` (`dir="ccw"`) runs the change from its end to its start,
    /// as PowerPoint does: PowerPoint 16.114 played a fill from blue to yellow with `dir="ccw"` as yellow to blue
    /// (`testing/vrt/cases/playback-directions`).
    Rgb { reversed: bool },
    /// Hue, saturation and lightness; the hue turns the way `clockwise` says.
    Hsl { clockwise: bool },
}

/// An offset a colour moves by (`p:animClr/p:by`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourBy {
    /// Red, green and blue, each a share of full scale (`p:rgb`).
    Rgb([f64; 3]),
    /// Hue in turns, saturation and lightness as shares of full scale (`p:hsl`).
    Hsl { h: f64, s: f64, l: f64 },
}

/// One change of a colour at a position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourStep {
    /// The colour, whatever it was.
    Set(ResolvedColor),
    /// From `from` (the colour beneath where `None`) towards `to`, `progress` of the way.
    Toward {
        from: Option<ResolvedColor>,
        to: ResolvedColor,
        space: ColourSpace,
        progress: f64,
    },
    /// The colour beneath offset by `progress` of `by`.
    By {
        by: ColourBy,
        space: ColourSpace,
        progress: f64,
    },
}

/// The most changes a colour keeps; every colour of an element drawn again passes through them. The
/// busiest slide of the decks measured holds 4 colour effects.
pub(crate) const MAX_STEPS: usize = 64;

/// Adds `step` to the changes a colour passes through. One that changes nothing is left out, and
/// one that does not build on the colour beneath stands for all before it. Past [`MAX_STEPS`] the
/// earliest gives way, which the answer `false` tells.
#[must_use]
pub(crate) fn pass_through(steps: &mut Vec<ColourStep>, step: ColourStep) -> bool {
    if !step.is_finite() {
        return true;
    }
    if !step.builds_on_beneath() {
        steps.clear();
    }
    let fits = steps.len() < MAX_STEPS;
    if !fits {
        steps.remove(0);
    }
    steps.push(step);
    fits
}

/// The changes that act on a colour, gathered from the last one back: those before one that does
/// not build on the colour beneath, or before the last [`MAX_STEPS`], do not.
#[derive(Default)]
pub(crate) struct Acting<'s> {
    steps: Vec<&'s ColourStep>,
}

impl<'s> Acting<'s> {
    /// Adds `earlier`, the changes made right before those gathered so far. `false` once one
    /// before them would act that is not kept.
    #[must_use]
    pub fn before(&mut self, earlier: &'s [ColourStep]) -> bool {
        for step in earlier.iter().rev() {
            if self.is_whole() {
                return true;
            }
            if self.steps.len() == MAX_STEPS {
                return false;
            }
            self.steps.push(step);
        }
        true
    }

    /// Whether no change before those gathered acts.
    pub fn is_whole(&self) -> bool {
        self.steps
            .last()
            .is_some_and(|first| !first.builds_on_beneath())
    }

    /// `rest` passed through the changes gathered, the earliest first.
    pub fn colour(&self, rest: ResolvedColor) -> ResolvedColor {
        self.steps
            .iter()
            .rev()
            .fold(rest, |colour, step| step.apply(colour))
    }
}

/// `rest` passed through `steps`, in order. A step whose progress or offset is not a number
/// changes nothing, and every channel stays within its range.
#[must_use]
pub fn colour(steps: &[ColourStep], rest: ResolvedColor) -> ResolvedColor {
    steps.iter().fold(rest, |c, step| step.apply(c))
}

impl ColourStep {
    /// The colour this step makes of `beneath`.
    fn apply(&self, beneath: ResolvedColor) -> ResolvedColor {
        if !self.is_finite() {
            return beneath;
        }
        match *self {
            Self::Set(c) => c,
            Self::Toward {
                from,
                to,
                space,
                progress,
            } => between(from.unwrap_or(beneath), to, space, progress),
            Self::By {
                by,
                space,
                progress,
            } => offset(beneath, by, space, progress),
        }
    }
}

impl ColourStep {
    /// Whether the colour it makes depends on the one beneath.
    fn builds_on_beneath(&self) -> bool {
        match self {
            Self::Set(_) | Self::Toward { from: Some(_), .. } => false,
            Self::Toward { from: None, .. } | Self::By { .. } => true,
        }
    }

    /// Whether every number of the step is finite.
    fn is_finite(&self) -> bool {
        match *self {
            Self::Set(c) => c.alpha.is_finite(),
            Self::Toward { progress, .. } => progress.is_finite(),
            Self::By { by, progress, .. } => {
                progress.is_finite()
                    && match by {
                        ColourBy::Rgb(c) => c.iter().all(|v| v.is_finite()),
                        ColourBy::Hsl { h, s, l } => {
                            h.is_finite() && s.is_finite() && l.is_finite()
                        }
                    }
            }
        }
    }
}

/// `progress` of the way from `a` to `b` through `space`.
fn between(a: ResolvedColor, b: ResolvedColor, space: ColourSpace, progress: f64) -> ResolvedColor {
    let progress = match space {
        ColourSpace::Rgb { reversed: true } => 1.0 - progress,
        _ => progress,
    };
    let alpha = a.alpha + (b.alpha - a.alpha) * progress;
    let rgb = match space {
        ColourSpace::Rgb { .. } => {
            let lerp = |x: u8, y: u8| f64::from(x) + (f64::from(y) - f64::from(x)) * progress;
            Rgb::new(
                byte(lerp(a.rgb.r, b.rgb.r)),
                byte(lerp(a.rgb.g, b.rgb.g)),
                byte(lerp(a.rgb.b, b.rgb.b)),
            )
        }
        ColourSpace::Hsl { clockwise } => {
            let (mut p, mut q) = (Hsl::from_rgb(a.rgb), Hsl::from_rgb(b.rgb));
            // A grey has no hue of its own: it takes the other end's, and the hue does not
            // turn (PowerPoint 16.114 took red to grey keeping red's hue, playback-colours).
            let grey = p.s == 0.0 || q.s == 0.0;
            if p.s == 0.0 {
                p.h = q.h;
            } else if q.s == 0.0 {
                q.h = p.h;
            }
            let turn = if grey {
                0.0
            } else {
                hue_turn(q.h - p.h, clockwise)
            };
            unit_rgb(Hsl::new(
                (p.h + turn * progress).rem_euclid(1.0),
                p.s + (q.s - p.s) * progress,
                p.l + (q.l - p.l) * progress,
            ))
        }
    };
    ResolvedColor { rgb, alpha }
}

/// `c` offset by `progress` of `by`, each channel kept within its range and the hue wrapped. The
/// hue turns the way `space` says by the offset taken within one turn: PowerPoint 16.114 played
/// 「보색 2」, a hue offset of -120 degrees clockwise, as a turn of 240 degrees forwards
/// (`testing/vrt/cases/playback-colours`).
fn offset(c: ResolvedColor, by: ColourBy, space: ColourSpace, progress: f64) -> ResolvedColor {
    let rgb = match by {
        ColourBy::Rgb([r, g, b]) => {
            let add = |x: u8, d: f64| byte(f64::from(x) + d * progress * 255.0);
            Rgb::new(add(c.rgb.r, r), add(c.rgb.g, g), add(c.rgb.b, b))
        }
        ColourBy::Hsl { h, s, l } => {
            let base = Hsl::from_rgb(c.rgb);
            // An offset of no hue holds the hue; any other turns the stated way.
            let clockwise = !matches!(space, ColourSpace::Hsl { clockwise: false });
            let turn = if h == 0.0 {
                0.0
            } else {
                hue_turn(h, clockwise)
            };
            unit_rgb(Hsl::new(
                (base.h + turn * progress).rem_euclid(1.0),
                (base.s + s * progress).clamp(0.0, 1.0),
                (base.l + l * progress).clamp(0.0, 1.0),
            ))
        }
    };
    ResolvedColor {
        rgb,
        alpha: c.alpha,
    }
}

/// The turn a hue change of `delta` (in turns) makes the way `clockwise` says, as PowerPoint
/// forces it: forwards, a
/// change of none or backwards gains a whole turn; backwards, a change forwards loses one, and a
/// change of none gains one. PowerPoint 16.114 turned red to dark red a whole turn forwards
/// both ways, an offset of +120 degrees counterclockwise -240 degrees and one of -120 degrees
/// clockwise +240 (`testing/vrt/cases/playback-directions`).
fn hue_turn(delta: f64, clockwise: bool) -> f64 {
    if clockwise {
        if delta <= 0.0 { delta + 1.0 } else { delta }
    } else if delta > 0.0 {
        delta - 1.0
    } else if delta == 0.0 {
        1.0
    } else {
        delta
    }
}

/// `hsl` in sRGB bytes.
fn unit_rgb(hsl: Hsl) -> Rgb {
    let [r, g, b] = hsl.to_unit_rgb();
    Rgb::new(byte(r * 255.0), byte(g * 255.0), byte(b * 255.0))
}

/// A channel value rounded to the nearest byte, kept within 0 to 255.
fn byte(v: f64) -> u8 {
    let v = libm::round(v.clamp(0.0, 255.0));
    v as u8
}
