//! The pieces the composed transitions are built from: a slide's items apart from its background,
//! drawn as a layer, laid on a plane before a camera, or mirrored.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Fill, FillRule, Filter, FilterSpace, Group, Input, Item, Opacity, Paint, Path,
    PathItem, Primitive, Rect, Transfer, Warp,
};

use crate::error::PlaybackError;
use crate::solid::{Camera, Point3, face};

/// A slide's items: what `typeslides-render` draws for `p:bg` and the rest, which is keyed.
pub(crate) struct Parts {
    /// The items before the first keyed group.
    pub background: Vec<Item>,
    pub content: Vec<Item>,
}

impl Parts {
    pub(crate) fn of(items: &[Item]) -> Self {
        let first = items
            .iter()
            .position(|i| matches!(i, Item::Group(g) if g.key.is_some()))
            .unwrap_or(items.len());
        Self {
            background: items[..first].to_vec(),
            content: items[first..].to_vec(),
        }
    }

    pub(crate) fn whole(&self) -> Vec<Item> {
        [self.background.as_slice(), self.content.as_slice()].concat()
    }

    /// Both parts moved by `m`, each as one group.
    fn moved(self, m: Affine) -> Result<Self, PlaybackError> {
        Ok(Self {
            background: vec![layer(self.background, m, 1.0)?],
            content: vec![layer(self.content, m, 1.0)?],
        })
    }
}

/// `items` as one group moved by `transform`, at `opacity` held between 0 and 1.
pub(crate) fn layer(
    items: Vec<Item>,
    transform: Affine,
    opacity: f64,
) -> Result<Item, PlaybackError> {
    let mut g = Group::new(items);
    g.transform = transform;
    g.opacity = Opacity::new(opacity.clamp(0.0, 1.0))?;
    Ok(Item::Group(g))
}

/// `items` over `bounds` as one group with `dark` (0 to 1) of their light gone, what is clear between
/// them left clear.
pub(crate) fn darkened(items: Vec<Item>, dark: f64, bounds: Rect) -> Result<Item, PlaybackError> {
    let mut g = Group::new(items);
    if dark > 0.0 {
        let left = Transfer::Linear {
            slope: 1.0 - dark,
            intercept: 0.0,
        };
        let less = Filter::new(
            bounds,
            vec![Primitive::ComponentTransfer {
                input: Input::SourceGraphic,
                r: left.clone(),
                g: left.clone(),
                b: left,
                a: Transfer::Identity,
            }],
        )?;
        // The colours as they are stated, not their light.
        g.filter = Some(Box::new(less.with_space(FilterSpace::Srgb)));
    }
    Ok(Item::Group(g))
}

/// The map scaling by `s` about the centre of `b`.
pub(crate) fn scaled_about(b: Rect, s: f64) -> Affine {
    let (cx, cy) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    Affine::translate(cx, cy)
        .then(Affine::scale(s, s))
        .then(Affine::translate(-cx, -cy))
}

/// The slide's area in black.
pub(crate) fn black(bounds: Rect) -> Result<Item, PlaybackError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(bounds)?,
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        },
    )))
}

/// The four corners of `r` in the slide's plane, moved by `dz` towards the viewer: top left, top
/// right, bottom right, bottom left.
pub(crate) fn flat(r: Rect, dz: f64) -> [Point3; 4] {
    [
        Point3::new(r.x, r.y, dz),
        Point3::new(r.right(), r.y, dz),
        Point3::new(r.right(), r.bottom(), dz),
        Point3::new(r.x, r.bottom(), dz),
    ]
}

/// A plane in space that shows a part of a slide.
pub(crate) struct Plane {
    /// The part of the slide.
    pub from: Rect,
    /// Where its corners stand, as [`flat`] orders them.
    pub corners: [Point3; 4],
    /// The grid it is cut into, across and down.
    pub cells: (u32, u32),
    /// How much it is darkened, 0 to 1.
    pub shade: f64,
    pub opacity: f64,
}

/// The slide `source` (over `bounds`) as `plane` shows it; `None` where the camera sees none of
/// it.
pub(crate) fn laid(
    camera: &Camera,
    source: &[Item],
    bounds: Rect,
    plane: &Plane,
) -> Result<Option<Item>, PlaybackError> {
    let cells = face(camera, plane.from, plane.corners, plane.cells, plane.shade);
    if cells.is_empty() {
        return Ok(None);
    }
    let warp = Item::Warp(Warp::new(Group::new(source.to_vec()), bounds, cells)?);
    if plane.opacity >= 1.0 {
        return Ok(Some(warp));
    }
    layer(vec![warp], Affine::IDENTITY, plane.opacity).map(Some)
}

/// What `draw` makes of the slides `a` and `b`, its motion mirrored across the slide's upright
/// (`mirror.0`) and level (`mirror.1`) centre lines and the slides kept the right way round: each
/// goes in mirrored, and the result comes out mirrored.
pub(crate) fn mirrored(
    mirror: (bool, bool),
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    draw: impl FnOnce(&Parts, &Parts) -> Result<Vec<Item>, PlaybackError>,
) -> Result<Vec<Item>, PlaybackError> {
    let (a, b) = (Parts::of(a), Parts::of(b));
    if mirror == (false, false) {
        return draw(&a, &b);
    }
    let (cx, cy) = (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    );
    let sign = |on: bool| if on { -1.0 } else { 1.0 };
    let m = Affine::translate(cx, cy)
        .then(Affine::scale(sign(mirror.0), sign(mirror.1)))
        .then(Affine::translate(-cx, -cy));
    let inner = draw(&a.moved(m)?, &b.moved(m)?)?;
    Ok(vec![layer(inner, m, 1.0)?])
}
