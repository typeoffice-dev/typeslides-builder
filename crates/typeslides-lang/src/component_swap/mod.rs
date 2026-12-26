//! Making a call another component's (`docs/design/component-model.md`, 「바꾸기」), only where
//! the contract of the call declares a role mapping to that component: the mapped roles move to
//! the target's role names, the roles the mapping carries nowhere and the settings the target
//! does not take are taken out and named, and the target's design is written always.
//! [`component_offers`] says for each target what a swap to it carries and leaves,
//! [`swap_component_edits`] gives one swap as edits by element and prop, and
//! [`component_swap_sources`] as the edits of the deck's sources that write it.
//!
//! The call of the target takes the versions a new call of it takes, which the edits pin where
//! an insert pins them ([`new_call`](crate::new_call)).
//!
//! The block keeps its place. The props that place a call in its container stay, and a `frame`
//! the target does not take becomes the props that place the call where the frame did.
//!
//! Live editing: the offers read the call, the records of the components it maps to and the
//! versions the deck pins, and draw nothing. A swap reads the module the call is written in,
//! the deck's config, the variant files its keys may stand in and, for a component of the
//! deck, its contract and the module that exports its tag. The deck's tree is searched for a
//! call of the target only where the deck pins none of its versions.

mod carry;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, lower};
use typecore_lang::{QueryError, Rekeyed};
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::{ContractRef, DeckComponents};
use typeslides_registry::pins::Pins;

use crate::ast::SLIDES_LANG;
use crate::calls::{Made, Swapped};
use crate::design_offers::{DesignOffer, files_of_call};
use crate::designs::{Callee, needs_component_update};
use crate::frames::Fills;
use crate::previews::SampleDeck;

use carry::{Arrived, Carried, Origin, takes_its_height};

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

/// A component a call can become, and what the swap carries and leaves of the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentOffer {
    pub component: String,
    /// The message of the call's component that says how the meaning changes
    /// (`mapping-<component>`), where its mapping warns.
    pub warning: Option<String>,
    /// The roles the call states, by the name each has in the call and in this component, in
    /// the order of the call's contract.
    pub roles: Vec<(String, String)>,
    /// The roles the call states that the mapping carries nowhere, which the swap takes out.
    pub dropped: Vec<String>,
    /// Every design of the component, its default first, each with what it does not draw of
    /// the content carried and the settings the swap to it takes out.
    pub designs: Vec<DesignOffer>,
}

/// What a call of the deck can become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentOffers {
    /// The component the call names and the design it draws through now.
    pub component: String,
    pub design: String,
    /// The components its contract maps to, in the contract's order; one the mapping cannot
    /// carry this call to is left out.
    pub offers: Vec<ComponentOffer>,
}

/// One swap to another component as the edits of the deck's sources that write it.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentSwapSources {
    pub swap: ComponentSwap,
    /// The files the edits are of, as the deck holds them.
    pub files: Files,
    pub edits: Vec<SourceEdit>,
}

/// The edits that make the call at `element` a call of `target` drawn through `design` (the
/// target's default design when none), carrying the role values by the role mapping the
/// call's contract declares to `target`. A contract that declares none is `mapping-missing`.
/// The call's contract, at the version the deck pins (`files`), and the target's are the
/// library's or the deck's own (`components`).
pub fn swap_component_edits(
    registry: &Registry,
    components: &DeckComponents,
    files: &Files,
    tree: &Node,
    element: &str,
    target: &str,
    design: Option<&str>,
) -> Result<ComponentSwap, QueryError> {
    let to = (target, design);
    let (origin, carried, arrived) = swap_to(registry, components, files, tree, element, to)?;
    carried.swap(&origin, arrived, files, tree, element)
}

/// The call at `element` of `tree`, what a swap of it to `target` carries, and the call it
/// leaves drawn through `design`, or through the target's default design when none.
fn swap_to<'t>(
    registry: &Registry,
    components: &'t DeckComponents,
    files: &dyn DocumentFiles,
    tree: &'t Node,
    element: &str,
    (target, design): (&str, Option<&str>),
) -> Result<(Origin<'t>, Carried<'t>, Arrived<'t>), QueryError> {
    let pins = Pins::of_files(files);
    let origin = Origin::at(registry, components, files, tree, element, &pins)?;
    let carried = origin.carried(registry, components, &pins, tree, target)?;
    let design = design.unwrap_or_else(|| carried.target.default_design());
    let deck = SampleDeck {
        files,
        tree,
        fonts: None,
    };
    let arrived = carried.through(registry, components, &pins, &deck, &origin, design)?;
    Ok((origin, carried, arrived))
}

