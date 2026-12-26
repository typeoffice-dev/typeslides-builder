//! The `p14` transitions of PowerPoint 2010 and the `p15:prstTrans` presets of PowerPoint 2013
//! (`docs/design/playback.md`, 「맞춘 전환」), drawn by models fitted by least squares to
//! PowerPoint 16.114's movie export (`testing/vrt/cases/playback-p14`, `playback-presets`,
//! `playback-presets-mirrored`).
//!
//! Each model moves, turns, scales, fades and cuts the two slides, or their content apart from
//! their backgrounds, with a few numbers fitted to the movie's frames; the three-dimensional ones
//! lay the slides on planes through warps (`crate::solid`). The numbers are measured only, so
//! every one of them but the flash is reported as approximated. The other direction of the ferris and
//! the presets' `invX` and `invY` mirror the motion and leave the slides the right way round. A
//! slide's background is the run of items before its first keyed group: what `typeslides-render`
//! draws for `p:bg`.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, EdgeMode, Fill, FillRule, Filter, FilterSpace, Group, Input, Item, Mask, MaskKind,
    Paint, Path, PathEl, PathItem, Point, Primitive, Rect, Transfer,
};

use crate::ease::Ease;
use crate::error::PlaybackError;
use crate::flip::Draws;
use crate::layers::{Parts, Plane, black, flat, laid, layer, mirrored};
use crate::sheets::{self, Sheet};
use crate::solid::{Camera, Point3};
use typecore_render::merge::prefixed;

/// A fitted transition and the direction it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitted {
    Flash,
    /// `p14:ferris`, the slides' content turning on a wheel.
    Ferris {
        mirror: bool,
    },
    Honeycomb,
    /// A `p15:prstTrans` preset in which the outgoing slide leaves over the incoming one,
    /// mirrored left to right with `inv_x` and top to bottom with `inv_y`.
    Leave {
        preset: Preset,
        inv_x: bool,
        inv_y: bool,
    },
    /// A preset in which a slide moves as a sheet of paper, mirrored the same way.
    Sheet {
        sheet: Sheet,
        inv_x: bool,
        inv_y: bool,
    },
    /// `p15:prstTrans prst="curtains"`: the model is its own mirror both ways, so `invX` and `invY`
    /// change nothing in it.
    Curtains,
}

/// The `p15:prstTrans` presets in which the outgoing slide leaves by a fitted model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Wind,
    Prestige,
    Fracture,
    Crush,
    Origami,
}

/// A preset in which A leaves over B: on a cosine over `[s0, s1]` A moves by `(dx, dy)` slide
/// sizes, scales to `scale`, turns by `rz` degrees and tilts by `rx` degrees about the
/// horizontal line at `ay` of its height, seen from `camera` slide heights; it fades out from
/// `fade` to the end.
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
}

const fn leave(p: [f64; 10]) -> LeaveModel {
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
    }
}

/// The preset `prst` names, mirrored by `invX` and `invY`.
pub(crate) fn preset(name: &str, inv_x: bool, inv_y: bool) -> Option<Fitted> {
    let sheet = |sheet| {
        Some(Fitted::Sheet {
            sheet,
            inv_x,
            inv_y,
        })
    };
    let preset = match name {
        "fallOver" => return sheet(Sheet::FallOver),
        "drape" => return sheet(Sheet::Drape),
        "peelOff" => return sheet(Sheet::PeelOff),
        "pageCurlDouble" => return sheet(Sheet::PageCurlDouble),
        "pageCurlSingle" => return sheet(Sheet::PageCurlSingle),
        "airplane" => return sheet(Sheet::Airplane),
        "wind" => Preset::Wind,
        "prestige" => Preset::Prestige,
        "fracture" => Preset::Fracture,
        "crush" => Preset::Crush,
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
        // 0.037
        Preset::Wind => leave([
            0.3197, 1.0521, 0.9707, -0.9099, 1.0016, -22.0, -60.8, 1.3443, 1.8707, 0.5776,
        ]),
        // 0.022
        Preset::Prestige => leave([
            0.3599, 1.0167, 0.0144, 0.3242, 0.3104, 14.69, 128.73, -1.5709, 5.3319, 0.5941,
        ]),
        // 0.048
        Preset::Fracture => leave([
            0.1149, 1.3721, -0.0091, 1.5985, 1.1041, 0.781, -14.04, 0.0698, 1.2493, 0.5885,
        ]),
        // 0.035
        Preset::Crush => leave([
            0.0276, 0.7231, -0.0141, 0.043, 0.1103, -11.44, 22.06, 0.8178, 4.5469, 0.6096,
        ]),
        // 0.037
        Preset::Origami => leave([
            0.0487, 0.3309, 0.2254, -2.0654, 0.577_25, 475.07, 69.94, 9.3541, 1.2411, 0.296,
        ]),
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
    let plane = Plane {
        from: src,
        corners,
        cells: (8, 8),
        shade: clamp(shade),
        opacity,
    };
    laid(&cam, source, b, &plane)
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
        Fitted::Leave { inv_x, inv_y, .. } | Fitted::Sheet { inv_x, inv_y, .. } => (inv_x, inv_y),
        Fitted::Ferris { mirror } => (mirror, false),
        _ => (false, false),
    };
    mirrored((mirror_x, mirror_y), a, b, bounds, |a, b| {
        draw(model, a, b, bounds, u)
    })
}

