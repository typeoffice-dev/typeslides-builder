//! The morph transition (`p159:morph`, `docs/design/playback.md`, 「모핑」): the elements of the
//! outgoing and the incoming slide paired ([`pair`]), each pair drawn as one element whose box,
//! turn, outline and colours move from the one to the other, the unpaired ones faded out and
//! in, and the two slides' backgrounds crossfaded, all on one progress curve.
//!
//! The drawing is made from the two slides' display lists alone: an element's group is found
//! by its key, its paths placed on the slide and carried into its box's own unit square, where
//! the two outlines meet ([`outline`]) before the box between the two places them again. A picture
//! moves with the crop of its image ([`picture`]); text and everything else an element draws is
//! mixed from the one and the other inside that box ([`meeting`]).

mod figure;
mod look;
mod meeting;
pub(crate) mod outline;
mod painting;
pub(crate) mod pair;
mod parts;
mod picture;
mod turning;
mod units;

use std::collections::{BTreeMap, BTreeSet};

use typecore_draw::{Affine, DisplayList, Group, Item, Paint};

use crate::error::PlaybackError;
use crate::targets::Rest;
use crate::timeline::Unplayed;
use crate::transition::{FROM, MorphOption};
use crate::{Frame, Played};
use typecore_render::merge::absorb;

pub(crate) use pair::{Element, elements};

/// The progress every part of a morph follows at `u`, the transition's share of its length:
/// `0.5 - 0.5 cos(2 pi u / (u + 1))`, the ease PowerPoint 16.114's morph applies. It reaches
/// 0.75 at half the time; the movie of the `playback-morph` deck read
/// 0.744 for position, size, turn, colour and the background alike.
pub(crate) fn progress(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    0.5 - 0.5 * libm::cos(2.0 * std::f64::consts::PI * u / (u + 1.0))
}

/// The opacity of an outgoing element no incoming one pairs with, at progress `q`: it fades
/// linearly over the first third of the progress, the first 0.244 of the time (0.264 measured
/// on the `playback-morph` movie).
fn fading_out(q: f64) -> f64 {
    1.0 - (3.0 * q).min(1.0)
}

/// The opacity of an incoming element no outgoing one pairs with, at progress `q`: it appears
/// linearly over the last third of the progress, from 0.437 of the time (0.442 measured on the
/// `playback-morph` movie).
fn fading_in(q: f64) -> f64 {
    (3.0 * q - 2.0).max(0.0)
}

/// The colour of the first solid paint in `items`, as a morph compares two elements.
fn first_colour(items: &[Item]) -> Option<[u8; 3]> {
    items.iter().find_map(|item| match item {
        Item::Path(p) => p
            .fill
            .as_ref()
            .map(|f| &f.paint)
            .or(p.stroke.as_ref().map(|s| &s.paint))
            .and_then(|paint| match paint {
                Paint::Solid(c) => Some([c.rgb.r, c.rgb.g, c.rgb.b]),
                _ => None,
            }),
        Item::Group(g) => first_colour(&g.items),
        Item::Warp(w) => first_colour(&w.source().items),
        Item::Glyphs(_) | Item::Picture(_) => None,
    })
}

