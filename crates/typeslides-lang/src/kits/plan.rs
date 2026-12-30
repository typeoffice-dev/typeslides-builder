//! The plan of applying a kit, or no kit, to a deck, made on a scratch build of the deck with
//! the kit placed.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::{Child, Node, Prop, Severity};
use typeslides_doc::{DeckModel, Diagnostic, ENTRY, build, evaluate, hex_colors};
use typeslides_model::resolve::Scope;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DESIGN_PROP, DeckComponents};
use typeslides_registry::kits::{self, KITS, design_id, split_design};
use typeslides_registry::pins::Pins;

use super::{InstalledKit, kit_of, named, placed, presentation_children};

use crate::ast::config_json::pins_of;
use crate::describe::placeholder_type;
use crate::designs::{Drawn, swap_design_edits};
use crate::drawn_calls::brought;
use crate::layout_change::{LayoutChangePlan, PlaceholderChange, SlidePlaceholders};
use crate::previews::SampleDeck;
use typecore_lang::QueryError;
use typecore_lang::opened;

/// What a plan applies: a kit an app installed, or no kit.
#[derive(Debug, Clone, Copy)]
pub enum KitTarget<'k> {
    Kit(&'k InstalledKit),
    None,
}

/// The slides a plan moves: every slide of the deck, or those on one master.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "scope", rename_all = "kebab-case")]
pub enum KitScope {
    Deck,
    /// The slides on the master of this key, and the calls on them.
    Master {
        master: String,
    },
}

/// One slide a plan moves to another master's slide layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct KitSlide {
    /// The `Slide` element.
    pub slide: String,
    pub from: String,
    pub to: String,
    /// Whether the new slide layout has the slide's placeholder set; otherwise it is the one
    /// that pairs the most placeholders.
    pub exact: bool,
    /// The slide's placeholders and their pairs ([`SlidePlaceholders::plan`]).
    pub placeholders: Vec<PlaceholderChange>,
}

/// What becomes of one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "change", rename_all = "kebab-case")]
pub enum KitCallChange {
    /// It takes the design `to`.
    Swap,
    /// The kit has no design of its component (or none that passed its checks): it keeps its
    /// design, drawn in the new theme's colors.
    NoKitDesign,
    /// The kit's design needs contract version `version` of `update`, its component or one its
    /// drawing calls, above the one the deck builds: that component is updated first.
    NeedsContract { update: String, version: u32 },
}

/// One call of a library component and the design a plan gives it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct KitCall {
    pub element: String,
    pub component: String,
    pub from: String,
    /// The design it takes; none when it keeps its own.
    pub to: Option<String>,
    #[serde(flatten)]
    pub change: KitCallChange,
    /// The roles and items the new design does not draw that the current one draws: they
    /// stay in the source.
    pub hidden: Vec<String>,
    /// The design settings the swap takes out.
    pub removed: Vec<String>,
}

/// A color a slide in scope writes as a value, which a theme change does not carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LiteralColor {
    pub element: String,
    pub prop: String,
    /// `#RRGGBB`.
    pub color: String,
}

/// What applying a kit, or no kit, does to a deck.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct KitApplyPlan {
    /// The kit applied and its version; none for no kit.
    pub kit: Option<String>,
    pub version: Option<u32>,
    pub scope: KitScope,
    /// The key of the master the slides move to: the kit's, or for no kit the deck's own.
    pub master: String,
    pub slides: Vec<KitSlide>,
    pub calls: Vec<KitCall>,
    pub colors: Vec<LiteralColor>,
    /// The kit copies no slide and no call uses once the plan is applied, which the patch
    /// takes out.
    pub removes: Vec<String>,
}

/// A slide of a built deck: its element, its layout's key and the master that holds it.
pub(super) struct SlideAt {
    pub(super) element: String,
    layout: String,
    pub(super) master: usize,
}

pub(super) fn slides_of(built: &Built) -> Vec<SlideAt> {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    deck.slides
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let element = built.sites.units.get(i)?.element.as_ref()?.path.to_string();
            let master = deck
                .masters
                .iter()
                .position(|m| m.layouts.iter().any(|l| l.key == s.layout))?;
            Some(SlideAt {
                element,
                layout: s.layout.clone(),
                master,
            })
        })
        .collect()
}

