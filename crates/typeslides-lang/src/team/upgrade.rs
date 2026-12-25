//! Moving a deck to a newer version of an item of a team library (`docs/design/component-model.md`,
//! versions): the deck's copy written over with the files of the version, its pins moved with
//! them, and every call carried across what the versions changed, as a library component's are
//! ([`upgrade_edits`](crate::upgrade_edits)).
//!
//! The folder of the team library is the caller's to know and to read; nothing here asks for a
//! file outside the two it is given.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_registry::{Child, Code, Diagnostic, Node, Prop, Source, SourceEdit};
use typeslides_registry::Registry;
use typeslides_registry::contract::files::{
    ChangesFile, ContractFile, DesignFile, FormFile, change_faults,
};
use typeslides_registry::contract::{CONTRACT_INVALID, DESIGN_INVALID, FOLDER};
use typeslides_registry::pins::{self, Pin, Pins};

use super::{designs_at, json, team_components, team_copy_edits};
use crate::ast::config_json::pins_of;
use crate::upgrade::{ComponentUpgrade, DesignUpgrade, Step, Steps};

/// A version an item of a team library moves across.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TeamStep {
    /// The design whose version it is; none for the contract's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    pub version: u32,
    /// What it changed, as who raised it wrote, without the renames
    /// [`findings`](TeamUpgrade::findings) tells are none.
    pub changes: ChangesFile,
}

/// What moving an item of a team library to a newer version comes to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TeamUpgrade {
    /// The version of the item the deck moves to.
    pub version: u32,
    /// The versions it moves between, the rewrites of its calls and the places left to the
    /// author. The pins move with the deck's copy ([`copy`](Self::copy)), not with these edits.
    pub upgrade: ComponentUpgrade,
    /// The versions between, the contract's first and each design's after them, oldest first.
    pub steps: Vec<TeamStep>,
    /// What those versions state of their changes that their records do not bear out, by the
    /// check a library package passes when it is built. A call that writes a prop such a rename
    /// is of stays as it is, a place left to the author.
    pub findings: Vec<Diagnostic>,
    /// The deck's files at the new version, with its pins.
    pub copy: Vec<SourceEdit>,
}

/// The version the deck whose pins are `pins` takes `item` at from the team library `library`;
/// none for one from elsewhere.
fn taken_at(pins: &Pins, item: &str, library: &str) -> Option<u32> {
    match pins.get(item)? {
        Pin::Team { team, version } if team == library => Some(*version),
        _ => None,
    }
}

/// Whether `node` is a call of `component`, the library's or the deck's own; of one drawn with
/// `design` where one is given.
fn is_call(node: &Node, component: &str, design: Option<&str>) -> bool {
    let library = Registry::shared().contract_of_tag(&node.component);
    let named = library.map_or(node.component.as_str(), |contract| contract.id);
    named == component && design.is_none_or(|design| design_of(node) == Some(design))
}

/// The design `node` names.
fn design_of(node: &Node) -> Option<&str> {
    match node.props.get("design")? {
        Prop::String(design) => Some(design),
        _ => None,
    }
}

/// The settings a call drawn with the design of `component` with the record `record` takes: for a
/// design that is values over another, those of the one it rests on, in the team folder `team` or
/// the library.
fn design_settings(team: &Files, component: &str, record: &DesignFile) -> BTreeSet<String> {
    let own = |record: &DesignFile| {
        let settings = record.settings.iter();
        settings.map(|setting| setting.name.clone()).collect()
    };
    let mut passed = BTreeSet::new();
    let mut form = record.form.clone();
    let mut names = own(record);
    while let FormFile::Values { base, .. } = form {
        let path = format!("{FOLDER}/{component}/designs/{base}.json");
        let Ok(rested) = json::<DesignFile>(team, &path) else {
            let library = Registry::shared().design(component, &base);
            let settings = library.map_or(&[][..], |design| design.settings);
            return settings.iter().map(|s| s.name.to_string()).collect();
        };
        if !passed.insert(base) {
            break;
        }
        names = own(&rested);
        form = rested.form;
    }
    names
}

