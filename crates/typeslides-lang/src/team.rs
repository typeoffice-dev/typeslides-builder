//! Team libraries (`docs/design/component-model.md`, library components and document
//! components, and versions): a folder outside any deck that holds `components/<component>/`
//! in the deck folder's format, with every published version kept beside the current files as
//! `component.<version>.json` and `designs/<design>.<version>.json|tsx`, never changed once
//! written.
//!
//! A deck uses a team component by copying the files of a published version into its own
//! `components/<component>/` and pinning `{ "team": <library>, "version": <n> }` in
//! `.typeslides/config.json`'s `library`: the build reads the deck's copy alone, as a document
//! component, so the deck builds the same where the team folder is not. Raising a version
//! writes the deck's current files into the folder as the next version's files. A design a team
//! made for a library component is published and pinned alone, under `<component>/<design>`: an
//! item of a team library is named as its pin is, by `<component>` or by that. The folder's
//! path differs between computers, so a deck never records it; the caller (the editor) knows
//! it and hands its files over.
//!
//! [`deck_component_cards`] lists a deck's own components with the labels and text their
//! author wrote, for a gallery.

mod beside;
mod raise;
mod upgrade;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};
use typecore_author::edit::{is_attribute_name, is_component_name};
use typecore_author::position;
use typecore_doc::Files;
use typecore_registry::SourceEdit;
use typeslides_author::{LIBRARY_SOURCE, RUNTIME_SOURCE, imports_beyond_packages};
use typeslides_doc::CONFIG;
use typeslides_registry::Registry;
use typeslides_registry::contract::files::{ContractFile, DesignFile, FormFile, to_file};
use typeslides_registry::contract::{DeckComponents, FOLDER, INDEX};
use typeslides_registry::pins;

use typecore_lang::QueryError;

use crate::ast::config_json::pins_of;
use crate::designs::needs_contract;

pub use beside::{TeamOffers, beside_team, offered_files, team_item_checks};
pub use raise::{RaiseBlocked, RaisedVersion, TeamRaise, team_raise_blocked, team_raise_edits};
pub use upgrade::{TeamStep, TeamUpgrade, team_upgrade_edits, updatable_team_items};

/// One component of a team library: its published contract versions and, by design, its
/// published design versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamComponent {
    pub component: String,
    /// The label its current contract gives it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The published contract versions, oldest first; none for the team's designs of a library
    /// component.
    pub versions: Vec<u32>,
    /// The published versions of each design, oldest first.
    pub designs: BTreeMap<String, Vec<u32>>,
}

/// The file of a component folder by what its name says: the current record or module, or a
/// published version of one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum TeamFile {
    Contract(Option<u32>),
    Design(String, Option<u32>, &'static str),
    Strings(String),
}

/// `components/<component>/<rest>` of a team folder split.
fn team_file(path: &str) -> Option<(&str, TeamFile)> {
    let rest = path.strip_prefix(FOLDER)?.strip_prefix('/')?;
    let (component, rest) = rest.split_once('/')?;
    let versioned = |stem: &str| -> Option<(String, Option<u32>)> {
        match stem.split_once('.') {
            None => Some((stem.to_string(), None)),
            Some((name, v)) => Some((name.to_string(), Some(v.parse().ok()?))),
        }
    };
    let file = match rest.split_once('/') {
        None => {
            let stem = rest.strip_suffix(".json")?;
            let (name, version) = versioned(stem)?;
            if name != "component" {
                return None;
            }
            TeamFile::Contract(version)
        }
        Some(("designs", file)) => {
            let (stem, ext) = match (file.strip_suffix(".json"), file.strip_suffix(".tsx")) {
                (Some(s), _) => (s, "json"),
                (_, Some(s)) => (s, "tsx"),
                _ => return None,
            };
            let (id, version) = versioned(stem)?;
            TeamFile::Design(id, version, ext)
        }
        Some(("strings", file)) => TeamFile::Strings(file.strip_suffix(".ftl")?.to_string()),
        _ => return None,
    };
    Some((component, file))
}

fn text<'f>(files: &'f Files, path: &str) -> Result<&'f str, QueryError> {
    let bytes = files
        .get(path)
        .ok_or_else(|| QueryError::edit(format!("{path} is missing")))?;
    std::str::from_utf8(bytes).map_err(|_| QueryError::edit(format!("{path} is not UTF-8")))
}

