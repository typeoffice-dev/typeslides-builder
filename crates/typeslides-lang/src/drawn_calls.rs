//! What a design brings into a deck beside itself (`docs/design/component-model.md`,
//! versions): its drawing calls other components of the library, which the deck builds at the
//! versions it pins. The edit that puts a design of the library in pins them by the rule a new
//! call is pinned by; a design of the deck or of a kit was checked at the versions the deck
//! builds or the kit requires, so it pins those alone that its drawing does not take as the deck
//! builds them. A deck that holds one of them at a version the drawing does not take has that
//! component to update first.

use std::collections::{BTreeMap, BTreeSet};
use std::{iter, str};

use typecore_author::jsx_tags;
use typecore_lang::QueryError;
use typecore_lang::ast::LibraryPin;
use typecore_model::assets::DocumentFiles;
use typecore_registry::Node;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, DeckComponents, DesignForm, DesignMeta, Drawn as DeckDrawn,
};
use typeslides_registry::kits::split_design;
use typeslides_registry::pins::{self, Pin, Pins};

use crate::calls::{deck_sample, library_entering};
use crate::designs::Drawn;
use crate::pattern_roles::with_imports;
use crate::patterns::drawn;
use crate::previews::SampleDeck;

/// What the components a drawing calls ask of the deck its design is put into.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Brought {
    /// The versions of the components no call of the deck uses yet.
    pub(crate) pins: Vec<LibraryPin>,
    /// The component the deck builds at a version the drawing does not build at.
    pub(crate) needs: Option<Needs>,
}

/// A component a drawing calls that the deck has to update before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Needs {
    pub(crate) component: &'static str,
    /// The least contract version the drawing builds at.
    pub(crate) version: u32,
    /// The contract version the deck builds.
    pub(crate) held: u32,
}

/// What `by`, a design of `component`, brings into `deck`, which pins the library versions
/// `pinned`. The drawing is read by its modules; it is drawn only where the deck builds a
/// component it calls below the newest version, and for a design of the library only where the
/// deck holds that component.
pub(crate) fn brought(
    registry: &Registry,
    components: Option<&DeckComponents>,
    pinned: &Pins,
    deck: &SampleDeck<'_>,
    component: &str,
    by: &Drawn<'_>,
) -> Result<Brought, QueryError> {
    let mut out = Brought::default();
    let mut behind = BTreeMap::new();
    let mut entering = Vec::new();
    let of_library = matches!(by, Drawn::Library(_));
    for called in called_by(registry, components, pinned, deck.files, by) {
        if called.id == component {
            continue;
        }
        match library_entering(registry, pinned, deck.tree, called) {
            (_, Some(pin)) => match of_library {
                true => out.pins.extend(pins_of(registry, pinned, called, pin)),
                false => entering.push((called, pin)),
            },
            (held, None) if held.version < called.version => {
                behind.insert(called.id, held.version);
            }
            _ => {}
        }
    }
    if behind.is_empty() && entering.is_empty() {
        return Ok(out);
    }
    let drawing = Drawing {
        registry,
        pinned,
        node: sample_of(registry, components, deck.files, component, by)?,
        requires: required_by(components, by),
    };
    for (called, pin) in entering {
        if !drawing.takes(called.id, pins::UNPINNED) {
            out.pins.extend(pins_of(registry, pinned, called, pin));
        }
    }
    out.needs = drawing.needs(&behind);
    Ok(out)
}

/// `pin`, which pins `contract`, a component that enters the deck, with the pins of its designs
/// whose newest version an unpinned call would not build at.
fn pins_of(
    registry: &Registry,
    pinned: &Pins,
    contract: &'static ComponentContract,
    pin: LibraryPin,
) -> Vec<LibraryPin> {
    let designs = registry.designs(contract.id);
    let designs = designs
        .iter()
        .filter(|d| d.version > pins::UNPINNED)
        .filter(|d| pinned.pinned_design(contract.id, d.id).is_none())
        .map(|d| LibraryPin {
            key: pins::design_key(contract.id, d.id),
            version: d.version,
        });
    iter::once(pin).chain(designs).collect()
}

/// The least contract versions the kit of `by` states for the components it draws by; none for
/// a design of no kit.
fn required_by<'a>(
    components: Option<&'a DeckComponents>,
    by: &Drawn<'_>,
) -> Option<&'a BTreeMap<String, u32>> {
    let Drawn::Deck { id, .. } = by else {
        return None;
    };
    let (kit, _) = split_design(id)?;
    let record = components?.kit(kit)?.record.as_ref()?;
    Some(&record.requires)
}