/// The versions after `from` up to `to` of the record whose published files are
/// `<stem>.<version>.json` in the team folder, with what each changed; `findings` takes what
/// they state that the names `names` gives of the records do not bear out, told as `check`. The
/// version the deck has is read from its copy where the folder holds it no more.
fn versions<T: DeserializeOwned>(
    (deck, team): (&Files, &Files),
    stem: &str,
    (from, to): (u32, u32),
    check: &str,
    names: impl Fn(&T) -> BTreeSet<String>,
    changes: impl Fn(T) -> Option<ChangesFile>,
    findings: &mut Vec<Diagnostic>,
) -> Result<Vec<Step>, QueryError> {
    let mut out = Vec::new();
    if from >= to {
        return Ok(out);
    }
    let first = format!("{stem}.{from}.json");
    let mut before = names(&match team.contains_key(&first) {
        true => json(team, &first)?,
        false => json(deck, &format!("{stem}.json"))?,
    });
    for version in from + 1..=to {
        let path = format!("{stem}.{version}.json");
        let record: T = json(team, &path)?;
        let now = names(&record);
        let changes = changes(record);
        let [was, is] = [&before, &now].map(|names| names.iter().map(String::as_str).collect());
        let faults = change_faults(version, changes.as_ref(), Some(&was), &is);
        let start = Source {
            file: path,
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
        };
        findings.extend(faults.messages.into_iter().map(|message| {
            Diagnostic::new(Code::LibraryInvalid, message)
                .actual(check)
                .at(Some(start.clone()))
        }));
        if let Some(mut changes) = changes {
            let misnamed = faults.renames;
            changes
                .renames
                .retain(|rename| !misnamed.contains_key(&rename.from));
            out.push(Step {
                version,
                changes,
                misnamed,
            });
        }
        before = now;
    }
    Ok(out)
}

/// Every node of `node`'s tree `takes` takes, in tree order.
fn nodes<'t>(node: &'t Node, takes: &impl Fn(&Node) -> bool, out: &mut Vec<&'t Node>) {
    if takes(node) {
        out.push(node);
    }
    for child in &node.children {
        if let Child::Node(child) = child {
            nodes(child, takes, out);
        }
    }
}

/// The items `tree` calls that the deck whose files are `deck` takes from the team library
/// `library`, whose files are `team`, and that the folder has a newer version of: of a
/// component's contract or of a design its version in the deck can take, or of a design the team
/// made for a library component. In the order of their names, each as its pin names it.
pub fn updatable_team_items(
    deck: &Files,
    tree: &Node,
    library: &str,
    team: &Files,
) -> Result<Vec<String>, QueryError> {
    let pins = pins_of(deck);
    let called = |component: &str, design: Option<&str>| {
        let mut calls = Vec::new();
        nodes(
            tree,
            &|node: &Node| is_call(node, component, design),
            &mut calls,
        );
        !calls.is_empty()
    };
    let mut behind = Vec::new();
    for listed in team_components(team)? {
        let component = listed.component.as_str();
        let from = taken_at(&pins, component, library);
        let takes = match from {
            Some(from) => from.max(listed.versions.last().copied().unwrap_or(from)),
            None => pins.contract(component),
        };
        let designs = designs_at(team, component, takes)?;
        let Some(from) = from else {
            for (design, newest) in &designs {
                let item = pins::design_key(component, design);
                let at = taken_at(&pins, &item, library);
                if at.is_some_and(|at| at < *newest) && called(component, Some(design)) {
                    behind.push(item);
                }
            }
            continue;
        };
        let moves = |(design, version): (&String, &u32)| {
            let pinned = pins.get(&pins::design_key(component, design));
            pinned.is_none_or(|pin| pin.version() < *version)
        };
        if (takes > from || designs.iter().any(moves)) && called(component, None) {
            behind.push(component.to_string());
        }
    }
    Ok(behind)
}

