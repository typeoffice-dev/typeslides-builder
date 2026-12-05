//! The `p14` transitions of PowerPoint 2010 and the `p15:prstTrans` presets of PowerPoint 2013
//! (`docs/design/playback.md`, 「맞춘 전환」), drawn by models fitted by least squares to
//! PowerPoint 16.114's movie export (`testing/vrt/cases/playback-p14`, `playback-presets`).
//!
//! Each model moves, turns, scales, fades and cuts the two slides, or their content apart from
//! their backgrounds, with a few numbers fitted to the movie's frames; the three-dimensional ones
//! lay the slides on planes through warps (`crate::solid`). The numbers are measured only, so
//! every one of them is reported as approximated, and a direction or option other than the one measured
//! is drawn by mirroring the measured motion. A slide's background is the run of items before
//! its first keyed group: what `typeslides-render` draws for `p:bg`.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, EdgeMode, Fill, FillRule, Filter, GradientStop, Group, Input, Item, Mask, MaskKind,
    Opacity, Paint, Path, PathBuilder, PathEl, PathItem, Point, Primitive, RadialGradient, Rect,
    Stops, Transfer, Warp,
};

use crate::error::PlaybackError;
use crate::solid::{Camera, Point3, face};
use crate::transition::Toward;
use typecore_render::merge::prefixed;

/// A fitted transition and the direction it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitted {
    Flash,
    /// `p14:pan`: the content of both slides moves together, the backgrounds cross-fading.
    Pan {
        axis_x: bool,
        forward: bool,
    },
    /// `p14:reveal`.
    Reveal {
        mirror: bool,
        through_black: bool,
    },
    /// `p14:flythrough`.
    Flythrough {
        inward: bool,
    },
    /// `p14:warp`.
    Warp {
        inward: bool,
    },
    /// `p14:flip`.
    Flip {
        mirror: bool,
    },
    /// `p14:prism`.
    Prism {
        mirror: bool,
    },
    /// `p14:doors`.
    Doors,
    /// `p14:window`.
    Window,
    /// `p14:conveyor`.
    Conveyor {
        mirror: bool,
    },
    /// `p14:ferris`.
    Ferris {
        mirror: bool,
    },
    /// `p14:switch`.
    Switch {
        mirror: bool,
    },
    /// `p14:gallery`.
    Gallery {
        mirror: bool,
    },
    /// `p14:vortex`, `p14:shred`, `p14:glitter`, `p14:honeycomb`: the slide in cells.
    Cells(CellKind),
    /// `p14:ripple`, spreading from the slide's centre or, with `from`, from that corner.
    Ripple {
        from: Option<Toward>,
    },
    /// A `p15:prstTrans` preset in which the outgoing slide leaves over the incoming one,
    /// mirrored left to right with `inv_x` and top to bottom with `inv_y`.
    Leave {
        preset: Preset,
        inv_x: bool,
        inv_y: bool,
    },
    /// `p15:prstTrans prst="curtains"`, which is its own mirror both ways.
    Curtains,
}

/// The transitions drawn in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    Vortex,
    Shred,
    Glitter,
    Honeycomb,
}

impl CellKind {
    fn model(self) -> CellModel {
        match self {
            Self::Vortex => VORTEX,
            Self::Shred => SHRED,
            Self::Glitter => GLITTER,
            Self::Honeycomb => HONEYCOMB,
        }
    }
}

/// The `p15:prstTrans` presets in which the outgoing slide leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    FallOver,
    Drape,
    Wind,
    Prestige,
    Fracture,
    Crush,
    PeelOff,
    PageCurlDouble,
    PageCurlSingle,
    Airplane,
    Origami,
}

/// The cells a transition cuts the slide into: their side, when each leaves A and joins B, and
/// how dark the time between is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CellModel {
    /// The side, in slide heights.
    side: f64,
    /// A cell starts leaving A at `start + spread (across x + (1 - across) r)`, `x` its place
    /// across and `r` its rank, takes `length`, and joins B `gap` later.
    start: f64,
    spread: f64,
    length: f64,
    gap: f64,
    across: f64,
    /// How much black shows between A and B, 0 to 1.
    black: f64,
}

const VORTEX: CellModel = CellModel {
    side: 0.0362,
    start: 0.1545,
    spread: 0.0,
    length: 0.225,
    gap: 0.4851,
    across: 0.4524,
    black: 0.9595,
};
const SHRED: CellModel = CellModel {
    side: 0.0401,
    start: 0.1129,
    spread: 0.147,
    length: 0.1985,
    gap: 0.4533,
    across: 0.4719,
    black: 0.9923,
};
const GLITTER: CellModel = CellModel {
    side: 0.0101,
    start: 0.2186,
    spread: 0.3559,
    length: 0.1267,
    gap: 0.1331,
    across: 0.9913,
    black: 0.9764,
};
const HONEYCOMB: CellModel = CellModel {
    side: 0.0419,
    start: 0.0492,
    spread: 0.3187,
    length: 0.0629,
    gap: 0.5392,
    across: 0.2351,
    black: 0.99,
};

