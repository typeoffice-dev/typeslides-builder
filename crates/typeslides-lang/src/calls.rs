//! A call a gallery puts into a deck (`docs/design/component-model.md`, live editing path and
//! versions): [`new_call`] gives the call an author would write of a design, with the content and
//! the settings a new block starts from, and [`swapped`] a call of the deck as a swap to
//! another design or another component leaves it, each with the library versions the edit that
//! writes it pins. A preview draws the call an edit writes, because both take it from here.

use std::collections::BTreeMap;
use std::iter;

use typecore_doc::{Built, Files};
use typecore_lang::QueryError;
use typecore_lang::ast::LibraryPin;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::Diagnostic;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, ContractRef, DESIGN_PROP, DeckComponents, Drawn as DeckDrawn, Facets,
    RoleKind, SampleRole, SampleSpec, Subject, facets,
};
use typeslides_registry::pins::{self, CONFIG, Pins};

use crate::ast::config_json::pinned;
use crate::beside::Beside;
use crate::build_diff::BuildSources;
use crate::component_swap::carried_call;
use crate::deck_designs::{deck_drawn, evaluated};
use crate::designs::{Callee, Drawn, callee, put_in, removed_between};
use crate::frames::{Fills, boxed, in_the_corner, nodes, preview_frame};
use crate::pattern_roles::{reads_of, with_imports};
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
fn pinned_config(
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

/// The deck's `files` with `pins` laid in its config: what a call builds from before the edit that
/// pins them.
pub(crate) fn pinned_beside<'f>(
    files: &'f dyn DocumentFiles,
    pins: &[LibraryPin],
) -> Result<Beside<'f>, QueryError> {
    let config = pinned_config(files, pins)?;
    let own = config.map(|(path, text)| (path.to_string(), text.into_bytes()));
    Ok(Beside::new(files, own.into_iter().collect()))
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

/// A call built alone in the corner of a stage ([`Made::built_in_the_corner`]).
pub(crate) struct Cornered {
    pub(crate) built: Built,
    /// Whether what draws the call placed it, where the call says or at a place of its own. A call
    /// nothing placed was built in a box that stands in the corner.
    pub(crate) by_itself: bool,
}

/// Whether a function of the deck, a tree design's, draws the calls drawn by `by`. A design of
/// the deck that gives values to a design of the library is drawn as that one is.
pub(crate) fn drawn_by_the_deck(
    registry: &Registry,
    components: &DeckComponents,
    by: &Drawn<'_>,
) -> bool {
    let Drawn::Deck { tag, id } = by else {
        return false;
    };
    let drawing = components.drawing(registry, tag, id).and_then(Result::ok);
    drawing.is_some_and(|drawing| drawing.record.is_some())
}

/// A call of the deck as a swap leaves it.
pub(crate) struct Swapped<'a> {
    pub(crate) made: Made<'a>,
    /// How the call fills the box its block stands in.
    pub(crate) fills: Fills,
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
    if components.drawing(registry, component, design).is_some() {
        let (subject, drawn) = deck_sample(registry, components, files, component, design)?;
        return Ok(subject.facets(&drawn));
    }
    let of_design = |e: String| QueryError::edit(format!("{component} {design}: {e}"));
    let (Some(contract), Some(design)) = (
        registry.contract(component),
        registry.design(component, design),
    ) else {
        return Err(of_design("no such design".to_string()));
    };
    let drawn = drawn(registry, contract, design).map_err(of_design)?;
    Ok(facets(contract, design, &drawn))
}

/// The subject of `design` of the deck folder `component`, and what the design draws for its
/// full sample beside the deck's files.
pub(crate) fn deck_sample(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    component: &str,
    design: &str,
) -> Result<(Subject, Node), QueryError> {
    let of_design = |e: String| QueryError::edit(format!("{component} {design}: {e}"));
    let (subject, reads) =
        deck_subject(registry, components, files, component, design).map_err(of_design)?;
    let call = subject
        .sample_call(&SampleSpec::default())
        .map_err(of_design)?;
    let call = evaluated(registry, &reads, &call).map_err(|found| of_design(told(&found)))?;
    let drawn = deck_drawn(registry, components, call, design).map_err(of_design)?;
    Ok((subject, drawn))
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

/// The contract a call of `component` that an edit puts into the deck is built by, and the pin
/// the edit writes with it: the deck's own contract, or the library's at the version `pinned`
/// pins it to. Where the deck pins none and `tree`, the deck evaluated, holds no call of the
/// component, which would change with the pin, it is the library's newest version, pinned.
/// `None` for a component with no contract.
pub(crate) fn contract_entering<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    pinned: &Pins,
    tree: &Node,
    component: &str,
) -> Option<(ContractRef<'a>, Option<LibraryPin>)> {
    let Some(newest) = registry.contract(component) else {
        return Some((components.contract_of(registry, component)?, None));
    };
    let (contract, pin) = library_entering(registry, pinned, tree, newest);
    Some((ContractRef::Library(contract), pin))
}

