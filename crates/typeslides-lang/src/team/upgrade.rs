//! Moving a deck to a newer version of a team component (`docs/design/component-model.md`,
//! versions): the deck's copy written over with the files of the version, its pins moved with
//! them, and every call carried across what the versions changed, as a library component's are
//! ([`upgrade_edits`](crate::upgrade_edits)).
//!
//! The folder of the team library is the caller's to know and to read; nothing here asks for a
//! file outside the two it is given.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_registry::{Child, Node, Prop, SourceEdit};
use typeslides_registry::contract::FOLDER;
use typeslides_registry::contract::files::{ChangesFile, ContractFile, DesignFile};
use typeslides_registry::pins::{self, Pin, Pins};

use super::{json, team_components, team_copy_edits};
use crate::ast::config_json::pins_of;
use crate::upgrade::{ComponentUpgrade, DesignUpgrade, Steps};

/// A version a team component moves across.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TeamStep {
    /// The design whose version it is; none for the contract's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    pub version: u32,
    /// What it changed, as who raised it wrote.
    pub changes: ChangesFile,
}

/// What moving a team component to a newer version comes to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TeamUpgrade {
    /// The versions it moves between, the rewrites of its calls and the places left to the
    /// author. The pins move with the deck's copy ([`copy`](Self::copy)), not with these edits.
    pub upgrade: ComponentUpgrade,
    /// The versions between, the contract's first and each design's after them, oldest first.
    pub steps: Vec<TeamStep>,
    /// The deck's files at the new version, with its pins.
    pub copy: Vec<SourceEdit>,
}

/// The version of its contract the deck whose pins are `pins` takes `component` at from the team
/// library `library`; none for a component from elsewhere.
fn taken_at(pins: &Pins, component: &str, library: &str) -> Option<u32> {
    match pins.get(&pins::contract_key(component))? {
        Pin::Team { team, version } if team == library => Some(*version),
        _ => None,
    }
}

/// Every call of the document component `component` in `node`'s tree, in tree order.
fn calls<'t>(node: &'t Node, component: &str, out: &mut Vec<&'t Node>) {
    if node.component == component {
        out.push(node);
    }
    for child in &node.children {
        if let Child::Node(child) = child {
            calls(child, component, out);
        }
    }
}

/// The components `tree` calls that the deck whose files are `deck` takes from the team library
/// `library`, whose files are `team`, and that the folder has a newer version of: of the
/// contract, or of a design the deck's version of the contract can take. In the order of their
/// first calls.
pub fn updatable_team_components(
    deck: &Files,
    tree: &Node,
    library: &str,
    team: &Files,
) -> Result<Vec<String>, QueryError> {
    let pins = pins_of(deck);
    let mut behind = BTreeSet::new();
    for listed in team_components(team)? {
        let component = listed.component;
        let Some(newest) = listed.versions.last() else {
            continue;
        };
        let Some(from) = taken_at(&pins, &component, library) else {
            continue;
        };
        let designs = super::designs_at(team, &component, from.max(*newest))?;
        let moves = |(design, version): (&String, &u32)| {
            let pinned = pins.get(&pins::design_key(&component, design));
            pinned.is_none_or(|pin| pin.version() < *version)
        };
        if *newest > from || designs.iter().any(moves) {
            behind.insert(component);
        }
    }
    let mut out = Vec::new();
    called(tree, &mut behind, &mut out);
    Ok(out)
}

/// Moves each component of `behind` that `node` or a node under it calls into `out`.
fn called(node: &Node, behind: &mut BTreeSet<String>, out: &mut Vec<String>) {
    out.extend(behind.take(&node.component));
    for child in &node.children {
        if let Child::Node(child) = child {
            called(child, behind, out);
        }
    }
}

/// The edits that move `component`, which the deck whose files are `deck` and evaluated tree
/// `tree` takes from the team library `library`, to version `to` of its contract (the newest the
/// folder has when none), with the newest version of each design that takes it. `team` holds the
/// folder's files.
pub fn team_upgrade_edits(
    deck: &Files,
    tree: &Node,
    library: &str,
    team: &Files,
    component: &str,
    to: Option<u32>,
) -> Result<TeamUpgrade, QueryError> {
    let pins = pins_of(deck);
    let from = taken_at(&pins, component, library).ok_or_else(|| {
        QueryError::edit(format!(
            "the deck takes no component {component} from {library}"
        ))
    })?;
    let listed = team_components(team)?;
    let versions = listed.into_iter().find(|c| c.component == component);
    let newest = versions.and_then(|c| c.versions.last().copied());
    let newest = newest.ok_or_else(|| {
        QueryError::edit(format!("{library} has published no version of {component}"))
    })?;
    let target = to.unwrap_or_else(|| newest.max(from));
    if target < from || target > newest {
        return Err(QueryError::edit(format!(
            "{library} has versions 1 to {newest} of {component}, and the deck pins {from}: it cannot move to {target}"
        )));
    }
    let copy = team_copy_edits(deck, library, team, component, target)?;
    let mut upgrade = ComponentUpgrade {
        component: component.to_string(),
        from,
        to: target,
        designs: Vec::new(),
        edits: Vec::new(),
        manual: Vec::new(),
        changes: Vec::new(),
    };
    let folder = format!("{FOLDER}/{component}");
    let mut passed = Steps::default();
    for version in from + 1..=target {
        let record: ContractFile = json(team, &format!("{folder}/component.{version}.json"))?;
        if let Some(changes) = record.changes {
            passed.contract.push((version, changes));
        }
    }
    for (design, now) in &copy.designs {
        let Some(at) = pins.get(&pins::design_key(component, design)) else {
            // The deck has not had the design: no call is drawn with it.
            continue;
        };
        let at = at.version();
        if at >= *now {
            continue;
        }
        upgrade.designs.push(DesignUpgrade {
            design: design.clone(),
            from: at,
            to: *now,
        });
        let mut between = Vec::new();
        for version in at + 1..=*now {
            let path = format!("{folder}/designs/{design}.{version}.json");
            let record: DesignFile = json(team, &path)?;
            if let Some(changes) = record.changes {
                between.push((version, changes));
            }
        }
        passed.designs.insert(design.clone(), between);
    }
    let copied: ContractFile = json(deck, &format!("{folder}/component.json"))?;
    let mut called = Vec::new();
    calls(tree, component, &mut called);
    let drawn: Vec<(&Node, &str)> = called
        .into_iter()
        .map(|node| match node.props.get("design") {
            Some(Prop::String(design)) => (node, design.as_str()),
            _ => (node, copied.default_design.as_str()),
        })
        .collect();
    passed.carry(deck, tree, &drawn, &mut upgrade);
    let steps = steps_of(passed);
    for step in &steps {
        let key = match &step.design {
            Some(design) => pins::design_key(component, design),
            None => pins::contract_key(component),
        };
        let summary = &step.changes.summary;
        upgrade
            .changes
            .push(format!("{key}@{}: {summary}", step.version));
    }
    Ok(TeamUpgrade {
        upgrade,
        steps,
        copy: copy.edits,
    })
}

/// The versions `passed`, the contract's first.
fn steps_of(passed: Steps) -> Vec<TeamStep> {
    let of = |design: Option<String>, versions: Vec<(u32, ChangesFile)>| {
        versions
            .into_iter()
            .map(move |(version, changes)| TeamStep {
                design: design.clone(),
                version,
                changes,
            })
    };
    let designs: BTreeMap<_, _> = passed.designs;
    of(None, passed.contract)
        .chain(
            designs
                .into_iter()
                .flat_map(|(design, versions)| of(Some(design), versions)),
        )
        .collect()
}
