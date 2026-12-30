//! What a body's words lie on. A shape's item holds what it fills before the words over it, and
//! a line of words holds, beside its glyphs, the highlight under a run and the lines drawn under
//! and through one.

use typecore_draw::{Affine, GlyphRun, Item, Rect, Surface, Warp};
use typecore_render::error::RenderError;

use super::{Rules, paint};

/// Whether `at` slants what stands upright and turns nothing, as the group of a run whose face
/// has no italic does.
fn slants(at: Affine) -> bool {
    let [_, b, c, ..] = at.matrix();
    b == 0.0 && c != 0.0
}

/// The glyph runs `item` holds, when it holds nothing else: a run, or runs slanted together.
/// The one run of a whole body is no such group: what stands before it is the shape's.
fn runs_of(item: &Item) -> Option<Vec<&GlyphRun>> {
    match item {
        Item::Glyphs(run) => Some(vec![run]),
        Item::Group(g) if !g.items.is_empty() && slants(g.transform) => g
            .items
            .iter()
            .map(|item| match item {
                Item::Glyphs(run) => Some(run),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// Whether `items` are words with what is drawn beside them.
pub(super) fn are_in(items: &[Item]) -> bool {
    items.iter().any(|item| runs_of(item).is_some())
}

/// Whether `warp` draws words: along a path, or as solids of their own.
fn is_words(warp: &Warp) -> bool {
    fn holds(items: &[Item]) -> bool {
        items.iter().any(|item| match item {
            Item::Glyphs(_) => true,
            Item::Group(g) => holds(&g.items),
            Item::Path(_) | Item::Picture(_) | Item::Warp(_) => false,
        })
    }
    match warp.surface() {
        Surface::Sheet(_) => true,
        Surface::Solid(_) => holds(&warp.source().items),
    }
}

/// Whether `item` paints a ground that words after it lie on: a filled path or a picture, and
/// not what is drawn beside words.
pub(super) fn fills(item: &Item) -> bool {
    match item {
        Item::Path(p) => p.fill.is_some(),
        Item::Picture(_) => true,
        Item::Group(g) => !are_in(&g.items) && g.items.iter().any(fills),
        Item::Warp(warp) => !is_words(warp),
        Item::Glyphs(_) => false,
    }
}

/// Whether `run` lies on `ground`: from its baseline up to half its size its start is inside,
/// where a line under or through words covers less.
fn lies_on(run: &GlyphRun, ground: Rect) -> bool {
    let (start, up) = (run.origin(), run.size() / 2.0);
    ground.contains_rect(Rect::new(start.x, start.y - up, 0.0, up))
}

/// The words of `item`, a shape's, with what is drawn beside them, and nothing else it draws;
/// `None` for a shape without words.
pub(super) fn alone(item: Item) -> Option<Item> {
    match item {
        Item::Warp(ref warp) if !is_words(warp) => None,
        Item::Glyphs(_) | Item::Warp(_) => Some(item),
        Item::Group(g) if are_in(&g.items) => Some(Item::Group(g)),
        Item::Group(mut g) => {
            g.items = g.items.into_iter().filter_map(alone).collect();
            g.filter = None;
            (!g.items.is_empty()).then_some(Item::Group(g))
        }
        Item::Path(_) | Item::Picture(_) => None,
    }
}

/// `items`, words with what is drawn beside them, toned by `rules`: each run by what it lies
/// on, its lines with it. The words lie on a fill of their element when `filled`.
pub(super) fn walk(items: &mut [Item], rules: Rules, filled: bool) -> Result<(), RenderError> {
    let runs: Vec<&GlyphRun> = items.iter().filter_map(runs_of).flatten().collect();
    let highlights: Vec<Option<Rect>> = items
        .iter()
        .map(|item| match item {
            Item::Path(p) if p.fill.is_some() => Some(p.path.control_bounds()),
            _ => None,
        })
        .map(|ground| ground.filter(|g| runs.iter().any(|run| lies_on(run, *g))))
        .collect();
    let beside = Rules {
        is_lit: false,
        ..rules
    };
    let mut on_fill = filled;
    for (item, highlight) in items.iter_mut().zip(&highlights) {
        if let Some(runs) = runs_of(item) {
            let mut grounds = highlights.iter().flatten();
            on_fill = filled || grounds.any(|g| runs.iter().any(|run| lies_on(run, *g)));
        }
        match item {
            Item::Path(p) if highlight.is_none() => {
                let tone = rules.words(on_fill);
                if let Some(fill) = &mut p.fill {
                    paint(&mut fill.paint, tone)?;
                }
                if let Some(stroke) = &mut p.stroke {
                    paint(&mut stroke.paint, tone)?;
                }
            }
            // What is drawn beside words is no part of a face a scene lit.
            _ => super::walk(item, beside, on_fill)?,
        }
    }
    Ok(())
}
