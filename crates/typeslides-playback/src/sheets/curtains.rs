//! The outgoing slide as two curtains drawn aside.

use std::f64::consts::{PI, TAU};

use crate::solid::Point3;

use super::{Facet, Spot};

/// From 0 to 1 on half a wave of the cosine, over the first `by` of the length.
fn gathered(u: f64, by: f64) -> f64 {
    (1.0 - libm::cos(PI * (u / by).clamp(0.0, 1.0))) / 2.0
}

/// By when the curtains are drawn aside, where the inner edge of each hangs then and how wide it is,
/// in slide widths from the side.
const CURTAINS_ASIDE: f64 = 0.298;
const CURTAIN_EDGE: f64 = 0.302;
const CURTAIN_WIDTH: f64 = 0.355;
/// How much later the cloth moves at the lower edge than at the upper one, and by which power of the
/// height the part between does.
const CURTAIN_LAG: f64 = 0.069;
const CURTAIN_LAG_POWER: f64 = 0.863;
/// When the curtains are pulled out of the slide, and how fast that quickens, in slide widths.
const CURTAINS_LEAVE: f64 = 0.534;
const CURTAINS_PACE: f64 = 4.457;
/// The two swings of the lower edge, one outwards and one back: how far, in slide widths, when, and for
/// how long.
const CURTAIN_SWINGS: [(f64, f64, f64); 2] = [(-0.11, 0.403, 0.105), (0.135, 0.668, 0.119)];
/// The light taken from the gathered cloth, how much its pleats change it, and how many there are in the
/// left and the right curtain and where the first one lies, as an angle.
const CURTAIN_SHADE: f64 = 0.1;
const PLEAT_SHADE: f64 = 0.033;
const PLEATS: [(f64, f64); 2] = [(5.0, -1.24), (6.0, -2.5)];
/// How finely a curtain is cut.
pub(super) const CURTAIN_STEPS: (u32, u32) = (48, 12);

/// The curtain at the left or the `right`: where the place `(s, t)` of the slide stands.
pub(super) fn curtain(aspect: f64, right: bool, u: f64) -> impl Fn(f64, f64) -> Spot {
    move |s, t| {
        let since = u - CURTAIN_LAG * libm::pow(t, CURTAIN_LAG_POWER);
        let aside = gathered(since, CURTAINS_ASIDE);
        let leaving = (since - CURTAINS_LEAVE).max(0.0);
        let swung: f64 = CURTAIN_SWINGS
            .iter()
            .map(|(far, when, long)| {
                let off = (u - when) / long;
                far * libm::exp(-off * off)
            })
            .sum();
        let edge =
            0.5 - (0.5 - CURTAIN_EDGE) * aside - CURTAINS_PACE * leaving * leaving + t * swung;
        let width = 0.5 - (0.5 - CURTAIN_WIDTH) * aside;
        // The share of the curtain between its side of the slide and its inner edge.
        let across = if right { 2.0 * (1.0 - s) } else { 2.0 * s };
        let from_side = edge - width * (1.0 - across);
        let x = if right { 1.0 - from_side } else { from_side };
        Spot {
            on: (s, t),
            at: Point3::new((x - 0.5) * aspect, t - 0.5, 0.0),
        }
    }
}

/// The light on a piece of that curtain: less as it is gathered, more and less over its pleats.
pub(super) fn curtain_light(right: bool, u: f64, facet: &Facet) -> f64 {
    let (s, t) = facet.on;
    let across = if right { 2.0 * (1.0 - s) } else { 2.0 * s };
    let (count, first) = PLEATS[usize::from(right)];
    let pleat = libm::cos(TAU * count * across - first);
    let since = u - CURTAIN_LAG * libm::pow(t, CURTAIN_LAG_POWER);
    1.0 - gathered(since, CURTAINS_ASIDE) * (CURTAIN_SHADE - PLEAT_SHADE * pleat)
}
