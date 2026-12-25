//! A slide pattern on a deck (`docs/design/component-model.md`, slide patterns:
//! `pattern_layout` and the capacity of `search_patterns`): the slide layout of the deck a
//! pattern is placed on, and what each of the pattern's roles takes there.
//!
//! A pattern needs the placeholders its contract fills (`placeholders.fills`), each type as
//! often as it fills it; its body area pairs with the master's placeholder where the layout has
//! none. The deck's slide layout that holds all of them, and, among those, the one of the slide layout type of the pattern's design, is where
//! the pattern stands. A role that fills a placeholder takes what the placeholder holds: as many
//! items as it has lines and as many characters in an item as a line holds, never more than the
//! contract's own capacity. A role drawn in the body area keeps the contract's capacity, which
//! no placeholder of the deck measures.

use std::collections::BTreeMap;

use crate::SlidesQueryError;
use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_model::assets::DocumentFiles;
use typecore_ooxml::Value as _;
use typecore_registry::{Child, Node};
use typeslides_doc::DeckModel;
use typeslides_model::resolve::Scope;
use typeslides_registry::Registry;
use typeslides_registry::contract::RoleKind;

use crate::describe::{CapacityInfo, DeckContext, LayoutInfo, PlaceholderInfo, placeholder_type};
use crate::pattern_roles::{DesignPlaceholder, RolePlaceholders};
use crate::pattern_sources::{PatternSources, PatternView, RoleView};
use typecore_lang::QueryError;

/// The placeholder types a slide pattern whose designs fill `fills` needs its slide layout to
/// hold, each as often as it fills it. Its body area needs none: the area's placeholder pairs
/// with the layout's, else with the master's of its type, so a title-only layout lends its
/// master's body.
fn needed_of(fills: &[String]) -> Vec<&str> {
    fills.iter().map(|t| family(t)).collect()
}

/// The family of a placeholder type: a content placeholder has no type of its own.
fn family(kind: &str) -> &str {
    match kind {
        "obj" | "body" => "body",
        other => other,
    }
}

/// Whether a placeholder of the type `kind` is one the patterns fill: it is not the date, the
/// footer or the slide number.
fn fillable(kind: &str) -> bool {
    !matches!(kind, "dt" | "ftr" | "sldNum")
}

/// The placeholders of a layout the patterns fill.
fn filled(layout: &LayoutInfo) -> Vec<&PlaceholderInfo> {
    layout
        .placeholders
        .iter()
        .filter(|p| fillable(&p.kind))
        .collect()
}

/// The types in `needed` that `layout` does not hold, counting each as often as it is
/// needed.
fn missing(layout: &LayoutHolds, needed: &[&str]) -> Vec<String> {
    let mut held: Vec<&str> = layout
        .types
        .iter()
        .filter(|t| fillable(t))
        .map(|t| family(t))
        .collect();
    let mut out = Vec::new();
    for want in needed {
        match held.iter().position(|h| h == want) {
            Some(i) => {
                held.swap_remove(i);
            }
            None => out.push((*want).to_string()),
        }
    }
    out
}

/// A slide layout as a pattern's placement reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutHolds {
    /// The id a slide names it by.
    pub id: String,
    /// Its `type` token (`obj`, `twoObj`, ...).
    pub kind: Option<String>,
    /// The type of each of its placeholders, `obj` where one states none.
    pub types: Vec<String>,
}

/// A deck's slide layouts as a pattern's placement reads them: from a deck's context, or
/// straight from a built deck, whose placeholders need no measuring for it.
pub trait DeckLayouts {
    fn layout_holds(&self) -> Vec<LayoutHolds>;
}

impl DeckLayouts for DeckContext {
    fn layout_holds(&self) -> Vec<LayoutHolds> {
        layouts(self)
            .map(|l| LayoutHolds {
                id: l.id.clone(),
                kind: l.kind.clone(),
                types: l.placeholders.iter().map(|p| p.kind.clone()).collect(),
            })
            .collect()
    }
}

impl DeckLayouts for Built {
    fn layout_holds(&self) -> Vec<LayoutHolds> {
        let self_model = DeckModel::of(self);
        let deck = &self_model.deck;
        let mut out = Vec::new();
        for (mi, m) in deck.masters.iter().enumerate() {
            for (li, l) in m.layouts.iter().enumerate() {
                out.push(LayoutHolds {
                    id: l.key.clone(),
                    kind: l.layout.type_.as_ref().map(|t| t.format()),
                    types: Scope::layout(deck, mi, li)
                        .map(|s| {
                            s.layout_placeholders()
                                .into_iter()
                                .map(placeholder_type)
                                .collect()
                        })
                        .unwrap_or_default(),
                });
            }
        }
        out
    }
}

