//! The designs a call of the deck can be swapped to (`docs/design/component-model.md`,
//! 「바꾸기」), as a gallery offers them: [`design_call`] finds the call whose design decides how
//! an element is drawn, [`design_offers`] says of each design of a call's component what a
//! swap to it leaves undrawn and takes out, and [`design_swap_sources`] gives one swap as the
//! edits of the deck's sources that write it.
//!
//! Live editing: the offers read the call, the records of its component and the versions the
//! deck pins, and draw nothing. A swap reads the module the call is written in, the deck's
//! config and, for a call by an alias, the variant files its keys may stand in
//! ([`files_of_call`]); none of it grows with the deck's slides.

use std::collections::BTreeMap;

use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, Target, lower};
use typecore_model::assets::DocumentFiles;
use typecore_registry::node::ElementPath;
use typecore_registry::{Node, Prop};
use typeslides_author::print_value;
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, INDEX, Level, contract_path};
use typeslides_registry::pins::{CONFIG, Pins};

use crate::ast::SLIDES_LANG;
use crate::designs::{
    DesignSwap, Drawn, callee, needs_component_update, put_in, removed_between, swap_design_edits,
};

/// The folder of a deck's variant files.
const VARIANTS: &str = "variants/";

/// The call whose design decides how an element is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignCall {
    /// Where the call stands in the evaluated tree.
    pub element: ElementPath,
    /// The component it calls: for a call by an alias, the alias's own.
    pub component: String,
    /// What the component fills: a block, whose design a swap changes, or a slide, whose
    /// pattern's design decides the designs of everything it draws.
    pub level: Level,
}

/// The call whose design decides how the element at `path` is drawn: the outermost call of a
/// block component `path` leads through, and where there is none, the slide pattern that drew
/// the element. `None` for an element no component with designs drew.
#[must_use]
pub fn design_call(
    registry: &Registry,
    components: &DeckComponents,
    path: &ElementPath,
) -> Option<DesignCall> {
    let mut pattern = None;
    for (i, step) in path.0.iter().enumerate() {
        let tag = step.component.as_str();
        let component = registry.alias(tag).map_or(tag, |a| a.component);
        let Some(contract) = components.contract_of(registry, component) else {
            continue;
        };
        let call = DesignCall {
            element: ElementPath(path.0[..=i].to_vec()),
            component: component.to_string(),
            level: contract.level(),
        };
        match call.level {
            Level::Block => return Some(call),
            Level::Slide => pattern = Some(call),
        }
    }
    pattern
}

/// The call of a slide pattern that drew the element at `path`, whatever component of the pattern
/// did; `None` for an element of a slide written with no pattern.
#[must_use]
pub fn pattern_call(
    registry: &Registry,
    components: &DeckComponents,
    path: &ElementPath,
) -> Option<DesignCall> {
    path.0.iter().enumerate().find_map(|(i, step)| {
        let component = step.component.as_str();
        let contract = components.contract_of(registry, component)?;
        (contract.level() == Level::Slide).then(|| DesignCall {
            element: ElementPath(path.0[..=i].to_vec()),
            component: component.to_string(),
            level: Level::Slide,
        })
    })
}

/// A design a call can be swapped to, and what the swap leaves of the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignOffer {
    pub design: String,
    /// The roles and list items the call states that the design does not draw, which stay in
    /// the source.
    pub hidden: Vec<String>,
    /// The design settings the call states that the design does not take, which the swap takes
    /// out.
    pub removed: Vec<String>,
    /// Whether the design needs a newer version of its component than the deck builds.
    pub needs_update: bool,
}

/// What a call of the deck can be swapped to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignOffers {
    pub component: String,
    /// The design the call draws through now.
    pub design: String,
    /// Every design of the component, its default first.
    pub offers: Vec<DesignOffer>,
}

