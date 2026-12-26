//! Alpha masks that change along a line across or down the slide.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Fill, FillRule, GradientStop, Item, LinearGradient, Mask, MaskKind, Paint, Path,
    PathItem, Point, Rect, Spread, Stops,
};

use crate::transition::Toward;

/// The half wave of the cosine from 0 to 1.
pub(crate) fn cosine(u: f64) -> f64 {
    (1.0 - libm::cos(std::f64::consts::PI * u)) / 2.0
}

/// Alpha stops following a cosine from `a0` at offset `o0` to `a1` at `o1`, in eight pieces.
pub(crate) fn cosine_stops(stops: &mut Vec<(f64, f64)>, o0: f64, a0: f64, o1: f64, a1: f64) {
    for i in 0..=8 {
        let s = f64::from(i) / 8.0;
        stops.push((o0 + (o1 - o0) * s, a0 + (a1 - a0) * cosine(s)));
    }
}

/// An alpha mask over `bounds` along the line `from` to `to`, by `points` (positions along
/// the line from `from`, in its units, and alphas, in order).
pub(crate) fn mask_along(bounds: Rect, from: Point, to: Point, points: &[(f64, f64)]) -> Mask {
    let length = libm::hypot(to.x - from.x, to.y - from.y);
    let alpha_at = |x: f64| -> f64 {
        let Some(first) = points.first() else {
            return 0.0;
        };
        if x <= first.0 {
            return first.1;
        }
        for w in points.windows(2) {
            if x <= w[1].0 {
                let span = w[1].0 - w[0].0;
                return if span > 0.0 {
                    w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / span
                } else {
                    w[1].1
                };
            }
        }
        points[points.len() - 1].1
    };
    let stop = |offset: f64, alpha: f64| GradientStop {
        offset,
        color: ResolvedColor::new(Rgb::new(255, 255, 255), alpha.clamp(0.0, 1.0)),
    };
    let mut out = vec![stop(0.0, alpha_at(0.0))];
    for &(x, a) in points {
        if x > 0.0 && x < length {
            out.push(stop(x / length, a));
        }
    }
    out.push(stop(1.0, alpha_at(length)));
    let items = match (Stops::new(out), Path::rect(bounds)) {
        (Ok(stops), Ok(path)) if length > 0.0 => vec![Item::Path(PathItem::filled(
            path,
            Fill {
                paint: Paint::Linear(Box::new(LinearGradient {
                    start: from,
                    end: to,
                    stops,
                    spread: Spread::Pad,
                    transform: Affine::IDENTITY,
                })),
                rule: FillRule::NonZero,
            },
        ))],
        _ => Vec::new(),
    };
    Mask {
        kind: MaskKind::Alpha,
        items,
    }
}

/// The start and end of the slide's extent along a move towards `d`.
pub(crate) fn span(bounds: Rect, d: Toward) -> (Point, Point, f64) {
    let (x0, y0, x1, y1) = (bounds.x, bounds.y, bounds.right(), bounds.bottom());
    match d {
        Toward::Right | Toward::RightUp | Toward::RightDown => {
            (Point::new(x0, y0), Point::new(x1, y0), bounds.width)
        }
        Toward::Left | Toward::LeftUp | Toward::LeftDown => {
            (Point::new(x1, y0), Point::new(x0, y0), bounds.width)
        }
        Toward::Down => (Point::new(x0, y0), Point::new(x0, y1), bounds.height),
        Toward::Up => (Point::new(x0, y1), Point::new(x0, y0), bounds.height),
    }
}
