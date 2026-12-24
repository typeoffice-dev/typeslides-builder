//! Checks that need the built deck: a slide's layout id among the deck's layouts, slide
//! keys unique, each slide placeholder paired with one of its layout, each morph name
//! paired with a shape of the slide before and each link to a custom show naming one the
//! deck has (`docs/design/agent-authoring.md`, the code list).

use std::collections::HashSet;

use typecore_ooxml::Value;
use typecore_registry::steps::yield_now;
use typeslides_model::resolve::Scope;

use super::*;
use crate::convenience::MORPH_PREFIX;
use crate::morph::{has_morph_transition, names_in, pair_morphs};
use crate::shows::{custom_show_ids, show_ids_in};

use super::memo::Checks;

impl Builder<'_> {
    /// `slides` are the slide nodes in the order of `deck.slides`. A slide `kept` took from
    /// the last build is checked from what that build's checks found of it. Run in steps
    /// (`typecore_registry::steps`): it yields after each slide it checks anew.
    pub(super) async fn check_slides(
        &mut self,
        deck: &Deck,
        slides: &[&Node],
        profiles: &Profiles,
        mut kept: Option<&mut Slides<'_>>,
    ) {
        let layouts: Vec<&str> = deck
            .masters
            .iter()
            .flat_map(|m| m.layouts.iter().map(|l| l.key.as_str()))
            .collect();
        let shows = custom_show_ids(deck);
        let mut keys = HashSet::with_capacity(deck.slides.len());
        let mut morphs = Vec::with_capacity(deck.slides.len());
        for (i, (slide, node)) in deck.slides.iter().zip(slides).enumerate() {
            if !keys.insert(slide.key.as_str()) {
                self.writer.report(
                    Diagnostic::new(
                        Code::KeyDuplicate,
                        format!("two slides have the key {:?}", slide.key),
                    )
                    .actual(slide.key.as_str())
                    .at(*node),
                );
            }
            let taken = kept
                .as_deref()
                .and_then(|k| k.checks(i, &slide.layout, &layouts));
            let (layout, reused_layout) = match taken {
                Some((checks, true)) => (checks.layout.clone(), true),
                _ => (self.layout_findings(deck, i, slide, node, &layouts), false),
            };
            let anew = taken.is_none();
            let (names, morph_transition, linked) = match taken {
                Some((checks, _)) => (
                    checks.morphs.clone(),
                    checks.morph_transition,
                    checks.shows.clone(),
                ),
                None => {
                    let xml = typecore_ooxml::write_fragment(&slide.slide, "p:sld");
                    (
                        slide_morphs(&xml, node),
                        has_morph_transition(&slide.slide),
                        slide_shows(&xml, node),
                    )
                }
            };
            for d in &layout {
                self.writer.report(d.clone());
            }
            // A link to a custom show the deck lacks is refused where it is authored; an imported
            // slide keeps it as read (`crate::shows`).
            let dangling: Vec<_> = linked
                .iter()
                .filter(|(id, _)| !shows.contains(id))
                .collect();
            // The profile is read only for a slide that links to a show the deck lacks.
            let imported = !dangling.is_empty()
                && profiles.at(node.source.as_ref()) == Some(Profile::Imported);
            for (id, site) in dangling.into_iter().filter(|_| !imported) {
                self.writer.report(
                    Diagnostic::new(
                        Code::ReferenceDangling,
                        format!(
                            "slide {:?}: a link names the custom show {id}, which the deck does not have",
                            slide.key
                        ),
                    )
                    .prop("hyperlink")
                    .actual(id.to_string())
                    .expected(shows.iter().map(i64::to_string))
                    .at(site.clone()),
                );
            }
            morphs.push((names.clone(), morph_transition));
            if let Some(k) = kept.as_deref_mut() {
                let checks = Checks {
                    layout,
                    morphs: names,
                    morph_transition,
                    shows: linked,
                };
                k.keep_checks(i, checks, reused_layout);
            }
            if anew {
                yield_now().await;
            }
        }
        let names: Vec<(Vec<String>, bool)> = morphs
            .iter()
            .map(|(names, morph)| (names.iter().map(|(n, _)| n.clone()).collect(), *morph))
            .collect();
        for unpaired in pair_morphs(deck, &names) {
            let Some(i) = deck.slides.iter().position(|s| s.key == unpaired.slide) else {
                continue;
            };
            let site = morphs[i]
                .0
                .iter()
                .find(|(n, _)| *n == unpaired.morph)
                .map(|(_, site)| site.clone())
                .unwrap_or_else(|| Site::from(slides[i]));
            self.writer.report(
                Diagnostic::new(Code::MorphUnpaired, unpaired.to_string())
                    .prop("morph")
                    .actual(unpaired.morph.as_str())
                    .expected(unpaired.previous.iter().map(String::as_str))
                    .at(site),
            );
        }
    }

    /// The findings on slide `i`'s layout and placeholders.
    fn layout_findings(
        &self,
        deck: &Deck,
        i: usize,
        slide: &Slide,
        node: &Node,
        layouts: &[&str],
    ) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        // A slide naming no layout is reported where the slide is built.
        if slide.layout.is_empty() {
            return out;
        }
        if !layouts.contains(&slide.layout.as_str()) {
            let mut expected = nearest(&slide.layout, layouts.iter().copied(), 5);
            if expected.is_empty() {
                expected = layouts.iter().map(|l| (*l).to_string()).collect();
            }
            out.push(
                Diagnostic::new(
                    Code::LayoutUnknown,
                    format!(
                        "slide {:?} follows layout {:?}, which no master has",
                        slide.key, slide.layout
                    ),
                )
                .prop("layout")
                .actual(slide.layout.as_str())
                .expected(expected)
                .at(node),
            );
            return out;
        }
        let Ok(scope) = Scope::slide(deck, i) else {
            return out;
        };
        let offered = scope.layout_placeholders();
        for ph in scope.unpaired_placeholders() {
            let ty = ph
                .type_
                .as_ref()
                .map_or_else(|| "obj".to_string(), Value::format);
            let stated = match ph.idx {
                Some(idx) => format!("type {ty:?}, idx {idx}"),
                None => format!("type {ty:?}"),
            };
            let site = placeholder_node(node, ph).map_or_else(|| Site::from(node), Site::from);
            out.push(
                Diagnostic::new(
                    Code::PlaceholderUnpaired,
                    format!(
                        "slide {:?}: the placeholder of {stated} pairs with no placeholder \
                         of layout {:?}, so it inherits nothing from it",
                        slide.key, slide.layout
                    ),
                )
                .prop("placeholder")
                .actual(stated)
                .expected(nearest_placeholders(ph, &offered))
                .at(site),
            );
        }
        out
    }
}

