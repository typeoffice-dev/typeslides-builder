//! Moving a deck to a newer version of a library component (`docs/design/deck-inputs.md`,
//! the versions of library components; `docs/design/component-model.md`, 「버전」):
//! `upgrade_edits` writes the edits that pin the component's contract and the designs the
//! deck calls to their new versions and carry every call across what the versions changed,
//! and names the places only the author can fix.
//!
//! An update is one component's, whatever the designs of its calls: a contract's version
//! is shared by every call of the component, so a prop renamed or a value remapped is
//! carried through every call at once, and a prop the new version no longer has is left
//! where it stands and listed, since there is nothing to carry it to.

use crate::ast::SLIDES_LANG;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_registry::{Node, Prop, SourceEdit};
use typeslides_registry::Registry;
use typeslides_registry::contract::files::{ChangesFile, RenameFile, ValueMapFile};
use typeslides_registry::contract::{Changes, ComponentContract, DesignMeta, ValueMap};
use typeslides_registry::pins::{self, Pins};

use crate::ast::config_json::pins_of;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, LibraryPin, Target, lower};

/// One design of the component the deck calls, and the versions the update moves it between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DesignUpgrade {
    pub design: String,
    pub from: u32,
    pub to: u32,
}

/// A place the update cannot carry across by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ManualSite {
    /// The element's path in the evaluated tree.
    pub element: String,
    pub prop: String,
    /// Why the author fixes it: the new version no longer has the prop or renames it to none
    /// of its own, or the call states the prop where a rewrite cannot reach it.
    pub reason: String,
}

/// What moving one component to a newer version comes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ComponentUpgrade {
    pub component: String,
    /// The contract's version the deck pins and the one the update pins.
    pub from: u32,
    pub to: u32,
    /// The designs the deck calls whose pins move.
    pub designs: Vec<DesignUpgrade>,
    /// The pins and the call rewrites, as edits of one request.
    pub edits: Vec<AstEdit>,
    /// The places left to the author.
    pub manual: Vec<ManualSite>,
    /// What each version between changed, `<key>@<version>: <summary>`.
    pub changes: Vec<String>,
}

/// A prop of a call as it moves through the versions: the name it was written under, the
/// name it has now, what it has become, and why the author writes it where no version says.
struct Moving {
    written: String,
    now: String,
    value: Option<serde_json::Value>,
    left: Option<Left>,
}

/// Why a prop is left to the author.
enum Left {
    /// A version has no such prop.
    Removed,
    /// A version gives it a new name that is none of its props.
    Misnamed(String),
}

fn json_of(prop: &Prop) -> Option<serde_json::Value> {
    match prop {
        Prop::Bool(b) => Some(serde_json::Value::Bool(*b)),
        Prop::String(s) => Some(serde_json::Value::String(s.clone())),
        Prop::Number(n) => serde_json::Number::from_f64(*n).map(serde_json::Value::Number),
        _ => None,
    }
}

impl Moving {
    /// Carries the prop across one version.
    fn through(&mut self, step: &Step) {
        if self.left.is_some() {
            return;
        }
        if let Some(fault) = step.misnamed.get(&self.now) {
            self.left = Some(Left::Misnamed(fault.clone()));
            return;
        }
        let changes = &step.changes;
        if let Some(rename) = changes.renames.iter().find(|r| r.from == self.now) {
            self.now.clone_from(&rename.to);
        }
        if changes.removed.contains(&self.now) {
            self.left = Some(Left::Removed);
            return;
        }
        let current = self.value.clone();
        for map in changes.values.iter().filter(|m| m.prop == self.now) {
            if current.as_ref() == Some(&map.from) {
                self.value = Some(map.to.clone());
            }
        }
    }
}

/// `changes` of a compiled record as a package's file states them.
fn written_changes(changes: &Changes) -> ChangesFile {
    let renamed = |(from, to): &(&str, &str)| RenameFile {
        from: (*from).to_string(),
        to: (*to).to_string(),
    };
    let mapped = |map: &ValueMap| {
        Some(ValueMapFile {
            prop: map.prop.to_string(),
            from: serde_json::from_str(map.from).ok()?,
            to: serde_json::from_str(map.to).ok()?,
        })
    };
    ChangesFile {
        summary: changes.summary.to_string(),
        renames: changes.renames.iter().map(renamed).collect(),
        removed: changes.removed.iter().map(ToString::to_string).collect(),
        values: changes.values.iter().filter_map(mapped).collect(),
    }
}

