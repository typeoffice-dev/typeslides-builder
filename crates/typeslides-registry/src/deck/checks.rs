//! Checks that need the built deck: a slide's layout id among the deck's layouts, slide
//! keys unique, each slide placeholder paired with one of its layout, each morph name
//! paired with a shape of the slide before and each link to a custom show naming one the
//! deck has (`docs/design/agent-authoring.md`, the code list).

use std::collections::{BTreeSet, HashSet};

use typecore_ooxml::Value;
use typecore_registry::steps::yield_now;
use typeslides_model::references::{custom_show_ids, show_ids_in};
use typeslides_model::resolve::Scope;

use super::resite::Moves;
use super::*;
use crate::convenience::MORPH_PREFIX;
use crate::morph::{has_morph_transition, names_in, unpaired_names};

/// What the checks over the built deck found of one slide.
#[derive(Debug, Clone)]
pub(super) struct Checks {
    /// The findings on its layout and placeholders.
    layout: Vec<Diagnostic>,
    /// Its morph names, in shape tree order, each with where it was written.
    morphs: Vec<(String, Site)>,
    /// Whether its transition is a morph.
    morph_transition: bool,
    /// The custom show ids its links name, each with where it was written.
    shows: Vec<(i64, Site)>,
}

/// What a deck gives the checks of each of its slides.
pub(super) struct Checked<'d> {
    deck: &'d Deck,
    profiles: &'d Profiles,
    /// The ids of the deck's layouts, in order.
    pub(super) layouts: Vec<&'d str>,
    /// The ids of the deck's custom shows.
    shows: BTreeSet<i64>,
}

impl<'d> Checked<'d> {
    pub(super) fn of(deck: &'d Deck, profiles: &'d Profiles) -> Self {
        Checked {
            deck,
            profiles,
            layouts: deck
                .masters
                .iter()
                .flat_map(|m| m.layouts.iter().map(|l| l.key.as_str()))
                .collect(),
            shows: custom_show_ids(&deck.presentation),
        }
    }

    /// What the checks find of the slide at `i`, built from `node`.
    pub(super) fn slide(&self, i: usize, node: &Node) -> Checks {
        let slide = &self.deck.slides[i];
        let xml = typecore_ooxml::write_fragment(&slide.slide, "p:sld");
        Checks {
            layout: self.layout_findings(i, node),
            morphs: slide_morphs(&xml, node),
            morph_transition: has_morph_transition(&slide.slide),
            shows: slide_shows(&xml, node),
        }
    }

    /// The findings on the slide at `i` alone, built from `node`, of which the checks found
    /// `checks`: on its layout and placeholders, then on its links to a custom show the deck
    /// lacks.
    pub(super) fn findings(&self, i: usize, node: &Node, checks: &Checks) -> Vec<Diagnostic> {
        let mut out = checks.layout.clone();
        // A link to a custom show the deck lacks is refused where it is authored; a module marked
        // as imported keeps what it states.
        let mut dangling = checks
            .shows
            .iter()
            .filter(|(id, _)| !self.shows.contains(id))
            .peekable();
        // The profile is read only for a slide that links to a show the deck lacks.
        if dangling.peek().is_none()
            || self.profiles.at(node.source.as_ref()) == Some(Profile::Imported)
        {
            return out;
        }
        let key = &self.deck.slides[i].key;
        out.extend(dangling.map(|(id, site)| {
            Diagnostic::new(
                Code::ReferenceDangling,
                format!(
                    "slide {key:?}: a link names the custom show {id}, which the deck does not have"
                ),
            )
            .prop("hyperlink")
            .actual(id.to_string())
            .expected(self.shows.iter().map(i64::to_string))
            .at(site.clone())
        }));
        out
    }