fn json<T: serde::de::DeserializeOwned>(files: &Files, path: &str) -> Result<T, QueryError> {
    serde_json::from_str(text(files, path)?).map_err(|e| QueryError::edit(format!("{path}: {e}")))
}

fn written<T: Serialize>(value: &T) -> Result<String, QueryError> {
    to_file(value).map_err(|e| QueryError::edit(e.to_string()))
}

/// The edit that makes `path` of `files` hold `text`: a new file, or its whole text replaced.
fn write(files: &Files, path: &str, text: String) -> SourceEdit {
    match files.get(path) {
        None => SourceEdit {
            file: path.to_string(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            text,
            create: true,
            delete: false,
        },
        Some(bytes) => {
            let old = String::from_utf8_lossy(bytes);
            let (end_line, end_column) = position(&old, old.len());
            SourceEdit {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line,
                end_column,
                text,
                create: false,
                delete: false,
            }
        }
    }
}

/// The components of the team library whose files are `team`, by tag.
pub fn team_components(team: &Files) -> Result<Vec<TeamComponent>, QueryError> {
    let mut out = published(team);
    for of in &mut out {
        let current = format!("{FOLDER}/{}/component.json", of.component);
        if team.contains_key(&current) {
            of.label = json::<ContractFile>(team, &current)?.label;
        }
    }
    Ok(out)
}

/// The versions the team library whose files are `team` has published of each component, by tag,
/// none with a label: no record is read.
fn published(team: &Files) -> Vec<TeamComponent> {
    let mut out: BTreeMap<&str, TeamComponent> = BTreeMap::new();
    for path in team.keys() {
        let Some((component, file)) = team_file(path) else {
            continue;
        };
        let entry = out.entry(component).or_insert_with(|| TeamComponent {
            component: component.to_string(),
            label: None,
            versions: Vec::new(),
            designs: BTreeMap::new(),
        });
        match file {
            TeamFile::Contract(Some(v)) => entry.versions.push(v),
            TeamFile::Design(id, Some(v), "json") => {
                entry.designs.entry(id).or_default().push(v);
            }
            TeamFile::Contract(None) | TeamFile::Design(..) | TeamFile::Strings(_) => {}
        }
    }
    let mut out: Vec<TeamComponent> = out.into_values().collect();
    for of in &mut out {
        of.versions.sort_unstable();
        for versions in of.designs.values_mut() {
            versions.sort_unstable();
        }
    }
    out
}

/// The newest published version of each design of `component` that takes version `version` of its
/// contract, by design id.
fn designs_at(
    team: &Files,
    component: &str,
    version: u32,
) -> Result<BTreeMap<String, u32>, QueryError> {
    let mut designs: BTreeMap<String, u32> = BTreeMap::new();
    for path in team.keys() {
        let Some((c, TeamFile::Design(id, Some(v), "json"))) = team_file(path) else {
            continue;
        };
        if c != component {
            continue;
        }
        let record: DesignFile = json(team, path)?;
        if record.requires_contract <= version && designs.get(&id).is_none_or(|have| *have < v) {
            designs.insert(id, v);
        }
    }
    Ok(designs)
}

/// Refuses the record at `path` of a team folder where one of the props it declares, `names`, is
/// no name the grammar of JSX has: the calls a deck writes of the component would hold it as code.
fn check_props<'n>(path: &str, names: impl IntoIterator<Item = &'n str>) -> Result<(), QueryError> {
    match names.into_iter().find(|name| !is_attribute_name(name)) {
        Some(name) => Err(QueryError::edit(format!(
            "{path}: {name:?} is no name of a prop"
        ))),
        None => Ok(()),
    }
}

/// The first specifier the module `source` of a design at `path` imports from beyond the two
/// packages: a copy of the design brings no such module, so a deck without it cannot build the
/// design, and one with another in its place draws something else.
fn outside(path: &str, source: &str) -> Option<String> {
    imports_beyond_packages(path, source).into_iter().next()
}

/// That the design whose module is at `path` imports `specifier`, which none of a team library
/// may.
fn imports_outside(path: &str, specifier: &str) -> String {
    format!(
        "{path} imports {specifier:?}: a design of a team library imports `{RUNTIME_SOURCE}` and `{LIBRARY_SOURCE}` only"
    )
}

