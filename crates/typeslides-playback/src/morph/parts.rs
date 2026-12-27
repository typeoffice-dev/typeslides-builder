//! What an element of a morph draws, taken apart into what moves and what is mixed
//! (`docs/design/playback.md`, 「모핑」).

use typecore_draw::{Affine, Compose, EdgeMode, Group, Item, Paint, Path, PathItem};

use super::Found;
use super::painting::widened;
use super::picture::{self, Shown};

/// An outline an element paints, and the map from its space to the slide.
#[derive(Clone, Copy)]
pub(super) struct Face<'a> {
    pub path: &'a Path,
    pub at: Affine,
    /// The width of the line around it, in slide px; 0 without one.
    pub line: f64,
}

impl<'a> Face<'a> {
    fn of(p: &'a PathItem, at: Affine) -> Self {
        Self {
            path: &p.path,
            at,
            line: p.stroke.as_ref().map_or(0.0, |s| s.width() * scale_of(at)),
        }
    }
}

/// An outline of an element and the one drawn in its place, both in the element's space: what an
/// effect casts holds copies of the outline and follows it so.
pub(super) struct Recast<'a> {
    pub from: &'a Path,
    pub into: Path,
}

/// One part of what an element's group draws, on the slide.
pub(super) enum Part<'a> {
    /// A path painted with solid colours, and its outline as the element draws it.
    Path(PathItem, Face<'a>),
    /// A picture, alone or cut to an outline, with the item that draws it.
    Picture(Shown<'a>, (&'a Item, Affine)),
    /// Anything else, with the map from its space to the slide.
    Other(&'a Item, Affine),
}

impl<'a> Part<'a> {
    pub fn path(&self) -> Option<&PathItem> {
        match self {
            Part::Path(path, _) => Some(path),
            Part::Picture(..) | Part::Other(..) => None,
        }
    }

    pub fn picture(&self) -> Option<&Shown<'a>> {
        match self {
            Part::Picture(shown, _) => Some(shown),
            Part::Path(..) | Part::Other(..) => None,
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
            Part::Path(..) | Part::Picture(..) => false,
        }
    }

    /// The part as an item on the slide, `casts` drawn in it.
    fn item(&self, casts: &[Recast]) -> Item {
        match self {
            Part::Path(p, face) => {
                let mut p = p.clone();
                if let Some(cast) = casts.iter().find(|c| c.from == face.path) {
                    p.path = cast.into.transformed(face.at);
                }
                Item::Path(p)
            }
            Part::Picture(_, (item, at)) | Part::Other(item, at) => {
                let mut item = (*item).clone();
                recast(&mut item, casts);
                let mut g = Group::new(vec![item]);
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

/// How much `at` enlarges, as one number for both directions.
fn scale_of(at: Affine) -> f64 {
    let (sx, sy) = at.axis_scales();
    libm::sqrt((sx * sy).abs())
}

fn collect<'a>(items: &'a [Item], at: Affine, out: &mut Vec<Part<'a>>) {
    for item in items {
        match item {
            Item::Path(p) if is_plain(p) => {
                let face = Face::of(p, at);
                let scale = scale_of(at);
                let mut p = p.clone();
                p.path = p.path.transformed(at);
                p.frame = None;
                p.edges = EdgeMode::Smooth;
                if let Some(s) = p.stroke.take() {
                    p.stroke = widened(&s, s.width() * scale, s.paint.clone());
                }
                match out.last_mut() {
                    Some(Part::Path(last, of_fill)) if is_line_of(&p, last) => {
                        last.stroke = p.stroke;
                        of_fill.line = face.line;
                    }
                    _ => out.push(Part::Path(p, face)),
                }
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

/// Whether `line` is the line around the outline that `fill` fills. A shape of upright and level edges
/// draws the two as two paths, and is one outline as any other.
fn is_line_of(line: &PathItem, fill: &PathItem) -> bool {
    line.fill.is_none() && fill.stroke.is_none() && line.path == fill.path
}

/// The outlines of an element drawn as `parts`: those it draws as they are, else those in the filter
/// over the whole of it, as a soft edge and an inner shadow are.
pub(super) fn faces<'a>(parts: &[Part<'a>]) -> Vec<Face<'a>> {
    let drawn: Vec<Face> = parts
        .iter()
        .filter_map(|part| match part {
            Part::Path(_, face) => Some(*face),
            Part::Picture(..) | Part::Other(..) => None,
        })
        .collect();
    if !drawn.is_empty() {
        return drawn;
    }
    let mut out = Vec::new();
    // What the element casts lies under it.
    let filtered = parts.iter().rev().find_map(|part| match part {
        Part::Other(Item::Group(g), at) if g.filter.is_some() => Some((g, at)),
        Part::Path(..) | Part::Picture(..) | Part::Other(..) => None,
    });
    if let Some((g, at)) = filtered {
        bodies(&g.items, at.then(g.transform), &mut out);
    }
    out
}

fn bodies<'a>(items: &'a [Item], at: Affine, out: &mut Vec<Face<'a>>) {
    for item in items {
        match item {
            Item::Path(p) if is_plain(p) => {
                let face = Face::of(p, at);
                // The fill and the line of one outline are one.
                match out.last_mut() {
                    Some(last) if *last.path == p.path => last.line = last.line.max(face.line),
                    _ => out.push(face),
                }
            }
            Item::Group(g) if plain(g) && !is_lettered(item) => {
                bodies(&g.items, at.then(g.transform), out);
            }
            Item::Path(_) | Item::Group(_) | Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {
            }
        }
    }
}

/// `item` with each outline of `casts` drawn in place of the element's own.
fn recast(item: &mut Item, casts: &[Recast]) {
    if casts.is_empty() {
        return;
    }
    match item {
        Item::Path(p) => {
            if let Some(cast) = casts.iter().find(|c| *c.from == p.path) {
                p.path = cast.into.clone();
                p.frame = None;
                p.growth = None;
                p.edges = EdgeMode::Smooth;
            }
        }
        Item::Group(g) => g.items.iter_mut().for_each(|item| recast(item, casts)),
        Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {}
    }
}

/// Whether a path is laid out in its box as it is and its paints are solid colours or none.
fn is_plain(p: &PathItem) -> bool {
    p.growth.is_none()
        && p.fill
            .as_ref()
            .is_none_or(|f| matches!(f.paint, Paint::Solid(_)))
        && p.stroke
            .as_ref()
            .is_none_or(|s| matches!(s.paint, Paint::Solid(_)))
}

/// `parts` as items on the slide, `casts` drawn in them.
pub(super) fn items(parts: &[Part], casts: &[Recast]) -> Vec<Item> {
    parts.iter().map(|part| part.item(casts)).collect()
}
