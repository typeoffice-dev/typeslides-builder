//! The morph transition (`p159:morph`, `docs/design/playback.md`, 「모핑」): the elements of the
//! outgoing and the incoming slide paired ([`pair`]), each pair drawn as one element whose box,
//! turn, outline and colours move from the one to the other, the unpaired ones faded out and
//! in, and the two slides' backgrounds crossfaded, all on one progress curve.
//!
//! The drawing is made from the two slides' display lists alone: an element's group is found
//! by its key, its paths placed on the slide and carried into its box's own unit square, where
//! the two outlines meet ([`outline`]) before the box between the two places them again. Text
//! and everything else an element draws crosses over from one to the other inside that box.

pub(crate) mod outline;
pub(crate) mod pair;
mod units;

use std::collections::{BTreeMap, BTreeSet};

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, EdgeMode, Fill, Group, Item, Paint, Path, PathItem, Stroke,
};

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
        Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => None,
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
    let mut budget = outline::MOST_POINTS;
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
        // By word or by letter, a paired text's units move one by one and the shape morphs
        // without them; a drawing that holds no units morphs the text with its shape.
        let letters = option == MorphOption::ByChar;
        let (split_a, units_a) = units::split(found_a, &format!("{FROM}{}", a.key), letters);
        let (split_b, units_b) = units::split(found_b, &b.key, letters);
        let by_unit = option != MorphOption::ByObject && !units_a.is_empty() && !units_b.is_empty();
        if option != MorphOption::ByObject && !by_unit && !(a.text.is_empty() && b.text.is_empty())
        {
            approximated.push(Unplayed {
                target: Some(b.key.clone()),
                what: "a morph by word or by letter of a text drawn without its words or \
                       letters apart, drawn by object",
            });
        }
        let (found_a, found_b) = if by_unit {
            (&split_a, &split_b)
        } else {
            (found_a, found_b)
        };
        let (pair_items, rough) = paired((found_a, &a.rest), (found_b, &b.rest), q, &mut budget)?;
        if rough {
            approximated.push(Unplayed {
                target: Some(b.key.clone()),
                what: "a morph between two outlines of different elements, walked along \
                       their lengths",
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
        let mut g = g.clone();
        g.items = taken(&g.items, at.then(g.transform), keys, found);
        out.push(Item::Group(g));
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

/// The map from a box's unit square to the slide.
fn unit_to_slide(rest: &Rest) -> Affine {
    Affine::translate(rest.cx, rest.cy)
        .then(Affine::rotate(rest.rot, 0.0, 0.0))
        .then(Affine::translate(-rest.w / 2.0, -rest.h / 2.0))
        .then(Affine::scale(rest.w.max(1.0), rest.h.max(1.0)))
}

/// The box between `a` and `b` at `q`, turned the short way.
fn rest_between(a: &Rest, b: &Rest, q: f64) -> Rest {
    let lerp = |x: f64, y: f64| x + (y - x) * q;
    let mut turn = (b.rot - a.rot) % 360.0;
    if turn > 180.0 {
        turn -= 360.0;
    } else if turn < -180.0 {
        turn += 360.0;
    }
    Rest {
        cx: lerp(a.cx, b.cx),
        cy: lerp(a.cy, b.cy),
        w: lerp(a.w, b.w),
        h: lerp(a.h, b.h),
        rot: a.rot + turn * q,
    }
}

/// What an element's group draws, on the slide: its plain paths, and everything else.
struct Parts {
    paths: Vec<PathItem>,
    rest: Vec<(Item, Affine)>,
}

/// The parts of `group` (in a space `at` places on the slide).
fn parts(group: &Group, at: Affine) -> Parts {
    let mut out = Parts {
        paths: Vec::new(),
        rest: Vec::new(),
    };
    collect(&group.items, at.then(group.transform), &mut out);
    out
}

fn collect(items: &[Item], at: Affine, out: &mut Parts) {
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
                out.paths.push(p);
            }
            Item::Group(g)
                if g.clip.is_none()
                    && g.mask.is_none()
                    && g.filter.is_none()
                    && g.opacity.get() >= 1.0 =>
            {
                collect(&g.items, at.then(g.transform), out);
            }
            other => out.rest.push((other.clone(), at)),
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

/// The pair of `a` and `b` (each found with the box it rests in) drawn at `q`, walking outlines
/// within what is left of the frame's `budget` of points; and whether an outline was walked or
/// crossed over rather than moved point for point.
fn paired(
    (a, a_rest): (&Found, &Rest),
    (b, b_rest): (&Found, &Rest),
    q: f64,
    budget: &mut usize,
) -> Result<(Vec<Item>, bool), PlaybackError> {
    let now = unit_to_slide(&rest_between(a_rest, b_rest, q));
    let (Some(a_unit), Some(b_unit)) = (
        unit_to_slide(a_rest).inverse(),
        unit_to_slide(b_rest).inverse(),
    ) else {
        return Ok((vec![placed(b, Affine::IDENTITY, q)?], true));
    };
    let pa = parts(&a.group, a.at);
    let pb = parts(&b.group, b.at);
    let mut out = Vec::new();
    let mut rough = false;
    let paths_pair = !pa.paths.is_empty() && pa.paths.len() == pb.paths.len();
    if paths_pair {
        for (x, y) in pa.paths.iter().zip(&pb.paths) {
            let ux = x.path.transformed(a_unit);
            let uy = y.path.transformed(b_unit);
            match outline::between(&ux, &uy, q, budget) {
                Some((path, walked)) => {
                    rough |= walked;
                    out.push(Item::Path(path_between(x, y, path.transformed(now), q)?));
                }
                None => {
                    rough = true;
                    out.extend(crossed(x, y, (a_unit, b_unit, now), q)?);
                }
            }
        }
    } else {
        rough |= !(pa.paths.is_empty() && pb.paths.is_empty());
        for x in &pa.paths {
            out.push(moved_item(Item::Path(x.clone()), a_unit, now, 1.0 - q)?);
        }
        for y in &pb.paths {
            out.push(moved_item(Item::Path(y.clone()), b_unit, now, q)?);
        }
    }
    for (item, at) in &pa.rest {
        out.push(moved_item(item.clone(), a_unit.then(*at), now, 1.0 - q)?);
    }
    for (item, at) in &pb.rest {
        out.push(moved_item(item.clone(), b_unit.then(*at), now, q)?);
    }
    Ok((out, rough))
}

/// `item`, in slide space, carried by `to_unit` into its box and placed by `now`, at `opacity`.
fn moved_item(
    item: Item,
    to_unit: Affine,
    now: Affine,
    opacity: f64,
) -> Result<Item, PlaybackError> {
    let mut g = Group::new(vec![item]);
    g.transform = now.then(to_unit);
    Ok(Item::Group(faded(g, opacity)?))
}

/// The two paths of a pair whose outlines did not meet, crossed over in the box between.
fn crossed(
    x: &PathItem,
    y: &PathItem,
    (a_unit, b_unit, now): (Affine, Affine, Affine),
    q: f64,
) -> Result<Vec<Item>, PlaybackError> {
    Ok(vec![
        moved_item(Item::Path(x.clone()), a_unit, now, 1.0 - q)?,
        moved_item(Item::Path(y.clone()), b_unit, now, q)?,
    ])
}

/// The path `path` painted between `x`'s and `y`'s fills and strokes at `q`.
fn path_between(x: &PathItem, y: &PathItem, path: Path, q: f64) -> Result<PathItem, PlaybackError> {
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
    Ok(PathItem {
        path,
        fill,
        stroke,
        stroke_first: y.stroke_first,
        edges: EdgeMode::Smooth,
        frame: None,
        growth: None,
    })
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