/// Whether the pattern is placed on a layout that holds what it fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Placement {
    /// A layout holds every placeholder the pattern fills.
    Placed,
    /// No layout does: `layout` is the closest and `missing` names what it lacks.
    PatternLayoutMissing,
}

/// The slide layout a pattern is placed on in a deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PatternLayout {
    pub pattern: String,
    pub placement: Placement,
    /// The id of the slide layout; the closest one where none holds all.
    pub layout: Option<String>,
    /// The placeholder types the pattern fills that `layout` lacks.
    pub missing: Vec<String>,
}

impl PatternLayout {
    /// The id of the slide layout a call of `design` of the slide pattern `pattern` is placed
    /// on; `pattern-layout-missing`, with the placeholders the pattern needs and the nearest
    /// slide layout, where the deck has none that holds them.
    pub(crate) fn required(
        self,
        pattern: &PatternView,
        design: &str,
    ) -> Result<String, QueryError> {
        match (self.placement, self.layout) {
            (Placement::Placed, Some(layout)) => Ok(layout),
            (_, nearest) => Err(SlidesQueryError::PatternLayoutMissing {
                pattern: pattern.id.clone(),
                design: design.to_string(),
                needs: needed_of(&pattern.fills)
                    .iter()
                    .map(|t| (*t).to_string())
                    .collect(),
                nearest,
            }
            .error()),
        }
    }
}

/// One role of a pattern on the deck's slide layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DeckSlot {
    pub name: String,
    pub holds: String,
    /// The most items the role takes there.
    pub items: u32,
    /// The most characters an item takes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chars: Option<u32>,
    /// The placeholder the role fills (`title`, `body`, `body#2`); `None` for a role drawn
    /// in the body area, whose capacity is the contract's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

/// A pattern as it stands on a deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DeckFit {
    #[serde(flatten)]
    pub layout: PatternLayout,
    pub slots: Vec<DeckSlot>,
}

fn layouts(context: &DeckContext) -> impl Iterator<Item = &LayoutInfo> {
    context.masters.iter().flat_map(|m| m.layouts.iter())
}

/// The slide layout of `deck` that a call of the library's slide pattern `id`, drawn as its
/// design `design` (its default without one), is placed on.
pub fn pattern_layout(
    deck: &impl DeckLayouts,
    id: &str,
    design: Option<&str>,
) -> Result<PatternLayout, QueryError> {
    layout_of(&PatternSources::library(), deck, id, design)
}

/// [`pattern_layout`] for the slide patterns of the deck of `files` as well: the components of
/// its `components/` folder whose contract is of the slide level.
pub fn pattern_layout_in(
    deck: &impl DeckLayouts,
    files: &dyn DocumentFiles,
    id: &str,
    design: Option<&str>,
) -> Result<PatternLayout, QueryError> {
    layout_of(
        &PatternSources::of_deck(Registry::shared(), files),
        deck,
        id,
        design,
    )
}

fn layout_of(
    sources: &PatternSources<'_>,
    deck: &impl DeckLayouts,
    id: &str,
    design: Option<&str>,
) -> Result<PatternLayout, QueryError> {
    let pattern = sources.view(id)?;
    let named = sources.design_of(&pattern, design)?;
    let layout_type = sources.layout_type(&pattern, &named)?;
    Ok(place_of(
        deck,
        &pattern.id,
        &needed_of(&pattern.fills),
        layout_type.as_deref(),
    ))
}

/// The slide layout of `deck` that a call of the slide pattern `pattern` is placed on, its
/// design of the slide layout type `layout_type`: the first that holds every placeholder the
/// pattern needs and is of that type, else the first that holds them; where none does, the one
/// that lacks the fewest, and what it lacks.
pub(crate) fn place(
    deck: &impl DeckLayouts,
    pattern: &PatternView,
    layout_type: Option<&str>,
) -> PatternLayout {
    place_of(deck, &pattern.id, &needed_of(&pattern.fills), layout_type)
}

