//! Which element of the outgoing slide a morph draws as which element of the incoming one
//! (`docs/design/playback.md`, 「모핑」): the elements of each slide's own shape tree, read once
//! with the slide's timeline, and the pairs PowerPoint makes of them.

use std::collections::{BTreeMap, VecDeque};

use typecore_model::relationship::RelTarget;
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use crate::targets::{Rest, Target};

/// What a morph knows of one element of a slide's own shape tree.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Element {
    /// The key of the group that draws it (`<slide key>/<index>`).
    pub key: String,
    /// `p:cNvPr@name`.
    pub name: String,
    pub kind: Kind,
    /// A shape's geometry: its preset's name, or `custom`; `None` for other elements.
    pub geometry: Option<String>,
    /// The text of its body, paragraphs joined by a line feed; empty for none.
    pub text: String,
    /// A picture's image: the deck path of the file its `a:blip@r:embed` names.
    pub image: Option<String>,
    pub rest: Rest,
}

/// The kind of an element, as a morph pairs elements without names in common.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Shape,
    Picture,
    Connector,
    Group,
    /// A table, chart, diagram or other graphic frame.
    Frame,
}

/// The elements of the slide at `index`'s own shape tree, in drawing order, with the boxes
/// `targets` read of them.
pub(crate) fn elements(
    deck: &Deck,
    index: usize,
    targets: &BTreeMap<String, Target>,
) -> Vec<Element> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Vec::new();
    };
    tree.choice
        .iter()
        .enumerate()
        .filter_map(|(i, child)| {
            let mut geometry = None;
            let mut image = None;
            let (c_nv_pr, kind, text) = match child {
                p::GroupShapeChoiceChoice::Sp(s) => {
                    geometry = Some(geometry_of(s.sp_pr.as_deref()));
                    (
                        s.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                        Kind::Shape,
                        text_of(s.tx_body.as_deref()),
                    )
                }
                p::GroupShapeChoiceChoice::Pic(s) => {
                    image = s
                        .blip_fill
                        .as_deref()
                        .and_then(|f| f.blip.as_deref())
                        .and_then(|b| b.r_embed.as_deref())
                        .and_then(|id| slide.rels.iter().find(|r| r.id == id))
                        .and_then(|r| match &r.target {
                            RelTarget::Asset(path) => Some(path.clone()),
                            _ => None,
                        });
                    (
                        s.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                        Kind::Picture,
                        String::new(),
                    )
                }
                p::GroupShapeChoiceChoice::CxnSp(s) => (
                    s.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                    Kind::Connector,
                    String::new(),
                ),
                p::GroupShapeChoiceChoice::GrpSp(g) => (
                    g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                    Kind::Group,
                    String::new(),
                ),
                p::GroupShapeChoiceChoice::GraphicFrame(s) => (
                    s.nv_graphic_frame_pr
                        .as_deref()
                        .and_then(|n| n.c_nv_pr.as_deref()),
                    Kind::Frame,
                    String::new(),
                ),
                p::GroupShapeChoiceChoice::ContentPart(_)
                | p::GroupShapeChoiceChoice::ContentPart14(_) => return None,
            };
            let c_nv_pr = c_nv_pr?;
            let target = targets.get(&c_nv_pr.id?.to_string())?;
            Some(Element {
                key: format!("{}/{i}", slide.key),
                name: c_nv_pr.name.clone().unwrap_or_default(),
                kind,
                geometry,
                text,
                image,
                rest: target.rest,
            })
        })
        .collect()
}

/// A shape's geometry as a morph compares it: the preset's name, `custom` for a custom
/// geometry, `rect` (the default) for none stated.
fn geometry_of(sp_pr: Option<&a::ShapeProperties>) -> String {
    match sp_pr.and_then(|s| s.choice.as_ref()) {
        Some(a::ShapePropertiesChoiceChoice::PrstGeom(g)) => g
            .prst
            .as_ref()
            .map_or_else(|| "rect".to_owned(), Value::format),
        Some(a::ShapePropertiesChoiceChoice::CustGeom(_)) => "custom".to_owned(),
        None => "rect".to_owned(),
    }
}

