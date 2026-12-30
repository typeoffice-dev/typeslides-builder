//! The component registry: every component, its props and children, and how a tree of
//! them becomes the model.
//!
//! Components and props come from the model's binding tables, so they cover every type
//! the model has. A component is a model type and a prop is a field. A type is named by
//! the design's alias where it has one (`P`, `R`, `Shape`), else by its Rust name, else,
//! when another type or a reserved name has that, by its Rust name behind its namespace
//! prefix (`CTitle` for `c:CT_Title`), so every name is unique. The structure components
//! (`Presentation`, `Master`, `Layout`, `Slide`, `Notes`, `NotesMaster`, `Theme`,
//! `Section`) become the parts of a [`Deck`]. Each part is written as XML from its node
//! and read back through the model's reader, so what a deck's sources say is checked by
//! the same code that reads a PPTX.
//!
//! [`Deck`]: typeslides_model::deck::Deck

// The authors' extension lists nest deep enough that the compiler checks a shared list is `Send` and
// `Sync` past its default depth.
#![recursion_limit = "256"]

use std::ops::Deref;
use std::sync::{LazyLock, OnceLock};

use typecore_model::relationship::Relationship;
use typecore_ooxml::ExtensionSet;
use typecore_registry::{Diagnostic, Node, ProductComponents, TextSlotSpec};
use typeslides_model::graphic_data;

pub mod anew;
mod basis;
pub mod batch;
mod boxes;
mod builds;
mod component_catalog;
pub mod contract;
mod convenience;
mod deck;
mod deck_components;
mod deck_records;
mod emit;
#[cfg(test)]
mod growth;
pub mod key_names;
pub mod kinds;
pub mod kit_lists;
pub mod kits;
pub mod layout;
mod library;
mod lint;
mod media_nodes;
mod media_timing;
pub mod meta;
mod morph;
pub mod narration;
#[cfg(feature = "package")]
pub mod package;
pub mod placeholders;
pub mod plan;
mod presentation;
mod print;
mod references;
pub mod restructure;
pub mod shape_names;
mod smartart_map;
pub mod sound;
pub mod structure;
mod tags;
mod times;
mod transition;
mod transition_presets;
pub mod variants;

pub use builds::text_language;
pub use convenience::{LINK_ENTRIES, LINK_PROPS};
pub use deck::{
    Built, CommentIndex, CommentSites, DeckPatch, LastBuild, PatchKept, SlideAlone, SlideMemo,
    SlideTally, build_deck, build_deck_preview_stepping, build_deck_reusing, build_deck_stepping,
    build_deck_with, part_at, part_id, part_keyed, part_sites, patch_deck_stepping, shape_at,
    sited_parts, slide_size, states_page_master, written_at, written_through,
};
pub use emit::{
    CARD_CHARS, DrawnDesign, Field, deck_types, generated, generated_library, generated_model,
    library_catalog,
};
pub use library::cells as data_table;
pub use library::diagram_read as diagrams;
pub use library::palette;
pub use library::pins::{self, Pin, Pins};
pub use library::{EffectPreset, effect_presets};
pub use meta::{PRESENTATION_RECORDS, ProductRecords, RecordsError};
pub use morph::{MorphUnpaired, Unpaired, morph_unpaired};
pub use presentation::PRESENTATION_COMPONENTS;
pub use print::{DeckNodes, ModuleName, TSX_MODULES, TsxModule, hex_sha256};
pub use references::{
    PACKAGE_WRITER_SETS, PRESENTATION_REL_ATTRIBUTES, PRESENTATION_SHAPE_REFERENCES,
};
pub use transition_presets::{
    TransitionGroup, TransitionOption, TransitionPreset, transition_preset, transition_presets,
    transition_shown,
};

use library::Candidates;
use meta::Tier;

/// Components the design names, and the type each one is.
pub(crate) const ALIASES: &[(&str, &str)] = &[
    ("P", "a:CT_TextParagraph"),
    ("R", "a:CT_RegularTextRun"),
    ("Br", "a:CT_TextLineBreak"),
    ("Field", "a:CT_TextField"),
    ("Shape", "p:CT_Shape"),
    ("Group", "p:CT_GroupShape"),
    ("Picture", "p:CT_Picture"),
    ("Connector", "p:CT_Connector"),
    ("GraphicFrame", "p:CT_GraphicalObjectFrame"),
    ("Table", "a:CT_Table"),
    ("TableColumn", "a:CT_TableCol"),
    ("TableRow", "a:CT_TableRow"),
    ("TableCell", "a:CT_TableCell"),
    ("ContentPart", "p:CT_Rel"),
];