/// A preset in which A leaves over B: on a cosine over `[s0, s1]` A moves by `(dx, dy)` slide
/// sizes, scales to `scale`, turns by `rz` degrees and tilts by `rx` degrees about the
/// horizontal line at `ay` of its height, seen from `camera` slide heights; it fades out from
/// `fade` to the end; with `cut`, a half-plane at `cut_angle` degrees sweeps across it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LeaveModel {
    s0: f64,
    s1: f64,
    dx: f64,
    dy: f64,
    scale: f64,
    rz: f64,
    rx: f64,
    ay: f64,
    camera: f64,
    fade: f64,
    cut_angle: f64,
    cut: bool,
}

const fn leave(p: [f64; 11], cut: bool) -> LeaveModel {
    LeaveModel {
        s0: p[0],
        s1: p[1],
        dx: p[2],
        dy: p[3],
        scale: p[4],
        rz: p[5],
        rx: p[6],
        ay: p[7],
        camera: p[8],
        fade: p[9],
        cut_angle: p[10],
        cut,
    }
}

/// The preset `prst` names, mirrored by `invX` and `invY`.
pub(crate) fn preset(name: &str, inv_x: bool, inv_y: bool) -> Option<Fitted> {
    let preset = match name {
        "fallOver" => Preset::FallOver,
        "drape" => Preset::Drape,
        "wind" => Preset::Wind,
        "prestige" => Preset::Prestige,
        "fracture" => Preset::Fracture,
        "crush" => Preset::Crush,
        "peelOff" => Preset::PeelOff,
        "pageCurlDouble" => Preset::PageCurlDouble,
        "pageCurlSingle" => Preset::PageCurlSingle,
        "airplane" => Preset::Airplane,
        "origami" => Preset::Origami,
        "curtains" => return Some(Fitted::Curtains),
        _ => return None,
    };
    Some(Fitted::Leave {
        preset,
        inv_x,
        inv_y,
    })
}

/// A preset's fitted numbers (mean channel error over the movie's frames in the comment).
fn preset_model(p: Preset) -> LeaveModel {
    match p {
        // 0.033
        Preset::FallOver => leave(
            [
                0.2971, 1.4974, 0.0216, 0.1344, 0.271, -12.07, -71.36, 2.1636, 12.46, 0.7239, 0.0,
            ],
            false,
        ),
        // 0.024
        Preset::Drape => leave(
            [
                0.1435, 0.4381, 0.0, 0.0, 1.0282, 0.0, 43.51, 0.8146, 6.985, 1.0299, 92.84,
            ],
            true,
        ),
        // 0.037
        Preset::Wind => leave(
            [
                0.3197, 1.0521, 0.9707, -0.9099, 1.0016, -22.0, -60.8, 1.3443, 1.8707, 0.5776, 0.0,
            ],
            false,
        ),
        // 0.022
        Preset::Prestige => leave(
            [
                0.3599, 1.0167, 0.0144, 0.3242, 0.3104, 14.69, 128.73, -1.5709, 5.3319, 0.5941, 0.0,
            ],
            false,
        ),
        // 0.048
        Preset::Fracture => leave(
            [
                0.1149, 1.3721, -0.0091, 1.5985, 1.1041, 0.781, -14.04, 0.0698, 1.2493, 0.5885, 0.0,
            ],
            false,
        ),
        // 0.035
        Preset::Crush => leave(
            [
                0.0276, 0.7231, -0.0141, 0.043, 0.1103, -11.44, 22.06, 0.8178, 4.5469, 0.6096, 0.0,
            ],
            false,
        ),
        // 0.022
        Preset::PeelOff => leave(
            [
                0.1768, 1.0663, 0.0034, 0.0108, 1.0194, 0.5998, -6.49, 0.1236, 4.1578, 1.1504,
                205.47,
            ],
            true,
        ),
        // 0.030
        Preset::PageCurlDouble => leave(
            [
                0.2273, 0.7927, 0.0317, 0.0928, 1.1868, 1.917, -25.87, -0.5419, 6.2751, 0.9014,
                179.98,
            ],
            true,
        ),
        // 0.035
        Preset::PageCurlSingle => leave(
            [
                0.232, 1.41, -0.8604, -0.1161, 1.1958, 1.566, -29.01, 2.4905, 2.7009, 1.0778,
                183.73,
            ],
            true,
        ),
        // 0.060
        Preset::Airplane => leave(
            [
                0.1774, 0.2577, 3.052, -6.4896, 0.1861, -74.38, 225.21, 3.5199, 12.83, 0.5564, 0.0,
            ],
            false,
        ),
        // 0.037
        Preset::Origami => leave(
            [
                0.0487, 0.3309, 0.2254, -2.0654, 0.577_25, 475.07, 69.94, 9.3541, 1.2411, 0.296,
                0.0,
            ],
            false,
        ),
    }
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

/// The cosine ease over `[a, b]`.
fn cos_over(u: f64, a: f64, b: f64) -> f64 {
    (1.0 - libm::cos(std::f64::consts::PI * lin(u, a, b))) / 2.0
}

/// A bump rising and falling over `[0, 1]`.
fn bump(u: f64) -> f64 {
    libm::sin(std::f64::consts::PI * clamp(u))
}

/// The CSS timing curve through `(x1, y1)` and `(x2, y2)` at `x`.
fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let x = clamp(x);
    let at = |p1: f64, p2: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * r * r * s * p1 + 3.0 * r * s * s * p2 + s * s * s
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// A slide's background (the items before its first keyed group) and its content.
fn split(items: &[Item]) -> (Vec<Item>, Vec<Item>) {
    let first = items
        .iter()
        .position(|i| matches!(i, Item::Group(g) if g.key.is_some()))
        .unwrap_or(items.len());
    (items[..first].to_vec(), items[first..].to_vec())
}

fn layer(items: Vec<Item>, transform: Affine, opacity: f64) -> Result<Item, PlaybackError> {
    let mut g = Group::new(items);
    g.transform = transform;
    g.opacity = Opacity::new(clamp(opacity))?;
    Ok(Item::Group(g))
}

/// The map scaling by `s` about the centre of `b`.
fn scaled_about(b: Rect, s: f64) -> Affine {
    let (cx, cy) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    Affine::translate(cx, cy)
        .then(Affine::scale(s, s))
        .then(Affine::translate(-cx, -cy))
}

fn fill(colour: Rgb, alpha: f64) -> Fill {
    Fill {
        paint: Paint::Solid(ResolvedColor::new(colour, clamp(alpha))),
        rule: FillRule::NonZero,
    }
}

fn black(b: Rect) -> Result<Item, PlaybackError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(b)?,
        fill(Rgb::new(0, 0, 0), 1.0),
    )))
}

