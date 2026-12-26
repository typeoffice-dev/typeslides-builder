//! The outgoing slide as a cloth pulled up at its middle.

use crate::solid::Point3;

use super::Spot;

/// When the cloth of `prestige` is taken hold of, and how it goes: the angle its sides fold down by, in
/// radians, and how far it is pulled up, in slide heights, each a factor and a power of the time since.
const TAKEN: f64 = 0.512;
const FOLDING: (f64, f64) = (4.604, 1.129);
const PULLING: (f64, f64) = (14.16, 1.662);
/// Where it is held: from the slide's middle, in slide heights, how wide the bend about that place is, and
/// how much longer the cloth gets there, over the first part of the way.
const HELD: (f64, f64) = (-0.11, 0.159);
const HELD_BEND: f64 = 0.198;
const HELD_STRETCH: f64 = 0.248;
const HELD_STRETCHES: f64 = 0.08;
/// The light it loses on the way, and in what time.
const PULLED_SHADE: f64 = 0.047;
const PULLED_SHADES: f64 = 0.25;
/// How finely it is cut.
pub(super) const PULLED_STEPS: (u32, u32) = (48, 16);

/// The cloth pulled up at its middle, both sides folding down about the place it is held at.
pub(super) fn pulled(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    let since = (u - TAKEN).max(0.0);
    let fold = FOLDING.0 * libm::pow(since, FOLDING.1);
    let up = PULLING.0 * libm::pow(since, PULLING.1);
    let stretch = HELD_STRETCH * (since / HELD_STRETCHES).min(1.0);
    let angle = move |x: f64| fold * libm::tanh((x - HELD.0) / HELD_BEND);
    // Where each column stands at the height of the hold: steps of its own length from there, both ways.
    let step = aspect / f64::from(PULLED_STEPS.0);
    let columns: Vec<(f64, f64, f64)> = (0..=PULLED_STEPS.0)
        .map(|i| {
            let x = f64::from(i) * step - aspect / 2.0;
            let count = libm::ceil((x - HELD.0).abs() / step).max(1.0);
            let part = (x - HELD.0) / count;
            let (mut along, mut down, mut at) = (0.0, 0.0, HELD.0 + part / 2.0);
            for _ in 0..count as u32 {
                let (sin, cos) = libm::sincos(angle(at));
                along += part * cos;
                down += part * sin;
                at += part;
            }
            (HELD.0 + along, down, x)
        })
        .collect();
    move |s, t| {
        let i = ((s * f64::from(PULLED_STEPS.0)).round() as usize).min(columns.len() - 1);
        let (along, down, x) = columns[i];
        let (sin, cos) = libm::sincos(angle(x));
        let bend = libm::tanh((x - HELD.0) / HELD_BEND);
        let below = (t - 0.5 - HELD.1) * (1.0 + stretch * (1.0 - bend * bend));
        Spot {
            on: (s, t),
            at: Point3::new(along - below * sin, HELD.1 - up + down + below * cos, 0.0),
        }
    }
}

/// The light on that cloth.
pub(super) fn pulled_light(u: f64) -> f64 {
    1.0 - PULLED_SHADE * ((u - TAKEN) / PULLED_SHADES).clamp(0.0, 1.0)
}