/// The masters of the deck of `tree`, built as `built`, that are a kit's: the key of each and the
/// name of its kit. No slide is read.
#[must_use]
pub fn kit_masters(tree: &Node, built: &Built) -> Vec<(String, String)> {
    let deck_model = DeckModel::of(built);
    let nodes = presentation_children(tree).filter(|n| n.component == "Master");
    let masters = deck_model.deck.masters.iter().zip(nodes);
    masters
        .filter_map(|(master, node)| Some((master.key.clone(), kit_of(node)?.to_owned())))
        .collect()
}

/// The kits whose master the deck of `tree`, built as `built`, holds, each with how many of its
/// slides stand on that master, the one with the most first.
pub fn kits_in_use(tree: &Node, built: &Built) -> Vec<(String, usize)> {
    let slides = slides_of(built);
    let mut kits: Vec<(String, usize)> = presentation_children(tree)
        .filter(|n| n.component == "Master")
        .enumerate()
        .filter_map(|(master, node)| {
            let on = slides.iter().filter(|slide| slide.master == master);
            Some((kit_of(node)?.to_owned(), on.count()))
        })
        .collect();
    kits.sort_by_key(|(_, slides)| Reverse(*slides));
    kits
}

/// The placeholder set of layout `layout` of master `master`: each placeholder's type and
/// index, sorted.
fn placeholder_set(built: &Built, master: usize, layout: usize) -> Vec<(String, Option<i64>)> {
    let deck_model = DeckModel::of(built);
    let Ok(scope) = Scope::layout(&deck_model.deck, master, layout) else {
        return Vec::new();
    };
    let mut out: Vec<(String, Option<i64>)> = scope
        .layout_placeholders()
        .into_iter()
        .map(|ph| (placeholder_type(ph), ph.idx))
        .collect();
    out.sort();
    out
}

/// The slide layout of master `to` a slide on `from` moves to: one with the same placeholder
/// set, the one of the same layout type first; else the one whose plan pairs the most of the
/// slide's placeholders, the same layout type first among equals.
fn layout_for(
    built: &Built,
    files: &Files,
    tree: &Node,
    slide: &SlideAt,
    to: usize,
) -> Result<(String, bool, LayoutChangePlan), QueryError> {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let from = deck.masters[slide.master]
        .layouts
        .iter()
        .position(|l| l.key == slide.layout)
        .ok_or_else(|| {
            QueryError::edit(format!("{}: no layout {}", slide.element, slide.layout))
        })?;
    let set = placeholder_set(built, slide.master, from);
    let kind = &deck.masters[slide.master].layouts[from].layout.type_;
    let layouts = &deck.masters[to].layouts;
    let same_kind = |i: usize| layouts[i].layout.type_ == *kind;
    let placeholders = SlidePlaceholders::of(built, files, tree, &slide.element)?;
    let exact: Vec<usize> = (0..layouts.len())
        .filter(|i| placeholder_set(built, to, *i) == set)
        .collect();
    if let Some(i) = exact
        .iter()
        .copied()
        .find(|i| same_kind(*i))
        .or(exact.first().copied())
    {
        let key = layouts[i].key.clone();
        let plan = placeholders.plan(&key)?;
        return Ok((key, true, plan));
    }
    let mut best: Option<(usize, bool, String, LayoutChangePlan)> = None;
    for (i, layout) in layouts.iter().enumerate() {
        let plan = placeholders.plan(&layout.key)?;
        let paired = plan
            .placeholders
            .iter()
            .filter(|p| p.paired.is_some())
            .count();
        let better = match &best {
            None => true,
            Some((n, kind, ..)) => paired > *n || (paired == *n && same_kind(i) && !*kind),
        };
        if better {
            best = Some((paired, same_kind(i), layout.key.clone(), plan));
        }
    }
    let (_, _, key, plan) = best.ok_or_else(|| {
        QueryError::edit(format!(
            "master {} has no slide layout",
            deck.masters[to].key
        ))
    })?;
    Ok((key, false, plan))
}