/// [`place`] for the pattern `id`, which needs the placeholder types `need`.
fn place_of(
    deck: &impl DeckLayouts,
    id: &str,
    need: &[&str],
    layout_type: Option<&str>,
) -> PatternLayout {
    let scored: Vec<(LayoutHolds, Vec<String>)> = deck
        .layout_holds()
        .into_iter()
        .map(|l| {
            let m = missing(&l, need);
            (l, m)
        })
        .collect();
    let holding = |of_type: bool| {
        scored.iter().find(|(l, m)| {
            m.is_empty() && (!of_type || l.kind.is_some() && l.kind.as_deref() == layout_type)
        })
    };
    let (layout, missing) = holding(true)
        .or_else(|| holding(false))
        .or_else(|| scored.iter().min_by_key(|(_, m)| m.len()))
        .map_or((None, Vec::new()), |(l, m)| (Some(l.id.clone()), m.clone()));
    PatternLayout {
        pattern: id.to_string(),
        placement: if layout.is_some() && missing.is_empty() {
            Placement::Placed
        } else {
            Placement::PatternLayoutMissing
        },
        layout,
        missing,
    }
}

/// The slide layouts of `deck` that the slide patterns called in `slide`, a `Slide` element of
/// the evaluated tree of the deck of `files`, do not stand on: each by its id, with the
/// placeholder types it lacks. A slide that calls no pattern stands on any layout.
pub fn layouts_lacking(
    deck: &impl DeckLayouts,
    files: &Files,
    slide: &Node,
) -> BTreeMap<String, Vec<String>> {
    let patterns = PatternSources::of_deck(Registry::shared(), files).views();
    let mut called = Vec::new();
    patterns_called(slide, &patterns, &mut called);
    let mut lacking = BTreeMap::new();
    if called.is_empty() {
        return lacking;
    }
    for layout in deck.layout_holds() {
        let lacks = called
            .iter()
            .map(|pattern| missing(&layout, &needed_of(&pattern.fills)))
            .max_by_key(Vec::len)
            .unwrap_or_default();
        if !lacks.is_empty() {
            lacking.insert(layout.id, lacks);
        }
    }
    lacking
}

/// The patterns of `patterns` that elements under `node` call.
fn patterns_called<'p>(node: &Node, patterns: &'p [PatternView], out: &mut Vec<&'p PatternView>) {
    for child in &node.children {
        let Child::Node(child) = child else {
            continue;
        };
        match patterns.iter().find(|p| p.id == child.component) {
            Some(pattern) => out.push(pattern),
            None => patterns_called(child, patterns, out),
        }
    }
}

/// What a placeholder of the type `kind` holds, for pairing: the title family takes titles, the
/// text family (`body`, `subTitle`) takes text, a content placeholder (`obj`) takes anything
/// but a title, and any other type takes its own.
#[derive(PartialEq, Eq)]
enum Takes<'k> {
    Title,
    Text,
    Anything,
    Only(&'k str),
}

fn takes(kind: &str) -> Takes<'_> {
    match kind {
        "title" | "ctrTitle" => Takes::Title,
        "body" | "subTitle" => Takes::Text,
        "obj" => Takes::Anything,
        other => Takes::Only(other),
    }
}

/// Whether a placeholder of the layout of the type `layout` is one the design's placeholder of
/// the type `design` pairs with: they take the same content, or one is a content placeholder.
fn pairs_with(design: &str, layout: &str) -> bool {
    match (takes(design), takes(layout)) {
        (Takes::Anything, Takes::Title) | (Takes::Title, Takes::Anything) => false,
        (Takes::Anything, _) | (_, Takes::Anything) => true,
        (a, b) => a == b,
    }
}

/// How well a placeholder of the layout suits the design's: the same `type` and `idx`, then the
/// same `idx`, then the same `type`, then any that takes the same content (the order a slide's
/// placeholder finds its layout's).
fn rank(design: &DesignPlaceholder, layout: &PlaceholderInfo) -> u8 {
    match (design.idx == layout.idx, design.kind == layout.kind) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

/// The placeholders of `layout` the placeholders of a design pair with, each with its label
/// (`title`, `body`, `body#2`): the design's placeholders in the order its roles first fill them
/// each take the free placeholder of the layout that suits it best, the first among equals.
fn paired_on<'l>(
    layout: &'l LayoutInfo,
    pairs: &RolePlaceholders,
) -> Vec<(DesignPlaceholder, &'l PlaceholderInfo, String)> {
    let held = filled(layout);
    let mut free = vec![true; held.len()];
    let mut out = Vec::new();
    for want in pairs.placeholders() {
        let best = held
            .iter()
            .enumerate()
            .filter(|(i, p)| free[*i] && pairs_with(&want.kind, &p.kind))
            .min_by_key(|(_, p)| rank(want, p))
            .map(|(i, _)| i);
        let Some(i) = best else { continue };
        free[i] = false;
        let placeholder = held[i];
        let label = if family(&placeholder.kind) == "body" {
            let ordinal = held[..i]
                .iter()
                .filter(|p| family(&p.kind) == "body")
                .count();
            match ordinal {
                0 => "body".to_string(),
                n => format!("body#{}", n + 1),
            }
        } else {
            placeholder.kind.clone()
        };
        out.push((want.clone(), placeholder, label));
    }
    out
}

