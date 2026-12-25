//! The component model (`docs/design/component-model.md`): a component is a contract, the
//! roles and settings it takes, and one or more designs that draw that content.
//!
//! The library's contracts and designs are declared in `packages/library`
//! (`@typeslides/library`) as JSON, and the generate step writes them into the `const`
//! tables of `library/generated.rs`, so the registry reads no package file while it runs.
//! [`Registry::contract`], [`Registry::design`] and [`Registry::designs`] answer from those
//! tables; [`Registry::strings`] hands out a component's Fluent text for an app to format.
//!
//! A deck declares components of its own and designs of library components in its folder, in
//! the package's format ([`files`]): [`DeckComponents`] reads them from the deck's files while
//! it builds, owned rather than generated, and answers which calls they draw. The SmartArt
//! layout map ([`SmartArtLayout`], [`Registry::smartart_component`]) names the component an
//! imported diagram becomes.
//!
//! A component tag (`ProcessSteps`) names a contract and its `design` prop names a design.
//! An alias tag (`ChevronSteps`) names one component and one design together and keeps its
//! own element paths. The vocabulary below is closed: each enum lists every value in `ALL`,
//! which a screen's own text is tested against.
//!
//! [`Registry::contract`]: crate::Registry::contract
//! [`Registry::design`]: crate::Registry::design
//! [`Registry::designs`]: crate::Registry::designs
//! [`Registry::strings`]: crate::Registry::strings
//! [`Registry::smartart_component`]: crate::Registry::smartart_component

use std::collections::HashMap;
use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::node::FastBuild;

use crate::Registry;
use crate::library::generated;
use crate::library::pins::Pins;

pub use crate::basis::Basis;
pub use crate::deck_components::{
    CONTRACT_INVALID, ContractMapping, ContractRef, ContractRole, DESIGN_INVALID, DeckComponent,
    DeckComponents, DeckDesign, DeckKit, Drawing, Drawn, FOLDER, INDEX, PLACEMENT_PROPS,
    RUNTIME_TABLE, contract_path, design_path, runtime_module,
};
pub use crate::deck_records::RecordCache;
pub use crate::library::conformance::{Check, Draw, Failure};
pub use crate::library::drawn::{
    Direction, Facets, facets, filled_placeholder, written_placeholder,
};
pub use crate::library::files;
pub use crate::library::sample::{SampleRoles, SampleSpec, SampleText, SampleValues};
pub use crate::library::subject::{
    Accepted, Insert, PlaceholderNeeds, SampleRole, SampleSetting, Subject, accepted_by,
    accepts_cycle, role_file_accepts, role_meta_accepts,
};
use crate::meta::PropMeta;
use crate::plan::{PatternIntent, Relation};
pub use crate::smartart_map::{SmartArtItems, SmartArtLayout, SmartArtPoint, SmartArtSwap};

/// The prop a component tag names its design in.
pub const DESIGN_PROP: &str = "design";

/// The level a contract stands at.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// A block inside a slide.
    Block,
    /// A slide pattern.
    Slide,
}

impl Level {
    pub const ALL: &'static [Level] = &[Level::Block, Level::Slide];

    pub fn as_str(self) -> &'static str {
        match self {
            Level::Block => "block",
            Level::Slide => "slide",
        }
    }
}

/// The kind of value a role takes (「역할 어휘」).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum RoleKind {
    /// Text: a string, or runs and paragraphs.
    Text,
    Number,
    Date,
    /// A picture file of the deck folder.
    Picture,
    /// An icon the app ships, by name.
    Icon,
    /// A color as content (a swatch's color); a color of the look is a setting.
    Color,
    /// One of a fixed set of values (a check state, a rating).
    State,
    /// Repeated items: their structure, their least and most count, their levels.
    List,
    /// Chart data: series over categories.
    Chart,
    /// Table data: columns and rows.
    Table,
    /// One call of a component named among the ones the role accepts.
    Component,
}

