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
//! writes the deck's current files into the folder as the next version's files. The folder's
//! path differs between computers, so a deck never records it; the caller (the editor) knows
//! it and hands its files over.
//!
//! [`deck_component_cards`] lists a deck's own components with the labels and text their
//! author wrote, for a gallery.

mod upgrade;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};
use typecore_author::position;
use typecore_doc::Files;
use typecore_registry::SourceEdit;
use typeslides_doc::CONFIG;
use typeslides_registry::Registry;
use typeslides_registry::contract::files::{
    ChangesFile, ContractFile, DesignFile, FormFile, to_file,
};
use typeslides_registry::contract::{DeckComponents, FOLDER, INDEX};

use typecore_lang::QueryError;

pub use upgrade::{TeamStep, TeamUpgrade, team_upgrade_edits, updatable_team_components};

/// One component of a team library: its published contract versions and, by design, its
/// published design versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamComponent {
    pub component: String,
    /// The label its current contract gives it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The published contract versions, oldest first.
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
    let mut out: BTreeMap<String, TeamComponent> = BTreeMap::new();
    for path in team.keys() {
        let Some((component, file)) = team_file(path) else {
            continue;
        };
        let entry = out
            .entry(component.to_string())
            .or_insert_with(|| TeamComponent {
                component: component.to_string(),
                label: None,
                versions: Vec::new(),
                designs: BTreeMap::new(),
            });
        match file {
            TeamFile::Contract(Some(v)) => entry.versions.push(v),
            TeamFile::Contract(None) => {
                entry.label = json::<ContractFile>(team, path)?.label;
            }
            TeamFile::Design(id, Some(v), "json") => {
                entry.designs.entry(id).or_default().push(v);
            }
            TeamFile::Design(..) | TeamFile::Strings(_) => {}
        }
    }
    for c in out.values_mut() {
        c.versions.sort_unstable();
        for versions in c.designs.values_mut() {
            versions.sort_unstable();
        }
    }
    Ok(out.into_values().collect())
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

/// What copying a team component into a deck writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamCopy {
    /// The deck's files: the component's records, modules and text, the tag's constant in
    /// `components/index.ts`, and the pins in `.typeslides/config.json`.
    pub edits: Vec<SourceEdit>,
    /// The design versions copied, by design id.
    pub designs: BTreeMap<String, u32>,
}

/// The edits that copy version `version` of `component` from the team library `library`, whose
/// files are `team`, into the deck whose files are `deck`: the contract of that version, the
/// latest published version of each design that takes it, and the component's text, as the
/// deck's `components/<component>/`; the tag's constant in `components/index.ts`; and the
/// pins `{ "team": library, "version": n }` of the contract and each design.
pub fn team_copy_edits(
    deck: &Files,
    library: &str,
    team: &Files,
    component: &str,
    version: u32,
) -> Result<TeamCopy, QueryError> {
    let folder = format!("{FOLDER}/{component}");
    let contract_path = format!("{folder}/component.{version}.json");
    if !team.contains_key(&contract_path) {
        return Err(QueryError::edit(format!(
            "{library} has published no version {version} of {component}"
        )));
    }
    let mut edits = Vec::new();
    edits.push(write(
        deck,
        &format!("{folder}/component.json"),
        text(team, &contract_path)?.to_string(),
    ));
    let designs = designs_at(team, component, version)?;
    let strings = team.keys().filter_map(|path| match team_file(path) {
        Some((c, TeamFile::Strings(locale))) if c == component => Some(locale),
        _ => None,
    });
    if designs.is_empty() {
        return Err(QueryError::edit(format!(
            "{library} has no published design of {component} that takes version {version}"
        )));
    }
    for (id, v) in &designs {
        let mut record: DesignFile = json(team, &format!("{folder}/designs/{id}.{v}.json"))?;
        if let FormFile::Tree(_) = record.form {
            // The deck's copy is the current file of its design, its module beside it.
            record.form = FormFile::Tree(format!("{id}.tsx"));
            let module = text(team, &format!("{folder}/designs/{id}.{v}.tsx"))?;
            edits.push(write(
                deck,
                &format!("{folder}/designs/{id}.tsx"),
                module.to_string(),
            ));
        }
        edits.push(write(
            deck,
            &format!("{folder}/designs/{id}.json"),
            written(&record)?,
        ));
    }
    for locale in strings {
        let path = format!("{folder}/strings/{locale}.ftl");
        edits.push(write(deck, &path, text(team, &path)?.to_string()));
    }
    if let Some(edit) = index_edit(deck, component)? {
        edits.push(edit);
    }
    let mut pins = vec![(component.to_string(), version)];
    pins.extend(
        designs
            .iter()
            .map(|(id, v)| (format!("{component}/{id}"), *v)),
    );
    edits.push(config_edit(deck, library, &pins)?);
    Ok(TeamCopy { edits, designs })
}