/// What a placeholder takes: the least of its scripts' capacities, so a deck that sets
/// Hangul is told what Hangul takes.
fn tightest(capacity: &[CapacityInfo]) -> Option<&CapacityInfo> {
    capacity.iter().min_by_key(|c| c.lines * c.chars_per_line)
}

/// A role's own capacity: the most items of a list (one for any other role) and the most
/// characters of a text or of a list's plain text items.
fn capacity(role: &RoleView) -> (u32, Option<u32>) {
    match role.kind {
        RoleKind::List => (
            role.max.unwrap_or(1),
            match role.items.as_slice() {
                [plain] if plain.name.is_empty() => plain.chars,
                _ => None,
            },
        ),
        _ => (1, role.chars),
    }
}

/// What `role` takes on `layout` of the deck (none for a layout the context does not hold):
/// the contract's capacity, held to what the placeholder it fills holds there. `pairs` says
/// which placeholder of the design each role fills.
pub(crate) fn slot_on(
    layout: Option<&LayoutInfo>,
    role: &RoleView,
    pairs: &RolePlaceholders,
) -> DeckSlot {
    let (items, chars) = capacity(role);
    let mut out = DeckSlot {
        name: role.name.clone(),
        holds: role.kind.as_str().to_string(),
        items,
        chars,
        placeholder: None,
    };
    let Some((placeholder, label)) = layout.zip(pairs.of(&role.name)).and_then(|(l, want)| {
        paired_on(l, pairs)
            .into_iter()
            .find(|(d, _, _)| d == want)
            .map(|(_, p, label)| (p, label))
    }) else {
        return out;
    };
    out.placeholder = Some(label);
    let Some(cap) = tightest(&placeholder.capacity) else {
        return out;
    };
    let (lines, per_line) = (cap.lines as u32, cap.chars_per_line as u32);
    if items > 1 {
        // A list: an item per line, an item as long as a line.
        out.items = items.min(lines);
        out.chars = chars.map(|c| c.min(per_line));
    } else {
        out.chars = chars.map(|c| c.min(lines * per_line));
    }
    out
}

/// The pattern `pattern` drawn as its design `design` as it stands on the deck of `context`.
/// The pairing of its roles with the placeholders of the design is read from the design's tree
/// ([`PatternSources::pairing`]); a design that does not draw pairs no role, so its slots keep
/// the contract's capacity (the library's designs all draw, `tests/pattern_fit.rs`).
pub(crate) fn fit(
    context: &DeckContext,
    sources: &PatternSources<'_>,
    pattern: &PatternView,
    design: &str,
) -> DeckFit {
    let pairs = sources.pairing(pattern, design);
    let layout_type = sources.layout_type(pattern, design).ok().flatten();
    let layout = place_of(
        context,
        &pattern.id,
        &needed_of(&pattern.fills),
        layout_type.as_deref(),
    );
    let on = layout
        .layout
        .as_deref()
        .and_then(|id| layouts(context).find(|l| l.id == id));
    DeckFit {
        slots: pattern
            .roles
            .iter()
            .map(|r| slot_on(on, r, &pairs))
            .collect(),
        layout,
    }
}