/// Names the deck builder and the library components take, which no model type is
/// named after.
pub const RESERVED_NAMES: &[&str] = &[
    "Presentation",
    "Master",
    "Layout",
    "Slide",
    "Notes",
    "NotesMaster",
    "HandoutMaster",
    "Theme",
    "ThemeOverride",
    "Section",
    "Placeholder",
    "Title",
    "CenteredTitle",
    "Subtitle",
    "TextBox",
    "Chart",
    "ExtendedChart",
    "BarChart",
    "LineChart",
    "PieChart",
    "AreaChart",
    "ScatterChart",
    "RadarChart",
    "SlideNumber",
    "DateTime",
    "Footer",
    "Agenda",
    "Footnote",
    "Footnotes",
    "SourceList",
    "SlideRef",
    "BulletList",
    "DataTable",
    "KpiTile",
    "TakeawayBand",
    "QuoteBlock",
    "Cover",
    "AgendaSlide",
    "SectionBreak",
    "TwoOptions",
    "MetricHighlight",
    "KpiRow",
    "Timeline",
    "ProcessBand",
    "EvidenceSummary",
    "ChartCommentary",
    "PictureCaption",
    "PageField",
    "QuoteSlide",
    "HubFactors",
    "Closing",
    "TableRecord",
    "TableMetric",
    "TableComparison",
    "TableFeature",
    "TableRating",
    "TableHierarchy",
    "NumberedBadge",
    "Callout",
    "Swatch",
    "SourceNote",
    "ChevronSteps",
    "ProcessSteps",
    "KeyMessage",
    "Quote",
    "NumberBadge",
    "Pyramid",
    "Cycle",
    "Hierarchy",
    "Lanes",
    "Venn",
    "Quadrant",
    "TaperedStack",
    "HubSpoke",
    "Animate",
    "Narration",
    "Sound",
    "Variant",
    "Appear",
    "Fade",
    "FlyIn",
    "Wipe",
    "Zoom",
    "Split",
    "FloatIn",
    "FillColor",
    "FontColor",
    "GrowShrink",
    "LineColor",
    "Spin",
    "Transparency",
    "FadeOut",
    "MotionPath",
    "Kept",
    "SmartArt",
    "Diagram",
    "AlternateContent",
    "Choice",
    "Fallback",
    "Preserved",
    "Comment",
    "LegacyComment",
    "CustomShow",
    "Box",
];

/// The codecs of the product elements at DrawingML's shared positions that the registry
/// binds: PresentationML's.
pub(crate) const EXTENSIONS: Option<&ExtensionSet> = Some(PRESENTATION_COMPONENTS.extensions);

/// Children gathered into one element of their own: a shape's or a cell's paragraphs go
/// into its text body, a graphic frame's table into its graphic and that graphic's data,
/// a table's columns into its grid. `(type, child component, wrapping type)`.
pub(crate) const CHILD_WRAPS: &[(&str, &str, &str)] = &[
    ("p:CT_Shape", "P", "a:CT_TextBody"),
    ("a:CT_TableCell", "P", "a:CT_TextBody"),
    ("p:CT_GraphicalObjectFrame", "Table", "a:CT_GraphicalObject"),
    ("a:CT_GraphicalObject", "Table", "a:CT_GraphicalObjectData"),
    ("a:CT_Table", "TableColumn", "a:CT_TableGrid"),
];

/// What a wrapping element gathering a child states of its own: the graphic data around a
/// table names the table's URI. `(wrapping type, child component, prop, value)`.
pub(crate) const WRAP_PROPS: &[(&str, &str, &str, &str)] = &[(
    "a:CT_GraphicalObjectData",
    "Table",
    "uri",
    graphic_data::TABLE,
)];

/// Where text written as a child goes, for types with no text of their own.
pub(crate) const TEXT_SLOTS: &[(&str, TextSlotSpec)] = &[
    ("a:CT_RegularTextRun", TextSlotSpec::Field("a:t")),
    ("a:CT_TextField", TextSlotSpec::Field("a:t")),
    ("a:CT_TextParagraph", TextSlotSpec::Wrap("R")),
];

