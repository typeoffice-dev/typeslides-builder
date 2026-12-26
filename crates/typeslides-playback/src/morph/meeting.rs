//! One paired element between its two drawings (`docs/design/playback.md`, 「모핑」): its paths and
//! pictures move from the one to the other in the box between the two, and what does not move so
//! is mixed: both drawings carried into that box, `1 - q` of the outgoing one and `q` of the
//! incoming one added.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Compose, DisplayList, EdgeMode, Fill, Group, Item, Paint, Path, PathItem, Stroke,
};

use super::outline::{self, Met, Unmet};
use super::picture::{self, Shown};
use super::{Element, Found, faded, placed, rest_between, unit_to_slide};
use crate::error::PlaybackError;
use crate::targets::Rest;

/// One part of what an element's group draws, on the slide.
enum Part<'a> {
    /// A path painted with solid colours.
    Path(PathItem),
    /// A picture, alone or cut to an outline, with the item that draws it.
    Picture(Shown<'a>, (&'a Item, Affine)),
    /// Anything else, with the map from its space to the slide.
    Other(&'a Item, Affine),
}

impl<'a> Part<'a> {
    fn path(&self) -> Option<&PathItem> {
        match self {
            Part::Path(path) => Some(path),
            Part::Picture(..) | Part::Other(..) => None,
        }
    }

    fn picture(&self) -> Option<&Shown<'a>> {
        match self {
            Part::Picture(shown, _) => Some(shown),
            Part::Path(_) | Part::Other(..) => None,
        }
    }

    fn is_path(&self) -> bool {
        self.path().is_some()
    }

    fn is_picture(&self) -> bool {
        self.picture().is_some()
    }

    /// The part as an item on the slide.
    fn item(&self) -> Item {
        match self {
            Part::Path(p) => Item::Path(p.clone()),
            Part::Picture(_, (item, at)) | Part::Other(item, at) => {
                let mut g = Group::new(vec![(*item).clone()]);
                g.transform = *at;
                Item::Group(g)
            }
        }
    }
}

/// What `found` draws, bottom first.
fn parts(found: &Found) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    collect(
        &found.group.items,
        found.at.then(found.group.transform),
        &mut out,
    );
    out
}

fn collect<'a>(items: &'a [Item], at: Affine, out: &mut Vec<Part<'a>>) {
    for item in items {
        match item {
            Item::Path(p) if p.growth.is_none() && is_plain(p) => {
                let scale = {
                    let (sx, sy) = at.axis_scales();
                    libm::sqrt((sx * sy).abs())
                };
                let mut p = p.clone();
                p.path = p.path.transformed(at);
                p.frame = None;
                p.edges = EdgeMode::Smooth;
                if let Some(s) = p.stroke.take() {
                    p.stroke = widened(&s, s.width() * scale, s.paint.clone());
                }
                out.push(Part::Path(p));
            }
            Item::Group(g)
                if g.clip.is_none()
                    && g.mask.is_none()
                    && g.filter.is_none()
                    && g.opacity.get() >= 1.0
                    && !g.adds() =>
            {
                collect(&g.items, at.then(g.transform), out);
            }
            other => out.push(match picture::shown(other, at) {
                Some(shown) => Part::Picture(shown, (other, at)),
                None => Part::Other(other, at),
            }),
        }
    }
}

/// Whether a path's paints are solid colours or none.
fn is_plain(p: &PathItem) -> bool {
    p.fill
        .as_ref()
        .is_none_or(|f| matches!(f.paint, Paint::Solid(_)))
        && p.stroke
            .as_ref()
            .is_none_or(|s| matches!(s.paint, Paint::Solid(_)))
}

/// `stroke` `width` px wide painted `paint`; `None` when the width is not above zero.
fn widened(stroke: &Stroke, width: f64, paint: Paint) -> Option<Stroke> {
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

/// The maps of a pair: from the slide into each element's box and from the box between the two to
/// the slide.
#[derive(Clone, Copy)]
struct Boxes {
    a_unit: Affine,
    b_unit: Affine,
    now: Affine,
}

/// One element of a pair: its drawing, the box it rests in and how many paths its geometry has.
pub(super) struct Side<'a> {
    found: &'a Found,
    rest: &'a Rest,
    paths: usize,
}

impl<'a> Side<'a> {
    pub fn of(found: &'a Found, element: &'a Element) -> Self {
        Self {
            found,
            rest: &element.rest,
            paths: element.paths,
        }
    }
}

