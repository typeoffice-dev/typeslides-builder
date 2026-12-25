//! Document components (`docs/design/component-model.md`, library components and document
//! components): the components a deck declares in its own folder, in the library package's
//! format, and the designs a deck makes of library components.
//!
//! ```text
//! components/
//!   index.ts                          the tags as name constants: export const KpiCard = "KpiCard";
//!   <component>/
//!     component.json                  the contract; absent for a library component's deck designs
//!     designs/<design>.json           the design record
//!     designs/<design>.tsx            a tree design's module, its default export the design
//!     strings/<locale>.ftl            text shown in place of the labels; no build reads it
//! ```
//!
//! The build reads these records from the deck's files: a deck component is evaluated, not
//! generated, so a deck with one builds wherever its folder is copied. The JSX runtime runs a
//! tree design of a call inside a frame at the call, so the call keeps its tag and props and
//! holds what the design drew as its children; the registry checks the call against the
//! contract and stands the drawing in its place ([`DeckComponents::splice`]). A deck design
//! of a library component that sets values over a library design expands through the
//! library. A record that breaks a rule of the format is `library-invalid`, its `actual` the
//! name the design gives the check (`contract-invalid`, `design-invalid`).
//!
//! A deck's copy of a kit (`docs/design/component-model.md`, 「키트」) holds designs of
//! library contracts in `kits/<kit>/components/<component>/designs/` and
//! `kits/<kit>/patterns/<pattern>/designs/`; each reads as a design `"<kit>/<design>"` of
//! that contract, and a values design's `base` names a design of the same kit before one of
//! the library. The kit's own records are [`kits`](crate::kits)'.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::Value;
use sha2::{Digest, Sha256};
use typecore_model::assets::{AssetId, DocumentFiles};

use crate::Registry;
use crate::contract::{
    ComponentContract, DESIGN_PROP, Gallery, Level, RoleKind, STANDARD_ROLES, accepts_cycle,
    role_file_accepts, role_meta_accepts,
};
use crate::deck_records::{Record, RecordCache};
use crate::kits::{self, KITS, KitFile};
use crate::library::files::{ContractFile, DesignFile, FormFile};
use crate::library::json_prop;
use crate::plan::PatternIntent;
use typecore_registry::diagnostic::nearest;
use typecore_registry::layout::ITEM_PROPS;
use typecore_registry::node::{Child, Node, Prop, Source};
use typecore_registry::{Code, Diagnostic};

/// The folder of a deck's components.
pub const FOLDER: &str = "components";

/// The deck module that names each component's tag as a constant.
pub const INDEX: &str = "components/index.ts";

/// The deck path of the contract of the deck component `tag`.
#[must_use]
pub fn contract_path(tag: &str) -> String {
    format!("{FOLDER}/{tag}/component.json")
}

/// The deck path of the record of the design `id` the deck makes of the component `tag`.
#[must_use]
pub fn design_path(tag: &str, id: &str) -> String {
    format!("{FOLDER}/{tag}/designs/{id}.json")
}

/// The props a call places what its design draws by: its box and its name, and every prop an
/// element inside a container takes. A design receives them with the roles and settings and
/// writes them where it places its drawing.
pub const PLACEMENT_PROPS: &[&str] = &["frame", "name"];

/// The host module that states which components the deck has (`deckComponents`), which every
/// component's own module imports first.
pub const RUNTIME_TABLE: &str = ".typeslides/components.js";

/// The host module that hands `tag`'s designs to the JSX runtime (`deckComponent`).
pub fn runtime_module(tag: &str) -> String {
    format!(".typeslides/components/{tag}.js")
}

/// The check names a record failure is reported with (`docs/design/component-model.md`,
/// conformance checks).
pub const CONTRACT_INVALID: &str = "contract-invalid";
pub const DESIGN_INVALID: &str = "design-invalid";

/// The components and designs a deck declares, read from its files, with what their records
/// break.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeckComponents {
    components: BTreeMap<String, DeckComponent>,
    kits: BTreeMap<String, DeckKit>,
    findings: Vec<Diagnostic>,
}

/// A kit whose copy the deck holds, as the copy's own files tell of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeckKit {
    /// The copy's record; `None` where it does not read, which
    /// [`deck_findings`](kits::deck_findings) reports.
    pub record: Option<KitFile>,
    /// The Fluent source of each `strings/<locale>.ftl`, by locale.
    pub strings: BTreeMap<String, String>,
}

impl DeckKit {
    /// The design the kit gives a call of `component` it has none for that replaces the call's.
    pub fn default_design(&self, component: &str) -> Option<&str> {
        let defaults = &self.record.as_ref()?.defaults;
        defaults.get(component).map(String::as_str)
    }
}

/// One folder `components/<tag>/`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckComponent {
    pub tag: String,
    /// The deck's contract; `None` for the deck's designs of the library contract `tag`.
    pub contract: Option<ContractFile>,
    /// The designs by id.
    pub designs: BTreeMap<String, DeckDesign>,
    /// The Fluent source of each `strings/<locale>.ftl`, by locale.
    pub strings: BTreeMap<String, String>,
    /// The SHA-256 of every record file and design module path, which an expansion of a call
    /// is kept by.
    fingerprint: [u8; 32],
}

/// One design record of a deck folder.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckDesign {
    pub record: DesignFile,
    /// The deck path of the record.
    pub path: String,
    /// The deck path of a tree design's module.
    pub module: Option<String>,
    /// The kit whose copy holds the design, for a kit design.
    pub kit: Option<String>,
}

impl DeckDesign {
    /// The design's id within its folder: the record's file name, which a kit design's call
    /// writes after the kit's name.
    pub fn local_id(&self) -> &str {
        self.path
            .rsplit('/')
            .next()
            .and_then(|f| f.strip_suffix(".json"))
            .unwrap_or_default()
    }
}

