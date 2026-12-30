//! How the outline between two outlines is painted (`docs/design/playback.md`, 「모핑」): its colours
//! and its line, as wide as the box between the two makes it.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Dash, EdgeMode, Fill, Group, Item, Paint, Path, PathEl, PathItem, Stroke,
};

use super::meeting::added;
use super::outline::{self, Met};
use super::{faded, lerp, unit_to_slide};
use crate::error::PlaybackError;
use crate::targets::Rest;

/// `stroke` `width` px wide painted `paint`; `None` where a line has come to nothing, which one that
/// states a width of 0 has not: that is the thinnest line there is.
pub(super) fn widened(stroke: &Stroke, width: f64, paint: Paint) -> Option<Stroke> {
    if width <= 0.0 && stroke.width() > 0.0 {
        return None;
    }
    let mut s = Stroke::new(paint, width)
        .ok()?
        .with_miter_limit(stroke.miter_limit())
        .ok()?;
    s.cap = stroke.cap;
    s.join = stroke.join;
    s.dash = stroke.dash.clone();
    s.coverage = stroke.coverage;
    Some(s)
}

/// The boxes of a pair and the box between them at `q`.
#[derive(Clone, Copy)]
pub(super) struct Between<'a> {
    pub a: &'a Rest,
    pub b: &'a Rest,
    pub now: &'a Rest,
    pub q: f64,
}

impl Between<'_> {
    /// Whether the box changes its size on the way.
    fn grows(&self) -> bool {
        let differ = |a: f64, b: f64| (a - b).abs() > 1e-6 * a.abs().max(b.abs());
        differ(self.a.w, self.b.w) || differ(self.a.h, self.b.h)
    }

    /// How wide a line is across the box and down it, `wa` px wide on `x` and `wb` px on `y`. The line
    /// around a closed outline keeps its share of the box, between the one and the other, so that the
    /// upright and the level edges of a box that changes its form are not equally wide on the way. A
    /// box no larger than its line has no such share.
    fn pens(&self, (x, wa): (&PathItem, f64), (y, wb): (&PathItem, f64)) -> (f64, f64) {
        let closed = |p: &PathItem| matches!(p.path.elements().last(), Some(PathEl::Close));
        let around = closed(x) && closed(y);
        let pen = |a: f64, b: f64, now: f64| {
            let (a, b) = (a.abs(), b.abs());
            if !around || a <= wa || b <= wb {
                lerp(wa, wb, self.q)
            } else {
                lerp(wa / a, wb / b, self.q) * now.abs()
            }
        };
        (
            pen(self.a.w, self.b.w, self.now.w),
            pen(self.a.h, self.b.h, self.now.h),
        )
    }
}

/// The px a line of two widths is drawn in as one of a single width: that width, and the map from
/// there to the slide.
struct Nib {
    width: f64,
    to_slide: Affine,
    /// How long one px of the nib is on the slide, across the box and down it.
    scale: (f64, f64),
}

impl Nib {
    fn new((across, down): (f64, f64), now: &Rest) -> Self {
        let width = libm::sqrt(across * down);
        if width <= 0.0 || (across - down).abs() <= 1e-6 * width {
            return Self {
                width: lerp(across, down, 0.5),
                to_slide: Affine::IDENTITY,
                scale: (1.0, 1.0),
            };
        }
        let scale = (across / width, down / width);
        Self {
            width,
            scale,
            to_slide: Affine::translate(now.cx, now.cy)
                .then(Affine::rotate(now.rot, 0.0, 0.0))
                .then(Affine::scale(scale.0, scale.1)),
        }
    }

    /// Half the way around `now` in the nib's px.
    fn around(&self, now: &Rest) -> f64 {
        now.w.abs() / self.scale.0 + now.h.abs() / self.scale.1
    }

    /// `item`, drawn in the nib's px, on the slide.
    fn placed(&self, item: Item) -> Item {
        if self.to_slide == Affine::IDENTITY {
            return item;
        }
        let mut group = Group::new(vec![item]);
        group.transform = self.to_slide;
        Item::Group(group)
    }
}