impl RoleKind {
    pub const ALL: &'static [RoleKind] = &[
        RoleKind::Text,
        RoleKind::Number,
        RoleKind::Date,
        RoleKind::Picture,
        RoleKind::Icon,
        RoleKind::Color,
        RoleKind::State,
        RoleKind::List,
        RoleKind::Chart,
        RoleKind::Table,
        RoleKind::Component,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RoleKind::Text => "text",
            RoleKind::Number => "number",
            RoleKind::Date => "date",
            RoleKind::Picture => "picture",
            RoleKind::Icon => "icon",
            RoleKind::Color => "color",
            RoleKind::State => "state",
            RoleKind::List => "list",
            RoleKind::Chart => "chart",
            RoleKind::Table => "table",
            RoleKind::Component => "component",
        }
    }

    /// The kind written as `name`.
    pub fn parse(name: &str) -> Option<RoleKind> {
        RoleKind::ALL.iter().copied().find(|k| k.as_str() == name)
    }
}

/// The first step of the gallery: components divided by shape (「분류와 찾기」).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Gallery {
    Text,
    Shape,
    Diagram,
    Chart,
    Table,
    Picture,
}

impl Gallery {
    pub const ALL: &'static [Gallery] = &[
        Gallery::Text,
        Gallery::Shape,
        Gallery::Diagram,
        Gallery::Chart,
        Gallery::Table,
        Gallery::Picture,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Gallery::Text => "text",
            Gallery::Shape => "shape",
            Gallery::Diagram => "diagram",
            Gallery::Chart => "chart",
            Gallery::Table => "table",
            Gallery::Picture => "picture",
        }
    }

    /// The category written as `name`.
    pub fn parse(name: &str) -> Option<Gallery> {
        Gallery::ALL.iter().copied().find(|g| g.as_str() == name)
    }
}

/// The standard role names: components and patterns holding the same content use them, so
/// role mappings and filling a pattern pair roles by name.
pub const STANDARD_ROLES: &[(&str, RoleKind)] = &[
    ("title", RoleKind::Text),
    ("subtitle", RoleKind::Text),
    ("body", RoleKind::Text),
    ("label", RoleKind::Text),
    ("value", RoleKind::Text),
    ("delta", RoleKind::Text),
    ("description", RoleKind::Text),
    ("items", RoleKind::List),
    ("picture", RoleKind::Picture),
    ("icon", RoleKind::Icon),
    ("quote", RoleKind::Text),
    ("source", RoleKind::Text),
    ("date", RoleKind::Date),
    ("center", RoleKind::Text),
    ("summary", RoleKind::Text),
];

/// The relations a pattern intent shows (「관계와 패턴 의도의 대응」); none for an intent
/// that adds a slide's composition to no relation.
pub fn intent_relations(intent: PatternIntent) -> &'static [Relation] {
    match intent {
        PatternIntent::ParallelSequence => &[Relation::Order],
        PatternIntent::HubSpoke => &[Relation::Link],
        PatternIntent::EqualComparison | PatternIntent::TableComparison => &[Relation::Contrast],
        PatternIntent::TableHierarchy => &[Relation::Parent],
        PatternIntent::FocalClaim
        | PatternIntent::DominantEvidence
        | PatternIntent::WideVisual
        | PatternIntent::PageField
        | PatternIntent::TableRecord
        | PatternIntent::TableMetric
        | PatternIntent::TableFeature
        | PatternIntent::TableRating => &[],
    }
}

/// One named piece of a contract's content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleMeta {
    /// The role's name; the prop it is written in, or `children` for a role written as the
    /// call's children. An item role of a list of plain values has the empty name.
    pub name: &'static str,
    pub kind: RoleKind,
    pub required: bool,
    /// The role is written as the call's children rather than as a prop.
    pub children: bool,
    /// A list's item structure: its item roles, or one role with the empty name when an
    /// item is a plain value.
    pub items: &'static [RoleMeta],
    /// A list's least and most count; the most is the largest any design draws.
    pub min: Option<u32>,
    pub max: Option<u32>,
    /// A list's most levels, for items that nest.
    pub levels: Option<u32>,
    /// A `component` role: the components it accepts.
    pub accepts: &'static [&'static str],
    /// The most characters a text role takes.
    pub chars: Option<u32>,
    /// The prop's declaration: its type, group, unit, range and English description.
    pub prop: PropMeta,
}

