//! Swapping a design and reading what a design hides (`docs/design/component-model.md`,
//! 「바꾸기」): `swap_design_edits` writes the edits that make a call of a library contract
//! draw through another of its designs, and `hidden_content` says which roles and items the
//! call's design does not draw and which designs would. A call becomes another component's by
//! [`component_swap`](crate::component_swap).
//!
//! A swap within one component loses no content: the roles the new design does not draw
//! and the items past its limits stay in the source, the settings stay, and the design
//! settings the new design does not take are taken out. An alias tag becomes the
//! component's own tag with its `design`, imported from `@typeslides/library`, and the
//! variant-file keys naming the call are written under the new tag (`rekey_edits`).

use crate::ast::SLIDES_LANG;
use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_registry::Node;
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, ContractRef, DESIGN_PROP, DeckComponents, DesignMeta,
};
use typeslides_registry::pins::{self, Pins};

use crate::ast::config_json::pins_of;
use crate::drawn_calls::brought;
use crate::previews::SampleDeck;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, LibraryPin, Target, node_at};
use typecore_lang::{Rekeyed, rekey_edits};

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

/// A design a call draws through: the library's, or one of the deck's.
#[derive(Clone, Copy)]
pub(crate) enum Drawn<'a> {
    Library(&'static DesignMeta),
    Deck { tag: &'a str, id: &'a str },
}

/// What a design swap or a hidden-content query knows of one call: the component it names,
/// the contract version that decides which designs it may take, and the design it draws
/// through now.
pub(crate) struct Callee<'t> {
    pub(crate) node: &'t Node,
    pub(crate) component: String,
    /// The library contract of the component, where it has one.
    pub(crate) contract: Option<&'static ComponentContract>,
    /// The version of the contract the call is judged by: the library contract at the deck's
    /// pin, else the deck's own.
    pub(crate) version: u32,
    pub(crate) current: Drawn<'t>,
}

impl Callee<'_> {
    /// What the designs the call may take are judged by: its component, the library contract
    /// of it, and the contract version.
    pub(crate) fn judged(&self) -> (&str, Option<&'static ComponentContract>, u32) {
        (&self.component, self.contract, self.version)
    }
}

/// The call at `element` of the evaluated `tree`: a call the deck answers (a deck component,
/// or a library contract drawn through a deck design) or a library call.
pub(crate) fn callee<'t>(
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
    pub(crate) fn id(&self) -> String {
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

    /// The roles and list items `call` states that it does not draw, `contract` the library's
    /// of the call's component, where it has one.
    pub(crate) fn hidden(
        &self,
        registry: &Registry,
        deck: Option<&DeckComponents>,
        call: &Node,
        contract: Option<&'static ComponentContract>,
        pins: &Pins,
    ) -> Vec<String> {
        match (self, contract) {
            (Drawn::Library(d), Some(contract)) => registry.hidden_of_with(call, contract, d, pins),
            (Drawn::Deck { tag, id }, _) => deck
                .and_then(|d| d.hidden_of(registry, call, tag, id))
                .unwrap_or_default(),
            (Drawn::Library(_), None) => Vec::new(),
        }
    }

    /// Every prop a call of `contract` takes where it draws the call, the bases of a values
    /// design at the versions `pins` pin them to.
    pub(crate) fn call_props(
        &self,
        registry: &Registry,
        deck: &DeckComponents,
        contract: ContractRef<'_>,
        pins: &Pins,
    ) -> Result<Vec<String>, QueryError> {
        let owned =
            |props: Vec<&str>| -> Vec<String> { props.into_iter().map(str::to_string).collect() };
        let undrawn = |id: &str, why: &str| {
            QueryError::edit(format!("{} cannot draw design {id}: {why}", contract.id()))
        };
        match (self, contract) {
            (Drawn::Library(d), ContractRef::Library(contract)) => {
                let drawing = registry
                    .design_drawing_of(d, pins)
                    .ok_or_else(|| undrawn(d.id, "a base of it is missing"))?;
                Ok(owned(registry.call_props(contract, drawing)))
            }
            (Drawn::Library(d), ContractRef::Deck(_)) => Err(undrawn(
                d.id,
                "a design of the library draws no contract of a deck",
            )),
            (Drawn::Deck { tag, id }, _) => match deck.drawing(registry, tag, id) {
                Some(Ok(drawing)) => Ok(owned(drawing.call_props())),
                Some(Err(why)) => Err(undrawn(id, &why)),
                None => Err(undrawn(id, "the deck has no such design")),
            },
        }
    }
}

