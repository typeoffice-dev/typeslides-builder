//! The words and letters of a morph (`p159:morph`; `docs/design/playback.md`, 「모핑」): the words or
//! letters of a paired text move one by one from where the outgoing slide draws them to where the
//! incoming slide draws the same word or letter, and the ones without a match fade out and in. The
//! units are the groups the render draws apart for them ([`typeslides_render::word_key`],
//! [`typeslides_render::letter_key`]), which the slides' drawings hold when the change asks for them
//! (`SlideTimeline::drawing_into`).

use std::collections::{BTreeMap, VecDeque};
use std::slice;

use typecore_draw::{Affine, Group, Item, NodeKey, Point, Rect};

use crate::error::PlaybackError;
use crate::morph::look::{Drawn, Look, Stand, share};
use crate::morph::meeting::added;
use crate::morph::{Found, faded, fading_in, fading_out, lerp, short_way};

/// How far the box of a word reaches above and below its baseline, in sizes of its first letter.
const ABOVE: f64 = 0.9;
const BELOW: f64 = 0.2;

/// One word or letter a slide's drawing holds of an element's text.
#[derive(Clone, Debug)]
pub(super) struct Unit {
    /// The characters it draws, the white space after a word left out.
    text: String,
    /// Its paragraph and its place among the paragraph's words or letters.
    place: (usize, usize),
    /// Which part of a word a line wraps inside (0 for the first or only one).
    part: usize,
    group: Group,
    /// The map from the group's parent space to the slide.
    at: Affine,
    stand: Stand,
    /// What it draws, for a unit of plain glyphs alone.
    look: Option<Look>,
}

impl Unit {
    /// The unit `group` draws, `at` mapping its parent's space to the slide; `None` when it draws no
    /// glyph.
    fn of(group: Group, at: Affine, place: (usize, usize), part: usize) -> Option<Self> {
        let mut glyphs = Drawn::default();
        glyphs.read(&group.items, at.then(group.transform));
        let stand = glyphs.stand()?;
        let text = glyphs.text.trim_end().to_owned();
        let look = glyphs.look(stand);
        Some(Self {
            text,
            place,
            part,
            group,
            at,
            stand,
            look,
        })
    }

    /// The unit in pieces of `lengths` characters, as a line of the other slide breaks it, each keyed
    /// as a part of the word; `None` when its letters are not drawn apart there.
    fn cut(&self, lengths: &[usize]) -> Option<Vec<Self>> {
        let mut out = Vec::with_capacity(lengths.len());
        let mut left = self.group.items.iter().peekable();
        for (part, &length) in lengths.iter().enumerate() {
            let mut items = Vec::new();
            let mut count = 0;
            while count < length || (part + 1 == lengths.len() && left.peek().is_some()) {
                let item = left.next()?;
                let mut drawn = Drawn::default();
                drawn.read(slice::from_ref(item), Affine::IDENTITY);
                count += drawn.text.trim_end().chars().count();
                items.push(item.clone());
            }
            if count != length {
                return None;
            }
            let mut group = Group::new(items);
            group.transform = self.group.transform;
            group.key = match (&self.group.key, part) {
                (Some(key), 1..) => Some(NodeKey::new(format!("{}-{part}", key.as_str())).ok()?),
                (key, _) => key.clone(),
            };
            out.push(Self::of(group, self.at, self.place, part)?);
        }
        Some(out)
    }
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

/// The place and the part a unit key names past `prefix` (`<p>w<w>`, `<p>w<w>-<part>`, `<p>l<l>`),
/// when it names a unit of the kind asked for.
fn unit_place(rest: &str, letters: bool) -> Option<((usize, usize), usize)> {
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<usize>().ok())
            .flatten()
    };
    let mark = if letters { 'l' } else { 'w' };
    let (paragraph, unit) = rest.split_once(mark)?;
    let (index, part) = match unit.split_once('-') {
        Some((index, part)) if !letters => (index, number(part)?),
        Some(_) => return None,
        None => (unit, 0),
    };
    Some(((number(paragraph)?, number(index)?), part))
}

