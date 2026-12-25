//! Kits (`docs/design/component-model.md`, 「키트」): a package of designs drawn in one look, a
//! theme and master with its slide layouts, slide pattern designs and component designs, that
//! declares no contract.
//!
//! ```text
//! <kit>/
//!   kit.json                          name, publisher, version, locales, contract versions, typefaces, cover, defaults
//!   master.tsx                        its default export a function component drawing one <Master>
//!   components/<component>/designs/<design>.json|tsx
//!   patterns/<pattern>/designs/<design>.json|tsx
//!   strings/<locale>.ftl              the kit's label and its designs' labels
//!   <any file above>.<version>.<ext>  a published version, never edited
//! ```
//!
//! A deck that applies a kit copies the files of the version it applies, under their plain
//! names, into `kits/<kit>/`, and records the version in the `kits` of its config. A call names
//! a kit design `"<kit>/<design>"`; the deck's components read the copy's designs as designs of
//! the library contract they draw ([`DeckComponents`](crate::contract::DeckComponents)), so a
//! deck builds from its own files wherever it is copied. What a kit's records break is
//! `kit-invalid`, each finding named by a stable [`KitReason`] so a screen states it in its own
//! language.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_model::assets::DocumentFiles;

use crate::Registry;
use crate::contract::Level;
use crate::deck_records::{Record, RecordCache};
use crate::library::files::DesignFile;
use crate::library::pins::CONFIG;
use typecore_registry::{Code, Diagnostic, Source};

/// The folder of a deck's kit copies.
pub const KITS: &str = "kits";

/// A kit's record, at the kit folder's root.
pub const KIT_FILE: &str = "kit.json";

/// A kit's master module, at the kit folder's root.
pub const MASTER: &str = "master.tsx";

/// The most characters of a kit's publisher, which a screen shows in one line.
pub const PUBLISHER_CHARS: usize = 100;

/// The folders a kit's designs stand in, with the level of the contracts each holds.
pub const DESIGN_FOLDERS: &[(&str, Level)] =
    &[("components", Level::Block), ("patterns", Level::Slide)];

/// `kit.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KitFile {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The kit's name: lowercase letters, digits and hyphens, a letter first. A deck's copy
    /// stands in `kits/<name>/` and its designs are named `"<name>/<design>"`.
    pub name: String,
    /// Who made the kit, as a person reads it (「SimpleCORE」): one line of at
    /// most 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// The kit's version, from 1; the published files of it are `<file>.<version>.<ext>`.
    #[schemars(range(min = 1))]
    pub version: u32,
    /// The language the kit's text is written in first.
    pub source_locale: String,
    /// Every language the kit's strings hold.
    pub locales: Vec<String>,
    /// The least contract version of each library component the kit designs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requires: BTreeMap<String, u32>,
    /// The typefaces the kit's master and designs name, which a deck gets on its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typefaces: Vec<TypefaceFile>,
    /// The slide a gallery shows for the kit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<CoverFile>,
    /// The design each component's calls take when the kit has none that replaces their
    /// design, by component.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub defaults: BTreeMap<String, String>,
}

/// One typeface a kit names: what it is called and where it is got, never the font itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TypefaceFile {
    pub family: String,
    pub weights: Vec<u16>,
    /// The licence, as an SPDX identifier (`OFL-1.1`).
    pub license: String,
    /// Where the typeface is got.
    pub source: String,
}

/// The cover slide of a kit: a slide pattern and the kit's design of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverFile {
    pub component: String,
    pub design: String,
}

macro_rules! reasons {
    ($($variant:ident = $id:literal, $template:literal;)*) => {
        /// Why a kit is `kit-invalid`: a closed list, each a stable identifier a screen keys its
        /// own text by, with the English text an agent reads.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
        #[serde(rename_all = "kebab-case")]
        pub enum KitReason {
            $($variant,)*
        }

        impl KitReason {
            /// Every reason.
            pub const ALL: &'static [KitReason] = &[$(KitReason::$variant,)*];

            /// The reason's identifier.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(KitReason::$variant => $id,)*
                }
            }

            /// The English text, its values in braces.
            pub fn template(self) -> &'static str {
                match self {
                    $(KitReason::$variant => $template,)*
                }
            }
        }
    };
}