/// `source` laid on the plane `corners` (top left, top right, bottom right, bottom left of
/// `src`), seen from `camera` slide heights before the slide, darkened by `shade`, through a
/// warp; `None` where the camera sees none of it.
fn plane(
    source: &[Item],
    b: Rect,
    src: Rect,
    corners: [Point3; 4],
    camera: f64,
    shade: f64,
    opacity: f64,
) -> Result<Option<Item>, PlaybackError> {
    let cam = Camera {
        centre: Point::new(b.x + b.width / 2.0, b.y + b.height / 2.0),
        distance: camera * b.height,
    };
    let cells = face(&cam, src, corners, (8, 8), clamp(shade));
    if cells.is_empty() {
        return Ok(None);
    }
    let warp = Warp::new(Group::new(source.to_vec()), b, cells)?;
    if opacity >= 1.0 {
        return Ok(Some(Item::Warp(warp)));
    }
    Ok(Some(layer(
        vec![Item::Warp(warp)],
        Affine::IDENTITY,
        opacity,
    )?))
}

/// The four corners of `r` in the slide's plane, moved by `dz` towards the viewer.
fn flat(r: Rect, dz: f64) -> [Point3; 4] {
    [
        Point3::new(r.x, r.y, dz),
        Point3::new(r.right(), r.y, dz),
        Point3::new(r.right(), r.bottom(), dz),
        Point3::new(r.x, r.bottom(), dz),
    ]
}

fn lean(deg: f64) -> f64 {
    clamp(1.0 - libm::fabs(libm::cos(deg.to_radians())))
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
        Fitted::Reveal { mirror, .. }
        | Fitted::Flip { mirror }
        | Fitted::Prism { mirror }
        | Fitted::Conveyor { mirror }
        | Fitted::Ferris { mirror }
        | Fitted::Switch { mirror }
        | Fitted::Gallery { mirror } => (mirror, false),
        Fitted::Leave { inv_x, inv_y, .. } => (inv_x, inv_y),
        _ => (false, false),
    };
    if !mirror_x && !mirror_y {
        return draw(model, a, b, bounds, u);
    }
    // The measured motion mirrored across the slide's centre lines, the slides kept the right
    // way round: each mirrored going in and the result mirrored coming out.
    let (cx, cy) = (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    );
    let m = Affine::translate(cx, cy)
        .then(Affine::scale(
            if mirror_x { -1.0 } else { 1.0 },
            if mirror_y { -1.0 } else { 1.0 },
        ))
        .then(Affine::translate(-cx, -cy));
    let flip = |items: &[Item]| -> Result<Vec<Item>, PlaybackError> {
        Ok(vec![layer(items.to_vec(), m, 1.0)?])
    };
    let inner = draw(model, &flip(a)?, &flip(b)?, bounds, u)?;
    Ok(vec![layer(inner, m, 1.0)?])
}