/// The contract a deck design draws: a deck contract or a library one.
#[derive(Debug, Clone, Copy)]
pub enum ContractRef<'a> {
    Deck(&'a ContractFile),
    Library(&'static ComponentContract),
}

/// A role mapping as both kinds of contract state it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractMapping<'a> {
    /// `(role path here, role path in the target)`.
    pub pairs: Vec<(&'a str, &'a str)>,
    /// `(setting of the target, value written for it)`.
    pub settings: Vec<(&'a str, &'a str)>,
    pub warns: bool,
}

/// A role as both kinds of contract state it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractRole<'a> {
    pub name: &'a str,
    pub kind: RoleKind,
    pub required: bool,
    /// Whether a call writes it as its children rather than as a prop.
    pub children: bool,
    pub max: Option<u32>,
}

impl<'a> ContractRef<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            ContractRef::Deck(c) => &c.id,
            ContractRef::Library(c) => c.id,
        }
    }

    pub fn default_design(&self) -> &'a str {
        match self {
            ContractRef::Deck(c) => &c.default_design,
            ContractRef::Library(c) => c.default_design,
        }
    }

    pub fn version(&self) -> u32 {
        match self {
            ContractRef::Deck(c) => c.version,
            ContractRef::Library(c) => c.version,
        }
    }

    /// Whether the component is a block on a slide or fills one.
    pub fn level(&self) -> Level {
        match self {
            ContractRef::Deck(c) => c.level,
            ContractRef::Library(c) => c.level,
        }
    }

    /// The gallery category the component stands in, and the second one of a component that
    /// also reads as one.
    pub fn galleries(&self) -> (Gallery, Option<Gallery>) {
        match self {
            ContractRef::Deck(c) => (c.gallery, c.also),
            ContractRef::Library(c) => (c.gallery, c.also),
        }
    }

    /// What the slides of a slide pattern are for; none for a block.
    pub fn intents(&self) -> &'a [PatternIntent] {
        match self {
            ContractRef::Deck(c) => &c.intents,
            ContractRef::Library(c) => c.intents,
        }
    }

    /// The library's contract, where it is one.
    pub fn library(&self) -> Option<&'static ComponentContract> {
        match self {
            ContractRef::Deck(_) => None,
            ContractRef::Library(c) => Some(c),
        }
    }

    /// The role named `name`.
    pub fn role(&self, name: &str) -> Option<ContractRole<'a>> {
        self.roles().into_iter().find(|r| r.name == name)
    }

    /// The role mapping to the component `target` that the contract declares.
    pub fn mapping(&self, target: &str) -> Option<ContractMapping<'a>> {
        match self {
            ContractRef::Deck(c) => {
                c.mappings
                    .iter()
                    .find(|m| m.target == target)
                    .map(|m| ContractMapping {
                        pairs: m
                            .pairs
                            .iter()
                            .map(|(a, b)| (a.as_str(), b.as_str()))
                            .collect(),
                        settings: m
                            .settings
                            .iter()
                            .map(|(a, b)| (a.as_str(), b.as_str()))
                            .collect(),
                        warns: m.warns,
                    })
            }
            ContractRef::Library(c) => c.mapping(target).map(|m| ContractMapping {
                pairs: m.pairs.to_vec(),
                settings: m.settings.to_vec(),
                warns: m.warns,
            }),
        }
    }

    /// The targets of the role mappings the contract declares.
    pub fn mapping_targets(&self) -> Vec<&'a str> {
        match self {
            ContractRef::Deck(c) => c.mappings.iter().map(|m| m.target.as_str()).collect(),
            ContractRef::Library(c) => c.mappings.iter().map(|m| m.target).collect(),
        }
    }

    /// The roles the contract declares, in its order.
    pub fn roles(&self) -> Vec<ContractRole<'a>> {
        match self {
            ContractRef::Deck(c) => c
                .roles
                .iter()
                .map(|r| ContractRole {
                    name: &r.name,
                    kind: r.kind,
                    required: r.required,
                    children: r.children,
                    max: r.max,
                })
                .collect(),
            ContractRef::Library(c) => c
                .roles
                .iter()
                .map(|r| ContractRole {
                    name: r.name,
                    kind: r.kind,
                    required: r.required,
                    children: r.children,
                    max: r.max,
                })
                .collect(),
        }
    }

    /// The names of the settings the contract declares, in its order.
    pub fn settings(&self) -> Vec<&'a str> {
        match self {
            ContractRef::Deck(c) => c.settings.iter().map(|s| s.name.as_str()).collect(),
            ContractRef::Library(c) => c.settings.iter().map(|s| s.name).collect(),
        }
    }
}

/// What draws a deck design.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawn<'a> {
    /// A tree design of the deck, by its module's deck path.
    Tree { module: &'a str },
    /// A library design, which the registry expands with the values laid under the call.
    Library { design: &'static str },
}

/// A design of a deck call resolved to what draws it.
#[derive(Debug, Clone)]
pub struct Drawing<'a> {
    pub contract: ContractRef<'a>,
    /// The design the call names.
    pub design: &'a str,
    /// The design that draws, by the id a call writes: the deck's tree design, or the library's
    /// design the deck's values rest on.
    pub drawn_by: &'a str,
    pub drawn: Drawn<'a>,
    /// The values the values designs on the way lay under the call's props, nearest first.
    pub values: Vec<(&'a str, &'a Value)>,
    /// The optional roles the drawing design does not draw.
    pub hidden: Vec<&'a str>,
    /// The lowered most counts of the drawing design, `(role, count)`.
    pub limits: Vec<(&'a str, u32)>,
    /// The drawing design's settings.
    pub settings: Vec<&'a str>,
    /// The drawing design's record, where it is the deck's.
    pub record: Option<&'a DesignFile>,
}

impl Drawing<'_> {
    /// Every prop a call of this design takes: the roles written as props, the settings,
    /// `design`, the drawing design's settings and the props that place the call.
    pub fn call_props(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self
            .contract
            .roles()
            .iter()
            .filter(|r| !r.children)
            .map(|r| r.name)
            .collect();
        out.extend(self.contract.settings());
        out.push(DESIGN_PROP);
        out.extend(self.settings.iter().copied());
        out.extend_from_slice(PLACEMENT_PROPS);
        out.extend_from_slice(ITEM_PROPS);
        out
    }
}