/// The components a call of `component` can become: those of its level the contract that judges
/// it, at the version `pins` pin, maps its roles to, in the contract's order; none for a
/// component without a contract. What a swap carries of one call, and a call its mapping cannot
/// carry, are [`component_offers`]'s to tell.
pub fn mapped_components(
    registry: &Registry,
    components: &DeckComponents,
    pins: &Pins,
    component: &str,
) -> Vec<String> {
    let library = registry
        .contract_pinned(component, pins)
        .map(ContractRef::Library);
    let Some(contract) = library.or_else(|| components.contract_of(registry, component)) else {
        return Vec::new();
    };
    let targets = contract.mapping_targets().into_iter();
    targets
        .filter(|target| *target != contract.id())
        .filter_map(|target| components.contract_of(registry, target))
        .filter(|target| target.level() == contract.level())
        .map(|target| target.id().to_string())
        .collect()
}

/// What the call at `element` can become: for each component its contract maps to, what a swap
/// carries and leaves.
///
/// # Errors
///
/// An element that is no call of a component with designs, one that names a design its
/// component does not have, and a target with a design that nothing draws.
pub fn component_offers(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    tree: &Node,
    element: &str,
) -> Result<ComponentOffers, QueryError> {
    let pins = Pins::of_files(files);
    let origin = Origin::at(registry, components, files, tree, element, &pins)?;
    let deck = SampleDeck {
        files,
        tree,
        fonts: None,
    };
    let through = |carried: &Carried<'_>, design: String| {
        let (hidden, removed, needs_update) =
            match carried.through(registry, components, &pins, &deck, &origin, &design) {
                Ok(arrived) => (arrived.hidden, arrived.removed, false),
                Err(e) if needs_component_update(&e) => (Vec::new(), Vec::new(), true),
                Err(e) => return Err(e),
            };
        Ok(DesignOffer {
            design,
            hidden,
            removed,
            needs_update,
        })
    };
    let mut offers = Vec::new();
    for target in origin.contract.mapping_targets() {
        let Ok(carried) = origin.carried(registry, components, &pins, tree, target) else {
            continue;
        };
        // The default is the one of the version the deck will build, first of the rest in
        // the order of the component's designs.
        let mut designs = components.design_ids(registry, target);
        designs.sort_by_key(|id| id != carried.target.default_design());
        let designs = designs.into_iter().map(|id| through(&carried, id));
        let owned = |(from, to): &(&str, &str)| ((*from).to_string(), (*to).to_string());
        offers.push(ComponentOffer {
            component: carried.target.id().to_string(),
            warning: carried.warning(),
            roles: carried.roles.iter().map(owned).collect(),
            dropped: carried.dropped.iter().map(|r| (*r).to_string()).collect(),
            designs: designs.collect::<Result<_, _>>()?,
        });
    }
    Ok(ComponentOffers {
        component: origin.contract.id().to_string(),
        design: origin.callee.current.id(),
        offers,
    })
}

/// The swap of the call at `element` to `design` of `target` ([`swap_component_edits`]) as the
/// edits of the sources that write it.
///
/// # Errors
///
/// What the swap refuses, a call written in no file of the deck, and a file that cannot be
/// read.
pub fn component_swap_sources(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    tree: &Node,
    element: &str,
    target: &str,
    design: Option<&str>,
) -> Result<ComponentSwapSources, QueryError> {
    let to = (target, design);
    let (origin, carried, arrived) = swap_to(registry, components, files, tree, element, to)?;
    let files = files_of_call(files, origin.callee.node, Some(carried.target.id()))?;
    let swap = carried.swap(&origin, arrived, &files, tree, element)?;
    let mut edits = lower(&SLIDES_LANG, &files, Some(tree), &swap.edits)?;
    edits.extend(swap.rekeys.iter().cloned());
    Ok(ComponentSwapSources { swap, files, edits })
}

/// The call `callee` as a swap to `design` of `component` leaves it, `children` what its author
/// wrote in it, for a preview in the box its block stands in. It is as wide as the box but where
/// the call is placed by itself and states no width, and as high where it states a height or its
/// component takes its height from its box; along any other side its content decides, as in the
/// deck.
pub(crate) fn carried_call<'t>(
    registry: &Registry,
    components: &'t DeckComponents,
    deck: &SampleDeck<'t>,
    pins: &Pins,
    callee: Callee<'t>,
    children: &[Child],
    (component, design): (&str, &str),
) -> Result<Swapped<'t>, QueryError> {
    let origin = Origin::of(registry, components, callee, children)?;
    let carried = origin.carried(registry, components, pins, deck.tree, component)?;
    let arrived = carried.through(registry, components, pins, deck, &origin, design)?;
    let states = |prop: &str| arrived.call.props.contains_key(prop);
    let by_itself = arrived.call.props.get("position") == Some(&Prop::String("absolute".into()));
    let fills = Fills {
        width: states("width") || !by_itself,
        height: states("height") || takes_its_height(carried.target),
    };
    Ok(Swapped {
        fills,
        made: Made::drawn_by(
            registry,
            components,
            deck.files,
            arrived.call,
            arrived.pins,
            carried.target.library(),
            arrived.by,
        )?,
    })
}