reasons! {
    RecordMissing = "record-missing", "the kit has no kit.json";
    RecordUnreadable = "record-unreadable", "kit.json does not read: {reason}";
    NameInvalid = "name-invalid", "{name} is no kit name: write lowercase letters, digits and hyphens, a letter first, and no name Windows keeps for a device";
    PublisherInvalid = "publisher-invalid", "the publisher is longer than {most} characters or is not one line of text";
    FolderMismatch = "folder-mismatch", "the kit is named {name} and its copy stands in kits/{folder}";
    LocaleMissing = "locale-missing", "the source locale {locale} is not among the kit's locales";
    MasterMissing = "master-missing", "the kit has no master.tsx";
    MasterExport = "master-export", "master.tsx exports no master component {export}";
    MasterInvalid = "master-invalid", "{export} of master.tsx draws no one Master: {reason}";
    ImportScope = "import-scope", "{file} imports {specifier}: a kit's modules import @typeslides/components and @typeslides/library only";
    ContractUnknown = "contract-unknown", "design {design} is of {component}, which is no contract of the library";
    FolderLevel = "folder-level", "design {design} of {component} stands in {folder}, the folder for contracts of the other level";
    ReplacesUnknown = "replaces-unknown", "design {design} of {component} replaces {replaced}, which is no library design of it";
    ReplacesOverlap = "replaces-overlap", "designs {design} and {other} of {component} both replace {replaced}";
    DefaultUnknown = "default-unknown", "the default design {design} of {component} is no design of the kit";
    RequiresMissing = "requires-missing", "the kit designs {component} and states no contract version of it in requires";
    RequiresUnknown = "requires-unknown", "the kit requires contract version {version} of {component}, which the library does not have";
    RequiresBelow = "requires-below", "design {design} of {component} needs contract version {version}, above the {requires} the kit requires";
    CoverInvalid = "cover-invalid", "the cover names design {design} of {component}, which is no slide pattern design of the kit";
    FileName = "file-name", "{file} has a name no file of a kit may have: write letters, digits, underscores and hyphens, a letter or a digit first, and no name Windows keeps for a device";
    FileTwice = "file-twice", "{file} and {other} are one file where letter case does not count";
    FontFile = "font-file", "{file} is a font: a kit names its typefaces in kit.json and holds no font file";
    VersionUnpublished = "version-unpublished", "version {version} of the kit has no published copy of {file}";
    VersionChanged = "version-changed", "{file} differs from its published copy of version {version}";
    VersionStated = "version-stated", "{file} states version {stated}, not {version}";
    ConfigMissing = "config-missing", "the deck copies kit {name}, and the deck config's kits names no version of it";
    CopyMissing = "copy-missing", "the deck config's kits names {name}, and the deck has no copy kits/{name}/kit.json";
    VersionMismatch = "version-mismatch", "the deck config pins kit {name} at version {version}, and its copy is version {copied}";
}

/// One rule a kit breaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KitFinding {
    pub reason: KitReason,
    /// The file the finding stands at: from the kit folder for a kit, from the deck folder for
    /// a deck's copy.
    pub file: String,
    /// The values the reason's text names, by name.
    pub values: Vec<(String, String)>,
}

impl KitFinding {
    /// A finding of `reason` at `file`, its values given by [`with`](Self::with).
    pub fn at(reason: KitReason, file: impl Into<String>) -> Self {
        KitFinding {
            reason,
            file: file.into(),
            values: Vec::new(),
        }
    }

    /// This finding with the value `name` of its reason's text.
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.values.push((name.to_string(), value.into()));
        self
    }

    /// The value named `name`.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The reason's English text with its values filled in.
    pub fn message(&self) -> String {
        let mut out = self.reason.template().to_string();
        for (name, value) in &self.values {
            out = out.replace(&format!("{{{name}}}"), value);
        }
        out
    }

    /// This finding as a `kit-invalid` error at its file: `actual` the reason's identifier,
    /// `expected` its values in order.
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(Code::KitInvalid, self.message())
            .actual(self.reason.as_str())
            .expected(self.values.iter().map(|(_, v)| v.clone()))
            .at(Some(Source {
                file: self.file.clone(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
            }))
    }

    /// This finding with its file written from the deck folder, for a copy at `kits/<folder>/`.
    fn in_copy(mut self, folder: &str) -> Self {
        self.file = format!("{KITS}/{folder}/{}", self.file);
        self
    }
}