fn draw(
    model: Fitted,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let (w, h) = (bounds.width, bounds.height);
    Ok(match model {
        Fitted::Flash => {
            // A brightens to white, then B comes back from it: each colour c drawn as
            // c (1 + 3.1 k) + k, clamped (mean error 0.010).
            let (img, k) = if u < 0.236 {
                (a, lin(u, 0.0844, 0.2658))
            } else {
                (b, 1.0 - lin(u, 0.2059, 0.9594))
            };
            let mut g = Group::new(img.to_vec());
            let t = Transfer::Linear {
                slope: 1.0 + 3.1006 * k,
                intercept: k,
            };
            g.filter = Some(Box::new(Filter::new(
                bounds,
                vec![Primitive::ComponentTransfer {
                    input: Input::SourceGraphic,
                    r: t.clone(),
                    g: t.clone(),
                    b: t,
                    a: Transfer::Identity,
                }],
            )?));
            vec![Item::Group(g)]
        }
        Fitted::Pan { axis_x, forward } => {
            // The backgrounds cross-fade over [0.03, 0.68]; the content moves one slide along
            // on cubic-bezier(0.49, 0.61, 0.47, 0.98) (mean error 0.020, measured downwards).
            let e = bezier(0.4903, 0.605, 0.4662, 0.9808, u);
            let m = lin(u, 0.0302, 0.6799);
            let (ab, ac) = split(a);
            let (bb, bc) = split(b);
            let sign = if forward { 1.0 } else { -1.0 };
            let step = |q: f64| {
                if axis_x {
                    Affine::translate(sign * q * w, 0.0)
                } else {
                    Affine::translate(0.0, sign * q * h)
                }
            };
            vec![
                layer(ab, Affine::IDENTITY, 1.0)?,
                layer(bb, Affine::IDENTITY, m)?,
                layer(bc, step(e - 1.0), 1.0)?,
                layer(ac, step(e), 1.0)?,
            ]
        }
        Fitted::Reveal { through_black, .. } => {
            // Backgrounds cross-fade over [0.14, 0.84]; A's content drifts left 0.02 and fades
            // out over [0.10, 0.38]; B's comes in from 0.015 and fades in over [0.60, 0.89]
            // (mean error 0.011).
            let (ab, ac) = split(a);
            let (bb, bc) = split(b);
            let (fa, fb) = (lin(u, 0.0993, 0.377), lin(u, 0.5976, 0.8871));
            let mut out = Vec::new();
            if through_black {
                out.push(black(bounds)?);
                out.push(layer(ab, Affine::IDENTITY, 1.0 - fa)?);
                out.push(layer(bb, Affine::IDENTITY, fb)?);
            } else {
                out.push(layer(ab, Affine::IDENTITY, 1.0)?);
                out.push(layer(bb, Affine::IDENTITY, lin(u, 0.1388, 0.8428))?);
            }
            out.push(layer(
                bc,
                Affine::translate(0.0146 * w * (1.0 - fb), 0.0),
                fb,
            )?);
            out.push(layer(
                ac,
                Affine::translate(-0.0201 * w * fa, 0.0),
                1.0 - fa,
            )?);
            out
        }
        Fitted::Flythrough { inward } => {
            // Over black, the camera flies forward: A's depth runs 0.984 camera distances
            // towards it over [0.05, 0.78], B's from 1.064 behind over [0.05, 0.96], both on a
            // cosine; A fades out over [0.21, 1.06], B in over [0.17, 0.93] (mean error 0.048).
            let ea = cos_over(u, 0.0522, 0.7809);
            let eb = cos_over(u, 0.0489, 0.9568);
            let (sa, sb) = (1.0 / (1.0 - 0.9837 * ea), 1.0 / (1.0 + 1.0639 * (1.0 - eb)));
            let (oa, ob) = (1.0 - lin(u, 0.2053, 1.0612), lin(u, 0.1663, 0.9264));
            let (sa, sb) = if inward {
                (sa, sb)
            } else {
                (1.0 / sb, 1.0 / sa)
            };
            vec![
                black(bounds)?,
                layer(a.to_vec(), scaled_about(bounds, sa), oa)?,
                layer(b.to_vec(), scaled_about(bounds, sb), ob)?,
            ]
        }
        Fitted::Warp { inward } => {
            // A's background darkens to black over [0.17, 0.82] while its content grows to
            // 1.92 and fades out over [0.14, 0.66]; B, whole, grows from 0.335 on a cosine over
            // [-0.02, 1.01] and fades in over [0.09, 0.67] (mean error 0.046).
            let (ab, ac) = split(a);
            let g = lin(u, 0.1399, 0.6581);
            let sa = 1.0 + 0.9175 * g;
            let sb = 0.3351 + 0.6649 * cos_over(u, -0.0181, 1.0079);
            let (sa, sb) = if inward {
                (sa, sb)
            } else {
                (1.0 / sa, 1.0 / sb)
            };
            vec![
                black(bounds)?,
                layer(ab, Affine::IDENTITY, 1.0 - lin(u, 0.1657, 0.819))?,
                layer(ac, scaled_about(bounds, sa), 1.0 - g)?,
                layer(b.to_vec(), scaled_about(bounds, sb), lin(u, 0.0908, 0.6737))?,
            ]
        }
        Fitted::Flip { .. } => {
            // One card over black turns half a turn about the slide's vertical centre line on
            // a cosine over [0.17, 0.72], receding by a bump of 0.29 slide heights; camera 1.49
            // slide heights away; faces darken by 0.54 of their lean (mean error 0.031).
            let t = lin(u, 0.1687, 0.7194);
            let ang = 180.0 * cos_over(u, 0.1687, 0.7194);
            let z = -0.2933 * h * bump(t);
            let (img, turn) = if ang < 90.0 {
                (a, ang)
            } else {
                (b, ang - 180.0)
            };
            let c = Point3::new(bounds.x + w / 2.0, bounds.y + h / 2.0, z);
            let corners = flat(bounds, z).map(|p| p.turned_about_y(c, -turn));
            let mut out = vec![black(bounds)?];
            out.extend(plane(
                img,
                bounds,
                bounds,
                corners,
                1.4886,
                0.54 * lean(turn),
                1.0,
            )?);
            out
        }
        Fitted::Prism { .. } => {
            // A cube: A on its front, B on the face to its right, turned a quarter turn about a
            // vertical axis half a slide width behind on a cosine over [-0.02, 0.99], receding
            // by a bump of 0.28 slide heights; camera 2.43 slide heights away (mean error
            // 0.037).
            let t = lin(u, -0.0165, 0.9934);
            let ang = 90.0 * cos_over(u, -0.0165, 0.9934);
            let z = -0.2802 * h * bump(t);
            let c = Point3::new(bounds.x + w / 2.0, bounds.y + h / 2.0, -w / 2.0 + z);
            let (x1, y0, y1) = (bounds.right(), bounds.y, bounds.bottom());
            let front = flat(bounds, z).map(|p| p.turned_about_y(c, ang));
            let right = [
                Point3::new(x1, y0, z),
                Point3::new(x1, y0, z - w),
                Point3::new(x1, y1, z - w),
                Point3::new(x1, y1, z),
            ]
            .map(|p| p.turned_about_y(c, ang));
            let mut out = vec![black(bounds)?];
            let faces = [(a, front, ang), (b, right, ang - 90.0)];
            let mut drawn: Vec<(f64, Item)> = Vec::new();
            for (img, corners, turn) in faces {
                let depth = corners.iter().map(|p| p.z).sum::<f64>();
                if let Some(item) = plane(
                    img,
                    bounds,
                    bounds,
                    corners,
                    2.4266,
                    0.0087 * lean(turn),
                    1.0,
                )? {
                    drawn.push((depth, item));
                }
            }
            drawn.sort_by(|p, q| p.0.total_cmp(&q.0));
            out.extend(drawn.into_iter().map(|(_, i)| i));
            out
        }
        Fitted::Doors => {
            // A opens as two doors turned about the slide's outer edges by 93 degrees towards
            // the viewer on a cosine over [0.08, 1.06], darkened by their lean; over them B
            // grows about the centre from 0.185 on a cosine over [0.30, 0.93] and fades in
            // over [0.18, 0.63]; camera 7.8 slide heights away (mean error 0.051).
            let ang = -93.3 * cos_over(u, 0.0774, 1.0598);
            let shade = clamp(1.0888 * (1.0 - libm::cos(ang.to_radians())));
            let mut out = vec![black(bounds)?];
            let half = w / 2.0;
            // The second door draws a copy of A, its keys renamed: a list holds a key once.
            let second = prefixed(a, "door/")?;
            for (x0, hinge, sign, img) in [
                (bounds.x, bounds.x, -1.0, a),
                (bounds.x + half, bounds.right(), 1.0, second.as_slice()),
            ] {
                let src = Rect::new(x0, bounds.y, half, h);
                let c = Point3::new(hinge, 0.0, 0.0);
                let corners = flat(src, 0.0).map(|p| p.turned_about_y(c, sign * ang));
                out.extend(plane(img, bounds, src, corners, 7.7868, shade, 1.0)?);
            }
            let sb = 0.1851 + 0.8149 * cos_over(u, 0.2997, 0.9328);
            out.push(layer(
                b.to_vec(),
                scaled_about(bounds, sb),
                lin(u, 0.1761, 0.6279),
            )?);
            out
        }
        Fitted::Window => {
            // Backgrounds cross-fade over [0.14, 0.86]; A's content parts at its centre line,
            // each half moving out 0.243 slide widths and fading on a cosine over [0.10, 0.73];
            // B's content grows from 0.548 and fades in on a cosine over [0.41, 0.80] (mean
            // error 0.031).
            let (ab, ac) = split(a);
            let (bb, bc) = split(b);
            let e = cos_over(u, 0.0962, 0.726);
            let g = cos_over(u, 0.4137, 0.8014);
            let half = w / 2.0;
            let mut out = vec![
                layer(ab, Affine::IDENTITY, 1.0)?,
                layer(bb, Affine::IDENTITY, lin(u, 0.1401, 0.8591))?,
                layer(bc, scaled_about(bounds, 0.5483 + 0.4517 * g), g)?,
            ];
            let second = prefixed(&ac, "half/")?;
            for (x0, sign, content) in [(bounds.x, -1.0, &ac), (bounds.x + half, 1.0, &second)] {
                let mut g = Group::new(content.clone());
                g.clip = Some(typecore_draw::Clip {
                    path: Path::rect(Rect::new(x0, bounds.y, half, h))?,
                    rule: FillRule::NonZero,
                    edges: EdgeMode::Smooth,
                });
                out.push(layer(
                    vec![Item::Group(g)],
                    Affine::translate(sign * 0.2431 * w * e, 0.0),
                    1.0 - e,
                )?);
            }
            out
        }
        Fitted::Conveyor { .. } => {
            // Backgrounds cross-fade over [0.14, 0.84]; the content of both slides moves 1.30
            // slide widths left on cubic-bezier(0.73, -0.23, 0.0, 1.04), on a belt turned by a
            // bump of 25.5 degrees; camera 4.9 slide heights away (mean error 0.057).
            let (ab, ac) = split(a);
            let (bb, bc) = split(b);
            let e = bezier(0.7295, -0.2337, 0.0002, 1.0354, u);
            let ang = 25.5 * bump(u);
            let mut out = vec![
                layer(ab, Affine::IDENTITY, 1.0)?,
                layer(bb, Affine::IDENTITY, lin(u, 0.1373, 0.8369))?,
            ];
            let c = Point3::new(bounds.x + w / 2.0, bounds.y + h / 2.0, 0.0);
            for (img, dx) in [(&bc, 1.3028 * (1.0 - e)), (&ac, -1.3028 * e)] {
                let corners = flat(bounds, 0.0)
                    .map(|p| Point3::new(p.x + dx * w, p.y, p.z).turned_about_y(c, ang));
                out.extend(plane(img, bounds, bounds, corners, 4.9173, 0.0, 1.0)?);
            }
            out
        }
        Fitted::Ferris { .. } => {
            // Backgrounds cross-fade over [0.14, 0.84]; the content of both slides turns 81.4
            // degrees on a wheel about a point 6.93 slide heights below the centre, on
            // cubic-bezier(0.17, -0.10, 0.50, 1.04) (mean error 0.060).
            let (ab, ac) = split(a);
            let (bb, bc) = split(b);
            let e = bezier(0.1667, -0.1035, 0.4957, 1.0376, u);
            let (px, py) = (bounds.x + w / 2.0, bounds.y + h / 2.0 + 6.9264 * h);
            vec![
                layer(ab, Affine::IDENTITY, 1.0)?,
                layer(bb, Affine::IDENTITY, lin(u, 0.1405, 0.8422))?,
                layer(bc, Affine::rotate(-81.387 * (1.0 - e), px, py), 1.0)?,
                layer(ac, Affine::rotate(81.387 * e, px, py), 1.0)?,
            ]
        }
        Fitted::Switch { .. } => {
            // Two cards over black swap: A swings 0.45 slide widths to the right turning 30
            // degrees away, B from the left by the mirror, on a bump over [0.12, 0.93]; B is
            // drawn behind A until the middle of the span; they recede by a bump of 0.31
            // slide heights; camera 3.45 slide heights away (mean error 0.054).
            let t = lin(u, 0.1226, 0.9345);
            let k = bump(t);
            let z = -0.3128 * h * k;
            let card = |img: &[Item], dx: f64, ang: f64| {
                let c = Point3::new(bounds.x + w / 2.0 + dx * w, bounds.y + h / 2.0, z);
                let corners = flat(bounds, z)
                    .map(|p| Point3::new(p.x + dx * w, p.y, p.z).turned_about_y(c, ang));
                plane(
                    img,
                    bounds,
                    bounds,
                    corners,
                    3.4454,
                    0.4029 * lean(ang),
                    1.0,
                )
            };
            let ca = card(a, 0.4538 * k, 30.0 * k)?;
            let cb = card(b, -0.4538 * k, -30.0 * k)?;
            let mut out = vec![black(bounds)?];
            if t < 0.5 {
                out.extend(cb);
                out.extend(ca);
            } else {
                out.extend(ca);
                out.extend(cb);
            }
            out
        }
        Fitted::Gallery { .. } => {
            // Over black both slides hang on a wall receding by a bump of 0.68 slide heights
            // and turned by a bump of 18.5 degrees, sliding 1.10 slide widths left on
            // cubic-bezier(0.79, -0.34, 0.15, 1.07), each with its reflection below at 0.38
            // (mean error 0.050).
            let e = bezier(0.7921, -0.341, 0.152, 1.0698, u);
            let k = bump(u);
            let (z, ang) = (-0.6831 * h * k, 18.526 * k);
            let c = Point3::new(bounds.x + w / 2.0, bounds.y + h / 2.0, z);
            let mut out = vec![black(bounds)?];
            for (img, dx) in [(b, 1.1001 * (1.0 - e)), (a, -1.1001 * e)] {
                let (x0, x1) = (bounds.x + dx * w, bounds.right() + dx * w);
                let (y0, y1, y2) = (bounds.y, bounds.bottom(), bounds.bottom() + h);
                let mirror = [
                    Point3::new(x0, y2, z),
                    Point3::new(x1, y2, z),
                    Point3::new(x1, y1, z),
                    Point3::new(x0, y1, z),
                ];
                let upright = [
                    Point3::new(x0, y0, z),
                    Point3::new(x1, y0, z),
                    Point3::new(x1, y1, z),
                    Point3::new(x0, y1, z),
                ];
                // The reflection draws a copy, its keys renamed: a list holds a key once.
                let reflected = prefixed(img, "reflection/")?;
                for (corners, opacity, source) in
                    [(mirror, 0.3762, reflected.as_slice()), (upright, 1.0, img)]
                {
                    let corners = corners.map(|p| p.turned_about_y(c, ang));
                    out.extend(plane(
                        source, bounds, bounds, corners, 2.7169, 0.0, opacity,
                    )?);
                }
            }
            out
        }
        Fitted::Cells(kind) => cells(kind.model(), a, b, bounds, u)?,
        Fitted::Ripple { from } => {
            // B shows from the centre out by the cosine ramp of (0.993 u - s + 0.032) / 0.266, s
            // the distance from the centre over the half diagonal, round on the slide (mean
            // error 0.008, measured from the centre). From a corner, s is the distance from
            // that corner over the whole diagonal.
            let (centre, reach) = match from.map(Toward::step) {
                Some((dx, dy)) => (
                    Point::new(
                        bounds.x + if dx < 0.0 { 0.0 } else { w },
                        bounds.y + if dy < 0.0 { 0.0 } else { h },
                    ),
                    libm::hypot(w, h),
                ),
                None => (
                    Point::new(bounds.x + w / 2.0, bounds.y + h / 2.0),
                    libm::hypot(w, h) / 2.0,
                ),
            };
            let (k, f, o) = (0.9933, 0.2656, -0.0323);
            let mut stops = Vec::new();
            for i in 0..=32 {
                let s = f64::from(i) / 32.0;
                let x = clamp((k * u - s - o) / f);
                let alpha = (1.0 - libm::cos(std::f64::consts::PI * x)) / 2.0;
                stops.push(GradientStop {
                    offset: s,
                    color: ResolvedColor::new(Rgb::new(255, 255, 255), alpha),
                });
            }
            let gradient = RadialGradient::new(centre, reach, centre, 0.0, Stops::new(stops)?)?;
            let mut g = Group::new(b.to_vec());
            g.mask = Some(Box::new(Mask {
                kind: MaskKind::Alpha,
                items: vec![Item::Path(PathItem::filled(
                    Path::rect(bounds)?,
                    Fill {
                        paint: Paint::Radial(Box::new(gradient)),
                        rule: FillRule::NonZero,
                    },
                ))],
            }));
            vec![Item::Group(Group::new(a.to_vec())), Item::Group(g)]
        }
        Fitted::Leave { preset, .. } => leave_over(preset_model(preset), a, b, bounds, u)?,
        Fitted::Curtains => {
            // A parts at its centre line, each half gathered to its outer edge on a cosine over
            // [-0.06, 1.0], uncovering B (mean error 0.076).
            let wf = 1.0 - (1.0 - 0.0024) * cos_over(u, -0.0569, 1.0024);
            let half = w / 2.0;
            let mut out = vec![Item::Group(Group::new(b.to_vec()))];
            let second = prefixed(a, "curtain/")?;
            for (x0, anchor, img) in [
                (bounds.x, bounds.x, a),
                (bounds.x + half, bounds.right(), second.as_slice()),
            ] {
                let mut g = Group::new(img.to_vec());
                g.clip = Some(typecore_draw::Clip {
                    path: Path::rect(Rect::new(x0, bounds.y, half, h))?,
                    rule: FillRule::NonZero,
                    edges: EdgeMode::Smooth,
                });
                let t = Affine::translate(anchor, 0.0)
                    .then(Affine::scale(wf.max(1e-6), 1.0))
                    .then(Affine::translate(-anchor, 0.0));
                out.push(layer(vec![Item::Group(g)], t, 1.0)?);
            }
            out
        }
    })
}