/// The pair of `a` and `b` drawn at `q`, their images in `list`, cutting outlines within what is
/// left of the frame's `budget` of pieces; and how it is drawn when that is not PowerPoint's way.
pub(super) fn paired(
    a: &Side,
    b: &Side,
    list: &DisplayList,
    q: f64,
    budget: &mut usize,
) -> Result<(Vec<Item>, Option<&'static str>), PlaybackError> {
    let several = a.paths > 1 || b.paths > 1;
    let ((a, a_rest), (b, b_rest)) = ((a.found, a.rest), (b.found, b.rest));
    let (Some(a_unit), Some(b_unit)) = (
        unit_to_slide(a_rest).inverse(),
        unit_to_slide(b_rest).inverse(),
    ) else {
        let what = "a morph between two outlines in boxes without a size, faded in";
        return Ok((vec![placed(b, Affine::IDENTITY, q)?], Some(what)));
    };
    let boxes = Boxes {
        a_unit,
        b_unit,
        now: unit_to_slide(&rest_between(a_rest, b_rest, q)),
    };
    let (pa, pb) = (parts(a), parts(b));
    // Pictures of one image move; every other part of an element with a picture is mixed, its
    // line too, which is drawn at both widths rather than at one between them.
    let pictured = pa.iter().chain(&pb).any(Part::is_picture);
    if pictured
        && let Some(moved) = pictures_between((&pa, a_rest), (&pb, b_rest), list, q, budget)?
    {
        return Ok((layered(&pa, &pb, Part::is_picture, moved, boxes, q)?, None));
    }
    let paths = |parts: &[Part]| parts.iter().filter(|p| p.is_path()).count();
    // A geometry of several paths is no outline that moves: PowerPoint 16.114 mixes a can into a
    // can of another lid, and a can into a cube.
    if pictured || several || paths(&pa) != paths(&pb) {
        let out = mixed(items(&pa), items(&pb), boxes, q)?;
        let what = "a morph between two outlines drawn in parts of different numbers, crossed over";
        return Ok((
            out.into_iter().collect(),
            (!pictured && !several).then_some(what),
        ));
    }
    let mut moved = Vec::new();
    let mut rough = None;
    for (x, y) in pa
        .iter()
        .filter_map(Part::path)
        .zip(pb.iter().filter_map(Part::path))
    {
        let ux = x.path.transformed(a_unit);
        let uy = y.path.transformed(b_unit);
        match outline::between(&ux, &uy, q, budget) {
            Ok(met) => {
                if let Some(less) = &met.less
                    && matches!(less.part, outline::Part::Outline(_))
                {
                    rough = Some(
                        "a morph between two outlines of which one has a hole, opened from a \
                         fitted size",
                    );
                }
                moved.push(met_between(x, y, &met, boxes.now, q)?);
            }
            Err(unmet) => {
                if unmet == Unmet::TooMany {
                    rough = Some(
                        "a morph between two outlines of more pieces than a frame cuts, crossed \
                         over",
                    );
                }
                let (x, y) = (Item::Path(x.clone()), Item::Path(y.clone()));
                moved.extend(mixed(vec![x], vec![y], boxes, q)?);
            }
        }
    }
    Ok((layered(&pa, &pb, Part::is_path, moved, boxes, q)?, rough))
}

/// `parts` as items on the slide.
fn items(parts: &[Part]) -> Vec<Item> {
    parts.iter().map(Part::item).collect()
}

