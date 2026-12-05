//! Swapping a design and reading what a design hides (`docs/design/component-model.md`,
//! 「바꾸기」): `swap_design_edits` writes the edits that make a call of a library contract
//! draw through another of its designs, and `hidden_content` says which roles and items the
//! call's design does not draw and which designs would.
//!
//! A swap within one component loses no content: the roles the new design does not draw
//! and the items past its limits stay in the source, the settings stay, and the design
//! settings the new design does not take are taken out. An alias tag becomes the
//! component's own tag with its `design`, imported from `@typeslides/library`, and the
//! variant-file keys naming the call are written under the new tag (`rekey_edits`).
//!
//! `swap_component_edits` makes a call another component's, only where its contract declares
//! a role mapping to that component: the mapped roles move to the target's role names, the
//! roles the mapping carries nowhere and the settings the target does not take are taken
//! out and named, and the target's design is written always.

use crate::ast::SLIDES_LANG;
use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_registry::Node;
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, ContractRef, DESIGN_PROP, DeckComponents, DesignMeta, PLACEMENT_PROPS,
};
use typeslides_registry::pins::{self, Pins};

use crate::ast::config_json::pins_of;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, LibraryPin, Target, node_at};
use typecore_lang::{Rekeyed, rekey_edits};

/// The edits of one swap to another component and what it leaves.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ComponentSwap {
    /// The component the call names and the design it draws through now.
    pub component: String,
    pub from: String,
    /// The component it becomes and the design written for it.
    pub target: String,
    pub design: String,
    pub edits: Vec<AstEdit>,
    /// The variant-file edits that write the keys naming the call under its new path, which
    /// go into the same patch as `edits`.
    pub rekeys: Vec<SourceEdit>,
    pub rekeyed: Vec<Rekeyed>,
    /// The message of the component's strings that says how the meaning changes
    /// (`mapping-<target>`), where its mapping warns.
    pub warning: Option<String>,
    /// The roles and list items the target's design does not draw, which stay in the source.
    pub hidden: Vec<String>,
    /// The role values the mapping carries to no role of the target, taken out.
    pub dropped: Vec<String>,
    /// The settings and design settings the target does not take, taken out.
    pub removed: Vec<String>,
    /// The settings the target requires and the call held none to carry to, written with the
    /// value the mapping declares.
    pub written: Vec<String>,
}

/// The edits of one design swap and what it leaves.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DesignSwap {
    /// The component the call names.
    pub component: String,
    /// The design the call draws through now, and the one it is swapped to.
    pub from: String,
    pub to: String,
    pub edits: Vec<AstEdit>,
    /// For an alias tag, the variant-file edits that write the keys naming the call under its
    /// component's tag, which go into the same patch as `edits`.
    pub rekeys: Vec<SourceEdit>,
    pub rekeyed: Vec<Rekeyed>,
    /// The roles and list items the new design does not draw, which stay in the source.
    pub hidden: Vec<String>,
    /// The design settings the swap takes out, which the new design does not take.
    pub removed: Vec<String>,
}

/// What a call's design does not draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct HiddenContent {
    pub component: String,
    pub design: String,
    /// The roles and list items the call states that its design does not draw.
    pub hidden: Vec<String>,
    /// The designs of the component that draw all of them.
    pub drawn_by: Vec<String>,
}

/// The call at `element` of the evaluated `tree`, its contract and design.
fn call<'t>(
    registry: &Registry,
    tree: &'t Node,
    element: &str,
    pins: &Pins,
) -> Result<(&'t Node, &'static ComponentContract, &'static DesignMeta), QueryError> {
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    let (contract, design) = registry.call_design_with(node, pins).ok_or_else(|| {
        QueryError::edit(format!(
            "{element}: <{}> is no call of a component with designs, or names a design it does not have",
            node.component
        ))
    })?;
    Ok((node, contract, design))
}

/// The design settings of the design that draws `design`, the bases of a values design at the
/// versions `pins` pin them to.
fn design_settings(registry: &Registry, design: &DesignMeta, pins: &Pins) -> Vec<&'static str> {
    registry
        .design_version(design.component, design.id, design.version)
        .and_then(|d| registry.design_drawing_of(d, pins))
        .map(|d| d.settings.iter().map(|s| s.name).collect())
        .unwrap_or_default()
}