/// A file of a component folder, by what its path says it is.
#[derive(Clone, Copy)]
pub(crate) enum Entry<'p> {
    Contract,
    Design(&'p str),
    Module(&'p str),
    Strings(&'p str),
    /// A design record or module of a kit's copy: the kit, the design, whether the module.
    Kit(&'p str, &'p str, bool),
    /// The record of a kit's copy.
    KitRecord,
    /// The strings of a kit's copy in a language.
    KitStrings(&'p str),
}

/// `components/<tag>/<rest>` split, for the files the format names, a kit copy's design files
/// by their component, and its record and strings by the kit; `None` for any other path, a published version file
/// (`component.2.json`) among them, which a deck has none of.
fn entry(path: &str) -> Option<(&str, Entry<'_>)> {
    if let Some(rest) = path.strip_prefix(KITS).and_then(|r| r.strip_prefix('/')) {
        let (kit, rest) = rest.split_once('/')?;
        return match kits::kit_entry(rest)? {
            kits::KitEntry::Design {
                component,
                design,
                module,
                ..
            } => Some((component, Entry::Kit(kit, design, module))),
            kits::KitEntry::Record => Some((kit, Entry::KitRecord)),
            kits::KitEntry::Strings(locale) => Some((kit, Entry::KitStrings(locale))),
            kits::KitEntry::Master => None,
        };
    }
    let rest = path.strip_prefix(FOLDER)?.strip_prefix('/')?;
    let (tag, rest) = rest.split_once('/')?;
    let plain = |name: &str| !name.is_empty() && !name.contains('.');
    let entry = match rest.split_once('/') {
        None if rest == "component.json" => Entry::Contract,
        Some(("designs", file)) => match (file.strip_suffix(".json"), file.strip_suffix(".tsx")) {
            (Some(id), _) if plain(id) => Entry::Design(id),
            (_, Some(id)) if plain(id) => Entry::Module(id),
            _ => return None,
        },
        Some(("strings", file)) => match file.strip_suffix(".ftl") {
            Some(locale) if plain(locale) => Entry::Strings(locale),
            _ => return None,
        },
        _ => return None,
    };
    Some((tag, entry))
}

/// Whether the file at `path` is one [`DeckComponents`] are read from.
pub(crate) fn is_component_file(path: &str) -> bool {
    entry(path).is_some()
}

/// The position of the first character of `file`, where a record finding without a better one
/// stands.
fn file_start(file: &str) -> Source {
    Source {
        file: file.to_string(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
    }
}

fn invalid(check: &'static str, file: &str, message: String) -> Diagnostic {
    Diagnostic::new(Code::LibraryInvalid, message)
        .actual(check)
        .at(Some(file_start(file)))
}

/// Whether `tag` can be a component's tag: an identifier that starts with a capital letter.
fn is_tag(tag: &str) -> bool {
    let mut chars = tag.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// One file of a component folder or a kit's copy with what its bytes parse to.
struct Item<'p> {
    path: &'p str,
    /// The component's tag; the kit's folder for a file of the kit itself.
    tag: &'p str,
    entry: Entry<'p>,
    id: AssetId,
    /// The parsed record; `None` for a module, which is told by its path alone.
    record: Option<Arc<Record>>,
}

impl DeckComponents {
    /// The components and designs `files` declare, each record checked, with the designs of
    /// the deck's kit copies. The records are read through the process-wide [`RecordCache`]: a
    /// record whose identity the cache holds is not read again, and files that list the same
    /// records give the same value.
    pub fn of_files(registry: &Registry, files: &dyn DocumentFiles) -> Arc<DeckComponents> {
        DeckComponents::of_files_in(registry, files, RecordCache::shared())
    }

    /// [`of_files`](Self::of_files) through `cache`.
    pub fn of_files_in(
        registry: &Registry,
        files: &dyn DocumentFiles,
        cache: &RecordCache,
    ) -> Arc<DeckComponents> {
        let mut listing: Vec<(&str, &str, Entry<'_>, AssetId)> = Vec::new();
        // The two folders' ranges, in path order: `components/` sorts before `kits/`.
        let components = format!("{FOLDER}/");
        let kits = format!("{KITS}/");
        for path in files
            .paths_under(&components)
            .chain(files.paths_under(&kits))
        {
            let Some((tag, e)) = entry(path) else {
                continue;
            };
            if let Ok(id) = files.id(path) {
                listing.push((path, tag, e, id));
            }
        }
        let mut key = Sha256::new();
        for (path, _, _, id) in &listing {
            key.update(path.as_bytes());
            key.update(id.0);
        }
        let key: [u8; 32] = key.finalize().into();
        if let Some(hit) = cache.whole(key) {
            return hit;
        }
        cache.begin();
        let items = listing
            .into_iter()
            .filter_map(|(path, tag, entry, id)| {
                let record = match entry {
                    Entry::Module(_) | Entry::Kit(_, _, true) => None,
                    _ => Some(cache.record(path, id, || {
                        let bytes = files.read(path).ok()?;
                        Record::parse(&entry, path, &bytes)
                    })?),
                };
                Some(Item {
                    path,
                    tag,
                    entry,
                    id,
                    record,
                })
            })
            .collect();
        let built = Arc::new(DeckComponents::assemble(registry, items));
        cache.keep_whole(key, &built);
        built
    }

    /// [`of_files`](Self::of_files) from `(path, bytes)` pairs, read without a cache.
    pub fn of_paths<'p>(
        registry: &Registry,
        files: impl IntoIterator<Item = (&'p str, &'p [u8])>,
    ) -> DeckComponents {
        let items = files
            .into_iter()
            .filter_map(|(path, bytes)| {
                let (tag, entry) = entry(path)?;
                let record = Record::parse(&entry, path, bytes).map(Arc::new);
                Some(Item {
                    path,
                    tag,
                    entry,
                    id: AssetId::of(bytes),
                    record,
                })
            })
            .collect();
        DeckComponents::assemble(registry, items)
    }

    /// What a deck that declares these declares with the copies of the kits of `other` in it. A
    /// kit designs library components alone, so a component the deck declares under the name of
    /// one takes none of its designs.
    #[must_use]
    pub fn with_kits(&self, other: &DeckComponents) -> DeckComponents {
        let mut all = self.clone();
        for (tag, folder) in &other.components {
            let Some(held) = all.components.get_mut(tag) else {
                all.components.insert(tag.clone(), folder.clone());
                continue;
            };
            if held.contract.is_some() {
                continue;
            }
            let designs = folder.designs.iter();
            held.designs
                .extend(designs.map(|(id, design)| (id.clone(), design.clone())));
            let mut hash = Sha256::new();
            hash.update(held.fingerprint);
            hash.update(folder.fingerprint);
            held.fingerprint = hash.finalize().into();
        }
        let kits = other.kits.iter();
        all.kits
            .extend(kits.map(|(id, kit)| (id.clone(), kit.clone())));
        all
    }

    fn assemble(registry: &Registry, items: Vec<Item<'_>>) -> DeckComponents {
        /// A design record: its path, identity, parsed record and the kit whose copy holds it.
        type DesignItem<'p> = (&'p str, AssetId, Arc<Record>, Option<&'p str>);
        #[derive(Default)]
        struct Folder<'p> {
            contract: Option<(&'p str, AssetId, Arc<Record>)>,
            designs: BTreeMap<String, DesignItem<'p>>,
            modules: BTreeMap<String, &'p str>,
            strings: BTreeMap<&'p str, Arc<Record>>,
        }
        let mut out = DeckComponents::default();
        let mut folders: BTreeMap<&str, Folder<'_>> = BTreeMap::new();
        for item in items {
            if let Entry::KitRecord | Entry::KitStrings(_) = item.entry {
                let kit = out.kits.entry(item.tag.to_string()).or_default();
                match (item.entry, item.record.as_deref()) {
                    (Entry::KitRecord, Some(Record::Kit(Ok(record)))) => {
                        kit.record = Some(record.clone());
                    }
                    (Entry::KitStrings(locale), Some(Record::Strings(Some(text)))) => {
                        kit.strings.insert(locale.to_string(), text.clone());
                    }
                    _ => {}
                }
                continue;
            }
            let folder = folders.entry(item.tag).or_default();
            match (item.entry, item.record) {
                (Entry::Contract, Some(r)) => folder.contract = Some((item.path, item.id, r)),
                (Entry::Design(id), Some(r)) => {
                    folder
                        .designs
                        .insert(id.to_string(), (item.path, item.id, r, None));
                }
                (Entry::Module(id), _) => {
                    folder.modules.insert(id.to_string(), item.path);
                }
                (Entry::Strings(locale), Some(r)) => {
                    folder.strings.insert(locale, r);
                }
                (Entry::Kit(kit, id, false), Some(r)) => {
                    folder
                        .designs
                        .insert(kits::design_id(kit, id), (item.path, item.id, r, Some(kit)));
                }
                (Entry::Kit(kit, id, true), _) => {
                    folder.modules.insert(kits::design_id(kit, id), item.path);
                }
                _ => {}
            }
        }
        // A kit designs library contracts alone; the kit's own check reports a design of any
        // other component.
        for (tag, folder) in folders.iter_mut() {
            let library = registry.contract(tag).is_some() && folder.contract.is_none();
            if !library {
                folder.designs.retain(|_, (_, _, _, kit)| kit.is_none());
                folder
                    .modules
                    .retain(|id, _| kits::split_design(id).is_none());
            }
        }
        for (tag, folder) in folders {
            if folder.contract.is_none() && folder.designs.is_empty() && folder.modules.is_empty() {
                continue;
            }
            let mut hash = Sha256::new();
            let contract = match &folder.contract {
                Some((path, id, record)) => {
                    hash.update(path.as_bytes());
                    hash.update(id.0);
                    match &**record {
                        Record::Contract(Ok(c)) => Some(c.clone()),
                        Record::Contract(Err(d)) => {
                            out.findings.push((**d).clone());
                            continue;
                        }
                        _ => None,
                    }
                }
                None => None,
            };
            let mut designs = BTreeMap::new();
            for (id, (path, file_id, record, kit)) in &folder.designs {
                hash.update(path.as_bytes());
                hash.update(file_id.0);
                match &**record {
                    Record::Design(Ok(record)) => {
                        let module = folder.modules.get(id).map(|m| (*m).to_string());
                        designs.insert(
                            id.clone(),
                            DeckDesign {
                                record: record.clone(),
                                path: (*path).to_string(),
                                module,
                                kit: kit.map(str::to_string),
                            },
                        );
                    }
                    Record::Design(Err(d)) => out.findings.push((**d).clone()),
                    _ => {}
                }
            }
            for (id, path) in &folder.modules {
                hash.update(path.as_bytes());
                if !folder.designs.contains_key(id) {
                    let local = kits::split_design(id).map_or(id.as_str(), |(_, d)| d);
                    out.findings.push(invalid(
                        DESIGN_INVALID,
                        path,
                        format!("{path} has no design record designs/{local}.json beside it"),
                    ));
                }
            }
            let strings = folder
                .strings
                .iter()
                .filter_map(|(locale, record)| match &**record {
                    Record::Strings(Some(text)) => Some(((*locale).to_string(), text.clone())),
                    _ => None,
                })
                .collect();
            let component = DeckComponent {
                tag: tag.to_string(),
                contract,
                designs,
                strings,
                fingerprint: hash.finalize().into(),
            };
            out.findings.extend(check(registry, &component));
            out.components.insert(tag.to_string(), component);
        }
        let cycles = out.accepts_cycles(registry);
        out.findings.extend(cycles);
        out
    }

    /// `contract-invalid` at each deck contract whose component roles lead back to it through
    /// the components they accept: a call of it would hold a call of itself without end.
    fn accepts_cycles(&self, registry: &Registry) -> Vec<Diagnostic> {
        let accepts = |tag: &str| match self.contract_of(registry, tag) {
            Some(ContractRef::Deck(c)) => role_file_accepts(&c.roles),
            Some(ContractRef::Library(c)) => role_meta_accepts(c.roles),
            None => Vec::new(),
        };
        self.components
            .values()
            .filter(|c| c.contract.is_some())
            .filter_map(|c| {
                let cycle = accepts_cycle(&c.tag, &accepts)?;
                Some(invalid(
                    CONTRACT_INVALID,
                    &contract_path(&c.tag),
                    format!(
                        "its component roles accept a call of itself: {}",
                        cycle.join(" → ")
                    ),
                ))
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Every component folder, by tag.
    pub fn iter(&self) -> impl Iterator<Item = &DeckComponent> {
        self.components.values()
    }

    /// The folder of `tag`.
    pub fn get(&self, tag: &str) -> Option<&DeckComponent> {
        self.components.get(tag)
    }

    /// The kits whose copies the deck holds, by the name of their folders.
    pub fn kits(&self) -> impl Iterator<Item = (&str, &DeckKit)> {
        self.kits.iter().map(|(name, kit)| (name.as_str(), kit))
    }

    /// The deck's copy of the kit `name`.
    pub fn kit(&self, name: &str) -> Option<&DeckKit> {
        self.kits.get(name)
    }

    /// The deck's own component `tag`: one with a contract of its own.
    pub fn component(&self, tag: &str) -> Option<&DeckComponent> {
        self.get(tag).filter(|c| c.contract.is_some())
    }

    /// What the records break, every one `library-invalid`.
    pub fn findings(&self) -> &[Diagnostic] {
        &self.findings
    }

    /// The fingerprint of `tag`'s records, which changes with any of them.
    pub fn fingerprint(&self, tag: &str) -> Option<[u8; 32]> {
        self.get(tag).map(|c| c.fingerprint)
    }

    /// The label the deck gives `tag`'s contract, `None` for a library contract.
    pub fn label(&self, tag: &str) -> Option<&str> {
        self.component(tag)?.contract.as_ref()?.label.as_deref()
    }

    /// The label the deck gives `design` of `tag`.
    pub fn design_label(&self, tag: &str, design: &str) -> Option<&str> {
        self.get(tag)?.designs.get(design)?.record.label.as_deref()
    }

    /// The Fluent source of `tag`'s `strings/<locale>.ftl`, where the deck has one; the app
    /// shows its messages in place of the labels to a user of that language.
    pub fn strings(&self, tag: &str, locale: &str) -> Option<&str> {
        self.get(tag)?.strings.get(locale).map(String::as_str)
    }

    /// The contract version the kit design `design` of `tag` needs where the deck pins the
    /// contract at `pinned`, a version below it: a kit design states the least contract version
    /// it draws, as a library design does (`design-needs-contract`).
    pub fn needs_contract(&self, tag: &str, design: &str, pinned: u32) -> Option<u32> {
        let d = self.get(tag)?.designs.get(design)?;
        d.kit.as_ref()?;
        (d.record.requires_contract > pinned).then_some(d.record.requires_contract)
    }

    /// The contract `tag`'s calls take: the deck's, else the library's.
    pub fn contract_of<'a>(&'a self, registry: &Registry, tag: &str) -> Option<ContractRef<'a>> {
        match self.get(tag).and_then(|c| c.contract.as_ref()) {
            Some(c) => Some(ContractRef::Deck(c)),
            None => registry.contract(tag).map(ContractRef::Library),
        }
    }

    /// Every design id a call of `tag` may name, the default design first: the library's and
    /// the deck's for a library contract, the deck's for a deck component.
    pub fn design_ids(&self, registry: &Registry, tag: &str) -> Vec<String> {
        let Some(contract) = self.contract_of(registry, tag) else {
            return Vec::new();
        };
        let mut out: Vec<String> = match contract {
            ContractRef::Deck(_) => Vec::new(),
            ContractRef::Library(c) => registry
                .designs(c.id)
                .iter()
                .map(|d| d.id.to_string())
                .collect(),
        };
        if let Some(folder) = self.get(tag) {
            out.extend(folder.designs.keys().cloned());
        }
        let default = contract.default_design();
        out.sort_by_key(|id| id != default);
        out.dedup();
        out
    }

    /// The component and design `call` draws through when the deck answers it: a call of a
    /// deck component (its `design`, or its default design), or of a library contract whose
    /// `design` names a deck design of it. `None` for any other call.
    pub fn call_of(&self, registry: &Registry, call: &Node) -> Option<(&str, String)> {
        let folder = self.get(&call.component)?;
        let named = match call.props.get(DESIGN_PROP) {
            Some(Prop::String(s)) => Some(s.clone()),
            _ => None,
        };
        match &folder.contract {
            Some(c) => Some((
                &folder.tag,
                named.unwrap_or_else(|| c.default_design.clone()),
            )),
            None => {
                let id = named?;
                (folder.designs.contains_key(&id) && registry.contract(&call.component).is_some())
                    .then_some((folder.tag.as_str(), id))
            }
        }
    }

    /// The roles `call` states that `design` of `tag` does not draw, and the items of its
    /// lists past the design's limits, in role order; `None` where the deck has no such design
    /// or its chain of bases breaks.
    pub fn hidden_of(
        &self,
        registry: &Registry,
        call: &Node,
        tag: &str,
        design: &str,
    ) -> Option<Vec<String>> {
        let drawing = self.drawing(registry, tag, design)?.ok()?;
        Some(hidden_of(call, &drawing))
    }

    /// The settings of the design that draws `design` of `tag`; `None` as for
    /// [`hidden_of`](Self::hidden_of).
    pub fn design_settings(
        &self,
        registry: &Registry,
        tag: &str,
        design: &str,
    ) -> Option<Vec<String>> {
        let drawing = self.drawing(registry, tag, design)?.ok()?;
        Some(drawing.settings.iter().map(|s| (*s).to_string()).collect())
    }

    /// What draws `design` of `tag`, through the bases of values designs; `None` where the
    /// deck has no such design, an error naming what breaks the chain.
    pub fn drawing<'a>(
        &'a self,
        registry: &Registry,
        tag: &str,
        design: &'a str,
    ) -> Option<Result<Drawing<'a>, String>> {
        let folder = self.get(tag)?;
        let first = folder.designs.get(design)?;
        let contract = self.contract_of(registry, tag)?;
        let mut values = Vec::new();
        let (mut id, mut at) = (design, first);
        for _ in 0..=folder.designs.len() {
            match &at.record.form {
                FormFile::Values { base, values: v } => {
                    values.extend(v.iter().map(|(k, v)| (k.as_str(), v)));
                    if let Some(next) = base_of(folder, at, base) {
                        (id, at) = next;
                        continue;
                    }
                    let ContractRef::Library(c) = contract else {
                        return Some(Err(format!("design {} has no base {base}", at.record.id)));
                    };
                    let Some(library) = registry.design(c.id, base) else {
                        return Some(Err(format!("design {} has no base {base}", at.record.id)));
                    };
                    let drawing = registry.design_drawing(c.id, library.id).unwrap_or(library);
                    return Some(Ok(Drawing {
                        contract,
                        design,
                        drawn_by: library.id,
                        drawn: Drawn::Library { design: library.id },
                        values,
                        hidden: hidden(contract, drawing.renders),
                        limits: drawing.limits.to_vec(),
                        settings: drawing.settings.iter().map(|s| s.name).collect(),
                        record: None,
                    }));
                }
                FormFile::Tree(_) => {
                    let Some(module) = at.module.as_deref() else {
                        return Some(Err(format!(
                            "design {} has no module designs/{}.tsx",
                            at.record.id, at.record.id
                        )));
                    };
                    let renders: Vec<&str> = at.record.renders.iter().map(String::as_str).collect();
                    return Some(Ok(Drawing {
                        contract,
                        design,
                        drawn_by: id,
                        drawn: Drawn::Tree { module },
                        values,
                        hidden: hidden(contract, &renders),
                        limits: at
                            .record
                            .limits
                            .iter()
                            .map(|(k, v)| (k.as_str(), *v))
                            .collect(),
                        settings: at.record.settings.iter().map(|s| s.name.as_str()).collect(),
                        record: Some(&at.record),
                    }));
                }
                FormFile::Native(_) => {
                    return Some(Err(format!(
                        "design {} names a registry expansion, which a deck cannot",
                        at.record.id
                    )));
                }
            }
        }
        Some(Err(format!("design {design} has a cycle of bases")))
    }

    /// The host modules that hand the deck's designs to the JSX runtime, by path: the table
    /// of the deck's components, written for a deck with none too, and one module per
    /// component, which imports its tree designs' modules. An authored module whose elements
    /// name a component imports its module ([`runtime_imports`](Self::runtime_imports)), so an
    /// edit of a design reruns the modules that call it.
    pub fn runtime_modules(&self, registry: &Registry) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let tags: Vec<&str> = self.components.keys().map(String::as_str).collect();
        out.insert(
            RUNTIME_TABLE.to_string(),
            format!(
                "import {{ deckComponents }} from \"@typeslides/components/jsx-dev-runtime.js\";\ndeckComponents({});\n",
                json(&tags)
            ),
        );
        for folder in self.components.values() {
            let mut imports = String::new();
            let mut bindings: BTreeMap<&str, String> = BTreeMap::new();
            let mut designs = String::new();
            for id in folder.designs.keys() {
                let Some(Ok(drawing)) = self.drawing(registry, &folder.tag, id) else {
                    continue;
                };
                let Drawn::Tree { module } = drawing.drawn else {
                    continue;
                };
                let binding = match bindings.get(module) {
                    Some(b) => b.clone(),
                    None => {
                        let b = format!("design{}", bindings.len());
                        let _ = writeln!(imports, "import {b} from \"../../{module}\";");
                        bindings.insert(module, b.clone());
                        b
                    }
                };
                let _ = writeln!(
                    designs,
                    "    {}: {{ draw: {binding}, values: {}, hidden: {}, limits: {} }},",
                    json(&id),
                    json(&drawing.values),
                    json(&drawing.hidden),
                    json(&drawing.limits)
                );
            }
            let default = folder
                .contract
                .as_ref()
                .map(|c| json(&c.default_design))
                .unwrap_or_else(|| "null".into());
            out.insert(
                runtime_module(&folder.tag),
                format!(
                    "import \"../components.js\";\nimport {{ deckComponent }} from \"@typeslides/components/jsx-dev-runtime.js\";\n{imports}deckComponent({}, {{\n  default: {default},\n  designs: {{\n{designs}  }},\n}});\n",
                    json(&folder.tag)
                ),
            );
        }
        out
    }

    /// The host modules a module imports whose elements name `tags`: one per tag that is a
    /// deck component or a library contract with deck designs, by path.
    pub fn runtime_imports<'t>(&self, tags: impl IntoIterator<Item = &'t str>) -> Vec<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        for tag in tags {
            if self.components.contains_key(tag) {
                out.insert(runtime_module(tag));
            }
        }
        out.into_iter().collect()
    }

    /// The tree `call` expands to when the deck answers it ([`call_of`](Self::call_of)): what
    /// its tree design drew, which the JSX runtime left as its children, or, for a deck values
    /// design over a library design, the call handed to that design with the values laid
    /// under its props. The call's props are checked against the contract: one it does not
    /// take is `prop-unknown`, a design the component does not have `design-unknown`.
    pub(crate) fn splice(
        &self,
        registry: &Registry,
        call: &Node,
        design: &str,
    ) -> Result<Spliced, Box<Diagnostic>> {
        let tag = call.component.as_str();
        let Some(resolved) = self.drawing(registry, tag, design) else {
            return Err(Box::new(
                Diagnostic::new(
                    Code::DesignUnknown,
                    format!("{tag} has no design {design:?}"),
                )
                .prop(DESIGN_PROP)
                .actual(design)
                .expected(self.design_ids(registry, tag))
                .at(call),
            ));
        };
        let drawing = resolved.map_err(|message| {
            Box::new(Diagnostic::new(Code::LibraryInvalid, format!("<{tag}> {message}")).at(call))
        })?;
        let takes = drawing.call_props();
        if let Some(name) = call.props.keys().find(|n| !takes.contains(&n.as_str())) {
            return Err(Box::new(
                Diagnostic::new(Code::PropUnknown, format!("<{tag}> has no prop {name}"))
                    .prop(name)
                    .expected(nearest(name, takes.iter().copied(), 5))
                    .at(call),
            ));
        }
        let hidden = hidden_of(call, &drawing);
        let note = (!hidden.is_empty()).then(|| {
            Diagnostic::new(
                Code::DesignContentHidden,
                format!(
                    "design {design} of {tag} does not draw {}; it stays in the source",
                    hidden.join(", ")
                ),
            )
            .expected(hidden)
            .at(call)
        });
        let node =
            match drawing.drawn {
                Drawn::Tree { module } => {
                    let text = call
                        .children
                        .iter()
                        .any(|c| matches!(c, Child::Text(t) if !t.trim().is_empty()));
                    let drawn: Vec<Node> = call
                        .children
                        .iter()
                        .filter_map(|c| match c {
                            Child::Node(n) => Some(Node::clone(n)),
                            Child::Text(_) => None,
                        })
                        .collect();
                    if text || drawn.is_empty() {
                        return Err(Box::new(
                        Diagnostic::new(
                            Code::LibraryInvalid,
                            format!(
                                "<{tag}> design {design} ({module}) {}: a design draws elements",
                                if text { "draws text outside an element" } else { "draws nothing" }
                            ),
                        )
                        .at(call),
                    ));
                    }
                    drawn
                }
                Drawn::Library { design: base } => {
                    return Ok(Spliced::Library {
                        call: handed(call, &drawing, base),
                        note,
                    });
                }
            };
        Ok(Spliced::Drawn { nodes: node, note })
    }
}

