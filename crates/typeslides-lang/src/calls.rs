//! A call a gallery puts into a deck (`docs/design/component-model.md`, live editing path and
//! versions): [`new_call`] gives the call an author would write of a design, with the content and
//! the settings a new block starts from, and [`swapped`] a call of the deck as a swap to
//! another design leaves it, each with the library versions the edit that writes it pins. A
//! preview draws the call an edit writes, because both take it from here.

use std::collections::BTreeMap;
use std::iter;

use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::LibraryPin;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::Diagnostic;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, DESIGN_PROP, DeckComponents, Facets, RoleKind, SampleRole, SampleSpec,
    Subject, facets,
};
use typeslides_registry::pins::{self, CONFIG, Pins};

use crate::ast::config_json::pinned;
use crate::deck_designs::{deck_drawn, evaluated};
use crate::designs::{Drawn, callee, put_in, removed_between};
use crate::pattern_roles::reads_of;
use crate::patterns::{as_drawn, authored_children, drawn, written_outside};
use crate::previews::{SampleDeck, deck_picture};

/// A call to write into a deck, and what the edit that writes it pins.
#[derive(Debug, Clone, PartialEq)]
pub struct NewCall {
    /// The call as an author writes it: the component's own tag with its `design`, the content
    /// of its roles and its settings, and no place.
    pub call: Node,
    /// The versions of the contract and the design, each where the deck pins none and an
    /// unpinned call would build at another.
    pub pins: Vec<LibraryPin>,
}

impl NewCall {
    /// The deck's config with the versions the call pins laid in it, by its path in the deck;
    /// `None` for a call that pins none, which leaves the config as it is.
    pub fn config(
        &self,
        files: &dyn DocumentFiles,
    ) -> Result<Option<(&'static str, String)>, QueryError> {
        pinned_config(files, &self.pins)
    }
}

/// The deck's config with `pins` in it, by its path; `None` for no pins.
pub(crate) fn pinned_config(
    files: &dyn DocumentFiles,
    pins: &[LibraryPin],
) -> Result<Option<(&'static str, String)>, QueryError> {
    if pins.is_empty() {
        return Ok(None);
    }
    let unread = |why: String| QueryError::edit(format!("{CONFIG}: {why}"));
    let text = match files.contains(CONFIG) {
        true => {
            let bytes = files.read(CONFIG).map_err(|e| unread(e.to_string()))?;
            let text = String::from_utf8(bytes.to_vec());
            Some(text.map_err(|_| unread("not UTF-8".to_string()))?)
        }
        false => None,
    };
    let pins: Vec<(String, u32)> = pins.iter().map(|p| (p.key.clone(), p.version)).collect();
    Ok(Some((CONFIG, pinned(text.as_deref(), &pins)?)))
}

/// A call with what draws it.
pub(crate) struct Made<'a> {
    pub(crate) call: Node,
    pub(crate) pins: Vec<LibraryPin>,
    /// The library contract the component has, at the version the call builds at.
    contract: Option<&'static ComponentContract>,
    pub(crate) by: Drawn<'a>,
    /// The files a deck design's drawing reads.
    pub(crate) reads: Option<Files>,
}

/// A call of `design` of `component` with the content `sample` says and `settings` laid over
/// it, one of no value ([`Prop::Null`]) left out, for the deck `deck`: a library component at
/// the versions the deck pins, or at the newest where it pins none and holds no call of the
/// component, which would change with the pin. A design that needs a newer contract than the
/// deck builds the component at is refused as `design-needs-contract`.
pub fn new_call(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    component: &str,
    design: &str,
    sample: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
) -> Result<NewCall, QueryError> {
    let components = DeckComponents::of_files(registry, deck.files);
    let made = made(
        registry,
        &components,
        deck,
        (component, design),
        sample,
        settings,
    )?;
    Ok(NewCall {
        call: made.call,
        pins: made.pins,
    })
}

/// What a sample of `design` of `component` is filled from, a library component at its newest
/// version: the roles a caller gives the texts of a [`SampleSpec`] for.
pub fn sample_subject(
    registry: &Registry,
    components: &DeckComponents,
    component: &str,
    design: &str,
) -> Result<Subject, QueryError> {
    let subject = match components.drawing(registry, component, design) {
        Some(drawing) => drawing.map(|d| Subject::of_deck(registry, components, &d)),
        None => match (
            registry.contract(component),
            registry.design(component, design),
        ) {
            (Some(contract), Some(design)) => Subject::of_library(registry, contract, design),
            _ => Err("no such design".to_string()),
        },
    };
    subject.map_err(|e| QueryError::edit(format!("{component} {design}: {e}")))
}