/// The design settings the call `node` states that `next` does not take though `current`,
/// the design it draws through now, does: the ones a swap takes out.
pub(crate) fn removed_settings(
    registry: &Registry,
    _contract: &ComponentContract,
    current: &DesignMeta,
    next: &DesignMeta,
    node: &Node,
) -> Vec<String> {
    removed_settings_with(registry, current, next, node, &Pins::default())
}

/// [`removed_settings`] for a deck that pins the library versions `pins`.
fn removed_settings_with(
    registry: &Registry,
    current: &DesignMeta,
    next: &DesignMeta,
    node: &Node,
    pins: &Pins,
) -> Vec<String> {
    let kept = design_settings(registry, next, pins);
    design_settings(registry, current, pins)
        .into_iter()
        .filter(|s| !kept.contains(s) && node.props.contains_key(*s))
        .map(str::to_string)
        .collect()
}

/// A design a call draws through: the library's, or one of the deck's.
#[derive(Clone, Copy)]
enum Drawn<'a> {
    Library(&'static DesignMeta),
    Deck { tag: &'a str, id: &'a str },
}

/// What a design swap or a hidden-content query knows of one call: the component it names,
/// the contract version that decides which designs it may take, and the design it draws
/// through now.
struct Callee<'t> {
    node: &'t Node,
    component: String,
    /// The library contract of the component, where it has one.
    contract: Option<&'static ComponentContract>,
    /// The version of the contract the call is judged by: the library contract at the deck's
    /// pin, else the deck's own.
    version: u32,
    current: Drawn<'t>,
}

/// The call at `element` of the evaluated `tree`: a call the deck answers (a deck component,
/// or a library contract drawn through a deck design) or a library call.
fn callee<'t>(
    registry: &Registry,
    deck: Option<&'t DeckComponents>,
    tree: &'t Node,
    element: &str,
    pins: &Pins,
) -> Result<Callee<'t>, QueryError> {
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    if let Some((deck, (tag, design))) = deck.and_then(|d| Some((d, d.call_of(registry, node)?))) {
        let library = registry.contract_pinned(tag, pins);
        let version = library
            .map(|c| c.version)
            .or_else(|| deck.contract_of(registry, tag).map(|c| c.version()))
            .unwrap_or(pins::UNPINNED);
        let design = deck
            .get(tag)
            .and_then(|f| f.designs.get_key_value(&design))
            .map(|(id, _)| id.as_str());
        if let Some(id) = design {
            return Ok(Callee {
                node,
                component: tag.to_string(),
                contract: library,
                version,
                current: Drawn::Deck { tag, id },
            });
        }
    }
    let (_, contract, current) = call(registry, tree, element, pins)?;
    Ok(Callee {
        node,
        component: contract.id.to_string(),
        contract: Some(contract),
        version: contract.version,
        current: Drawn::Library(current),
    })
}

impl Drawn<'_> {
    fn id(&self) -> String {
        match self {
            Drawn::Library(d) => d.id.to_string(),
            Drawn::Deck { id, .. } => (*id).to_string(),
        }
    }

    /// The design settings of the design that draws it, the bases of a values design at the
    /// versions `pins` pin them to.
    fn settings(
        &self,
        registry: &Registry,
        deck: Option<&DeckComponents>,
        pins: &Pins,
    ) -> Vec<String> {
        match self {
            Drawn::Library(d) => design_settings(registry, d, pins)
                .into_iter()
                .map(str::to_string)
                .collect(),
            Drawn::Deck { tag, id } => deck
                .and_then(|d| d.design_settings(registry, tag, id))
                .unwrap_or_default(),
        }
    }

    /// The roles and list items `node` states that it does not draw.
    fn hidden(
        &self,
        registry: &Registry,
        deck: Option<&DeckComponents>,
        callee: &Callee<'_>,
        pins: &Pins,
    ) -> Vec<String> {
        match (self, callee.contract) {
            (Drawn::Library(d), Some(contract)) => {
                registry.hidden_of_with(callee.node, contract, d, pins)
            }
            (Drawn::Deck { tag, id }, _) => deck
                .and_then(|d| d.hidden_of(registry, callee.node, tag, id))
                .unwrap_or_default(),
            (Drawn::Library(_), None) => Vec::new(),
        }
    }
}