/// The C runtime `rand` values from state 0, over their largest value: the cells' ranks.
fn ranks(n: usize) -> Vec<f64> {
    let mut state = 0_u32;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
            f64::from((state >> 16) & 0x7fff) / 32767.0
        })
        .collect()
}

/// A drawn in cells over black and B: each cell's A fades out, then B in, at its own time.
fn cells(
    m: CellModel,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let side = m.side * bounds.height;
    // At most a few thousand cells: a side under a pixel or two would not show apart.
    let side = side.max(bounds.height / 128.0);
    // Both counts are a few hundred at most, the side being at least 1/128 of the height.
    let cols = (bounds.width / side).ceil() as usize;
    let rows = (bounds.height / side).ceil() as usize;
    // The ranks run row by row over one cell more than fits across.
    let stride = (bounds.width / side) as usize + 1;
    let r = ranks(stride * rows);
    let mut alpha_a: BTreeMap<u8, Vec<PathEl>> = BTreeMap::new();
    let mut alpha_b: BTreeMap<u8, Vec<PathEl>> = BTreeMap::new();
    for j in 0..rows {
        for i in 0..cols {
            let rank = r[(j * stride + i) % r.len()];
            let x = (i as f64 * side + side / 2.0) / bounds.width;
            let t = m.start + m.spread * (m.across * x + (1.0 - m.across) * rank);
            let la = clamp((u - t) / m.length);
            let lb = clamp((u - t - m.gap) / m.length);
            // Black, then B at beta, then A at alpha: A (1 - la)(1 - lb), B the rest of B.
            let wa = (1.0 - la) * (1.0 - lb);
            let wb = (1.0 - m.black) * la * (1.0 - lb) + lb;
            let beta = if wa < 1.0 { wb / (1.0 - wa) } else { 0.0 };
            let cell = Rect::new(
                bounds.x + i as f64 * side,
                bounds.y + j as f64 * side,
                side,
                side,
            );
            let path = Path::rect(cell)?;
            for (map, v) in [(&mut alpha_a, wa), (&mut alpha_b, beta)] {
                // A share in 0..=1 as a byte.
                let level = libm::round(clamp(v) * 255.0) as u8;
                if level > 0 {
                    map.entry(level)
                        .or_default()
                        .extend_from_slice(path.elements());
                }
            }
        }
    }
    let mask = |levels: BTreeMap<u8, Vec<PathEl>>| -> Mask {
        let items = levels
            .into_iter()
            .filter_map(|(level, els)| {
                let mut p = PathItem::filled(
                    Path::new(els).ok()?,
                    fill(Rgb::new(255, 255, 255), f64::from(level) / 255.0),
                );
                p.edges = EdgeMode::Crisp;
                Some(Item::Path(p))
            })
            .collect();
        Mask {
            kind: MaskKind::Alpha,
            items,
        }
    };
    let mut gb = Group::new(b.to_vec());
    gb.mask = Some(Box::new(mask(alpha_b)));
    let mut ga = Group::new(a.to_vec());
    ga.mask = Some(Box::new(mask(alpha_a)));
    Ok(vec![black(bounds)?, Item::Group(gb), Item::Group(ga)])
}