/// What sets `design` of `component` apart from the component's other designs, for a gallery to
/// filter by: from its record and from what it draws for its full sample, a design of the
/// library and one of the deck alike. The sample is drawn beside the deck's files; nothing is
/// built.
pub fn design_facets(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    component: &str,
    design: &str,
) -> Result<Facets, QueryError> {
    let of_design = |e: String| QueryError::edit(format!("{component} {design}: {e}"));
    if components.drawing(registry, component, design).is_some() {
        let (subject, reads) =
            deck_subject(registry, components, files, component, design).map_err(of_design)?;
        let call = subject
            .sample_call(&SampleSpec::default())
            .map_err(of_design)?;
        let call = evaluated(registry, &reads, &call).map_err(|found| of_design(told(&found)))?;
        let drawn = deck_drawn(registry, components, call, design).map_err(of_design)?;
        return Ok(subject.facets(&drawn));
    }
    let (Some(contract), Some(design)) = (
        registry.contract(component),
        registry.design(component, design),
    ) else {
        return Err(of_design("no such design".to_string()));
    };
    let drawn = drawn(registry, contract, design).map_err(of_design)?;
    Ok(facets(contract, design, &drawn))
}

/// What `found` say, in one line.
fn told(found: &[Diagnostic]) -> String {
    let messages: Vec<String> = found.iter().map(Diagnostic::to_string).collect();
    messages.join("; ")
}

/// Whether `tree` holds a call of the library component `component`, by its tag or an alias.
fn called(registry: &Registry, tree: &Node, component: &str) -> bool {
    fn holds(node: &Node, tags: &[&str]) -> bool {
        tags.contains(&node.component.as_str())
            || node
                .children
                .iter()
                .any(|c| matches!(c, Child::Node(n) if holds(n, tags)))
    }
    let aliases = registry
        .aliases()
        .iter()
        .filter(|a| a.component == component);
    let tags: Vec<&str> = iter::once(component)
        .chain(aliases.map(|a| a.tag))
        .collect();
    holds(tree, &tags)
}

/// [`new_call`] with what draws it.
pub(crate) fn made<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    deck: &SampleDeck<'_>,
    (component, design): (&str, &str),
    sample: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
) -> Result<Made<'a>, QueryError> {
    let pinned = Pins::of_files(deck.files);
    let mut pins = Vec::new();
    let contract = match registry.contract(component) {
        Some(newest)
            if pinned.pinned_contract(component).is_none()
                && newest.version > pins::UNPINNED
                && !called(registry, deck.tree, component) =>
        {
            pins.push(LibraryPin {
                key: pins::contract_key(component),
                version: newest.version,
            });
            Some(newest)
        }
        Some(_) => registry.contract_pinned(component, &pinned),
        None => None,
    };
    let version = contract
        .map(|c| c.version)
        .or_else(|| Some(components.contract_of(registry, component)?.version()))
        .ok_or_else(|| QueryError::edit(format!("{component} is no component with a contract")))?;
    let (by, pin) = put_in(
        registry,
        Some(components),
        &pinned,
        component,
        contract,
        version,
        design,
    )?;
    pins.extend(pin.map(|version| LibraryPin {
        key: pins::design_key(component, &by.id()),
        version,
    }));
    let of_design = |e: String| QueryError::edit(format!("{component} {design}: {e}"));
    let (subject, reads) = match (&by, contract) {
        (Drawn::Library(d), Some(contract)) => (
            Subject::of_library(registry, contract, d).map_err(of_design)?,
            None,
        ),
        (Drawn::Library(_), None) => {
            return Err(of_design("a library design of no library contract".into()));
        }
        (Drawn::Deck { tag, id }, _) => {
            let (subject, reads) =
                deck_subject(registry, components, deck.files, tag, id).map_err(of_design)?;
            (subject, Some(reads))
        }
    };
    let mut call = subject.sample_call(sample).map_err(of_design)?;
    show_picture(&mut call, &subject.roles, deck.files);
    lay(&mut call, settings);
    Ok(Made {
        call,
        pins,
        contract,
        by,
        reads,
    })
}

/// Lays `settings` over the props of `call`: one of no value ([`Prop::Null`]) is taken out, so
/// the drawing chooses it.
fn lay(call: &mut Node, settings: &BTreeMap<String, Prop>) {
    for (name, value) in settings {
        match value {
            Prop::Null => call.props.remove(name),
            value => call.props.insert(name.clone(), value.clone()),
        };
    }
}

