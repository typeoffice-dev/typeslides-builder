//! The outgoing slide as a cloth the wind takes.

use std::f64::consts::TAU;

use crate::solid::Point3;

use super::Spot;

/// How the cloth of `wind` is blown to the right, in slide widths, and up, in slide heights: a factor,
/// from when and a power of the time since; its lower edge goes ahead by [`BLOWN_AHEAD`] of the length.
const BLOWN: (f64, f64, f64) = (2.937, 0.316, 1.427);
const BLOWN_AHEAD: f64 = 0.048;
const LIFTED: (f64, f64, f64) = (1.217, 0.024, 2.392);
/// The wave that runs along it: how many there are across, how many pass in the whole length and where the
/// first one is, as an angle; how far it moves the lower edge down and up and aside, in shares of the
/// slide, and what of the first the upper edge has; when it sets in and how long it grows.
const WAVES: (f64, f64, f64) = (0.387, 2.169, 4.531);
const WAVE_DOWN: f64 = 0.025;
const WAVE_ASIDE: f64 = -0.076;
const WAVE_ABOVE: f64 = 0.3;
const WAVE_FROM: f64 = 0.15;
const WAVE_GROWS: f64 = 0.2;
/// The light it loses, and how long that takes once the wave sets in.
const BLOWN_SHADE: f64 = 0.11;
const BLOWN_SHADES: f64 = 0.6;
/// How finely it is cut.
pub(super) const BLOWN_STEPS: (u32, u32) = (32, 12);

/// The cloth blown off to the right and up.
pub(super) fn blown(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    let grown = ((u - WAVE_FROM) / WAVE_GROWS).clamp(0.0, 1.0);
    let up = LIFTED.0 * libm::pow((u - LIFTED.1).max(0.0), LIFTED.2);
    move |s, t| {
        let since = (u - BLOWN.1 + BLOWN_AHEAD * (t - 0.5)).max(0.0);
        let (sin, cos) = libm::sincos(TAU * (WAVES.0 * s - WAVES.1 * u) + WAVES.2);
        let x = s + BLOWN.0 * libm::pow(since, BLOWN.2) + WAVE_ASIDE * grown * cos * (t - 0.5);
        let y = t - up + WAVE_DOWN * grown * sin * (WAVE_ABOVE + (1.0 - WAVE_ABOVE) * t);
        Spot {
            on: (s, t),
            at: Point3::new((x - 0.5) * aspect, y - 0.5, 0.0),
        }
    }
}

/// The light on that cloth.
pub(super) fn blown_light(u: f64) -> f64 {
    1.0 - BLOWN_SHADE * ((u - WAVE_FROM) / BLOWN_SHADES).clamp(0.0, 1.0)
}
