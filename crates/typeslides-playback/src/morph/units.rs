//! A morph by word or by letter (`p159:morph option="byWord"`, `"byChar"`; `docs/design/playback.md`,
//! 「모핑」): the words or letters of a paired text move one by one from where the outgoing slide
//! draws them to where the incoming slide draws the same word or letter, and the ones without a
//! match fade out and in. The units are the groups the render draws apart for them
//! ([`typeslides_render::word_key`], [`typeslides_render::letter_key`]), which the slides'
//! drawings hold when the change asks for them (`SlideTimeline::drawing_into`).

use typecore_draw::{Affine, Group, Item, Point};

use crate::error::PlaybackError;
use crate::morph::meeting::added;
use crate::morph::{Found, faded, fading_in, fading_out};

/// One word or letter a slide's drawing holds of an element's text.
#[derive(Clone, Debug)]
pub(super) struct Unit {
    /// The characters it draws, the white space after a word left out.
    text: String,
    /// Which part of a word a line wraps inside (0 for the first or only one).
    part: usize,
    group: Group,
    /// The map from the group's parent space to the slide.
    at: Affine,
    /// Where its first glyph stands on the baseline, on the slide.
    origin: Point,
}

/// `found` (the group drawing the element keyed `key`) with its word groups (`letters`: its
/// letter groups) taken out, and those units in drawing order. The units are empty when the
/// drawing holds none.
pub(super) fn split(found: &Found, key: &str, letters: bool) -> (Found, Vec<Unit>) {
    let mut units = Vec::new();
    let prefix = format!("{key}#p");
    let items = take(
        &found.group.items,
        found.at.then(found.group.transform),
        &prefix,
        letters,
        &mut units,
    );
    let mut group = found.group.clone();
    group.items = items;
    (
        Found {
            group,
            at: found.at,
        },
        units,
    )
}

/// The part a unit key names past `prefix` (`<p>w<w>`, `<p>w<w>-<part>`, `<p>l<l>`), when it
/// names a unit of the kind asked for.
fn unit_part(rest: &str, letters: bool) -> Option<usize> {
    let mark = if letters { 'l' } else { 'w' };
    let (paragraph, unit) = rest.split_once(mark)?;
    if paragraph.is_empty() || !paragraph.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (index, part) = match unit.split_once('-') {
        Some((i, p)) if !letters => (i, p.parse().ok()?),
        Some(_) => return None,
        None => (unit, 0),
    };
    (!index.is_empty() && index.bytes().all(|b| b.is_ascii_digit())).then_some(part)
}

fn take(items: &[Item], at: Affine, prefix: &str, letters: bool, out: &mut Vec<Unit>) -> Vec<Item> {
    let mut kept = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(g) = item else {
            kept.push(item.clone());
            continue;
        };
        let part = g
            .key
            .as_ref()
            .and_then(|k| k.as_str().strip_prefix(prefix))
            .and_then(|rest| unit_part(rest, letters));
        if let Some(part) = part {
            let inner = at.then(g.transform);
            let mut text = String::new();
            let mut origin = None;
            glyphs(&g.items, inner, &mut text, &mut origin);
            if let Some(origin) = origin {
                out.push(Unit {
                    text: text.trim_end().to_owned(),
                    part,
                    group: g.clone(),
                    at,
                    origin,
                });
                continue;
            }
        }
        let mut g = g.clone();
        g.items = take(&g.items, at.then(g.transform), prefix, letters, out);
        kept.push(Item::Group(g));
    }
    kept
}

/// The characters the glyph runs of `items` draw, and where the first glyph stands.
fn glyphs(items: &[Item], at: Affine, text: &mut String, origin: &mut Option<Point>) {
    for item in items {
        match item {
            Item::Glyphs(run) => {
                text.push_str(run.text());
                if origin.is_none()
                    && let Some(g) = run.glyphs().first()
                {
                    let o = run.origin();
                    *origin = Some(at.apply(Point::new(o.x + g.x, o.y + g.y)));
                }
            }
            Item::Group(g) => glyphs(&g.items, at.then(g.transform), text, origin),
            Item::Path(_) | Item::Picture(_) | Item::Warp(_) => {}
        }
    }
}

/// The units `from` and `into` drawn at `q`: each unit of `into` takes the first unit of
/// `from` with the same characters and part not yet taken, and the two move from the outgoing
/// place to the incoming one's, crossing over; a unit of `from` left over fades out over the first third, a unit of
/// `into` left over fades in over the last third, as an unpaired element does.
pub(super) fn moved(from: &[Unit], into: &[Unit], q: f64) -> Result<Vec<Item>, PlaybackError> {
    let mut taken = vec![false; from.len()];
    let mut out = Vec::new();
    let mut arriving = Vec::new();
    for b in into {
        let matched = from
            .iter()
            .enumerate()
            .find(|(i, a)| !taken[*i] && !a.text.is_empty() && a.text == b.text && a.part == b.part)
            .map(|(i, _)| i);
        match matched {
            Some(i) => {
                taken[i] = true;
                // The two drawings of the unit move together, mixed at `q`, so a colour or a
                // format the slides give it differently changes on the way and the same drawing
                // stays whole.
                let a = &from[i];
                let (dx, dy) = (b.origin.x - a.origin.x, b.origin.y - a.origin.y);
                out.push(added(
                    carried(a, Affine::translate(dx * q, dy * q), 1.0 - q)?,
                    carried(b, Affine::translate(-dx * (1.0 - q), -dy * (1.0 - q)), q)?,
                ));
            }
            None => arriving.push(placed(b, Affine::IDENTITY, fading_in(q))?),
        }
    }
    for (a, _) in from.iter().zip(&taken).filter(|(_, t)| !**t) {
        out.push(placed(a, Affine::IDENTITY, fading_out(q))?);
    }
    out.extend(arriving);
    Ok(out)
}

fn placed(unit: &Unit, by: Affine, opacity: f64) -> Result<Item, PlaybackError> {
    Ok(Item::Group(carried(unit, by, opacity)?))
}

/// `unit` moved by `by` (in slide px), at `opacity`.
fn carried(unit: &Unit, by: Affine, opacity: f64) -> Result<Group, PlaybackError> {
    let mut g = Group::new(vec![Item::Group(unit.group.clone())]);
    g.transform = by.then(unit.at);
    faded(g, opacity)
}

#[cfg(test)]
mod tests {
    use super::unit_part;

    #[test]
    fn unit_keys_read_their_kind_and_part() {
        assert_eq!(unit_part("0w3", false), Some(0));
        assert_eq!(unit_part("1w0-2", false), Some(2));
        assert_eq!(unit_part("0l5", true), Some(0));
        assert_eq!(unit_part("0l5", false), None);
        assert_eq!(unit_part("0w5", true), None);
        assert_eq!(unit_part("0", false), None);
    }
}
