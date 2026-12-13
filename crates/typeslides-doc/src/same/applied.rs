//! Tier C (`docs/design/import-restructuring.md`, 「같음의 등급」, P3): a difference in a
//! shape's paragraph or run properties (`a:pPr`, `a:rPr`, `a:endParaRPr` in its text body)
//! is no difference when the shape's text applies the same values in both decks: the text
//! the layout measures and the paint the drawing fills it with, every inherited value
//! resolved. Every other difference stays one.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_model::schema::a;
use typecore_registry::sites::ShapeSite;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;
use typeslides_registry::sited_parts;
use typeslides_text::applied::{shape_text_body, shape_text_paint};

use super::xml::{shape_segment, site_part_path};
use crate::DeckModel;
use crate::layout::tree::tree_of;
use typecore_doc::Difference;

/// The elements of a text body's paragraph whose values the shape's applied text holds.
const TEXT_PROPERTIES: &[&str] = &["pPr", "rPr", "endParaRPr"];

/// Takes out of `out` the differences in a shape's paragraph and run properties where the
/// shape's text applies the same values in `a` and `b`.
pub(super) fn drop_unapplied(a: &Built, b: &Built, out: &mut Vec<Difference>) {
    let mut by_shape: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, d) in out.iter().enumerate() {
        if let Some(shape) = text_property_shape(&d.path.0) {
            by_shape.entry(shape).or_default().push(i);
        }
    }
    if by_shape.is_empty() {
        return;
    }
    let (left, right) = (site_paths(a), site_paths(b));
    let mut dropped = BTreeSet::new();
    let a_model = DeckModel::of(a);
    let b_model = DeckModel::of(b);
    for (shape, at) in by_shape {
        let (Some(l), Some(r)) = (left.get(&shape), right.get(&shape)) else {
            continue;
        };
        if let (Some(lt), Some(rt)) = (applied_at(&a_model.deck, l), applied_at(&b_model.deck, r))
            && lt == rt
        {
            dropped.extend(at);
        }
    }
    let mut i = 0;
    out.retain(|_| {
        let keep = !dropped.contains(&i);
        i += 1;
        keep
    });
}

/// The path of the shape whose paragraph or run properties `path` lies in: the path up to
/// the text body, when a later segment is one of [`TEXT_PROPERTIES`] inside a paragraph.
fn text_property_shape(path: &str) -> Option<String> {
    let segments: Vec<&str> = path.split('/').collect();
    let body = segments.iter().position(|s| *s == "txBody")?;
    let name = |s: &str| -> String {
        let s = s.split(['@', '#']).next().unwrap_or(s);
        s.split('[').next().unwrap_or(s).to_string()
    };
    let paragraph = segments.get(body + 1).map(|s| name(s));
    let inside = segments[body + 1..]
        .iter()
        .any(|s| TEXT_PROPERTIES.contains(&name(s).as_str()));
    (paragraph.as_deref() == Some("p") && inside).then(|| segments[..body].join("/"))
}

/// Each shape-tree element's path, as differences name it, with its part and location.
fn site_paths(built: &Built) -> BTreeMap<String, (PartRef, Vec<usize>)> {
    let deck_model = DeckModel::of(built);
    let sited: Vec<(PartRef, &ShapeSite)> = sited_parts(&built.sites, &deck_model.deck).collect();
    let keys: BTreeMap<(PartRef, &[usize]), Option<&str>> = sited
        .iter()
        .map(|(part, s)| {
            (
                (*part, s.location.as_slice()),
                s.site.element.as_ref().and_then(|e| e.key.as_deref()),
            )
        })
        .collect();
    let mut out = BTreeMap::new();
    for (part, s) in &sited {
        let Some(mut path) = site_part_path(&deck_model.deck, *part) else {
            continue;
        };
        for depth in 1..=s.location.len() {
            let location = &s.location[..depth];
            let key = keys.get(&(*part, location)).copied().flatten();
            path.push('/');
            path.push_str(&shape_segment(key, location));
        }
        out.insert(path, (*part, s.location.clone()));
    }
    out
}