/// `call` handed to the library design `base` a deck values design draws through: the values
/// of the values designs on the way laid under its props.
fn handed(call: &Node, drawing: &Drawing<'_>, base: &str) -> Node {
    let mut handed = call.clone();
    for (name, value) in &drawing.values {
        handed
            .props
            .entry((*name).to_string())
            .or_insert_with(|| json_prop(value));
    }
    handed
        .props
        .insert(DESIGN_PROP.to_string(), Prop::String(base.to_string()));
    handed
}

impl DeckComponents {
    /// The call of the library design that draws `call`, whose `design` is a values design of
    /// the deck over a library design: the call with the values laid under its props and that
    /// design named. `None` for a call of any other design.
    pub fn library_call(&self, registry: &Registry, call: &Node, design: &str) -> Option<Node> {
        let drawing = self.drawing(registry, &call.component, design)?.ok()?;
        match drawing.drawn {
            Drawn::Library { design: base } => Some(handed(call, &drawing, base)),
            Drawn::Tree { .. } => None,
        }
    }
}

/// What a deck call stands in place of.
pub(crate) enum Spliced {
    /// What its tree design drew: the elements that stand in the call's place.
    Drawn {
        nodes: Vec<Node>,
        note: Option<Diagnostic>,
    },
    /// A library call to expand.
    Library {
        call: Node,
        note: Option<Diagnostic>,
    },
}