/// `from` (the outgoing slide's picture, its elements `from_elements`) and `into` (the
/// incoming slide's, `into_elements`) morphed at `u`, the transition's share of its length.
///
/// # Errors
///
/// [`PlaybackError::SizeMismatch`] when the pictures differ in size, and
/// [`PlaybackError::Draw`] when an item the morph makes is refused.
pub(crate) fn morph(
    from: &Frame,
    into: &Frame,
    (from_elements, into_elements): (&[Element], &[Element]),
    option: MorphOption,
    u: f64,
) -> Result<Played, PlaybackError> {
    let bounds = into.list.bounds();
    if from.list.bounds() != bounds {
        return Err(PlaybackError::SizeMismatch);
    }
    let q = progress(u.clamp(0.0, 1.0));
    let mut list = DisplayList::new(bounds.width, bounds.height)?;
    let mut faces = Vec::new();
    let b_items = absorb(&mut list, &mut faces, &into.list, &into.faces, None)?;
    let a_items = absorb(&mut list, &mut faces, &from.list, &from.faces, Some(FROM))?;
    let a_keys: BTreeSet<String> = from_elements
        .iter()
        .map(|e| format!("{FROM}{}", e.key))
        .collect();
    let b_keys: BTreeSet<String> = into_elements.iter().map(|e| e.key.clone()).collect();
    let mut a_found = BTreeMap::new();
    let mut b_found = BTreeMap::new();
    let a_base = taken(&a_items, Affine::IDENTITY, &a_keys, &mut a_found);
    let b_base = taken(&b_items, Affine::IDENTITY, &b_keys, &mut b_found);

    let mut approximated = Vec::new();
    let colour_of = |found: &BTreeMap<String, Found>, key: String| {
        found.get(&key).and_then(|f| first_colour(&f.group.items))
    };
    let from_colours: Vec<_> = from_elements
        .iter()
        .map(|e| colour_of(&a_found, format!("{FROM}{}", e.key)))
        .collect();
    let into_colours: Vec<_> = into_elements
        .iter()
        .map(|e| colour_of(&b_found, e.key.clone()))
        .collect();
    let pairing = pair::pairs(from_elements, into_elements, (&from_colours, &into_colours));
    let mut items = vec![
        Item::Group(Group::new(a_base)),
        Item::Group(faded(Group::new(b_base), q)?),
    ];
    for &i in &pairing.from_only {
        if let Some(found) = a_found.get(&format!("{FROM}{}", from_elements[i].key)) {
            items.push(placed(found, Affine::IDENTITY, fading_out(q))?);
        }
    }
    if pairing.capped {
        approximated.push(Unplayed {
            target: None,
            what: "a morph between slides with more unnamed elements than it pairs by colour and \
                   place, the rest faded",
        });
    }
    let mut budget = outline::MOST_PIECES;
    let into_only: BTreeSet<usize> = pairing.into_only.iter().copied().collect();
    let pair_of: BTreeMap<usize, usize> = pairing.pairs.iter().map(|&(i, j)| (j, i)).collect();
    // Paired elements stack as on the outgoing slide until the morph is half done and as on the
    // incoming slide after: of two pictures that swap places, the one above on the outgoing
    // slide covers the other where they cross until progress 0.5 (PowerPoint 16.114's movie,
    // measured between 0.485 and 0.529).
    let order: Vec<usize> = if q < 0.5 {
        let mut by_outgoing: Vec<(usize, usize)> = pairing.pairs.clone();
        by_outgoing.sort_unstable();
        by_outgoing
            .into_iter()
            .map(|(_, j)| j)
            .chain(pairing.into_only.iter().copied())
            .collect()
    } else {
        (0..into_elements.len()).collect()
    };
    for j in order {
        let b = &into_elements[j];
        let Some(found_b) = b_found.get(&b.key) else {
            continue;
        };
        if into_only.contains(&j) {
            items.push(placed(found_b, Affine::IDENTITY, fading_in(q))?);
            continue;
        }
        let Some(&i) = pair_of.get(&j) else {
            continue;
        };
        let a = &from_elements[i];
        let Some(found_a) = a_found.get(&format!("{FROM}{}", a.key)) else {
            items.push(placed(found_b, Affine::IDENTITY, q)?);
            continue;
        };
        // By word or by letter, and by object where both sides hold the same text or only one side
        // holds one, the text's units move one by one and the shape morphs without them; two texts
        // that differ, and a drawing that holds no units, morph with their shape.
        let letters = option == MorphOption::ByChar;
        let blank = |text: &str| text.trim().is_empty();
        let apart =
            option != MorphOption::ByObject || a.text == b.text || blank(&a.text) || blank(&b.text);
        let (split_a, units_a) = units::split(found_a, &format!("{FROM}{}", a.key), letters);
        let (split_b, units_b) = units::split(found_b, &b.key, letters);
        let drawn_apart = |text: &str, units: &[units::Unit]| blank(text) || !units.is_empty();
        let by_unit = apart && drawn_apart(&a.text, &units_a) && drawn_apart(&b.text, &units_b);
        if apart && !by_unit {
            approximated.push(Unplayed {
                target: Some(b.key.clone()),
                what: "a morph of a text drawn without its words or letters apart, mixed with its \
                       shape",
            });
        }
        let (found_a, found_b) = if by_unit {
            (&split_a, &split_b)
        } else {
            (found_a, found_b)
        };
        let (pair_items, rough) = meeting::paired(
            &meeting::Side {
                found: found_a,
                element: a,
            },
            &meeting::Side {
                found: found_b,
                element: b,
            },
            &list,
            q,
            &mut budget,
        )?;
        if let Some(what) = rough {
            approximated.push(Unplayed {
                target: Some(b.key.clone()),
                what,
            });
        }
        items.extend(pair_items);
        if by_unit {
            items.extend(units::moved(&units_a, &units_b, q)?);
        }
    }
    list.items = items;
    Ok(Played {
        frame: Frame {
            list,
            faces,
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        },
        skipped: Vec::new(),
        approximated,
    })
}