/// What copying a team component into a deck writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamCopy {
    /// The deck's files: the component's records, modules and text, the tag's constant in
    /// `components/index.ts`, and the pins in `.typeslides/config.json`.
    pub edits: Vec<SourceEdit>,
    /// The design versions copied, by design id.
    pub designs: BTreeMap<String, u32>,
}

/// The edits that copy version `version` of `item` from the team library `library`, whose files
/// are `team`, into the deck whose files are `deck`, each a file made or written whole. For a
/// component: the contract of that version, the latest published version of each design that
/// takes it, and the component's text, as the deck's `components/<component>/`; the tag's
/// constant in `components/index.ts`; and the pins `{ "team": library, "version": n }` of the
/// contract and each design. For a design of a library component: that version of the design and
/// its pin, refused as `design-needs-contract` where the version of the component the deck builds
/// with is older than the design takes. The deck's `components/index.ts` and config alone are
/// read to tell what the edits write.
pub fn team_copy_edits(
    deck: &Files,
    library: &str,
    team: &Files,
    item: &str,
    version: u32,
) -> Result<TeamCopy, QueryError> {
    let Copied {
        files,
        designs,
        requires,
    } = copied(library, team, item, version)?;
    let mut edits: Vec<SourceEdit> = files
        .into_iter()
        .map(|(path, text)| write(deck, &path, text))
        .collect();
    let mut pins = vec![(item.to_string(), version)];
    match item.split_once('/') {
        Some((component, design)) => {
            let pinned = pins_of(deck).contract(component);
            if let Some(needed) = requires.filter(|needed| *needed > pinned) {
                return Err(needs_contract(component, design, needed, pinned));
            }
        }
        None => {
            edits.extend(index_edit(deck, item)?);
            let of_design = designs.iter();
            pins.extend(of_design.map(|(id, v)| (pins::design_key(item, id), *v)));
        }
    }
    edits.push(config_edit(deck, library, &pins)?);
    Ok(TeamCopy { edits, designs })
}

/// What a version of an item gives a deck.
struct Copied {
    /// The files of its folder, by their paths in the deck.
    files: Vec<(String, String)>,
    /// The design versions among them, by design id.
    designs: BTreeMap<String, u32>,
    /// The version of a library component a design of it takes; none for a component.
    requires: Option<u32>,
}

/// What version `version` of `item` of the team library `library`, whose files are `team`, gives
/// a deck.
fn copied(library: &str, team: &Files, item: &str, version: u32) -> Result<Copied, QueryError> {
    if let Some((component, design)) = item.split_once('/') {
        let (record, files) = design_files(team, (component, design), version)?;
        return Ok(Copied {
            files,
            designs: BTreeMap::from([(design.to_string(), version)]),
            requires: Some(record.requires_contract),
        });
    }
    if !is_component_name(item) {
        return Err(QueryError::edit(format!(
            "{item:?} of {library} is no name of a component"
        )));
    }
    let folder = format!("{FOLDER}/{item}");
    let published = format!("{folder}/component.{version}.json");
    if !team.contains_key(&published) {
        return Err(QueryError::edit(format!(
            "{library} has published no version {version} of {item}"
        )));
    }
    let contract: ContractFile = json(team, &published)?;
    check_props(&published, contract.prop_names())?;
    let mut files = vec![(
        format!("{folder}/component.json"),
        text(team, &published)?.to_string(),
    )];
    let designs = designs_at(team, item, version)?;
    if designs.is_empty() {
        return Err(QueryError::edit(format!(
            "{library} has no published design of {item} that takes version {version}"
        )));
    }
    for (id, v) in &designs {
        files.extend(design_files(team, (item, id), *v)?.1);
    }
    for path in team.keys() {
        if matches!(team_file(path), Some((c, TeamFile::Strings(_))) if c == item) {
            files.push((path.clone(), text(team, path)?.to_string()));
        }
    }
    Ok(Copied {
        files,
        designs,
        requires: None,
    })
}