/// The text the shape at `location` of `part` applies ([`applied_text`]).
fn applied_at(deck: &Deck, (part, location): &(PartRef, Vec<usize>)) -> Option<String> {
    let shape = shape_at(tree_of(deck, *part)?, location)?;
    let scope = match *part {
        PartRef::Slide(s) => Scope::slide(deck, s),
        PartRef::Layout { master, layout } => Scope::layout(deck, master, layout),
        PartRef::Master(m) => Scope::master(deck, m),
        PartRef::NotesMaster => Scope::notes_master(deck),
        PartRef::HandoutMaster => Scope::handout_master(deck),
    }
    .ok()?;
    applied_text(&scope, shape)
}

/// The text a shape applies in `scope`, printed: its measured text body and its paint,
/// every inherited value resolved; `None` when it cannot be read.
/// The text is read in tier B's canonical form ([`canonical_runs`]), so two shapes whose
/// runs tier B already takes as the same apply the same text.
pub(crate) fn applied_text(scope: &Scope<'_>, shape: &p::Shape) -> Option<String> {
    let shape = canonical_runs(shape);
    let body = shape_text_body(scope, &shape).ok()?;
    let paint = shape_text_paint(scope, &shape).ok()?;
    Some(format!("{body:?}\n{paint:?}"))
}

/// `shape` with its text in tier B's canonical form: the spell-check state out of every run
/// property element, one left stating nothing out too, and adjacent runs that state the same
/// properties joined (`canonical.rs`).
pub(crate) fn canonical_runs(shape: &p::Shape) -> p::Shape {
    let mut out = shape.clone();
    let Some(body) = out.tx_body.as_deref_mut() else {
        return out;
    };
    let clean = |r: &mut Option<Box<a::TextCharacterProperties>>| {
        if let Some(props) = r.as_deref_mut() {
            props.dirty = None;
            props.err = None;
            props.smt_clean = None;
            props.smt_id = None;
            if *props == a::TextCharacterProperties::default() {
                *r = None;
            }
        }
    };
    for paragraph in &mut body.p {
        clean(&mut paragraph.end_para_r_pr);
        let mut joined: Vec<a::TextParagraphChoiceChoice> = Vec::new();
        for mut content in std::mem::take(&mut paragraph.choice) {
            match &mut content {
                a::TextParagraphChoiceChoice::R(r) => clean(&mut r.r_pr),
                a::TextParagraphChoiceChoice::Fld(f) => clean(&mut f.r_pr),
                _ => {}
            }
            if let (
                Some(a::TextParagraphChoiceChoice::R(before)),
                a::TextParagraphChoiceChoice::R(r),
            ) = (joined.last_mut(), &content)
                && before.r_pr == r.r_pr
                && before.unknown == r.unknown
            {
                let text = format!(
                    "{}{}",
                    before.t.as_deref().unwrap_or_default(),
                    r.t.as_deref().unwrap_or_default()
                );
                before.t = Some(text);
                continue;
            }
            joined.push(content);
        }
        paragraph.choice = joined;
    }
    out
}

/// The shape at `location` in a shape tree, inside its groups.
pub(crate) fn shape_at<'d>(tree: &'d p::GroupShape, location: &[usize]) -> Option<&'d p::Shape> {
    let (last, groups) = location.split_last()?;
    let mut group = tree;
    for i in groups {
        match group.choice.get(*i)? {
            p::GroupShapeChoiceChoice::GrpSp(g) => group = g,
            _ => return None,
        }
    }
    match group.choice.get(*last)? {
        p::GroupShapeChoiceChoice::Sp(sp) => Some(sp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::text_property_shape;

    #[test]
    fn a_text_property_path_names_its_shape() {
        assert_eq!(
            text_property_shape("slide:a/shape:t/txBody/p[1]/r[0]/rPr@sz").as_deref(),
            Some("slide:a/shape:t")
        );
        assert_eq!(
            text_property_shape("slide:a/shape:g/shape:t/txBody/p/pPr").as_deref(),
            Some("slide:a/shape:g/shape:t")
        );
        // A list style is what other text inherits from: no text property of the shape.
        assert_eq!(
            text_property_shape("slide:a/shape:t/txBody/lstStyle/lvl1pPr@algn"),
            None
        );
        assert_eq!(
            text_property_shape("slide:a/shape:t/txBody/p[0]/r/t#text"),
            None
        );
        assert_eq!(text_property_shape("slide:a/shape:t/spPr/xfrm"), None);
    }
}