fn draw(
    model: Fitted,
    from: &Parts,
    into: &Parts,
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let (w, h) = (bounds.width, bounds.height);
    let (a, b) = (from.whole(), into.whole());
    let (a, b) = (a.as_slice(), b.as_slice());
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
        Fitted::Ferris { .. } => {
            // Backgrounds cross-fade over [0.14, 0.84]; the content of both slides turns 81.4
            // degrees on a wheel about a point 6.93 slide heights below the centre, on
            // cubic-bezier(0.17, -0.10, 0.50, 1.04) (mean error 0.060).
            let e = FERRIS_WAY.at(u);
            let (px, py) = (bounds.x + w / 2.0, bounds.y + h / 2.0 + 6.9264 * h);
            let turned = |items: &[Item], degrees: f64| {
                layer(items.to_vec(), Affine::rotate(degrees, px, py), 1.0)
            };
            let faded = lin(u, 0.1405, 0.8422);
            vec![
                layer(from.background.clone(), Affine::IDENTITY, 1.0)?,
                layer(into.background.clone(), Affine::IDENTITY, faded)?,
                turned(&into.content, -81.387 * (1.0 - e))?,
                turned(&from.content, 81.387 * e)?,
            ]
        }
        Fitted::Honeycomb => honeycomb(a, b, bounds, u)?,
        Fitted::Leave { preset, .. } => leave_over(preset_model(preset), a, b, bounds, u)?,
        Fitted::Sheet { sheet, .. } => sheets::draw(sheet, a, b, bounds, u)?,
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

/// The course of the content on the wheel of the ferris.
const FERRIS_WAY: Ease = Ease {
    over: (0.0, 1.0),
    bend: [0.1667, -0.1035, 0.4957, 1.0376],
};

/// The cells the honeycomb is drawn in: their side, in slide heights; a cell starts leaving A at
/// `start + spread (across x + (1 - across) r)`, `x` its place across and `r` the next number of the
/// cells' random sequence, takes `length` to go, and joins B `gap` later. `BLACK` shows between
/// the two.
const CELL: f64 = 0.0419;
const CELL_START: f64 = 0.0492;
const CELL_SPREAD: f64 = 0.3187;
const CELL_ACROSS: f64 = 0.2351;
const CELL_LENGTH: f64 = 0.0629;
const CELL_GAP: f64 = 0.5392;
const BLACK: f64 = 0.99;

/// A drawn in square cells over black and B: each cell's A fades out, then B in, at its own time (mean
/// error 0.141; PowerPoint turns and scales the slides behind hexagons, which this does not).
fn honeycomb(a: &[Item], b: &[Item], bounds: Rect, u: f64) -> Result<Vec<Item>, PlaybackError> {
    let side = CELL * bounds.height;
    // At most a few thousand each way, on the widest slide a deck states.
    let rows = (bounds.height / side).ceil() as u32;
    // The numbers run row by row over one cell more than fits across.
    let columns = (bounds.width / side) as u32 + 1;
    let mut draws = Draws::afresh();
    let (mut leaving, mut coming) = (BTreeMap::new(), BTreeMap::new());
    for row in 0..rows {
        for column in 0..columns {
            let rank = draws.next();
            let cell = Rect::new(
                bounds.x + f64::from(column) * side,
                bounds.y + f64::from(row) * side,
                side,
                side,
            );
            let x = (f64::from(column) + 0.5) * side / bounds.width;
            let start = CELL_START + CELL_SPREAD * (CELL_ACROSS * x + (1.0 - CELL_ACROSS) * rank);
            let gone = clamp((u - start) / CELL_LENGTH);
            let come = clamp((u - start - CELL_GAP) / CELL_LENGTH);
            // Black, then B at `under`, then A at `over`: over all, A shows by `over` and B by `shown`.
            let over = (1.0 - gone) * (1.0 - come);
            let shown = (1.0 - BLACK) * gone * (1.0 - come) + come;
            let under = if over < 1.0 {
                shown / (1.0 - over)
            } else {
                0.0
            };
            for (levels, share) in [(&mut leaving, over), (&mut coming, under)] {
                // A share in 0..=1 as a byte.
                let level = libm::round(clamp(share) * 255.0) as u8;
                if level > 0 {
                    let cells: &mut Vec<PathEl> = levels.entry(level).or_default();
                    cells.extend_from_slice(Path::rect(cell)?.elements());
                }
            }
        }
    }
    let mut out = vec![black(bounds)?];
    for (slide, levels) in [(b, coming), (a, leaving)] {
        let mut g = Group::new(slide.to_vec());
        g.mask = Some(Box::new(levelled(levels)?));
        out.push(Item::Group(g));
    }
    Ok(out)
}

/// The mask that lets the cells of each level through by that share of 255.
fn levelled(levels: BTreeMap<u8, Vec<PathEl>>) -> Result<Mask, PlaybackError> {
    let mut items = Vec::new();
    for (level, cells) in levels {
        let white = ResolvedColor::new(Rgb::new(255, 255, 255), f64::from(level) / 255.0);
        let mut path = PathItem::filled(
            Path::new(cells)?,
            Fill {
                paint: Paint::Solid(white),
                rule: FillRule::NonZero,
            },
        );
        path.edges = EdgeMode::Crisp;
        items.push(Item::Path(path));
    }
    Ok(Mask {
        kind: MaskKind::Alpha,
        items,
    })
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
    let opacity = if m.fade < 1.0 {
        1.0 - lin(u, m.fade, 1.0)
    } else {
        1.0
    };
    let mut out = vec![Item::Group(Group::new(b.to_vec()))];
    out.extend(plane(a, bounds, bounds, corners, m.camera, 0.0, opacity)?);
    Ok(out)
}