/// How a calling prop's value is carried to a version: a call that wrote `from` writes `to`.
/// Both are JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueMap {
    pub prop: &'static str,
    pub from: &'static str,
    pub to: &'static str,
}

/// What a version changed against the one before it (`docs/design/deck-inputs.md`, the
/// versions of library components): the English summary an agent reads, the props that
/// changed their name, the props that no longer exist, and the values that changed meaning.
/// Every version after the first states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub summary: &'static str,
    /// `(name before, name now)`.
    pub renames: &'static [(&'static str, &'static str)],
    pub removed: &'static [&'static str],
    pub values: &'static [ValueMap],
}

/// What a design is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DesignForm {
    /// A TSX function component of the package, by the specifier its module loads under
    /// (`@typeslides/library/components/NumberBadge/designs/ring.tsx`). The JSX runtime calls
    /// the module's default export with the call's props, and the call stands in the tree with
    /// what it drew as its children; [`Registry::design_module`] answers the module's source.
    Tree { module: &'static str },
    /// A registry expansion, by name.
    Native { expansion: &'static str },
    /// A tree design of the same component with settings and design-setting values laid
    /// under the call's props, `(prop, JSON value)`.
    Values {
        base: &'static str,
        values: &'static [(&'static str, &'static str)],
    },
}

/// One design record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesignMeta {
    pub component: &'static str,
    pub id: &'static str,
    pub version: u32,
    /// A deck design's label as its author wrote it; `None` for the library's, whose label is
    /// the `design-<id>` message of its strings.
    pub label: Option<&'static str>,
    pub form: DesignForm,
    /// The least contract version the design takes.
    pub requires_contract: u32,
    /// The optional roles the design draws; a values design draws its base's.
    pub renders: &'static [&'static str],
    /// The lowered most counts, `(role path, count)`; a values design takes its base's.
    pub limits: &'static [(&'static str, u32)],
    /// The design settings: shape values only this design takes.
    pub settings: &'static [PropMeta],
    /// The `ST_SlideLayoutType` token a slide-pattern design is placed on when layouts tie.
    pub layout_type: Option<&'static str>,
    /// What this version changed against the one before it; `None` for version 1.
    pub changes: Option<Changes>,
}

/// A rule that carries role values from one component to another; it runs one way only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleMapping {
    pub target: &'static str,
    /// `(role path here, role path in the target)`.
    pub pairs: &'static [(&'static str, &'static str)],
    /// Whether the swap warns that the meaning changes; the text is the target's
    /// `mapping-<target>` message.
    pub warns: bool,
    /// `(setting of the target, value written for it)`: what a swap writes for a setting the
    /// target requires and the call holds none to carry to.
    pub settings: &'static [(&'static str, &'static str)],
}

/// What a slide pattern needs of its slide layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placeholders {
    /// The placeholder types its designs fill, each as often as they fill it.
    pub fills: &'static [&'static str],
    /// The placeholder whose placed frame is the body area, `(type, idx)`.
    pub area: Option<(&'static str, u32)>,
}

/// What a call inserted from a gallery states besides its design and its roles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InsertMeta {
    /// The size the block stands at; a direction left out is the one its content gives it.
    pub width: Option<&'static str>,
    pub height: Option<&'static str>,
    /// `(setting, JSON value)`: every setting the contract requires, and any other whose
    /// default does not suit a new block.
    pub settings: &'static [(&'static str, &'static str)],
}

impl InsertMeta {
    /// Nothing stated: the block stands at its content's size.
    pub const NONE: InsertMeta = InsertMeta {
        width: None,
        height: None,
        settings: &[],
    };
}