/// `met` painted between `x`'s and `y`'s fills and strokes. Where one of the two has less of the
/// outline, both drawings of it are mixed. On an outline that stays in a box that keeps its size, lines
/// of two kinds are mixed too, each at its own width; in a box that grows only two lines of which one is
/// dashed or ends otherwise are, both as wide as the one between them.
pub(super) fn met_between(
    x: &PathItem,
    y: &PathItem,
    met: &Met,
    at: Between<'_>,
) -> Result<Item, PlaybackError> {
    let q = at.q;
    let now = unit_to_slide(at.now);
    let (a, b) = (x.stroke.as_ref(), y.stroke.as_ref());
    if met.still && !at.grows() && !one_line(a, b) {
        let path = met.path.transformed(now);
        let drawn = |item: &PathItem| {
            Group::new(vec![Item::Path(PathItem {
                path: path.clone(),
                ..item.clone()
            })])
        };
        return Ok(added(faded(drawn(x), 1.0 - q)?, faded(drawn(y), q)?));
    }
    let width = |s: Option<&Stroke>| s.map_or(0.0, Stroke::width);
    let nib = Nib::new(at.pens((x, width(a)), (y, width(b))), at.now);
    let Some(to_nib) = nib.to_slide.inverse().map(|back| back.then(now)) else {
        return Ok(Item::Path(path_between(
            (x, y),
            met.path.transformed(now),
            nib.width,
            met.still,
            q,
        )));
    };
    let path = met.path.transformed(to_nib);
    if met.still && !one_kind(a, b) {
        let drawn = |item: &PathItem, other: &PathItem, rest: &Rest| {
            let by = nib.around(at.now) / around(rest);
            let item = PathItem {
                path: path.clone(),
                stroke: carried_line(item, other, nib.width, by),
                ..item.clone()
            };
            // A line that has gone leaves nothing of a shape without a fill.
            let drawn = item.fill.is_some() || item.stroke.is_some();
            Group::new(
                drawn
                    .then(|| nib.placed(Item::Path(item)))
                    .into_iter()
                    .collect(),
            )
        };
        return Ok(added(
            faded(drawn(x, y, at.a), 1.0 - q)?,
            faded(drawn(y, x, at.b), q)?,
        ));
    }
    let paint = |path: Path| path_between((x, y), path, nib.width, met.still, q);
    let whole = paint(path);
    let Some(less) = &met.less else {
        return Ok(nib.placed(Item::Path(whole)));
    };
    let part = match &less.part {
        outline::Part::Outline(path) => {
            vec![Item::Path(paint(path.transformed(to_nib)))]
        }
        outline::Part::Line(_) if whole.stroke.is_none() => {
            return Ok(nib.placed(Item::Path(whole)));
        }
        outline::Part::Line(path) => {
            let mut line = paint(path.transformed(to_nib));
            line.fill = None;
            let mut inside = whole.clone();
            inside.stroke = None;
            // Two lines without a fill have no inside to paint.
            let mut paths = vec![inside, line];
            paths.retain(|p| p.fill.is_some() || p.stroke.is_some());
            if whole.stroke_first {
                paths.reverse();
            }
            paths.into_iter().map(Item::Path).collect()
        }
    };
    let (part, whole) = (Group::new(part), Group::new(vec![Item::Path(whole)]));
    let (a, b) = if less.outgoing {
        (part, whole)
    } else {
        (whole, part)
    };
    Ok(nib.placed(added(faded(a, 1.0 - q)?, faded(b, q)?)))
}

/// Whether two lines differ in their colour at most.
fn one_line(a: Option<&Stroke>, b: Option<&Stroke>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            (a.width() - b.width()).abs() <= 1e-6 * a.width()
                && a.dash == b.dash
                && a.cap == b.cap
                && a.join == b.join
        }
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// Whether two lines are drawn as one between them in a box that grows: neither is dashed, and where
/// both are there their ends and corners are alike.
fn one_kind(a: Option<&Stroke>, b: Option<&Stroke>) -> bool {
    let plain = |s: &Stroke| s.dash.is_none();
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => plain(a) && plain(b) && a.cap == b.cap && a.join == b.join,
        (Some(s), None) | (None, Some(s)) => plain(s),
    }
}