/// The optional roles of `contract` that `renders` does not name.
fn hidden<'a>(contract: ContractRef<'a>, renders: &[&str]) -> Vec<&'a str> {
    contract
        .roles()
        .into_iter()
        .filter(|r| !r.required && !renders.contains(&r.name))
        .map(|r| r.name)
        .collect()
}

/// The roles `call` states that `drawing` does not draw, and the items of its lists past the
/// drawing design's limits, in role order.
fn hidden_of(call: &Node, drawing: &Drawing<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for role in drawing.contract.roles() {
        let Some(value) = call.props.get(role.name).filter(|p| **p != Prop::Null) else {
            continue;
        };
        if drawing.hidden.contains(&role.name) {
            out.push(role.name.to_string());
            continue;
        }
        if let (Prop::List(items), Some((_, limit))) =
            (value, drawing.limits.iter().find(|(p, _)| *p == role.name))
        {
            out.extend((*limit as usize..items.len()).map(|i| format!("{}[{i}]", role.name)));
        }
    }
    out
}

fn json<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

/// The design of `folder` a values design `at` names as its `base`, by the id a call writes:
/// for a kit design, the kit's design of that id; for a deck design, the deck's. `None` sends
/// the base to the library.
fn base_of<'f>(
    folder: &'f DeckComponent,
    at: &DeckDesign,
    base: &str,
) -> Option<(&'f str, &'f DeckDesign)> {
    let found = match &at.kit {
        Some(kit) => folder.designs.get_key_value(&kits::design_id(kit, base)),
        None => folder.designs.get_key_value(base),
    };
    found.map(|(id, design)| (id.as_str(), design))
}