/// The pattern `id` of the library or of the deck of `files`, drawn as its design `design` (its
/// default without one), as it stands on the deck of `context`: the slide layout it is placed on
/// and what its slots take there. A design of the deck's own, such as a kit's, is named as a
/// call names it.
pub fn pattern_fit_in(
    context: &DeckContext,
    files: &Files,
    id: &str,
    design: Option<&str>,
) -> Result<DeckFit, QueryError> {
    let sources = PatternSources::of_deck(Registry::shared(), files);
    let pattern = sources.view(id)?;
    let design = sources.design_of(&pattern, design)?;
    Ok(fit(context, &sources, &pattern, &design))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholder(kind: &str, idx: Option<i64>, lines: usize) -> PlaceholderInfo {
        PlaceholderInfo {
            kind: kind.into(),
            idx,
            name: None,
            frame: None,
            default_size: None,
            autofit: None,
            capacity: vec![CapacityInfo {
                script: "latin".into(),
                lines,
                chars_per_line: 40,
            }],
        }
    }

    fn layout(placeholders: Vec<PlaceholderInfo>) -> LayoutInfo {
        LayoutInfo {
            id: "two".into(),
            name: None,
            kind: Some("twoObj".into()),
            placeholders,
        }
    }

    fn list(name: &str) -> RoleView {
        RoleView {
            name: name.to_string(),
            kind: RoleKind::List,
            required: true,
            children: false,
            max: Some(9),
            chars: None,
            items: Vec::new(),
            accepts: Vec::new(),
        }
    }

    /// Roles named by nothing the pairing knows pair by what the design says: the design's body
    /// of `idx` 2 meets the layout's body of `idx` 2, whatever the order of the layout's bodies.
    #[test]
    fn a_role_fills_the_layout_placeholder_its_design_pairs_it_with() {
        let on = layout(vec![
            placeholder("title", None, 2),
            placeholder("body", Some(2), 3),
            placeholder("body", Some(1), 6),
        ]);
        let pairs = RolePlaceholders::new(&[
            ("second", "body", Some(2)),
            ("first", "body", Some(1)),
            ("heading", "title", None),
        ]);
        let slot = |name| slot_on(Some(&on), &list(name), &pairs);
        // The label is the body's place among the layout's bodies; the room is its own.
        assert_eq!(slot("second").placeholder.as_deref(), Some("body"));
        assert_eq!(slot("second").items, 3);
        assert_eq!(slot("first").placeholder.as_deref(), Some("body#2"));
        assert_eq!(slot("first").items, 6);
        assert_eq!(slot("heading").placeholder.as_deref(), Some("title"));
        // A role the design draws outside a placeholder keeps the contract's capacity.
        let free = slot("elsewhere");
        assert_eq!((free.placeholder, free.items), (None, 9));
    }

    /// A design placeholder without a layout counterpart of its `idx` takes the first free one of
    /// its type, and two placeholders never take the same one.
    #[test]
    fn two_design_placeholders_never_share_a_layout_placeholder() {
        let on = layout(vec![
            placeholder("title", None, 2),
            placeholder("obj", None, 4),
            placeholder("obj", None, 5),
        ]);
        let pairs = RolePlaceholders::new(&[("a", "body", Some(7)), ("b", "body", Some(8))]);
        let a = slot_on(Some(&on), &list("a"), &pairs);
        let b = slot_on(Some(&on), &list("b"), &pairs);
        assert_eq!((a.items, b.items), (4, 5));
        assert_eq!(b.placeholder.as_deref(), Some("body#2"));
    }

    /// A subtitle fills a subtitle placeholder, else a body; a picture fills a picture
    /// placeholder; a title is never paired with a content placeholder.
    #[test]
    fn what_a_placeholder_takes_decides_the_pairing() {
        let subtitle = RolePlaceholders::new(&[("sub", "subTitle", None)]);
        let titles = layout(vec![
            placeholder("ctrTitle", None, 2),
            placeholder("subTitle", Some(1), 2),
        ]);
        assert_eq!(
            slot_on(Some(&titles), &list("sub"), &subtitle)
                .placeholder
                .as_deref(),
            Some("subTitle")
        );
        let bodies = layout(vec![
            placeholder("title", None, 2),
            placeholder("body", Some(1), 5),
        ]);
        assert_eq!(
            slot_on(Some(&bodies), &list("sub"), &subtitle)
                .placeholder
                .as_deref(),
            Some("body")
        );
        let picture = RolePlaceholders::new(&[("shot", "pic", Some(1))]);
        let pictures = layout(vec![
            placeholder("title", None, 2),
            placeholder("pic", Some(1), 0),
        ]);
        assert_eq!(
            slot_on(Some(&pictures), &list("shot"), &picture)
                .placeholder
                .as_deref(),
            Some("pic")
        );
        let content = RolePlaceholders::new(&[("shot", "obj", None)]);
        let only_title = layout(vec![placeholder("title", None, 2)]);
        assert_eq!(
            slot_on(Some(&only_title), &list("shot"), &content).placeholder,
            None
        );
    }
}
