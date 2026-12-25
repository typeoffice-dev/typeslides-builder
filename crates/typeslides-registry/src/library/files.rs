//! The files a component is declared in (`docs/design/component-model.md`, the library
//! package): `components/<component>/component.json`, its contract, and
//! `designs/<design>.json`, each design's record. A library package, a team library folder and
//! a deck folder write them in one format; a deck reads its own while it builds, and its
//! components are document components ([`DeckComponents`](crate::contract::DeckComponents)).
//! Writing them back keeps a field at its default out of the file.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::contract::{Gallery, Level, RoleKind};
use crate::plan::{PatternIntent, Relation};

fn is_false(b: &bool) -> bool {
    !*b
}

/// What a version changed against the one before it (`docs/design/deck-inputs.md`, the
/// versions of shared components): the English summary an agent reads and the props that
/// changed name, vanished or changed meaning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesFile {
    pub summary: String,
    /// Props that changed name: a call written with `from` is written with `to`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renames: Vec<RenameFile>,
    /// Props the version no longer has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    /// Values of a prop that changed meaning: a call that wrote `from` writes `to`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ValueMapFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameFile {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValueMapFile {
    pub prop: String,
    pub from: Value,
    pub to: Value,
}

/// What the `changes` of a version state that its records do not bear out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeFaults {
    /// Every one of them, as a finding tells it.
    pub messages: Vec<String>,
    /// The renames among them by the old name, each with what is wrong with it: a call that
    /// writes the old name has no new one to be written with.
    pub renames: BTreeMap<String, String>,
}

/// Checks `changes`, which version `version` states, against the props it takes, `now`, and
/// those the version before it took, `before` (`None` for version 1, which states no changes):
/// every later version states them, and what they name exists on the side it belongs to. The
/// records of a library package are checked by it when the package is built, those of a team's
/// folder when a deck moves to them.
pub fn change_faults(
    version: u32,
    changes: Option<&ChangesFile>,
    before: Option<&BTreeSet<&str>>,
    now: &BTreeSet<&str>,
) -> ChangeFaults {
    let mut out = ChangeFaults::default();
    let (Some(before), true) = (before, version > 1) else {
        if changes.is_some() {
            out.messages
                .push("version 1 has no earlier version, so it states no changes".into());
        }
        return out;
    };
    let earlier = version - 1;
    let Some(changes) = changes else {
        out.messages.push(format!(
            "version {version} states no `changes`: a version states what it changed against version {earlier}"
        ));
        return out;
    };
    if changes.summary.trim().is_empty() {
        out.messages
            .push("the summary of `changes` is empty".into());
    }
    for RenameFile { from, to } in &changes.renames {
        let mut faults = Vec::new();
        if !before.contains(from.as_str()) || before.contains(to.as_str()) && from != to {
            faults.push(format!(
                "renames {from} to {to}, and version {earlier} has no prop {from} or already has {to}"
            ));
        }
        if !now.contains(to.as_str()) || now.contains(from.as_str()) {
            faults.push(format!(
                "renames {from} to {to}, and version {version} has no prop {to} or still has {from}"
            ));
        }
        if !faults.is_empty() {
            out.renames.insert(from.clone(), faults.join("; "));
            out.messages.append(&mut faults);
        }
    }
    for name in &changes.removed {
        if !before.contains(name.as_str()) || now.contains(name.as_str()) {
            out.messages.push(format!(
                "removes {name}, and version {earlier} has no such prop or version {version} still has it"
            ));
        }
    }
    for map in &changes.values {
        let ValueMapFile { prop, from, to } = map;
        if !now.contains(prop.as_str()) {
            out.messages.push(format!(
                "maps values of {prop}, which version {version} lacks"
            ));
        }
        if from == to {
            out.messages
                .push(format!("maps a value of {prop} to itself"));
        }
    }
    out
}

/// A contract file, `components/<component>/component.json` and its published versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContractFile {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The component tag.
    pub id: String,
    /// The contract's version, from 1.
    #[schemars(range(min = 1))]
    pub version: u32,
    pub level: Level,
    /// A deck contract's label; the library's comes from its strings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// One line, in English, for an agent.
    pub summary: String,
    pub gallery: Gallery,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<Gallery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<Relation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intents: Vec<PatternIntent>,
    /// Search words, in English.
    pub keywords: Vec<String>,
    pub roles: Vec<RoleFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<PropFile>,
    /// What a call inserted from a gallery states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insert: Option<InsertFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholders: Option<PlaceholdersFile>,
    pub default_design: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mappings: Vec<MappingFile>,
    /// What this version changed against the one before it; absent for version 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<ChangesFile>,
}

impl ContractFile {
    /// The role named `name`.
    pub fn role(&self, name: &str) -> Option<&RoleFile> {
        self.roles.iter().find(|r| r.name == name)
    }

    /// The setting named `name`.
    pub fn setting(&self, name: &str) -> Option<&PropFile> {
        self.settings.iter().find(|s| s.name == name)
    }