fn take(items: &[Item], at: Affine, prefix: &str, letters: bool, out: &mut Vec<Unit>) -> Vec<Item> {
    let mut kept = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(g) = item else {
            kept.push(item.clone());
            continue;
        };
        let unit = g
            .key
            .as_ref()
            .and_then(|k| k.as_str().strip_prefix(prefix))
            .and_then(|rest| unit_place(rest, letters))
            .and_then(|(place, part)| Unit::of(g.clone(), at, place, part));
        if let Some(unit) = unit {
            out.push(unit);
            continue;
        }
        let mut g = g.clone();
        g.items = take(&g.items, at.then(g.transform), prefix, letters, out);
        kept.push(Item::Group(g));
    }
    kept
}

/// The words lines break, by their characters: how many of them each part has, for each such word in
/// its text's order.
type Broken = BTreeMap<String, VecDeque<Vec<usize>>>;

/// The words of `units` that lines break.
fn broken(units: &[Unit]) -> Broken {
    let mut out = Broken::new();
    for parts in units.chunk_by(|a, b| a.place == b.place) {
        if parts.len() > 1 {
            out.entry(parts.iter().map(|u| u.text.as_str()).collect())
                .or_default()
                .push_back(parts.iter().map(|u| u.text.chars().count()).collect());
        }
    }
    out
}

/// `units`, each word the other slide breaks over lines and this one does not cut where it breaks:
/// its pieces go to their lines one by one.
fn cut_as(units: &[Unit], mut other: Broken) -> Vec<Unit> {
    let mut out = Vec::with_capacity(units.len());
    for parts in units.chunk_by(|a, b| a.place == b.place) {
        let cut = match parts {
            [whole] => other
                .get_mut(&whole.text)
                .and_then(VecDeque::pop_front)
                .and_then(|lengths| whole.cut(&lengths)),
            _ => None,
        };
        match cut {
            Some(pieces) => out.extend(pieces),
            None => out.extend_from_slice(parts),
        }
    }
    out
}

/// A text as its words stand in it: the middle of the box around them, and its turn.
#[derive(Clone, Copy)]
struct Frame {
    middle: Point,
    turn: f64,
}

impl Frame {
    /// The frame of the text `units` are the words or letters of; `None` without any.
    fn of(units: &[Unit]) -> Option<Self> {
        let turn = units.first()?.stand.turn;
        let upright = Affine::rotate(-turn, 0.0, 0.0);
        let mut around: Option<Rect> = None;
        for Unit { stand, .. } in units {
            let o = upright.apply(stand.origin);
            let word = Rect::new(
                o.x,
                o.y - ABOVE * stand.size,
                stand.width,
                (ABOVE + BELOW) * stand.size,
            );
            around = Some(around.map_or(word, |r| r.union(word)));
        }
        let r = around?;
        let middle = Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        Some(Self {
            middle: Affine::rotate(turn, 0.0, 0.0).apply(middle),
            turn,
        })
    }

    /// The frame `q` of the way to `into`, turned the short way.
    fn between(self, into: Self, q: f64) -> Self {
        Self {
            middle: point_between(self.middle, into.middle, q),
            turn: self.turn + short_way(self.turn, into.turn) * q,
        }
    }

    /// The map from the slide into the frame.
    fn within(self) -> Affine {
        Affine::rotate(-self.turn, 0.0, 0.0).then(Affine::translate(-self.middle.x, -self.middle.y))
    }

    /// The map from the frame to the slide.
    fn out(self) -> Affine {
        Affine::translate(self.middle.x, self.middle.y).then(Affine::rotate(self.turn, 0.0, 0.0))
    }
}