/// Whether `name`, in lowercase, is one Windows keeps for a device, whatever ending follows it:
/// a file of that name is not written there, the device is.
fn is_device_name(name: &str) -> bool {
    let numbered = |port: &str| {
        let number = name.strip_prefix(port);
        number.is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(name, "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

/// Whether `name` is one a folder or a file of a kit may have, without its endings: ASCII
/// letters, digits, `_` and `-`, a letter or a digit first, and no device's. Every system reads
/// it as one step of a path, and a module's source holds it as it is.
fn is_entry_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        && !is_device_name(&name.to_ascii_lowercase())
}

/// Whether `publisher` is one a kit may state: one line of at most [`PUBLISHER_CHARS`]
/// characters, none of them a sign that changes how the text around it reads.
pub fn is_publisher(publisher: &str) -> bool {
    // The marks that turn the direction of all that follows them.
    let turns = |c: char| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    publisher.chars().count() <= PUBLISHER_CHARS
        && !publisher.chars().any(|c| turns(c) || breaks(c))
}

/// Whether `name` is a kit name: lowercase letters, digits and hyphens, a letter first, and no
/// name Windows keeps for a device.
pub fn is_kit_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.ends_with('-')
        && !is_device_name(name)
}

/// The name of the master component a kit's `master.tsx` exports: the kit's name in
/// PascalCase and `Master` (`harbor-blue` → `HarborBlueMaster`).
pub fn master_export(kit: &str) -> String {
    let mut out = String::new();
    for part in kit.split('-') {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out.push_str("Master");
    out
}

/// The design id a call writes for `design` of `kit`: `"<kit>/<design>"`.
pub fn design_id(kit: &str, design: &str) -> String {
    format!("{kit}/{design}")
}

/// The kit and the kit-local design of a design id a call writes, `None` for an id that names
/// no kit design.
pub fn split_design(id: &str) -> Option<(&str, &str)> {
    let (kit, design) = id.split_once('/')?;
    (is_kit_name(kit) && !design.is_empty() && !design.contains('/')).then_some((kit, design))
}

/// A file of a kit folder, by what its path says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KitEntry<'p> {
    Record,
    Master,
    /// A design record or module: the folder, its component and the design id, and whether
    /// it is the module.
    Design {
        folder: &'p str,
        component: &'p str,
        design: &'p str,
        module: bool,
    },
    Strings(&'p str),
}

impl KitEntry<'_> {
    /// Whether the names the kit's author chose in it are ones a file of a kit may have.
    fn is_named(&self) -> bool {
        match self {
            KitEntry::Record | KitEntry::Master => true,
            KitEntry::Design {
                component, design, ..
            } => is_entry_name(component) && is_entry_name(design),
            KitEntry::Strings(locale) => is_entry_name(locale),
        }
    }
}

/// What `path`, from a kit folder, is; `None` for a file the format does not name, and for one
/// whose name is none a file of a kit may have. Every reader and writer of a kit's files, those
/// of a folder, a ZIP file, a list, the app's own copy and a deck's, judges a path by this alone.
pub fn kit_entry(path: &str) -> Option<KitEntry<'_>> {
    entry_at(path).filter(KitEntry::is_named)
}

/// Whether `path`, from a kit folder, is of a file of the kit ([`kit_entry`]) or of a published
/// version of one.
pub fn is_kit_file(path: &str) -> bool {
    kit_entry(&current_of(path)).is_some()
}

/// `path` without the version of a published file.
fn current_of(path: &str) -> String {
    published_of(path).map_or_else(|| path.to_string(), |(current, _)| current)
}

/// What `path` is by its place in a kit folder, whatever the names in it.
fn entry_at(path: &str) -> Option<KitEntry<'_>> {
    match path.split('/').collect::<Vec<_>>().as_slice() {
        [KIT_FILE] => Some(KitEntry::Record),
        [MASTER] => Some(KitEntry::Master),
        ["strings", file] => file.strip_suffix(".ftl").map(KitEntry::Strings),
        [folder, component, "designs", file] if DESIGN_FOLDERS.iter().any(|(f, _)| f == folder) => {
            let (design, module) = match (file.strip_suffix(".json"), file.strip_suffix(".tsx")) {
                (Some(d), _) => (d, false),
                (_, Some(d)) => (d, true),
                _ => return None,
            };
            Some(KitEntry::Design {
                folder,
                component,
                design,
                module,
            })
        }
        _ => None,
    }
}