/// The design settings the call `node` states that `next` does not take though `current` does.
fn removed_between(
    registry: &Registry,
    deck: Option<&DeckComponents>,
    current: &Drawn<'_>,
    next: &Drawn<'_>,
    node: &Node,
    pins: &Pins,
) -> Vec<String> {
    let kept = next.settings(registry, deck, pins);
    current
        .settings(registry, deck, pins)
        .into_iter()
        .filter(|s| !kept.contains(s) && node.props.contains_key(s))
        .collect()
}

/// The edits that make the call at `element` draw through `design`, with the content the
/// new design does not draw and the design settings the swap takes out. A call the deck's
/// components answer (`deck`), and a deck design as the target, swap as a library call does,
/// except that a deck design has no version to pin. The versions the deck pins (`files`)
/// decide which versions of the contract and the designs are in play: a design the deck does
/// not pin yet is put in at its newest version, which the same edits pin, as long as the
/// contract the deck pins takes it; one that needs a newer contract is refused as
/// `design-needs-contract`, the component to be updated first. A design the deck pins is put
/// in at the version it pins.
pub fn swap_design_edits(
    registry: &Registry,
    deck: Option<&DeckComponents>,
    files: &Files,
    tree: &Node,
    element: &str,
    design: &str,
) -> Result<DesignSwap, QueryError> {
    let pins = &pins_of(files);
    let callee = callee(registry, deck, tree, element, pins)?;
    let node = callee.node;
    let own = deck.and_then(|d| d.get(&callee.component));
    let (next, pin) = match own.and_then(|f| f.designs.get_key_value(design)) {
        Some((id, _)) => {
            // A kit design states the least contract version it draws, as a library design does.
            if let Some(needs) =
                deck.and_then(|d| d.needs_contract(&callee.component, id, callee.version))
            {
                return Err(QueryError::edit(format!(
                    "design-needs-contract: design {id} of {} needs contract version {needs}, and the deck pins version {}: update {} first",
                    callee.component, callee.version, callee.component
                )));
            }
            (
                Drawn::Deck {
                    tag: &callee.component,
                    id,
                },
                None,
            )
        }
        None => {
            let contract = callee.contract.ok_or_else(|| {
                let ids = deck
                    .map(|d| d.design_ids(registry, &callee.component))
                    .unwrap_or_default();
                QueryError::edit(format!(
                    "{} has no design {design:?}: its designs are {}",
                    callee.component,
                    ids.join(", ")
                ))
            })?;
            let newest = registry.design(contract.id, design).ok_or_else(|| {
                let mut ids: Vec<String> = registry
                    .designs(contract.id)
                    .iter()
                    .map(|d| d.id.to_string())
                    .collect();
                ids.extend(own.into_iter().flat_map(|f| f.designs.keys().cloned()));
                QueryError::edit(format!(
                    "{} has no design {design:?}: its designs are {}",
                    contract.id,
                    ids.join(", ")
                ))
            })?;
            match pins.pinned_design(contract.id, newest.id) {
                Some(version) => (
                    Drawn::Library(
                        registry
                            .design_pinned(contract.id, newest.id, pins)
                            .filter(|d| d.version == version)
                            .unwrap_or(newest),
                    ),
                    None,
                ),
                None if newest.version > pins::UNPINNED => {
                    if newest.requires_contract > callee.version {
                        return Err(QueryError::edit(format!(
                            "design-needs-contract: design {} of {} needs contract version {}, and the deck pins version {}: update {} first",
                            newest.id,
                            contract.id,
                            newest.requires_contract,
                            callee.version,
                            contract.id
                        )));
                    }
                    (Drawn::Library(newest), Some(newest.version))
                }
                None => (Drawn::Library(newest), None),
            }
        }
    };
    let target = Target::Path {
        element: element.to_string(),
    };
    let mut edits = Vec::new();
    let (mut rekeys, mut rekeyed) = (Vec::new(), Vec::new());
    if registry.alias(&node.component).is_some() {
        edits.push(AstEdit::RenameTag {
            target: target.clone(),
            to: callee.component.clone(),
        });
        (rekeys, rekeyed) =
            rekey_edits(&SLIDES_LANG, files, tree, element, &callee.component, &[])?;
    }
    let to = next.id();
    edits.push(AstEdit::SetProp {
        target: target.clone(),
        prop: DESIGN_PROP.to_string(),
        value: format!("{to:?}"),
    });
    let removed = removed_between(registry, deck, &callee.current, &next, node, pins);
    for prop in &removed {
        edits.push(AstEdit::RemoveProp {
            target: target.clone(),
            prop: prop.clone(),
        });
    }
    if let Some(version) = pin {
        edits.push(AstEdit::SetLibraryPins {
            pins: vec![LibraryPin {
                key: pins::design_key(&callee.component, &to),
                version,
            }],
        });
    }
    let hidden = next.hidden(registry, deck, &callee, pins);
    Ok(DesignSwap {
        component: callee.component,
        from: callee.current.id(),
        to,
        edits,
        rekeys,
        rekeyed,
        hidden,
        removed,
    })
}