/// Every call of a library contract the deck writes under `node`, once per JSX element: the
/// calls a design draws are its design module's, which no edit writes.
pub(super) fn calls_in<'n>(
    registry: &Registry,
    files: &Files,
    node: &'n Node,
    seen: &mut BTreeSet<(String, u32, u32)>,
    out: &mut Vec<&'n Node>,
) {
    let call =
        registry.alias(&node.component).is_some() || registry.contract(&node.component).is_some();
    if call
        && let Some(at) = &node.source
        && files.contains_key(&at.file)
        && !at.file.starts_with(&format!("{KITS}/"))
        && seen.insert((at.file.clone(), at.line, at.column))
    {
        out.push(node);
    }
    for c in &node.children {
        if let Child::Node(n) = c {
            calls_in(registry, files, n, seen, out);
        }
    }
}

/// Hands `found` every literal color the slide `node` and what it holds write in the deck's own
/// modules, with the node that writes it.
pub(super) fn colors_in(files: &Files, node: &Node, found: &mut impl FnMut(&Node, LiteralColor)) {
    if node.component == "Theme" || node.component == "ThemeOverride" {
        return;
    }
    let written = node
        .source
        .as_ref()
        .is_some_and(|s| files.contains_key(&s.file) && !s.file.starts_with(&format!("{KITS}/")));
    if written {
        for (prop, value) in &node.props {
            let mut colors = Vec::new();
            hex_colors(value, &mut colors);
            for hex in colors {
                let color = LiteralColor {
                    element: node.path.to_string(),
                    prop: prop.clone(),
                    color: format!("#{hex}"),
                };
                found(node, color);
            }
        }
    }
    for c in &node.children {
        if let Child::Node(n) = c {
            colors_in(files, n, found);
        }
    }
}

/// The library design a call of `component` drawn by `design` stands for: the first that a
/// kit design of the deck replaces, else the contract's default; any other design itself.
fn library_design(
    registry: &Registry,
    deck: &DeckComponents,
    component: &str,
    design: &str,
) -> String {
    let kit = deck
        .get(component)
        .and_then(|c| c.designs.get(design))
        .filter(|d| d.kit.is_some());
    match kit {
        Some(d) => d.record.replaces.first().cloned().unwrap_or_else(|| {
            registry
                .contract(component)
                .map(|c| c.default_design.to_string())
                .unwrap_or_default()
        }),
        None => design.to_string(),
    }
}