    /// The findings on the morph names of the slide at `i`, of which the checks found `checks`:
    /// `previous` is what they found of the slide before it and `next` of the one after it.
    pub(super) fn morph_findings(
        &self,
        i: usize,
        checks: &Checks,
        previous: Option<&Checks>,
        next: Option<&Checks>,
    ) -> Vec<Diagnostic> {
        if checks.morphs.is_empty() {
            return Vec::new();
        }
        let names = |of: &Checks| -> Vec<String> {
            of.morphs.iter().map(|(name, _)| name.clone()).collect()
        };
        unpaired_names(
            &self.deck.slides[i].key,
            &names(checks),
            checks.morph_transition,
            &previous.map(names).unwrap_or_default(),
            next.is_some_and(|next| next.morph_transition),
        )
        .into_iter()
        .map(|unpaired| {
            let site = checks
                .morphs
                .iter()
                .find(|(name, _)| *name == unpaired.morph)
                .map(|(_, site)| site.clone())
                .unwrap_or_default();
            Diagnostic::new(Code::MorphUnpaired, unpaired.to_string())
                .prop("morph")
                .actual(unpaired.morph.as_str())
                .expected(unpaired.previous.iter().map(String::as_str))
                .at(site)
        })
        .collect()
    }
}

impl Checks {
    /// What they found, placed where `moves` puts its elements.
    pub(super) fn moved(&self, moves: &Moves) -> Option<Checks> {
        Some(Checks {
            layout: self
                .layout
                .iter()
                .map(|d| moves.diagnostic(d))
                .collect::<Option<_>>()?,
            morphs: self
                .morphs
                .iter()
                .map(|(name, site)| Some((name.clone(), moves.site(site)?)))
                .collect::<Option<_>>()?,
            morph_transition: self.morph_transition,
            shows: self
                .shows
                .iter()
                .map(|(id, site)| Some((*id, moves.site(site)?)))
                .collect::<Option<_>>()?,
        })
    }

    /// Whether the slides beside a slide pair with its morphs as they pair with `other`'s.
    pub(super) fn pairs_as(&self, other: &Checks) -> bool {
        self.morph_transition == other.morph_transition && self.morphs == other.morphs
    }
}

impl Builder<'_> {
    /// `slides` are the slide nodes in the order of `deck.slides`. A slide `kept` took from
    /// the last build is checked from what that build's checks found of it. Run in steps
    /// (`typecore_registry::steps`): it yields after each slide it checks anew.
    pub(super) async fn check_slides(
        &mut self,
        deck: &Deck,
        slides: &[&Node],
        profiles: &Profiles,
        kept: Option<&mut Slides<'_>>,
    ) {
        let checked = Checked::of(deck, profiles);
        let mut keys = HashSet::with_capacity(deck.slides.len());
        // What the checks found of each slide, and whether its layout findings are the last
        // build's.
        let mut found: Vec<(Checks, bool)> = Vec::with_capacity(deck.slides.len());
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
                .and_then(|k| k.checks(i, &slide.layout, &checked.layouts));
            let anew = taken.is_none();
            let (checks, layout_reused) = match taken {
                Some((checks, true)) => (checks.clone(), true),
                Some((checks, false)) => {
                    let layout = checked.layout_findings(i, node);
                    let checks = Checks {
                        layout,
                        ..checks.clone()
                    };
                    (checks, false)
                }
                None => (checked.slide(i, node), false),
            };
            for d in checked.findings(i, node, &checks) {
                self.writer.report(d);
            }
            found.push((checks, layout_reused));
            if anew {
                yield_now().await;
            }
        }
        for (i, (checks, _)) in found.iter().enumerate() {
            let previous = i.checked_sub(1).map(|i| &found[i].0);
            let next = found.get(i + 1).map(|(checks, _)| checks);
            for d in checked.morph_findings(i, checks, previous, next) {
                self.writer.report(d);
            }
        }
        if let Some(kept) = kept {
            for (i, (checks, layout_reused)) in found.into_iter().enumerate() {
                kept.keep_checks(i, checks, layout_reused);
            }
        }
    }
}

impl Checked<'_> {
    /// The findings on the layout and the placeholders of the slide at `i`, built from `node`.
    fn layout_findings(&self, i: usize, node: &Node) -> Vec<Diagnostic> {
        let (deck, layouts) = (self.deck, &self.layouts);
        let slide = &deck.slides[i];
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