/// Puts the picture a sample shows, the deck folder's first, in the picture roles `call`
/// states.
pub(crate) fn show_picture(call: &mut Node, roles: &[SampleRole], files: &dyn DocumentFiles) {
    let stated: Vec<&SampleRole> = roles
        .iter()
        .filter(|r| r.kind == RoleKind::Picture && call.props.contains_key(&r.name))
        .collect();
    if stated.is_empty() {
        return;
    }
    if let Some(path) = deck_picture(files) {
        for role in stated {
            call.props
                .insert(role.name.clone(), Prop::String(path.clone()));
        }
    }
}

/// The subject of `design` of the deck folder `tag`, and the files its drawing reads.
fn deck_subject(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    tag: &str,
    design: &str,
) -> Result<(Subject, Files), String> {
    let drawing = components
        .drawing(registry, tag, design)
        .ok_or_else(|| "the deck has no such design".to_string())??;
    let subject = Subject::of_deck(registry, components, &drawing);
    let kit = components
        .get(tag)
        .and_then(|f| f.designs.get(design))
        .and_then(|d| d.kit.as_deref());
    let reads = reads_of(files, tag, kit, &subject, &drawing.drawn);
    Ok((subject, reads))
}

/// The call at `element` of the deck as a swap to `design` of its own component leaves it: the
/// component's tag and the design written, the design settings the new design does not take
/// taken out, and the children its author wrote.
pub(crate) fn swapped<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    deck: &SampleDeck<'a>,
    element: &str,
    (component, design): (&str, &str),
    settings: &BTreeMap<String, Prop>,
) -> Result<Made<'a>, QueryError> {
    let pinned = Pins::of_files(deck.files);
    let callee = callee(registry, Some(components), deck.tree, element, &pinned)?;
    if callee.component != component {
        return Err(QueryError::edit(format!(
            "{element}: <{}> is no call of {component}",
            callee.node.component
        )));
    }
    // The design the call draws through stays at the version it draws at.
    let (by, pin) = match callee.current.id() == design {
        true => (callee.current, None),
        false => put_in(
            registry,
            Some(components),
            &pinned,
            component,
            callee.contract,
            callee.version,
            design,
        )?,
    };
    let reads_of_deck = |by: &Drawn<'_>| match by {
        Drawn::Library(_) => Ok(None),
        Drawn::Deck { tag, id } => deck_subject(registry, components, deck.files, tag, id)
            .map(|(_, reads)| Some(reads))
            .map_err(|e| QueryError::edit(format!("{component} {id}: {e}"))),
    };
    let mut call = callee.node.clone();
    for prop in removed_between(
        registry,
        Some(components),
        &callee.current,
        &by,
        callee.node,
        &pinned,
    ) {
        call.props.remove(&prop);
    }
    call.children = match reads_of_deck(&callee.current)? {
        None => authored_children(registry, callee.node),
        Some(drew) => written_outside(callee.node, &|file| {
            registry.design_module(file).is_some() || drew.contains_key(file)
        }),
    }
    .into();
    call.component = component.to_string();
    call.props.insert(DESIGN_PROP.into(), Prop::String(by.id()));
    lay(&mut call, settings);
    Ok(Made {
        call,
        pins: pin
            .map(|version| LibraryPin {
                key: pins::design_key(component, &by.id()),
                version,
            })
            .into_iter()
            .collect(),
        contract: callee.contract,
        reads: reads_of_deck(&by)?,
        by,
    })
}

impl Made<'_> {
    /// The version of the library design that draws the call; a deck design has none.
    pub(crate) fn version(&self) -> Option<u32> {
        match self.by {
            Drawn::Library(d) => Some(d.version),
            Drawn::Deck { .. } => None,
        }
    }

    /// `call`, this one or one that adds to it, as the deck's evaluation holds it: a call of a
    /// tree design with what its function draws as its children, which the JSX runtime runs
    /// beside no file of the deck but those a deck design's drawing reads; any other call as
    /// it is.
    pub(crate) fn evaluated(&self, registry: &Registry, call: Node) -> Result<Node, QueryError> {
        match (&self.by, self.contract, &self.reads) {
            (Drawn::Library(design), Some(contract), _) => {
                as_drawn(registry, contract, design, call)
            }
            (Drawn::Deck { tag, id }, _, Some(reads)) => evaluated(registry, reads, &call)
                .map_err(|found| QueryError::edit(format!("{tag} {id}: {}", told(&found)))),
            (Drawn::Library(_), None, _) | (Drawn::Deck { .. }, _, None) => Ok(call),
        }
    }
}