/// The plan of applying `target` to the deck whose files are `files`, evaluated to `tree` and
/// built as `built`, over `scope`: each slide's new slide layout and its placeholders' pairs,
/// each call's new design with what it hides and the settings it loses, the calls that keep
/// their design, the literal colors a theme change does not carry, and the kit copies the
/// patch takes out. A deck the kit cannot be placed in (its master's or its layouts' keys are
/// the deck's) is refused with the build's error.
pub fn kit_apply_plan(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    built: &Built,
    target: KitTarget<'_>,
    scope: &KitScope,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<KitApplyPlan, QueryError> {
    let pins: Pins = pins_of(files);
    let scratch = placed(files, tree, target)?;
    let (scratch_tree, scratch_built) = match target {
        KitTarget::Kit(_) => {
            let evaluated =
                evaluate(&scratch, ENTRY).map_err(|e| QueryError::edit(e.to_string()))?;
            let refused = |found: Vec<Diagnostic>| {
                QueryError::edit(format!(
                    "the deck with the kit placed does not build: {}",
                    found
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                ))
            };
            let placed = build(&scratch, ENTRY, fonts).map_err(|e| {
                refused(
                    e.diagnostics()
                        .into_iter()
                        .filter(|d| d.severity == Severity::Error)
                        .collect(),
                )
            })?;
            // An error the deck did not have, such as a key of the kit's master or layouts
            // the deck's own take, refuses the kit.
            let new: Vec<Diagnostic> = opened(&built.diagnostics, &placed.diagnostics)
                .into_iter()
                .filter(|d| d.severity == Severity::Error)
                .collect();
            if !new.is_empty() {
                return Err(refused(new));
            }
            (evaluated.root, placed)
        }
        KitTarget::None => (tree.clone(), built.clone()),
    };
    let masters: Vec<&Node> = presentation_children(&scratch_tree)
        .filter(|n| n.component == "Master")
        .collect();
    let scratch_built_model = DeckModel::of(&scratch_built);
    let deck = &scratch_built_model.deck;
    if masters.len() != deck.masters.len() {
        return Err(QueryError::edit(
            "the deck's masters do not stand among its presentation's children".into(),
        ));
    }
    let name = match target {
        KitTarget::Kit(kit) => Some(named(kit)?),
        KitTarget::None => None,
    };
    let to = match name {
        Some((name, _)) => masters.iter().position(|m| kit_of(m) == Some(name)),
        None => masters.iter().position(|m| kit_of(m).is_none()),
    }
    .ok_or_else(|| QueryError::edit("the deck has no master of its own to return to".into()))?;
    let scope_master = match scope {
        KitScope::Deck => None,
        KitScope::Master { master } => Some(
            deck.masters
                .iter()
                .position(|m| m.key == *master)
                .ok_or_else(|| QueryError::edit(format!("the deck has no master {master:?}")))?,
        ),
    };
    let in_scope = |master: usize| scope_master.is_none_or(|m| m == master);
    let mut slides = Vec::new();
    let mut slide_nodes = Vec::new();
    for slide in slides_of(&scratch_built) {
        if !in_scope(slide.master) {
            continue;
        }
        if let Some(node) = typecore_lang::ast::node_at(tree, &slide.element) {
            slide_nodes.push(node);
        }
        if slide.master == to {
            continue;
        }
        let moves = match name {
            Some(_) => true,
            None => kit_of(masters[slide.master]).is_some(),
        };
        if !moves {
            continue;
        }
        let (layout, exact, plan) =
            layout_for(&scratch_built, &scratch, &scratch_tree, &slide, to)?;
        slides.push(KitSlide {
            slide: slide.element.clone(),
            from: slide.layout.clone(),
            to: layout,
            exact,
            placeholders: plan.placeholders,
        });
    }
    let scratch_deck = DeckComponents::of_files(registry, &scratch);
    let mut nodes = Vec::new();
    let mut seen = BTreeSet::new();
    for slide in &slide_nodes {
        calls_in(registry, files, slide, &mut seen, &mut nodes);
    }
    let mut calls = Vec::new();
    for node in nodes {
        let (component, from) = match registry.alias(&node.component) {
            Some(alias) => (alias.component.to_string(), alias.design.to_string()),
            None => {
                let Some(contract) = registry.contract_pinned(&node.component, &pins) else {
                    continue;
                };
                let design = match node.props.get(DESIGN_PROP) {
                    Some(Prop::String(s)) => s.clone(),
                    _ => contract.default_design.to_string(),
                };
                (contract.id.to_string(), design)
            }
        };
        let current_kit = split_design(&from).map(|(k, _)| k.to_string());
        let own_design = current_kit.is_none()
            && scratch_deck
                .get(&component)
                .is_some_and(|c| c.designs.contains_key(&from));
        if own_design {
            continue;
        }
        let library = library_design(registry, &scratch_deck, &component, &from);
        let next = match (target, name) {
            (KitTarget::Kit(kit), Some((kit_name, _))) => {
                if current_kit.as_deref() == Some(kit_name) {
                    continue;
                }
                match kit.design_for(&component, &library) {
                    Some(d) => Some(design_id(kit_name, d)),
                    None if current_kit.is_some() => Some(library.clone()),
                    None => None,
                }
            }
            _ => current_kit.is_some().then(|| library.clone()),
        };
        let element = node.path.to_string();
        let Some(next) = next else {
            // No kit takes nothing a kit lacks: a call of a library design stays as it is.
            if name.is_none() {
                continue;
            }
            calls.push(KitCall {
                element,
                component,
                from,
                to: None,
                change: KitCallChange::NoKitDesign,
                hidden: Vec::new(),
                removed: Vec::new(),
            });
            continue;
        };
        let own = scratch_deck.needs_contract(&component, &next, pins.contract(&component));
        let needs = match own {
            Some(version) => Some((component.clone(), version)),
            None => {
                let kits = scratch_deck.get(&component);
                let by = match kits.and_then(|c| c.designs.get_key_value(&next)) {
                    Some((id, _)) => Some(Drawn::Deck {
                        tag: &component,
                        id,
                    }),
                    None => registry.design(&component, &next).map(Drawn::Library),
                };
                let deck = SampleDeck {
                    files: &scratch,
                    tree,
                    fonts,
                };
                let brings = |by: Drawn<'_>| {
                    brought(registry, Some(&scratch_deck), &pins, &deck, &component, &by)
                };
                let needs = by
                    .map(brings)
                    .transpose()?
                    .and_then(|brought| brought.needs);
                needs.map(|needs| (needs.component.to_string(), needs.version))
            }
        };
        if let Some((update, version)) = needs {
            calls.push(KitCall {
                element,
                component,
                from,
                to: None,
                change: KitCallChange::NeedsContract { update, version },
                hidden: Vec::new(),
                removed: Vec::new(),
            });
            continue;
        }
        let swap = swap_design_edits(
            registry,
            Some(&scratch_deck),
            &scratch,
            tree,
            &element,
            &next,
        )?;
        let before: BTreeSet<String> =
            match current_hidden(registry, &scratch, &scratch_deck, tree, &element, &from) {
                Some(h) => h.into_iter().collect(),
                None => BTreeSet::new(),
            };
        calls.push(KitCall {
            element,
            component,
            from,
            to: Some(swap.to),
            change: KitCallChange::Swap,
            hidden: swap
                .hidden
                .into_iter()
                .filter(|h| !before.contains(h))
                .collect(),
            removed: swap.removed,
        });
    }
    let mut colors = Vec::new();
    for slide in &slide_nodes {
        colors_in(files, slide, &mut |_, color| colors.push(color));
    }
    let removes = removed_kits(
        registry,
        files,
        &scratch_tree,
        &scratch_built,
        name.map(|(n, _)| n),
        to,
        &slides,
        &calls,
        &scratch_deck,
    );
    Ok(KitApplyPlan {
        kit: name.map(|(n, _)| n.to_string()),
        version: name.map(|(_, v)| v),
        scope: scope.clone(),
        master: deck.masters[to].key.clone(),
        slides,
        calls,
        colors,
        removes,
    })
}