/// The plain path and the version of a published file `<stem>.<version>.<ext>`; `None` for a
/// file that is not one.
pub fn published_of(path: &str) -> Option<(String, u32)> {
    let (dir, name) = match path.rsplit_once('/') {
        Some((d, n)) => (Some(d), n),
        None => (None, path),
    };
    let mut parts: Vec<&str> = name.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let version: u32 = parts[1].parse().ok().filter(|v| *v > 0)?;
    // One version is written one way, so no two files are the same version of one.
    if !parts[1].bytes().all(|b| b.is_ascii_digit()) || parts[1].starts_with('0') {
        return None;
    }
    parts.remove(1);
    let plain = parts.join(".");
    Some((
        match dir {
            Some(d) => format!("{d}/{plain}"),
            None => plain,
        },
        version,
    ))
}

/// The finding of the file `file` that is one with the file `other` where letter case does not
/// count, or that stands twice in what the kit was read from.
pub fn twice(file: &str, other: &str) -> KitFinding {
    KitFinding::at(KitReason::FileTwice, file)
        .with("file", file)
        .with("other", other)
}

/// Whether `path` names a font file.
fn is_font(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".ttf", ".otf", ".ttc", ".otc", ".woff", ".woff2"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// One design of a kit.
#[derive(Debug, Clone, PartialEq)]
pub struct KitDesign {
    /// The folder it stands in (`components`, `patterns`) and the component it draws.
    pub folder: String,
    pub component: String,
    pub id: String,
    /// The record, `None` where it does not read; the deck's components report why.
    pub record: Option<DesignFile>,
}

/// A kit read from its files: a kit folder, or a deck's copy of one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kit {
    /// The kit's files the format names, by path from the kit folder: the current files, and
    /// any published version beside them.
    files: BTreeMap<String, Vec<u8>>,
    /// The record, where `kit.json` reads.
    pub record: Option<KitFile>,
    /// Why `kit.json` does not read, where it does not.
    unreadable: Option<String>,
    /// The designs, by component and id.
    pub designs: BTreeMap<(String, String), KitDesign>,
    /// The font files among the kit's files.
    fonts: Vec<String>,
    /// The files that stand where the format has one, under a name no file of a kit may have.
    misnamed: Vec<String>,
}