/// A version the calls of a component are carried across.
pub(crate) struct Step {
    pub(crate) version: u32,
    pub(crate) changes: ChangesFile,
    /// The props it renames to none of its own, each with what is wrong with the rename, which
    /// is none of [`changes`](Self::changes).
    pub(crate) misnamed: BTreeMap<String, String>,
}

/// The versions the calls of one component are carried across, with what each changed.
#[derive(Default)]
pub(crate) struct Steps {
    /// The contract's, oldest first.
    pub(crate) contract: Vec<Step>,
    /// Those of each design that moves, oldest first.
    pub(crate) designs: BTreeMap<String, Vec<Step>>,
}

impl Steps {
    /// Writes into `upgrade` the edits that carry each of `calls`, given with its design, across
    /// the versions, and the places they leave to the author.
    pub(crate) fn carry(
        &self,
        files: &Files,
        tree: &Node,
        calls: &[(&Node, &str)],
        upgrade: &mut ComponentUpgrade,
    ) {
        let mut lowered: Vec<SourceEdit> = Vec::new();
        for (node, design) in calls {
            let mut moving: Vec<Moving> = node
                .props
                .iter()
                .filter(|(_, p)| **p != Prop::Null)
                .map(|(name, prop)| Moving {
                    written: name.clone(),
                    now: name.clone(),
                    value: json_of(prop),
                    left: None,
                })
                .collect();
            for m in &mut moving {
                let design = self.designs.get(*design).into_iter().flatten();
                for step in self.contract.iter().chain(design) {
                    m.through(step);
                }
            }
            let element = node.path.to_string();
            let target = Target::Path {
                element: element.clone(),
            };
            for m in moving {
                if let Some(left) = m.left {
                    upgrade.manual.push(ManualSite {
                        element: element.clone(),
                        prop: m.written,
                        reason: match left {
                            Left::Removed => format!(
                                "version {} of {} has no prop {}",
                                upgrade.to, upgrade.component, m.now
                            ),
                            Left::Misnamed(fault) => fault,
                        },
                    });
                    continue;
                }
                let mut edits = Vec::new();
                if m.now != m.written {
                    edits.push(AstEdit::RenameProp {
                        target: target.clone(),
                        from: m.written.clone(),
                        to: m.now.clone(),
                    });
                }
                let before = node.props.get(&m.written).and_then(json_of);
                if let Some(value) = m.value.as_ref().filter(|v| before.as_ref() != Some(*v)) {
                    edits.push(AstEdit::SetValue {
                        target: target.clone(),
                        path: vec![m.written.clone()],
                        value: value.to_string(),
                    });
                }
                for edit in edits {
                    match lower(&SLIDES_LANG, files, Some(tree), std::slice::from_ref(&edit)) {
                        Ok(source) => {
                            if source.iter().any(|s| !lowered.contains(s)) {
                                lowered.extend(source);
                                upgrade.edits.push(edit);
                            }
                        }
                        Err(e) => upgrade.manual.push(ManualSite {
                            element: element.clone(),
                            prop: m.written.clone(),
                            reason: e.to_string(),
                        }),
                    }
                }
            }
        }
    }
}

/// Every call of `component` (its tag or an alias of it) in `node`'s tree, in tree order.
fn calls<'t>(registry: &Registry, node: &'t Node, component: &str, out: &mut Vec<&'t Node>) {
    if registry
        .contract_of_tag(&node.component)
        .is_some_and(|c| c.id == component)
    {
        out.push(node);
    }
    for child in &node.children {
        if let typecore_registry::Child::Node(n) = child {
            calls(registry, n, component, out);
        }
    }
}

/// The versions of a library record after `from` up to and including `to`, with their
/// `changes`, which were checked when the library was built.
fn steps(from: u32, to: u32, changes: impl Fn(u32) -> Option<Changes>) -> Vec<Step> {
    let step = |version| {
        Some(Step {
            version,
            changes: written_changes(&changes(version)?),
            misnamed: BTreeMap::new(),
        })
    };
    (from + 1..=to).filter_map(step).collect()
}