/// The roles and items the call at `element` states that its design does not draw, and
/// the designs of its component that draw them all.
pub fn hidden_content(
    registry: &Registry,
    deck: Option<&DeckComponents>,
    tree: &Node,
    element: &str,
) -> Result<HiddenContent, QueryError> {
    hidden_content_with(registry, deck, tree, element, &Pins::default())
}

/// [`hidden_content`] for a deck that pins the library versions `pins`: the call's design
/// and the designs offered are those the deck's contract version takes. A call the deck's
/// components answer is read through the deck's designs, which are offered beside the
/// library's.
pub fn hidden_content_with(
    registry: &Registry,
    deck: Option<&DeckComponents>,
    tree: &Node,
    element: &str,
    pins: &Pins,
) -> Result<HiddenContent, QueryError> {
    let callee = callee(registry, deck, tree, element, pins)?;
    let hidden = callee.current.hidden(registry, deck, &callee, pins);
    let mut drawn_by = Vec::new();
    if !hidden.is_empty() {
        if let Some(contract) = callee.contract {
            drawn_by.extend(
                registry
                    .designs(contract.id)
                    .into_iter()
                    .filter(|d| d.requires_contract <= callee.version)
                    .filter(|d| {
                        registry
                            .hidden_of_with(callee.node, contract, d, pins)
                            .is_empty()
                    })
                    .map(|d| d.id.to_string()),
            );
        }
        if let Some(folder) = deck.and_then(|d| d.get(&callee.component)) {
            for (id, own) in &folder.designs {
                let offered = Drawn::Deck {
                    tag: &callee.component,
                    id,
                };
                if own.record.requires_contract <= callee.version
                    && offered.hidden(registry, deck, &callee, pins).is_empty()
                    && !drawn_by.contains(id)
                {
                    drawn_by.push(id.clone());
                }
            }
        }
    }
    Ok(HiddenContent {
        component: callee.component,
        design: callee.current.id(),
        hidden,
        drawn_by,
    })
}

