//! The picture between two drawings of one image (`docs/design/playback.md`, 「모핑」): the whole
//! image moves from the place it has in the one box to the place it has in the other, the part a
//! crop leaves out included, and is seen through the outline between the two.

use typecore_draw::{
    Affine, Clip, EdgeMode, FillRule, Group, ImageData, ImageId, Item, Opacity, Path, Picture, Rect,
};

use super::outline::{self, Less, Met, Part};
use super::{lerp, rest_between, unit_to_slide};
use crate::error::PlaybackError;
use crate::targets::Rest;

/// A picture an element draws, alone or cut to an outline.
pub(super) struct Shown<'a> {
    picture: &'a Picture,
    /// The map from the picture's space to the slide.
    at: Affine,
    /// The outline and the map from its space to the slide.
    clip: Option<(&'a Clip, Affine)>,
}

/// The picture `item` draws and nothing else; `None` when it draws anything more, or cuts,
/// fades or filters it otherwise. `at` places the item on the slide.
pub(super) fn shown(item: &Item, at: Affine) -> Option<Shown<'_>> {
    match item {
        Item::Picture(picture) => Some(Shown {
            picture,
            at,
            clip: None,
        }),
        Item::Group(g) if g.mask.is_none() && g.filter.is_none() && g.opacity.get() >= 1.0 => {
            let [only] = g.items.as_slice() else {
                return None;
            };
            let at = at.then(g.transform);
            let inner = shown(only, at)?;
            match (&g.clip, &inner.clip) {
                (None, _) => Some(inner),
                (Some(clip), None) => Some(Shown {
                    clip: Some((clip, at)),
                    ..inner
                }),
                (Some(_), Some(_)) => None,
            }
        }
        _ => None,
    }
}

impl Shown<'_> {
    /// The image, in the list the picture is drawn in.
    pub(super) fn image(&self) -> ImageId {
        self.picture.image()
    }

    /// Where the pixels of `image`, the picture's, stand on the slide.
    fn pixels(&self, image: &ImageData) -> Affine {
        let (to, from) = (self.picture.dest(), self.picture.source_in(image));
        self.at
            .then(Affine::translate(to.x, to.y))
            .then(Affine::scale(
                to.width / from.width,
                to.height / from.height,
            ))
            .then(Affine::translate(-from.x, -from.y))
    }

    /// Whether the image is seen whole, in a rectangle.
    fn is_whole(&self) -> bool {
        self.clip.is_none() && self.picture.source().is_none()
    }

    /// The outline the picture is seen through, on the slide.
    fn outline(&self) -> Result<Path, PlaybackError> {
        Ok(match &self.clip {
            Some((clip, at)) => clip.path.transformed(*at),
            None => Path::rect(self.picture.dest())?.transformed(self.at),
        })
    }
}

/// The picture between `x`, resting in the box `a`, and `y` in `b`, both of `image`, at `q`,
/// cutting outlines of different elements within `budget`; `None` when the outlines do not meet.
pub(super) fn between(
    (x, a): (&Shown<'_>, &Rest),
    (y, b): (&Shown<'_>, &Rest),
    image: &ImageData,
    q: f64,
    budget: &mut usize,
) -> Result<Option<Item>, PlaybackError> {
    let now = rest_between(a, b, q);
    let (Some(from), Some(into)) = (upright(a).inverse(), upright(b).inverse()) else {
        return Ok(None);
    };
    let (from, into) = (
        from.then(x.pixels(image)).matrix(),
        into.then(y.pixels(image)).matrix(),
    );
    let mut moved = from;
    for (m, end) in moved.iter_mut().zip(into) {
        *m = lerp(*m, end, q);
    }
    let whole = Rect::new(0.0, 0.0, f64::from(image.width), f64::from(image.height));
    let mut picture = Picture::new(y.picture.image(), whole, None)?;
    picture.opacity = Opacity::new(lerp(x.picture.opacity.get(), y.picture.opacity.get(), q))?;
    let mut placed = Group::new(vec![Item::Picture(picture)]);
    placed.transform = upright(&now).then(Affine::new(moved));
    if x.is_whole() && y.is_whole() {
        return Ok(Some(Item::Group(placed)));
    }
    let (Some(a_unit), Some(b_unit)) = (unit_to_slide(a).inverse(), unit_to_slide(b).inverse())
    else {
        return Ok(None);
    };
    let (ux, uy) = (
        x.outline()?.transformed(a_unit),
        y.outline()?.transformed(b_unit),
    );
    // A cut of which only one has a hole is mixed like any two pictures that do not meet.
    let path = match outline::between(&ux, &uy, q, budget) {
        Ok(Met {
            less:
                None
                | Some(Less {
                    part: Part::Line(_),
                    ..
                }),
            path,
            ..
        }) => path,
        Ok(_) | Err(_) => return Ok(None),
    };
    let clip = y.clip.as_ref().or(x.clip.as_ref()).map(|(c, _)| *c);
    let mut cut = Group::new(vec![Item::Group(placed)]);
    cut.clip = Some(Clip {
        path: path.transformed(unit_to_slide(&now)),
        rule: clip.map_or(FillRule::NonZero, |c| c.rule),
        edges: EdgeMode::Smooth,
    });
    Ok(Some(Item::Group(cut)))
}

/// The map from the px of a box, upright about its centre, to the slide.
fn upright(rest: &Rest) -> Affine {
    Affine::translate(rest.cx, rest.cy).then(Affine::rotate(rest.rot, 0.0, 0.0))
}
