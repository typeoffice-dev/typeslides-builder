//! What an element of a morph draws, taken apart into what moves and what is mixed
//! (`docs/design/playback.md`, 「모핑」).

use typecore_draw::{Affine, Compose, EdgeMode, Group, Item, Paint, PathItem};

use super::Found;
use super::meeting::widened;
use super::picture::{self, Shown};

/// One part of what an element's group draws, on the slide.
pub(super) enum Part<'a> {
    /// A path painted with solid colours.
    Path(PathItem),
    /// A picture, alone or cut to an outline, with the item that draws it.
    Picture(Shown<'a>, (&'a Item, Affine)),
    /// Anything else, with the map from its space to the slide.
    Other(&'a Item, Affine),
}

impl<'a> Part<'a> {
    pub fn path(&self) -> Option<&PathItem> {
        match self {
            Part::Path(path) => Some(path),
            Part::Picture(..) | Part::Other(..) => None,
        }
    }

    pub fn picture(&self) -> Option<&Shown<'a>> {
        match self {
            Part::Picture(shown, _) => Some(shown),
            Part::Path(_) | Part::Other(..) => None,
        }
    }

    pub fn is_path(&self) -> bool {
        self.path().is_some()
    }

    pub fn is_picture(&self) -> bool {
        self.picture().is_some()
    }

    /// Whether it is the element's text.
    pub fn is_text(&self) -> bool {
        match self {
            Part::Other(item, _) => is_lettered(item),
            Part::Path(_) | Part::Picture(..) => false,
        }
    }

    /// The part as an item on the slide.
    pub fn item(&self) -> Item {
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

/// What `found` draws, bottom first, its place on the slide mapped by `then`.
pub(super) fn parts(found: &Found, then: Affine) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    collect(
        &found.group.items,
        then.then(found.at).then(found.group.transform),
        &mut out,
    );
    out
}

/// Whether `group` draws its items as they are.
pub(super) fn plain(group: &Group) -> bool {
    group.opacity.get() >= 1.0
        && group.clip.is_none()
        && group.mask.is_none()
        && group.filter.is_none()
        && !group.adds()
        && group.compose == Compose::Over
}

/// Whether `item` draws letters. Those in what an effect casts are none: a shadow, a glow and a
/// reflection hold a copy of the text under a filter or a mask.
fn is_lettered(item: &Item) -> bool {
    match item {
        Item::Glyphs(_) => true,
        Item::Group(g) => plain(g) && g.items.iter().any(is_lettered),
        Item::Path(_) | Item::Picture(_) | Item::Warp(_) => false,
    }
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
            // A text stays one part, its underlines and highlights with its letters.
            Item::Group(g) if plain(g) && !is_lettered(item) => {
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

/// `parts` as items on the slide.
pub(super) fn items(parts: &[Part]) -> Vec<Item> {
    parts.iter().map(Part::item).collect()
}