/// [`contract_entering`] for the component of the library whose newest contract is `newest`.
pub(crate) fn library_entering(
    registry: &Registry,
    pinned: &Pins,
    tree: &Node,
    newest: &'static ComponentContract,
) -> (&'static ComponentContract, Option<LibraryPin>) {
    if pinned.pinned_contract(newest.id).is_none()
        && newest.version > pins::UNPINNED
        && !called(registry, tree, newest.id)
    {
        let pin = LibraryPin {
            key: pins::contract_key(newest.id),
            version: newest.version,
        };
        return (newest, Some(pin));
    }
    let held = registry.contract_pinned(newest.id, pinned);
    (held.unwrap_or(newest), None)
}

/// What a new call of a design is made from.
pub(crate) struct Entering<'a> {
    /// The library contract the component has, at the version the call builds at.
    contract: Option<&'static ComponentContract>,
    by: Drawn<'a>,
    /// The library versions the edit that writes the call pins.
    pub(crate) pins: Vec<LibraryPin>,
}

/// What a call of `design` of `component` that an edit writes into `deck` is made from: the
/// contract it builds by ([`contract_entering`]) and the design as the edit puts it in
/// ([`put_in`]).
pub(crate) fn entering<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    deck: &SampleDeck<'_>,
    component: &str,
    design: &str,
) -> Result<Entering<'a>, QueryError> {
    let pinned = Pins::of_files(deck.files);
    let (contract, pin) = contract_entering(registry, components, &pinned, deck.tree, component)
        .ok_or_else(|| QueryError::edit(format!("{component} is no component with a contract")))?;
    let (version, contract) = (contract.version(), contract.library());
    let (by, brought) = put_in(
        registry,
        Some(components),
        &pinned,
        deck,
        (component, contract, version),
        design,
    )?;
    Ok(Entering {
        contract,
        by,
        pins: pin.into_iter().chain(brought).collect(),
    })
}

/// The versions the edit that writes a new call of `design` of the library component
/// `component` into the deck `src` pins.
pub(crate) fn library_pins(
    registry: &Registry,
    src: &BuildSources<'_>,
    (component, design): (&str, &str),
) -> Result<Vec<LibraryPin>, QueryError> {
    let components = DeckComponents::of_files(registry, src.files);
    let deck = SampleDeck {
        files: src.files,
        tree: src.tree,
        fonts: None,
    };
    Ok(entering(registry, &components, &deck, component, design)?.pins)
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
    let Entering { contract, by, pins } = entering(registry, components, deck, component, design)?;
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

/// The files the drawing of a deck design of `component` reads; `None` for a design of the
/// library, which reads none of the deck's.
fn reads_of_design(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    component: &str,
    by: &Drawn<'_>,
) -> Result<Option<Files>, QueryError> {
    match by {
        Drawn::Library(_) => Ok(None),
        Drawn::Deck { tag, id } => deck_subject(registry, components, files, tag, id)
            .map(|(_, reads)| Some(reads))
            .map_err(|e| QueryError::edit(format!("{component} {id}: {e}"))),
    }
}

/// The children the author of the call `callee` wrote in it, told apart from what its design
/// drew among them. For a tree design of the deck they are told by the modules it draws in, its
/// own and those that imports, which are all this reads.
pub(crate) fn authored(
    registry: &Registry,
    components: &DeckComponents,
    files: &dyn DocumentFiles,
    callee: &Callee<'_>,
) -> Result<Vec<Child>, QueryError> {
    let Drawn::Deck { tag, id } = &callee.current else {
        return Ok(authored_children(registry, callee.node));
    };
    let drawing = components
        .drawing(registry, tag, id)
        .unwrap_or_else(|| Err("the deck has no such design".to_string()))
        .map_err(|e| QueryError::edit(format!("{} {id}: {e}", callee.component)))?;
    let modules = match drawing.drawn {
        DeckDrawn::Tree { module } => with_imports(files, vec![module.to_string()]),
        DeckDrawn::Library { .. } => Files::new(),
    };
    Ok(written_outside(callee.node, &|file| {
        registry.design_module(file).is_some() || modules.contains_key(file)
    }))
}

/// The call at `element` of the deck as a swap to `design` of `component` leaves it, with the
/// children its author wrote and `settings` laid over it. A call of another component is what
/// the role mapping of the call's own carries ([`carried_call`]).
pub(crate) fn swapped<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    deck: &SampleDeck<'a>,
    element: &str,
    (component, design): (&str, &str),
    settings: &BTreeMap<String, Prop>,
) -> Result<Swapped<'a>, QueryError> {
    let pins = Pins::of_files(deck.files);
    let callee = callee(registry, Some(components), deck.tree, element, &pins)?;
    let children = authored(registry, components, deck.files, &callee)?;
    let mut out = if callee.component == component {
        Swapped {
            made: redesigned(registry, components, deck, &pins, &callee, design)?,
            fills: Fills::BOX,
        }
    } else {
        let to = (component, design);
        carried_call(registry, components, deck, &pins, callee, &children, to)?
    };
    out.made.call.children = children.into();
    lay(&mut out.made.call, settings);
    Ok(out)
}