/// The edits that move `item`, which the deck whose files are `deck` and evaluated tree `tree`
/// takes from the team library `library`, to version `to` (the newest the folder has when none):
/// a component to that version of its contract, with the newest version of each design that takes
/// it, and a design the team made for a library component to that version of its own. `team`
/// holds the folder's files.
pub fn team_upgrade_edits(
    deck: &Files,
    tree: &Node,
    library: &str,
    team: &Files,
    item: &str,
    to: Option<u32>,
) -> Result<TeamUpgrade, QueryError> {
    let pins = pins_of(deck);
    let (component, design) = match item.split_once('/') {
        Some((component, design)) => (component, Some(design)),
        None => (item, None),
    };
    let from = taken_at(&pins, item, library)
        .ok_or_else(|| QueryError::edit(format!("the deck takes no {item} from {library}")))?;
    let newest = match design {
        Some(design) => designs_at(team, component, pins.contract(component))?.remove(design),
        None => {
            let mut listed = team_components(team)?.into_iter();
            let listed = listed.find(|c| c.component == component);
            listed.and_then(|c| c.versions.last().copied())
        }
    };
    let newest = newest.ok_or_else(|| {
        QueryError::edit(format!(
            "{library} has published no version of {item} the deck can take"
        ))
    })?;
    let target = to.unwrap_or_else(|| newest.max(from));
    if target < from || target > newest {
        return Err(QueryError::edit(format!(
            "{library} has versions 1 to {newest} of {item}, and the deck pins {from}: it cannot move to {target}"
        )));
    }
    let copy = team_copy_edits(deck, library, team, item, target)?;
    // A design moves alone: its component stays at the version the deck builds with.
    let contract = match design {
        Some(_) => (pins.contract(component), pins.contract(component)),
        None => (from, target),
    };
    let mut upgrade = ComponentUpgrade {
        component: component.to_string(),
        from: contract.0,
        to: contract.1,
        designs: Vec::new(),
        edits: Vec::new(),
        manual: Vec::new(),
        changes: Vec::new(),
    };
    let folder = format!("{FOLDER}/{component}");
    let mut findings = Vec::new();
    let mut passed = Steps {
        contract: versions(
            (deck, team),
            &format!("{folder}/component"),
            contract,
            CONTRACT_INVALID,
            |record: &ContractFile| {
                let names = record.prop_names().into_iter();
                names.map(str::to_string).collect()
            },
            |record| record.changes,
            &mut findings,
        )?,
        ..Steps::default()
    };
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
        let between = versions(
            (deck, team),
            &format!("{folder}/designs/{design}"),
            (at, *now),
            DESIGN_INVALID,
            |record: &DesignFile| design_settings(team, component, record),
            |record| record.changes,
            &mut findings,
        )?;
        passed.designs.insert(design.clone(), between);
    }
    let first: Option<ContractFile> = match design {
        Some(_) => None,
        None => Some(json(deck, &format!("{folder}/component.json"))?),
    };
    let first = first.map_or_else(String::new, |copied| copied.default_design);
    let mut called = Vec::new();
    nodes(
        tree,
        &|node: &Node| is_call(node, component, design),
        &mut called,
    );
    let drawn: Vec<(&Node, &str)> = called
        .into_iter()
        .map(|node| (node, design_of(node).unwrap_or(&first)))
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
        version: target,
        upgrade,
        steps,
        findings,
        copy: copy.edits,
    })
}

/// The versions `passed`, the contract's first.
fn steps_of(passed: Steps) -> Vec<TeamStep> {
    let of = |design: Option<String>, versions: Vec<Step>| {
        versions.into_iter().map(move |step| TeamStep {
            design: design.clone(),
            version: step.version,
            changes: step.changes,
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
