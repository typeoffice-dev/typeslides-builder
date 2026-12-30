//! Which placeholder each role of a slide-pattern design fills (`docs/design/component-model.md`,
//! slide patterns): the contract names the placeholder types its designs fill
//! (`placeholders.fills`) and no role among them, so the pairing is read from the design's
//! tree. The design is drawn for a sample call whose every role holds a text of its own, and a
//! role fills the first placeholder element that holds one of those texts.
//!
//! One reading serves every pattern: [`pair`] takes the subject of the design (its roles, from
//! the library's records or a deck's files) and how the design is drawn. A library design's
//! pairing is a function of the contract version and the design version, so it is read once per
//! design for the life of the process. A deck design's pairing is a function of the files its
//! drawing reads, so it is read once per identity of those files: an edit of another file, a
//! slide among them, neither reads nor invalidates it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use sha2::{Digest, Sha256};
use typecore_author::resolve_import;
use typecore_doc::Files;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::index;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ComponentContract, DeckComponents, DesignMeta, Drawn, FOLDER, INDEX, RoleKind, SampleRole,
    SampleSpec, Subject, filled_placeholder,
};
use typeslides_registry::kits::KITS;

use crate::deck_designs::evaluated;
use crate::patterns::draw_call;

/// A placeholder a design fills: its `type`, and its `idx` where the design states one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DesignPlaceholder {
    pub kind: String,
    pub idx: Option<i64>,
}

/// The placeholder each role of a design fills, by role name; a role drawn in the body area, or
/// in no placeholder, has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RolePlaceholders(Vec<(String, DesignPlaceholder)>);

impl RolePlaceholders {
    pub(crate) fn of(&self, role: &str) -> Option<&DesignPlaceholder> {
        self.0.iter().find(|(r, _)| r == role).map(|(_, p)| p)
    }