impl Kit {
    /// The kit whose files are `files`, by path from the kit folder.
    pub fn of_paths<'p>(files: impl IntoIterator<Item = (&'p str, &'p [u8])>) -> Kit {
        let mut kit = Kit::default();
        for (path, bytes) in files {
            if is_font(path) {
                kit.fonts.push(path.to_string());
                continue;
            }
            if is_kit_file(path) {
                kit.files.insert(path.to_string(), bytes.to_vec());
            } else if entry_at(&current_of(path)).is_some() {
                kit.misnamed.push(path.to_string());
            }
        }
        if let Some(bytes) = kit.files.get(KIT_FILE) {
            match serde_json::from_slice::<KitFile>(bytes) {
                Ok(r) => kit.record = Some(r),
                Err(e) => kit.unreadable = Some(e.to_string()),
            }
        }
        for (path, bytes) in &kit.files {
            if let Some(KitEntry::Design {
                folder,
                component,
                design,
                module: false,
            }) = kit_entry(path)
            {
                kit.designs.insert(
                    (component.to_string(), design.to_string()),
                    KitDesign {
                        folder: folder.to_string(),
                        component: component.to_string(),
                        id: design.to_string(),
                        record: serde_json::from_slice(bytes).ok(),
                    },
                );
            }
        }
        kit
    }

    /// The copy at `kits/<folder>/` among a deck's `files`.
    pub fn of_copy(files: &dyn DocumentFiles, folder: &str) -> Kit {
        let prefix = format!("{KITS}/{folder}/");
        let read: Vec<(String, Vec<u8>)> = files
            .paths_under(&prefix)
            .filter_map(|p| p.strip_prefix(&prefix).map(|rest| (p, rest)))
            .filter_map(|(p, rest)| Some((rest.to_string(), files.read(p).ok()?.to_vec())))
            .collect();
        Kit::of_paths(read.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
    }

    /// The kit's name, where its record reads.
    pub fn name(&self) -> Option<&str> {
        self.record.as_ref().map(|r| r.name.as_str())
    }

    /// The kit's current files, by path from the kit folder, without the published versions.
    pub fn current(&self) -> BTreeMap<&str, &[u8]> {
        self.files
            .iter()
            .filter(|(p, _)| published_of(p).is_none())
            .map(|(p, b)| (p.as_str(), b.as_slice()))
            .collect()
    }

    /// The published files of `version`, by their plain paths.
    pub fn published(&self, version: u32) -> BTreeMap<String, &[u8]> {
        self.files
            .iter()
            .filter_map(|(p, b)| {
                let (plain, v) = published_of(p)?;
                (v == version).then_some((plain, b.as_slice()))
            })
            .collect()
    }

    /// The files a deck copies of the kit's version: the published files of the version
    /// its record states, under their plain names.
    pub fn copy(&self) -> BTreeMap<String, Vec<u8>> {
        let Some(version) = self.record.as_ref().map(|r| r.version) else {
            return BTreeMap::new();
        };
        self.published(version)
            .into_iter()
            .map(|(p, b)| (p, b.to_vec()))
            .collect()
    }

    /// The design `id` of `component`.
    pub fn design(&self, component: &str, id: &str) -> Option<&KitDesign> {
        self.designs.get(&(component.to_string(), id.to_string()))
    }

    /// The kit design that replaces the library design `library` of `component`.
    pub fn replacing(&self, component: &str, library: &str) -> Option<&KitDesign> {
        self.designs.values().find(|d| {
            d.component == component
                && d.record
                    .as_ref()
                    .is_some_and(|r| r.replaces.iter().any(|x| x == library))
        })
    }

    /// The kit design `component`'s calls take: the one that replaces `library`, else the
    /// kit's default design of `component`.
    pub fn design_for(&self, component: &str, library: &str) -> Option<&KitDesign> {
        self.replacing(component, library).or_else(|| {
            let id = self.record.as_ref()?.defaults.get(component)?;
            self.design(component, id)
        })
    }

    /// What the kit's records break: the record itself, its designs' contracts, replaces and
    /// defaults, the contract versions it requires, its cover, and the files it must not hold.
    /// The designs' own rules are the deck's components', and their conformance the checks'.
    pub fn findings(&self, registry: &Registry) -> Vec<KitFinding> {
        let mut out = Vec::new();
        for font in &self.fonts {
            out.push(KitFinding::at(KitReason::FontFile, font).with("file", font.clone()));
        }
        for file in &self.misnamed {
            out.push(KitFinding::at(KitReason::FileName, file).with("file", file.clone()));
        }
        let mut folded: BTreeMap<String, &str> = BTreeMap::new();
        for file in self.files.keys() {
            if let Some(other) = folded.insert(file.to_ascii_lowercase(), file) {
                out.push(twice(file, other));
            }
        }
        let Some(record) = &self.record else {
            out.push(match &self.unreadable {
                Some(reason) => KitFinding::at(KitReason::RecordUnreadable, KIT_FILE)
                    .with("reason", reason.clone()),
                None => KitFinding::at(KitReason::RecordMissing, KIT_FILE),
            });
            return out;
        };
        if !is_kit_name(&record.name) {
            out.push(
                KitFinding::at(KitReason::NameInvalid, KIT_FILE).with("name", record.name.clone()),
            );
        }
        if record
            .publisher
            .as_deref()
            .is_some_and(|p| !is_publisher(p))
        {
            out.push(
                KitFinding::at(KitReason::PublisherInvalid, KIT_FILE)
                    .with("most", PUBLISHER_CHARS.to_string()),
            );
        }
        if !record.locales.contains(&record.source_locale) {
            out.push(
                KitFinding::at(KitReason::LocaleMissing, KIT_FILE)
                    .with("locale", record.source_locale.clone()),
            );
        }
        if !self.files.contains_key(MASTER) {
            out.push(KitFinding::at(KitReason::MasterMissing, MASTER));
        }
        let record_path =
            |d: &KitDesign| format!("{}/{}/designs/{}.json", d.folder, d.component, d.id);
        let mut replaced: BTreeMap<(&str, &str), &str> = BTreeMap::new();
        let mut designed: BTreeSet<&str> = BTreeSet::new();
        for design in self.designs.values() {
            let file = record_path(design);
            let named = |reason| {
                KitFinding::at(reason, file.clone())
                    .with("component", design.component.clone())
                    .with("design", design.id.clone())
            };
            let Some(contract) = registry.contract(&design.component) else {
                out.push(named(KitReason::ContractUnknown));
                continue;
            };
            let level = DESIGN_FOLDERS
                .iter()
                .find(|(f, _)| *f == design.folder)
                .map(|(_, l)| *l);
            if level != Some(contract.level) {
                out.push(named(KitReason::FolderLevel).with("folder", design.folder.clone()));
                continue;
            }
            designed.insert(contract.id);
            let Some(r) = &design.record else { continue };
            for library in &r.replaces {
                if registry.design(contract.id, library).is_none() {
                    out.push(named(KitReason::ReplacesUnknown).with("replaced", library.clone()));
                    continue;
                }
                if let Some(other) = replaced.insert((contract.id, library.as_str()), &design.id) {
                    out.push(
                        named(KitReason::ReplacesOverlap)
                            .with("other", other.to_string())
                            .with("replaced", library.clone()),
                    );
                }
            }
            match record.requires.get(contract.id) {
                None => {}
                Some(requires) if r.requires_contract > *requires => out.push(
                    named(KitReason::RequiresBelow)
                        .with("version", r.requires_contract.to_string())
                        .with("requires", requires.to_string()),
                ),
                Some(_) => {}
            }
        }
        for component in &designed {
            if !record.requires.contains_key(*component) {
                out.push(
                    KitFinding::at(KitReason::RequiresMissing, KIT_FILE)
                        .with("component", component.to_string()),
                );
            }
        }
        for (component, version) in &record.requires {
            if registry.contract_version(component, *version).is_none() {
                out.push(
                    KitFinding::at(KitReason::RequiresUnknown, KIT_FILE)
                        .with("component", component.clone())
                        .with("version", version.to_string()),
                );
            }
        }
        for (component, design) in &record.defaults {
            if self.design(component, design).is_none() {
                out.push(
                    KitFinding::at(KitReason::DefaultUnknown, KIT_FILE)
                        .with("component", component.clone())
                        .with("design", design.clone()),
                );
            }
        }
        if let Some(cover) = &record.cover {
            let pattern = self
                .design(&cover.component, &cover.design)
                .is_some_and(|d| d.folder == "patterns");
            if !pattern {
                out.push(
                    KitFinding::at(KitReason::CoverInvalid, KIT_FILE)
                        .with("component", cover.component.clone())
                        .with("design", cover.design.clone()),
                );
            }
        }
        out
    }

    /// What the kit folder's published versions break: the version its record states has a
    /// published copy of every current file, the same bytes, and each published record states
    /// its own version.
    pub fn version_findings(&self) -> Vec<KitFinding> {
        let mut out = Vec::new();
        let Some(record) = &self.record else {
            return out;
        };
        let version = record.version;
        let published = self.published(version);
        for (path, bytes) in self.current() {
            match published.get(path) {
                None => out.push(
                    KitFinding::at(KitReason::VersionUnpublished, path)
                        .with("version", version.to_string())
                        .with("file", path),
                ),
                Some(copy) if *copy != bytes => out.push(
                    KitFinding::at(KitReason::VersionChanged, path)
                        .with("version", version.to_string())
                        .with("file", path),
                ),
                Some(_) => {}
            }
        }
        for (path, bytes) in &self.files {
            let Some((plain, v)) = published_of(path) else {
                continue;
            };
            if plain != KIT_FILE {
                continue;
            }
            let stated = serde_json::from_slice::<KitFile>(bytes).map(|r| r.version);
            if let Ok(stated) = stated
                && stated != v
            {
                out.push(
                    KitFinding::at(KitReason::VersionStated, path.clone())
                        .with("file", path.clone())
                        .with("stated", stated.to_string())
                        .with("version", v.to_string()),
                );
            }
        }
        out
    }
}