/// A presentation's components and how they write: the shared registry
/// ([`typecore_registry::Registry`]) and the presentation's library, which it answers contract
/// queries from. Every method of the shared registry is reached through it.
pub struct Registry {
    core: typecore_registry::Registry,
    /// The contracts and designs the library queries answer from.
    library: contract::Library,
    /// The pins of the newest library ([`Registry::newest_pins`]), made on first use.
    newest: OnceLock<Pins>,
    /// The library's records by tag, made on first use.
    tag_index: OnceLock<contract::TagIndex>,
    /// The paths each convenience prop writes, made on first use (`lint`).
    convenience_paths: OnceLock<Vec<(&'static str, &'static str, Vec<String>)>>,
    /// The library components a node may be raised to, made on first use (`library/raise.rs`).
    candidates: OnceLock<Candidates>,
}

impl Deref for Registry {
    type Target = typecore_registry::Registry;

    fn deref(&self) -> &typecore_registry::Registry {
        &self.core
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new(&PRESENTATION_COMPONENTS)
    }
}

/// The registry every caller in the process shares: it is made from the schema's static
/// tables alone, so one made once equals one made per call.
static SHARED: LazyLock<Registry> = LazyLock::new(|| Registry::new(&PRESENTATION_COMPONENTS));

impl Registry {
    /// The registry shared by the process, made on first use ([`Registry::new`]).
    pub fn shared() -> &'static Registry {
        &SHARED
    }

    /// The registry of every type `product` binds, with the presentation's records and its
    /// built-in library.
    pub fn new(product: &'static ProductComponents) -> Self {
        Registry {
            core: typecore_registry::Registry::new(product),
            library: contract::Library::built_in(),
            newest: OnceLock::new(),
            tag_index: OnceLock::new(),
            convenience_paths: OnceLock::new(),
            candidates: OnceLock::new(),
        }
    }

    /// Every component the JSX runtime accepts, sorted: the structure components and a
    /// component per model type.
    pub fn component_names(&self) -> Vec<String> {
        let mut out = self.type_component_names();
        out.extend(
            PRESENTATION_RECORDS
                .structure
                .iter()
                .map(|r| r.name.to_string()),
        );
        out.sort();
        out.dedup();
        out
    }

    /// Every name the JSX runtime takes as a component when an element names it as a string,
    /// the form a capitalised tag bound nowhere takes: the components of
    /// [`Registry::component_names`] and the library components the builder expands, the
    /// preserved ones (`Kept`) among them, sorted. `@typeslides/components`' `registered.js`
    /// lists them.
    pub fn registered_names(&self) -> Vec<String> {
        let mut out = self.component_names();
        out.extend(
            self.metas()
                .into_iter()
                .filter(|m| m.tier != Tier::Primitive)
                .map(|m| m.name.to_string()),
        );
        out.sort();
        out.dedup();
        out
    }

    /// The XML a node writes as an element `qname` of type `ct`, the relationships it refers
    /// through, or what the model could not take from it, the refusals answered from the
    /// presentation's records and library.
    pub fn xml_from_node(
        &self,
        ct: &str,
        qname: &str,
        node: &Node,
    ) -> Result<(String, Vec<Relationship>), Vec<Diagnostic>> {
        self.core.xml_from_node_with(self, ct, qname, node)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::PRESENTATION_COMPONENTS;

    #[test]
    fn every_alias_names_a_type_the_model_has() {
        let r = Registry::new(&PRESENTATION_COMPONENTS);
        for (alias, ct) in ALIASES {
            assert!(
                r.type_of(ct).is_some(),
                "{alias} names {ct}, which the model does not have"
            );
        }
        for (ct, _) in TEXT_SLOTS {
            assert!(r.type_of(ct).is_some(), "{ct}");
        }
        for (ct, _, wrap) in CHILD_WRAPS {
            assert!(r.type_of(ct).is_some(), "{ct}");
            assert!(r.type_of(wrap).is_some(), "{wrap}");
        }
    }

    #[test]
    fn component_names_are_unique_and_never_reserved() {
        let r = Registry::new(&PRESENTATION_COMPONENTS);
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for t in r.types() {
            let name = r.component_name(t.ct);
            if let Some(other) = seen.insert(name.clone(), t.ct) {
                panic!("{other} and {} are both {name}", t.ct);
            }
        }
        let unique: BTreeSet<&String> = seen.keys().collect();
        for reserved in RESERVED_NAMES {
            assert!(
                !unique.contains(&reserved.to_string()),
                "{reserved} names a type"
            );
        }
        assert_eq!(r.component_name("p:CT_Shape"), "Shape");
        assert_eq!(r.component_name("c:CT_Title"), "CTitle");
    }
}