/// A component's contract record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentContract {
    /// The component tag.
    pub id: &'static str,
    pub level: Level,
    pub version: u32,
    /// A deck contract's label as its author wrote it; `None` for the library's, whose label
    /// is the `component` message of its strings.
    pub label: Option<&'static str>,
    /// One line, in English, for an agent.
    pub summary: &'static str,
    pub gallery: Gallery,
    /// The second gallery category of a component that also reads as one.
    pub also: Option<Gallery>,
    pub relations: &'static [Relation],
    /// The pattern intents of a slide pattern.
    pub intents: &'static [PatternIntent],
    /// Search words, in English, for an agent.
    pub keywords: &'static [&'static str],
    pub roles: &'static [RoleMeta],
    /// The settings: shape values every design takes, kept when the design changes.
    pub settings: &'static [PropMeta],
    pub insert: InsertMeta,
    pub placeholders: Option<Placeholders>,
    pub default_design: &'static str,
    pub mappings: &'static [RoleMapping],
    /// What this version changed against the one before it; `None` for version 1.
    pub changes: Option<Changes>,
}

impl ComponentContract {
    /// The role named `name`.
    pub fn role(&self, name: &str) -> Option<&'static RoleMeta> {
        self.roles.iter().find(|r| r.name == name)
    }

    /// The setting named `name`.
    pub fn setting(&self, name: &str) -> Option<&'static PropMeta> {
        self.settings.iter().find(|s| s.name == name)
    }

    /// The mapping to `target`, where the contract declares one.
    pub fn mapping(&self, target: &str) -> Option<&'static RoleMapping> {
        self.mappings.iter().find(|m| m.target == target)
    }
}

/// A tag that names one component and one design together (`ChevronSteps`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alias {
    pub tag: &'static str,
    pub component: &'static str,
    pub design: &'static str,
}

/// One component's text in one language: the Fluent source of
/// `components/<component>/strings/<locale>.ftl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strings {
    pub component: &'static str,
    pub locale: &'static str,
    pub ftl: &'static str,
}

/// The package's language settings (`package.json`'s `typeslides` field).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Locales {
    pub source: &'static str,
    pub all: &'static [&'static str],
}

/// The tables a registry answers contract queries from: every published version of every
/// contract and design, the alias tags, and the library's strings. A registry holds the
/// tables of `packages/library` as the generate step wrote them ([`Library::built_in`]); a
/// registry of another library, or of the built-in one with versions added, is made with
/// [`Registry::using_library`].
#[derive(Debug, Clone, Copy)]
pub struct Library {
    pub contracts: &'static [ComponentContract],
    pub designs: &'static [DesignMeta],
    pub aliases: &'static [Alias],
    pub strings: &'static [Strings],
    pub locales: Locales,
}

impl Library {
    /// The tables of `@typeslides/library`.
    pub const fn built_in() -> Library {
        Library {
            contracts: generated::CONTRACTS,
            designs: generated::DESIGNS,
            aliases: generated::ALIASES,
            strings: generated::STRINGS,
            locales: generated::LOCALES,
        }
    }

    /// These tables with `contracts` and `designs` added, each a version the tables do not
    /// hold yet. The added records live for the rest of the process, so a caller makes one
    /// library and reuses it.
    pub fn with_versions(
        self,
        contracts: Vec<ComponentContract>,
        designs: Vec<DesignMeta>,
    ) -> Library {
        let mut all = self.contracts.to_vec();
        all.extend(contracts);
        let mut all_designs = self.designs.to_vec();
        all_designs.extend(designs);
        Library {
            contracts: Box::leak(all.into_boxed_slice()),
            designs: Box::leak(all_designs.into_boxed_slice()),
            ..self
        }
    }
}