/// Half the way around a box, one px at least.
fn around(rest: &Rest) -> f64 {
    (rest.w.abs() + rest.h.abs()).max(1.0)
}

/// The line of `item`, `width` px wide, its dashes and gaps `by` times as long, so that as many of them
/// go around the box between the two as around its own; that of `other` in the colour of the fill for an
/// item without one, whose fill reaches as far.
fn carried_line(item: &PathItem, other: &PathItem, width: f64, by: f64) -> Option<Stroke> {
    let Some(own) = &item.stroke else {
        let paint = item.fill.as_ref()?.paint.clone();
        let mut line = widened(other.stroke.as_ref()?, width, paint)?;
        line.dash = None;
        return Some(line);
    };
    let mut line = widened(own, width, own.paint.clone())?;
    line.dash = own.dash.as_ref().and_then(|dash| {
        let lengths = dash.lengths().iter().map(|length| length * by).collect();
        Dash::new(lengths, dash.offset() * by).ok()
    });
    Some(line)
}

/// The path `path` painted between the fills and the strokes of `x` and `y` at `q`, its line `width` px
/// wide. A line only one of the two has comes out of the fill of the other where the outline stays, and
/// out of nothing where it changes.
fn path_between(
    (x, y): (&PathItem, &PathItem),
    path: Path,
    width: f64,
    still: bool,
    q: f64,
) -> PathItem {
    let fill = match (&x.fill, &y.fill) {
        (None, None) => None,
        (a, b) => Some(Fill {
            paint: Paint::Solid(colour_between(
                solid(a.as_ref().map(|f| &f.paint)),
                solid(b.as_ref().map(|f| &f.paint)),
                q,
            )),
            rule: b
                .as_ref()
                .or(a.as_ref())
                .map(|f| f.rule)
                .unwrap_or_default(),
        }),
    };
    let stroke = match (&x.stroke, &y.stroke) {
        (None, None) => None,
        (a, b) => {
            let colour = |item: &PathItem| {
                let of_fill = || item.fill.as_ref().filter(|_| still).map(|f| &f.paint);
                solid(item.stroke.as_ref().map(|s| &s.paint).or_else(of_fill))
            };
            let paint = Paint::Solid(colour_between(colour(x), colour(y), q));
            b.as_ref()
                .or(a.as_ref())
                .and_then(|s| widened(s, width, paint))
        }
    };
    PathItem {
        path,
        fill,
        stroke,
        stroke_first: y.stroke_first,
        edges: EdgeMode::Smooth,
        frame: None,
        growth: None,
    }
}

/// A paint's colour, a missing paint being the transparent colour.
fn solid(paint: Option<&Paint>) -> Option<ResolvedColor> {
    match paint {
        Some(Paint::Solid(c)) => Some(*c),
        _ => None,
    }
}

/// The colour between `a` and `b` at `q`, each channel moved in gamma-encoded sRGB, as
/// PowerPoint 16.114's morph moves red into blue through (127, 0, 124). A missing colour is
/// the other one, transparent.
fn colour_between(a: Option<ResolvedColor>, b: Option<ResolvedColor>, q: f64) -> ResolvedColor {
    let a = a.unwrap_or(ResolvedColor::new(
        b.map_or(Rgb { r: 0, g: 0, b: 0 }, |c| c.rgb),
        0.0,
    ));
    let b = b.unwrap_or(ResolvedColor::new(a.rgb, 0.0));
    let ch = |x: u8, y: u8| {
        let v = f64::from(x) + (f64::from(y) - f64::from(x)) * q;
        v.round().clamp(0.0, 255.0) as u8
    };
    ResolvedColor::new(
        Rgb {
            r: ch(a.rgb.r, b.rgb.r),
            g: ch(a.rgb.g, b.rgb.g),
            b: ch(a.rgb.b, b.rgb.b),
        },
        a.alpha + (b.alpha - a.alpha) * q,
    )
}
