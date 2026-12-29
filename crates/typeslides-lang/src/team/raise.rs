//! Publishing into a team library (`docs/design/component-model.md`, 「공용 컴포넌트와 문서
//! 컴포넌트」): the deck's current files of a component, or of a design it made for a library
//! component, written as the next version of the library's, which never changes one it has.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_registry::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::FOLDER;
use typeslides_registry::contract::files::{ChangesFile, ContractFile, DesignFile};
use typeslides_registry::pins::{self, Pin};

use super::{
    TeamFile, config_edit, design_names, imports_outside, json, outside, team_components,
    team_file, text, write, written,
};
use crate::ast::config_json::pins_of;

/// A version a raise publishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RaisedVersion {
    /// The design of that version; none for the contract.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    pub version: u32,
}

/// What raising a team component's version writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamRaise {
    /// The team folder's files in the order they are written: the new version files, a version's
    /// module before its record and the contract's last, then the current files. Whoever reads
    /// the folder in between finds no record whose files are missing, and a version file
    /// [creates](SourceEdit::create) its file: where another wrote one of the name meanwhile,
    /// nothing current was changed yet.
    pub team: Vec<SourceEdit>,
    /// The deck's files: its copy's contract at the new version and its pins.
    pub deck: Vec<SourceEdit>,
    /// The contract version the deck now pins; none for a design of a library component, whose
    /// contract is the library's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// The design versions the deck now pins, by design id.
    pub designs: BTreeMap<String, u32>,
    /// The versions the team folder did not have: the contract's first, then each design's. None
    /// where the deck changed the component's texts alone, or nothing.
    pub raised: Vec<RaisedVersion>,
}

/// When the file at `path` of a team folder is written among those of a raise.
fn write_order(path: &str) -> u8 {
    match team_file(path) {
        Some((_, TeamFile::Design(_, Some(_), "tsx"))) => 0,
        Some((_, TeamFile::Design(_, Some(_), _))) => 1,
        Some((_, TeamFile::Contract(Some(_)))) => 2,
        Some((_, TeamFile::Strings(_) | TeamFile::Design(_, None, "tsx"))) => 3,
        Some((_, TeamFile::Design(_, None, _))) => 4,
        Some((_, TeamFile::Contract(None))) | None => 5,
    }
}

/// What a version of a record changed against the one before it: the props the record had and has
/// no more, by the summary who raises it wrote. Version 1 changed nothing.
fn raised(
    version: u32,
    summary: &str,
    was: &BTreeSet<&str>,
    is: &BTreeSet<&str>,
) -> Option<ChangesFile> {
    let gone = was.difference(is);
    (version > 1).then(|| ChangesFile {
        summary: summary.to_string(),
        renames: Vec::new(),
        removed: gone.map(ToString::to_string).collect(),
        values: Vec::new(),
    })
}

/// Why a deck cannot publish an item into a team library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RaiseBlocked {
    /// The library has a newer version than the deck took: publishing the deck's would undo it.
    /// The deck moves to that version first.
    Behind,
    /// The library publishes another item of the name, which the deck did not take from it.
    Taken,
    /// A design of the item imports a module of the deck or of another package, which no deck
    /// that takes the item gets with it.
    ImportScope { design: String, specifier: String },
}

/// Why the deck whose files are `deck` cannot publish `item` into the team library `library`,
/// whose files are `team`; none where it can ([`team_raise_edits`]).
pub fn team_raise_blocked(
    deck: &Files,
    library: &str,
    team: &Files,
    item: &str,
) -> Result<Option<RaiseBlocked>, QueryError> {
    let (component, design) = match item.split_once('/') {
        Some((component, design)) => (component, Some(design)),
        None => (item, None),
    };
    match published_blocked(deck, library, team, (component, design))? {
        Some(blocked) => Ok(Some(blocked)),
        None => import_blocked(deck, (component, design)),
    }
}

/// The ids of the designs of `component` the deck whose files are `deck` holds, of `design` alone
/// where one is given.
fn held_designs(deck: &Files, component: &str, design: Option<&str>) -> BTreeSet<String> {
    let ids = deck.keys().filter_map(|p| match team_file(p) {
        Some((c, TeamFile::Design(id, None, "json"))) if c == component => Some(id),
        _ => None,
    });
    ids.filter(|id| design.is_none_or(|design| design == id))
        .collect()
}