/// A keyed group found in a list, with the map from its parent's space to the slide.
#[derive(Clone, Debug)]
struct Found {
    group: Group,
    at: Affine,
}

/// `items` (in a space `at` places on the slide) with each group keyed in `keys` taken out
/// into `found`.
fn taken(
    items: &[Item],
    at: Affine,
    keys: &BTreeSet<String>,
    found: &mut BTreeMap<String, Found>,
) -> Vec<Item> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(g) = item else {
            out.push(item.clone());
            continue;
        };
        if let Some(key) = g.key.as_ref().map(|k| k.as_str().to_owned())
            && keys.contains(&key)
        {
            found.insert(
                key,
                Found {
                    group: g.clone(),
                    at,
                },
            );
            continue;
        }
        let items = taken(&g.items, at.then(g.transform), keys, found);
        out.push(Item::Group(g.drawing(items)));
    }
    out
}

/// `found` drawn on the slide, moved by `by` (in slide px), at `opacity`.
fn placed(found: &Found, by: Affine, opacity: f64) -> Result<Item, PlaybackError> {
    let mut g = Group::new(vec![Item::Group(found.group.clone())]);
    g.transform = by.then(found.at);
    Ok(Item::Group(faded(g, opacity)?))
}

fn faded(mut g: Group, opacity: f64) -> Result<Group, PlaybackError> {
    g.opacity = typecore_draw::Opacity::new(opacity.clamp(0.0, 1.0))?;
    Ok(g)
}

/// The side in px a box is taken to have where it has less, as that of a level line does.
const LEAST_SIDE: f64 = 1.0;

/// Whether `side` is a width or a height an outline has a place in.
fn has_side(side: f64) -> bool {
    side.abs() >= LEAST_SIDE
}

/// The map from a box's unit square to the slide. A width or a height below zero mirrors the square.
fn unit_to_slide(rest: &Rest) -> Affine {
    let least = |side: f64| {
        if has_side(side) {
            side
        } else {
            LEAST_SIDE.copysign(side)
        }
    };
    Affine::translate(rest.cx, rest.cy)
        .then(Affine::rotate(rest.rot, 0.0, 0.0))
        .then(Affine::translate(-rest.w / 2.0, -rest.h / 2.0))
        .then(Affine::scale(least(rest.w), least(rest.h)))
}

/// The value `q` of the way from `x` to `y`.
fn lerp(x: f64, y: f64, q: f64) -> f64 {
    x + (y - x) * q
}

/// The turn from `a` to `b` degrees, the short way.
fn short_way(a: f64, b: f64) -> f64 {
    let turn = (b - a) % 360.0;
    if turn > 180.0 {
        turn - 360.0
    } else if turn < -180.0 {
        turn + 360.0
    } else {
        turn
    }
}

/// The box between `a` and `b` at `q`, turned the short way.
fn rest_between(a: &Rest, b: &Rest, q: f64) -> Rest {
    Rest {
        cx: lerp(a.cx, b.cx, q),
        cy: lerp(a.cy, b.cy, q),
        w: lerp(a.w, b.w, q),
        h: lerp(a.h, b.h, q),
        rot: a.rot + short_way(a.rot, b.rot) * q,
    }
}