/// The call `callee` drawn through `design` of its own component: the component's tag and the
/// design written, the design settings the new design does not take taken out.
fn redesigned<'a>(
    registry: &Registry,
    components: &'a DeckComponents,
    deck: &SampleDeck<'a>,
    pins: &Pins,
    callee: &Callee<'a>,
    design: &str,
) -> Result<Made<'a>, QueryError> {
    let own = Some(components);
    // The design the call draws through stays at the version it draws at.
    let (by, brought) = match callee.current.id() == design {
        true => (callee.current, Vec::new()),
        false => put_in(registry, own, pins, deck, callee.judged(), design)?,
    };
    let mut call = callee.node.clone();
    for prop in removed_between(registry, own, &callee.current, &by, callee.node, pins) {
        call.props.remove(&prop);
    }
    call.component = callee.component.clone();
    call.props.insert(DESIGN_PROP.into(), Prop::String(by.id()));
    Made::drawn_by(
        registry,
        components,
        deck.files,
        call,
        brought,
        callee.contract,
        by,
    )
}

impl<'a> Made<'a> {
    /// `call`, which names its component by the component's own tag, drawn through `by`, with
    /// the files that drawing reads.
    pub(crate) fn drawn_by(
        registry: &Registry,
        components: &DeckComponents,
        files: &dyn DocumentFiles,
        call: Node,
        pins: Vec<LibraryPin>,
        contract: Option<&'static ComponentContract>,
        by: Drawn<'a>,
    ) -> Result<Made<'a>, QueryError> {
        Ok(Made {
            reads: reads_of_design(registry, components, files, &call.component, &by)?,
            call,
            pins,
            contract,
            by,
        })
    }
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

    /// The call in the corner of a stage of the slide size `slide` ([`in_the_corner`]), built by
    /// `build` on a slide that holds nothing else: what a gallery's tile shows, and what a new
    /// block is measured by.
    ///
    /// The call is placed before it is drawn: the function of a design of the deck is handed the
    /// place among its props and writes it on what it draws, where the build gives it to the one
    /// root of a design of the library. A function may read the `frame` of its call and nothing
    /// else of its place. What it draws stands nowhere here, and is built once more in a box that
    /// stands in the corner ([`boxed`]).
    pub(crate) fn built_in_the_corner(
        &self,
        registry: &Registry,
        components: &DeckComponents,
        slide: (f64, f64),
        build: &mut dyn FnMut(Node) -> Result<Built, QueryError>,
    ) -> Result<Cornered, QueryError> {
        let call = self.evaluated(registry, in_the_corner(self.call.clone(), slide))?;
        let boxed = (drawn_by_the_deck(registry, components, &self.by)
            && nodes(&call).next().is_some())
        .then(|| boxed(call.clone()));
        let built = build(call)?;
        match boxed.filter(|_| preview_frame(&built).is_none()) {
            Some(boxed) => Ok(Cornered {
                built: build(boxed)?,
                by_itself: false,
            }),
            None => Ok(Cornered {
                built,
                by_itself: true,
            }),
        }
    }
}