impl Library {
    /// These tables with the contract `id` published again as its next version: a copy of
    /// its newest version, one version up and with no `changes`, which `edit` rewrites.
    /// The record lives for the rest of the process.
    pub fn with_next_contract(
        self,
        id: &str,
        edit: impl FnOnce(&mut ComponentContract),
    ) -> Option<Library> {
        let mut next = *self
            .contracts
            .iter()
            .filter(|c| c.id == id)
            .max_by_key(|c| c.version)?;
        next.version += 1;
        next.changes = None;
        edit(&mut next);
        Some(self.with_versions(vec![next], Vec::new()))
    }

    /// These tables with design `design` of `component` published again as its next version,
    /// as [`with_next_contract`](Self::with_next_contract) does for a contract.
    pub fn with_next_design(
        self,
        component: &str,
        design: &str,
        edit: impl FnOnce(&mut DesignMeta),
    ) -> Option<Library> {
        let mut next = *self
            .designs
            .iter()
            .filter(|d| d.component == component && d.id == design)
            .max_by_key(|d| d.version)?;
        next.version += 1;
        next.changes = None;
        edit(&mut next);
        Some(self.with_versions(Vec::new(), vec![next]))
    }
}

/// One tag's records in a library's tables: every version, in table order, and the current
/// one, the highest version (the last of those that tie).
struct Versions<T: 'static> {
    current: &'static T,
    all: Vec<&'static T>,
}

impl<T> Versions<T> {
    fn add(
        map: &mut HashMap<&'static str, Versions<T>, FastBuild>,
        key: &'static str,
        item: &'static T,
        version: impl Fn(&T) -> u32,
    ) {
        let entry = map.entry(key).or_insert_with(|| Versions {
            current: item,
            all: Vec::new(),
        });
        if version(item) >= version(entry.current) {
            entry.current = item;
        }
        entry.all.push(item);
    }
}

/// A library's contracts, designs and aliases by the tag that looks them up, made once from
/// its tables, so a lookup reads one entry rather than every record.
pub(crate) struct TagIndex {
    contracts: HashMap<&'static str, Versions<ComponentContract>, FastBuild>,
    /// Each component's designs by design id.
    designs:
        HashMap<&'static str, HashMap<&'static str, Versions<DesignMeta>, FastBuild>, FastBuild>,
    /// The first alias of each tag.
    aliases: HashMap<&'static str, &'static Alias, FastBuild>,
}

impl TagIndex {
    fn of(library: &Library) -> TagIndex {
        let mut contracts = HashMap::default();
        for c in library.contracts {
            Versions::add(&mut contracts, c.id, c, |c| c.version);
        }
        let mut designs: HashMap<&'static str, HashMap<_, _, FastBuild>, FastBuild> =
            HashMap::default();
        for d in library.designs {
            Versions::add(designs.entry(d.component).or_default(), d.id, d, |d| {
                d.version
            });
        }
        let mut aliases = HashMap::default();
        for a in library.aliases {
            aliases.entry(a.tag).or_insert(a);
        }
        TagIndex {
            contracts,
            designs,
            aliases,
        }
    }
}

impl Registry {
    /// This registry answering from `library`.
    pub fn using_library(mut self, library: Library) -> Registry {
        self.library = library;
        self.newest = OnceLock::new();
        self.tag_index = OnceLock::new();
        self.candidates = OnceLock::new();
        self
    }

    /// The tables this registry answers contract queries from.
    pub fn library(&self) -> Library {
        self.library
    }

    fn tag_index(&self) -> &TagIndex {
        self.tag_index.get_or_init(|| TagIndex::of(&self.library))
    }