/// A leaving over B by `m`.
fn leave_over(
    m: LeaveModel,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let (w, h) = (bounds.width, bounds.height);
    let e = cos_over(u, m.s0, m.s1);
    let (cx, cy) = (
        bounds.x + w / 2.0 + m.dx * w * e,
        bounds.y + h / 2.0 + m.dy * h * e,
    );
    let s = 1.0 + (m.scale - 1.0) * e;
    let (sz, cz) = libm::sincos((m.rz * e).to_radians());
    let anchor = Point3::new(0.0, cy + (m.ay - 0.5) * h * s, 0.0);
    let corners = flat(bounds, 0.0).map(|p| {
        let (lx, ly) = (
            (p.x - bounds.x - w / 2.0) * s,
            (p.y - bounds.y - h / 2.0) * s,
        );
        Point3::new(cx + lx * cz - ly * sz, cy + lx * sz + ly * cz, 0.0)
            .turned_about_x(anchor, m.rx * e)
    });
    let mut source = a.to_vec();
    if m.cut {
        // The part of A the cut has not reached, in A's own space: a half-plane along the
        // direction `cut_angle`, past `e` of the slide's extent that way.
        let (ny, nx) = libm::sincos(m.cut_angle.to_radians());
        let extent = (nx.abs() + ny.abs()) / 2.0;
        // Points whose place q in the slide's normalised space has n · q > d are kept.
        let d = (e - 0.5) * 2.0 * extent;
        let (ox, oy) = (bounds.x + w / 2.0, bounds.y + h / 2.0);
        let far = 4.0 * (w + h);
        // In the slide's normalised space the line is n · (x/w - 1/2, y/h - 1/2) = d; take
        // its point closest to the centre and a direction along it.
        let base = Point::new(ox + d * nx * w, oy + d * ny * h);
        let along = Point::new(-ny * w, nx * h);
        let len = libm::hypot(along.x, along.y).max(1e-9);
        let (ax, ay) = (along.x / len * far, along.y / len * far);
        let (kx, ky) = (nx * w, ny * h);
        let klen = libm::hypot(kx, ky).max(1e-9);
        let (kx, ky) = (kx / klen * far, ky / klen * far);
        let mut pb = PathBuilder::new();
        pb.move_to(base.x - ax, base.y - ay)
            .line_to(base.x + ax, base.y + ay)
            .line_to(base.x + ax + kx, base.y + ay + ky)
            .line_to(base.x - ax + kx, base.y - ay + ky)
            .close();
        let mut g = Group::new(source);
        g.clip = Some(typecore_draw::Clip {
            path: pb.finish()?,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        source = vec![Item::Group(g)];
    }
    let opacity = if m.fade < 1.0 {
        1.0 - lin(u, m.fade, 1.0)
    } else {
        1.0
    };
    let mut out = vec![Item::Group(Group::new(b.to_vec()))];
    out.extend(plane(
        &source, bounds, bounds, corners, m.camera, 0.0, opacity,
    )?);
    Ok(out)
}