/// The edit that names `component`'s tag in `components/index.ts`, `None` where it does.
fn index_edit(deck: &Files, component: &str) -> Result<Option<SourceEdit>, QueryError> {
    let line = format!("export const {component} = {component:?};\n");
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

/// What raising a team component's version writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TeamRaise {
    /// The team folder's files: the new version files and the current files.
    pub team: Vec<SourceEdit>,
    /// The deck's files: its copy's contract at the new version and its pins.
    pub deck: Vec<SourceEdit>,
    /// The contract version the deck now pins.
    pub version: u32,
    /// The design versions the deck now pins, by design id.
    pub designs: BTreeMap<String, u32>,
}

/// The edits that publish the deck's current `components/<component>/` into the team library
/// `library`, whose files are `team`, as the next version: a contract or design that differs
/// from its latest published version (or has none) is written as `component.<n + 1>.json` or
/// `designs/<design>.<n + 1>.json|tsx` with `summary` as its changes after the first version,
/// the folder's current files take the deck's, and the deck's copy and pins move to the
/// versions written. A deck design of a library component is no team component and is refused.
pub fn team_raise_edits(
    deck: &Files,
    library: &str,
    team: &Files,
    component: &str,
    summary: &str,
) -> Result<TeamRaise, QueryError> {
    let folder = format!("{FOLDER}/{component}");
    let deck_contract_path = format!("{folder}/component.json");
    if !deck.contains_key(&deck_contract_path) {
        return Err(QueryError::edit(format!(
            "the deck declares no component {component}: {deck_contract_path} is missing"
        )));
    }
    let published = team_components(team)?
        .into_iter()
        .find(|c| c.component == component);
    let latest = published.as_ref().and_then(|c| c.versions.last().copied());
    let mut contract: ContractFile = json(deck, &deck_contract_path)?;
    let changes = |n: u32| {
        (n > 1).then(|| ChangesFile {
            summary: summary.to_string(),
            renames: Vec::new(),
            removed: Vec::new(),
            values: Vec::new(),
        })
    };
    let mut team_edits = Vec::new();
    let mut deck_edits = Vec::new();
    // The contract: a new version where it differs from the latest published one.
    let version = match latest {
        Some(n) => {
            let mut before: ContractFile = json(team, &format!("{folder}/component.{n}.json"))?;
            before.version = contract.version;
            before.changes = contract.changes.clone();
            if before == contract { n } else { n + 1 }
        }
        None => 1,
    };
    if latest != Some(version) {
        contract.version = version;
        contract.changes = changes(version);
        let text = written(&contract)?;
        team_edits.push(write(
            team,
            &format!("{folder}/component.{version}.json"),
            text.clone(),
        ));
        team_edits.push(write(
            team,
            &format!("{folder}/component.json"),
            text.clone(),
        ));
        deck_edits.push(write(deck, &deck_contract_path, text));
    }
    // Each design of the deck's copy.
    let mut designs = BTreeMap::new();
    let ids: BTreeSet<String> = deck
        .keys()
        .filter_map(|p| match team_file(p) {
            Some((c, TeamFile::Design(id, None, "json"))) if c == component => Some(id),
            _ => None,
        })
        .collect();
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
        let same = match last {
            Some(n) => {
                let mut before: DesignFile =
                    json(team, &format!("{folder}/designs/{id}.{n}.json"))?;
                before.version = record.version;
                before.changes = record.changes.clone();
                before.form = record.form.clone();
                let before_module = team
                    .get(&format!("{folder}/designs/{id}.{n}.tsx"))
                    .map(|_| text(team, &format!("{folder}/designs/{id}.{n}.tsx")))
                    .transpose()?;
                before == record && before_module == module
            }
            None => false,
        };
        let v = match (last, same) {
            (Some(n), true) => n,
            (Some(n), false) => n + 1,
            (None, _) => 1,
        };
        designs.insert(id.clone(), v);
        if same {
            continue;
        }
        record.version = v;
        record.changes = changes(v);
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
    for (path, bytes) in deck {
        if let Some((c, TeamFile::Strings(_))) = team_file(path)
            && c == component
            && team.get(path) != Some(bytes)
        {
            team_edits.push(write(team, path, text(deck, path)?.to_string()));
        }
    }
    let mut pins = vec![(component.to_string(), version)];
    pins.extend(
        designs
            .iter()
            .map(|(id, v)| (format!("{component}/{id}"), *v)),
    );
    deck_edits.push(config_edit(deck, library, &pins)?);
    Ok(TeamRaise {
        team: team_edits,
        deck: deck_edits,
        version,
        designs,
    })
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