/// The design of the item that imports a module no copy of it brings.
fn import_blocked(
    deck: &Files,
    (component, design): (&str, Option<&str>),
) -> Result<Option<RaiseBlocked>, QueryError> {
    for design in held_designs(deck, component, design) {
        let path = format!("{FOLDER}/{component}/designs/{design}.tsx");
        if !deck.contains_key(&path) {
            continue;
        }
        if let Some(specifier) = outside(&path, text(deck, &path)?) {
            return Ok(Some(RaiseBlocked::ImportScope { design, specifier }));
        }
    }
    Ok(None)
}

/// Why what the library has published of the item keeps the deck from publishing its own.
fn published_blocked(
    deck: &Files,
    library: &str,
    team: &Files,
    (component, design): (&str, Option<&str>),
) -> Result<Option<RaiseBlocked>, QueryError> {
    let pins = pins_of(deck);
    let listed = team_components(team)?;
    let Some(published) = listed.into_iter().find(|c| c.component == component) else {
        return Ok(None);
    };
    let contract = match design {
        Some(_) => None,
        None => published.versions.last(),
    };
    let contract = contract.map(|latest| (pins::contract_key(component), *latest));
    let designs = published.designs.iter().filter_map(|(id, versions)| {
        let of_item = design.is_none_or(|design| design == id);
        let latest = versions.last().filter(|_| of_item)?;
        Some((pins::design_key(component, id), *latest))
    });
    for (key, latest) in contract.into_iter().chain(designs) {
        match pins.get(&key) {
            Some(Pin::Team { team, version }) if team == library => {
                if *version < latest {
                    return Ok(Some(RaiseBlocked::Behind));
                }
            }
            // A design the library gave the component since the deck took it.
            _ if design.is_none() && key.contains('/') => {
                return Ok(Some(RaiseBlocked::Behind));
            }
            _ => return Ok(Some(RaiseBlocked::Taken)),
        }
    }
    Ok(None)
}