/// The edits that make the call at `element` a call of `target` drawn through `design` (the
/// target's default design when none), carrying the role values by the role mapping the
/// call's contract declares to `target`. A contract that declares none is `mapping-missing`.
/// The call's contract and the target's are the library's or the deck's own (`files`).
pub fn swap_component_edits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    element: &str,
    target: &str,
    design: Option<&str>,
) -> Result<ComponentSwap, QueryError> {
    let deck = DeckComponents::of_files(registry, files);
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    let (contract, current) = match deck.call_of(registry, node) {
        Some((tag, design)) => (deck.contract_of(registry, tag), design),
        None => {
            let (contract, design) = registry
                .call_design_with(node, &pins_of(files))
                .map_or((None, String::new()), |(c, d)| {
                    (Some(ContractRef::Library(c)), d.id.to_string())
                });
            (contract, design)
        }
    };
    let contract = contract.ok_or_else(|| {
        QueryError::edit(format!(
            "{element}: <{}> is no call of a component with designs, or names a design it does not have",
            node.component
        ))
    })?;
    let goal = deck.contract_of(registry, target).ok_or_else(|| {
        QueryError::unknown_component(registry.metas().iter().map(|m| m.name.as_ref()), target)
    })?;
    if goal.id() == contract.id() {
        return Err(QueryError::edit(format!(
            "{element} is a call of {target} already: swap its design instead"
        )));
    }
    let mapping = contract
        .mapping(goal.id())
        .ok_or_else(|| QueryError::MappingMissing {
            component: contract.id().to_string(),
            target: goal.id().to_string(),
            targets: contract
                .mapping_targets()
                .into_iter()
                .map(str::to_string)
                .collect(),
        })?;
    let design = design.unwrap_or_else(|| goal.default_design());
    let ids = deck.design_ids(registry, goal.id());
    if !ids.iter().any(|d| d == design) {
        return Err(QueryError::edit(format!(
            "{} has no design {design:?}: its designs are {}",
            goal.id(),
            ids.join(", ")
        )));
    }
    let takes: Vec<String> = match deck.drawing(registry, goal.id(), design) {
        Some(Ok(drawing)) => drawing
            .takes()
            .into_iter()
            .chain(PLACEMENT_PROPS.iter().copied())
            .map(str::to_string)
            .collect(),
        Some(Err(e)) => {
            return Err(QueryError::edit(format!(
                "{} cannot draw design {design}: {e}",
                goal.id()
            )));
        }
        None => registry
            .call_props(goal.id(), design)
            .ok_or_else(|| QueryError::edit(format!("{} cannot draw design {design}", goal.id())))?
            .into_iter()
            .map(str::to_string)
            .collect(),
    };
    let carried = |role: &str| {
        mapping
            .pairs
            .iter()
            .find(|(from, _)| *from == role)
            .map(|(_, to)| *to)
    };
    let at = Target::Path {
        element: element.to_string(),
    };
    let mut edits = vec![AstEdit::RenameTag {
        target: at.clone(),
        to: goal.id().to_string(),
    }];
    let mut moved = node.clone();
    moved.component = goal.id().to_string();
    let (mut dropped, mut removed) = (Vec::new(), Vec::new());
    for name in node.props.keys() {
        if name == DESIGN_PROP {
            continue;
        }
        match contract.role(name) {
            Some((role, children)) => match carried(role) {
                Some(to) if goal.role(to).is_some_and(|(_, c)| c == children) => {
                    if to != role {
                        edits.push(AstEdit::RenameProp {
                            target: at.clone(),
                            from: name.clone(),
                            to: to.to_string(),
                        });
                        if let Some(value) = moved.props.remove(name) {
                            moved.props.insert(to.to_string(), value);
                        }
                    }
                }
                Some(to) => {
                    return Err(QueryError::edit(format!(
                        "{}'s mapping to {} carries {name} to {to}, which the target takes another way",
                        contract.id(),
                        goal.id()
                    )));
                }
                None => {
                    dropped.push(name.clone());
                    moved.props.remove(name);
                }
            },
            None if takes.contains(name) => {}
            None => {
                removed.push(name.clone());
                moved.props.remove(name);
            }
        }
    }
    for prop in dropped.iter().chain(&removed) {
        edits.push(AstEdit::RemoveProp {
            target: at.clone(),
            prop: prop.clone(),
        });
    }
    let mut written = Vec::new();
    for (name, value) in &mapping.settings {
        if !moved.props.contains_key(*name) {
            written.push((*name).to_string());
            edits.push(AstEdit::SetProp {
                target: at.clone(),
                prop: (*name).to_string(),
                value: format!("{value:?}"),
            });
        }
    }
    edits.push(AstEdit::SetProp {
        target: at,
        prop: DESIGN_PROP.to_string(),
        value: format!("{design:?}"),
    });
    let renamed: Vec<(&str, &str)> = mapping
        .pairs
        .iter()
        .copied()
        .filter(|(from, to)| from != to)
        .collect();
    let (rekeys, rekeyed) = rekey_edits(&SLIDES_LANG, files, tree, element, goal.id(), &renamed)?;
    let hidden = match (goal, registry.design(goal.id(), design)) {
        (ContractRef::Library(c), Some(next)) => registry.hidden_of(&moved, c, next),
        _ => deck
            .hidden_of(registry, &moved, goal.id(), design)
            .unwrap_or_default(),
    };
    Ok(ComponentSwap {
        component: contract.id().to_string(),
        from: current,
        target: goal.id().to_string(),
        design: design.to_string(),
        edits,
        rekeys,
        rekeyed,
        warning: mapping.warns.then(|| format!("mapping-{}", goal.id())),
        hidden,
        dropped,
        removed,
        written,
    })
}