/// The edits that move `component` in the deck whose files are `files` and evaluated tree
/// `tree` to contract version `to` (the newest when none), with the designs its calls name
/// moved to the newest version each takes at that contract. A deck already at `to` gets an
/// upgrade with no edits.
pub fn upgrade_edits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    component: &str,
    to: Option<u32>,
) -> Result<ComponentUpgrade, QueryError> {
    let contract: &'static ComponentContract = registry.contract(component).ok_or_else(|| {
        QueryError::edit(format!("{component} is no library component to update"))
    })?;
    let pins = pins_of(files);
    if matches!(pins.get(component), Some(pins::Pin::Team { .. })) {
        return Err(QueryError::edit(format!(
            "{component} is a team component: its new version is a file of the team library, which the builder does not read"
        )));
    }
    let from = pins.contract(component);
    let target = to.unwrap_or(contract.version);
    if target < from || target > contract.version {
        return Err(QueryError::edit(format!(
            "{component} has versions 1 to {}, and the deck pins {from}: it cannot move to {target}",
            contract.version
        )));
    }
    let mut call_nodes = Vec::new();
    calls(registry, tree, component, &mut call_nodes);
    let used: BTreeSet<&'static str> = call_nodes
        .iter()
        .filter_map(|n| registry.call_design_with(n, &pins))
        .map(|(_, d)| d.id)
        .collect();
    let mut upgrade = ComponentUpgrade {
        component: component.to_string(),
        from,
        to: target,
        designs: Vec::new(),
        edits: Vec::new(),
        manual: Vec::new(),
        changes: Vec::new(),
    };
    let mut steps_of = Steps {
        contract: steps(from, target, |v| {
            registry.contract_version(component, v)?.changes
        }),
        ..Steps::default()
    };
    for step in &steps_of.contract {
        let summary = &step.changes.summary;
        upgrade
            .changes
            .push(format!("{component}@{}: {summary}", step.version));
    }
    // Each used design moves to the newest version that takes the contract it moves to.
    for id in &used {
        let at = pins.design(component, id);
        let newest = (at + 1..=registry.design(component, id).map_or(at, |d| d.version))
            .rev()
            .find(|v| {
                registry
                    .design_version(component, id, *v)
                    .is_some_and(|d: &DesignMeta| d.requires_contract <= target)
            })
            .unwrap_or(at);
        if newest != at {
            upgrade.designs.push(DesignUpgrade {
                design: (*id).to_string(),
                from: at,
                to: newest,
            });
            let taken = steps(at, newest, |v| {
                registry.design_version(component, id, v)?.changes
            });
            for step in &taken {
                let summary = &step.changes.summary;
                upgrade
                    .changes
                    .push(format!("{component}/{id}@{}: {summary}", step.version));
            }
            steps_of.designs.insert((*id).to_string(), taken);
        }
    }
    let mut moved = Vec::new();
    if target != from {
        moved.push(LibraryPin {
            key: pins::contract_key(component),
            version: target,
        });
    }
    moved.extend(upgrade.designs.iter().map(|d| LibraryPin {
        key: pins::design_key(component, &d.design),
        version: d.to,
    }));
    if !moved.is_empty() {
        upgrade.edits.push(AstEdit::SetLibraryPins { pins: moved });
    }
    let design_of = |node: &Node| {
        let chosen = registry.call_design_with(node, &pins);
        chosen.map_or(contract.default_design, |(_, design)| design.id)
    };
    let call_nodes: Vec<(&Node, &str)> = call_nodes
        .into_iter()
        .map(|node| (node, design_of(node)))
        .collect();
    steps_of.carry(files, tree, &call_nodes, &mut upgrade);
    Ok(upgrade)
}

/// The library components `tree` calls that have a version newer than `pins`, in the order
/// of their first calls.
pub fn updatable_components(registry: &Registry, tree: &Node, pins: &Pins) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(registry: &Registry, node: &Node, pins: &Pins, out: &mut Vec<String>) {
        if let Some(contract) = registry.contract_of_tag(&node.component) {
            let behind = contract.version > pins.contract(contract.id)
                || registry
                    .designs(contract.id)
                    .iter()
                    .any(|d| d.version > pins.design(contract.id, d.id));
            if behind && !out.iter().any(|c| c == contract.id) {
                out.push(contract.id.to_string());
            }
        }
        for child in &node.children {
            if let typecore_registry::Child::Node(n) = child {
                walk(registry, n, pins, out);
            }
        }
    }
    walk(registry, tree, pins, &mut out);
    out
}