/// A slide's morph names, each with the node that states it, or the slide's where none
/// does; `xml` is the slide written.
fn slide_morphs(xml: &str, node: &Node) -> Vec<(String, Site)> {
    names_in(xml)
        .into_iter()
        .map(|name| {
            let site = morph_node(node, &name).map_or_else(|| Site::from(node), Site::from);
            (name, site)
        })
        .collect()
}

/// The node among a slide's descendants that states the morph value `value`, through the
/// `morph` convenience or a shape name written with the morph prefix.
fn morph_node<'n>(slide: &'n Node, value: &str) -> Option<&'n Node> {
    let named = format!("{MORPH_PREFIX}{value}");
    slide.children.iter().find_map(|c| match c {
        Child::Node(n) => {
            let states = matches!(n.props.get("morph"), Some(Prop::String(v)) if v == value)
                || matches!(n.props.get("name"), Some(Prop::String(v)) if *v == named);
            if states {
                Some(&**n)
            } else {
                morph_node(n, value)
            }
        }
        Child::Text(_) => None,
    })
}

/// The custom show ids the links of a slide written as `xml` name
/// (`ppaction://customshow?id=<id>`), in order, each with the node whose `hyperlink` or `href`
/// names it, or the slide's where none does.
fn slide_shows(xml: &str, node: &Node) -> Vec<(i64, Site)> {
    show_ids_in(xml)
        .into_iter()
        .map(|id| {
            let site = show_node(node, id).map_or_else(|| Site::from(node), Site::from);
            (id, site)
        })
        .collect()
}