/// `moved`, one for each part of `a` and of `b` that `moves` picks, with what the two draw under,
/// between and over those parts mixed there: a shadow stays under its outline, a text over it.
fn layered<'a>(
    a: &[Part<'a>],
    b: &[Part<'a>],
    moves: fn(&Part<'a>) -> bool,
    moved: Vec<Item>,
    boxes: Boxes,
    q: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let mut out = Vec::new();
    let mut moved = moved.into_iter();
    for (below_a, below_b) in a.split(moves).zip(b.split(moves)) {
        out.extend(mixed(items(below_a), items(below_b), boxes, q)?);
        out.extend(moved.next());
    }
    Ok(out)
}

/// The pictures of a pair moved from `a`'s to `b`'s, one by one in drawing order; `None` when they
/// are not as many, not of the same images or do not meet.
fn pictures_between(
    (a, a_rest): (&[Part], &Rest),
    (b, b_rest): (&[Part], &Rest),
    list: &DisplayList,
    q: f64,
    budget: &mut usize,
) -> Result<Option<Vec<Item>>, PlaybackError> {
    let xs: Vec<_> = a.iter().filter_map(Part::picture).collect();
    let ys: Vec<_> = b.iter().filter_map(Part::picture).collect();
    // `absorb` gives equal images one id.
    if xs.len() != ys.len() || xs.iter().zip(&ys).any(|(x, y)| x.image() != y.image()) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(ys.len());
    for (x, y) in xs.iter().zip(&ys) {
        let Some(image) = list.image(y.image()) else {
            return Ok(None);
        };
        match picture::between((x, a_rest), (y, b_rest), image, q, budget)? {
            Some(item) => out.push(item),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// `a` faded to `1 - q` with `b` faded to `q` added, each carried from its own box into the one
/// between: PowerPoint 16.114 draws every part of a pair it does not move so, and what both draw
/// alike stays as it is all the way (`testing/vrt/cases/playback-morph-pictures`).
fn mixed(a: Vec<Item>, b: Vec<Item>, boxes: Boxes, q: f64) -> Result<Option<Item>, PlaybackError> {
    let carried = |items: Vec<Item>, unit: Affine, opacity: f64| {
        let mut g = Group::new(items);
        g.transform = boxes.now.then(unit);
        faded(g, opacity)
    };
    Ok(match (a.is_empty(), b.is_empty()) {
        (true, true) => None,
        (false, true) => Some(Item::Group(carried(a, boxes.a_unit, 1.0 - q)?)),
        (true, false) => Some(Item::Group(carried(b, boxes.b_unit, q)?)),
        (false, false) => Some(added(
            carried(a, boxes.a_unit, 1.0 - q)?,
            carried(b, boxes.b_unit, q)?,
        )),
    })
}

/// `b` added to `a`, apart from what lies behind the two.
pub(super) fn added(a: Group, mut b: Group) -> Item {
    b.compose = Compose::Plus;
    Item::Group(Group::new(vec![Item::Group(a), Item::Group(b)]))
}

/// `met` painted between `x`'s and `y`'s fills and strokes at `q`, `now` its box's place. Where one
/// of the two has less of the outline, both drawings of it are mixed. On an outline that stays, lines
/// of two kinds are mixed too, each at its own width.
fn met_between(
    x: &PathItem,
    y: &PathItem,
    met: &Met,
    now: Affine,
    q: f64,
) -> Result<Item, PlaybackError> {
    let path = met.path.transformed(now);
    if met.still && !one_line(x.stroke.as_ref(), y.stroke.as_ref()) {
        let drawn = |item: &PathItem| {
            Group::new(vec![Item::Path(PathItem {
                path: path.clone(),
                ..item.clone()
            })])
        };
        return Ok(added(faded(drawn(x), 1.0 - q)?, faded(drawn(y), q)?));
    }
    let whole = path_between(x, y, path, q);
    let Some(less) = &met.less else {
        return Ok(Item::Path(whole));
    };
    let part = match &less.part {
        outline::Part::Outline(path) => {
            vec![Item::Path(path_between(x, y, path.transformed(now), q))]
        }
        outline::Part::Line(_) if whole.stroke.is_none() => return Ok(Item::Path(whole)),
        outline::Part::Line(path) => {
            let mut line = path_between(x, y, path.transformed(now), q);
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
    Ok(added(faded(a, 1.0 - q)?, faded(b, q)?))
}

/// Whether two lines differ in their colour at most.
fn one_line(a: Option<&Stroke>, b: Option<&Stroke>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            (a.width() - b.width()).abs() < 1e-6 * a.width()
                && a.dash == b.dash
                && a.cap == b.cap
                && a.join == b.join
        }
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// The path `path` painted between `x`'s and `y`'s fills and strokes at `q`.
fn path_between(x: &PathItem, y: &PathItem, path: Path, q: f64) -> PathItem {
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
            let wa = a.as_ref().map_or(0.0, Stroke::width);
            let wb = b.as_ref().map_or(0.0, Stroke::width);
            let width = wa + (wb - wa) * q;
            let paint = Paint::Solid(colour_between(
                solid(a.as_ref().map(|s| &s.paint)),
                solid(b.as_ref().map(|s| &s.paint)),
                q,
            ));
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