    /// The distinct placeholders, in the order the roles first fill them.
    pub(crate) fn placeholders(&self) -> Vec<&DesignPlaceholder> {
        let mut out: Vec<&DesignPlaceholder> = Vec::new();
        for (_, p) in &self.0 {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    #[cfg(test)]
    pub(crate) fn new(pairs: &[(&str, &str, Option<i64>)]) -> Self {
        RolePlaceholders(
            pairs
                .iter()
                .map(|(role, kind, idx)| {
                    (
                        (*role).to_string(),
                        DesignPlaceholder {
                            kind: (*kind).to_string(),
                            idx: *idx,
                        },
                    )
                })
                .collect(),
        )
    }
}

/// What a pairing is kept by: a library design by its contract and design versions, a deck
/// design by the identity of every file its drawing reads.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Library(&'static str, u32, &'static str, u32),
    Deck(String, String, [u8; 32]),
}

/// More deck pairings than this are dropped, all at once: a deck's patterns are few, and the
/// next lookup reads again what it asks for.
const MOST_DECK_PAIRINGS: usize = 256;

static PAIRINGS: Mutex<BTreeMap<Key, Arc<RolePlaceholders>>> = Mutex::new(BTreeMap::new());
static READ: AtomicUsize = AtomicUsize::new(0);

/// How many pairings have been read from a design's drawing in this process.
pub fn pairings_read() -> usize {
    READ.load(Ordering::Relaxed)
}

fn kept(key: &Key) -> Option<Arc<RolePlaceholders>> {
    PAIRINGS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(key)
        .map(Arc::clone)
}

fn keep(key: Key, pairs: &Arc<RolePlaceholders>) {
    let mut held = PAIRINGS.lock().unwrap_or_else(PoisonError::into_inner);
    if matches!(key, Key::Deck(..)) {
        let decks = held.keys().filter(|k| matches!(k, Key::Deck(..))).count();
        if decks >= MOST_DECK_PAIRINGS {
            held.retain(|k, _| matches!(k, Key::Library(..)));
        }
    }
    held.insert(key, Arc::clone(pairs));
}

/// The placeholder each role of `design` of the slide pattern `contract` fills. A design the
/// registry does not hold has no drawing to read and pairs no role.
pub(crate) fn role_placeholders(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
) -> Result<Arc<RolePlaceholders>, String> {
    if registry.design(contract.id, design.id).is_none() {
        return Ok(Arc::default());
    }
    let key = Key::Library(contract.id, contract.version, design.id, design.version);
    if let Some(found) = kept(&key) {
        return Ok(found);
    }
    let subject = Subject::of_library(registry, contract, design)?;
    let read = Arc::new(pair(&subject, &|call| {
        draw_call(registry, contract, design, call)
    })?);
    keep(key, &read);
    Ok(read)
}

/// The placeholder each role of `design` of the deck's slide pattern `tag` fills, read from
/// the design's tree drawn beside the deck's files that drawing reads. A design that does not
/// draw pairs no role, and is not drawn again until a file it reads changes.
pub(crate) fn deck_role_placeholders(
    registry: &Registry,
    deck: &DeckComponents,
    files: &dyn DocumentFiles,
    tag: &str,
    design: &str,
) -> Arc<RolePlaceholders> {
    let Some(Ok(drawing)) = deck.drawing(registry, tag, design) else {
        return Arc::default();
    };
    let subject = Subject::of_deck(registry, deck, &drawing);
    let kit = deck
        .get(tag)
        .and_then(|f| f.designs.get(design))
        .and_then(|d| d.kit.as_deref());
    let reads = reads_of(files, tag, kit, &subject, &drawing.drawn);
    let key = Key::Deck(tag.to_string(), design.to_string(), identity(&reads));
    if let Some(found) = kept(&key) {
        return found;
    }
    let read = Arc::new(
        pair(&subject, &|call| {
            let drawn = evaluated(registry, &reads, call).map_err(|found| {
                found
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
            let mut out = Node::new("Drawn");
            // A values design over a library design draws through the registry's expansion
            // of the library design, which the JSX runtime leaves to the build.
            match deck.library_call(registry, &drawn, design) {
                Some(call) => {
                    let expanded = registry.expand(&call).map_err(|d| d.to_string())?;
                    out.children = vec![Child::from(expanded)].into();
                }
                None => out.children = drawn.children,
            }
            Ok(out)
        })
        .unwrap_or_default(),
    );
    keep(key, &read);
    read
}

/// The files the drawing of a deck design reads: the folders of the component and of the
/// components its roles accept (with the copy of the kit `kit` holds of them, for a kit
/// design), the components' index, and every module those import, at any depth. A slide, or a
/// module of another component, is not among them, so an error in one does not stop the drawing
/// and an edit of one does not move the identity.
pub(crate) fn reads_of(
    files: &dyn DocumentFiles,
    tag: &str,
    kit: Option<&str>,
    subject: &Subject,
    drawn: &Drawn<'_>,
) -> Files {
    let mut folders: BTreeSet<String> = subject.accepted.keys().cloned().collect();
    folders.insert(tag.to_string());
    let in_folder = |path: &str| {
        let named = |rest: &str| {
            rest.split_once('/')
                .is_some_and(|(name, _)| folders.contains(name))
        };
        let own = path
            .strip_prefix(FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(named);
        let kit_copy = kit.is_some_and(|kit| {
            ["components", "patterns"].iter().any(|part| {
                path.strip_prefix(&format!("{KITS}/{kit}/{part}/"))
                    .is_some_and(named)
            })
        });
        own || kit_copy
    };
    let folder = format!("{FOLDER}/");
    let kits = format!("{KITS}/");
    let mut pending: Vec<String> = files
        .paths_under(&folder)
        .chain(files.paths_under(&kits))
        .filter(|p| in_folder(p) || *p == INDEX)
        .map(str::to_string)
        .collect();
    if let Drawn::Tree { module } = drawn {
        pending.push((*module).to_string());
    }
    with_imports(files, pending)
}

/// The files at `pending` and every module of the document those import, at any depth.
pub(crate) fn with_imports(files: &dyn DocumentFiles, mut pending: Vec<String>) -> Files {
    let mut out = Files::new();
    while let Some(path) = pending.pop() {
        if out.contains_key(&path) {
            continue;
        }
        let Ok(bytes) = files.read(&path) else {
            continue;
        };
        if let Ok(text) = std::str::from_utf8(&bytes)
            && let Ok(found) = index(&path, text)
        {
            pending.extend(found.imports.iter().filter_map(|i| {
                resolve_import(&path, &i.specifier, |candidate| files.contains(candidate))
            }));
        }
        out.insert(path, bytes.to_vec());
    }
    out
}

/// The SHA-256 of the path and identity of every file in `reads`.
pub(crate) fn identity(reads: &Files) -> [u8; 32] {
    let mut hash = Sha256::new();
    for path in reads.paths() {
        hash.update(path.as_bytes());
        if let Ok(id) = reads.id(path) {
            hash.update(id.0);
        }
    }
    hash.finalize().into()
}

/// The text paths of the roles `roles` stand under `path`: a list of plain values is read at its
/// own path, a list of named roles at `<path>-<role>`.
fn text_paths(
    roles: &[SampleRole],
    path: &dyn Fn(&str) -> String,
    out: &mut BTreeMap<String, String>,
) {
    for role in roles {
        let here = path(&role.name);
        match role.kind {
            RoleKind::Text => {
                out.insert(here.clone(), format!("sgrole<{here}>"));
            }
            RoleKind::List => {
                let nested = |name: &str| {
                    if name.is_empty() {
                        here.clone()
                    } else {
                        format!("{here}-{name}")
                    }
                };
                text_paths(&role.items, &nested, out);
            }
            _ => {}
        }
    }
}

/// The pairing of the design `subject` describes: `draw` gives what the design draws for a call
/// of it.
fn pair(
    subject: &Subject,
    draw: &dyn Fn(&Node) -> Result<Node, String>,
) -> Result<RolePlaceholders, String> {
    READ.fetch_add(1, Ordering::Relaxed);
    let mut texts = BTreeMap::new();
    text_paths(&subject.roles, &|name| name.to_string(), &mut texts);
    let spec = SampleSpec {
        texts,
        ..SampleSpec::default()
    };
    let call = subject.sample_call(&spec)?;
    let drawn = draw(&call)?;
    let mut held = Vec::new();
    held_by_placeholders(&drawn, &mut held);
    let mut out = Vec::new();
    for role in &subject.roles {
        let mut atoms = Vec::new();
        if role.children {
            call.children
                .iter()
                .for_each(|c| child_atoms(c, &mut atoms));
        } else if let Some(value) = call.props.get(&role.name) {
            prop_atoms(value, &mut atoms);
        }
        atoms.retain(|a| is_sampled(a));
        if let Some((placeholder, _)) = held.iter().find(|(_, inside)| {
            inside
                .iter()
                .any(|s| atoms.iter().any(|a| s.contains(a.as_str())))
        }) {
            out.push((role.name.clone(), placeholder.clone()));
        }
    }
    Ok(RolePlaceholders(out))
}

/// The strings an element holds, as each placeholder element in `node` (in document order)
/// holds them.
fn held_by_placeholders(node: &Node, out: &mut Vec<(DesignPlaceholder, Vec<String>)>) {
    if let Some(stated) = filled_placeholder(node) {
        let mut strings = Vec::new();
        node_atoms(node, &mut strings);
        let placeholder = DesignPlaceholder {
            kind: stated.type_name().to_string(),
            idx: stated.idx,
        };
        out.push((placeholder, strings));
    }
    for c in &node.children {
        if let Child::Node(n) = c {
            held_by_placeholders(n, out);
        }
    }
}

fn node_atoms(node: &Node, out: &mut Vec<String>) {
    node.props.values().for_each(|p| prop_atoms(p, out));
    node.children.iter().for_each(|c| child_atoms(c, out));
}

fn child_atoms(child: &Child, out: &mut Vec<String>) {
    match child {
        Child::Text(t) => out.push(t.clone()),
        Child::Node(n) => node_atoms(n, out),
    }
}

/// The strings a prop value holds.
fn prop_atoms(prop: &Prop, out: &mut Vec<String>) {
    match prop {
        Prop::String(s) => out.push(s.clone()),
        Prop::List(items) => items.iter().for_each(|p| prop_atoms(p, out)),
        Prop::Object(fields) => fields.values().for_each(|p| prop_atoms(p, out)),
        Prop::Null | Prop::Bool(_) | Prop::Number(_) => {}
    }
}

/// Whether a string is one the sample puts in a role: a text of its own (`sgrole<role>`) or a
/// marker for a role that holds no text (`sgmark<n>x`). Any other string a role holds (a state,
/// a color) can also stand in the tree for another reason.
fn is_sampled(s: &str) -> bool {
    s.starts_with("sgrole<") || s.starts_with("sgmark")
}

#[cfg(test)]
mod tests {
    use typeslides_registry::contract::Level;

    use super::*;

    fn pairs_of(id: &str, design: &str) -> Arc<RolePlaceholders> {
        let registry = Registry::shared();
        let contract = registry.contract(id).expect("the pattern");
        let design = registry.design(id, design).expect("the design");
        role_placeholders(registry, contract, design).expect("the design draws")
    }

    fn fills(pairs: &RolePlaceholders, role: &str) -> Option<(String, Option<i64>)> {
        pairs.of(role).map(|p| (p.kind.clone(), p.idx))
    }

    #[test]
    fn the_design_tree_says_which_placeholder_a_role_fills() {
        let two = pairs_of("TwoOptions", "columns");
        assert_eq!(fills(&two, "title"), Some(("title".into(), None)));
        assert_eq!(fills(&two, "left"), Some(("body".into(), Some(1))));
        assert_eq!(fills(&two, "right"), Some(("body".into(), Some(2))));
        let cover = pairs_of("Cover", "centered");
        assert_eq!(fills(&cover, "title"), Some(("ctrTitle".into(), None)));
        assert_eq!(
            fills(&cover, "subtitle"),
            Some(("subTitle".into(), Some(1)))
        );
        // A text role the design writes into a content placeholder, and a picture role the
        // design writes into a picture placeholder (the role `picture` has no heuristic name).
        let section = pairs_of("SectionBreak", "heading");
        assert_eq!(fills(&section, "subtitle"), Some(("body".into(), Some(1))));
        let side = pairs_of("PictureCaption", "side");
        assert_eq!(fills(&side, "picture"), Some(("pic".into(), Some(1))));
        // A role the design draws in its body area fills no placeholder.
        let kpi = pairs_of("KpiRow", "tiles");
        assert_eq!(fills(&kpi, "metrics"), None);
        assert_eq!(fills(&kpi, "title"), Some(("title".into(), None)));
    }

    /// The pairing is the contract's `placeholders.fills` told by role: every design of every
    /// slide pattern draws, and the placeholders its roles fill are among the types the contract
    /// names, each as often as it names them.
    #[test]
    fn every_library_design_pairs_roles_with_the_placeholders_its_contract_names() {
        let registry = Registry::shared();
        let mut checked = 0;
        for contract in registry.contracts().filter(|c| c.level == Level::Slide) {
            for design in registry.designs(contract.id) {
                let pairs = role_placeholders(registry, contract, design)
                    .unwrap_or_else(|e| panic!("{} {}: {e}", contract.id, design.id));
                let mut named: Vec<String> = contract
                    .placeholders
                    .map(|p| p.fills.iter().map(|t| t.to_string()).collect())
                    .unwrap_or_default();
                for p in pairs.placeholders() {
                    let kind = match p.kind.as_str() {
                        "obj" => "body",
                        k => k,
                    };
                    let at = named
                        .iter()
                        .position(|n| n == kind || (n == "obj" && kind == "body"));
                    assert!(
                        at.is_some(),
                        "{} {} fills {kind}, which its contract does not name: {named:?}",
                        contract.id,
                        design.id
                    );
                    named.swap_remove(at.unwrap_or_default());
                }
                checked += 1;
            }
        }
        assert!(checked >= 20, "{checked} designs");
    }

    #[test]
    fn a_design_the_registry_does_not_hold_pairs_no_role() {
        let registry = Registry::shared();
        let contract = registry.contract("TwoOptions").expect("the pattern");
        let mut design = *registry
            .design("TwoOptions", "columns")
            .expect("the design");
        design.id = "not-held";
        let pairs = role_placeholders(registry, contract, &design).expect("no drawing, no pairs");
        assert_eq!(*pairs, RolePlaceholders::default());
    }
}