/// The versions of the kits a deck applies, by kit name: the `kits` object of its config.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct KitPins {
    entries: BTreeMap<String, u32>,
}

impl KitPins {
    /// The kits `config`, the text of a deck config, states: none when it has no `kits` or
    /// is not readable.
    pub fn of_config(config: &str) -> KitPins {
        serde_json::from_str::<serde_json::Value>(config)
            .ok()
            .and_then(|c| c.get("kits").cloned())
            .and_then(|k| serde_json::from_value::<KitPins>(k).ok())
            .unwrap_or_default()
    }

    /// The kits of the config among a deck's `files`.
    pub fn of_files(files: &dyn DocumentFiles) -> KitPins {
        files
            .read(CONFIG)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
            .map(|text| KitPins::of_config(&text))
            .unwrap_or_default()
    }

    /// The version the deck applies of `kit`.
    pub fn get(&self, kit: &str) -> Option<u32> {
        self.entries.get(kit).copied()
    }

    /// Every kit and its version, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u32)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), *v))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The folders of a deck's kit copies, `kits/<folder>/`, in name order.
pub fn copies(files: &dyn DocumentFiles) -> Vec<String> {
    let prefix = format!("{KITS}/");
    let mut out: BTreeSet<String> = BTreeSet::new();
    for path in files.paths_under(&prefix) {
        if let Some((folder, _)) = path.strip_prefix(&prefix).and_then(|r| r.split_once('/')) {
            out.insert(folder.to_string());
        }
    }
    out.into_iter().collect()
}

/// What a deck's kit copies break, as `kit-invalid` errors: a copy whose record does not read,
/// that holds a font, that stands in a folder other than its name, and a copy the config's
/// `kits` does not pin at the copy's version or pins with no copy. Each copy's `kit.json` is
/// read through the process-wide [`RecordCache`], so a build after an edit that touches no
/// `kit.json` parses none.
pub fn deck_findings(files: &dyn DocumentFiles) -> Vec<Diagnostic> {
    deck_findings_in(files, RecordCache::shared())
}

/// [`deck_findings`] through `cache`.
pub fn deck_findings_in(files: &dyn DocumentFiles, cache: &RecordCache) -> Vec<Diagnostic> {
    let pins = KitPins::of_files(files);
    let mut out = Vec::new();
    let folders = copies(files);
    for folder in &folders {
        // The copy holds the designs that passed their checks when the kit was applied, so
        // the rules of the kit's own content are its installation's; a deck checks that the
        // copy reads and is the version its config records, and its designs as its own.
        let prefix = format!("{KITS}/{folder}/");
        let mut found: Vec<KitFinding> = files
            .paths_under(&prefix)
            .filter_map(|p| p.strip_prefix(&prefix))
            .filter(|rest| is_font(rest))
            .map(|rest| KitFinding::at(KitReason::FontFile, rest).with("file", rest))
            .collect();
        let path = format!("{prefix}{KIT_FILE}");
        let record = files.id(&path).ok().and_then(|id| {
            cache.record(&path, id, || {
                let bytes = files.read(&path).ok()?;
                Some(Record::Kit(
                    serde_json::from_slice::<KitFile>(&bytes).map_err(|e| e.to_string()),
                ))
            })
        });
        let record = match record.as_deref() {
            None => {
                found.push(KitFinding::at(KitReason::RecordMissing, KIT_FILE));
                None
            }
            Some(Record::Kit(Err(reason))) => {
                found.push(
                    KitFinding::at(KitReason::RecordUnreadable, KIT_FILE)
                        .with("reason", reason.clone()),
                );
                None
            }
            Some(Record::Kit(Ok(r))) => Some(r.clone()),
            Some(_) => None,
        };
        if let Some(record) = &record {
            if !is_kit_name(&record.name) {
                found.push(
                    KitFinding::at(KitReason::NameInvalid, KIT_FILE)
                        .with("name", record.name.clone()),
                );
            }
            if record.name != *folder {
                found.push(
                    KitFinding::at(KitReason::FolderMismatch, KIT_FILE)
                        .with("name", record.name.clone())
                        .with("folder", folder.clone()),
                );
            }
            match pins.get(folder) {
                None => found.push(
                    KitFinding::at(KitReason::ConfigMissing, KIT_FILE).with("name", folder.clone()),
                ),
                Some(v) if v != record.version => found.push(
                    KitFinding::at(KitReason::VersionMismatch, KIT_FILE)
                        .with("name", folder.clone())
                        .with("version", v.to_string())
                        .with("copied", record.version.to_string()),
                ),
                Some(_) => {}
            }
        }
        out.extend(found.into_iter().map(|f| f.in_copy(folder).diagnostic()));
    }
    for (name, _) in pins.iter() {
        if !folders.iter().any(|f| f == name) {
            out.push(
                KitFinding::at(KitReason::CopyMissing, CONFIG)
                    .with("name", name)
                    .diagnostic(),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests;