/// The text of a body: its runs, fields and line breaks, paragraphs joined by a line feed.
fn text_of(body: Option<&a::TextBody>) -> String {
    let Some(body) = body else {
        return String::new();
    };
    body.p
        .iter()
        .map(|para| {
            para.choice
                .iter()
                .map(|c| match c {
                    a::TextParagraphChoiceChoice::R(r) => r.t.clone().unwrap_or_default(),
                    a::TextParagraphChoiceChoice::Fld(f) => f.t.clone().unwrap_or_default(),
                    a::TextParagraphChoiceChoice::Br(_) => "\u{b}".to_owned(),
                    a::TextParagraphChoiceChoice::M(_) => String::new(),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The prefix of a name that pairs an element with the element of the other slide of the same
/// name, whatever else differs.
const MORPH_NAME: &str = "!!";

/// The pairs of `from` and `into` by index, in the order of `into`, and the elements of each
/// left unpaired, measured on PowerPoint 16.114's movies (`playback-morph`). Each rule pairs
/// what the earlier ones left:
/// 1. the same name beginning with `!!`, whatever else differs;
/// 2. the same name;
/// 3. the same kind and geometry and the same text, not empty; two pictures of the same image
///    file (PowerPoint 16.114's movie: a red and a blue picture that swap places cross over);
/// 4. the same kind and geometry: the pair of the closest colour first (`colours`, each
///    element's first solid colour, index for index), then the closest centres. A white and a
///    black box crossing each other's places pair by colour; two white boxes pair by place.
///
/// Elements of other kinds or geometries stay unpaired and fade.
pub(crate) fn pairs(
    from: &[Element],
    into: &[Element],
    (from_colours, into_colours): (Colours<'_>, Colours<'_>),
) -> Pairing {
    let mut taken_from = vec![false; from.len()];
    let mut into_pair: Vec<Option<usize>> = vec![None; into.len()];
    // Rules 1 to 3 look each incoming element up by its key among the outgoing elements not yet
    // paired, first in drawing order: work in the elements' count and the log of it.
    let keys: [Key; 3] = [
        |e| e.name.starts_with(MORPH_NAME).then(|| e.name.clone()),
        |e| (!e.name.is_empty()).then(|| e.name.clone()),
        |e| match &e.image {
            Some(image) => Some(format!("{:?}\u{0}image\u{0}{image}", e.kind)),
            None => (!e.text.is_empty())
                .then(|| format!("{:?}\u{0}{:?}\u{0}{}", e.kind, e.geometry, e.text)),
        },
    ];
    for key in keys {
        let mut waiting: BTreeMap<String, VecDeque<usize>> = BTreeMap::new();
        for (i, a) in from.iter().enumerate() {
            if !taken_from[i]
                && let Some(k) = key(a)
            {
                waiting.entry(k).or_default().push_back(i);
            }
        }
        for (j, b) in into.iter().enumerate() {
            if into_pair[j].is_some() {
                continue;
            }
            if let Some(i) = key(b)
                .and_then(|k| waiting.get_mut(&k))
                .and_then(VecDeque::pop_front)
            {
                taken_from[i] = true;
                into_pair[j] = Some(i);
            }
        }
    }
    let left_from: Vec<usize> = (0..from.len()).filter(|&i| !taken_from[i]).collect();
    let left_into: Vec<usize> = (0..into.len())
        .filter(|&j| into_pair[j].is_none())
        .collect();
    // Rule 4 weighs every pair of the elements left: past MOST_BY_PLACE on either slide they
    // stay unpaired and fade, and the morph reports it.
    let capped = left_from.len() > MOST_BY_PLACE || left_into.len() > MOST_BY_PLACE;
    if !capped {
        let colour = |c: Colours<'_>, k: usize| c.get(k).copied().flatten();
        let mut candidates: Vec<(u32, f64, usize, usize)> = Vec::new();
        for &j in &left_into {
            let b = &into[j];
            for &i in &left_from {
                let a = &from[i];
                if a.kind != b.kind || a.geometry != b.geometry {
                    continue;
                }
                let apart = match (colour(from_colours, i), colour(into_colours, j)) {
                    (Some(x), Some(y)) => x
                        .iter()
                        .zip(&y)
                        .map(|(p, q)| u32::from(p.abs_diff(*q)))
                        .sum(),
                    (None, None) => 0,
                    _ => 3 * 256,
                };
                let distance = libm::hypot(a.rest.cx - b.rest.cx, a.rest.cy - b.rest.cy);
                candidates.push((apart, distance, i, j));
            }
        }
        candidates.sort_by(|x, y| {
            x.0.cmp(&y.0)
                .then(x.1.total_cmp(&y.1))
                .then(x.2.cmp(&y.2))
                .then(x.3.cmp(&y.3))
        });
        for (_, _, i, j) in candidates {
            if !taken_from[i] && into_pair[j].is_none() {
                taken_from[i] = true;
                into_pair[j] = Some(i);
            }
        }
    }
    Pairing {
        pairs: into_pair
            .iter()
            .enumerate()
            .filter_map(|(j, i)| i.map(|i| (i, j)))
            .collect(),
        from_only: (0..from.len()).filter(|&i| !taken_from[i]).collect(),
        into_only: (0..into.len())
            .filter(|&j| into_pair[j].is_none())
            .collect(),
        capped,
    }
}

/// The most elements left on either slide after rules 1 to 3 that rule 4 pairs by colour and
/// place: it weighs every pair of them, at most 256 × 256.
pub(crate) const MOST_BY_PLACE: usize = 256;

/// The key a rule looks an element up by; `None` for an element the rule does not pair.
type Key = fn(&Element) -> Option<String>;

/// Each element's first solid colour, element for element, as rule 4 compares them.
pub(crate) type Colours<'a> = &'a [Option<[u8; 3]>];

/// The elements a morph pairs, by their index in each slide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pairing {
    /// `(outgoing, incoming)`, in the incoming slide's drawing order.
    pub pairs: Vec<(usize, usize)>,
    /// The outgoing slide's elements no incoming one pairs with.
    pub from_only: Vec<usize>,
    /// The incoming slide's elements no outgoing one pairs with.
    pub into_only: Vec<usize>,
    /// Whether more elements were left than rule 4 pairs ([`MOST_BY_PLACE`]).
    pub capped: bool,
}