/// What `component`'s records break.
fn check(registry: &Registry, component: &DeckComponent) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let tag = component.tag.as_str();
    let folder = format!("{FOLDER}/{tag}");
    let library = registry.contract(tag);
    match (&component.contract, library) {
        (Some(c), _) => {
            let file = contract_path(tag);
            let mut fail = |message: String| out.push(invalid(CONTRACT_INVALID, &file, message));
            if c.id != tag {
                fail(format!(
                    "the contract's id is {:?}, not its folder's name {tag:?}",
                    c.id
                ));
            }
            if !is_tag(tag) {
                fail(format!(
                    "{tag:?} is no component tag: write a name that starts with a capital letter"
                ));
            }
            if registry.meta(tag).is_some() || registry.is_library(tag) {
                fail(format!(
                    "{tag} is a component of the library or the schema: a deck component takes a name of its own"
                ));
            }
            let mut seen = BTreeSet::new();
            for role in &c.roles {
                if !seen.insert(role.name.as_str()) {
                    fail(format!("role {} is declared twice", role.name));
                }
                if let Some((_, kind)) = STANDARD_ROLES.iter().find(|(n, _)| *n == role.name)
                    && *kind != role.kind
                {
                    fail(format!(
                        "role {} is a standard role of kind {}, not {}",
                        role.name,
                        kind.as_str(),
                        role.kind.as_str()
                    ));
                }
            }
            for setting in &c.settings {
                if !seen.insert(setting.name.as_str()) {
                    fail(format!(
                        "setting {} takes the name of a role or another setting",
                        setting.name
                    ));
                }
            }
            if let Some(insert) = &c.insert {
                for fault in c.insert_faults(insert) {
                    fail(fault);
                }
            }
            if !component.designs.contains_key(&c.default_design) {
                fail(format!(
                    "the default design {} has no record designs/{}.json",
                    c.default_design, c.default_design
                ));
            }
        }
        (None, Some(_)) => {}
        (None, None) => out.push(invalid(
            CONTRACT_INVALID,
            &folder,
            format!("{folder} has designs and no component.json, and {tag} is no library contract"),
        )),
    }
    let contract = match (&component.contract, library) {
        (Some(c), _) => Some(ContractRef::Deck(c)),
        (None, Some(c)) => Some(ContractRef::Library(c)),
        (None, None) => None,
    };
    for (id, design) in &component.designs {
        let file = design.path.clone();
        let mut fail = |message: String| out.push(invalid(DESIGN_INVALID, &file, message));
        let r = &design.record;
        let local = design.local_id();
        if r.component != tag {
            fail(format!(
                "the design names component {:?}, not its folder's {tag:?}",
                r.component
            ));
        }
        if r.id != local {
            fail(format!(
                "the design's id is {:?}, not its file's name {local:?}",
                r.id
            ));
        }
        if design.kit.is_none() {
            if let (None, Some(c)) = (&component.contract, library)
                && registry.design(c.id, id).is_some()
            {
                fail(format!(
                    "{tag} has a library design {id}: a deck design takes an id of its own"
                ));
            }
            if !r.replaces.is_empty() {
                fail(
                    "replaces names the library designs a kit design stands for; a deck design has none"
                        .to_string(),
                );
            }
        }
        match &r.form {
            FormFile::Tree(module) if *module != format!("{local}.tsx") => {
                fail(format!(
                    "a tree design's module is {local}.tsx beside its record, not {module:?}"
                ));
            }
            FormFile::Tree(_) if design.module.is_none() => {
                fail(format!(
                    "designs/{local}.tsx, the design's module, is missing"
                ));
            }
            FormFile::Native(name) => {
                fail(format!(
                    "a deck design cannot name the registry expansion {name}: write a tree design or values"
                ));
            }
            _ => {}
        }
        let Some(contract) = contract else { continue };
        if r.requires_contract > contract.version() {
            fail(format!(
                "the design takes contract version {} and {tag}'s contract is at {}",
                r.requires_contract,
                contract.version()
            ));
        }
        let roles = contract.roles();
        for name in &r.renders {
            if !roles
                .iter()
                .any(|role| role.name == *name && !role.required)
            {
                fail(format!(
                    "renders names {name}, which is no optional role of {tag}"
                ));
            }
        }
        for (name, limit) in &r.limits {
            match roles.iter().find(|role| role.name == *name) {
                Some(role) if role.kind == RoleKind::List => {
                    if role.max.is_some_and(|max| *limit > max) {
                        fail(format!(
                            "limits raises {name} above the contract's most count"
                        ));
                    }
                }
                _ => fail(format!(
                    "limits names {name}, which is no list role of {tag}"
                )),
            }
        }
        let taken: Vec<&str> = roles
            .iter()
            .map(|role| role.name)
            .chain(contract.settings())
            .collect();
        for setting in &r.settings {
            if taken.contains(&setting.name.as_str()) {
                fail(format!(
                    "design setting {} takes the name of a role or setting of {tag}",
                    setting.name
                ));
            }
        }
        if let Some(Err(message)) = component_drawing(registry, component, contract, id) {
            fail(message);
        }
    }
    out
}

/// The drawing check of one design against its own folder alone.
fn component_drawing(
    registry: &Registry,
    component: &DeckComponent,
    contract: ContractRef<'_>,
    id: &str,
) -> Option<Result<(), String>> {
    let mut at = component.designs.get(id)?;
    for _ in 0..=component.designs.len() {
        match &at.record.form {
            FormFile::Values { base, .. } => match base_of(component, at, base) {
                Some((_, next)) => at = next,
                None => {
                    let library = match contract {
                        ContractRef::Library(c) => registry.design(c.id, base).is_some(),
                        ContractRef::Deck(_) => false,
                    };
                    return Some(if library {
                        Ok(())
                    } else {
                        Err(format!("design {} has no base {base}", at.record.id))
                    });
                }
            },
            FormFile::Tree(_) | FormFile::Native(_) => return Some(Ok(())),
        }
    }
    Some(Err(format!("design {id} has a cycle of bases")))
}