    /// Every library contract at its current version, by component tag.
    pub fn contracts(&self) -> impl Iterator<Item = &'static ComponentContract> {
        self.library.contracts.iter().filter(|c| {
            self.contract(c.id)
                .is_some_and(|current| current.version == c.version)
        })
    }

    /// The current version of the contract `id`.
    pub fn contract(&self, id: &str) -> Option<&'static ComponentContract> {
        self.tag_index().contracts.get(id).map(|v| v.current)
    }

    /// Version `version` of the contract `id`, where it is published.
    pub fn contract_version(&self, id: &str, version: u32) -> Option<&'static ComponentContract> {
        self.tag_index()
            .contracts
            .get(id)?
            .all
            .iter()
            .find(|c| c.version == version)
            .copied()
    }

    /// The designs of `component` at their current versions, the default design first, then
    /// by id.
    pub fn designs(&self, component: &str) -> Vec<&'static DesignMeta> {
        let Some(contract) = self.contract(component) else {
            return Vec::new();
        };
        let Some(designs) = self.tag_index().designs.get(component) else {
            return Vec::new();
        };
        let mut out: Vec<&'static DesignMeta> = designs.values().map(|v| v.current).collect();
        out.sort_by_key(|d| (d.id != contract.default_design, d.id));
        out
    }

    /// The current version of the design `id` of `component`.
    pub fn design(&self, component: &str, id: &str) -> Option<&'static DesignMeta> {
        Some(self.tag_index().designs.get(component)?.get(id)?.current)
    }

    /// Version `version` of the design `id` of `component`, where it is published.
    pub fn design_version(
        &self,
        component: &str,
        id: &str,
        version: u32,
    ) -> Option<&'static DesignMeta> {
        self.tag_index()
            .designs
            .get(component)?
            .get(id)?
            .all
            .iter()
            .find(|d| d.version == version)
            .copied()
    }

    /// The design that draws design `id` of `component`: the design itself, or the tree or
    /// native design a values design rests on through its bases.
    pub fn design_drawing(&self, component: &str, id: &str) -> Option<&'static DesignMeta> {
        self.design_drawing_of(self.design(component, id)?, &Pins::default())
    }

    /// The design that draws `design`, the bases of a values design taken at the versions
    /// `pins` pin them to.
    pub fn design_drawing_of(
        &self,
        design: &'static DesignMeta,
        pins: &Pins,
    ) -> Option<&'static DesignMeta> {
        let mut at = design;
        for _ in 0..=self.library.designs.len() {
            match at.form {
                DesignForm::Values { base, .. } => {
                    at = self.design_pinned(at.component, base, pins)?
                }
                DesignForm::Tree { .. } | DesignForm::Native { .. } => return Some(at),
            }
        }
        None
    }

    /// The TSX source of a tree design's module, by the specifier [`DesignForm::Tree`] names;
    /// `None` for any other specifier. The library's design modules are no deck source: a
    /// literal written in one is no value an edit can change.
    pub fn design_module(&self, specifier: &str) -> Option<&'static str> {
        generated::MODULES
            .iter()
            .find(|(s, _)| *s == specifier)
            .map(|(_, source)| *source)
    }

    /// Every tree design module, `(specifier, TSX source)`.
    pub fn design_modules(&self) -> &'static [(&'static str, &'static str)] {
        generated::MODULES
    }

    /// Every alias tag.
    pub fn aliases(&self) -> &'static [Alias] {
        self.library.aliases
    }

    /// The alias `tag`, where it is one.
    pub fn alias(&self, tag: &str) -> Option<&'static Alias> {
        self.tag_index().aliases.get(tag).copied()
    }

    /// The contract a tag calls: its own for a component tag, its component's for an alias.
    pub fn contract_of_tag(&self, tag: &str) -> Option<&'static ComponentContract> {
        self.contract(tag)
            .or_else(|| self.alias(tag).and_then(|a| self.contract(a.component)))
    }

    /// The Fluent source of `component`'s text in `locale`, which the app parses and formats;
    /// `None` for a locale the package does not cover.
    pub fn strings(&self, component: &str, locale: &str) -> Option<&'static str> {
        self.library
            .strings
            .iter()
            .find(|s| s.component == component && s.locale == locale)
            .map(|s| s.ftl)
    }

    /// The library package's source locale and every locale it covers.
    pub fn library_locales(&self) -> Locales {
        self.library.locales
    }
}
