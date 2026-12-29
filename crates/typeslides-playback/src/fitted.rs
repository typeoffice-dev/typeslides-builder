//! The flash (`p14:flash`), drawn by a model fitted by least squares to PowerPoint 16.114's movie
//! export (`docs/design/playback.md`, 「맞춘 전환」; `testing/vrt/cases/playback-p14`), and the
//! `p15:prstTrans` presets of PowerPoint 2013, which move as sheets (`crate::sheets`;
//! `testing/vrt/cases/playback-presets`, `playback-presets-mirrored`).
//!
//! The numbers of both are measured only: the presets are reported as approximated, the flash is not.
//! The presets' `invX` and `invY` mirror the motion and leave the slides the right way round.

use typecore_draw::{Filter, FilterSpace, Group, Input, Item, Primitive, Rect, Transfer};

use crate::error::PlaybackError;
use crate::layers::mirrored;
use crate::sheets::{self, Sheet};

/// A fitted transition and how it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitted {
    /// `p14:flash`.
    Flash,
    /// A `p15:prstTrans` preset: a slide moves as a sheet of paper or a cloth, mirrored left to right with
    /// `inv_x` and top to bottom with `inv_y`.
    Sheet {
        sheet: Sheet,
        inv_x: bool,
        inv_y: bool,
    },
}

/// The preset `prst` names, mirrored by `invX` and `invY`.
pub(crate) fn preset(name: &str, inv_x: bool, inv_y: bool) -> Option<Fitted> {
    let sheet = match name {
        "fallOver" => Sheet::FallOver,
        "drape" => Sheet::Drape,
        "peelOff" => Sheet::PeelOff,
        "pageCurlDouble" => Sheet::PageCurlDouble,
        "pageCurlSingle" => Sheet::PageCurlSingle,
        "airplane" => Sheet::Airplane,
        "curtains" => Sheet::Curtains,
        "prestige" => Sheet::Prestige,
        "wind" => Sheet::Wind,
        "crush" => Sheet::Crush,
        "fracture" => Sheet::Fracture,
        "origami" => Sheet::Origami,
        _ => return None,
    };
    Some(Fitted::Sheet {
        sheet,
        inv_x,
        inv_y,
    })
}

fn clamp(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// The share of `[a, b]` that `u` has passed, clamped.
fn lin(u: f64, a: f64, b: f64) -> f64 {
    if b > a {
        clamp((u - a) / (b - a))
    } else {
        f64::from(u8::from(u >= a))
    }
}

/// `a` and `b` composed by `model` at progress `u` (linear in time) over the slide `bounds`.
pub(crate) fn compose(
    model: Fitted,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let (mirror_x, mirror_y) = match model {
        Fitted::Sheet { inv_x, inv_y, .. } => (inv_x, inv_y),
        _ => (false, false),
    };
    mirrored((mirror_x, mirror_y), a, b, bounds, |a, b| {
        draw(model, &a.whole(), &b.whole(), bounds, u)
    })
}

fn draw(
    model: Fitted,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    Ok(match model {
        Fitted::Flash => {
            // A brightens to over half white, all is white for a while, and the light goes back at
            // a steady rate, soon over B: each colour c drawn as c (1 + 3.05 k) + k, clamped (mean
            // error 0.002).
            let k = if u < 0.108 {
                lin(u, 0.0133, 0.1993)
            } else {
                1.0 - lin(u, 0.148, 0.893)
            };
            let img = if u < 0.21 { a } else { b };
            let mut g = Group::new(img.to_vec());
            let t = Transfer::Linear {
                slope: 1.0 + 3.05 * k,
                intercept: k,
            };
            let brighter = Filter::new(
                bounds,
                vec![Primitive::ComponentTransfer {
                    input: Input::SourceGraphic,
                    r: t.clone(),
                    g: t.clone(),
                    b: t,
                    a: Transfer::Identity,
                }],
            )?;
            // The colours as they are stated, not their light.
            g.filter = Some(Box::new(brighter.with_space(FilterSpace::Srgb)));
            vec![Item::Group(g)]
        }
        Fitted::Sheet { sheet, .. } => sheets::draw(sheet, a, b, bounds, u)?,
    })
}