/// What a swap of the call at `element` to each design of its component leaves of it.
///
/// # Errors
///
/// An element that is no call of a component with designs, and one that names a design its
/// component does not have.
pub fn design_offers(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    tree: &Node,
    element: &str,
) -> Result<DesignOffers, QueryError> {
    let pins = Pins::of_files(files);
    let own = Some(components);
    let callee = callee(registry, own, tree, element, &pins)?;
    let hides = |by: &Drawn<'_>| by.hidden(registry, own, callee.node, callee.contract, &pins);
    let offer = |design: String| {
        // The design the call draws through stays at the version it draws at.
        if design == callee.current.id() {
            return Ok(DesignOffer {
                design,
                hidden: hides(&callee.current),
                removed: Vec::new(),
                needs_update: false,
            });
        }
        let next = put_in(
            registry,
            own,
            &pins,
            &callee.component,
            callee.contract,
            callee.version,
            &design,
        );
        let (hidden, removed, needs_update) = match next {
            Ok((next, _)) => (
                hides(&next),
                removed_between(registry, own, &callee.current, &next, callee.node, &pins),
                false,
            ),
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
    let designs = components.design_ids(registry, &callee.component);
    let offers = designs.into_iter().map(offer).collect::<Result<_, _>>()?;
    Ok(DesignOffers {
        design: callee.current.id(),
        component: callee.component,
        offers,
    })
}

/// One design swap as the edits of the deck's sources that write it.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignSwapSources {
    pub swap: DesignSwap,
    /// The files the edits are of, as the deck holds them.
    pub files: Files,
    pub edits: Vec<SourceEdit>,
}

/// The swap of the call at `element` to `design` ([`swap_design_edits`]) with `settings` laid
/// over the call's own, one of no value ([`Prop::Null`]) taken out of it. For the design the
/// call draws through already, the settings alone are written.
///
/// # Errors
///
/// What the swap refuses, a call written in no file of the deck, and a file that cannot be
/// read.
pub fn design_swap_sources(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    tree: &Node,
    element: &str,
    design: &str,
    settings: &BTreeMap<String, Prop>,
) -> Result<DesignSwapSources, QueryError> {
    let own = Some(components);
    let pins = Pins::of_files(files);
    let callee = callee(registry, own, tree, element, &pins)?;
    // A call by an alias is written under its component's own tag.
    let retagged = registry.alias(&callee.node.component);
    let retagged = retagged.map(|alias| alias.component);
    let files = files_of_call(files, callee.node, retagged)?;
    let swap = match callee.current.id() == design {
        false => swap_design_edits(registry, own, &files, tree, element, design)?,
        true => DesignSwap {
            hidden: callee
                .current
                .hidden(registry, own, callee.node, callee.contract, &pins),
            component: callee.component,
            from: design.to_string(),
            to: design.to_string(),
            edits: Vec::new(),
            rekeys: Vec::new(),
            rekeyed: Vec::new(),
            removed: Vec::new(),
        },
    };
    let mut written = swap.edits.clone();
    // A setting the design does not take is taken out of the call, not laid over it.
    let laid = settings.iter().filter(|(s, _)| !swap.removed.contains(s));
    let states = |prop: &String| callee.node.props.contains_key(prop);
    let target = || Target::Path {
        element: element.to_string(),
    };
    written.extend(laid.filter_map(|(prop, value)| match value {
        Prop::Null => states(prop).then(|| AstEdit::RemoveProp {
            target: target(),
            prop: prop.clone(),
        }),
        value => Some(AstEdit::SetProp {
            target: target(),
            prop: prop.clone(),
            value: print_value(value),
        }),
    }));
    let mut edits = lower(&SLIDES_LANG, &files, Some(tree), &written)?;
    edits.extend(swap.rekeys.iter().cloned());
    Ok(DesignSwapSources { swap, files, edits })
}

/// The files an edit of the call `node` reads and writes: the module it is written in and the
/// deck's config; where the edit writes the call under another tag, `retagged`, the variant
/// files too, whose keys may name the call, and for a component of the deck its contract and
/// the module that exports its tag.
pub(crate) fn files_of_call(
    files: &dyn DocumentFiles,
    node: &Node,
    retagged: Option<&str>,
) -> Result<Files, QueryError> {
    let mut paths: Vec<String> = Vec::new();
    paths.extend(node.source.iter().map(|s| s.file.clone()));
    paths.push(CONFIG.to_string());
    if let Some(tag) = retagged {
        paths.extend(files.paths_under(VARIANTS).map(str::to_string));
        let contract = contract_path(tag);
        if files.contains(&contract) {
            paths.extend([contract, INDEX.to_string()]);
        }
    }
    paths
        .into_iter()
        .filter(|path| files.contains(path))
        .map(|path| match files.read(&path) {
            Ok(bytes) => Ok((path, bytes.to_vec())),
            Err(e) => Err(QueryError::edit(format!("{path}: {e}"))),
        })
        .collect()
}