/// The record of version `version` of `design` of `component` in the team folder `team`, and the
/// files a deck holds it in: the record and its module, by their paths in the deck.
fn design_files(
    team: &Files,
    (component, design): (&str, &str),
    version: u32,
) -> Result<(DesignFile, Vec<(String, String)>), QueryError> {
    let folder = format!("{FOLDER}/{component}/designs");
    let published = format!("{folder}/{design}.{version}.json");
    let mut record: DesignFile = json(team, &published)?;
    check_props(&published, design_names(&record))?;
    let mut files = Vec::new();
    if let FormFile::Tree(_) = record.form {
        // The deck's copy is the current file of its design, its module beside it.
        record.form = FormFile::Tree(format!("{design}.tsx"));
        let published = format!("{folder}/{design}.{version}.tsx");
        let module = text(team, &published)?;
        if let Some(specifier) = outside(&published, module) {
            return Err(QueryError::edit(imports_outside(&published, &specifier)));
        }
        files.push((format!("{folder}/{design}.tsx"), module.to_string()));
    }
    files.push((format!("{folder}/{design}.json"), written(&record)?));
    Ok((record, files))
}

/// The line that names `component`'s tag in `components/index.ts`.
fn constant(component: &str) -> String {
    format!("export const {component} = {component:?};\n")
}

/// The edit that names `component`'s tag in `components/index.ts`, `None` where it does.
fn index_edit(deck: &Files, component: &str) -> Result<Option<SourceEdit>, QueryError> {
    let line = constant(component);
    let old = match deck.get(INDEX) {
        Some(_) => text(deck, INDEX)?.to_string(),
        None => String::new(),
    };
    if old.lines().any(|l| l.trim() == line.trim()) {
        return Ok(None);
    }
    let mut new = old;
    if !new.is_empty() && !new.ends_with('\n') {
        new.push('\n');
    }
    new.push_str(&line);
    Ok(Some(write(deck, INDEX, new)))
}

/// The edit that pins each key of `pins` to `{ "team": library, "version": n }` in the deck's
/// config, keeping every other key.
fn config_edit(
    deck: &Files,
    library: &str,
    pins: &[(String, u32)],
) -> Result<SourceEdit, QueryError> {
    let mut config: Map<String, Value> = match deck.get(CONFIG) {
        Some(_) => json(deck, CONFIG)?,
        None => Map::new(),
    };
    let entry = config
        .entry("library")
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(pinned) = entry else {
        return Err(QueryError::edit(format!(
            "{CONFIG}'s library is no object of pins"
        )));
    };
    for (key, version) in pins {
        pinned.insert(
            key.clone(),
            serde_json::json!({ "team": library, "version": version }),
        );
    }
    Ok(write(deck, CONFIG, written(&Value::Object(config))?))
}

/// The settings the design with the record `record` adds.
fn design_names(record: &DesignFile) -> BTreeSet<&str> {
    let settings = record.settings.iter();
    settings.map(|setting| setting.name.as_str()).collect()
}

/// One component a deck declares, as a gallery shows it (`docs/design/component-model.md`,
/// screen text): the label its author wrote, the deck's own text by locale where it has
/// some, and its designs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DeckComponentCard {
    pub component: String,
    /// `None` for the deck's designs of a library component, which takes the library's
    /// label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Whether the deck declares the contract, rather than designs of a library one.
    pub own: bool,
    /// The locales of `strings/<locale>.ftl`, whose messages are shown in place of the labels.
    pub locales: Vec<String>,
    pub designs: Vec<DeckDesignCard>,
}

/// One design of a deck's component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DeckDesignCard {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// `tree` or `values`.
    pub form: &'static str,
}

/// The components and designs the deck whose files are `deck` declares, with their labels.
pub fn deck_component_cards(deck: &Files) -> Vec<DeckComponentCard> {
    let components = DeckComponents::of_files(Registry::shared(), deck);
    components
        .iter()
        .map(|c| DeckComponentCard {
            component: c.tag.clone(),
            label: c.contract.as_ref().and_then(|k| k.label.clone()),
            summary: c.contract.as_ref().map(|k| k.summary.clone()),
            own: c.contract.is_some(),
            locales: c.strings.keys().cloned().collect(),
            designs: c
                .designs
                .values()
                .map(|d| DeckDesignCard {
                    id: d.record.id.clone(),
                    label: d.record.label.clone(),
                    form: match d.record.form {
                        FormFile::Tree(_) => "tree",
                        FormFile::Native(_) => "native",
                        FormFile::Values { .. } => "values",
                    },
                })
                .collect(),
        })
        .collect()
}