/// The units `from` and `into` drawn at `q`: each unit of `into` takes the first unit of
/// `from` with the same characters and part not yet taken, and the two move from the outgoing
/// place to the incoming one's. The text turns as a whole about its middle, which goes straight from
/// the one place to the other; in it each unit goes straight to its place and grows from its width
/// and its size to the other's, both drawings of it stretched to that and crossing over. A unit of
/// `from` left over fades out over the first third, a unit of `into` left over fades in over the last
/// third, as an unpaired element does. Measured on PowerPoint 16.114's movie of `parts.py`
/// (`testing/powerpoint-probes/morph-content`).
pub(super) fn moved(from: &[Unit], into: &[Unit], q: f64) -> Result<Vec<Item>, PlaybackError> {
    let (Some(a_frame), Some(b_frame)) = (Frame::of(from), Frame::of(into)) else {
        let going = from
            .iter()
            .map(|a| placed(a, Affine::IDENTITY, fading_out(q)));
        let coming = into
            .iter()
            .map(|b| placed(b, Affine::IDENTITY, fading_in(q)));
        return going.chain(coming).collect();
    };
    let now = a_frame.between(b_frame, q);
    let (from, into) = (cut_as(from, broken(into)), cut_as(into, broken(from)));
    let mut waiting: BTreeMap<(&str, usize), VecDeque<usize>> = BTreeMap::new();
    for (i, a) in from.iter().enumerate().filter(|(_, a)| !a.text.is_empty()) {
        waiting
            .entry((a.text.as_str(), a.part))
            .or_default()
            .push_back(i);
    }
    let mut taken = vec![false; from.len()];
    let mut out = Vec::new();
    let mut arriving = Vec::new();
    for b in &into {
        let matched = waiting
            .get_mut(&(b.text.as_str(), b.part))
            .and_then(VecDeque::pop_front);
        let Some(i) = matched else {
            arriving.push(placed(b, Affine::IDENTITY, fading_in(q))?);
            continue;
        };
        taken[i] = true;
        let a = &from[i];
        let (x, y) = (
            a_frame.within().apply(a.stand.origin),
            b_frame.within().apply(b.stand.origin),
        );
        let origin = point_between(x, y, q);
        let size = lerp(a.stand.size, b.stand.size, q);
        let to = now.out().then(Affine::translate(origin.x, origin.y));
        let looks = match (&a.look, &b.look) {
            (Some(x), Some(y)) if x.shaped_as(y, size) => Some(x.painted_as(y)),
            _ => None,
        };
        // Two drawings alike are drawn once: mixing them shows the same. Others move together, mixed
        // at `q`, so a colour or a format the slides give the unit differently changes on the way.
        // The same glyphs grow evenly, whatever the letter after them does to their width; others are
        // stretched to the width between.
        let width = lerp(a.stand.width, b.stand.width, q);
        let by = |unit: &Unit| {
            let high = share(size, unit.stand.size);
            match looks {
                Some(_) => (high, high),
                None => (share(width, unit.stand.width), high),
            }
        };
        if looks == Some(true) {
            out.push(Item::Group(moved_to(b, to, by(b), 1.0)?));
            continue;
        }
        let drawn = |unit: &Unit, opacity: f64| moved_to(unit, to, by(unit), opacity);
        out.push(added(drawn(a, 1.0 - q)?, drawn(b, q)?));
    }
    for (a, _) in from.iter().zip(&taken).filter(|(_, t)| !**t) {
        out.push(placed(a, Affine::IDENTITY, fading_out(q))?);
    }
    out.extend(arriving);
    Ok(out)
}

/// `unit` at `opacity`, its first glyph at the origin of the frame `to` and its baseline along that
/// frame's, `by` as wide and as high as the unit is.
fn moved_to(unit: &Unit, to: Affine, by: (f64, f64), opacity: f64) -> Result<Group, PlaybackError> {
    let s = unit.stand;
    let by = to
        .then(Affine::scale(by.0, by.1))
        .then(Affine::rotate(-s.turn, 0.0, 0.0))
        .then(Affine::translate(-s.origin.x, -s.origin.y));
    carried(unit, by, opacity)
}

fn point_between(a: Point, b: Point, q: f64) -> Point {
    Point::new(lerp(a.x, b.x, q), lerp(a.y, b.y, q))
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
    use super::unit_place;

    #[test]
    fn unit_keys_read_their_kind_and_part() {
        assert_eq!(unit_place("0w3", false), Some(((0, 3), 0)));
        assert_eq!(unit_place("1w0-2", false), Some(((1, 0), 2)));
        assert_eq!(unit_place("0l5", true), Some(((0, 5), 0)));
        assert_eq!(unit_place("0l5", false), None);
        assert_eq!(unit_place("0w5", true), None);
        assert_eq!(unit_place("0", false), None);
    }
}