/// What the call at `element` hides now, through the design `design` it names.
fn current_hidden(
    registry: &Registry,
    files: &Files,
    deck: &DeckComponents,
    tree: &Node,
    element: &str,
    design: &str,
) -> Option<Vec<String>> {
    swap_design_edits(registry, Some(deck), files, tree, element, design)
        .ok()
        .map(|s| s.hidden)
}

/// The kit copies of `files` other than `kept` that neither a slide nor a call uses once the
/// plan moves `slides` to master `to` and swaps `calls`.
#[allow(clippy::too_many_arguments)]
fn removed_kits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    built: &Built,
    kept: Option<&str>,
    to: usize,
    slides: &[KitSlide],
    calls: &[KitCall],
    deck: &DeckComponents,
) -> Vec<String> {
    let moved: BTreeSet<&str> = slides.iter().map(|s| s.slide.as_str()).collect();
    let masters: Vec<&Node> = presentation_children(tree)
        .filter(|n| n.component == "Master")
        .collect();
    let mut used: BTreeSet<String> = BTreeSet::new();
    for slide in slides_of(built) {
        let master = if moved.contains(slide.element.as_str()) {
            to
        } else {
            slide.master
        };
        if let Some(kit) = masters.get(master).and_then(|m| kit_of(m)) {
            used.insert(kit.to_string());
        }
    }
    let swapped: BTreeMap<&str, &KitCall> = calls
        .iter()
        .filter(|c| c.change == KitCallChange::Swap)
        .map(|c| (c.element.as_str(), c))
        .collect();
    let mut nodes = Vec::new();
    calls_in(registry, files, tree, &mut BTreeSet::new(), &mut nodes);
    for node in nodes {
        let path = node.path.to_string();
        let design = match swapped.get(path.as_str()) {
            Some(c) => c.to.clone(),
            None => match node.props.get(DESIGN_PROP) {
                Some(Prop::String(s)) => Some(s.clone()),
                _ => None,
            },
        };
        if let Some((kit, _)) = design.as_deref().and_then(split_design)
            && deck.get(&node.component).is_some_and(|c| {
                c.designs
                    .contains_key(design.as_deref().unwrap_or_default())
            })
        {
            used.insert(kit.to_string());
        }
    }
    kits::copies(files)
        .into_iter()
        .filter(|k| Some(k.as_str()) != kept && !used.contains(k))
        .collect()
}