/// The edits that publish the deck's current files of `item` into the team library `library`,
/// whose files are `team`, as the next version. For a component the deck declares: a contract or
/// design that differs from its latest published version (or has none) is written as
/// `component.<n + 1>.json` or `designs/<design>.<n + 1>.json|tsx`, with `summary` and the names
/// it has no more as its changes after the first version; the folder's current files take the
/// deck's, and the deck's copy and pins move to the versions written. For a design the deck made
/// for a library component: that design alone. Refused where [`team_raise_blocked`] says why.
pub fn team_raise_edits(
    deck: &Files,
    library: &str,
    team: &Files,
    item: &str,
    summary: &str,
) -> Result<TeamRaise, QueryError> {
    let (component, design) = match item.split_once('/') {
        Some((component, design)) => (component, Some(design)),
        None => (item, None),
    };
    let folder = format!("{FOLDER}/{component}");
    let deck_contract_path = format!("{folder}/component.json");
    let missing = match design {
        None => (!deck.contains_key(&deck_contract_path)).then_some(&deck_contract_path),
        Some(_) => None,
    };
    if let Some(missing) = missing {
        return Err(QueryError::edit(format!(
            "the deck declares no component {component}: {missing} is missing"
        )));
    }
    if design.is_some() && Registry::shared().contract(component).is_none() {
        return Err(QueryError::edit(format!(
            "{component} is no library component: its designs are published with it"
        )));
    }
    match team_raise_blocked(deck, library, team, item)? {
        Some(RaiseBlocked::Behind) => {
            return Err(QueryError::edit(format!(
                "{library} has a newer version of {item} than the deck took: the deck moves to it first"
            )));
        }
        Some(RaiseBlocked::Taken) => {
            return Err(QueryError::edit(format!(
                "{library} publishes another {item}, which the deck did not take from it"
            )));
        }
        Some(RaiseBlocked::ImportScope { design, specifier }) => {
            let path = format!("{folder}/designs/{design}.tsx");
            return Err(QueryError::edit(imports_outside(&path, &specifier)));
        }
        None => {}
    }
    let published = team_components(team)?
        .into_iter()
        .find(|c| c.component == component);
    let mut team_edits = Vec::new();
    let mut deck_edits = Vec::new();
    let mut new = Vec::new();
    // The contract: a new version where it differs from the latest published one.
    let version = match design {
        Some(_) => None,
        None => {
            let latest = published.as_ref().and_then(|c| c.versions.last().copied());
            let mut contract: ContractFile = json(deck, &deck_contract_path)?;
            let before: Option<ContractFile> = latest
                .map(|n| json(team, &format!("{folder}/component.{n}.json")))
                .transpose()?;
            let same = before.as_ref().is_some_and(|before| {
                let mut before = before.clone();
                before.version = contract.version;
                before.changes.clone_from(&contract.changes);
                before == contract
            });
            let version = latest.map_or(1, |n| if same { n } else { n + 1 });
            if latest != Some(version) {
                contract.version = version;
                let was = before.as_ref().map(ContractFile::prop_names);
                let was = was.unwrap_or_default();
                let changes = raised(version, summary, &was, &contract.prop_names());
                contract.changes = changes;
                let text = written(&contract)?;
                for path in [format!("component.{version}.json"), "component.json".into()] {
                    team_edits.push(write(team, &format!("{folder}/{path}"), text.clone()));
                }
                deck_edits.push(write(deck, &deck_contract_path, text));
                new.push(RaisedVersion {
                    design: None,
                    version,
                });
            }
            Some(version)
        }
    };
    // Each design of the deck's copy.
    let mut designs = BTreeMap::new();
    let ids = held_designs(deck, component, design);
    if ids.is_empty() {
        return Err(QueryError::edit(format!(
            "the deck has no design of {item}"
        )));
    }
    for id in ids {
        let record_path = format!("{folder}/designs/{id}.json");
        let module_path = format!("{folder}/designs/{id}.tsx");
        let mut record: DesignFile = json(deck, &record_path)?;
        let module = deck
            .get(&module_path)
            .map(|_| text(deck, &module_path))
            .transpose()?;
        let last = published
            .as_ref()
            .and_then(|c| c.designs.get(&id))
            .and_then(|v| v.last().copied());
        let before: Option<DesignFile> = last
            .map(|n| json(team, &format!("{folder}/designs/{id}.{n}.json")))
            .transpose()?;
        let same = match (&before, last) {
            (Some(before), Some(n)) => {
                let mut before = before.clone();
                before.version = record.version;
                before.changes.clone_from(&record.changes);
                before.form = record.form.clone();
                let before_module = team
                    .get(&format!("{folder}/designs/{id}.{n}.tsx"))
                    .map(|_| text(team, &format!("{folder}/designs/{id}.{n}.tsx")))
                    .transpose()?;
                before == record && before_module == module
            }
            _ => false,
        };
        let v = last.map_or(1, |n| if same { n } else { n + 1 });
        designs.insert(id.clone(), v);
        if same {
            continue;
        }
        new.push(RaisedVersion {
            design: Some(id.clone()),
            version: v,
        });
        record.version = v;
        let was = before.as_ref().map(design_names).unwrap_or_default();
        let changes = raised(v, summary, &was, &design_names(&record));
        record.changes = changes;
        let text = written(&record)?;
        team_edits.push(write(
            team,
            &format!("{folder}/designs/{id}.{v}.json"),
            text.clone(),
        ));
        team_edits.push(write(team, &record_path, text.clone()));
        deck_edits.push(write(deck, &record_path, text));
        if let Some(module) = module {
            team_edits.push(write(
                team,
                &format!("{folder}/designs/{id}.{v}.tsx"),
                module.to_string(),
            ));
            team_edits.push(write(team, &module_path, module.to_string()));
        }
    }
    for (path, bytes) in deck.iter().filter(|_| design.is_none()) {
        if let Some((c, TeamFile::Strings(_))) = team_file(path)
            && c == component
            && team.get(path) != Some(bytes)
        {
            team_edits.push(write(team, path, text(deck, path)?.to_string()));
        }
    }
    let contract = version.map(|version| (pins::contract_key(component), version));
    let of_designs = designs
        .iter()
        .map(|(id, v)| (pins::design_key(component, id), *v));
    let pins: Vec<(String, u32)> = contract.into_iter().chain(of_designs).collect();
    deck_edits.push(config_edit(deck, library, &pins)?);
    team_edits.sort_by_key(|edit| write_order(&edit.file));
    Ok(TeamRaise {
        team: team_edits,
        deck: deck_edits,
        version,
        designs,
        raised: new,
    })
}