    /// The props a call of this contract takes: its roles written as props and its settings.
    pub fn prop_names(&self) -> BTreeSet<&str> {
        let roles = self.roles.iter().filter(|role| !role.children);
        let settings = self.settings.iter().map(|setting| setting.name.as_str());
        roles
            .map(|role| role.name.as_str())
            .chain(settings)
            .collect()
    }

    /// What `insert` states that a call of this contract does not take: a setting it does not
    /// have, or a size in a direction a setting of its own sets.
    pub(crate) fn insert_faults(&self, insert: &InsertFile) -> Vec<String> {
        let unknown = insert
            .settings
            .keys()
            .filter(|name| self.setting(name).is_none())
            .map(|name| format!("its insert writes {name}, which is no setting"));
        let taken = [("width", &insert.width), ("height", &insert.height)]
            .into_iter()
            .filter(|(name, size)| size.is_some() && self.setting(name).is_some())
            .map(|(name, _)| {
                format!("its insert sizes the block by {name}, which is a setting of its own")
            });
        unknown.chain(taken).collect()
    }
}

/// What a call inserted from a gallery states besides its design and its roles. Only a new call
/// is written from it: a call already in a deck draws the same whatever it says, so it is
/// declared in the current contract file alone and a change of it raises no version.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InsertFile {
    /// The size the block stands at; a direction left out is the one its content gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<String>,
    /// Values of settings: of every setting the contract requires, and of any other whose
    /// default does not suit a new block.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, Value>,
}

/// One role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoleFile {
    /// The prop the role is written in; empty for the item of a list of plain values.
    pub name: String,
    pub kind: RoleKind,
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
    /// The role is written as the call's children.
    #[serde(default, skip_serializing_if = "is_false")]
    pub children: bool,
    /// A list's item structure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<RoleFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<u32>,
    /// A component role's accepted components.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chars: Option<u32>,
    /// The prop's TypeScript type; an item role of a list has none.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<TypeFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<UnitName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<RangeFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<DeckName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// One setting or design setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PropFile {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<UnitName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<RangeFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<DeckName>,
    pub description: String,
}

/// A TypeScript type: a name (`string`, `Length`), string literals, an array, a union, an
/// object, or the residue of a complex type's props.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum TypeFile {
    Name(String),
    Literals { literals: Vec<String> },
    Array { array: Box<TypeFile> },
    Union { union: Vec<TypeFile> },
    Object { object: Vec<FieldFile> },
    Residue { residue: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldFile {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    #[serde(rename = "type")]
    pub ty: TypeFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RangeFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum UnitName {
    Length,
    FontSize,
    Percent,
    Angle,
    Seconds,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DeckName {
    LayoutId,
    PlaceholderType,
    PlaceholderIdx,
    ShapeKey,
    SlideKey,
    ThemeColor,
    FontName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum GroupName {
    Required,
    Common,
    Advanced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceholdersFile {
    /// The placeholder types its designs fill, each as often as they fill it.
    pub fills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MappingFile {
    pub target: String,
    /// `[role path here, role path in the target]`.
    pub pairs: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub warns: bool,
    /// `[setting of the target, value written for it]`: the value a swap writes for a
    /// setting the target requires and the call holds none to carry to, as a string.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<(String, String)>,
}

/// A design file, `components/<component>/designs/<design>.json` and its published versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesignFile {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub component: String,
    pub id: String,
    #[schemars(range(min = 1))]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub form: FormFile,
    #[schemars(range(min = 1))]
    pub requires_contract: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renders: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub limits: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<PropFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_type: Option<String>,
    /// What this version changed against the one before it; absent for version 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<ChangesFile>,
    /// A kit design's: the library designs of its component it stands for, which a call of
    /// one of them is swapped from when the kit is applied, the first the one a call returns
    /// to when no kit is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
}

/// What a design is: a TSX module beside its record (`ring.tsx`), a registry expansion, or
/// values over a design of the same component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum FormFile {
    Tree(String),
    Native(String),
    Values {
        base: String,
        values: BTreeMap<String, Value>,
    },
}

/// Whose design records a design schema describes: a library package's and a deck's, or a
/// kit's, which alone names the library designs it replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignRecords {
    Package,
    Kit,
}

/// The JSON schema of the design records of `records`, as the text of a file: a package's
/// takes no `replaces`, so the schema refuses what the generate step refuses.
pub fn design_schema(records: DesignRecords) -> String {
    let mut schema = schemars::schema_for!(DesignFile).to_value();
    if records == DesignRecords::Package
        && let Some(Value::Object(props)) = schema.get_mut("properties")
    {
        props.remove("replaces");
    }
    format!("{schema:#}\n")
}

/// `value` as the text of a JSON file: two-space indented, a newline at the end.
pub fn to_file<T: Serialize>(value: &T) -> serde_json::Result<String> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    Ok(text)
}