/// The node among a slide's descendants whose `hyperlink`, `hoverHyperlink` or `href` links to the custom show
/// `id`.
fn show_node(slide: &Node, id: i64) -> Option<&Node> {
    slide.children.iter().find_map(|c| match c {
        Child::Node(n) => {
            let names = ["hyperlink", "hoverHyperlink", "href"].iter().any(|k| {
                matches!(n.props.get(*k), Some(Prop::Object(o))
                    if matches!(o.get("show"), Some(Prop::Number(s)) if *s == id as f64))
            });
            if names { Some(&**n) } else { show_node(n, id) }
        }
        Child::Text(_) => None,
    })
}

/// `{ type, idx }` written for a layout placeholder: `type "body", idx 1`.
fn described(ph: &p::Placeholder) -> String {
    let ty = ph
        .type_
        .as_ref()
        .map_or_else(|| "obj".to_string(), Value::format);
    match ph.idx {
        Some(idx) => format!("{{ type: {ty:?}, idx: {idx} }}"),
        None => format!("{{ type: {ty:?} }}"),
    }
}

/// The layout's placeholders nearest `ph`: those of the same type first, then by the
/// distance of their `idx` from `ph`'s, then in document order.
fn nearest_placeholders(ph: &p::Placeholder, offered: &[&p::Placeholder]) -> Vec<String> {
    let ty = |p: &p::Placeholder| p.type_.clone().unwrap_or(p::PlaceholderType::Obj);
    let wanted = ty(ph);
    let mut ranked: Vec<(bool, i64, usize, &p::Placeholder)> = offered
        .iter()
        .enumerate()
        .map(|(order, o)| {
            let gap = match (ph.idx, o.idx) {
                (Some(a), Some(b)) => (a - b).abs(),
                _ => i64::MAX,
            };
            (ty(o) != wanted, gap, order, *o)
        })
        .collect();
    ranked.sort_by_key(|(other_type, gap, order, _)| (*other_type, *gap, *order));
    ranked.into_iter().map(|(.., o)| described(o)).collect()
}

/// The node among a slide's descendants that states the placeholder `ph`, through the
/// `placeholder` convenience or the schema's `nvPr.ph`.
fn placeholder_node<'n>(slide: &'n Node, ph: &p::Placeholder) -> Option<&'n Node> {
    let ty = ph.type_.as_ref().map(Value::format);
    slide.children.iter().find_map(|c| match c {
        Child::Node(n) if states(n, ty.as_deref(), ph.idx) => Some(&**n),
        Child::Node(n) => placeholder_node(n, ph),
        Child::Text(_) => None,
    })
}

/// Whether a node states the placeholder of `ty` (`None`: no `type`, which is `obj`) and
/// `idx`.
fn states(node: &Node, ty: Option<&str>, idx: Option<i64>) -> bool {
    let stated = node.props.get("placeholder").or_else(|| {
        ["nvSpPr", "nvPicPr", "nvGraphicFramePr", "nvCxnSpPr"]
            .iter()
            .find_map(|nv| match node.props.get(*nv) {
                Some(Prop::Object(o)) => match o.get("nvPr") {
                    Some(Prop::Object(nv_pr)) => nv_pr.get("ph"),
                    _ => None,
                },
                _ => None,
            })
    });
    let Some(stated) = stated else {
        return false;
    };
    let (stated_type, stated_idx) = match stated {
        Prop::Object(o) => (
            match o.get("type") {
                Some(Prop::String(t)) => Some(t.as_str()),
                _ => None,
            },
            match o.get("idx") {
                Some(Prop::Number(n)) => Some(*n as i64),
                Some(Prop::String(s)) => s.parse().ok(),
                _ => None,
            },
        ),
        Prop::Bool(true) => (None, None),
        _ => return false,
    };
    stated_type.unwrap_or("obj") == ty.unwrap_or("obj") && stated_idx == idx
}