/// The design settings the call `node` states that `next` does not take though `current` does.
pub(crate) fn removed_between(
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

/// The name of the refusal of a design that needs a newer version of its component's contract
/// than the deck builds, which the refusal's message starts with.
const DESIGN_NEEDS_CONTRACT: &str = "design-needs-contract";

/// The refusal of `design` of `component`, which needs version `needed` of the contract, in a
/// deck that builds it at version `version`.
pub(crate) fn needs_contract(
    component: &str,
    design: &str,
    needed: u32,
    version: u32,
) -> QueryError {
    QueryError::edit(format!(
        "{DESIGN_NEEDS_CONTRACT}: design {design} of {component} needs contract version {needed}, and the deck pins version {version}: update {component} first"
    ))
}

/// The name of the refusal of an item of a team library that a deck has one of already, which the
/// refusal's message starts with.
const NAME_TAKEN: &str = "name-taken";

/// The refusal of `item`, a component or a design of one, in a deck that has one of its name.
pub(crate) fn name_taken(item: &str) -> QueryError {
    QueryError::edit(format!("{NAME_TAKEN}: the deck has a {item} already"))
}

/// Whether the refusal `error` is the one named `name`.
fn is_refusal(error: &QueryError, name: &str) -> bool {
    matches!(error, QueryError::Edit { message } if message.split(':').next() == Some(name))
}

/// Whether `error` refuses an item of a team library for its name: the deck has a component or a
/// design of that name.
#[must_use]
pub fn takes_name(error: &QueryError) -> bool {
    is_refusal(error, NAME_TAKEN)
}

/// Whether `error` refuses a design until its component is updated in the deck: the design
/// needs a newer version of the contract than the deck builds.
#[must_use]
pub fn needs_component_update(error: &QueryError) -> bool {
    is_refusal(error, DESIGN_NEEDS_CONTRACT)
}

/// The design `design` of `component` as an edit puts it into `deck`, a deck that pins the
/// library versions `pins` and builds the component's contract at `version`: what draws it, and
/// the pins the edit writes with it, its own ([`own_version`]) and those of the components its
/// drawing calls ([`brought`]). A design that needs a newer contract than the deck builds, of
/// its component or of one its drawing calls, is refused as `design-needs-contract`, that
/// component to be updated first.
pub(crate) fn put_in<'a>(
    registry: &Registry,
    components: Option<&'a DeckComponents>,
    pins: &Pins,
    deck: &SampleDeck<'_>,
    (component, contract, version): (&str, Option<&'static ComponentContract>, u32),
    design: &str,
) -> Result<(Drawn<'a>, Vec<LibraryPin>), QueryError> {
    let (by, pin) = own_version(
        registry, components, pins, component, contract, version, design,
    )?;
    let with = brought(registry, components, pins, deck, component, &by)?;
    if let Some(needs) = with.needs {
        let (called, needed, held) = (needs.component, needs.version, needs.held);
        return Err(QueryError::edit(format!(
            "{DESIGN_NEEDS_CONTRACT}: design {design} of {component} draws {called} by contract version {needed}, and the deck builds version {held}: update {called} first"
        )));
    }
    Ok((by, pin.into_iter().chain(with.pins).collect()))
}

/// What draws the design `design` of `component` in a deck that builds the component's contract
/// at `version`, and the pin of the design's own version. A design of the deck has no version to
/// pin. A library design the deck does not pin yet goes in at its newest version, which the edit
/// pins where an unpinned design would build at another; one the deck pins goes in at the
/// version it pins. A design that needs a newer contract than `version` is refused.
fn own_version<'a>(
    registry: &Registry,
    deck: Option<&'a DeckComponents>,
    pins: &Pins,
    component: &str,
    contract: Option<&'static ComponentContract>,
    version: u32,
    design: &str,
) -> Result<(Drawn<'a>, Option<LibraryPin>), QueryError> {
    let needs = |design: &str, needed: u32| needs_contract(component, design, needed, version);
    let own = deck.and_then(|d| d.get(component));
    if let Some((folder, (id, _))) = own.and_then(|f| Some((f, f.designs.get_key_value(design)?))) {
        // A kit design states the least contract version it draws, as a library design does.
        if let Some(needed) = deck.and_then(|d| d.needs_contract(component, id, version)) {
            return Err(needs(id, needed));
        }
        let drawn = Drawn::Deck {
            tag: &folder.tag,
            id,
        };
        return Ok((drawn, None));
    }
    let contract = contract.ok_or_else(|| {
        let ids = deck
            .map(|d| d.design_ids(registry, component))
            .unwrap_or_default();
        QueryError::edit(format!(
            "{component} has no design {design:?}: its designs are {}",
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
        Some(version) => Ok((
            Drawn::Library(
                registry
                    .design_pinned(contract.id, newest.id, pins)
                    .filter(|d| d.version == version)
                    .unwrap_or(newest),
            ),
            None,
        )),
        None if newest.version > pins::UNPINNED => {
            if newest.requires_contract > version {
                return Err(needs(newest.id, newest.requires_contract));
            }
            let pin = LibraryPin {
                key: pins::design_key(component, newest.id),
                version: newest.version,
            };
            Ok((Drawn::Library(newest), Some(pin)))
        }
        None => Ok((Drawn::Library(newest), None)),
    }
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
    let receives = SampleDeck {
        files,
        tree,
        fonts: None,
    };
    let (next, pinned) = put_in(registry, deck, pins, &receives, callee.judged(), design)?;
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
    if !pinned.is_empty() {
        edits.push(AstEdit::SetLibraryPins { pins: pinned });
    }
    let hidden = next.hidden(registry, deck, node, callee.contract, pins);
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
    let hides =
        |drawn: &Drawn<'_>| drawn.hidden(registry, deck, callee.node, callee.contract, pins);
    let hidden = hides(&callee.current);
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
                    && hides(&offered).is_empty()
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