/// The components of the library the drawing of `by` calls, by id: those its modules name, and
/// those the tree designs of these name in turn.
fn called_by(
    registry: &Registry,
    components: Option<&DeckComponents>,
    pinned: &Pins,
    files: &dyn DocumentFiles,
    by: &Drawn<'_>,
) -> Vec<&'static ComponentContract> {
    let mut found: BTreeMap<&'static str, &'static ComponentContract> = BTreeMap::new();
    let mut pending: BTreeSet<String> = BTreeSet::new();
    match by {
        Drawn::Library(design) => pending.extend(tags_of(registry, pinned, design)),
        Drawn::Deck { tag, id } => {
            let drawing = components.and_then(|c| c.drawing(registry, tag, id));
            match drawing.and_then(Result::ok).map(|d| d.drawn) {
                Some(DeckDrawn::Tree { module }) => {
                    let modules = with_imports(files, vec![module.to_string()]);
                    for path in modules.paths() {
                        let source = modules.get(path).and_then(|b| str::from_utf8(b).ok());
                        pending.extend(source.map(|s| jsx_tags(path, s)).unwrap_or_default());
                    }
                }
                Some(DeckDrawn::Library { design }) => {
                    let design = registry.design_pinned(tag, design, pinned);
                    pending.extend(
                        design
                            .map(|d| tags_of(registry, pinned, d))
                            .unwrap_or_default(),
                    );
                }
                None => {}
            }
        }
    }
    while let Some(tag) = pending.pop_first() {
        let Some(contract) = registry.contract_of_tag(&tag) else {
            continue;
        };
        if found.insert(contract.id, contract).is_none() {
            for design in registry.designs(contract.id) {
                pending.extend(tags_of(registry, pinned, design));
            }
        }
    }
    found.into_values().collect()
}

/// The tags the module that draws the library design `design` names; none for a design the
/// registry expands.
fn tags_of(registry: &Registry, pinned: &Pins, design: &'static DesignMeta) -> BTreeSet<String> {
    let drawing = registry.design_drawing_of(design, pinned);
    let Some(DesignForm::Tree { module }) = drawing.map(|d| d.form) else {
        return BTreeSet::new();
    };
    let source = registry.design_module(module);
    source.map(|s| jsx_tags(module, s)).unwrap_or_default()
}

/// What `by` draws for its full sample.
fn sample_of(
    registry: &Registry,
    components: Option<&DeckComponents>,
    files: &dyn DocumentFiles,
    component: &str,
    by: &Drawn<'_>,
) -> Result<Node, QueryError> {
    match (by, components, registry.contract(component)) {
        (Drawn::Library(design), _, Some(contract)) => drawn(registry, contract, design)
            .map_err(|e| QueryError::edit(format!("{component} {}: {e}", design.id))),
        (Drawn::Deck { tag, id }, Some(components), _) => {
            deck_sample(registry, components, files, tag, id).map(|(_, drawn)| drawn)
        }
        _ => Err(QueryError::edit(format!(
            "{component} has no contract its design is drawn by"
        ))),
    }
}

/// What a design draws, judged at contract versions of the components it calls.
struct Drawing<'a> {
    registry: &'a Registry,
    pinned: &'a Pins,
    /// What it draws for its full sample.
    node: Node,
    /// The least versions its kit states.
    requires: Option<&'a BTreeMap<String, u32>>,
}

impl Drawing<'_> {
    /// Whether it builds with `component` at the contract version `version`, which its kit does
    /// not state to be too old.
    fn takes(&self, component: &str, version: u32) -> bool {
        let stated = self.requires.and_then(|r| r.get(component));
        if stated.is_some_and(|least| *least > version) {
            return false;
        }
        let key = pins::contract_key(component);
        let pins = self.pinned.clone().with(&key, Pin::Version(version));
        let (_, found) = self.registry.expand_tree_pinned(&self.node, &pins);
        !found.iter().filter(|d| d.is_error()).any(|d| {
            let tag = d.element.as_ref().map(|e| e.component.as_str());
            tag.and_then(|t| self.registry.contract_of_tag(t))
                .is_some_and(|c| c.id == component)
        })
    }

    /// The first of the components `behind`, by their versions in the deck, that it does not
    /// take at that version, with the least version it takes.
    fn needs(&self, behind: &BTreeMap<&'static str, u32>) -> Option<Needs> {
        behind.iter().find_map(|(&component, &held)| {
            if self.takes(component, held) {
                return None;
            }
            let newest = self.registry.contract(component)?.version;
            let version = (held + 1..=newest).find(|v| self.takes(component, *v))?;
            Some(Needs {
                component,
                version,
                held,
            })
        })
    }
}
